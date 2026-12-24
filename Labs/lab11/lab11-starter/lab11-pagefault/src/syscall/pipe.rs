use alloc::sync::Arc;
use ostd::Pod;
use crate::{error::{Errno, Error, Result}, fs::{file_table::FileEntry, pipe::Pipe},
    process::Process, syscall::SyscallReturn};
use super::user_mem;

#[repr(C)]
#[derive(Clone, Copy, Pod)]
struct PipeFds { read_fd: i32, write_fd: i32 }

pub fn sys_pipe2(addr: usize, flags: i32, process: &Arc<Process>) -> Result<SyscallReturn> {
    if flags != 0 { return Err(Error::new(Errno::EINVAL)); }
    let mut user = user_mem::writer(process, addr, size_of::<PipeFds>())?;
    let (reader, writer) = Pipe::new_pair();
    let (read_fd, write_fd) = {
        let mut table = process.file_table();
        (table.insert(FileEntry::new(reader)), table.insert(FileEntry::new(writer)))
    };
    if user.write_val(&PipeFds { read_fd, write_fd }).is_err() {
        let mut table = process.file_table();
        let removed = (table.close(read_fd), table.close(write_fd));
        drop(table);
        drop(removed);
        return Err(Error::new(Errno::EFAULT));
    }
    Ok(SyscallReturn(0))
}
