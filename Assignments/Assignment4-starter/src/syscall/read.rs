use alloc::sync::Arc;
use log::debug;
use ostd::mm::Vaddr;

use super::SyscallReturn;
use crate::error::Result;
use crate::{
    error::{Errno, Error},
    process::Process,
};

pub fn sys_read(
    fd: i32,
    user_buf_addr: Vaddr,
    buf_len: usize,
    current_process: &Arc<Process>,
) -> Result<SyscallReturn> {
    debug!(
        "fd: {:?}, user_buf_addr: 0x{:x?}, buf_len: {:?}",
        fd, user_buf_addr, buf_len
    );

    let writer = current_process
        .memory_space()
        .vm_space()
        .writer(user_buf_addr, buf_len)
        .unwrap();

    let file = current_process.file_table().get(fd)
        .map(|entry| entry.file().clone()).ok_or(Error::new(Errno::EBADF))?;
    crate::audit::read_begin(current_process.pid(), fd);
    let result = file.read(writer);
    crate::audit::read_end(current_process.pid());
    let read_len = result?;

    Ok(SyscallReturn(read_len as _))
}
