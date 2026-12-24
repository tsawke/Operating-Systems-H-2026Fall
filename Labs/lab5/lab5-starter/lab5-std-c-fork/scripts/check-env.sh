#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

echo "Host: $(uname -s) $(uname -m)"

for tool in rustc cargo qemu-system-riscv64; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "Missing required tool in PATH: $tool" >&2
        exit 1
    fi
done

rustc +nightly-2025-02-01 --version
cargo +nightly-2025-02-01 osdk --version
qemu-system-riscv64 --version | sed -n '1p'

if [[ -n "${LAB5_CC:-}" ]]; then
    read -r -a cc_cmd <<<"$LAB5_CC"
    if [[ ! -x "${cc_cmd[0]}" ]] && ! command -v "${cc_cmd[0]}" >/dev/null 2>&1; then
        echo "LAB5_CC executable was not found: ${cc_cmd[0]}" >&2
        exit 1
    fi
    echo "User C compiler: $LAB5_CC"
    "${cc_cmd[@]}" --version | sed -n '1p'
    target="$("${cc_cmd[@]}" -dumpmachine)"
    case "$target" in
        riscv64*-linux-gnu*|riscv64*-linux-musl*) ;;
        *)
            echo "Unexpected compiler target: $target (need RISC-V Linux GNU or musl)" >&2
            exit 1
            ;;
    esac
    echo "Compiler target: $target"
    exit 0
elif command -v riscv64-linux-gnu-gcc >/dev/null 2>&1; then
    cc=riscv64-linux-gnu-gcc
elif command -v riscv64-unknown-linux-gnu-gcc >/dev/null 2>&1; then
    cc=riscv64-unknown-linux-gnu-gcc
elif command -v zig >/dev/null 2>&1; then
    echo "User C compiler: $(command -v zig) cc -target riscv64-linux-musl"
    zig version
    exit 0
else
    echo "Missing a RISC-V Linux C compiler and libc support." >&2
    echo "Ubuntu: install gcc-riscv64-linux-gnu and libc6-dev-riscv64-cross." >&2
    echo "macOS: install Zig; the bare-metal riscv64-elf-gcc from Lab4 is not sufficient." >&2
    exit 1
fi

echo "User C compiler: $(command -v "$cc")"
"$cc" --version | sed -n '1p'
target="$($cc -dumpmachine)"
case "$target" in
    riscv64*-linux-gnu*) ;;
    *)
        echo "Unexpected compiler target: $target (need RISC-V Linux GNU, not bare-metal ELF)" >&2
        exit 1
        ;;
esac
echo "Compiler target: $target"
