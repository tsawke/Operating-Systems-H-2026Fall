//! 公开观察层，只观察 syscall 的进入、返回与父子退出，不实现 Eventfd。
use alloc::collections::BTreeMap;
use ostd::sync::Mutex;
use spin::Once;
use crate::{error::{Errno,Error,Result},syscall::SyscallReturn};
#[derive(Default)]
struct Child { parent:usize, fd:Option<i32>, active:Option<i32>, exits:u64, code:u32, reaps:u64 }
#[derive(Default)]
struct Audit { children:BTreeMap<usize,Child>, checked:u64, completed:u64 }
static DATA:Once<Mutex<Audit>>=Once::new();
fn data()-> &'static Mutex<Audit>{DATA.call_once(||Mutex::new(Audit::default()))}
pub fn root(){let _=data();}
pub fn fork(parent:usize,pid:usize){data().lock().children.insert(pid,Child{parent,..Child::default()});}
pub fn read_begin(pid:usize,fd:i32){if let Some(c)=data().lock().children.get_mut(&pid){c.active=Some(fd);}}
pub fn read_end(pid:usize){if let Some(c)=data().lock().children.get_mut(&pid){c.active=None;}}
pub fn stage(pid:usize,stage:usize,fd:usize)->Result<SyscallReturn>{
    let mut a=data().lock();
    match stage {
        1=>{let c=a.children.get_mut(&pid).ok_or(Error::new(Errno::EINVAL))?;c.fd=Some(fd as i32);}
        2=>{
            let rows:alloc::vec::Vec<_>=a.children.values().filter(|c|c.parent==pid).collect();
            if rows.len()!=2 || rows.iter().any(|c|c.fd.is_none() || c.active!=c.fd || c.exits!=0){
                ostd::early_println!("[A4] zero-count read returned before writer");
                return Err(Error::new(Errno::EINVAL));
            }
            a.checked+=1;
            ostd::early_println!("[A4] two reads pending; writer can run");
        }
        9=>a.completed+=1,
        _=>return Err(Error::new(Errno::EINVAL)),
    }
    Ok(SyscallReturn(0))
}
pub fn reap(parent:usize,pid:usize,code:u32){
    if let Some(c)=data().lock().children.get_mut(&pid){
        if c.parent==parent && c.code==code {c.reaps+=1;}
    }
}
pub fn exit(pid:usize,code:u32){
    let mut values=[0u64;16];
    {
        let mut a=data().lock();
        if let Some(c)=a.children.get_mut(&pid){c.exits+=1;c.code=code;return;}
        values[0]=1;values[1]=code as u64;values[2]=a.completed;values[3]=a.checked;
        values[4]=a.children.len() as u64;
        values[5]=a.children.values().filter(|c|c.exits==1 && c.code==0 && c.reaps==1).count() as u64;
    }
    proof(&values);
    ostd::arch::qemu::exit_qemu(if code==0 {ostd::arch::qemu::QemuExitCode::Success}else{ostd::arch::qemu::QemuExitCode::Failed});
}
#[inline(never)]
fn proof(values:&[u64;16]){core::hint::black_box(values);}
