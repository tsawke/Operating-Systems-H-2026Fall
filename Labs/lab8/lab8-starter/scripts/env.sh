#!/usr/bin/env bash
# 可选：source本文件，只影响当前终端，不安装或升级任何工具。
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
if [[ -n "${LAB8_BREW_PREFIX:-}" ]]; then
    export PATH="$LAB8_BREW_PREFIX/bin:$PATH"
elif command -v brew >/dev/null 2>&1; then
    export PATH="$(brew --prefix)/bin:$PATH"
fi
if [[ -n "${LAB8_QEMU_DIR:-}" ]]; then
    export PATH="$LAB8_QEMU_DIR:$PATH"
fi
# RUSTUP_HOME、CARGO_HOME若原来为自定义位置，沿用原值，不切换到空目录。
