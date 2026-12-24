#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../lab7-timer-sched"
../scripts/check-env.sh
exec make run PROGRAM="${1:-init_proc}" SCHED="${SCHED:-fifo}" SLICE="${SLICE:-100}" PROFILE="${PROFILE:-debug}" LOG_LEVEL="${LOG_LEVEL:-error}"
