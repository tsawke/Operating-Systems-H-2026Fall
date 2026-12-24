#!/usr/bin/env python3
"""运行真实 Shell 与用户测试，核对内核生命周期和数据路径。"""
import argparse
import hashlib
import json
import math
import os
import re
import signal
import time
from pathlib import Path

from runtime import ROOT, PROJECT, FAULT, Session, require

VERSION = 'lab10-20261123.1'
PROMPT = r'~ # '
WAIT = r'\[SHELL\] wait expected=(\d+) got=(\d+) status=(\d+)'
BASE = ('read_stdin', 'fd_probe', 'hello_world')
PIPE = ('pipe', 'pipe_probe')
RAMFS = ('ramfs', 'ramfs_probe', 'ramfs_probe')
MPROTECT = ('mprotect_demo', 'mprotect_restore', 'mprotect_multi', 'mprotect_fork')
DIAGNOSTIC = ('mprotect_diag',)


def shell_start(session):
    session.expect(r'\[SHELL\] start pid=\d+ ppid=\d+')
    session.expect(PROMPT)


def shell_errors(session):
    session.send(b'lab9-no-such-program\r')
    session.expect(r'\[SHELL\] command=lab9-no-such-program pid=\d+')
    session.expect(r'\[SHELL\] exec failed command=lab9-no-such-program errno=\d+')
    wait = session.expect(WAIT)
    child, got, status = map(int, wait.groups())
    require(child == got and status == 127 << 8, 'Shell 未报告 exec 失败状态')
    session.expect(PROMPT)

def command(session, program):
    start = session.cursor
    session.send(program.encode() + b'\r')
    session.expect(r'\[SHELL\] command=' + program + r' pid=\d+')
    if program == 'read_stdin':
        session.expect(r'\[TEST\] stdin ready')
        session.send(b'abcd\r\n')
        session.expect(r'\[TEST\] stdin bound ok')
        session.send(b'\x04')
    wait = session.expect(WAIT)
    session.expect(PROMPT)
    child, got, status = map(int, wait.groups())
    segment = session.text[start:session.cursor]
    shell = int(re.search(r'\[SHELL\] command=' + program + r' pid=(\d+)', segment)[1])
    require(child == got and status == 0, f'{program} 失败，wait status={status}')
    require('[TEST FAIL]' not in segment, f'{program} 的用户断言失败')
    require(f'[K] fork parent={shell} child={child}' in segment and
            f'[K] exec pid={child}' in segment and
            f'[K] exit pid={child} code=0' in segment and
            f'[K] reap parent={shell} child={child} code=0' in segment,
            f'{program} 缺少 Shell 子进程的实际生命周期证据')
    return child, segment


def children(text, parent, count):
    reaped = re.findall(rf'\[TEST\] child-reaped parent={parent} child=(\d+)\n', text)
    forked = re.findall(rf'\[K\] fork parent={parent} child=(\d+)\n', text)
    require(len(reaped) == count and len(set(reaped)) == count and sorted(forked) == sorted(reaped),
            '子进程数量、创建与用户态 wait 结果不一致')
    for child in reaped:
        require(f'[K] exit pid={child} code=0\n' in text and
                f'[K] reap parent={parent} child={child} code=0\n' in text,
                '缺少子进程正常退出或内核回收')
    return list(map(int, reaped))


def pipe_pair(text, direction, count, pid):
    wait = re.findall(rf'\[PIPE\] wait {direction} id=(\d+) pid={pid} bytes=0\n', text)
    resume = re.findall(rf'\[PIPE\] resume {direction} id=(\d+) pid={pid} bytes={count}\n', text)
    require(set(wait) & set(resume), f'缺少同一管道的 {direction} 等待与恢复')


def inspect_mprotect(program, pid, segment):
    count = {'mprotect_demo': 1, 'mprotect_restore': 0, 'mprotect_multi': 2,
             'mprotect_fork': 1, 'mprotect_diag': 0}[program]
    arms = re.findall(r'\[L10 ARM\] pid=(\d+) phase=(\d+) addr=(0x[0-9a-f]+) pc=(0x[0-9a-f]+)\n', segment)
    faults = re.findall(r'\[L10 EXPECTED\] pid=(\d+) phase=(\d+) addr=(0x[0-9a-f]+) pc=(0x[0-9a-f]+) kind=StorePageFault\n', segment)
    reaps = re.findall(rf'\[L10 REAP\] parent={pid} child=(\d+) phase=(\d+) code=197\n', segment)
    forked = re.findall(rf'\[K\] fork parent={pid} child=(\d+)\n', segment)
    require(len(arms) == len(faults) == len(reaps) == len(forked) == count,
            '预期故障的登记、异常、退出回收或实际子进程数不符')
    require(arms == faults and len({row[0] for row in arms}) == count,
            '故障进程、阶段、地址或写入 PC 与登记不一致')
    require(sorted(forked) == sorted(child for child, _ in reaps), '预期故障子进程没有全部回收')
    for child, phase in reaps:
        require((child, phase) in [(row[0], row[1]) for row in arms], '回收阶段错误')
        require(f'[K] exit pid={child} code=197\n' in segment and
                f'[K] reap parent={pid} child={child} code=197\n' in segment,
                '预期故障必须终止子进程并由父进程实际回收')
    if program == 'mprotect_demo':
        for marker in ('rw write readback=100', 'ro readback=100', 'demo complete'):
            require('[L10 TEST] ' + marker in segment, '缺少真实数据阶段 ' + marker)
    marker = {'mprotect_restore': 'restore retained data and writes complete',
              'mprotect_multi': 'two pages and untouched neighbors complete',
              'mprotect_fork': 'fork preserves permissions complete',
              'mprotect_diag': 'bounded invalid parameters complete'}.get(program)
    if marker:
        require('[L10 TEST] ' + marker in segment, '缺少用例完成证据')
    return [{'pid': int(row[0]), 'phase': int(row[1]), 'address': row[2], 'pc': row[3],
             'kind': 'StorePageFault', 'exit_code': 197} for row in faults]


