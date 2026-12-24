use alloc::sync::Arc;
use crate::{error::{Errno, Error, Result}, process::Process, syscall::SyscallReturn};
use super::user_mem;

pub fn sys_read(fd: i32, addr: usize, len: usize, process: &Arc<Process>) -> Result<SyscallReturn> {
    let file = process.file_table().get(fd).map(|entry| entry.file().clone())
        .ok_or(Error::new(Errno::EBADF))?;
    Ok(SyscallReturn(file.read(user_mem::writer(process, addr, len)?)? as isize))
}
