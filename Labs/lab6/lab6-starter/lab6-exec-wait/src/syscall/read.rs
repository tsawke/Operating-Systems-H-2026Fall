use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool, Ordering};
use ostd::{early_print, task::Task, mm::Vaddr};
use crate::{error::{Errno, Error, Result}, process::Process, syscall::SyscallReturn};

static AFTER_CR: AtomicBool = AtomicBool::new(false);

pub fn sys_read(fd: i32, addr: Vaddr, len: usize, process: &Arc<Process>) -> Result<SyscallReturn> {
    if fd != 0 { return Err(Error::new(Errno::EBADF)); }
    if len == 0 { return Ok(SyscallReturn(0)); }
    let mut writer = process.memory_space().vm_space().writer(addr, len)
        .map_err(|_| Error::new(Errno::EFAULT))?;
    let mut count = 0;
    while count < len {
        let Some(mut byte) = crate::console::read_byte() else {
            Task::yield_now();
            continue;
        };
        if AFTER_CR.swap(false, Ordering::Relaxed) && byte == b'\n' { continue; }
        if byte == 4 { break; } // Ctrl-D：当前 read 的 EOF。
        if byte == b'\r' { AFTER_CR.store(true, Ordering::Relaxed); byte = b'\n'; }
        writer.write_val(&byte).map_err(|_| Error::new(Errno::EFAULT))?;
        count += 1;
        early_print!("{}", byte as char);
        if byte == b'\n' { break; }
    }
    Ok(SyscallReturn(count as isize))
}
