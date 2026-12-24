#!/usr/bin/env python3
"""Check Lab5 runtime semantics; accept changing PIDs and scheduling order."""

import argparse
from collections import Counter
import re
from pathlib import Path

PROFILES = ("hello", "starter-prlimit", "prlimit", "starter-fork", "fork")


def plain(text):
    return re.sub(r"\x1b\[[0-9;]*m", "", text).replace("\r", "").replace("\x00", "")


def fatal_errors(text):
    text = plain(text)
    errors = []
    for pattern in (r"killed by exception", r"\bpanicked at\b", r"\bpanic(?:ked)?\b",
                    r"FORK_FAILED", r"\b(?:Load|Store|Instruction)PageFault\b"):
        if re.search(pattern, text, re.IGNORECASE):
            errors.append("runtime failure: " + pattern)
    return errors


def exits(text):
    return [(int(pid), int(code)) for pid, code in re.findall(
        r"Process (\d+) exited with code (\d+)", plain(text))]


def completion_seen(text, profile):
    """Only stop after normal exits, or immediately on a runtime failure."""
    if fatal_errors(text):
        return True
    return len(exits(text)) >= (2 if profile == "fork" else 1)


def validate(text, profile):
    text = plain(text)
    errors = fatal_errors(text)

    def require(condition, message):
        if not condition:
            errors.append(message)

    def single(pattern, label):
        found = re.findall(pattern, text, re.MULTILINE)
        require(len(found) == 1, f"{label}: expected once, got {len(found)}")
        return int(found[0]) if len(found) == 1 else None

    program = {"hello": "hello_world", "starter-prlimit": "prlimit_probe",
               "prlimit": "prlimit_probe", "starter-fork": "fork", "fork": "fork"}[profile]
    require(text.count("LAB5 user program: " + program) == 1, "wrong or repeated program banner")
    actual_exits = exits(text)

    def check_exits(pids):
        require(Counter(actual_exits) == Counter((pid, 0) for pid in pids),
                f"normal exits: expected {[(pid, 0) for pid in pids]}, got {actual_exits}")

    if profile == "hello":
        pid = single(r"^Hello World!, my pid: (\d+)$", "Hello PID")
        if pid is not None:
            check_exits([pid])
    elif profile in ("starter-prlimit", "prlimit"):
        soft = 0 if profile == "starter-prlimit" else 8388608
        expected = f"PRLIMIT stack rc=0 soft={soft} hard=18446744073709551615"
        require(text.splitlines().count(expected) == 1, "incorrect stack limit result")
        unsupported = ("PRLIMIT unsupported rc=0 errno=0" if profile == "starter-prlimit"
                       else "PRLIMIT unsupported rc=-1 errno=22")
        require(text.splitlines().count(unsupported) == 1, "incorrect unsupported-resource result")
        require(len(actual_exits) == 1 and actual_exits[0][1] == 0,
                f"expected one normal exit, got {actual_exits}")
    else:
        initial = single(r"^Hello Fork!, my pid: (\d+)$", "initial PID")
        child = single(r"^Hello from Child Process!, my pid: (\d+)$", "child PID")
        ppid = single(r"^\[Child\] My Parent's pid: (\d+)$", "child PPID")
        child_return = single(r"^\[Child\] fork returned: (-?\d+)$", "child fork return")
        require(child_return == 0, f"child fork return must be 0, got {child_return}")
        if profile == "starter-fork":
            require("Hello from Parent Process!" not in text and "[Parent]" not in text,
                    "starter unexpectedly produced a parent branch")
            require(initial == child and child is not None and ppid == 0,
                    "starter should remain a single initial process")
            if child is not None:
                check_exits([child])
        else:
            parent = single(r"^Hello from Parent Process!, my pid: (\d+)$", "parent PID")
            parent_ppid = single(r"^\[Parent\] My Parent's pid: (\d+)$", "parent PPID")
            parent_return = single(r"^\[Parent\] fork returned: (-?\d+)$", "parent fork return")
            require(parent is not None and initial == parent, "parent must be the initial process")
            require(parent is not None and child is not None and parent != child,
                    "parent and child must have different PIDs")
            require(ppid == parent and parent is not None and parent_ppid == 0,
                    "incorrect parent/child relationship")
            require(parent_return == child and child is not None,
                    f"parent fork return must equal child PID {child}, got {parent_return}")
            if parent is not None and child is not None:
                check_exits([parent, child])
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", choices=PROFILES)
    parser.add_argument("log", type=Path)
    args = parser.parse_args()
    errors = validate(args.log.read_text(errors="replace"), args.profile)
    print("FAIL: " + "; ".join(errors) if errors else "PASS: " + args.profile)
    return 3 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
