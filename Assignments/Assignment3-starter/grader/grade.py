#!/usr/bin/env python3
"""Assignment3 公开共同验收入口；后端直接运行此文件。"""
import argparse
import json
import math
import os
from pathlib import Path
import re
import signal
import sys
import tempfile
import threading
import time
import hashlib
import runtime
from runtime import Session,require,FAULT
from qemu_evidence import collect
ROOT=Path(__file__).resolve().parents[1]
RULES=json.loads((ROOT/'grader/rules.json').read_text())
Session.CLEANUP_TIMEOUT=RULES['cleanup_timeout_seconds']
Session.OUTPUT_LIMIT=512*1024
KEYS='pid parent want registered exits code reaps calls elapsed_ms progress ret_ok quanta min_ticks max_ticks switches done count'.split()
def parse_proof(proof,kind):
    require(proof and proof.get('kind')==kind,'未观察到真实 QEMU 完成检查点，打印文字不能代替实验')
    v=proof['values'];n=2 if kind=='timer' else 5
    require(len(v)==128 and v[:4]==[1 if kind=='timer' else 2,0,n,1000],'实验未完整完成或内核观察记录不一致')
    rows=[dict(zip(KEYS,v[4+i*17:4+(i+1)*17])) for i in range(n)]
    require(len({r['pid'] for r in rows})==n,'子 PID 重复')
    for r in rows: require(r['registered']==r['exits']==r['reaps']==1 and r['code']==0,'子进程未正常登记、退出、实际回收：'+str(r))
    return rows
def one(kind,out,order=0):
    (ROOT/'user/case.h').write_text('#define ORDERMODE %d\n'%order)
    path=out/(kind+'-'+str(order)+'.log');path.parent.mkdir(parents=True,exist_ok=True)
    evidence={};errors=[];s=None;begin=time.monotonic();record={}
    print('START %s order=%d 编译/启动=%ss，运行=%ss，日志=%s'%(kind,order,RULES['build_timeout_seconds'],RULES['run_timeout_seconds'],path),flush=True)
    with tempfile.TemporaryDirectory(prefix='a3-proof-',dir='/tmp') as tmp:
        try:
            s=Session(kind,path,RULES['build_timeout_seconds'],{'socket':str(Path(tmp)/'q.sock'),'runtime_timeout':RULES['run_timeout_seconds']})
            def observe():
                try:evidence.update(collect(kind,Path(tmp)/'q.sock',s.proc,time.monotonic()+RULES['build_timeout_seconds']+RULES['run_timeout_seconds']))
                except Exception as e: errors.append(str(e))
            observer=threading.Thread(target=observe,daemon=True);observer.start()
            while s.proc.poll() is None:
                s.check_deadline('编译/启动或实验运行')
                s.pump(.1)
                if errors and not s.booted:raise RuntimeError('真实观测通道初始化失败：'+'; '.join(errors))
            s.natural_exit()
            observer.join(timeout=2)
            require(not errors and evidence,'没有完整的真实执行证据：'+'; '.join(errors))
            require(not FAULT.search(s.text),'运行出现异常')
            rows=parse_proof(evidence,kind)
            if kind=='priority':
                require(sorted(r['want'] for r in rows)==[10,20,40,60,80],'PID/priority 配对错误')
                for r in rows:
                    require(r['done']==1 and r['count']>0,'工作结果缺失或重复')
                    require(r['quanta']>=RULES['priority_min_full_quanta'] and r['min_ticks']==r['max_ticks']==r['want'] and r['switches']>0,'实际 RR 时间片与 priority 不符：'+str(r))
                creates={int(p):int(q) for p,q in re.findall(r'A3_PRIORITY_CREATE index=\d+ pid=(\d+) priority=(\d+)',s.text)}
                waits=[(int(p),int(q)) for p,q in re.findall(r'A3_PRIORITY_WAIT pid=(\d+) priority=(\d+) status=0',s.text)]
                require(len(creates)==len(waits)==5 and len(set(p for p,q in waits))==5,'缺少/重复用户态 PID 回收记录')
                require(all(creates.get(p)==q for p,q in waits),'回收 PID 未对应创建时优先级')
            record.update(state='pass',rows=rows,proof=evidence,log=path.name,duration=round(time.monotonic()-begin,3));return record
        except (AssertionError,TimeoutError) as e:
            state='timeout' if isinstance(e,TimeoutError) or s and time.monotonic()>=s.deadline else 'fail'
            text=s.text if s else ''
            if not s or re.search(r'command not found|缺少工具|failed to download|no matching package|could not resolve host|toolchain .*not installed|linker .*not found',text,re.I):state='environment_error'
            elif re.search(r'^\s*error(?:\[[^\]]+\])?:|fatal error:|could not compile',text,re.M):state='compile_error'
            record.update(state=state,reason=str(e),proof_error=errors,log=path.name,duration=round(time.monotonic()-begin,3));return record
        finally:
            if s:
                s.close()
                record['termination']=s.termination
                if record.get('state') not in ('compile_error','environment_error') and FAULT.search(s.text):record.update(state='fail',reason='日志尾部出现异常，不能用先前成功文字判通过')
                print('\n原始日志 '+str(path)+' BEGIN',flush=True)
                sys.stdout.buffer.write(s.raw);sys.stdout.buffer.write(b'\n');sys.stdout.buffer.flush()
                print('原始日志 END',flush=True)
                require(not s.group_alive(),'进程组清理后仍有活动进程')
                # 即使 make=0，仍需清理子进程也不算自然成功。
                if s.termination!='natural' and evidence: evidence['cleanup_required']=True
                (path.with_suffix('.proof.json')).write_text(json.dumps({'evidence':evidence,'errors':errors,'termination':s.termination},ensure_ascii=False,indent=2)+'\n')

