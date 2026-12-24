#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Linux ]] || { echo '需要 Linux 环境。' >&2; exit 3; }
for t in cargo rustc python3 make riscv64-linux-gnu-gcc riscv64-linux-gnu-nm qemu-system-riscv64; do
    command -v "$t" >/dev/null || { echo "缺少工具 $t" >&2; exit 3; }
done
rustc +nightly-2025-02-01 --version
[[ "$(cargo osdk --version)" == 'cargo-osdk 0.16.1' ]]
python3 -B grader/verify.py
python3 scripts/sync-answers.py
cargo metadata --locked --no-deps --format-version 1 >/dev/null
