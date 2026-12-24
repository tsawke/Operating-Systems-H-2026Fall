use alloc::sync::Arc;
use align_ext::AlignExt;
use log::debug;
use ostd::{
    Pod,
    mm::{PAGE_SIZE, PageFlags, Vaddr, vm_space::VmQueriedItem},
    task::disable_preempt,
};

use crate::error::{Errno, Error, Result};
use crate::process::{Process, USER_STACK_SIZE};
use crate::syscall::SyscallReturn;

const RLIM_INFINITY: u64 = u64::MAX;
const RLIMIT_STACK: i32 = 3;

#[derive(Debug, Clone, Copy, Pod)]
#[repr(C)]
pub struct RLimit64 {
    cur: u64,
    max: u64,
}

pub fn sys_prlimit64(
    pid: i32,
    resource: i32,
    new_limit: Vaddr,
    old_limit: Vaddr,
    current_process: &Arc<Process>,
) -> Result<SyscallReturn> {
    if pid != 0 || resource != RLIMIT_STACK || new_limit != 0 {
        return Err(Error::new(Errno::EINVAL));
    }

    debug!(
        "[SYS_PRLIMIT64] pid: {}, resource: {}, new_limit: {:#x}, old_limit: {:#x}",
        pid, resource, new_limit, old_limit
    );

    // TODO-1: Change the value according to the <https://man7.org/linux/man-pages/man2/getrlimit.2.html>
    // We only support RLIMIT_STACK for now (current process only)
    let rlim = RLimit64 {
        cur: USER_STACK_SIZE as u64,
        max: RLIM_INFINITY,
    };

    if old_limit != 0 {
        let end = old_limit
            .checked_add(core::mem::size_of::<RLimit64>())
            .filter(|end| *end <= 1usize << 38)
            .ok_or_else(|| Error::new(Errno::EFAULT))?;
        let guard = disable_preempt();
        let mut cursor = current_process
            .memory_space()
            .vm_space()
            .cursor(&guard, &(old_limit.align_down(PAGE_SIZE)..end.align_up(PAGE_SIZE)))
            .map_err(|_| Error::new(Errno::EFAULT))?;
        if !cursor.all(|(_, item)| {
            matches!(item, Some(VmQueriedItem::MappedRam { prop, .. }) if prop.flags.contains(PageFlags::W))
        }) {
            return Err(Error::new(Errno::EFAULT));
        }
        current_process
            .memory_space()
            .vm_space()
            .writer(old_limit, core::mem::size_of::<RLimit64>())
            .map_err(|_| Error::new(Errno::EFAULT))?
            .write_val(&rlim)
            .map_err(|_| Error::new(Errno::EFAULT))?;
    }

    Ok(SyscallReturn(0))
}
