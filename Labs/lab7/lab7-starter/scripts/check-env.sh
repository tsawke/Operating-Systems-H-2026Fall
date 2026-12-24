#!/usr/bin/env bash
set -euo pipefail
command -v python3 >/dev/null 2>&1 || { echo "PATH 缺少 python3，请先安装或恢复 PATH。" >&2; exit 2; }
cd "$(dirname "$0")/../lab7-timer-sched"
echo "实际项目路径：$(pwd -P)"
case "$(pwd -P)" in
    */.Trash/*|*/.Trashes/*) echo "当前位于废纸篓中的旧工程；请重新 cd 到新解压目录。" >&2; exit 2;;
esac
python3 -c 'import os,sys; p=os.getcwd(); sys.exit(0 if p.isascii() and " " not in p else 2)' || {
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
qemu-system-riscv64 --version | head -1
python3 --version
if [[ -n "${LAB7_CC:-${LAB6_CC:-${LAB5_CC:-}}}" ]]; then
    read -r -a cc <<<"${LAB7_CC:-${LAB6_CC:-$LAB5_CC}}"
    "${cc[@]}" --version | head -1
    "${cc[@]}" -dumpmachine
elif command -v riscv64-linux-gnu-gcc >/dev/null; then
    riscv64-linux-gnu-gcc --version | head -1
    riscv64-linux-gnu-gcc -dumpmachine
elif command -v riscv64-unknown-linux-gnu-gcc >/dev/null; then
    riscv64-unknown-linux-gnu-gcc --version | head -1
else
    zig version
fi
