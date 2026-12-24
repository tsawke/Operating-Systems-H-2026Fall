use alloc::{collections::BTreeMap, string::String, sync::Arc, vec::Vec};
use core::time::Duration;
use ostd::{
    mm::{FallibleVmRead, VmReader, VmWriter},
    sync::Mutex,
};
use crate::{error::{Errno, Error, Result}, fs::{FileSystem, Inode, InodeMeta}};

pub struct RamInode {
    data: Mutex<Vec<u8>>,
}

impl RamInode {
    fn new() -> Self {
        Self { data: Mutex::new(Vec::new()) }
    }
}

impl Inode for RamInode {
    fn read_at(&self, offset: usize, mut writer: VmWriter) -> Result<usize> {
        let data = self.data.lock();
        if offset >= data.len() { return Ok(0); }
        match VmReader::from(&data[offset..]).read_fallible(&mut writer) {
            Ok(n) | Err((_, n @ 1..)) => Ok(n),
            Err(_) => Err(Error::new(Errno::EFAULT)),
        }
    }

    fn write_at(&self, offset: usize, mut reader: VmReader) -> Result<usize> {
        if !reader.has_remain() { return Ok(0); }
        let len = reader.remain();
        let end = offset.checked_add(len).ok_or(Error::new(Errno::EFBIG))?;
        let mut data = self.data.lock();
        let old_len = data.len();
        if end > old_len {
            data.try_reserve(end - old_len).map_err(|_| Error::new(Errno::ENOMEM))?;
            data.resize(end, 0);
        }
        let copy = reader.read_fallible(&mut VmWriter::from(&mut data[offset..end]));
        let copied = match copy { Ok(n) | Err((_, n)) => n };
        let committed_len = if copied == 0 { old_len } else { old_len.max(offset + copied) };
        data.truncate(committed_len);
        if copy.is_err() && copied == 0 { Err(Error::new(Errno::EFAULT)) } else { Ok(copied) }
    }

    fn size(&self) -> usize { self.data.lock().len() }

    fn metadata(&self) -> InodeMeta {
        InodeMeta { size: self.size(), atime: Duration::ZERO, mtime: Duration::ZERO, ctime: Duration::ZERO }
    }

    fn open(self: Arc<Self>, _name: String) -> Arc<dyn Inode> { self }
}

struct RamDirectory {
    entries: Mutex<BTreeMap<String, Arc<RamInode>>>,
}

impl Inode for RamDirectory {
    fn open(self: Arc<Self>, name: String) -> Arc<dyn Inode> {
        let mut entries = self.entries.lock();
        entries.entry(name).or_insert_with(|| Arc::new(RamInode::new())).clone()
    }

    fn read_at(&self, _: usize, _: VmWriter) -> Result<usize> {
        Err(Error::new(Errno::EISDIR))
    }

    fn write_at(&self, _: usize, _: VmReader) -> Result<usize> {
        Err(Error::new(Errno::EISDIR))
    }

    fn size(&self) -> usize { 0 }

    fn metadata(&self) -> InodeMeta {
        InodeMeta { size: 0, atime: Duration::ZERO, mtime: Duration::ZERO, ctime: Duration::ZERO }
    }
}

pub struct RamFS {
    root: Arc<RamDirectory>,
}

impl RamFS {
    pub fn new() -> Self {
        Self { root: Arc::new(RamDirectory { entries: Mutex::new(BTreeMap::new()) }) }
    }
}

impl FileSystem for RamFS {
    fn name(&self) -> &str { "ramfs" }
    fn root_inode(&self) -> Arc<dyn Inode> { self.root.clone() }
}
