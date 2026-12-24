use alloc::{
    collections::btree_map::BTreeMap,
    string::{String, ToString},
    sync::{Arc, Weak},
    vec::Vec,
};
use ostd::{
    mm::{FallibleVmRead, FallibleVmWrite, VmReader, VmWriter},
    sync::{Mutex, RwMutex},
};

use crate::error::{Errno, Error, Result};
use crate::fs::{Inode, InodeMeta, InodeType};

pub struct RamInode {
    inner: Inner,
    metadata: InodeMeta,
    self_ref: Weak<RamInode>,
}

enum Inner {
    File(Mutex<Vec<u8>>),
    Directory(RwMutex<BTreeMap<String, Arc<RamInode>>>),
    SymbolLink(Mutex<String>),
}

impl RamInode {
    fn new(inner: Inner) -> Arc<Self> {
        Arc::new_cyclic(|self_ref| RamInode {
            inner,
            metadata: InodeMeta {
                size: 0,
                atime: core::time::Duration::new(0, 0),
                mtime: core::time::Duration::new(0, 0),
                ctime: core::time::Duration::new(0, 0),
            },
            self_ref: self_ref.clone(),
        })
    }

    fn new_file() -> Arc<Self> {
        Self::new(Inner::File(Mutex::new(Vec::new())))
    }

    fn new_directory() -> Arc<Self> {
        Self::new(Inner::Directory(RwMutex::new(BTreeMap::new())))
    }

    fn new_symbol_link() -> Arc<Self> {
        Self::new(Inner::SymbolLink(Mutex::new(String::new())))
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

        let read_len = core::cmp::min(data.len() - offset, writer.avail());
        writer
            .write_fallible(&mut VmReader::from(
                &(*data.as_slice())[offset..offset + read_len],
            ))
            .unwrap();
        Ok(read_len)
    }

    fn write_at(&self, offset: usize, mut reader: ostd::mm::VmReader) -> Result<usize> {
        let Inner::File(data) = &self.inner else {
            return Err(Error::new(Errno::EISDIR));
        };

        let mut data = data.lock();
        if offset > data.len() {
            // Fill the gap with zeros
            data.resize(offset, 0);
        }

        // Expand the data vector if necessary
        if offset + reader.remain() > data.len() {
            data.resize(offset + reader.remain(), 0);
        }

        let write_len = core::cmp::min(data.len() - offset, reader.remain());
        reader
            .read_fallible(&mut VmWriter::from(
                &mut (*data.as_mut_slice())[offset..offset + write_len],
            ))
            .unwrap();
        Ok(write_len)
    }

    fn size(&self) -> usize {
        match &self.inner {
            Inner::File(data) => data.lock().len(),
            Inner::Directory(_) => 12,
            Inner::SymbolLink(target) => target.lock().len(),
        }
    }

    fn metadata(&self) -> &InodeMeta {
        &self.metadata
    }

    fn lookup(&self, name: &str) -> Result<Arc<dyn Inode>> {
        let Inner::Directory(ref entries) = self.inner else {
            return Err(Error::new(Errno::ENOTDIR));
        };

        if name.is_empty() || name == "." {
            return self.self_ref.upgrade().map(|inode| inode as Arc<dyn Inode>)
                .ok_or(Error::new(Errno::ENOENT));
        }

        let entries = entries.read();
        let inode = entries.get(name).ok_or(Error::new(Errno::ENOENT))?;

        Ok(inode.clone())
    }

    fn create(&self, name: &str, type_: InodeType) -> Result<Arc<dyn Inode>> {
        let Inner::Directory(ref entries) = self.inner else {
            return Err(Error::new(Errno::ENOTDIR));
        };

        if name.is_empty() || name == "." || name == ".." || name.contains('/') {
            return Err(Error::new(Errno::EINVAL));
        }
        let mut entries = entries.write();
        if entries.contains_key(name) {
            return Err(Error::new(Errno::EEXIST));
        }

        let inode = match type_ {
            InodeType::File => RamInode::new_file(),
            InodeType::Directory => RamInode::new_directory(),
            InodeType::SymbolLink => RamInode::new_symbol_link(),
        };

        entries.insert(name.to_string(), inode.clone());

        Ok(inode)
    }

    fn read_link(&self) -> Result<String> {
        match &self.inner {
            Inner::SymbolLink(target) => Ok(target.lock().clone()),
            _ => Err(Error::new(Errno::EINVAL)),
        }
    }

    fn write_link(&self, target: &str) -> Result<()> {
        match &self.inner {
            Inner::SymbolLink(stored) => {
                *stored.lock() = target.to_string();
                Ok(())
            }
            _ => Err(Error::new(Errno::EINVAL)),
        }
    }

    fn typ(&self) -> InodeType {
        match &self.inner {
            Inner::Directory(_) => InodeType::Directory,
            Inner::File(_) => InodeType::File,
            Inner::SymbolLink(_) => InodeType::SymbolLink,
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
