use alloc::sync::Arc;
use ostd::Pod;
use crate::{error::{Errno, Error, Result}, process::Process, syscall::SyscallReturn};
use super::user_mem;

#[repr(C)]
#[derive(Clone, Copy, Pod)]
struct IoVec {
    base: usize,
    len: usize,
}

pub fn sys_write(fd: i32, addr: usize, len: usize, process: &Arc<Process>) -> Result<SyscallReturn> {
    let file = process.file_table().get(fd).map(|entry| entry.file().clone())
        .ok_or(Error::new(Errno::EBADF))?;
    Ok(SyscallReturn(file.write(user_mem::reader(process, addr, len)?)? as isize))
}

pub fn sys_writev(fd: i32, ptr: usize, count: usize, process: &Arc<Process>) -> Result<SyscallReturn> {
    let file = process.file_table().get(fd).map(|entry| entry.file().clone())
        .ok_or(Error::new(Errno::EBADF))?;
    if count > 1024 { return Err(Error::new(Errno::EINVAL)); }
    if count == 0 { return Ok(SyscallReturn(0)); }
    let mut vectors = user_mem::reader(process, ptr, count * size_of::<IoVec>())?;
    let mut total = 0usize;
    for _ in 0..count {
        let result = (|| -> Result<(usize, usize)> {
            let v = vectors.read_val::<IoVec>().map_err(|_| Error::new(Errno::EFAULT))?;
            if v.len == 0 { return Ok((0, 0)); }
            let limit = v.len.min(isize::MAX as usize - total);
            let copied = file.write(user_mem::reader(process, v.base, limit)?)?;
            Ok((copied, v.len))
        })();
        match result {
            Ok((copied, requested)) => {
                total += copied;
                if copied < requested { break; }
            }
            Err(err) if total == 0 => return Err(err),
            Err(_) => break,
        }
    }
    Ok(SyscallReturn(total as isize))
}
