from pathlib import Path
import shutil
root=Path(__file__).resolve().parents[1]
for name,target in {'fs_eventfd.rs':'fs/eventfd.rs','fs_ramfs.rs':'fs/ramfs.rs','fs_util_mod.rs':'fs/util/mod.rs','syscall_eventfd.rs':'syscall/eventfd.rs'}.items():
    shutil.copyfile(root/'ans'/name,root/'src'/target)
