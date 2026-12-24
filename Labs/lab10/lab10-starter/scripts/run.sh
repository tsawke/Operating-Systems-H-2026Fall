#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
exec ./scripts/selftest.sh "${1:-base}" "${@:2}"
