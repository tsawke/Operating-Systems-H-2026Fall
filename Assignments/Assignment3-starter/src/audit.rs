//! 教师/学生共用观察层：记录实际调用、Tick 决策和进程生命周期，不实现答案。
use alloc::{collections::BTreeMap, sync::Arc};
use ostd::{cpu::CpuId,sync::SpinLock,task::{Task,scheduler::{Scheduler,LocalRunQueue,EnqueueFlags,UpdateFlags}}};
use crate::process::Process;
use spin::Once;
use core::sync::atomic::{AtomicUsize,Ordering};
static RUNNABLE:AtomicUsize=AtomicUsize::new(0);
#[derive(Default)]
struct Row { parent:usize,want:usize,registered:u64,exits:u64,code:u64,reaps:u64,calls:u64,start:u64,elapsed:u64,active:bool,progress:u64,ok:u64,used:u64,warm:bool,quanta:u64,min:u64,max:u64,switches:u64,done:u64,count:u64,measure:bool,pending:bool }
#[derive(Default)]
struct Audit { rows:BTreeMap<usize,Row>,invalid:u64 }
static DATA:Once<SpinLock<Audit>>=Once::new();
fn data()-> &'static SpinLock<Audit>{DATA.call_once(||SpinLock::new(Audit::default()))}
fn ms()->u64 { ostd::timer::Jiffies::elapsed().as_duration().as_millis() as u64 }
pub fn fork(parent:usize,pid:usize){let mut a=data().disable_irq().lock();if a.rows.contains_key(&pid){a.invalid+=1;}a.rows.insert(pid,Row{parent,measure:true,..Row::default()});}
pub fn exit(pid:usize,code:u32){if let Some(r)=data().disable_irq().lock().rows.get_mut(&pid){r.exits+=1;r.code=code as u64;}}
pub fn reap(parent:usize,pid:usize){let mut a=data().disable_irq().lock();if let Some(r)=a.rows.get_mut(&pid){if r.parent!=parent {a.invalid+=1;}else{r.reaps+=1;}}else{a.invalid+=1;}}
pub fn register(parent:usize,pid:usize,want:usize){let mut a=data().disable_irq().lock();if let Some(r)=a.rows.get_mut(&pid){if r.parent!=parent{a.invalid+=1;}else{r.want=want;r.registered+=1;}}else{a.invalid+=1;}}
pub fn timer_begin(pid:usize,request:usize){let now=ms();let mut a=data().disable_irq().lock();if let Some(r)=a.rows.get_mut(&pid){r.calls+=1;if r.want!=0 && r.want!=request {a.invalid+=1;return;}r.start=now;r.active=true;}else{a.invalid+=1;}}
pub fn timer_end(pid:usize,ret:isize){let now=ms();if let Some(r)=data().disable_irq().lock().rows.get_mut(&pid){r.elapsed=now-r.start;r.active=false;r.ok=(ret==0) as u64;}}
pub fn progress(pid:usize){let now=ms();for r in data().disable_irq().lock().rows.values_mut(){if r.parent==pid && r.active && now<r.start+r.want as u64{r.progress+=1;}}}
pub fn setting(pid:usize){if let Some(r)=data().disable_irq().lock().rows.get_mut(&pid){r.used=0;r.warm=false;}}
pub fn done(pid:usize,count:usize){if let Some(r)=data().disable_irq().lock().rows.get_mut(&pid){r.done+=1;r.count=count as u64;r.measure=false;}}
pub fn finish(kind:usize){
    let mut values=[0u64;128];
    {let a=data().disable_irq().lock();values[0]=kind as u64;values[1]=a.invalid;values[2]=a.rows.len() as u64;values[3]=ostd::timer::TIMER_FREQ;
    for (i,(pid,r)) in a.rows.iter().take(6).enumerate(){let row=[*pid as u64,r.parent as u64,r.want as u64,r.registered,r.exits,r.code,r.reaps,r.calls,r.elapsed,r.progress,r.ok,r.quanta,r.min,r.max,r.switches,r.done,r.count];values[4+i*17..4+(i+1)*17].copy_from_slice(&row);}}
    proof(&values);
}
#[inline(never)]
fn proof(values:&[u64;128]){core::hint::black_box(values);}
fn pid(t:&Arc<Task>)->usize {t.data().downcast_ref::<Arc<Process>>().map(|p|p.pid()).unwrap_or(0)}
pub struct Observed<S>(pub S);
struct ObservedQueue<'a>{inner:&'a mut dyn LocalRunQueue<Task>}
impl<S:Scheduler<Task>> Scheduler<Task> for Observed<S>{
 fn enqueue(&self,t:Arc<Task>,f:EnqueueFlags)->Option<CpuId>{let _irq=ostd::irq::disable_local();RUNNABLE.fetch_add(1,Ordering::Relaxed);self.0.enqueue(t,f)}
 fn local_rq_with(&self,f:&mut dyn FnMut(&dyn LocalRunQueue<Task>)){self.0.local_rq_with(f)}
 fn mut_local_rq_with(&self,f:&mut dyn FnMut(&mut dyn LocalRunQueue<Task>)){self.0.mut_local_rq_with(&mut |q|f(&mut ObservedQueue{inner:q}));}
}
impl LocalRunQueue for ObservedQueue<'_>{
 fn current(&self)->Option<&Arc<Task>>{self.inner.current()}
 fn update_current(&mut self,flags:UpdateFlags)->bool{
  // 启动阶段队列已选出任务但CPU尚未切入时，不能调用答案的 current_process。
  if flags==UpdateFlags::Tick && Task::current().is_none(){return false;}
  let p=self.inner.current().map(pid).unwrap_or(0);
  let decision=self.inner.update_current(flags);
  if let Some(r)=data().disable_irq().lock().rows.get_mut(&p){
   if flags==UpdateFlags::Tick && r.measure {r.used+=1;if decision {if r.warm {r.quanta+=1;if r.min==0||r.used<r.min{r.min=r.used;}r.max=r.max.max(r.used);}r.warm=true;r.used=0;r.pending=true;}}
   else if flags!=UpdateFlags::Tick {r.used=0;r.warm=false;r.pending=false;}
  }
  // 原脚手架在唯一任务 yield 时仍返回 true；OSTD 随后 pick_next 会 unwrap None。
  // 空候选队列只保留当前任务，不替答案计算时间片或制造抢占。
  decision && (RUNNABLE.load(Ordering::Relaxed)>1 || self.inner.current().is_none())
 }
 fn dequeue_current(&mut self)->Option<Arc<Task>>{let t=self.inner.dequeue_current();if t.is_some(){RUNNABLE.fetch_sub(1,Ordering::Relaxed);}t}
 fn try_pick_next(&mut self)->Option<&Arc<Task>>{
  let old=self.inner.current().map(pid).unwrap_or(0);
  let next=self.inner.try_pick_next();let new=next.map(pid).unwrap_or(0);
  if old!=new {if let Some(r)=data().disable_irq().lock().rows.get_mut(&old){if r.pending{r.switches+=1;r.pending=false;}}}
  next
 }
}
