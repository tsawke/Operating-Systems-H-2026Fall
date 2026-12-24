use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use align_ext::AlignExt;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use ostd::arch::cpu::context::UserContext;
use ostd::arch::qemu::{QemuExitCode, exit_qemu};
use ostd::early_println;
use ostd::mm::{
    CachePolicy, FrameAllocOptions, PAGE_SIZE, PageFlags, PageProperty, Vaddr, VmIo, VmSpace,
};
use ostd::task::{Task, TaskOptions, disable_preempt};
use ostd::user::{ReturnReason, UserContextApi, UserMode};
use spin::Once;


pub struct Process {
    // ======================== Basic info of process ===============================
    /// The id of this process.
    pid: Pid,
    /// Process state
    status: AtomicU64,
    /// The threads of this process
    task: Once<Arc<Task>>,
    // TODO-1.1: Add the name of the process, use the name passed in from `Process::new()`.
    name: String,

    // ======================== Memory management ===============================
    vm_space: Arc<VmSpace>,
    entry_point: Vaddr,
}

impl Process {
    pub fn new(user_prog_bin: &[u8], name: &str) -> Arc<Self> {
        let entry_point = elf_entry(user_prog_bin);
        early_println!("LAB4 ELF entry = {:#x}", entry_point);
        let vm_space = Arc::new(create_vm_space(user_prog_bin));
        vm_space.activate();

        let process = Arc::new(Process {
            pid: alloc_pid(),
            status: AtomicU64::new(Status::Uninit as u64),
            task: Once::new(),
            name: name.to_string(),
            vm_space,
            entry_point,
        });

        let task = create_user_task(&process);

        process.task.call_once(|| task);
        process
            .status
            .store(Status::Runnable as u64, Ordering::SeqCst);

        process
    }

    pub fn run(&self) {
        self.task.get().unwrap().run();
    }

    pub fn vm_space(&self) -> &Arc<VmSpace> {
        &self.vm_space
    }

    pub fn pid(&self) -> Pid {
        self.pid
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn exit(&self) {
        self.status.store(Status::Zombie as u64, Ordering::SeqCst);
    }

    pub fn is_zombie(&self) -> bool {
        self.status.load(Ordering::SeqCst) == Status::Zombie as u64
    }
}

#[repr(u64)]
enum Status {
    Uninit = 0,
    Runnable = 1,
    Zombie = 2,
}

fn create_user_task(process: &Arc<Process>) -> Arc<Task> {
    fn user_task() {
        let process = current_process();

        let mut user_mode = {
            let user_ctx = create_user_context(process.entry_point);
            UserMode::new(user_ctx)
        };

        loop {
            let return_reason = user_mode.execute(|| false);
            let user_context = user_mode.context_mut();
            match return_reason {
                ReturnReason::UserException => {
                    // Exit on any user exception
                    let exception = user_context.take_exception().unwrap();
                    early_println!(
                        "Process {} killed by exception: {:#x?}",
                        process.pid,
                        exception
                    );
                    exit_qemu(QemuExitCode::Success);
                }
                ReturnReason::UserSyscall => {
                    crate::syscall::handle_syscall(user_context, &process);
                    // TODO-2.2: Check if the process is Zombie, if so, call the QEMU exit function here.
                    if process.is_zombie() {
                        early_println!(
                            "Process {} ({}) is Zombie, exiting QEMU",
                            process.pid,
                            process.name
                        );
                        exit_qemu(QemuExitCode::Success);
                    }
                }
                ReturnReason::KernelEvent => unreachable!(),
            }
        }
    }

    Arc::new(
        TaskOptions::new(user_task)
            .data(process.clone())
            .build()
            .unwrap(),
    )
}

fn create_user_context(entry_point: Vaddr) -> UserContext {
    let mut user_ctx = UserContext::default();
    user_ctx.set_instruction_pointer(entry_point);
    user_ctx
}

// This only reads the entry of the lab's ELF64 little-endian RISC-V image.
// create_vm_space still uses the lab's flat mapping, not a general ELF loader.
fn elf_entry(program: &[u8]) -> Vaddr {
    assert!(program.len() >= 64, "ELF header is too short");
    assert_eq!(&program[..4], b"\x7fELF");
    assert_eq!(program[4], 2, "expected ELF64");
    assert_eq!(program[5], 1, "expected little-endian ELF");
    assert_eq!(u16::from_le_bytes(program[18..20].try_into().unwrap()), 243);
    u64::from_le_bytes(program[24..32].try_into().unwrap()) as Vaddr
}

fn create_vm_space(program: &[u8]) -> VmSpace {
    let nbytes = program.len().align_up(PAGE_SIZE);

    // Allocate some physical pages for the user program
    let user_pages = FrameAllocOptions::new()
        .zeroed(true)
        .alloc_segment(nbytes / PAGE_SIZE)
        .unwrap();
    user_pages.write_bytes(0, program).unwrap();

    // Map the user pages to a fixed virtual address
    let vm_space = VmSpace::new();
    const MAP_ADDR: Vaddr = 0x0001_0000;

    let preempt_guard = disable_preempt();
    let mut cursor = vm_space
        .cursor_mut(&preempt_guard, &(MAP_ADDR..MAP_ADDR + nbytes))
        .unwrap();

    let map_prop = PageProperty::new_user(PageFlags::RWX, CachePolicy::Writeback);
    for frame in user_pages {
        cursor.map(frame.into(), map_prop);
    }

    drop(cursor);
    vm_space
}

type Pid = usize;

fn alloc_pid() -> Pid {
    static NEXT_PID: AtomicUsize = AtomicUsize::new(1);
    NEXT_PID.fetch_add(1, Ordering::Relaxed)
}

fn current_process() -> Arc<Process> {
    let current = Task::current().unwrap();
    current
        .data()
        .downcast_ref::<Arc<Process>>()
        .unwrap()
        .clone()
}
