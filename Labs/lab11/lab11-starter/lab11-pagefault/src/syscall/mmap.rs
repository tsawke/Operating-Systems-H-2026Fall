use core::fmt::Debug;

use alloc::sync::Arc;
use ostd::mm::{FrameAllocOptions, PAGE_SIZE, PageFlags, Vaddr, io_util::HasVmReaderWriter};

use crate::{
    error::{Errno, Error, Result},
    fs::Inode,
    mm::{
        area::VmArea,
        fault::{AllocationPageFaultHandler, PageFaultContext, PageFaultHandler},
        mmap_permissions, page_end,
    },
    process::Process,
    syscall::SyscallReturn,
};

const MAP_PRIVATE: u32 = 0x02;
const MAP_FIXED: u32 = 0x10;
const MAP_ANONYMOUS: u32 = 0x20;

pub fn sys_mmap(
    vaddr: u64,
    length: u64,
    prot: u64,
    flags: u32,
    fd: u64,
    offset: u64,
    current_process: &Arc<Process>,
) -> Result<SyscallReturn> {
    let (addr, len) = (vaddr as usize, length as usize);
    if len == 0 || offset != 0 {
        return Err(Error::new(Errno::EINVAL));
    }
    let pages = page_end(0, len)? / PAGE_SIZE;
    let perms = mmap_permissions(prot as usize)?;
    if flags == MAP_PRIVATE | MAP_ANONYMOUS && addr == 0 {
        return mmap_anonymous(current_process, pages, perms);
    }
    if flags != MAP_PRIVATE | MAP_FIXED || addr == 0 || addr % PAGE_SIZE != 0 {
        return Err(Error::new(Errno::EINVAL));
    }
    page_end(addr, len)?;
    let fd = i32::try_from(fd as i64).map_err(|_| Error::new(Errno::EBADF))?;
    let file = current_process
        .file_table()
        .get(fd)
        .map(|entry| entry.file().clone())
        .ok_or(Error::new(Errno::EBADF))?;
    let inode = file.as_inode().ok_or(Error::new(Errno::EBADF))?;
    let handler = Arc::new(MMapInodeFaultHandler {
        base_vaddr: addr,
        inode,
    });
    current_process
        .memory_space()
        .add_area(VmArea::new_with_handler(addr, pages, perms, handler))?;
    Ok(SyscallReturn(addr as isize))
}

fn mmap_anonymous(process: &Process, pages: usize, perms: PageFlags) -> Result<SyscallReturn> {
    let memory = process.memory_space();
    let len = pages * PAGE_SIZE;
    let mut addr = PAGE_SIZE;
    loop {
        let end = page_end(addr, len).map_err(|_| Error::new(Errno::ENOMEM))?;
        match memory.overlap_end(&(addr..end)) {
            Some(next) => addr = next,
            None => break,
        }
    }
    let handler = Arc::new(AllocationPageFaultHandler);
    memory.add_area(VmArea::new_with_handler(addr, pages, perms, handler))?;
    Ok(SyscallReturn(addr as isize))
}

struct MMapInodeFaultHandler {
    base_vaddr: Vaddr,
    inode: Arc<dyn Inode>,
}

impl Debug for MMapInodeFaultHandler {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MMapInodeFaultHandler")
            .field("base_vaddr", &self.base_vaddr)
            .finish()
    }
}

impl PageFaultHandler for MMapInodeFaultHandler {
    fn handle_page_fault(&self, mut context: PageFaultContext<'_>) -> Result<()> {
        let page = context.missing_page()?;
        let frame = FrameAllocOptions::new()
            .zeroed(true)
            .alloc_frame()
            .map_err(|_| Error::new(Errno::ENOMEM))?;
        self.inode
            .read_at(page - self.base_vaddr, frame.writer().to_fallible())?;
        context.install_page(page, frame)
    }
}
