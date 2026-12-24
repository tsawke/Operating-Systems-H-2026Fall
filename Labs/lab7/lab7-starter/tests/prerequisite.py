"""Lab6 最终修正版语义检查，作为 Lab7 前置回归。"""
import re
from runtime import require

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
    # RR 下子 Shell 可以先于父进程的 shell= 日志运行，不固定父子打印顺序。
    begin=s.cursor
    while True:
        s.check_deadline('init/Shell 启动记录及提示符')
        s.pump(.05)
        segment=s.text[begin:]
        a=re.search(r'\[INIT\] start pid=(\d+)[^\n]*\n',segment)
        b=re.search(r'\[INIT\] shell=(\d+)[^\n]*\n',segment)
        c=re.search(r'\[SHELL\] start pid=(\d+) ppid=(\d+)[^\n]*\n',segment)
        prompt=re.search(r'~ # ',segment)
        if a and b and c and prompt:
            init,shell=int(a[1]),int(b[1])
            require(int(c[1])==shell and int(c[2])==init and shell!=init,'init/Shell PID 层级错误')
            s.cursor=begin+max(a.end(),b.end(),c.end(),prompt.end())
            return init,shell
        require(s.proc.poll() is None,'Shell 启动记录未齐全就结束')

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
