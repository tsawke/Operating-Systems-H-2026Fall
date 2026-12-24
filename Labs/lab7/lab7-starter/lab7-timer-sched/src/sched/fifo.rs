use alloc::{collections::VecDeque, sync::Arc};
use ostd::{
    cpu::CpuId,
    sync::SpinLock,
    task::{
        Task, disable_preempt,
        scheduler::{EnqueueFlags, LocalRunQueue, Scheduler, UpdateFlags},
    },
};
use super::audit::Metrics;
struct Entity { task: Arc<Task>, metrics: Arc<Metrics> }

pub struct FifoScheduler {
    run_queue: SpinLock<FifoRunQueue>,
}

impl Scheduler for FifoScheduler {
    fn enqueue(&self, runnable: Arc<Task>, _flags: EnqueueFlags) -> Option<CpuId> {
        let metrics = super::audit::register(super::target_pid(&runnable).unwrap_or(0), 0,
            _flags == EnqueueFlags::Wake);
        let mut run_queue = self.run_queue.disable_irq().lock();
        run_queue.queue.push_back(Entity { task: runnable, metrics });
        None
    }

    fn local_rq_with(&self, f: &mut dyn FnMut(&dyn LocalRunQueue<Task>)) {
        let _guard = disable_preempt();
        let local_rq: &FifoRunQueue = &self.run_queue.disable_irq().lock();
        f(local_rq);
    }

    fn mut_local_rq_with(&self, f: &mut dyn FnMut(&mut dyn LocalRunQueue<Task>)) {
        let _guard = disable_preempt();
        let local_rq: &mut FifoRunQueue = &mut self.run_queue.disable_irq().lock();
        f(local_rq);
    }
}

impl Default for FifoScheduler {
    fn default() -> Self {
        Self {
            run_queue: SpinLock::new(FifoRunQueue::new()),
        }
    }
}

struct FifoRunQueue {
    current: Option<Entity>,
    queue: VecDeque<Entity>,
}

impl FifoRunQueue {
    pub const fn new() -> Self {
        Self {
            current: None,
            queue: VecDeque::new(),
        }
    }
}

impl LocalRunQueue for FifoRunQueue {
    fn current(&self) -> Option<&Arc<Task>> {
        self.current.as_ref().map(|e| &e.task)
    }

    fn update_current(&mut self, flags: UpdateFlags) -> bool {
        if let Some(e) = self.current.as_ref() {
            match flags {
                UpdateFlags::Tick => e.metrics.tick(),
                UpdateFlags::Wait => e.metrics.waited(),
                UpdateFlags::Yield => e.metrics.yielded(),
                UpdateFlags::Exit => e.metrics.exited(),
            }
        }
        !matches!(flags, UpdateFlags::Tick) && !self.queue.is_empty()
    }

    fn dequeue_current(&mut self) -> Option<Arc<Task>> {
        self.current.take().map(|e| e.task)
    }

    fn try_pick_next(&mut self) -> Option<&Arc<Task>> {
        let next = self.queue.pop_front()?;
        next.metrics.picked();
        if let Some(current_task) = self.current.replace(next) {
            self.queue.push_back(current_task);
        }

        self.current.as_ref().map(|e| &e.task)
    }
}
