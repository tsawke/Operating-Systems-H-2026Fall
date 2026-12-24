#!/usr/bin/env python3
"""Assignment4 学生与教师共用公开评分入口。"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import signal
import secrets
import subprocess
import sys
import tempfile
import threading
import time
from runtime import Session,FAULT,require,ROOT
from qemu_evidence import collect
RULES=json.loads((ROOT/'grader/rules.json').read_text())

def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()

def one(question,out,build_budget,run_budget):
    record={'question':question,'max_score':RULES['questions'][question],'state':'running'}
    session=None
    evidence={}
    errors=[]
    log=out/(question+'.log')
    seed=secrets.token_hex(6)
    (ROOT/'user/case.h').write_text(f'#define A4_TARGET \"target_{seed}.txt\"\n#define A4_VALUE \"Assignment4-{seed}\"\n')
    record['input_seed']=seed
    began=time.monotonic()
    print(f'START {question}，编译/启动 {build_budget}s，运行 {run_budget}s，日志 {log}',flush=True)
    with tempfile.TemporaryDirectory(prefix='a4-proof-',dir='/tmp') as temp:
        try:
            socket=Path(temp)/'q.sock'
            session=Session(RULES['programs'][question],log,build_budget,{'socket':str(socket),'runtime_timeout':run_budget})
            def observe():
                try:evidence.update(collect(question,socket,session.proc,time.monotonic()+build_budget+run_budget))
                except Exception as error:errors.append(str(error))
            observer=threading.Thread(target=observe,daemon=True)
            observer.start()
            while session.proc.poll() is None:
                session.check_deadline('编译、启动或客体运行')
                session.pump(.1)
            session.natural_exit()
            observer.join(timeout=2)
            require(evidence and not errors,'未观察到真实测试完成检查点 '+str(errors))
            values=evidence['values']
            require(values[:3]==[1,0,1],'测试未完成全部检查或测试进程异常退出')
            if question=='blocking':require(values[3:6]==[1,2,2],'未证实两位零计数读者等待或子进程退出回收')
            else:require(values[3:6]==[0,0,0],'测试进程结构不完整')
            require(not FAULT.search(session.text),'完成后出现异常')
            record['state']='pass'
        except KeyboardInterrupt:
            record.update(state='interrupted',reason='人工中断')
        except Exception as error:
            raw=session.text if session else ''
            state='timeout' if isinstance(error,TimeoutError) else 'fail'
            if session is None or re.search(r'command not found|缺少工具|failed to download|not installed|no matching package',raw,re.I):state='environment_error'
            elif re.search(r'^\s*error(?:\[[^]]+\])?:|fatal error:|could not compile',raw,re.M):state='compile_error'
            record.update(state=state,reason=str(error))
        finally:
            if session:
                try:
                    session.close()
                    require(not session.group_alive(),'本次进程组仍有活动进程')
                    if record['state']=='pass':require(session.termination=='natural','清理导致的结束不计通过')
                except Exception as error:record.update(state='environment_error',reason='清理失败 '+str(error))
                record.update(pgid=session.pgid,termination=session.termination)
                print('\n原始日志 BEGIN '+str(log),flush=True)
                sys.stdout.buffer.write(session.raw+b'\n')
                sys.stdout.buffer.flush()
                print('原始日志 END',flush=True)
    record.update(proof=evidence,proof_errors=errors,log=str(log),events=str(log.with_suffix('.events.jsonl')),
                  seconds=round(time.monotonic()-began,3))
    record['score']=record['max_score'] if record['state']=='pass' else 0
    (out/(question+'.proof.json')).write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n')
    return record

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('selection',nargs='?',default='all',choices=['all',*RULES['questions']])
    parser.add_argument('--question',choices=list(RULES['questions']))
    parser.add_argument('--output',type=Path)
    parser.add_argument('--build-timeout',type=float,default=RULES['build_timeout_seconds'])
    parser.add_argument('--run-timeout',type=float,default=RULES['run_timeout_seconds'])
    args=parser.parse_args()
    os.chdir(ROOT)
    out=(args.output or ROOT/'results'/str(time.time_ns())).resolve()
    out.mkdir(parents=True,exist_ok=False)
    report={'version':RULES['version'],'complete':False,'status':'running','exit_code':None,'results':[],
            'config':RULES|{'build_timeout_seconds':args.build_timeout,'run_timeout_seconds':args.run_timeout},
            'root':str(ROOT.resolve()),'logs':str(out)}
    def save():
        for dest in (out/'result.json',ROOT/'result.json'):
            temp=dest.with_suffix('.tmp');temp.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');temp.replace(dest)
    save()
    try:
        require(sys.platform.startswith('linux'),'需要 Linux 自测环境')
        require(all(math.isfinite(x) and x>0 for x in (args.build_timeout,args.run_timeout)),'时限必须是有限正数')
        require(str(ROOT).isascii() and not any(c.isspace() for c in str(ROOT)),'需要无空白 ASCII 物理路径')
        subprocess.run([sys.executable,'-B','scripts/sync-answers.py'],check=True)
        report['answers_sha256']={f.name:digest(f) for f in sorted((ROOT/'ans').glob('*.rs'))}
        report['framework_manifest_sha256']=digest(ROOT/'grader/manifest.json')
        print('实际目录 '+str(ROOT.resolve())+'，评分版本 '+RULES['version'],flush=True)
        selection=args.question or args.selection
        for question in (list(RULES['questions']) if selection=='all' else [selection]):
            item=one(question,out,args.build_timeout,args.run_timeout)
            report['results'].append(item);save()
            if item['state'] in ('environment_error','interrupted'):break
        states={r['state'] for r in report['results']}
        code=130 if 'interrupted' in states else 3 if 'environment_error' in states else 2 if 'compile_error' in states else 4 if 'timeout' in states else 1 if states!={'pass'} else 0
    except KeyboardInterrupt:code=130
    except Exception as error:
        report['reason']=str(error);code=3
    report.update(exit_code=code,complete=code==0,status={0:'passed',1:'failed',2:'compile_error',3:'environment_error',4:'timeout',130:'interrupted'}[code],
                  total=sum(r['score'] for r in report['results']))
    save()
    print(f"{report['status']}，{report['total']} 分，结果 {out/'result.json'}",flush=True)
    return code
if __name__=='__main__':
    def interrupted(sig,frame):raise KeyboardInterrupt
    signal.signal(signal.SIGINT,interrupted);signal.signal(signal.SIGTERM,interrupted)
    raise SystemExit(main())
