use alloc::sync::Arc;
use ostd::{Pod, mm::Vaddr, timer::Jiffies};
use crate::{error::{Errno, Error, Result}, process::Process, syscall::SyscallReturn};

pub fn sys_clock_gettime(clockid: i32, addr: Vaddr, process: &Arc<Process>) -> Result<SyscallReturn> {
    if clockid != 1 { return Err(Error::new(Errno::EINVAL)); }
    // OSTD 的底层 copy 在 Debug 中先检查空指针；不能把 NULL 交给它。
    if addr == 0 { return Err(Error::new(Errno::EFAULT)); }
    let duration = Jiffies::elapsed().as_duration();
    let value = Timespec { sec: duration.as_secs() as i64, nsec: duration.subsec_nanos() as i64 };
    process.memory_space().vm_space().writer(addr, size_of::<Timespec>())
        .map_err(|_| Error::new(Errno::EFAULT))?.write_val(&value)
        .map_err(|_| Error::new(Errno::EFAULT))?;
    Ok(SyscallReturn(0))
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone, Pod)]
struct Timespec { sec: i64, nsec: i64 }
