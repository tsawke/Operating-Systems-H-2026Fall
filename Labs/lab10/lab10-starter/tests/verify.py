#!/usr/bin/env python3
import hashlib,json,sys
from pathlib import Path
P=Path(__file__).resolve().parents[1]
m=json.loads((P/'checksums/manifest.json').read_text());bad=[n for n,h in m.items() if not (P/n).is_file() or hashlib.sha256((P/n).read_bytes()).hexdigest()!=h]
if bad:print('准备文件校验失败：'+str(bad));sys.exit(1)
print('准备文件校验通过；src/syscall/mprotect.rs 为本次答案入口。')
