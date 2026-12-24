use alloc::sync::Arc;
use ostd::{early_println, mm::{VmReader, VmWriter}, sync::Mutex};
use crate::{error::{Errno, Error, Result}, fs::{FileLike, Inode}, process::current_process};

pub struct FileInode {
    inode: Arc<dyn Inode>,
    offset: Mutex<usize>,
    readable: bool,
    writable: bool,
}

impl FileInode {
    pub fn new(inode: Arc<dyn Inode>, readable: bool, writable: bool) -> Self {
        Self { inode, offset: Mutex::new(0), readable, writable }
    }
}

impl FileLike for FileInode {
    fn read(&self, writer: VmWriter) -> Result<usize> {
        if !self.readable { return Err(Error::new(Errno::EBADF)); }
        let mut offset = self.offset.lock();
        let n = self.inode.read_at(*offset, writer)?;
        early_println!("[VFS] read pid={} offset={} bytes={}", current_process().pid(), *offset, n);
        *offset += n;
        Ok(n)
    }

    fn write(&self, reader: VmReader) -> Result<usize> {
        if !self.writable { return Err(Error::new(Errno::EBADF)); }
        let mut offset = self.offset.lock();
        let n = self.inode.write_at(*offset, reader)?;
        early_println!("[VFS] write pid={} offset={} bytes={}", current_process().pid(), *offset, n);
        *offset += n;
        Ok(n)
    }
}
