#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
from pathlib import Path
import zipfile
names=('fs_eventfd.rs','fs_ramfs.rs','fs_util_mod.rs','syscall_eventfd.rs')
with zipfile.ZipFile('answer.zip','w',zipfile.ZIP_DEFLATED) as z:
    for name in names:z.write(Path('ans')/name,'ans/'+name)
print('已生成 answer.zip，含 ans/ 下四个答案文件。')
PY