def inspect(program, pid, segment):
    if program in MPROTECT + DIAGNOSTIC:
        return inspect_mprotect(program, pid, segment)
    if program == 'hello_world':
        require('Hello World!' in segment, '缺少实际终端输出')
    elif program == 'read_stdin':
        require('[TEST] stdin bound ok' in segment and '[TEST] stdin eof ok' in segment, '缺少 stdin 长度与 EOF')
    elif program == 'fd_probe':
        children(segment, pid, 1)
        require('[TEST] stderr ok\n' in segment and '[TEST] fd close reuse fork writev exit-eof ok' in segment,
                '缺少 FD 实际读写与回归结果')
    elif program == 'pipe':
        child, = children(segment, pid, 1)
        pipe_pair(segment, 'read', 18, child)
        require("Child: Read 'Hello from parent!' from pipe" in segment and '[TEST] pipe-demo ok' in segment,
                '缺少真实管道传输')
    elif program == 'pipe_probe':
        children(segment, pid, 2)
        pipe_pair(segment, 'write', 777, pid)
        pipe_pair(segment, 'read', 0, pid)
        for marker in ('wrap write=60000+12000 read=59000+13000 content ok',
                       'writer-first child content ok', 'full writer resume short=777 ok',
                       'blocked reader exit-eof ok', 'pipe-probe ok'):
            require('[TEST] '+marker in segment, '缺少管道断言完成标记 '+marker)
    elif program == 'ramfs':
        child, = children(segment, pid, 1)
        require('Content of hello: Hello\n' in segment and 'Content of world: World\n' in segment
                and '[TEST] ramfs-demo ok' in segment, '讲义示例数据不独立')
        require(segment.count(f'[VFS] write pid={pid} offset=0 bytes=5\n') == 2 and
                segment.count(f'[VFS] read pid={child} offset=0 bytes=5\n') == 2, '缺少真实 inode I/O')
    elif program == 'ramfs_probe':
        child, = children(segment, pid, 1)
        require('[TEST] ramfs-probe shared offset retained data 8192 ok' in segment, '缺少独立数据或偏移验证')
        for name, count in (('note', 13), ('notes', 57), ('note-very-long', 1025), ('note-8192', 8192)):
            for actor in (pid, child):
                require(f'[TEST] file name={name} bytes={count} pid={actor}\n' in segment, '缺少文件逐字节检查')
        for operation, actor in (('write', pid), ('read', pid), ('read', child)):
            require(f'[VFS] {operation} pid={actor} offset=0 bytes=8192\n' in segment, '缺少真实 8192 字节 I/O')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('selection', choices=['base', 'pipe', 'ramfs', 'mprotect', 'diagnostic', 'all', *BASE, *PIPE, *MPROTECT, *DIAGNOSTIC, 'ramfs_probe', 'build'])
    parser.add_argument('--output', type=Path)
    parser.add_argument('--runtime-timeout', type=float, default=75)
    parser.add_argument('--build-timeout', type=float, default=600)
    args = parser.parse_args()
    out = (args.output or ROOT / 'results' / str(time.time_ns())).resolve()
    if out.exists():
        out = out / str(time.time_ns())
    out.mkdir(parents=True)
    print(f'实际物理目录 {ROOT.resolve()}')
    report = {'version': VERSION, 'complete': False, 'status': 'running', 'exit_code': None,
              'config': vars(args) | {'output': str(out), 'offline': os.environ.get('CARGO_NET_OFFLINE', 'unset')},
              'root': str(ROOT.resolve()), 'project_path': str(PROJECT.resolve()), 'cases': []}
    def save():
        for file in (out/'result.json', ROOT/'result.json'):
            tmp = file.with_suffix('.tmp')
            tmp.write_text(json.dumps(report, indent=2, ensure_ascii=False)+'\n')
            tmp.replace(file)
    session = None
    started = time.monotonic()
    code = 0
    active = None
    save()
    try:
        os.getcwd()
        physical = str(ROOT.resolve())
        require(physical.isascii() and not any(c.isspace() for c in physical)
                and '/.Trash/' not in physical and '/.Trashes/' not in physical,
                '请进入无空白 ASCII 实验路径并重新 cd')
        require(all(math.isfinite(t) and t>0 for t in (args.runtime_timeout,args.build_timeout)),
                '时限必须为有限正数')
        report['source_sha256'] = {
            str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in sorted(ROOT.rglob('*')) if path.is_file()
            and not set(path.relative_to(ROOT).parts) & {'target', 'results', '__pycache__', '.git'}
            and out not in path.parents
            and path.name not in ('result.json', 'qemu.log', 'result.tmp')
        }
        fingerprint = report['source_sha256']['lab10-mprotect/src/syscall/mprotect.rs']
        print(f'验收器 {VERSION}，mprotect.rs SHA-256 {fingerprint}。请先保存编辑。', flush=True)
        report['log'] = str(out/'session.log')
        report['events'] = str(out/'session.events.jsonl')
        print(f'START {args.selection}，日志 {report["log"]}', flush=True)
        save()
        command_line = ['make', 'build' if args.selection == 'build' else 'run']
        report['command'] = command_line
        session = Session('init_proc', out/'session.log', args.build_timeout,
                          {'command': command_line, 'runtime_timeout': args.runtime_timeout})
        if args.selection == 'build':
            active = {'name': 'build', 'status': 'running'}
            report['cases'].append(active)
        else:
            shell_start(session)
            programs = {'base': BASE, 'pipe': PIPE, 'ramfs': RAMFS, 'mprotect': MPROTECT, 'diagnostic': DIAGNOSTIC, 'all': BASE+PIPE+RAMFS+MPROTECT+DIAGNOSTIC}.get(args.selection,(args.selection,))
            for program in programs:
                print(f'START guest {program}', flush=True)
                active = {'name': program, 'status': 'running'}
                report['cases'].append(active)
                save()
                pid, segment = command(session, program)
                evidence = inspect(program, pid, segment)
                if evidence is not None:
                    active['expected_faults'] = evidence
                active.update(status='passed', pid=pid)
                active = None
                save()
            if args.selection in ('base', 'all'):
                active = {'name': 'shell-exec-error', 'status': 'running'}
                report['cases'].append(active)
                save()
                shell_errors(session)
                active['status'] = 'passed'
                save()
            active = {'name': 'shutdown', 'status': 'running'}
            report['cases'].append(active)
            session.send(b'exit\r')
            end = session.expect(r'\[SHELL\] exit pid=(\d+)')
            shell = int(end[1])
            session.expect(r'\[K\] exit pid='+str(shell)+r' code=0')
            session.expect(r'\[K\] reap parent=\d+ child='+str(shell)+r' code=0')
            session.expect(r'\[INIT\] shell exited; request poweroff')
            session.expect(r'\[K\] reboot command=0x4321fedc')
        session.natural_exit()
        active['status'] = 'passed'
    except KeyboardInterrupt:
        code = 130
        report['reason'] = '人工中断'
    except TimeoutError as exc:
        code = 4
        report['reason'] = str(exc)
    except Exception as exc:
        raw = session.text if session else ''
        if session is None or re.search(r'command not found|没有找到|缺少工具|no matching package|failed to download|not installed', raw, re.I):
            code = 3
        elif re.search(r'(^|\n)\s*(error(?:\[[^]]+\])?:|[^\n]+: (fatal )?error:)|could not compile',raw):
            code = 2
        else:
            code = 1
        report['reason'] = str(exc)
    finally:
        if session:
            try:
                session.close()
                require(not session.group_alive(), '清理后还有本次进程')
                if code == 0:
                    require(session.termination == 'natural' and not FAULT.search(session.text),
                            '未自然退出或日志尾部异常')
            except Exception as exc:
                report['cleanup_error'] = str(exc)
                if not code: code = 1
            report['termination'] = session.termination
            report['command_exit_code'] = session.proc.returncode
            report['pgid'] = session.pgid
        status = {0:'passed',1:'failed',2:'compile_error',3:'environment_error',4:'timeout',130:'interrupted'}[code]
        if active is not None and code:
            active['status'] = status
        report.update(status=status, exit_code=code, complete=code == 0, seconds=round(time.monotonic()-started,3))
        save()
        print(f'{status}，退出码 {code}，结果 {out / "result.json"}', flush=True)
    return code


if __name__ == '__main__':
    def interrupt(sig, frame):
        raise KeyboardInterrupt
    signal.signal(signal.SIGINT, interrupt)
    signal.signal(signal.SIGTERM, interrupt)
    raise SystemExit(main())
