#!/usr/bin/env python3
"""构建并在 Lab11 Shell 中运行公开探针；分别记录环境、编译与 guest 日志。"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import signal
import sys
import tempfile
import time

from runtime import FAULT, PROJECT, ROOT, Session, require

BASE = ('hello_world', 'stack_probe', 'pipe', 'ramfs', 'fork_time', 'fork_exec_time')
MMAP = ('mmap_test', 'mmap_limits')
ANON = ('anon_probe', 'mmap_anon_test')
SUITES = {'base': BASE, 'mmap': MMAP, 'anon': ANON, 'all': BASE + MMAP + ANON}
VM = re.compile(r'\[VM\] phase=([\w-]+) pid=(\d+) base=(0x[0-9a-fA-F]+) bytes=(\d+) pages=(-?\d+)\n')
WAIT = r'\[SHELL\] wait expected=(\d+) got=(-?\d+) status=(\d+)'
PROMPT = r'~ # '
ENV_ERROR = re.compile(r'missing (?:tool|package)|failed to download|no matching package|command not found|not installed|failed to load source|failed to get .* as a dependency|could not execute|could not read.*rust-toolchain', re.I)


def exit_links(segment, parent, child, code):
    for line in (f'[K] fork parent={parent} child={child}', f'[K] exit pid={child} code={code}',
                 f'[K] reap parent={parent} child={child} code={code}'):
        require(line + '\n' in segment, f'缺少进程记录 {line}')


def command(session, name, shell):
    start = session.cursor
    session.send(name.encode('ascii') + b'\r')
    session.expect(r'\[SHELL\] command=' + re.escape(name) + rf' pid={shell}\b')
    wait = session.expect(WAIT)
    session.expect(PROMPT)
    child, got, status = map(int, wait.groups())
    require(got == child and child > 0 and status % 256 == 0, f'{name} 回收/退出状态 {got}/{status}')
    segment = session.text[start:session.cursor]
    code = status // 256
    exit_links(segment, shell, child, code)
    if name != 'lab11_missing':
        require(f'[K] exec pid={child}\n' in segment, f'{name} 没有实际 exec')
    return child, code, segment


def verify_children(text, parent, count):
    forked = re.findall(rf'\[K\] fork parent={parent} child=(\d+)\n', text)
    reaped = re.findall(rf'\[TEST\] child-reaped parent={parent} child=(\d+)\n', text)
    require(len(forked) == count and len(set(forked)) == count and sorted(forked) == sorted(reaped),
            f'创建与用户态回收记录应对应 {count} 名不同子进程')
    for child in forked:
        exit_links(text, parent, int(child), 0)
    return list(map(int, forked))


def inspect(name, pid, code, text):
    if name in ANON and code == 77:
        require(text.count('[TEST] anonymous unsupported errno=38\n') == 1
                and not VM.search(text), '待完成标志缺少实际 mmap ENOSYS')
        return {'status': 'not_implemented', 'errno': 'ENOSYS'}
    if name == 'lab11_missing':
        require(code == 127 and '[SHELL] exec failed command=lab11_missing errno=2\n' in text
                and f'[K] exec pid={pid}\n' not in text, '缺失程序应以 ENOENT 报告并正常回收')
        return {}
    require(code == 0 and '[TEST FAIL]' not in text,
            f'{name} 退出码 {code}。' + ' '.join(re.findall(r'\[TEST FAIL\][^\n]+', text)))
    records = [{'phase': p, 'pid': int(i), 'base': int(a, 16), 'bytes': int(n), 'pages': int(k)}
               for p, i, a, n, k in VM.findall(text)]
    expected = {
        'stack_probe': [('stack-before', 0), ('stack-after', 1)],
        'mmap_test': [('file-before', 0), ('file-first', 1), ('file-after', 2)],
        'anon_probe': [('anon-reserved', 0), ('anon-second', 0), ('anon-touched', 3),
                       ('anon-second-touched', 1), ('anon-child-inherited', 3),
                       ('anon-child-hole', 4), ('anon-parent-before-hole', 3),
                       ('anon-parent-after-hole', 4)],
        'mmap_anon_test': [('large-reserved', 0), ('large-parent-touched', 2), ('large-parent-after-fork', 2)],
    }.get(name, [])
    require([(r['phase'], r['pages']) for r in records] == expected, f'{name} 页表观测缺项或数量不符')
    for r in records:
        require(r['base'] > 0 and r['base'] % 4096 == 0 and r['bytes'] > 0, '页表观测范围无效')
    child_count = {'pipe': 1, 'ramfs': 1, 'fork_time': 100, 'fork_exec_time': 100, 'anon_probe': 1, 'mmap_anon_test': 100}
    children = verify_children(text, pid, child_count[name]) if name in child_count else []
    for r in records:
        owner = children[0] if r['phase'].startswith('anon-child-') else pid
        require(r['pid'] == owner, f'{r["phase"]} 观测 PID 没有对应实际进程')
    required = {
        'hello_world': rf'Hello World!, my pid: {pid}\n',
        'stack_probe': r'\[TEST\] stack content checked\n',
        'pipe': r'\[TEST\] pipe data and EOF checked\n',
        'ramfs': r'\[TEST\] ramfs bulk data checked\n',
        'mmap_test': r'\[TEST\] file content=Hello World\n\[TEST\] file cleanup=(?:munmap|exit)\n',
        'mmap_limits': r'\[TEST\] range errors and overlap checked\n',
        'anon_probe': rf'\[TEST\] anonymous private parent={pid} child=\d+\n',
    }.get(name)
    if required:
        require(re.search(required, text), f'{name} 缺少完成数据检查的记录')
    if name == 'anon_probe':
        first, second = records[0], records[1]
        first_end = first['base'] + (first['bytes'] + 4095) // 4096 * 4096
        require(second['base'] >= first_end or first['base'] >= second['base'] + second['bytes'],
                '匿名保留区重叠')
        for r in records:
            reference = second if 'second' in r['phase'] else first
            require((r['base'], r['bytes']) == (reference['base'], reference['bytes']),
                    '父子或前后阶段的观测区间不一致')
        require(f'[TEST] anonymous private parent={pid} child={children[0]}\n' in text,
                '隔离检查没有对应已回收的子进程')
    elapsed = None
    if name in ('fork_time', 'fork_exec_time'):
        elapsed = re.findall(r'Total time: (\d+) microseconds\n', text)
        require(len(elapsed) == 1, f'{name} 缺少实际计时')
        if name == 'fork_exec_time':
            require(set(re.findall(r'Hello World!, my pid: (\d+)\n', text)) == set(map(str, children))
                    and all(f'[K] exec pid={child}\n' in text for child in children),
                    'fork_exec_time 子进程未实际完成 exec')
    if name == 'mmap_anon_test':
        require(all(r['base'] == records[0]['base'] and r['bytes'] == 100 * 1024**2 for r in records),
                '100 MiB 工作区观测不一致')
        elapsed = re.findall(r'\[TEST\] anonymous workload bytes=104857600 forks=100 elapsed_ms=(\d+)\n', text)
        require(len(elapsed) == 1, '100 次 fork 工作负载未完整结束')
    return {'exit': code, 'resident': records, 'children': children,
            'guest_elapsed': int(elapsed[0]) if elapsed else None,
            'guest_elapsed_unit': 'ms' if name == 'mmap_anon_test' else 'us' if elapsed else None}


def fingerprint():
    excluded = {'target', 'results', '__pycache__', '.git'}
    selected = [*PROJECT.joinpath('src').rglob('*.rs'), *PROJECT.joinpath('user').glob('*'),
                *PROJECT.glob('*.toml'), PROJECT/'Cargo.lock', PROJECT/'Makefile',
                *ROOT.joinpath('tests').glob('*.py'), *ROOT.joinpath('scripts').glob('*.sh')]
    hashes = {}
    for path in sorted(selected):
        rel = path.relative_to(ROOT)
        if path.is_file() and rel.name != 'progs.rs' and not excluded.intersection(rel.parts):
            hashes[str(rel)] = hashlib.sha256(path.read_bytes()).hexdigest()
    encoded = json.dumps(hashes, sort_keys=True).encode()
    return {'sha256': hashlib.sha256(encoded).hexdigest(), 'files': hashes}


def atomic(path, report):
    fd, name = tempfile.mkstemp(prefix='.result-', dir=path.parent)
    try:
        with os.fdopen(fd, 'w') as dest:
            json.dump(report, dest, indent=2, ensure_ascii=False)
            dest.write('\n')
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('selection', help='base, mmap, anon, all, build 或单个用户程序')
    p.add_argument('--output', type=Path, help='新结果目录或新结果目录的父目录')
    p.add_argument('--env-timeout', type=float, default=40)
    p.add_argument('--build-timeout', type=float, default=600)
    p.add_argument('--boot-timeout', type=float, default=80)
    p.add_argument('--runtime-timeout', type=float, default=150)
    args = p.parse_args()
    if not all(math.isfinite(t) and t > 0 for t in
               (args.env_timeout, args.build_timeout, args.boot_timeout, args.runtime_timeout)):
        p.error('所有时限必须为有限正数')
    requested = (args.output or ROOT/'results'/str(time.time_ns())).resolve()
    if requested.exists():
        requested = requested / str(time.time_ns())
    requested.mkdir(parents=True)
    selected = args.selection
    programs = list(SUITES.get(selected, (selected,))) if selected != 'build' else []
    if selected in ('all', 'base'):
        programs.append('lab11_missing')
    report = {
        'version': 'lab11-public-1', 'selection': selected, 'complete': False,
        'cargo_offline': os.environ.get('CARGO_NET_OFFLINE', 'unset'),
        'project': str(PROJECT), 'result_dir': str(requested), 'status': 'running',
        'exit_code': None, 'termination': 'not_started', 'stages': [], 'cases': [],
        'expected_cases': programs + (['shutdown'] if programs else []),
        'budgets_seconds': {k: v for k, v in vars(args).items() if k.endswith('_timeout')},
    }
    started = time.monotonic()
    session = None
    stage = None
    active = None
    status = 'passed'
    codes = {'passed': 0, 'failed': 1, 'compile_error': 2, 'environment_error': 3,
             'timeout': 4, 'not_implemented': 5, 'interrupted': 130}

    def save():
        for target in (requested/'result.json', ROOT/'result.json'):
            atomic(target, report)

    def start_stage(name, argv, budget, boot_marker=False):
        nonlocal session, stage
        log = requested/(name + '.log')
        stage = {'name': name, 'command': argv, 'log': str(log),
                 'events': str(log.with_suffix('.events.jsonl')), 'status': 'running'}
        report['stages'].append(stage)
        print(f'START {name}，预算 {budget:g}s，日志 {log}', flush=True)
        save()
        session = Session('init_proc', log, budget, {'command': argv,
                          'runtime_timeout': args.runtime_timeout, 'boot_marker': boot_marker, 'phase': name})

    def finish_stage():
        nonlocal session
        if session is None:
            return
        try:
            session.close()
            stage['group_clean'] = not session.group_alive()
            require(stage['group_clean'], '本次进程组清理后仍有运行任务')
            if status == 'passed':
                require(session.termination == 'natural' and not session.output_limited
                        and not FAULT.search(session.text), '命令未自然完成，或日志尾部有异常')
        finally:
            stage.update(termination=session.termination, command_exit_code=session.proc.returncode,
                         pgid=session.pgid, seconds=round(time.monotonic() - session.started, 3))
            report['termination'] = session.termination
        stage['status'] = status
        session = None

    save()
    try:
        physical = os.getcwd()
        require(physical.isascii() and not any(c.isspace() for c in physical)
                and PROJECT.is_dir() and '/.Trash/' not in physical and '/.Trashes/' not in physical,
                '请重新进入纯 ASCII 无空白的有效工程路径')
        for name in programs:
            if name != 'lab11_missing':
                require(re.fullmatch(r'[a-z][a-z0-9_]*', name)
                        and PROJECT.joinpath('user', name + '.c').is_file(), f'缺少用户态程序 {name}')
        report['source'] = fingerprint()
        start_stage('environment', [str(ROOT/'scripts/check-env.sh')], args.env_timeout)
        session.natural_exit()
        report['tool_versions'] = session.text.splitlines()
        finish_stage()
        start_stage('build', ['make', 'build'], args.build_timeout)
        session.natural_exit()
        finish_stage()
        elf_dir = PROJECT/'target/osdk'
        report['osdk_artifacts'] = {
            str(path.relative_to(PROJECT)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in sorted(elf_dir.glob('**/lab11-pagefault-osdk-bin.qemu_elf')) if path.is_file()
        }
        require('target/osdk/lab11-pagefault/lab11-pagefault-osdk-bin.qemu_elf'
                in report['osdk_artifacts'], '本次构建缺少 QEMU 内核 ELF')
        if programs:
            start_stage('guest', ['make', 'boot'], args.boot_timeout, True)
            session.expect(r'LAB11 boot default_fifo')
            init = int(session.expect(r'\[INIT\] start pid=(\d+)')[1])
            shell = int(session.expect(r'\[SHELL\] start pid=(\d+) ppid=' + str(init) + r'\b')[1])
            session.expect(PROMPT)
            for name in programs:
                print(f'START guest/{name}，日志 {stage["log"]}', flush=True)
                active = {'name': name, 'status': 'running', 'log': stage['log']}
                report['cases'].append(active)
                save()
                case_started = time.monotonic()
                pid, code, text = command(session, name, shell)
                active.update(pid=pid, wait_exit=code, status="passed")
                active.update(inspect(name, pid, code, text))
                active['seconds'] = round(time.monotonic() - case_started, 3)
                save()
                active = None
            active = {'name': 'shutdown', 'status': 'running', 'log': stage['log']}
            report['cases'].append(active)
            save()
            session.send(b'exit\r')
            session.expect(rf'\[SHELL\] exit pid={shell}\b')
            session.expect(rf'\[K\] exit pid={shell} code=0')
            session.expect(rf'\[K\] reap parent={init} child={shell} code=0')
            session.expect(r'\[INIT\] shell exited; request poweroff')
            session.expect(r'\[K\] reboot command=0x4321fedc')
            session.natural_exit()
            finish_stage()
            active['status'] = 'passed'
            require([case['name'] for case in report['cases']] == report['expected_cases'],
                    '执行用例集合不完整')
            active = None
            if any(case['status'] == 'not_implemented' for case in report['cases']):
                status = 'not_implemented'
        report['complete'] = True
    except KeyboardInterrupt:
        status, report['reason'] = 'interrupted', '人工中断'
    except TimeoutError as error:
        status, report['reason'] = 'timeout', str(error)
    except Exception as error:
        last = stage['name'] if stage else 'environment'
        raw = session.text if session else ''
        status = ('environment_error' if last == 'environment' or ENV_ERROR.search(raw)
                  else 'compile_error' if last == 'build'
                  else 'failed')
        report['reason'] = str(error)
    finally:
        if session:
            try:
                finish_stage()
            except BaseException as error:
                report['cleanup_error'] = str(error)
                if status == 'passed':
                    status = 'failed'
        if active is not None and status != 'passed':
            active.update(status=status, reason=report.get('reason', report.get('cleanup_error')))
        if stage is not None and stage['status'] == 'running':
            stage['status'] = status
        report.update(status=status, exit_code=codes[status], seconds=round(time.monotonic() - started, 3))
        save()
        print(f'{status}，退出码 {codes[status]}，结果 {requested / "result.json"}', flush=True)
        if report.get('reason'):
            print(report['reason'], file=sys.stderr, flush=True)
    return codes[status]


if __name__ == '__main__':
    def interrupt(_sig, _frame):
        raise KeyboardInterrupt

    for sig in (signal.SIGINT, signal.SIGTERM):
        signal.signal(sig, interrupt)
    raise SystemExit(main())
