//! 准备性异常观察。只有已登记的同一进程、存储位置、目标地址和写页故障才被接受。
use alloc::{collections::BTreeMap, sync::Arc};
use ostd::{mm::{PAGE_SIZE, PageFlags}, sync::Mutex};
use spin::Once;

use crate::{
    error::{Errno, Error, Result},
    process::Process,
    syscall::SyscallReturn,
};

struct Expected {
    address: usize,
    pc: usize,
    phase: usize,
}

static EXPECTED: Once<Mutex<BTreeMap<usize, Expected>>> = Once::new();
fn expected() -> &'static Mutex<BTreeMap<usize, Expected>> {
    EXPECTED.call_once(|| Mutex::new(BTreeMap::new()))
}

pub fn stage(args: [usize; 6], process: &Arc<Process>) -> Result<SyscallReturn> {
    let memory = process.memory_space();
    match args[0] {
        1 => {
            let (address, pc, phase) = (args[1], args[2], args[3]);
            if !memory.contains_user_range(address, 1, PageFlags::R)
                || !memory.contains_user_range(pc, 4, PageFlags::X)
            {
                return Err(Error::new(Errno::EFAULT));
            }
            if expected().lock().insert(process.pid(), Expected { address, pc, phase }).is_some() {
                return Err(Error::new(Errno::EINVAL));
            }
            ostd::early_println!("[L10 ARM] pid={} phase={} addr={:#x} pc={:#x}",
                process.pid(), phase, address, pc);
        }
        2 => {
            let (range, flags) = memory.protection_request(args[1], args[2], args[3])?;
            if !memory.permissions_match(&range, flags) {
                ostd::early_println!("[L10 CHECK] permissions or metadata mismatch");
                return Err(Error::new(Errno::EINVAL));
            }
            ostd::early_println!("[L10 CHECK] pid={} start={:#x} end={:#x} prot={}",
                process.pid(), range.start, range.end, args[3]);
        }
        _ => return Err(Error::new(Errno::EINVAL)),
    }
    Ok(SyscallReturn(0))
}

pub fn matched(process: &Process, store_fault: bool, address: usize, pc: usize) -> bool {
    let Some(record) = expected().lock().remove(&process.pid()) else { return false; };
    let base = address / PAGE_SIZE * PAGE_SIZE;
    let valid = store_fault && record.address == address && record.pc == pc
        && process.memory_space().permissions_match(&(base..base + PAGE_SIZE), PageFlags::R);
    if valid {
        ostd::early_println!("[L10 EXPECTED] pid={} phase={} addr={:#x} pc={:#x} kind=StorePageFault",
            process.pid(), record.phase, address, pc);
    }
    valid
}

pub fn clear(pid: usize) {
    expected().lock().remove(&pid);
}
