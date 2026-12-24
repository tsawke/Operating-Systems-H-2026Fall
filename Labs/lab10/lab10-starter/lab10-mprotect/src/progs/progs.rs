const EXEC: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/exec");
const FD_PROBE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/fd_probe");
const FORK: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/fork");
const HELLO_WORLD: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/hello_world");
const INIT_PROC: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/init_proc");
const MPROTECT_DEMO: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/mprotect_demo");
const MPROTECT_DIAG: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/mprotect_diag");
const MPROTECT_FORK: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/mprotect_fork");
const MPROTECT_MULTI: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/mprotect_multi");
const MPROTECT_RESTORE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/mprotect_restore");
const PIPE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/pipe");
const PIPE_PROBE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/pipe_probe");
const RAMFS: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/ramfs");
const RAMFS_PROBE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/ramfs_probe");
const READ_STDIN: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/read_stdin");
const REPARENT: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/reparent");
const RR_TEST: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/rr_test");
const SHELL: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/shell");
const WAIT: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/wait");

pub fn init() {
    super::USER_PROGS.call_once(|| {
        let mut user_progs = alloc::collections::btree_map::BTreeMap::new();
        user_progs.insert("exec", EXEC);
        user_progs.insert("fd_probe", FD_PROBE);
        user_progs.insert("fork", FORK);
        user_progs.insert("hello_world", HELLO_WORLD);
        user_progs.insert("init_proc", INIT_PROC);
        user_progs.insert("mprotect_demo", MPROTECT_DEMO);
        user_progs.insert("mprotect_diag", MPROTECT_DIAG);
        user_progs.insert("mprotect_fork", MPROTECT_FORK);
        user_progs.insert("mprotect_multi", MPROTECT_MULTI);
        user_progs.insert("mprotect_restore", MPROTECT_RESTORE);
        user_progs.insert("pipe", PIPE);
        user_progs.insert("pipe_probe", PIPE_PROBE);
        user_progs.insert("ramfs", RAMFS);
        user_progs.insert("ramfs_probe", RAMFS_PROBE);
        user_progs.insert("read_stdin", READ_STDIN);
        user_progs.insert("reparent", REPARENT);
        user_progs.insert("rr_test", RR_TEST);
        user_progs.insert("shell", SHELL);
        user_progs.insert("wait", WAIT);
        user_progs
    });
}