def timer_check(attempt):
    rows=attempt.get('rows',[])
    require(sorted(r['want'] for r in rows)==RULES['timer_requests_ms'],'没有实际覆盖所有等待参数')
    checks=[]
    for r in rows:
        want=r['want'];lower=max(0,want-max(RULES['early_allowance_floor_ms'],want*RULES['early_allowance_fraction']))
        good=r['calls']==1 and r['ret_ok']==1 and r['progress']>0 and r['elapsed_ms']>=lower
        near=r['calls']==1 and r['ret_ok']==1 and r['progress']>0 and lower-max(RULES['retry_band_floor_ms'],want*RULES['retry_band_fraction'])<=r['elapsed_ms']<lower
        checks.append({'request_ms':want,'elapsed_ms':r['elapsed_ms'],'lower_ms':lower,'progress':r['progress'],'pass':good,'near_lower_bound':near})
    return checks
def main():
    os.chdir(ROOT);parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('selection',nargs='?',default='all',choices=['timer','priority','all'])
    parser.add_argument('--question',choices=['timer','priority'])
    parser.add_argument('--result',default='result.json')
    parser.add_argument('--output',default='target/selftest-'+str(time.time_ns()))
    args=parser.parse_args();selection=args.question or args.selection
    out=(ROOT/args.output).resolve();out.mkdir(parents=True,exist_ok=True)
    report={'rubric_version':RULES['rubric_version'],'complete':False,'status':'running','results':{},'total':0,'max_score':100 if selection=='all' else 50,'config':RULES,'project_path':str(ROOT),'answer_sha256':hashlib.sha256((ROOT/'ans.rs').read_bytes()).hexdigest()}
    result=(ROOT/args.result).resolve();begin=time.monotonic();code=0
    def save():
        report['duration']=round(time.monotonic()-begin,3);report['exit_code']=code
        tmp=result.with_suffix('.tmp');tmp.parent.mkdir(parents=True,exist_ok=True);tmp.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');tmp.replace(result)
    save();print('评分版本 '+RULES['rubric_version']+'；实际路径 '+str(ROOT)+'；日志 '+str(out),flush=True)
    try:
        require(sys.platform.startswith('linux'),'正式自测环境为 Linux Docker')
        for kind in (['timer','priority'] if selection=='all' else [selection]):
            item={'state':'running','score':0,'max_score':50,'attempts':[]};report['results'][kind]=item;save()
            orders=[0] if kind=='timer' else RULES['priority_orders']
            for order in orders:
                attempt=one(kind,out,order);item['attempts'].append(attempt);save()
                if attempt['state']!='pass': break
                if kind=='timer':
                    checks=timer_check(attempt);attempt['checks']=checks
                    if RULES['timer_attempts_max']>1 and any(not c['pass'] for c in checks) and all(c['pass'] or c['near_lower_bound'] for c in checks):
                        retry=one(kind,out,1);item['attempts'].append(retry)
                        if retry['state']=='pass':retry['checks']=timer_check(retry)
                    break
            if kind=='timer' and all(a['state']=='pass' for a in item['attempts']):
                good=all(any(c['pass'] for a in item['attempts'] for c in a.get('checks',[]) if c['request_ms']==want) for want in RULES['timer_requests_ms'])
            else:good=len(item['attempts'])==len(orders) and all(a['state']=='pass' for a in item['attempts'])
            good=good and all(not a.get('proof',{}).get('cleanup_required') for a in item['attempts'])
            item['state']='pass' if good else next((a['state'] for a in item['attempts'] if a['state']!='pass'),'fail')
            item['score']=50 if good else 0;report['total']+=item['score']
            if not good:code=max(code,{'environment_error':3,'compile_error':2,'timeout':4}.get(item['state'],1))
            print('%s: %d / 50（%s）'%(kind,item['score'],item['state']),flush=True);save()
        report['complete']=True;report['status']='passed' if code==0 else 'failed'
    except KeyboardInterrupt:
        code=130;report['status']='interrupted'
        for item in report['results'].values():
            if item['state']=='running':item.update(state='interrupted',reason='人工中断；当前日志与进程组清理记录已保留')
    except Exception as e:
        code=3;report.update(status='environment_error',reason=str(e))
        for item in report['results'].values():
            if item['state']=='running':item.update(state='environment_error',reason=str(e))
    save();print('A3_GRADE '+json.dumps(report,ensure_ascii=False,separators=(',',':')),flush=True);return code
if __name__=='__main__':
    def interrupt(sig,frame):raise KeyboardInterrupt
    signal.signal(signal.SIGTERM,interrupt)
    signal.signal(signal.SIGINT,interrupt)
    raise SystemExit(main())
