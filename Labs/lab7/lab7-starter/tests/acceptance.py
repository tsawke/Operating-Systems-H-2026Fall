#!/usr/bin/env python3
"""Lab7 公开自测：基础、FIFO、固定 RR、PID 时间片练习。"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import signal
import subprocess
import time
from runtime import Session, require, FAULT, ANSI
from prerequisite import run_case as prerequisite_case, shell_start, shell_command, shell_exit

VERSION = 'lab7-20261103.2'
ROOT = Path(__file__).resolve().parents[1]
PROJECT = ROOT/'lab7-timer-sched'

def fingerprint():
    names=['src/lib.rs','src/process/mod.rs','src/sched/mod.rs','src/sched/rr.rs','src/sched/fifo.rs','src/sched/audit.rs','src/syscall/time.rs','src/syscall/read.rs','user/rr_test.c','Makefile','Cargo.lock']
    return {name:hashlib.sha256((PROJECT/name).read_bytes()).hexdigest() for name in names}

def fields(line):
    return {k:int(v) for k,v in re.findall(r'(\w+)=(\d+)',line)}

def boot(s, config, program):
    s.expect(r'LAB7 program='+program+r' mode='+config['SCHED']+r' slice='+str(config['SLICE'])+r' profile='+config['PROFILE']+r' hz=1000 cpus=1')
    require(re.search(r'Platform HART Count\s*:\s*1\b',s.text) is not None,'固件实际 HART 数不是 1，不能使用本课单核调度器')
    s.expect(r'\[POLICY\] no_process_slice='+str(config['SLICE']))

def clock(s):
    m=s.expect(r'\[CLOCK\] a_sec=(\d+) a_nsec=(\d+) b_sec=(\d+) b_nsec=(\d+)')
    a,an,b,bn=map(int,m.groups())
    require(0<=an<10**9 and 0<=bn<10**9 and (b,bn)>(a,an),'单调时钟没有推进或 timespec 纳秒越界')
    s.expect(r'\[CLOCK\] bad_id rc=-1 errno=22')
    s.expect(r'\[CLOCK\] bad_addr rc=-1 errno=14')
    s.expect(r'\[CLOCK\] high_addr rc=-1 errno=14')
    s.expect(r'\[K\] exit pid=\d+ code=0 remaining=0')

def rr(s,config,exercise=False,shift=0):
    init,shell=shell_start(s)
    for _ in range(shift): shell_command(s,shell,'hello_world')
    begin=len(s.text)
    s.send(b'rr_test\r')
    start=s.expect(r'\[RR\] begin parent=(\d+) total=(\d+) window_ns=(\d+) start_ns=(\d+) work=(\d+)')
    parent,total,window,_,work=map(int,start.groups())
    require(total==10 and window==10**10 and work==256,'测试窗口、子进程数量或工作负载不符合公开配置')
    s.expect(r'\[RR\] done parent=%d reaped=10'%parent)
    s.expect(r'~ # ')
    segment=s.text[begin:]
    forks=[int(c) for p,c in re.findall(r'\[K\] fork parent=(\d+) child=(\d+)',segment) if int(p)==parent]
    require(len(forks)==10 and len(set(forks))==10,'实际 fork 未创建 10 个唯一子进程')
    results=[fields(x) for x in re.findall(r'^\[RR\] result [^\n]+$',segment,re.M)]
    starts=[fields(x) for x in re.findall(r'^\[RR\] start [^\n]+$',segment,re.M)]
    waits=[fields(x) for x in re.findall(r'^\[RR\] wait [^\n]+$',segment,re.M)]
    require(len(results)==len(starts)==len(waits)==10,'完整结果、起跑或 wait 记录缺失/字段交错')
    require({x.get('pid') for x in results}==set(forks) and {x.get('pid') for x in starts}==set(forks),'结果 PID 与实际 fork 不一致')
    require(all(x.get('parent')==parent and 0<x.get('count',0)<2**64 and x.get('elapsed_ns',0)>=window and 'checksum' in x for x in results),'完整 count、计时或父 PID 错误')
    require(max(x['count'] for x in results)>255,'完整工作量没有展示 >255 的值；不能从退出状态冒充 count')
    require({x.get('expected') for x in waits}==set(forks),'wait 目标遗漏/重复')
    for row in waits:
        pid=row['expected']
        require(row.get('parent')==parent and row.get('got')==pid and row.get('raw')==0 and row.get('exited')==1 and row.get('code')==0,'子进程未正常 wait')
        require(re.search(r'\[K\] exit pid=%d code=0 remaining=0\b'%pid,segment) is not None,'缺少真实正常退出')
        require(re.search(r'\[K\] reap parent=%d child=%d code=0\b'%(parent,pid),segment) is not None,'缺少真实回收事件')
    require(re.search(r'\[K\] reap parent=%d child=%d code=0\b'%(shell,parent),segment) is not None,'rr_test 父进程未被 Shell 回收')
    rows={fields(x)['pid']:fields(x) for x in re.findall(r'^\[S\] [^\n]+$',segment,re.M)}
    if config['SCHED']!='fifo':
        require(set(forks).issubset(rows),'缺少真实调度观察记录')
        for pid in forks:
            row=rows[pid]; expected=pid*10 if exercise else config['SLICE']
            require(row.get('slice')==row.get('min')==row.get('max')==expected and expected>0,
                    '目标 PID=%d 实际时间片应为 %d，观察值为 %s；练习可能尚未实现'%(pid,expected,row))
            require(row.get('exit')==1 and row.get('picks',0)>0,'任务未完成调度生命周期')
            require(row.get('bad_span')==0 and (row.get('exp')==0 or row.get('first_span')==expected),'配置未用于实际 Tick 耗尽')
        active=[rows[p] for p in forks if rows[p].get('exp',0)>0 and rows[p].get('switches',0)>0]
        require(len(active)>=2,'至少两个工作子进程应发生真实时间片耗尽和切换；可能关闭了 Tick 抢占')
        require(rows.get(parent,{}).get('wait',0)>0 and rows.get(parent,{}).get('wake',0)>0,'未观察到父进程阻塞及唤醒重新入队')
        if exercise:
            require(rows[parent]['slice']==parent*10 and rows[parent]['min']==rows[parent]['max'],'唤醒后 PID 时间片发生变化')
    else:
        require(set(forks).issubset(rows),'FIFO 缺少调度观察记录')
        require(sum(rows[p].get('ticks',0) for p in forks)>0,'FIFO 未经历实际时钟 Tick')
        require(all(rows[p].get('exp')==rows[p].get('switches')==0 for p in forks),'FIFO 不应 Tick 抢占')
    # 再跑 Hello 确认 Shell 仍可工作，退出后观察 init 回收并自然关机。
    shell_command(s,shell,'hello_world')
    shell_exit(s,init,shell,power=True)
    return {'parent':parent,'counts':sorted(results,key=lambda x:x['pid']),'starts':starts,'scheduler':rows}

def scenarios(selection):
    items=[]
    def add(name,group,mode='rr',slice=10,profile='debug',program='init_proc',shift=0):
        items.append(dict(name=name,group=group,program=program,shift=shift,config={'SCHED':mode,'SLICE':slice,'PROFILE':profile}))
    if selection in ('base','all'):
        add('clock','base',program='clock_probe')
        for n in ('read_cr','read_lf','read_bound','read_eof'): add(n,'base',program='read_probe')
        add('status','base',program='status_probe')
        for n in ('shell','reparent_live','reparent_zombie'): add(n,'base')
    if selection in ('fifo','all'): add('fifo-release','fifo',mode='fifo',slice=100,profile='release')
    if selection in ('rr','all'):
        for profile in ('debug','release'):
            for slice in (100,10): add('rr-%d-%s'%(slice,profile),'rr',slice=slice,profile=profile)
    if selection in ('exercise','all'):
        for i in range(3): add('pid-repeat-%d'%(i+1),'exercise',mode='pid',slice=100,profile='release',shift=i)
    return items

def positive(value):
    number=float(value)
    if not math.isfinite(number) or number<=0: raise argparse.ArgumentTypeError('时限必须是有限正数')
    return number

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('selection',nargs='?',default='all',choices=['base','fifo','rr','exercise','all'])
    parser.add_argument('--output',type=Path)
    parser.add_argument('--timeout',type=positive,default=600,help='每项编译和启动预算，默认 600 秒')
    parser.add_argument('--runtime-timeout',type=positive,default=90,help='识别内核入口后运行预算，默认 90 秒')
    parser.add_argument('--case',help='只运行所选集合中的指定场景，便于定位问题')
    args=parser.parse_args()
    output=(args.output or ROOT/'test-results'/(time.strftime('%Y%m%d-%H%M%S')+'-%09d'%(time.time_ns()%10**9))).resolve()
    output.mkdir(parents=True,exist_ok=True)
    report={'schema_version':2,'version':VERSION,'selection':args.selection,'complete':False,'status':'running','exit_code':0,'cases':[],
            'project_path':str(PROJECT.resolve()),'source_sha256':{},'config':{'build_timeout':args.timeout,'runtime_timeout':args.runtime_timeout,'cleanup_timeout':Session.CLEANUP_TIMEOUT,'cargo_net_offline':os.getenv('CARGO_NET_OFFLINE','unset')}}
    begin=time.monotonic(); code=0
    def save(complete=False):
        report.update(complete=complete,exit_code=code,duration=round(time.monotonic()-begin,3))
        report['status']='interrupted' if code==130 else 'error' if code==2 else 'failed' if code else 'passed' if complete else 'running'
        tmp=output/'result.json.tmp'; tmp.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n'); tmp.replace(output/'result.json')
    save()
    try:
        os.getcwd()  # 已删除的终端工作目录会在这里明确报错。
        physical=PROJECT.resolve(strict=True)
        require(not any(p in ('.Trash','.Trashes') for p in physical.parts),'当前工程在废纸篓中；移动/重新解压后必须重新 cd，再用 pwd -P 核对')
        require(physical.is_dir(),'工程已删除，请重新 cd 到新解压目录')
        report['source_sha256']=fingerprint(); save()
    except Exception as e:
        print('项目目录错误：'+str(e),flush=True); code=2; save(); return code
    print('验收器 %s；物理项目 %s；结果 %s'%(VERSION,physical,output),flush=True)
    report['runner_sha256']={p:hashlib.sha256((ROOT/'tests'/p).read_bytes()).hexdigest() for p in ('acceptance.py','runtime.py','prerequisite.py')}
    print('关键源码 SHA-256：'+json.dumps(report['source_sha256'],ensure_ascii=False),flush=True)
    selected=scenarios(args.selection)
    if args.case:
        selected=[x for x in selected if x['name']==args.case]
        if not selected: parser.error('--case 不在所选集合中')
    for item in selected:
        s=None; started=time.monotonic(); entry={**item,'status':'running','reason':'运行中','termination':'not_started','log':item['name']+'.log'}
        report['cases'].append(entry); save()
        print('START %s config=%s 编译 %.1fs + 运行 %.1fs + 清理 %.1fs；日志 %s'%(item['name'],item['config'],args.timeout,args.runtime_timeout,Session.CLEANUP_TIMEOUT,output/entry['log']),flush=True)
        try:
            import runtime
            runtime.PROJECT=PROJECT
            s=Session(item['program'],output/entry['log'],args.timeout,{**item['config'],'runtime_timeout':args.runtime_timeout})
            boot(s,item['config'],item['program'])
            if item['name']=='clock': clock(s)
            elif item['group']=='base': prerequisite_case(item['name'],s)
            else: entry['evidence']=rr(s,item['config'],item['group']=='exercise',item['shift'])
            entry.update(status='passed',reason='语义与生命周期检查通过')
        except (AssertionError,TimeoutError) as e:
            entry.update(status='failed',reason=str(e)); code=1 if code==0 else code
        except KeyboardInterrupt:
            entry.update(status='interrupted',reason='人工中断'); code=130
        except Exception as e:
            entry.update(status='error',reason=repr(e)); code=2
        finally:
            if s:
                try: s.close()
                except Exception as e:
                    entry.update(status='error',reason='清理失败：'+repr(e)); code=130 if code==130 else 2
                entry['termination']=s.termination
                if code!=130 and entry['status']=='passed' and item['group']!='base' and s.termination!='natural':
                    entry.update(status='failed',reason='场景完成后仍需清理进程组，不能算自然完成'); code=1 if code==0 else code
                if code!=130 and FAULT.search(s.text):
                    entry.update(status='failed',reason='运行或尾部日志出现异常'); code=1 if code==0 else code
                before=ANSI.sub('',s.raw[:s.cleanup_offset].decode('utf-8','replace'))
                if code!=130 and (re.search(r'error:|make: \*\*\*|command not found|PATH 缺少',before) or not s.booted):
                    entry.update(status='error',reason='构建/工具/启动失败，未完成实际实验'); code=2
            entry['duration']=round(time.monotonic()-started,3)
            print('%s %s %.1fs：%s'%(entry['status'].upper(),item['name'],entry['duration'],entry['reason']),flush=True)
            save()
        if code==130: return code
    save(True)
    print('结束：%s；%s'%(report['status'],output/'result.json'),flush=True)
    return code

if __name__=='__main__':
    def stop(sig,frame): raise KeyboardInterrupt
    signal.signal(signal.SIGTERM,stop)
    try: raise SystemExit(main())
    except KeyboardInterrupt: raise SystemExit(130)
