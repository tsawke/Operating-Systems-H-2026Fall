#!/usr/bin/env python3
"""Run QEMU under a PTY, drain its output, and validate Lab5 semantics."""

from __future__ import annotations

import argparse
import json
import os
import pty
import select
import signal
import subprocess
import sys
import time
from pathlib import Path
from validate_output import PROFILES, completion_seen, fatal_errors, validate


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--cwd", required=True)
    parser.add_argument("--log", required=True)
    parser.add_argument("--timeout", type=float, default=180.0)
    parser.add_argument("--settle", type=float, default=1.0)
    parser.add_argument("--expect", action="append", default=[])
    parser.add_argument("--profile", choices=PROFILES)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.command and args.command[0] == "--":
        args.command = args.command[1:]
    if not args.command:
        parser.error("a command is required after --")
    if not args.profile and not args.expect:
        parser.error("--profile or --expect is required")
    return args


def main() -> int:
    args = parse_args()
    log_path = Path(args.log)
    log_path.parent.mkdir(parents=True, exist_ok=True)
    master_fd, slave_fd = pty.openpty()
    process = subprocess.Popen(
        args.command,
        cwd=args.cwd,
        stdin=slave_fd,
        stdout=slave_fd,
        stderr=slave_fd,
        start_new_session=True,
    )
    os.close(slave_fd)

    expected = [item.encode() for item in args.expect]
    captured = bytearray()
    matched_at = None
    deadline = time.monotonic() + args.timeout
    quit_sent = False
    timed_out = False
    shutdown_deadline = None
    forced = False

    with log_path.open("wb") as log:
        # Read until PTY EOF, including bytes buffered after the process exits.
        while True:
            readable, _, _ = select.select([master_fd], [], [], 0.2)
            if readable:
                try:
                    data = os.read(master_fd, 65536)
                except OSError:
                    break
                if not data:
                    break
                captured.extend(data)
                log.write(data)
                log.flush()
                sys.stdout.buffer.write(data)
                sys.stdout.buffer.flush()

            text = captured.decode(errors="replace")
            failed = bool(fatal_errors(text))
            ready = (completion_seen(text, args.profile) if args.profile
                     else bool(expected) and all(item in captured for item in expected))
            now = time.monotonic()
            if ready:
                if matched_at is None:
                    matched_at = now
            if not quit_sent and (failed or (ready and now - matched_at >= args.settle) or now >= deadline):
                timed_out = now >= deadline
                try:
                    os.write(master_fd, b"\x01x")
                except OSError:
                    pass
                quit_sent = True
                shutdown_deadline = now + 10
            if shutdown_deadline is not None and now >= shutdown_deadline:
                forced = True
                break

        try:
            return_code = process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGTERM)
            try:
                return_code = process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                return_code = process.wait()

    os.close(master_fd)
    missing = [item.decode(errors="replace") for item in expected if item not in captured]
    text = captured.decode(errors="replace")
    errors = validate(text, args.profile) if args.profile else fatal_errors(text)
    errors += ["missing expected output: " + item for item in missing]
    if timed_out:
        errors.append("timeout waiting for program completion")
    if forced:
        errors.append("QEMU did not shut down after Ctrl-A X")
    if return_code != 0:
        errors.append(f"command exited with status {return_code}")
    status = 4 if timed_out or forced else (5 if return_code != 0 else (3 if errors else 0))
    result = {"profile": args.profile, "passed": status == 0, "status": status,
              "command_returncode": return_code, "timed_out": timed_out,
              "errors": errors, "command": args.command}
    log_path.with_suffix(".result.json").write_text(json.dumps(result, indent=2) + "\n")
    print("\n" + ("FAIL: " + "; ".join(errors) if errors else "PASS: " + str(args.profile)),
          file=sys.stderr)
    return status


if __name__ == "__main__":
    raise SystemExit(main())
