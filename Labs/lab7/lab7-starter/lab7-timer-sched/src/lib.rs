#![no_std]
#![deny(unsafe_code)]

pub mod console;
mod error;
mod logger;
mod mm;
pub mod process;
pub mod progs;
mod sched;
pub mod syscall;

extern crate alloc;

#[ostd::main]
pub fn main() {
    logger::init();
    progs::init();
    process::init();
    sched::init();
    let name = option_env!("LAB7_PROGRAM").unwrap_or("init_proc");
    ostd::early_println!("LAB7 program={} mode={} slice={} profile={} hz={} cpus=1", name,
        sched::mode(), sched::fixed_ticks(), option_env!("LAB7_PROFILE").unwrap_or("debug"), ostd::timer::TIMER_FREQ);
    sched::check_kernel_policy();
    let process = process::Process::new(progs::lookup_progs(name).unwrap());
    process.run();
}
