#!/usr/bin/env bash
set -euo pipefail
trap 'echo "环境检查或准备失败，请检查以上诊断。" >&2; exit 3' ERR
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != Linux ]]; then echo '正式评分与自测需要 Linux；请在课程 Linux Docker 环境中执行。' >&2; exit 3; fi
for t in cargo rustc python3 make riscv64-linux-gnu-gcc riscv64-linux-gnu-nm qemu-system-riscv64; do command -v "$t" >/dev/null || { echo "缺少工具：$t" >&2; exit 3; }; done
rustc +nightly-2025-02-01 --version
test "$(cargo osdk --version)" = 'cargo-osdk 0.16.1'
python3 -B grader/verify.py
cp ans.rs src/ans.rs
python3 -c 'import os,sys; p=os.getcwd(); sys.exit(0 if p.isascii() and not any(c.isspace() for c in p) else 3)'
cargo metadata --locked --no-deps --format-version 1 >/dev/null
