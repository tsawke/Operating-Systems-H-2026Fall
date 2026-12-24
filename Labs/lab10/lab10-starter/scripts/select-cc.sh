#!/usr/bin/env bash
# 由环境检查与用户程序构建共同加载。
configured="${LAB10_CC:-${LAB9_CC:-${LAB7_CC:-${LAB6_CC:-${LAB5_CC:-}}}}}"
if [[ -n "$configured" ]]; then
    read -r -a cc_cmd <<<"$configured"
elif [[ "$(uname -s)" == Darwin ]] && command -v zig >/dev/null 2>&1; then
    cc_cmd=(zig cc -target riscv64-linux-musl)
elif command -v riscv64-linux-gnu-gcc >/dev/null 2>&1; then
    cc_cmd=(riscv64-linux-gnu-gcc)
elif command -v riscv64-unknown-linux-gnu-gcc >/dev/null 2>&1; then
    cc_cmd=(riscv64-unknown-linux-gnu-gcc)
else
    echo "没有找到 RISC-V Linux 用户态 C 交叉编译器（需要 libc；裸机 GCC 不适用）。" >&2
    exit 3
fi
if ! command -v "${cc_cmd[0]}" >/dev/null 2>&1; then
    echo "缺少工具 ${cc_cmd[0]}，请检查 PATH 或 LAB10_CC。" >&2
    exit 3
fi
