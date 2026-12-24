#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../lab7-timer-sched"
export LC_ALL=C

if [[ -n "${LAB7_CC:-${LAB6_CC:-${LAB5_CC:-}}}" ]]; then
    read -r -a cc_cmd <<<"${LAB7_CC:-${LAB6_CC:-$LAB5_CC}}"
    cc_label="${LAB7_CC:-${LAB6_CC:-$LAB5_CC}}"
elif command -v riscv64-linux-gnu-gcc >/dev/null 2>&1; then
    cc_cmd=(riscv64-linux-gnu-gcc)
    cc_label="$(command -v riscv64-linux-gnu-gcc)"
elif command -v riscv64-unknown-linux-gnu-gcc >/dev/null 2>&1; then
    cc_cmd=(riscv64-unknown-linux-gnu-gcc)
    cc_label="$(command -v riscv64-unknown-linux-gnu-gcc)"
elif command -v zig >/dev/null 2>&1; then
    cc_cmd=(zig cc -target riscv64-linux-musl)
    cc_label="$(command -v zig) cc -target riscv64-linux-musl"
else
    echo "没有找到 RISC-V Linux 用户态 C 交叉编译器。" >&2
    echo "Lab7 需要 Linux 用户态 libc，裸机 riscv64-elf-gcc 不适用。" >&2
    exit 1
fi

mkdir -p target/user_prog
echo "用户态交叉编译器：$cc_label"

sources=(user/*.c)
if [[ ! -e "${sources[0]}" ]]; then
    echo "user/ 中没有 C 源文件。" >&2
    exit 1
fi

for source in "${sources[@]}"; do
    name="$(basename "$source" .c)"
    output="target/user_prog/$name"
    echo "编译 $source -> $output"
    "${cc_cmd[@]}" -static -O2 "$source" -o "$output"
    description="$(file -b "$output")"
    echo "  $description"
    case "$description" in
        *ELF*RISC-V*statically\ linked*) ;;
        *)
            echo "输出类型不符合要求：必须是静态链接的 RISC-V ELF。" >&2
            exit 1
            ;;
    esac
done
