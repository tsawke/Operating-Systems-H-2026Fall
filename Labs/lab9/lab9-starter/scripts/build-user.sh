#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../lab9-fd-ipc-vfs"
export LC_ALL=C

source ../scripts/select-cc.sh

mkdir -p target/user_prog
echo "用户态交叉编译器：${cc_cmd[*]}"

sources=(user/*.c)
if [[ ! -e "${sources[0]}" ]]; then
    echo "user/ 中没有 C 源文件。" >&2
    exit 1
fi

for source in "${sources[@]}"; do
    name="$(basename "$source" .c)"
    output="target/user_prog/$name"
    echo "编译 $source -> $output"
    "${cc_cmd[@]}" -static -O2 -Werror=implicit-function-declaration -Werror=incompatible-pointer-types "$source" -o "$output"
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
