use alloc::sync::Arc;
use ostd::arch::cpu::context::UserContext;
use crate::{error::Result, process::Process, syscall::SyscallReturn};
use super::user_mem;

pub fn sys_execve(path: usize, _argv: usize, _envp: usize,
    process: &Arc<Process>, context: &mut UserContext) -> Result<SyscallReturn> {
    let name = user_mem::name(process, path)?;
    let binary = crate::progs::lookup_progs(&name)?;
    *context = process.exec(binary);
    Ok(SyscallReturn(0))
}
