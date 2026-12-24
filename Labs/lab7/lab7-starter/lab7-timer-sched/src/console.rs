use ostd::mm::{Frame, FrameAllocOptions, HasPaddr, io_util::HasVmReaderWriter};
use spin::Once;

static BUFFER: Once<Frame<()>> = Once::new();

pub fn read_byte() -> Option<u8> {
    let frame = BUFFER.call_once(|| FrameAllocOptions::new().alloc_frame().unwrap());
    let addr = frame.paddr();
    let ret = sbi_rt::console_read(sbi_rt::Physical::new(1, addr & 0xffff_ffff, addr >> 32));
    if ret.is_ok() {
        if ret.value == 0 { return None; }
        return Some(frame.reader().read_val::<u8>().unwrap());
    }
    // 对未提供 DBCN 的固件回退到 legacy；已测两台机器均可使用 DBCN。
    #[allow(deprecated)]
    let value = sbi_rt::legacy::console_getchar();
    if value == usize::MAX { None } else { Some(value as u8) }
}
