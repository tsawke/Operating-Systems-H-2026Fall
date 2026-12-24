use alloc::{sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use ostd::{prelude::ktest, sync::WaitQueue, task::{Task, TaskOptions}};
use crate::sem::Semaphore;

struct Group { done: AtomicUsize, queue: WaitQueue }
impl Group {
    fn new() -> Arc<Self> { Arc::new(Self { done: AtomicUsize::new(0), queue: WaitQueue::new() }) }
    fn spawn(self: &Arc<Self>, f: impl FnOnce() + Send + 'static) -> Arc<Task> {
        let group = self.clone();
        TaskOptions::new(move || {
            assert!(Task::current().unwrap().data().is::<()>());
            f();
            group.done.fetch_add(1, SeqCst);
            group.queue.wake_all();
        }).data(()).spawn().unwrap()
    }
    fn join(&self, tasks: &[Arc<Task>]) {
        self.queue.wait_until(|| (self.done.load(SeqCst) == tasks.len()).then_some(()));
        // 默认FIFO的dequeue_current在Wait/Exit时清空cpu；完成标记+移出RQ共同确认收尾。
        while tasks.iter().any(|t| t.schedule_info().cpu.get().is_some()) { Task::yield_now(); }
        assert_eq!(self.done.load(SeqCst), tasks.len());
        ostd::early_println!("LAB8_JOIN completed={} dequeued={}", tasks.len(), tasks.len());
    }
}
fn drain(sem: &Semaphore, n: usize) {
    let guards: Vec<_> = (0..n).map(|_| sem.try_acquire().expect("许可丢失")).collect();
    for _ in 0..4 { assert!(sem.try_acquire().is_none(), "超过容量/失败扣减破坏计数"); }
    drop(guards);
}

#[ktest]
fn runtime_probe() {
    assert!(Task::current().unwrap().data().is::<()>());
    let group = Group::new();
    let flag = Arc::new(AtomicBool::new(false)); let other = flag.clone();
    let task = group.spawn(move || { Task::yield_now(); other.store(true, SeqCst); });
    group.join(&[task]); assert!(flag.load(SeqCst));
    ostd::early_println!("LAB8_PHASE runtime_probe tasks=1 joined=1");
}
#[ktest]
fn capacity_and_try() {
    for n in [0, 1, 2, 7] {
        let sem = Semaphore::new(n);
        drain(&sem,n); drain(&sem,n);
        if n>0 {
            let mut guards: Vec<_> = (0..n).map(|_| sem.try_acquire().unwrap()).collect();
            assert!(sem.try_acquire().is_none()); drop(guards.pop());
            let one=sem.try_acquire().expect("Drop应只归还一个");
            assert!(sem.try_acquire().is_none()); drop(one); drop(guards); drain(&sem,n);
        }
        ostd::early_println!("LAB8_CAPACITY n={} conserved=1", n);
    }
    ostd::early_println!("LAB8_PHASE capacity_and_try checked=4");
}
#[ktest]
fn guard_scope() {
    let sem=Semaphore::new(2);
    { let _a=sem.acquire();let _b=sem.acquire();assert!(sem.try_acquire().is_none()); }
    { let _a=sem.acquire();assert!(sem.try_acquire().is_some()); }
    drain(&sem,2);
    ostd::early_println!("LAB8_PHASE guard_scope restored=2");
}
#[ktest]
fn blocking_wakeup() {
    let sem=Arc::new(Semaphore::new(1));let held=sem.acquire();
    let started=Arc::new(AtomicBool::new(false));let acquired=Arc::new(AtomicBool::new(false));
    let ready=Arc::new(WaitQueue::new());let group=Group::new();
    let (s,a,q,copy)=(started.clone(),acquired.clone(),ready.clone(),sem.clone());
    let task=group.spawn(move || { s.store(true,SeqCst);q.wake_all();let _p=copy.acquire();a.store(true,SeqCst); });
    ready.wait_until(|| started.load(SeqCst).then_some(()));
    assert!(!acquired.load(SeqCst));
    assert!(task.schedule_info().cpu.get().is_none(),"等待者仍在运行队列：可能忙等/yield轮询");
    assert_eq!(group.done.load(SeqCst),0);
    ostd::early_println!("LAB8_BLOCK parked=1 acquired=0");
    drop(held);group.join(&[task]);assert!(acquired.load(SeqCst));drain(&sem,1);
    ostd::early_println!("LAB8_PHASE blocking_wakeup parked=1 resumed=1 joined=1");
}
#[ktest]
fn multiple_waiters() {
    let sem=Arc::new(Semaphore::new(2));let a=sem.acquire();let b=sem.acquire();
    let ready=Arc::new(AtomicUsize::new(0));let queue=Arc::new(WaitQueue::new());let group=Group::new();let mut tasks=Vec::new();
    for _ in 0..4 {
        let (sem,r,q)=(sem.clone(),ready.clone(),queue.clone());
        tasks.push(group.spawn(move || { r.fetch_add(1,SeqCst);q.wake_all();let _p=sem.acquire();Task::yield_now(); }));
    }
    queue.wait_until(|| (ready.load(SeqCst)==4).then_some(()));
    assert!(tasks.iter().all(|t|t.schedule_info().cpu.get().is_none()));
    assert_eq!(group.done.load(SeqCst),0);drop(a);group.join(&tasks);
    let one=sem.try_acquire().unwrap();assert!(sem.try_acquire().is_none());drop(one);drop(b);drain(&sem,2);
    ostd::early_println!("LAB8_PHASE multiple_waiters parked=4 joined=4");
}
#[ktest]
fn stress_conservation() {
    let sem=Arc::new(Semaphore::new(3));let ready=Arc::new(AtomicUsize::new(0));let gate=Arc::new(AtomicBool::new(false));let queue=Arc::new(WaitQueue::new());
    let active=Arc::new(AtomicUsize::new(0));let peak=Arc::new(AtomicUsize::new(0));let work=Arc::new(AtomicUsize::new(0));let group=Group::new();let mut tasks=Vec::new();
    for _ in 0..6 {
        let (sem,ready,gate,queue,active,peak,work)=(sem.clone(),ready.clone(),gate.clone(),queue.clone(),active.clone(),peak.clone(),work.clone());
        tasks.push(group.spawn(move || {
            ready.fetch_add(1,SeqCst);queue.wake_all();queue.wait_until(||gate.load(SeqCst).then_some(()));
            for _ in 0..24 {
                let permit=sem.acquire();let n=active.fetch_add(1,SeqCst)+1;assert!(n<=3);peak.fetch_max(n,SeqCst);
                Task::yield_now();work.fetch_add(1,SeqCst);active.fetch_sub(1,SeqCst);drop(permit);
            }
        }));
    }
    queue.wait_until(|| (ready.load(SeqCst)==6).then_some(()));gate.store(true,SeqCst);queue.wake_all();group.join(&tasks);
    assert_eq!(active.load(SeqCst),0);assert_eq!(work.load(SeqCst),144);assert!(peak.load(SeqCst)>=2);assert!(peak.load(SeqCst)<=3);drain(&sem,3);drain(&sem,3);
    ostd::early_println!("LAB8_PHASE stress_conservation tasks=6 joined=6 work=144 peak={}",peak.load(SeqCst));
}
#[ktest]
fn guard_context() {
    let sem=Semaphore::new(1);let guard=sem.acquire();
    ostd::task::atomic_mode::might_sleep();
    Task::yield_now();drop(guard);drain(&sem,1);
    ostd::early_println!("LAB8_PHASE guard_context sleepable=1");
}
