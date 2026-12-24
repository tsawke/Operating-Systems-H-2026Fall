use core::time::Duration;

use alloc::{
    collections::{btree_map::BTreeMap, vec_deque::VecDeque},
    sync::Arc,
};
use log::info;
use ostd::{
    cpu::CpuId,
    sync::SpinLock,
    task::{
        Task, disable_preempt,
        scheduler::{EnqueueFlags, LocalRunQueue, Scheduler},
    },
    timer::Jiffies,
};

use crate::{
    error::{Errno, Error, Result},
    process::Process,
    syscall::SyscallReturn,
};

pub fn handle_extra_syscall(
    syscall_number: usize,
    args: &[usize; 6],
    current_process: &Arc<Process>,
) -> Result<SyscallReturn> {
    const SYS_SET_PRIORITY: usize = 140;
    const SYS_TIMER: usize = 401;

    match syscall_number {
        SYS_SET_PRIORITY => {
            let which = args[0] as i32;
            let who = args[1] as i32;
            let priority = args[2] as i32;

            if which != 0 || priority <= 0 {
                return Err(Error::new(Errno::EINVAL));
            }
            if who != 0 && (who < 0 || who as usize != current_process.pid()) {
                return Err(Error::new(Errno::ESRCH));
            }

            do_set_priority(current_process.pid(), priority as usize)?;
            Ok(SyscallReturn(0))
        }
        SYS_TIMER => {
            do_timer(args[0]);
            Ok(SyscallReturn(0))
        }
        _ => Err(Error::new(Errno::ENOSYS)),
    }
}

// ==========================Timer Syscall Implementation==========================

pub fn do_timer(millis: usize) {
    if millis == 0 {
        return;
    }

    info!("Process requested timer for {} ms", millis);
    let duration = Duration::from_millis(millis as u64);
    let start = Jiffies::elapsed().as_duration();

    while Jiffies::elapsed().as_duration().saturating_sub(start) < duration {
        Task::yield_now();
    }
}

// ==========================Set Priority Syscall Implementation==========================

static PRIORITY_MAP: SpinLock<BTreeMap<usize, usize>> = SpinLock::new(BTreeMap::new());

pub fn do_set_priority(pid: usize, priority: usize) -> Result<()> {
    if priority == 0 {
        return Err(Error::new(Errno::EINVAL));
    }
    PRIORITY_MAP.disable_irq().lock().insert(pid, priority);
    info!("Setting priority of process {} to {}", pid, priority);
    Ok(())
}

fn task_priority(task: &Task) -> usize {
    let Some(process) = task.data().downcast_ref::<Arc<Process>>() else {
        return TimeSlice::DEFAULT_TICKS;
    };
    PRIORITY_MAP
        .disable_irq()
        .lock()
        .get(&process.pid())
        .copied()
        .unwrap_or(TimeSlice::DEFAULT_TICKS)
}

// ==========================Priority Scheduler Implementation==========================

pub struct PriorityScheduler {
    run_queue: SpinLock<PriorityRunQueue>,
}

impl Scheduler for PriorityScheduler {
    fn enqueue(&self, runnable: Arc<Task>, _flags: EnqueueFlags) -> Option<CpuId> {
        let time_slice = TimeSlice::new(task_priority(&runnable));
        let mut run_queue = self.run_queue.disable_irq().lock();
        run_queue.entities.push_back(Entity {
            task: runnable,
            time_slice,
        });
        None
    }

    fn local_rq_with(&self, f: &mut dyn FnMut(&dyn LocalRunQueue<Task>)) {
        let _guard = disable_preempt();
        let rq = self.run_queue.disable_irq().lock();
        f(&*rq)
    }

    fn mut_local_rq_with(&self, f: &mut dyn FnMut(&mut dyn LocalRunQueue<Task>)) {
        let _guard = disable_preempt();
        let mut rq = self.run_queue.disable_irq().lock();
        f(&mut *rq)
    }
}

impl Default for PriorityScheduler {
    fn default() -> Self {
        Self {
            run_queue: SpinLock::new(PriorityRunQueue::default()),
        }
    }
}

#[derive(Default)]
struct PriorityRunQueue {
    current: Option<Entity>,
    entities: VecDeque<Entity>,
}

impl LocalRunQueue for PriorityRunQueue {
    fn current(&self) -> Option<&Arc<Task>> {
        self.current.as_ref().map(|entity| &entity.task)
    }

    fn update_current(&mut self, flags: ostd::task::scheduler::UpdateFlags) -> bool {
        use ostd::task::scheduler::UpdateFlags;

        let has_next = !self.entities.is_empty();
        match flags {
            UpdateFlags::Tick => {
                let Some(entity) = self.current.as_mut() else {
                    return has_next;
                };
                entity.time_slice.quantum = task_priority(&entity.task);
                entity.time_slice.elapse() && has_next
            }
            UpdateFlags::Exit => {
                if let Some(entity) = &self.current {
                    if let Some(process) = entity.task.data().downcast_ref::<Arc<Process>>() {
                        PRIORITY_MAP.disable_irq().lock().remove(&process.pid());
                    }
                }
                has_next
            }
            UpdateFlags::Yield | UpdateFlags::Wait => has_next,
        }
    }

    fn dequeue_current(&mut self) -> Option<Arc<Task>> {
        self.current.take().map(|entity| entity.task)
    }

    fn try_pick_next(&mut self) -> Option<&Arc<Task>> {
        let next = self.entities.pop_front()?;
        if let Some(previous) = self.current.replace(next) {
            self.entities.push_back(previous);
        }
        self.current.as_ref().map(|entity| &entity.task)
    }
}

struct Entity {
    task: Arc<Task>,
    time_slice: TimeSlice,
}

struct TimeSlice {
    tick: usize,
    quantum: usize,
}

impl TimeSlice {
    const DEFAULT_TICKS: usize = 10;

    fn new(quantum: usize) -> Self {
        Self {
            tick: 0,
            quantum,
        }
    }

    fn elapse(&mut self) -> bool {
        self.tick += 1;
        if self.tick >= self.quantum {
            self.tick = 0;
            true
        } else {
            false
        }
    }
}
