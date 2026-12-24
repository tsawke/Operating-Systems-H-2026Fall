#![no_std]
#![deny(unsafe_code)]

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
    let program_name = option_env!("LAB5_USER_PROGRAM").unwrap_or("hello_world");
    ostd::early_println!("LAB5 user program: {}", program_name);
    let process = process::Process::new(progs::lookup_progs(program_name).unwrap());
    process.run();
}
