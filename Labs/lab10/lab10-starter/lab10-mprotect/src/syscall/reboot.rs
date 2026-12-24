use crate::{error::{Errno, Error, Result}, syscall::SyscallReturn};

pub fn sys_reboot(magic1: u32, magic2: u32, command: u32, _arg: usize) -> Result<SyscallReturn> {
    if magic1 != 0xfee1dead || ![672274793, 85072278, 369367448, 537993216].contains(&magic2) {
        return Err(Error::new(Errno::EINVAL));
    }
    ostd::early_println!("[K] reboot command={:#x}", command);
    match command {
        0x4321fedc => {
            ostd::arch::qemu::exit_qemu(ostd::arch::qemu::QemuExitCode::Success)
        }
        _ => Err(Error::new(Errno::EINVAL)),
    }
}
