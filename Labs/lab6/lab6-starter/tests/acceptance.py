#!/usr/bin/env python3
"""Lab6 公开验收器：仅依赖 Python 3 标准库，Linux/macOS 共用。"""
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
PROJECT = ROOT / 'lab6-exec-wait'
ANSI = re.compile(r'\x1b\[[0-?]*[ -/]*[@-~]')
FAULT = re.compile(r'\[FAULT\]|Non-resettable panic!|panicked at|Kernel panic|\[OSDK\].*kernel seems panicked|killed by exception|error: could not compile', re.I)

def require(condition, reason):
    if not condition:
        raise AssertionError(reason)

class Session:
    OUTPUT_LIMIT = 8 * 1024 * 1024
    CLEANUP_TIMEOUT = 6.0

    def __init__(self, program, log, timeout):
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
        self.command = ['make', 'run', 'PROGRAM=' + program, 'LOG_LEVEL=error']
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
        self.notes.append('[RUNNER] ' + message)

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
        if check_fault and self.output_limited:
            raise AssertionError('输出超过 8 MiB，已停止测试；请检查重复打印或死循环')
        if check_fault and FAULT.search(self.text.rsplit('\n', 1)[0]):
            raise AssertionError('运行出现内核/用户异常，不能用之前的成功文字判通过')

    def expect(self, pattern):
        # 串口可能逐字节到达：除无换行提示符外，必须等整行，避免把
        # guard=G 当作完整 GUAR、把多位 PID 的第一位当成完整数值。
        if pattern != r'~ # ':
            pattern = '(?:' + pattern + r')[^\n]*\n'
        self.phase = '等待程序输出（含编译/启动）'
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
            finally:
                for sig, handler in handlers.items():
                    signal.signal(sig, handler)

def exit_event(s, pid, code=0):
    return s.expect(r'\[K\] exit pid=%d code=%d remaining=\d+' % (pid, code))

def fork_parent(s, child):
    match = re.search(r'\[K\] fork parent=(\d+) child=%d\b' % child, s.text)
    require(match is not None, '缺少对应子进程的真实 fork 事件')
    return int(match[1])

def only_process_exit(s):
    s.expect(r'\[K\] exit pid=(\d+) code=0 remaining=0')
    require('[K] fork parent=' not in s.text, '单进程示例意外创建了其他进程')

def shell_start(s):
    init = int(s.expect(r'\[INIT\] start pid=(\d+)')[1])
    shell = int(s.expect(r'\[INIT\] shell=(\d+)')[1])
    m = s.expect(r'\[SHELL\] start pid=(\d+) ppid=(\d+)')
    require(int(m[1]) == shell and int(m[2]) == init and shell != init, 'init/Shell PID 层级错误')
    s.expect(r'~ # ')
    return init, shell

def shell_command(s, shell, command, ending=b'\r'):
    begin = len(s.text)
    s.send(command.encode() + ending)
    s.expect(r'~ # ')
    segment = s.text[begin:]
    forks = re.findall(r'\[K\] fork parent=(\d+) child=(\d+)', segment)
    child = [int(c) for p, c in forks if int(p) == shell]
    require(len(child) == 1, '每个 Shell 命令必须 fork 一次，不能覆盖 Shell')
    child = child[0]
    error_command = command == 'missing_program' or len(command.encode()) >= 256
    require(re.search(r'\[K\] exec pid=%d\b' % child, segment) is not None or error_command, '子进程没有 exec')
    require(re.search(r'\[K\] reap parent=%d child=%d\b' % (shell, child), segment) is not None, '提示符恢复前 Shell 必须 wait 到自己的子进程')
    if command == 'hello_world':
        require(re.search(r'Hello World!, my pid: %d\b' % child, segment) is not None, 'Hello PID 与实际子进程不符')
        require(re.search(r'\[K\] exit pid=%d code=0\b' % child, segment) is not None, 'Hello 没有正常退出')
    if error_command:
        require(re.search(r'\[K\] exit pid=%d code=[1-9]\d*\b' % child, segment) is not None,
                '不存在或超长程序名应通过非零子进程退出报告错误')
    return child

def shell_exit(s, init, shell, power=False):
    s.send(b'exit\r')
    exit_event(s, shell)
    s.expect(r'\[K\] reap parent=%d child=%d code=0' % (init, shell))
    s.expect(r'\[INIT\] reap child=%d status=0' % shell)
    s.expect(r'\[INIT\] shell exited; request poweroff')
    s.expect(r'\[K\] reboot command=0x4321fedc')
    if power:
        s.natural_exit()
        require('poweroff returned=' not in s.text, 'reboot 返回了，未关机')
    require(len(re.findall(r'\[SHELL\] start pid=', s.text)) == 1, '出现第二个 Shell')

