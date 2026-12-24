use ostd::sync::{LocalIrqDisabled, SpinLock, WaitQueue};

pub struct Semaphore {
    count: SpinLock<usize, LocalIrqDisabled>,
    queue: WaitQueue,
}

impl Semaphore {
    pub const fn new(count: usize) -> Self {
        Self { count: SpinLock::new(count), queue: WaitQueue::new() }
    }

    pub fn acquire(&self) -> SemaphoreGuard<'_> {
        // TODO-ACQUIRE：无许可时阻塞，条件必须重新检查；不能持计数锁等待。
        self.queue.wait_until(|| self.try_acquire())
    }

    pub fn try_acquire(&self) -> Option<SemaphoreGuard<'_>> {
        // TODO-TRY：锁内检查和扣减；失败不能改变计数。
        let mut count = self.count.lock();
        if *count == 0 {
            return None;
        }
        *count -= 1;
        Some(SemaphoreGuard { semaphore: self })
    }
}

#[must_use = "不保存的许可会在语句结束时立即归还"]
pub struct SemaphoreGuard<'a> {
    semaphore: &'a Semaphore,
}

impl Drop for SemaphoreGuard<'_> {
    fn drop(&mut self) {
        // TODO-DROP：归还一个许可，先解除计数锁，再通知等待者。
        *self.semaphore.count.lock() += 1;
        self.semaphore.queue.wake_one();
    }
}
