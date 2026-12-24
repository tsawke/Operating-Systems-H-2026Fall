#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../lab6-exec-wait"
../scripts/check-env.sh
exec make run PROGRAM="${1:-init_proc}" LOG_LEVEL="${LOG_LEVEL:-error}"
