use alloc::{collections::vec_deque::VecDeque, string::String, sync::Arc, vec::Vec};

use crate::error::{Errno, Error, Result};
use crate::fs::{FileLike, Inode, InodeType};

pub struct FileInode {
    inode: Arc<dyn Inode>,
}

impl FileInode {
    pub fn new(inode: Arc<dyn Inode>) -> Self {
        Self { inode }
    }
}

impl FileLike for FileInode {
    fn read(&self, writer: ostd::mm::VmWriter) -> crate::error::Result<usize> {
        self.inode.read_at(0, writer)
    }

    fn write(&self, reader: ostd::mm::VmReader) -> crate::error::Result<usize> {
        self.inode.write_at(0, reader)
    }
}

#[derive(Debug)]
pub struct PathString {
    inner: String,
    location: usize,
}

impl PathString {
    pub fn new(mut s: String) -> Self {
        while s.starts_with('/') {
            s.remove(0);
        }

        while s.ends_with('/') {
            s.pop();
        }

        Self {
            inner: s,
            location: 0,
        }
    }

    pub fn lookup<'a>(&mut self, start: &'a dyn Inode) -> Result<Arc<dyn Inode>> {
        self.resolve(start, None)
    }

    pub fn create<'a>(&mut self, start: &'a dyn Inode, type_: InodeType) -> Result<Arc<dyn Inode>> {
        self.resolve(start, Some(type_))
    }

    fn resolve(&mut self, start: &dyn Inode, create: Option<InodeType>) -> Result<Arc<dyn Inode>> {
        const MAX_SYMLINKS: usize = 40;
        let mut pending: VecDeque<String> = self.by_ref().collect();
        let root = start.lookup(".")?;
        let mut current = root.clone();
        let mut parents: Vec<Arc<dyn Inode>> = Vec::new();
        let mut followed = 0;

        while let Some(name) = pending.pop_front() {
            if current.typ() != InodeType::Directory {
                return Err(Error::new(Errno::ENOTDIR));
            }
            if name == "." {
                continue;
            }
            if name == ".." {
                current = parents.pop().unwrap_or_else(|| root.clone());
                continue;
            }

            let last = pending.is_empty();
            if last && create.is_some_and(|typ| typ != InodeType::File) {
                return current.create(&name, create.unwrap());
            }
            let next = match current.lookup(&name) {
                Ok(inode) => inode,
                Err(error) if error.code == Errno::ENOENT && last && create.is_some() => {
                    return current.create(&name, create.unwrap());
                }
                Err(error) => return Err(error),
            };

            if next.typ() == InodeType::SymbolLink {
                followed += 1;
                if followed > MAX_SYMLINKS {
                    return Err(Error::new(Errno::ELOOP));
                }
                let target = next.read_link()?;
                if target.is_empty() {
                    return Err(Error::new(Errno::ENOENT));
                }
                if target.starts_with('/') {
                    current = root.clone();
                    parents.clear();
                }
                // A relative target starts in the directory containing the link.
                for part in target.split('/').filter(|part| !part.is_empty()).rev() {
                    pending.push_front(String::from(part));
                }
            } else {
                parents.push(current);
                current = next;
            }
        }

        if create.is_some_and(|typ| typ != InodeType::File) {
            return Err(Error::new(Errno::EEXIST));
        }
        Ok(current)
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn peek(&self) -> Option<String> {
        let bytes = self.inner.as_bytes();
        let mut start = self.location;
        while start < bytes.len() && bytes[start] == b'/' {
            start += 1;
        }
        if start >= bytes.len() {
            return None;
        }
        let mut next_location = start;
        while next_location < bytes.len() && bytes[next_location] != b'/' {
            next_location += 1;
        }
        let part = String::from(&self.inner[start..next_location]);
        Some(part)
    }
}

impl Iterator for PathString {
    type Item = String;

    fn next(&mut self) -> Option<Self::Item> {
        let bytes = self.inner.as_bytes();
        while self.location < bytes.len() && bytes[self.location] == b'/' {
            self.location += 1;
        }
        if self.location >= bytes.len() {
            return None;
        }
        let mut next_location = self.location;
        while next_location < bytes.len() && bytes[next_location] != b'/' {
            next_location += 1;
        }
        let part = String::from(&self.inner[self.location..next_location]);
        self.location = next_location + 1; // Skip the '/'
        Some(part)
    }
}

impl From<String> for PathString {
    fn from(s: String) -> Self {
        PathString::new(s)
    }
}