def run_case(name, s):
    if name == 'exec':
        pid = int(s.expect(r'My PID: (\d+)')[1])
        s.expect(r'This is before exec')
        s.expect(r'Hello World!, my pid: %d\b' % pid)
        exit_event(s, pid)
        require('This is after exec' not in s.text, 'exec 成功后仍执行旧程序')
    elif name == 'wait':
        got = int(s.expect(r'Wait complete! The process pid (\d+)')[1])
        waiting = re.search(r'Waiting for children with pid (\d+)', s.text)
        require(waiting is not None, '缺少 wait 目标 PID')
        child = int(waiting[1])
        require(got == child, 'wait 返回 PID 不对应退出子进程')
        done = s.text.find('Done!')
        exited = re.search(r'\[K\] exit pid=%d code=0\b' % child, s.text)
        complete = s.text.find('Wait complete!')
        require(done >= 0 and exited is not None and done < exited.start() < complete,
                'Wait complete 必须出现在子进程完成和真实退出之后')
        exit_event(s, fork_parent(s, child))
    elif name == 'combo':
        child = int(s.expect(r'\[COMBO\] before exec pid=(\d+)')[1])
        s.expect(r'Hello World!, my pid: %d\b' % child)
        exit_event(s, child)
        s.expect(r'\[COMBO\] expected=%d got=%d status=0' % (child, child))
        exit_event(s, fork_parent(s, child))
    elif name == 'status':
        m = s.expect(r'\[STATUS\] expected=(\d+) got=(\d+) raw=(\d+) exited=(\d+) code=(\d+)')
        require(m[1] == m[2] and tuple(map(int, m.groups()[2:])) == (1792, 1, 7), 'wait status ABI 错误')
        exit_event(s, fork_parent(s, int(m[1])))
    elif name == 'reboot_abi':
        s.expect(r'\[REBOOT-ABI\] bad_magic rc=-1 errno=22')
        s.expect(r'\[REBOOT-ABI\] bad_command rc=-1 errno=22')
        only_process_exit(s)
    elif name.startswith('read_'):
        s.expect(r'\[READ\] ready')
        data = {'read_cr':b'ab\r', 'read_lf':b'ab\n', 'read_bound':b'abcd', 'read_eof':b'\x04'}[name]
        s.send(data)
        m = s.expect(r'\[READ\] n=(\d+) bytes=([0-9a-f,]+) guard=(\w+)')
        wanted = {'read_cr':('3','61,62,0a,00'), 'read_lf':('3','61,62,0a,00'),
                  'read_bound':('4','61,62,63,64'), 'read_eof':('0','00,00,00,00')}[name]
        require((m[1], m[2]) == wanted and m[3] == 'GUAR', 'read 长度、CR/LF 或缓冲区边界错误')
        only_process_exit(s)
    elif name == 'shell':
        init, shell = shell_start(s)
        s.send(b'\r\n')
        s.expect(r'~ # ')
        c1 = shell_command(s, shell, 'hello_world', b'\r')
        c2 = shell_command(s, shell, 'hello_world', b'\n')
        require(c1 != c2, '连续运行未创建不同子进程')
        shell_command(s, shell, 'missing_program', b'\r')
        shell_command(s, shell, 'a' * 300, b'\r')
        s.send(b'a' * 1100 + b'\r')
        s.expect(r'\[SHELL\] input too long')
        s.expect(r'~ # ')
        shell_exit(s, init, shell)
    elif name == 'shell_eof':
        init, shell = shell_start(s)
        s.send(b'\x04')
        s.expect(r'\[SHELL\] EOF pid=%d' % shell)
        exit_event(s, shell)
        s.expect(r'\[INIT\] reap child=%d status=0' % shell)
    elif name in ('reparent_live', 'reparent_zombie'):
        init, shell = shell_start(s)
        begin = len(s.text)
        require(init == 1, 'Reparent 必须从 init_proc 启动')
        zombie = name.endswith('zombie')
        tag = 'REP-ZOMBIE' if zombie else 'REP-LIVE'
        s.send(b'reparent_zombie\r' if zombie else b'reparent\r')
        m = s.expect(r'\[' + tag + r'\] parent=(\d+) child=(\d+) ')
        parent, child = int(m[1]), int(m[2])
        require(len({init, shell, parent, child}) == 4, '没有建立 init → Shell → 原父 → 子进程层级')
        s.expect(r'\[K\] reap parent=%d child=%d code=%d' % (init, child, 23 if zombie else 0))
        s.expect(r'\[INIT\] reap child=%d status=%d' % (child, 23 << 8 if zombie else 0))
        segment = s.text[begin:]
        require(re.search(r'\[K\] exit pid=%d code=0 remaining=0' % parent, segment) is not None,
                '原父进程没有真正退出或 children 未清空')
        # 读取实际树；活子在观察时允许已运行成 Zombie，不固定调度时机。
        tree = r'\[K\] tree pid=%d ppid=%d owners=1 owner=%d zombie=%s' % (child, init, init, '1' if zombie else '[01]')
        require(re.search(tree, segment) is not None, '父引用与 init.children 所属不一致')
        if not zombie:
            require(re.search(r'\[REP-LIVE\] child=%d original=%d ppid=%d' % (child, parent, init), segment) is not None,
                    '孤儿实际 getppid 未变为 init')
        else:
            require('confirmed_zombie=1' in segment, '没有同步到真实 Zombie')
        # Shell 提示符可能早于或晚于孤儿回收，不固定调度顺序。
        shell_reap = r'\[K\] reap parent=%d child=%d code=0' % (shell, parent)
        if not re.search(shell_reap, s.text):
            s.expect(shell_reap)
        if '~ # ' not in s.text[begin:]:
            s.expect(r'~ # ')
        s.cursor = len(s.text)
        shell_command(s, shell, 'hello_world')
        shell_exit(s, init, shell)
    elif name == 'poweroff':
        init, shell = shell_start(s)
        shell_exit(s, init, shell, power=True)
    else:
        raise ValueError(name)

