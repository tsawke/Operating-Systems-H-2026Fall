use alloc::sync::Arc;
use crate::{
    error::{Errno, Error, Result},
    fs::{ROOT, file_table::FileEntry, util::FileInode},
    process::Process,
    syscall::SyscallReturn,
};
use super::user_mem;

pub fn sys_openat(dfd: usize, path: usize, flags: usize, _mode: usize,
    process: &Arc<Process>) -> Result<SyscallReturn> {
    // 平坦根目录。允许 libc 传来的 O_LARGEFILE 与 O_CLOEXEC，课程不实现 exec 关闭标记。
    if dfd as i32 != -100 || flags & !(3 | 0x40 | 0x8000 | 0x80000) != 0 || flags & 3 == 3 {
        return Err(Error::new(Errno::EINVAL));
    }
    let name = user_mem::name(process, path)?;
    if name.contains('/') || name == "." || name == ".." {
        return Err(Error::new(Errno::EINVAL));
    }
    let inode = ROOT.get().expect("initialized root").root_inode().open(name);
    let file = Arc::new(FileInode::new(inode, flags & 3 != 1, flags & 3 != 0));
    Ok(SyscallReturn(process.file_table().insert(FileEntry::new(file)) as isize))
}
