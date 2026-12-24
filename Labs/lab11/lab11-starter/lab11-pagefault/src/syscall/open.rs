use super::user_mem;
use crate::{
    error::{Errno, Error, Result},
    fs::{
        InodeType, ROOT,
        file_table::FileEntry,
        util::{FileInode, PathString},
    },
    process::Process,
    syscall::SyscallReturn,
};
use alloc::sync::Arc;

pub fn sys_openat(
    dfd: usize,
    path: usize,
    flags: usize,
    _mode: usize,
    process: &Arc<Process>,
) -> Result<SyscallReturn> {
    if dfd as i32 != -100 || flags & !(3 | 0x40 | 0x8000 | 0x80000) != 0 || flags & 3 == 3 {
        return Err(Error::new(Errno::EINVAL));
    }
    let name = user_mem::name(process, path)?;
    let mut path = PathString::new(name.clone());
    let root = ROOT.get().expect("initialized root").root_inode();
    if path.is_empty() {
        return Err(Error::new(Errno::EINVAL));
    }
    let inode = match path.lookup(root.as_ref()) {
        Err(error) if error.code() == Errno::ENOENT as i32 && flags & 0x40 != 0 => {
            PathString::new(name).create(root.as_ref(), InodeType::File)?
        }
        result => result?,
    };
    let file = Arc::new(FileInode::new(inode, flags & 3 != 1, flags & 3 != 0));
    Ok(SyscallReturn(
        process.file_table().insert(FileEntry::new(file)) as isize,
    ))
}
