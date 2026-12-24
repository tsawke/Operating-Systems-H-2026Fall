#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $# == 0 ]]; then
    echo "用法：scripts/run.sh <程序> [验收参数]" >&2
    exit 2
fi
exec ./scripts/selftest.sh "$@"
