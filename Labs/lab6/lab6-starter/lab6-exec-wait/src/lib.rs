#![no_std]
#![deny(unsafe_code)]

pub mod console;
mod error;
mod logger;
mod mm;
pub mod process;
pub mod progs;
pub mod syscall;

extern crate alloc;

#[ostd::main]
pub fn main() {
    logger::init();
    progs::init();
    let name = option_env!("LAB6_PROGRAM").unwrap_or("init_proc");
    ostd::early_println!("LAB6 program={}", name);
    let process = process::Process::new(progs::lookup_progs(name).unwrap());
    process.run();
}
