use alloc::{sync::Arc, vec, vec::Vec};
use core::sync::atomic::{AtomicUsize, Ordering};
use ostd::{early_println, mm::{FallibleVmRead, VmReader, VmWriter}, sync::{Mutex, WaitQueue}};
use crate::{error::{Errno, Error, Result}, fs::FileLike, process::current_process};

const CAPACITY: usize = 65536;
static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

pub struct PipeReader { pipe: Arc<Pipe> }
pub struct PipeWriter { pipe: Arc<Pipe> }

pub struct Pipe {
    id: usize,
    state: Mutex<State>,
    readable: WaitQueue,
    writable: WaitQueue,
}

struct State {
    buffer: Vec<u8>,
    head: usize,
    used: usize,
    reader_open: bool,
    writer_open: bool,
}

impl Pipe {
    pub fn new_pair() -> (Arc<PipeReader>, Arc<PipeWriter>) {
        let pipe = Arc::new(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            state: Mutex::new(State {
                buffer: vec![0; CAPACITY], head: 0, used: 0,
                reader_open: true, writer_open: true,
            }),
            readable: WaitQueue::new(),
            writable: WaitQueue::new(),
        });
        (Arc::new(PipeReader { pipe: pipe.clone() }), Arc::new(PipeWriter { pipe }))
    }

    fn event(&self, event: &str, side: &str, bytes: usize) {
        early_println!("[PIPE] {} {} id={} pid={} bytes={}", event, side, self.id, current_process().pid(), bytes);
    }
}

impl Drop for PipeReader {
    fn drop(&mut self) {
        self.pipe.state.lock().reader_open = false;
        self.pipe.writable.wake_all();
    }
}

impl Drop for PipeWriter {
    fn drop(&mut self) {
        self.pipe.state.lock().writer_open = false;
        self.pipe.readable.wake_all();
    }
}

fn progress_or_fault(count: usize, failed: bool) -> Result<usize> {
    if failed && count == 0 { Err(Error::new(Errno::EFAULT)) } else { Ok(count) }
}

impl FileLike for PipeReader {
    fn read(&self, mut writer: VmWriter) -> Result<usize> {
        if !writer.has_avail() { return Ok(0); }
        let mut waiting = false;
        let mut state = self.pipe.readable.wait_until(|| {
            let state = self.pipe.state.lock();
            if state.used != 0 || !state.writer_open { return Some(state); }
            if !waiting { self.pipe.event("wait", "read", 0); waiting = true; }
            None
        });
        let limit = state.used.min(writer.avail());
        let mut count = 0;
        let mut failed = false;
        while count < limit {
            let head = state.head;
            let chunk = (limit - count).min(CAPACITY - head);
            let result = VmReader::from(&state.buffer[head..head + chunk]).read_fallible(&mut writer);
            let copied = match result { Ok(n) | Err((_, n)) => n };
            state.head = (head + copied) % CAPACITY;
            state.used -= copied;
            count += copied;
            if result.is_err() { failed = true; break; }
        }
        drop(state);
        if count != 0 { self.pipe.writable.wake_all(); }
        if waiting { self.pipe.event("resume", "read", count); }
        progress_or_fault(count, failed)
    }

    fn write(&self, _: VmReader) -> Result<usize> { Err(Error::new(Errno::EBADF)) }
}

impl FileLike for PipeWriter {
    fn read(&self, _: VmWriter) -> Result<usize> { Err(Error::new(Errno::EBADF)) }

    fn write(&self, mut reader: VmReader) -> Result<usize> {
        if !reader.has_remain() { return Ok(0); }
        let mut waiting = false;
        let mut state = self.pipe.writable.wait_until(|| {
            let state = self.pipe.state.lock();
            if state.used < CAPACITY || !state.reader_open { return Some(state); }
            if !waiting { self.pipe.event("wait", "write", 0); waiting = true; }
            None
        });
        if !state.reader_open {
            drop(state);
            if waiting { self.pipe.event("resume", "write", 0); }
            return Err(Error::new(Errno::EPIPE));
        }
        let limit = (CAPACITY - state.used).min(reader.remain());
        let mut count = 0;
        let mut failed = false;
        while count < limit {
            let tail = (state.head + state.used) % CAPACITY;
            let chunk = (limit - count).min(CAPACITY - tail);
            let result = reader.read_fallible(&mut VmWriter::from(&mut state.buffer[tail..tail + chunk]));
            let copied = match result { Ok(n) | Err((_, n)) => n };
            state.used += copied;
            count += copied;
            if result.is_err() { failed = true; break; }
        }
        drop(state);
        if count != 0 { self.pipe.readable.wake_all(); }
        if waiting { self.pipe.event("resume", "write", count); }
        progress_or_fault(count, failed)
    }
}
