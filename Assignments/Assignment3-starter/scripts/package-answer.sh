#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
import zipfile
with zipfile.ZipFile('submission.zip','w',compression=zipfile.ZIP_DEFLATED) as z:z.write('ans.rs','ans.rs')
print('已生成 submission.zip，根目录仅含 ans.rs。')
PY
