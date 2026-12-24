pub mod audit;
mod fifo;
mod rr;

use alloc::{boxed::Box, sync::Weak};
use ostd::task::{Task, scheduler::inject_scheduler};
use crate::process::Process;

pub fn mode() -> &'static str { option_env!("LAB7_SCHED").unwrap_or("fifo") }
pub fn fixed_ticks() -> usize {
    option_env!("LAB7_SLICE").unwrap_or("100").parse::<usize>().unwrap_or(100).max(1)
}

// Task::data 是 Weak<Process>。只读取不可变 pid，不取得 Process 的 Mutex。
pub fn target_pid(task: &Task) -> Option<usize> {
    task.data().downcast_ref::<Weak<Process>>()?.upgrade().map(|p| p.pid())
}

// 唯一上手练习入口；固定 RR 的演示不依赖此函数。
pub fn exercise_slice(task: &Task) -> usize {
    // TODO-PID：根据目标 Task 的真实 PID 设置正时间片，推荐 PID * 10。
    // 无 Process 数据的内核任务使用 fixed_ticks()；处理乘法溢出。
    target_pid(task).map(|pid| pid.saturating_mul(10).max(1)).unwrap_or_else(fixed_ticks)
}

pub fn init() {
    if mode() == "fifo" {
        inject_scheduler(Box::leak(Box::new(fifo::FifoScheduler::default())));
    } else {
        inject_scheduler(Box::leak(Box::new(rr::RrScheduler::default())));
    }
    ostd::task::scheduler::enable_preemption_on_cpu();
}

pub fn check_kernel_policy() {
    let task = ostd::task::TaskOptions::new(|| {}).build().unwrap();
    assert!(target_pid(&task).is_none());
    let slice = if mode() == "pid" { exercise_slice(&task) } else { fixed_ticks() };
    ostd::early_println!("[POLICY] no_process_slice={}", slice);
    assert_eq!(slice, fixed_ticks(), "无 Process 的 Task 应使用固定后备时间片");
}
