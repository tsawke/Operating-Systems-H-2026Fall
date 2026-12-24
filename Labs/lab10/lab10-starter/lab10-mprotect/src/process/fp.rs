// 只模拟 libc 整数路径的双精度寄存器装入/保存；不跳过任意非法指令。
use super::Process;
use crate::syscall::user_mem;
use ostd::{arch::cpu::context::UserContext, user::UserContextApi};

pub fn emulate_memory(process: &Process, ctx: &mut UserContext) -> bool {
    let pc = ctx.instruction_pointer();
    let Ok(mut reader) = user_mem::reader(process, pc, 2) else { return false; };
    let Ok(half) = reader.read_val::<u16>() else { return false; };
    let h = u32::from(half);
    let q = h & 3;
    let f = (h >> 13) & 7;
    let (load, reg, base, offset, length) = if q != 3 {
        match (q, f) {
            (0, 1 | 5) => (f == 1, 8 + ((h >> 2) & 7), 8 + ((h >> 7) & 7),
                (((h >> 10) & 7) << 3 | ((h >> 5) & 3) << 6) as isize, 2),
            (2, 1) => (true, (h >> 7) & 31, 2,
                (((h >> 12) & 1) << 5 | ((h >> 5) & 3) << 3 | ((h >> 2) & 7) << 6) as isize, 2),
            (2, 5) => (false, (h >> 2) & 31, 2,
                (((h >> 10) & 7) << 3 | ((h >> 7) & 7) << 6) as isize, 2),
            _ => return false,
        }
    } else {
        let Ok(mut reader) = user_mem::reader(process, pc, 4) else { return false; };
        let Ok(word) = reader.read_val::<u32>() else { return false; };
        if (word >> 12) & 7 != 3 { return false; }
        match word & 0x7f {
            0x07 => (true, (word >> 7) & 31, (word >> 15) & 31, (word as i32 >> 20) as isize, 4),
            0x27 => {
                let imm = ((word >> 25) << 5) | ((word >> 7) & 31);
                (false, (word >> 20) & 31, (word >> 15) & 31, ((imm as i32) << 20 >> 20) as isize, 4)
            }
            _ => return false,
        }
    };
    let r = ctx.general_regs();
    let regs = [0,r.ra,r.sp,r.gp,r.tp,r.t0,r.t1,r.t2,r.s0,r.s1,r.a0,r.a1,r.a2,r.a3,r.a4,r.a5,
        r.a6,r.a7,r.s2,r.s3,r.s4,r.s5,r.s6,r.s7,r.s8,r.s9,r.s10,r.s11,r.t3,r.t4,r.t5,r.t6];
    let addr = regs[base as usize].wrapping_add_signed(offset);
    let mut fp = process.fp_regs.lock();
    if load {
        let Ok(mut src) = user_mem::reader(process, addr, 8) else { return false; };
        let Ok(value) = src.read_val::<u64>() else { return false; };
        fp[reg as usize] = value;
    } else {
        let Ok(mut dst) = user_mem::writer(process, addr, 8) else { return false; };
        if dst.write_val(&fp[reg as usize]).is_err() { return false; }
    }
    ctx.set_instruction_pointer(pc + length);
    true
}
