#![no_std]
#![deny(unsafe_code)]
#![feature(fn_traits)]
#![feature(ascii_char)]

use alloc::boxed::Box;

use crate::ans::PriorityScheduler;

pub mod ans;
pub(crate) mod audit;
pub mod console;
mod error;
mod logger;
mod mm;
pub mod process;
pub mod progs;
mod sched;
pub mod syscall;

extern crate alloc;

const INIT_PROCESS_NAME: &str = match option_env!("A3_PROGRAM") { Some(p) => p, None => "timer" };

#[ostd::main]
pub fn main() {
    logger::init();
    progs::init();
    ostd::early_println!("A3_BOOT program={} hz={}", INIT_PROCESS_NAME, ostd::timer::TIMER_FREQ);
    ostd::task::inject_post_schedule_handler(|| {
        if let Some(t) = ostd::task::Task::current() {
            if let Some(p) = t.data().downcast_ref::<alloc::sync::Arc<process::Process>>() { p.memory_space().vm_space().activate(); }
        }
    });
    // sched::init();
    let priority_scheduler = Box::new(audit::Observed(PriorityScheduler::default()));
    ostd::task::scheduler::inject_scheduler(Box::leak(priority_scheduler));

    ostd::task::scheduler::enable_preemption_on_cpu();

    let process = process::Process::new(progs::lookup_progs(INIT_PROCESS_NAME).unwrap());
    process.run();
}
