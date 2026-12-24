#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/user_prog
for f in user/*.c; do riscv64-linux-gnu-gcc -static -O2 -Werror=implicit-function-declaration -Werror=incompatible-pointer-types "$f" -o "target/user_prog/$(basename "$f" .c)"; done
python3 - <<'PY'
from pathlib import Path
names=sorted(p.stem for p in Path('user').glob('*.c'))
text=''
for i,n in enumerate(names): text+=f'const P{i}: &[u8] = include_bytes_aligned::include_bytes_aligned!(32,"../../target/user_prog/{n}");\n'
text+='pub fn init(){super::USER_PROGS.call_once(||{let mut p=alloc::collections::BTreeMap::new();\n'
for i,n in enumerate(names):text+=f'p.insert("{n}",P{i});\n'
text+='p});}\n'
Path('src/progs/progs.rs').write_text(text)
PY
