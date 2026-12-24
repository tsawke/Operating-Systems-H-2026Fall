use alloc::{collections::VecDeque, sync::Arc};
use ostd::{cpu::CpuId, sync::SpinLock, task::{Task, disable_preempt,
    scheduler::{EnqueueFlags, LocalRunQueue, Scheduler, UpdateFlags}}};
use super::audit::Metrics;

pub struct RrScheduler { run_queue: SpinLock<RrRunQueue> }
impl Default for RrScheduler {
    fn default() -> Self { Self { run_queue: SpinLock::new(RrRunQueue::default()) } }
}

impl Scheduler for RrScheduler {
    fn enqueue(&self, runnable: Arc<Task>, flags: EnqueueFlags) -> Option<CpuId> {
        // 在运行队列锁外取得目标 PID、计算时间片和注册观察数据。
        let pid = super::target_pid(&runnable).unwrap_or(0);
        let slice = if super::mode() == "pid" { super::exercise_slice(&runnable) }
                    else { super::fixed_ticks() }.max(1);
        let metrics = super::audit::register(pid, slice, flags == EnqueueFlags::Wake);
        let entity = Entity { task: runnable, metrics, slice, used: 0, expired: false };
        self.run_queue.disable_irq().lock().entities.push_back(entity);
        None
    }
    fn local_rq_with(&self, f: &mut dyn FnMut(&dyn LocalRunQueue<Task>)) {
        let _guard = disable_preempt();
        f(&*self.run_queue.disable_irq().lock());
    }
    fn mut_local_rq_with(&self, f: &mut dyn FnMut(&mut dyn LocalRunQueue<Task>)) {
        let _guard = disable_preempt();
        f(&mut *self.run_queue.disable_irq().lock());
    }
}

#[derive(Default)]
struct RrRunQueue { current: Option<Entity>, entities: VecDeque<Entity> }
struct Entity { task: Arc<Task>, metrics: Arc<Metrics>, slice: usize, used: usize, expired: bool }

impl LocalRunQueue for RrRunQueue {
    fn current(&self) -> Option<&Arc<Task>> { self.current.as_ref().map(|e| &e.task) }
    fn update_current(&mut self, flags: UpdateFlags) -> bool {
        let Some(entity) = self.current.as_mut() else { return !self.entities.is_empty(); };
        match flags {
            UpdateFlags::Tick => {
                entity.metrics.tick();
                entity.used += 1;
                if entity.used >= entity.slice {
                    entity.metrics.expire(entity.used, entity.slice);
                    entity.used = 0;
                    entity.expired = !self.entities.is_empty();
                    return entity.expired;
                }
                false
            }
            UpdateFlags::Yield => {
                entity.metrics.yielded();
                entity.expired = false;
                // 主动 yield 保留未用完的时间片。
                !self.entities.is_empty()
            }
            UpdateFlags::Wait => { entity.metrics.waited(); !self.entities.is_empty() }
            UpdateFlags::Exit => { entity.metrics.exited(); !self.entities.is_empty() }
        }
    }
    fn dequeue_current(&mut self) -> Option<Arc<Task>> {
        // 阻塞/退出移除 Entity；唤醒时重新入队，重新计算并从 0 tick 开始。
        self.current.take().map(|e| e.task)
    }
    fn try_pick_next(&mut self) -> Option<&Arc<Task>> {
        let next = self.entities.pop_front()?;
        next.metrics.picked();
        if let Some(mut old) = self.current.replace(next) {
            if old.expired { old.metrics.switched(); old.expired = false; }
            self.entities.push_back(old);
        }
        self.current.as_ref().map(|e| &e.task)
    }
}
