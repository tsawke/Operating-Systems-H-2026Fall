use core::sync::atomic::{AtomicBool, Ordering};
use alloc::{string::String, sync::Arc};
use super::Inode;
use ostd::{early_print, mm::{FallibleVmRead, VmReader, VmWriter}, task::Task};
use crate::{console::read_byte, error::{Errno, Error, Result}};

pub trait FileLike: Sync + Send {
    fn read(&self, writer: VmWriter) -> Result<usize>;
    fn write(&self, reader: VmReader) -> Result<usize>;
    fn as_inode(&self) -> Option<Arc<dyn Inode>> { None }
}

pub struct Stdin;
static AFTER_CR: AtomicBool = AtomicBool::new(false);

impl FileLike for Stdin {
    fn read(&self, mut buf: VmWriter) -> Result<usize> {
        let mut count = 0;
        while buf.has_avail() {
            let Some(mut byte) = read_byte() else { Task::yield_now(); continue; };
            if AFTER_CR.swap(false, Ordering::Relaxed) && byte == b'\n' { continue; }
            if byte == 4 { break; }
            if byte == b'\r' {
                AFTER_CR.store(true, Ordering::Relaxed);
                byte = b'\n';
            }
            if buf.write_val(&byte).is_err() {
                return if count == 0 { Err(Error::new(Errno::EFAULT)) } else { Ok(count) };
            }
            count += 1;
            early_print!("{}", byte as char);
            if byte == b'\n' { break; }
        }
        Ok(count)
    }

    fn write(&self, _: VmReader) -> Result<usize> { Err(Error::new(Errno::EBADF)) }
}

fn console_write(mut reader: VmReader) -> Result<usize> {
    let mut total = 0;
    let mut bytes = [0u8; 1024];
    while reader.has_remain() {
        let result = reader.read_fallible(&mut VmWriter::from(&mut bytes[..]));
        let copied = match result { Ok(n) | Err((_, n)) => n };
        early_print!("{}", String::from_utf8_lossy(&bytes[..copied]));
        total += copied;
        if result.is_err() {
            return if total == 0 { Err(Error::new(Errno::EFAULT)) } else { Ok(total) };
        }
    }
    Ok(total)
}

pub struct Stdout;
pub struct Stderr;

impl FileLike for Stdout {
    fn read(&self, _: VmWriter) -> Result<usize> { Err(Error::new(Errno::EBADF)) }
    fn write(&self, reader: VmReader) -> Result<usize> { console_write(reader) }
}

impl FileLike for Stderr {
    fn read(&self, _: VmWriter) -> Result<usize> { Err(Error::new(Errno::EBADF)) }
    fn write(&self, reader: VmReader) -> Result<usize> { console_write(reader) }
}
