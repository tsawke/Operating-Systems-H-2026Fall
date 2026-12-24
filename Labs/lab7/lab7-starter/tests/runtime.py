#!/usr/bin/env python3
"""Lab7 PTY 运行器（移植自 Lab6 最终修正版）：仅依赖 Python 3 标准库，Linux/macOS 共用。"""
import argparse
import errno
import json
import math
import os
from pathlib import Path
import pty
import re
import select
import signal
import subprocess
import time
import tty

ROOT = Path(__file__).resolve().parents[1]
PROJECT = ROOT / 'lab7-timer-sched'
ANSI = re.compile(r'\x1b\[[0-?]*[ -/]*[@-~]')
FAULT = re.compile(r'\[FAULT\]|Non-resettable panic!|panicked at|Kernel panic|\[OSDK\].*kernel seems panicked|killed by exception|error: could not compile', re.I)

def require(condition, reason):
    if not condition:
        raise AssertionError(reason)

class Session:
    OUTPUT_LIMIT = 8 * 1024 * 1024
    CLEANUP_TIMEOUT = 6.0

    def __init__(self, program, log, timeout, config=None):
        if not math.isfinite(timeout) or timeout <= 0:
            raise ValueError('timeout 必须是有限正数')
        self.log = log
        self.raw = bytearray()
        self.cursor = 0
        self.started = time.monotonic()
        self.deadline = self.started + timeout
        self.next_progress = self.started + 5
        self.phase = '编译/启动'
        self.output_limited = False
        self.eof = False
        self.closed = False
        self.cleanup_offset = None
        self.notes = []
        self.termination = 'running'
        self.config = config or {}
        self.booted = False
        self.runtime_timeout = self.config.get('runtime_timeout', timeout)
        self.command = ['make', 'run', 'PROGRAM=' + program, 'LOG_LEVEL=error'] + [k+'='+str(v) for k,v in self.config.items() if k in ('SCHED','SLICE','PROFILE')]
        self.events = log.with_suffix('.events.jsonl').open('w', buffering=1)
        self.stream = log.open('wb', buffering=0)
        self.proc = None
        master = slave = None
        try:
            master, slave = pty.openpty()
            tty.setraw(slave)
            os.set_blocking(master, False)
            self.master = master
            self.proc = subprocess.Popen(self.command, cwd=PROJECT, stdin=slave,
                                         stdout=slave, stderr=slave, start_new_session=True)
            # start_new_session makes this process the leader of our own group.
            self.pgid = self.proc.pid
            self.note('spawn pgid=%d project=%s command=%s' % (self.pgid, PROJECT.resolve(), self.command))
        except BaseException:
            if self.proc is not None:
                try:
                    os.killpg(self.proc.pid, signal.SIGKILL)
                    self.proc.wait(timeout=1)
                except (ProcessLookupError, subprocess.TimeoutExpired):
                    pass
            if master is not None:
                os.close(master)
            self.stream.close()
            raise
        finally:
            if slave is not None:
                os.close(slave)

    @property
    def text(self):
        return ANSI.sub('', self.raw.decode('utf-8', 'replace')).replace('\r', '').replace('\x00', '')

    def append(self, chunk):
        remaining = max(0, self.OUTPUT_LIMIT - len(self.raw))
        kept = chunk[:remaining]
        self.raw.extend(kept)
        self.stream.write(kept)
        if len(chunk) > remaining and not self.output_limited:
            self.output_limited = True
            self.note('output limit reached (8 MiB); further output discarded')

    def note(self, message):
        # Keep diagnostics out of the serial byte stream: a QEMU line can
        # arrive in several reads. Append these only after the final drain.
        self.events.write(json.dumps({'seconds':round(time.monotonic()-self.started,3),'message':message},ensure_ascii=False)+'\n')

    def progress(self):
        now = time.monotonic()
        if now >= self.next_progress:
            print('  WAIT %s：%s，已用 %.1fs，剩余 %.1fs；日志 %s' %
                  (self.log.stem, self.phase, now - self.started,
                   max(0, self.deadline - now), self.log), flush=True)
            self.next_progress = now + 5

    def check_deadline(self, operation):
        self.progress()
        if time.monotonic() >= self.deadline:
            raise TimeoutError('等待超时：' + operation)

    def read_ready(self):
        try:
            chunk = os.read(self.master, 65536)
            if chunk:
                self.append(chunk)
            else:
                self.eof = True
        except BlockingIOError:
            pass
        except OSError as error:
            if error.errno == errno.EIO:
                self.eof = True
            else:
                raise

    def pump(self, duration=0.1, check_fault=True):
        readable, _, _ = select.select([] if self.eof else [self.master], [], [], duration)
        if readable:
            self.read_ready()
        self.progress()
        if not self.booted and re.search(r'LAB7 program=.*\n', self.text):
            self.booted = True
            self.deadline = time.monotonic() + self.runtime_timeout
            self.phase = '实验运行'
            self.note('booted; runtime budget '+str(self.runtime_timeout))
        if check_fault and self.output_limited:
            raise AssertionError('输出超过 8 MiB，已停止测试；请检查重复打印或死循环')
        if check_fault and FAULT.search(self.text.rsplit('\n', 1)[0]):
            raise AssertionError('运行出现内核/用户异常，不能用之前的成功文字判通过')

    def expect(self, pattern):
        # 串口可能逐字节到达：除无换行提示符外，必须等整行，避免把
        # guard=G 当作完整 GUAR、把多位 PID 的第一位当成完整数值。
        if pattern != r'~ # ':
            pattern = '(?:' + pattern + r')[^\n]*\n'
        self.phase = '运行：等待程序输出' if self.booted else '编译/启动：等待内核入口'
        while True:
            self.check_deadline(pattern)
            self.pump(min(0.05, max(0, self.deadline - time.monotonic())))
            match = re.search(pattern, self.text[self.cursor:])
            if match:
                self.cursor += match.end()
                return match
            if self.proc.poll() is not None:
                # 先读尽最后一段 PTY 输出，再判断进程结束。
                for _ in range(5):
                    self.pump(0)
                match = re.search(pattern, self.text[self.cursor:])
                if match:
                    self.cursor += match.end()
                    return match
                raise AssertionError('程序提前结束，缺少：' + pattern)

    def send(self, data):
        sent = 0
        while sent < len(data):
            self.phase = '发送输入 %d/%d 字节' % (sent, len(data))
            self.check_deadline(self.phase)
            require(self.proc.poll() is None and not self.eof, '发送输入时程序已结束')
            readable, writable, _ = select.select([self.master], [self.master], [],
                                                  min(0.05, max(0, self.deadline - time.monotonic())))
            if readable:
                self.read_ready()
            if writable:
                try:
                    # Small writes also work with the smaller macOS PTY queue.
                    count = os.write(self.master, data[sent:sent + 256])
                    require(count > 0, 'PTY 未能写入输入')
                    sent += count
                except BlockingIOError:
                    pass
            self.pump(0)

    def natural_exit(self):
        self.phase = '等待 QEMU 自然退出'
        while self.proc.poll() is None and time.monotonic() < self.deadline:
            self.pump()
        require(self.proc.poll() == 0, 'QEMU 未自然正常退出（清理导致的结束不计关机成功）')
        for _ in range(5):
            self.pump(0)
        self.termination = 'natural'

    def group_alive(self):
        self.proc.poll()  # Reap our direct child before checking the group.
        # A reparented zombie may remain until the host init reaps it. It is
        # already dead, cannot consume CPU, and cannot respond to another kill.
        result = subprocess.run(['ps', '-axo', 'pgid=,stat='], capture_output=True,
                                text=True, timeout=0.5, check=True)
        return any(len(parts) >= 2 and int(parts[0]) == self.pgid and not parts[1].startswith('Z')
                   for parts in (line.split() for line in result.stdout.splitlines()))

    def signal_group(self, sig):
        try:
            os.killpg(self.pgid, sig)
        except ProcessLookupError:
            pass
        except PermissionError:
            # Some macOS sandboxes report EPERM for an already vanished group.
            # Never hide a permission failure for a group that is still alive.
            if self.group_alive():
                raise

    def wait_group(self, deadline):
        while time.monotonic() < deadline:
            if not self.group_alive():
                return True
            self.pump(min(0.05, max(0, deadline - time.monotonic())), check_fault=False)
        return not self.group_alive()

    def close(self):
        if self.closed:
            return
        self.closed = True
        self.cleanup_offset = len(self.raw)
        self.phase = '清理进程组'
        deadline = time.monotonic() + self.CLEANUP_TIMEOUT
        # A second Ctrl-C must not interrupt cleanup halfway through.
        handlers = {sig: signal.signal(sig, signal.SIG_IGN) for sig in (signal.SIGINT, signal.SIGTERM)}
        try:
            if self.group_alive():
                self.termination = 'cleanup'
                self.note('cleanup: Ctrl-A X / process-group signals; this is NOT poweroff')
                # Best effort only: never wait for a stalled/full input queue.
                try:
                    os.write(self.master, b'\x01x')
                except (BlockingIOError, OSError):
                    pass
                if not self.wait_group(min(deadline, time.monotonic() + 0.5)):
                    self.note('cleanup: SIGTERM + SIGCONT to process group')
                    self.signal_group(signal.SIGTERM)
                    self.signal_group(signal.SIGCONT)
                    if not self.wait_group(min(deadline, time.monotonic() + 2)):
                        self.note('cleanup: SIGKILL to process group')
                        self.signal_group(signal.SIGKILL)
                        if not self.wait_group(min(deadline, time.monotonic() + 2)):
                            raise RuntimeError('进程组清理超时，pgid=%d；请查看日志' % self.pgid)
            elif self.termination == 'running':
                self.termination = 'exited'
            self.proc.wait(timeout=max(0.01, deadline - time.monotonic()))
            # Bound draining too, even if another writer still holds the PTY.
            drain_deadline = min(deadline, time.monotonic() + 0.25)
            while not self.eof and time.monotonic() < drain_deadline:
                if not select.select([self.master], [], [], 0)[0]:
                    break
                self.read_ready()
        except BaseException:
            # Even if process inspection or logging fails, issue the final kill.
            self.signal_group(signal.SIGKILL)
            raise
        finally:
            try:
                os.close(self.master)
                try:
                    if self.notes:
                        self.stream.write(('\n' + '\n'.join(self.notes) + '\n').encode())
                finally:
                    self.stream.close()
                    self.events.close()
            finally:
                for sig, handler in handlers.items():
                    signal.signal(sig, handler)
