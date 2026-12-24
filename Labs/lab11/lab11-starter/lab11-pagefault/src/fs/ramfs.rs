use alloc::{
    collections::btree_map::BTreeMap,
    string::{String, ToString},
    sync::Arc,
    vec::Vec,
};
use ostd::{
    mm::{FallibleVmRead, VmReader, VmWriter},
    sync::{Mutex, RwMutex},
};

use crate::error::{Errno, Error, Result};
use crate::fs::{Inode, InodeMeta, InodeType};

pub struct RamInode {
    inner: Inner,
    metadata: InodeMeta,
}

enum Inner {
    File(Mutex<Vec<u8>>),
    Directory(RwMutex<BTreeMap<String, Arc<RamInode>>>),
}

impl RamInode {
    fn new_file() -> Arc<Self> {
        Arc::new(RamInode {
            inner: Inner::File(Mutex::new(Vec::new())),
            metadata: InodeMeta {
                size: 0,
                atime: core::time::Duration::new(0, 0),
                mtime: core::time::Duration::new(0, 0),
                ctime: core::time::Duration::new(0, 0),
            },
        })
    }

    fn new_directory() -> Arc<Self> {
        Arc::new(RamInode {
            inner: Inner::Directory(RwMutex::new(BTreeMap::new())),
            metadata: InodeMeta {
                size: 0,
                atime: core::time::Duration::new(0, 0),
                mtime: core::time::Duration::new(0, 0),
                ctime: core::time::Duration::new(0, 0),
            },
        })
    }
}

impl Inode for RamInode {
    fn read_at(&self, offset: usize, mut writer: ostd::mm::VmWriter) -> Result<usize> {
        let Inner::File(data) = &self.inner else {
            return Err(Error::new(Errno::EISDIR));
        };

        let data = data.lock();
        if offset >= data.len() {
            return Ok(0);
        }

        let mut input = VmReader::from(&data[offset..]);
        match input.read_fallible(&mut writer) {
            Ok(n) | Err((_, n @ 1..)) => Ok(n),
            Err(_) => Err(Error::new(Errno::EFAULT)),
        }
    }

    fn write_at(&self, offset: usize, mut reader: VmReader) -> Result<usize> {
        let Inner::File(data) = &self.inner else {
            return Err(Error::new(Errno::EISDIR));
        };
        if !reader.has_remain() { return Ok(0); }
        let end = offset.checked_add(reader.remain()).ok_or(Error::new(Errno::EFBIG))?;
        let mut data = data.lock();
        let old_len = data.len();
        if end > old_len {
            data.try_reserve(end - old_len).map_err(|_| Error::new(Errno::ENOMEM))?;
            data.resize(end, 0);
        }
        let copy = reader.read_fallible(&mut VmWriter::from(&mut data[offset..end]));
        let n = match copy { Ok(n) | Err((_, n)) => n };
        data.truncate(if n == 0 { old_len } else { old_len.max(offset + n) });
        if copy.is_err() && n == 0 { Err(Error::new(Errno::EFAULT)) } else { Ok(n) }
    }

    fn size(&self) -> usize {
        match &self.inner {
            Inner::File(data) => data.lock().len(),
            Inner::Directory(_) => 12,
        }
    }

    fn metadata(&self) -> &InodeMeta {
        &self.metadata
    }

    fn lookup(&self, name: &str) -> Result<Arc<dyn Inode>> {
        let Inner::Directory(ref entries) = self.inner else {
            return Err(Error::new(Errno::ENOTDIR));
        };

        let entries = entries.read();
        let inode = entries.get(name).ok_or(Error::new(Errno::ENOENT))?;

        Ok(inode.clone())
    }

    fn create(&self, name: &str, type_: InodeType) -> Result<Arc<dyn Inode>> {
        let Inner::Directory(ref entries) = self.inner else {
            return Err(Error::new(Errno::ENOTDIR));
        };

        let inode = match type_ {
            InodeType::File => RamInode::new_file(),
            InodeType::Directory => RamInode::new_directory(),
            InodeType::SymbolLink => todo!(),
        };

        entries.write().insert(name.to_string(), inode.clone());

        Ok(inode)
    }

    fn read_link(&self) -> Result<String> {
        todo!()
    }

    fn write_link(&self, _target: &str) -> Result<()> {
        todo!()
    }

    fn typ(&self) -> InodeType {
        match &self.inner {
            Inner::Directory(_) => InodeType::Directory,
            Inner::File(_) => InodeType::File,
        }
    }
}

pub struct RamFS {
    root: Arc<RamInode>,
}

impl RamFS {
    pub fn new() -> Self {
        RamFS {
            root: RamInode::new_directory(),
        }
    }
}

impl crate::fs::FileSystem for RamFS {
    fn name(&self) -> &str {
        "ramfs"
    }

    fn root_inode(&self) -> Arc<dyn Inode> {
        self.root.clone()
    }
}
