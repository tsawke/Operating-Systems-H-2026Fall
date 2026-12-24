use core::ffi::CStr;

use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec;
use log::debug;
use ostd::mm::{FallibleVmRead, Vaddr, VmWriter};

use crate::error::Result;
use crate::fs::util::PathString;
use crate::process::Process;
use crate::syscall::SyscallReturn;

pub fn sys_symlinkat(
    target_addr: Vaddr,
    dirfd: i32,
    linkpath_addr: Vaddr,
    current_process: &Arc<Process>,
) -> Result<SyscallReturn> {
    // The max file name: 255 bytes + 1(\0)
    const MAX_FILENAME_LENGTH: usize = 256;
    let mut buffer1 = vec![0u8; MAX_FILENAME_LENGTH];
    current_process
        .memory_space()
        .vm_space()
        .reader(target_addr, MAX_FILENAME_LENGTH)
        .unwrap()
        .read_fallible(&mut VmWriter::from(&mut buffer1 as &mut [u8]))
        .unwrap();

    let target = CStr::from_bytes_until_nul(&buffer1)
        .unwrap()
        .to_str()
        .unwrap();

    let mut buffer2 = vec![0u8; MAX_FILENAME_LENGTH];
    current_process
        .memory_space()
        .vm_space()
        .reader(linkpath_addr, MAX_FILENAME_LENGTH)
        .unwrap()
        .read_fallible(&mut VmWriter::from(&mut buffer2 as &mut [u8]))
        .unwrap();

    let linkpath = CStr::from_bytes_until_nul(&buffer2)
        .unwrap()
        .to_str()
        .unwrap();

    debug!(
        "[SYS_SYMLINKAT] oldname: {}, dirfd: {}, newname: {}",
        target, dirfd, linkpath
    );

    let inode = crate::fs::ROOT.get().unwrap().root_inode();

    let mut path_string = PathString::new(linkpath.to_string());
    let link_inode = path_string.create(inode.as_ref(), crate::fs::InodeType::SymbolLink)?;
    link_inode.write_link(target)?;

    Ok(SyscallReturn(0))
}
