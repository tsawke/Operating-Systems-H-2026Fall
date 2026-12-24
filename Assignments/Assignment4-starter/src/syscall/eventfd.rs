use alloc::sync::Arc;
use log::debug;

use crate::error::Result;
use crate::fs::{eventfd::EventFd, file_table::FileEntry};
use crate::process::Process;
use crate::syscall::SyscallReturn;

pub fn sys_eventfd2(
    count: u64,
    flags: i32,
    current_process: &Arc<Process>,
) -> Result<SyscallReturn> {
    debug!("[SYS_EVENTFD2] count:{}, flags: {:x}", count, flags);

    let eventfd = Arc::new(EventFd::new(count, flags)?);
    let fd = current_process.file_table().insert(FileEntry::new(eventfd));

    Ok(SyscallReturn(fd as _))
}
