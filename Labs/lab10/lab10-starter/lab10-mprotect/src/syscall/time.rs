use alloc::sync::Arc;
use ostd::{Pod, mm::Vaddr, timer::Jiffies};
use crate::{error::{Errno, Error, Result}, process::Process, syscall::SyscallReturn};

pub fn sys_clock_gettime(clockid: i32, addr: Vaddr, process: &Arc<Process>) -> Result<SyscallReturn> {
    if clockid != 1 { return Err(Error::new(Errno::EINVAL)); }
    let duration = Jiffies::elapsed().as_duration();
    let value = Timespec { sec: duration.as_secs() as i64, nsec: duration.subsec_nanos() as i64 };
    super::user_mem::writer(process, addr, size_of::<Timespec>())?.write_val(&value)
        .map_err(|_| Error::new(Errno::EFAULT))?;
    Ok(SyscallReturn(0))
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone, Pod)]
struct Timespec { sec: i64, nsec: i64 }
