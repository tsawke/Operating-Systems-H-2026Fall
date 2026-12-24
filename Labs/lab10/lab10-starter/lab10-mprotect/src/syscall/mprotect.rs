use alloc::sync::Arc;
use ostd::{
    mm::{tlb::TlbFlushOp, PageFlags, PAGE_SIZE},
    task::disable_preempt,
};

use crate::{
    error::{Errno, Error, Result},
    process::Process,
    syscall::SyscallReturn,
};

pub fn sys_mprotect(
    addr: usize,
    len: usize,
    prot: usize,
    process: &Arc<Process>,
) -> Result<SyscallReturn> {
    let memory = process.memory_space();
    let (range, perms) = memory.protection_request(addr, len, prot)?;
    if range.is_empty() {
        return Ok(SyscallReturn(0));
    }

    let mut updated = range.start..range.start;
    {
        let guard = disable_preempt();
        let mut cursor = memory.vm_space()
            .cursor_mut(&guard, &range)
            .map_err(|_| Error::new(Errno::EINVAL))?;
        while updated.end < range.end {
            let Some(page) = cursor.protect_next(PAGE_SIZE, |flags, _| {
                flags.remove(PageFlags::RWX);
                flags.insert(perms);
            }) else {
                break;
            };
            updated.end = page.end;
        }
        if !updated.is_empty() {
            let flusher = cursor.flusher();
            flusher.issue_tlb_flush(TlbFlushOp::for_range(updated.clone()));
            flusher.dispatch_tlb_flush();
            flusher.sync_tlb_flush();
        }
    }
    memory.record_protection(&updated, perms);
    if updated.end != range.end {
        return Err(Error::new(Errno::ENOMEM));
    }
    Ok(SyscallReturn(0))
}
