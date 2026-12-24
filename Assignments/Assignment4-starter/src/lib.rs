#![no_std]
#![deny(unsafe_code)]
#![feature(fn_traits)]
#![feature(ascii_char)]

pub mod console;
mod error;
mod fs;
mod logger;
mod audit;
mod mm;
pub mod process;
pub mod progs;
mod sched;
pub mod syscall;

extern crate alloc;

const INIT_PROCESS_NAME: &str = include_str!("init_process_name.txt");

#[ostd::main]
pub fn main() {
    logger::init();
    progs::init();
    sched::init();
    fs::init();
    audit::root();
    ostd::early_println!("A4_BOOT program={}", INIT_PROCESS_NAME);

    let process = process::Process::new(progs::lookup_progs(INIT_PROCESS_NAME).unwrap());
    process.run();
}