GROUPS = {
    'base': [('exec','exec'), ('wait','wait'), ('combo','wait_exec'), ('status','status_probe'),
             ('read_cr','read_probe'), ('read_lf','read_probe'), ('read_bound','read_probe'), ('read_eof','read_probe'), ('reboot_abi','reboot_probe')],
    'shell': [('shell','init_proc'), ('shell_eof','init_proc')],
    'reparent': [('reparent_live','init_proc'), ('reparent_zombie','init_proc')],
    'poweroff': [('poweroff','init_proc')],
}

def main():
    def positive_timeout(value):
        number = float(value)
        if not math.isfinite(number) or number <= 0:
            raise argparse.ArgumentTypeError('timeout 必须是有限正数')
        return number

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('selection', nargs='?', default='all', choices=['base','shell','reparent','poweroff','all'])
    parser.add_argument('--output', type=Path, default=ROOT / 'test-results')
    parser.add_argument('--timeout', type=positive_timeout, default=120)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    selected = ['base','shell','reparent'] if args.selection == 'all' else [args.selection]
    report = {'schema_version':1, 'selection':args.selection, 'status':'passed',
              'optional':{'poweroff':'not_checked'}, 'cases':[], 'complete':False}
    total = sum(len(GROUPS[group]) for group in selected)
    suite_started = time.monotonic()
    code = 0

    def save_report(complete):
        report['complete'] = complete
        report['status'] = 'error' if code in (2, 130) else ('failed' if code else 'passed')
        if args.selection == 'poweroff':
            report['optional']['poweroff'] = report['status'] if complete and code != 130 else 'not_checked'
        report['exit_code'] = code
        temporary = args.output / 'result.json.tmp'
        temporary.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
        temporary.replace(args.output / 'result.json')

    save_report(False)
    for group in selected:
        for name, program in GROUPS[group]:
            entry = {'name':name, 'group':group, 'program':program, 'status':'passed', 'reason':'语义检查通过',
                     'log':name + '.log', 'termination':'not_started'}
            started = time.monotonic()
            s = None
            print('[%d/%d] START %s：每项时限 %.1fs；日志 %s' %
                  (len(report['cases']) + 1, total, name, args.timeout, args.output / entry['log']), flush=True)
            try:
                s = Session(program, args.output / entry['log'], args.timeout)
                run_case(name, s)
            except (AssertionError, TimeoutError) as error:
                entry.update(status='failed', reason=str(error))
                code = max(code, 1)
            except Exception as error:
                entry.update(status='error', reason=repr(error))
                code = 2
            except KeyboardInterrupt:
                entry.update(status='error', reason='人工中断，已停止后续测试')
                code = 130
            finally:
                if s:
                    try:
                        s.close()
                    except Exception as error:
                        entry.update(status='error', reason='清理失败：' + repr(error))
                        if code != 130:
                            code = 2
                    entry['termination'] = s.termination
                    # 关闭时收到的尾部输出同样参与判定。
                    if code != 130 and FAULT.search(s.text):
                        entry.update(status='failed', reason='日志尾部出现异常')
                        code = max(code, 1)
                    before_cleanup = ANSI.sub('', s.raw[:s.cleanup_offset].decode('utf-8', 'replace'))
                    if code != 130 and re.search(r'error:|make: \*\*\*', before_cleanup) and 'error: Error' not in before_cleanup:
                        entry.update(status='error', reason='构建/运行命令失败')
                        code = 2
                    if name == 'poweroff' and entry['status'] == 'passed' and s.termination != 'natural':
                        entry.update(status='failed', reason='关机后仍需清理进程组，不算自然关机成功')
                        code = max(code, 1)
                entry['duration_seconds'] = round(time.monotonic() - started, 3)
                report['cases'].append(entry)
                print('%s %s（%.1fs）：%s' % (entry['status'].upper(), name,
                      entry['duration_seconds'], entry['reason']), flush=True)
                save_report(False)
            if code == 130:
                return code
    save_report(True)
    print('测试结束：%s，共 %.1fs；结果 %s' %
          (report['status'], time.monotonic() - suite_started, args.output / 'result.json'), flush=True)
    if args.selection != 'poweroff':
        print('选做关机：未检查（not_checked）')
    return code

if __name__ == '__main__':
    def interrupt(_signal, _frame):
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, interrupt)
    try:
        raise SystemExit(main())
    except KeyboardInterrupt:
        raise SystemExit(130)
