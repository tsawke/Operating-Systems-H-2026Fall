#!/usr/bin/env python3
"""核对准备文件，允许正常编辑答题入口。"""
import argparse
import hashlib
import json
from pathlib import Path

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--pristine', action='store_true', help='也核对答题文件的初始内容')
args = parser.parse_args()
manifest = json.loads((root/'checksums/manifest.json').read_text())
expected = dict(manifest['prepared'])
if args.pristine:
    expected.update(manifest['editable'])
bad = []
for name, digest in expected.items():
    path = root/name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        bad.append(name)
if bad:
    parser.exit(1, '文件校验失败\n' + '\n'.join(bad) + '\n')
print('准备文件校验通过。可编辑文件为 lab11-pagefault/src/syscall/mmap.rs。')
