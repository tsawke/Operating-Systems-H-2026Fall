use alloc::{string::String, vec::Vec};
use ostd::mm::{PageFlags, VmReader, VmWriter};
use crate::{error::{Errno, Error, Result}, process::Process};

pub fn reader(process: &Process, addr: usize, len: usize) -> Result<VmReader<'_>> {
    let memory = process.memory_space();
    memory.ensure_user_range(process, addr, len, PageFlags::R)?;
    memory.vm_space().reader(addr, len).map_err(|_| Error::new(Errno::EFAULT))
}

pub fn writer(process: &Process, addr: usize, len: usize) -> Result<VmWriter<'_>> {
    let memory = process.memory_space();
    memory.ensure_user_range(process, addr, len, PageFlags::W)?;
    memory.vm_space().writer(addr, len).map_err(|_| Error::new(Errno::EFAULT))
}

pub fn name(process: &Process, addr: usize) -> Result<String> {
    let mut bytes = Vec::new();
    for offset in 0..256 {
        let ptr = addr.checked_add(offset).ok_or(Error::new(Errno::EFAULT))?;
        let byte = reader(process, ptr, 1)?.read_val::<u8>().map_err(|_| Error::new(Errno::EFAULT))?;
        if byte == 0 {
            if bytes.is_empty() { return Err(Error::new(Errno::ENOENT)); }
            return String::from_utf8(bytes).map_err(|_| Error::new(Errno::EINVAL));
        }
        bytes.push(byte);
    }
    Err(Error::new(Errno::ENAMETOOLONG))
}
