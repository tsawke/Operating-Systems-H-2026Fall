#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
exec ./scripts/selftest.sh demos --repeats "${1:-5}"
