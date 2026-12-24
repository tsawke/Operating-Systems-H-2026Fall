#!/usr/bin/env bash
set -euo pipefail
command -v python3 >/dev/null 2>&1 || { echo "PATH 缺少 python3，请先安装或恢复 PATH。" >&2; exit 2; }
cd "$(dirname "$0")/../lab9-fd-ipc-vfs"
echo "实际项目路径：$(pwd -P)"
case "$(pwd -P)" in
    */.Trash/*|*/.Trashes/*) echo "当前位于废纸篓中的旧工程；请重新 cd 到新解压目录。" >&2; exit 2;;
esac
python3 -c 'import os,sys; p=os.getcwd(); sys.exit(0 if p.isascii() and not any(c.isspace() for c in p) else 2)' || {
    echo "项目路径含空格或非 ASCII；请移到无空格英文路径（OSDK 0.16.1）。" >&2; exit 2;
}
echo "Host: $(uname -s) $(uname -m)；OSDK 固定版本，C 程序使用 -O2"
for tool in rustc cargo qemu-system-riscv64 python3 make file; do
    command -v "$tool" >/dev/null || { echo "PATH 缺少 $tool" >&2; exit 2; }
done
rustc +nightly-2025-02-01 --version
osdk_version="$(cargo +nightly-2025-02-01 osdk --version)"
echo "$osdk_version"
[[ "$osdk_version" == 'cargo-osdk 0.16.1' ]] || { echo "需要课程 cargo-osdk 0.16.1" >&2; exit 2; }
qemu-system-riscv64 --version
python3 --version
source ../scripts/select-cc.sh
echo "用户态交叉编译器：${cc_cmd[*]}"
"${cc_cmd[@]}" --version
target="$("${cc_cmd[@]}" -dumpmachine)"
echo "C target: $target"
case "$target" in
    riscv64*linux*) ;;
    *) echo "C target 必须是 RISC-V Linux 用户态。" >&2; exit 2 ;;
esac
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT
printf '#include <features.h>\n#include <unistd.h>\n#ifdef __GLIBC__\n#define STR1(x) #x\n#define STR(x) STR1(x)\nconst char *libc = "glibc " STR(__GLIBC__) "." STR(__GLIBC_MINOR__);\n#else\nconst char *libc = "非 glibc，由目标工具链提供";\n#endif\nint main(void) { return write(1, libc, 0) < 0; }\n' > "$temp/check.c"
"${cc_cmd[@]}" -static "$temp/check.c" -o "$temp/check"
description="$(file -b "$temp/check")"
echo "$description"
case "$description" in
    *ELF*RISC-V*statically\ linked*) ;;
    *) echo "工具探针需要静态 RISC-V ELF。" >&2; exit 2 ;;
esac
"${cc_cmd[@]}" -E "$temp/check.c" | sed -n '/^const char \*libc =/p'
