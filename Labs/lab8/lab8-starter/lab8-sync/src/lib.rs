#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
pub mod sem;
#[cfg(ktest)]
mod tests;

// cargo osdk test 使用 osdk-test-kernel 的独立入口，不会调用此普通运行入口。
// OSTD 默认FIFO调度器支持 data(()) 任务，无 Process 与用户页表假设。
#[ostd::main]
pub fn main() {
    ostd::early_println!("Lab8：请运行 cargo osdk test --target-arch=riscv64 进行内核验收。");
    ostd::arch::qemu::exit_qemu(ostd::arch::qemu::QemuExitCode::Success);
}
