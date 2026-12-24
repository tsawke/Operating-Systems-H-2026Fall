use crate::process::Process;
use alloc::sync::Arc;
use ostd::arch::cpu::context::UserContext;
use ostd::user::UserContextApi;
use riscv::register::scause::Exception;
use spin::Once;

const SYS_REG_BRK: usize = 1;
const SYS_REG_LOAD: usize = 2;

static BRK_CALLBACK: Once<usize> = Once::new();
static LOAD_CALLBACK: Once<usize> = Once::new();

fn register_callback(callback: &Once<usize>, address: usize) -> usize {
    let mut registered = false;
    callback.call_once(|| {
        registered = true;
        address
    });
    // The closure runs only for the first registration, even for address zero.
    usize::from(!registered)
}

pub fn handle_syscall(user_context: &mut UserContext, _process: &Arc<Process>) {
    let result = match user_context.a7() {
        SYS_REG_BRK => register_callback(&BRK_CALLBACK, user_context.a0()),
        SYS_REG_LOAD => register_callback(&LOAD_CALLBACK, user_context.a0()),
        _ => return,
    };
    user_context.set_a0(result);
    // OSTD already advances sepc past ecall before dispatching the syscall.
}

pub fn handle_exception(user_context: &mut UserContext, _process: &Arc<Process>) {
    let callback = match user_context.take_exception().map(|exception| exception.code) {
        Some(Exception::Breakpoint) => BRK_CALLBACK.get(),
        Some(Exception::LoadPageFault) => LOAD_CALLBACK.get(),
        _ => None,
    };

    if let Some(&address) = callback {
        user_context.set_instruction_pointer(address);
    } else {
        user_context.set_instruction_pointer(user_context.instruction_pointer() + 2);
    }
}
