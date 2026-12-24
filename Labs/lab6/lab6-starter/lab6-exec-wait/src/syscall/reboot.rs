use crate::{error::{Errno, Error, Result}, syscall::SyscallReturn};
use ostd::arch::qemu::{QemuExitCode, exit_qemu};

pub fn sys_reboot(magic1: u32, magic2: u32, command: u32, _arg: usize) -> Result<SyscallReturn> {
    if magic1 != 0xfee1dead || ![672274793, 85072278, 369367448, 537993216].contains(&magic2) {
        return Err(Error::new(Errno::EINVAL));
    }
    ostd::early_println!("[K] reboot command={:#x}", command);
    match command {
        0x4321fedc => {
            // TODO-POWEROFF（选做）：使用 exit_qemu 实现 RB_POWER_OFF。
            exit_qemu(QemuExitCode::Success)
        }
        _ => Err(Error::new(Errno::EINVAL)),
    }
}
