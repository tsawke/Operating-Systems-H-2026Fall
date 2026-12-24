#![no_std]
#![deny(unsafe_code)]
#![feature(fn_traits)]
#![feature(ascii_char)]

pub mod console;
mod error;
mod fault_probe;
mod fs;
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
    process::init();
    ostd::early_println!("LAB10 boot default_fifo");
    fs::init();

    let process = process::Process::new(progs::lookup_progs("init_proc").unwrap());
    process.run();
}
