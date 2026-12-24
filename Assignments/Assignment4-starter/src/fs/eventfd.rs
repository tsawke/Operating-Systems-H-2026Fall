use ostd::{
    mm::{VmReader, VmWriter},
    sync::{Mutex, WaitQueue},
};

use crate::{
    error::{Errno, Error, Result},
    fs::FileLike,
};

const EFD_SEMAPHORE: i32 = 0x1;
const EFD_NONBLOCK: i32 = 0x800;
const EVENT_SIZE: usize = core::mem::size_of::<u64>();
const MAX_COUNTER: u64 = u64::MAX - 1;

pub struct EventFd {
    counter: Mutex<u64>,
    semaphore: bool,
    nonblocking: bool,
    readers: WaitQueue,
    writers: WaitQueue,
}

impl EventFd {
    pub fn new(count: u64, flags: i32) -> Result<Self> {
        if flags & !(EFD_SEMAPHORE | EFD_NONBLOCK) != 0 || count > MAX_COUNTER {
            return Err(Error::new(Errno::EINVAL));
        }

        Ok(Self {
            counter: Mutex::new(count),
            semaphore: flags & EFD_SEMAPHORE != 0,
            nonblocking: flags & EFD_NONBLOCK != 0,
            readers: WaitQueue::new(),
            writers: WaitQueue::new(),
        })
    }
}

impl FileLike for EventFd {
    fn read(&self, mut writer: VmWriter) -> Result<usize> {
        if writer.avail() < EVENT_SIZE {
            return Err(Error::new(Errno::EINVAL));
        }

        let result = self.readers.wait_until(|| {
            let mut counter = self.counter.lock();
            if *counter == 0 {
                return if self.nonblocking {
                    Some(Err(Error::new(Errno::EAGAIN)))
                } else {
                    None
                };
            }

            let value = if self.semaphore { 1 } else { *counter };
            if writer.write_val(&value).is_err() {
                return Some(Err(Error::new(Errno::EFAULT)));
            }
            *counter -= value;
            Some(Ok(EVENT_SIZE))
        });

        if result.is_ok() {
            self.writers.wake_all();
        }
        result
    }

    fn write(&self, mut reader: VmReader) -> Result<usize> {
        if reader.remain() < EVENT_SIZE {
            return Err(Error::new(Errno::EINVAL));
        }
        let value = reader
            .read_val::<u64>()
            .map_err(|_| Error::new(Errno::EFAULT))?;
        if value > MAX_COUNTER {
            return Err(Error::new(Errno::EINVAL));
        }

        let result = self.writers.wait_until(|| {
            let mut counter = self.counter.lock();
            if value > MAX_COUNTER - *counter {
                return if self.nonblocking {
                    Some(Err(Error::new(Errno::EAGAIN)))
                } else {
                    None
                };
            }

            *counter += value;
            Some(Ok(EVENT_SIZE))
        });

        if result.is_ok() && value != 0 {
            self.readers.wake_all();
        }
        result
    }
}
