const CLOCK_PROBE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/clock_probe");
const EXEC: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/exec");
const FORK: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/fork");
const HELLO_WORLD: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/hello_world");
const INIT_PROC: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/init_proc");
const READ_PROBE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/read_probe");
const READ_STDIN: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/read_stdin");
const REBOOT_PROBE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/reboot_probe");
const REPARENT: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/reparent");
const REPARENT_ZOMBIE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/reparent_zombie");
const RR_TEST: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/rr_test");
const SHELL: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/shell");
const STATUS_PROBE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/status_probe");
const WAIT: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/wait");
const WAIT_EXEC: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/wait_exec");

pub fn init() {
    super::USER_PROGS.call_once(|| {
        let mut user_progs = alloc::collections::btree_map::BTreeMap::new();
        user_progs.insert("clock_probe", CLOCK_PROBE);
        user_progs.insert("exec", EXEC);
        user_progs.insert("fork", FORK);
        user_progs.insert("hello_world", HELLO_WORLD);
        user_progs.insert("init_proc", INIT_PROC);
        user_progs.insert("read_probe", READ_PROBE);
        user_progs.insert("read_stdin", READ_STDIN);
        user_progs.insert("reboot_probe", REBOOT_PROBE);
        user_progs.insert("reparent", REPARENT);
        user_progs.insert("reparent_zombie", REPARENT_ZOMBIE);
        user_progs.insert("rr_test", RR_TEST);
        user_progs.insert("shell", SHELL);
        user_progs.insert("status_probe", STATUS_PROBE);
        user_progs.insert("wait", WAIT);
        user_progs.insert("wait_exec", WAIT_EXEC);
        user_progs
    });
}
