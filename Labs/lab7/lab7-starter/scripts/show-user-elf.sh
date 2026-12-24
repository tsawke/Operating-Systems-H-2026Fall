#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../lab7-timer-sched"
name="${1:-hello_world}"
elf="target/user_prog/$name"

if [[ ! -f "$elf" ]]; then
    echo "User program does not exist: $elf" >&2
    exit 1
fi

if command -v riscv64-linux-gnu-readelf >/dev/null 2>&1; then
    readelf_cmd=riscv64-linux-gnu-readelf
elif command -v riscv64-unknown-linux-gnu-readelf >/dev/null 2>&1; then
    readelf_cmd=riscv64-unknown-linux-gnu-readelf
elif command -v riscv64-elf-readelf >/dev/null 2>&1; then
    readelf_cmd=riscv64-elf-readelf
elif command -v llvm-readelf >/dev/null 2>&1; then
    readelf_cmd=llvm-readelf
else
    echo "No readelf was found; file(1) result follows:"
    file "$elf"
    exit 0
fi

echo "Using: $(command -v "$readelf_cmd")"
"$readelf_cmd" -h "$elf"
"$readelf_cmd" -l "$elf"
