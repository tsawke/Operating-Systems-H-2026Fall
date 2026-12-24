#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ -n "${RISCV_CC:-}" ]]; then
    cc="$RISCV_CC"
elif command -v riscv64-elf-gcc >/dev/null 2>&1; then
    cc=riscv64-elf-gcc
else
    cc=riscv64-unknown-elf-gcc
fi
command -v "$cc" >/dev/null 2>&1 || { echo "Missing RISC-V compiler: $cc" >&2; exit 1; }
mkdir -p target
for name in hello ebreak; do
    "$cc" -static -O2 -mabi=lp64 -nostdlib "user/$name.S" -o "target/$name"
done
cargo osdk run --target-arch=riscv64
