use core::ffi::CStr;

use alloc::sync::Arc;
use alloc::vec;
use log::{debug, info};
use ostd::mm::{FallibleVmRead, Vaddr, VmWriter};

use crate::error::{Errno, Error, Result};
use crate::process::Process;
use crate::syscall::SyscallReturn;

pub fn handle_extra_syscall(
    syscall_number: usize,
    args: &[usize; 6],
    current_process: &Arc<Process>,
) -> Result<SyscallReturn> {
    const SYS_SPAWN: usize = 300;
    const MAX_FILENAME_LENGTH: usize = 256;

    if syscall_number != SYS_SPAWN {
        return Err(Error::new(Errno::ENOSYS));
    }

    let path: Vaddr = args[0];
    if path == 0 {
        return Err(Error::new(Errno::EFAULT));
    }
    debug!("[SYS_SPAWN] path vaddr: {:#x}", path);

    let mut buffer = vec![0u8; MAX_FILENAME_LENGTH];
    let vm_space = current_process.memory_space().vm_space();
    let mut name_length = None;
    // Stop at the terminator so a valid name at a page boundary can be read.
    for (offset, byte) in buffer.iter_mut().enumerate() {
        let address = path
            .checked_add(offset)
            .ok_or(Error::new(Errno::EFAULT))?;
        vm_space
            .reader(address, 1)
            .map_err(|_| Error::new(Errno::EFAULT))?
            .read_fallible(&mut VmWriter::from(core::slice::from_mut(byte)))
            .map_err(|_| Error::new(Errno::EFAULT))?;
        if *byte == 0 {
            name_length = Some(offset + 1);
            break;
        }
    }

    let name_length = name_length.ok_or(Error::new(Errno::ENAMETOOLONG))?;
    let program_name = CStr::from_bytes_with_nul(&buffer[..name_length])
        .map_err(|_| Error::new(Errno::EINVAL))?
        .to_str()
        .map_err(|_| Error::new(Errno::EINVAL))?;
    info!("[SYS_SPAWN] Execute program path: {}", program_name);

    let program = crate::progs::lookup_progs(program_name)?;
    let child = do_spawn(program, current_process).ok_or(Error::new(Errno::ENOMEM))?;
    let pid = child.pid();
    child.run();
    Ok(SyscallReturn(pid as isize))
}

pub fn do_spawn(program: &[u8], current_process: &Arc<Process>) -> Option<Arc<Process>> {
    let child = Process::new(program);
    child.setup_parent(current_process);
    Some(child)
}
