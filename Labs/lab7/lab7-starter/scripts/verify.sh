#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
import hashlib
from pathlib import Path
root = Path.cwd()
for line in (root / 'checksums/SHA256SUMS.txt').read_text().splitlines():
    expected, name = line.split('  ', 1)
    path = root / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise SystemExit('校验失败：' + name)
print('文件校验通过（修改答案后校验不再相同，属正常现象）')
PY
