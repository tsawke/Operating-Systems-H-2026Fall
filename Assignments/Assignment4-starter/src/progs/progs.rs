const EFD_BLOCKING: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/efd_blocking");
const EFD_BLOCKING_TEMPLATE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/efd_blocking_template");
const EFD_RESOURCES: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/efd_resources");
const EFD_RESOURCES_TEMPLATE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/efd_resources_template");
const INIT_PROC: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/init_proc");
const SHELL: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/shell");
const SYMLINK: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/symlink");
const SYMLINK_TEMPLATE: &[u8] =
    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/symlink_template");

pub fn init() {
    super::USER_PROGS.call_once(|| {
        let mut user_progs = alloc::collections::btree_map::BTreeMap::new();
        user_progs.insert("efd_blocking", EFD_BLOCKING);
        user_progs.insert("efd_blocking_template", EFD_BLOCKING_TEMPLATE);
        user_progs.insert("efd_resources", EFD_RESOURCES);
        user_progs.insert("efd_resources_template", EFD_RESOURCES_TEMPLATE);
        user_progs.insert("init_proc", INIT_PROC);
        user_progs.insert("shell", SHELL);
        user_progs.insert("symlink", SYMLINK);
        user_progs.insert("symlink_template", SYMLINK_TEMPLATE);
        user_progs
    });
}
