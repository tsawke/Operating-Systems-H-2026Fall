#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
export LC_ALL=C

if [[ -n "${LAB5_CC:-}" ]]; then
    read -r -a cc_cmd <<<"$LAB5_CC"
    cc_label="$LAB5_CC"
elif command -v riscv64-linux-gnu-gcc >/dev/null 2>&1; then
    cc_cmd=(riscv64-linux-gnu-gcc)
    cc_label="$(command -v riscv64-linux-gnu-gcc)"
elif command -v riscv64-unknown-linux-gnu-gcc >/dev/null 2>&1; then
    cc_cmd=(riscv64-unknown-linux-gnu-gcc)
    cc_label="$(command -v riscv64-unknown-linux-gnu-gcc)"
elif command -v zig >/dev/null 2>&1; then
    cc_cmd=(zig cc -target "${LAB5_ZIG_TARGET:-riscv64-linux-musl}")
    cc_label="$(command -v zig) cc -target ${LAB5_ZIG_TARGET:-riscv64-linux-musl}"
else
    echo "No RISC-V Linux C compiler was found." >&2
    echo "Lab5 needs Linux userspace libc; Lab4's riscv64-elf-gcc is not enough." >&2
    exit 1
fi

mkdir -p target/user_prog
echo "Using RISC-V Linux C compiler: $cc_label"

sources=(user/*.c)
if [[ ! -e "${sources[0]}" ]]; then
    echo "No C source found under user/." >&2
    exit 1
fi

for source in "${sources[@]}"; do
    name="$(basename "$source" .c)"
    output="target/user_prog/$name"
    echo "Compiling $source -> $output"
    "${cc_cmd[@]}" -static -O2 "$source" -o "$output"
    description="$(file -b "$output")"
    echo "  $description"
    case "$description" in
        *ELF*RISC-V*statically\ linked*) ;;
        *)
            echo "Unexpected output: need a statically linked RISC-V ELF executable." >&2
            exit 1
            ;;
    esac
done
