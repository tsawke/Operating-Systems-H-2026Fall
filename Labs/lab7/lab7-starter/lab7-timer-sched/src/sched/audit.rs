//! 观察真实 Entity 和 Tick 行为；不计算 PID 策略，不逐 Tick 打印。
use alloc::{collections::BTreeMap, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use ostd::sync::SpinLock;
use spin::Once;

#[derive(Default)]
pub struct Metrics {
    slice: AtomicUsize, min: AtomicUsize, max: AtomicUsize,
    enq: AtomicUsize, wake: AtomicUsize, ticks: AtomicUsize,
    exp: AtomicUsize, switches: AtomicUsize, picks: AtomicUsize,
    waits: AtomicUsize, yields: AtomicUsize, exits: AtomicUsize,
    first_span: AtomicUsize, bad_span: AtomicUsize,
}
static TABLE: Once<SpinLock<BTreeMap<usize, Arc<Metrics>>>> = Once::new();
pub fn register(pid: usize, slice: usize, wake: bool) -> Arc<Metrics> {
    let table = TABLE.call_once(|| SpinLock::new(BTreeMap::new()));
    let metrics = table.disable_irq().lock().entry(pid).or_default().clone();
    metrics.slice.store(slice, Relaxed);
    if metrics.enq.fetch_add(1, Relaxed) == 0 { metrics.min.store(slice, Relaxed); }
    metrics.min.fetch_min(slice, Relaxed);
    metrics.max.fetch_max(slice, Relaxed);
    if wake { metrics.wake.fetch_add(1, Relaxed); }
    metrics
}
impl Metrics {
    pub fn tick(&self) { self.ticks.fetch_add(1, Relaxed); }
    pub fn expire(&self, span: usize, slice: usize) {
        if self.exp.fetch_add(1, Relaxed) == 0 { self.first_span.store(span, Relaxed); }
        if span != slice { self.bad_span.fetch_add(1, Relaxed); }
    }
    pub fn switched(&self) { self.switches.fetch_add(1, Relaxed); }
    pub fn picked(&self) { self.picks.fetch_add(1, Relaxed); }
    pub fn waited(&self) { self.waits.fetch_add(1, Relaxed); }
    pub fn yielded(&self) { self.yields.fetch_add(1, Relaxed); }
    pub fn exited(&self) { self.exits.fetch_add(1, Relaxed); }
}
pub fn dump() {
    let Some(table) = TABLE.get() else { return; };
    let rows: Vec<_> = table.disable_irq().lock().iter().map(|(p,m)| (*p,m.clone())).collect();
    for (pid, m) in rows {
        ostd::early_println!("[S] pid={} slice={} min={} max={} enq={} wake={} ticks={} exp={} switches={} picks={} wait={} yield={} exit={} first_span={} bad_span={}",
            pid, m.slice.load(Relaxed), m.min.load(Relaxed), m.max.load(Relaxed), m.enq.load(Relaxed),
            m.wake.load(Relaxed), m.ticks.load(Relaxed), m.exp.load(Relaxed), m.switches.load(Relaxed),
            m.picks.load(Relaxed), m.waits.load(Relaxed), m.yields.load(Relaxed), m.exits.load(Relaxed),
            m.first_span.load(Relaxed), m.bad_span.load(Relaxed));
    }
}
