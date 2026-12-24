#!/usr/bin/env python3
"""Lab8 公开双平台验收。原始C竞争仅观察；Semaphore用真实OSDK ktest。"""
import argparse,hashlib,json,os,re,shlex,signal,sys,time,math
from pathlib import Path
from runtime import Session,require,FAULT,ROOT,PROJECT
RULES=json.loads((ROOT/'tests/rules.json').read_text());Session.CLEANUP_TIMEOUT=RULES['cleanup_timeout']
Session.OUTPUT_LIMIT=512*1024
LAST_RUN=None

def run(label,command,cwd,out,timeout,runtime=None,observation=False):
    global LAST_RUN
    print('START '+label+'；日志 '+str(out/(label+'.log')),flush=True)
    record={'name':label,'command':command,'cwd':str(cwd),'state':'running'};s=None;begin=time.monotonic()
    LAST_RUN=record
    try:
        s=Session(label,out/(label+'.log'),timeout,{'command':command,'cwd':cwd,'runtime_timeout':runtime or timeout})
        while s.proc.poll() is None:s.check_deadline(label);s.pump(.1)
        # 先检查真实命令状态并读完PTY尾部，再判断语义。
        for _ in range(5):s.pump(0)
        record['command_exit_code']=s.proc.returncode
        if s.proc.returncode==0:s.natural_exit()
        else:raise AssertionError('真实命令非零退出 '+str(s.proc.returncode))
        record.update(state='passed',text=s.text)
    except KeyboardInterrupt:record.update(state='interrupted');raise
    except TimeoutError as e:record.update(state='observation_timeout' if observation else 'timeout',reason=str(e))
    except Exception as e:
        text=s.text if s else ''
        state='environment_error' if s is None or re.search(r'command not found|not installed|failed to download|no matching package|could not resolve host',text,re.I) else 'compile_error' if re.search(r'^\s*error(?:\[[^]]+\])?:|fatal error:|could not compile',text,re.M) else 'failed'
        record.update(state='observed_abnormal' if observation else state,reason=str(e))
    finally:
        if s:
            s.close();record['termination']=s.termination
            require(not s.group_alive(),'清理后仍有活动进程组')
            record['raw_log']=str(s.log)
            if record['state']=='passed' and (s.termination!='natural' or FAULT.search(s.text)):record.update(state='failed',reason='需要清理或尾部异常不能算正常通过')
        record['seconds']=round(time.monotonic()-begin,3)
    return record

def inspect_kernel(text):
    header=re.search(r'running (\d+) tests in crate "lab8-sync"',text)
    require(header and int(header[1])>=len(RULES['ktests']),'未发现全部必需的本工程ktest')
    total=int(header[1])
    blocks=re.findall(r'(?:^|\n)test (lab8_sync::[a-zA-Z0-9_:]+) \.\.\.(.*?)(?=\ntest [a-zA-Z0-9_:]+ \.\.\.|\ntest result:)',text,re.S)
    discovered=[name for name,body in blocks]
    required=['lab8_sync::tests::'+name for name in RULES['ktests']]
    require(len(discovered)==total and len(set(discovered))==total and all(discovered.count(name)==1 for name in required),'必需测试缺失或重复')
    require(all(re.search(r'\bok\s*$',body) for name,body in blocks),'部分ktest未通过')
    phases=re.findall(r'\bLAB8_PHASE ([a-z_]+)\b',text)
    require(all(phases.count(name)==1 for name in RULES['ktests']),'没有实际完成每项语义检查')
    require(re.search(r'test result: ok\. '+str(total)+r' passed; 0 failed; 0 filtered out\.',text),'汇总不是完整通过')
    require('[ktest runner] All crates tested.' in text and not re.search(r'FAILED|\[caught panic\]|uncaught panic|\[FAULT\]|Non-resettable panic',text),'异常/失败/提前结束')
    require(re.search(r'LAB8_BLOCK parked=1 acquired=0',text),'缺少实际阻塞阶段')
    require(re.search(r'LAB8_PHASE stress_conservation tasks=6 joined=6 work=144 peak=[23]',text),'压力测试计数或并发容量不符合')
    require(re.findall(r'LAB8_CAPACITY n=(\d+) conserved=1',text)==['0','1','2','7'],'容量检查不完整')
    return {'discovered':discovered,'completed':phases,'passed':total,'failed':0,'filtered':0}

def main():
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('selection',choices=['demos','semaphore','all']);a.add_argument('--output',type=Path);a.add_argument('--repeats',type=int,default=RULES['default_repeats']);a.add_argument('--build-timeout',type=float,default=RULES['build_timeout']);a.add_argument('--runtime-timeout',type=float,default=RULES['kernel_runtime_timeout']);args=a.parse_args()
    require(1<=args.repeats<=100,'重复次数必须1..100')
    require(all(math.isfinite(t) and t>0 for t in (args.build_timeout,args.runtime_timeout)),'时限必须是有限正数')
    require(os.getcwd() and ROOT.exists(),'当前目录已删除，请重新cd')
    p=str(ROOT.resolve());require('/.Trash/' not in p and '/.Trashes/' not in p,'废纸篓中的旧工程，请重新cd到有效目录');require(p.isascii() and not any(x.isspace() for x in p),'OSDK 0.16.1要求无空白ASCII路径')
    os.chdir(ROOT);out=(args.output or ROOT/'results'/str(time.time_ns())).resolve();out.mkdir(parents=True,exist_ok=False)
    source={str(f.relative_to(ROOT)):hashlib.sha256(f.read_bytes()).hexdigest() for d in ('lab8-sync/src','demos','scripts','tests') for f in (ROOT/d).rglob('*') if f.is_file() and '__pycache__' not in f.parts}
    for f in ('lab8-sync/Cargo.toml','lab8-sync/Cargo.lock','lab8-sync/OSDK.toml','lab8-sync/rust-toolchain.toml','lab8-sync/Makefile'):source[f]=hashlib.sha256((ROOT/f).read_bytes()).hexdigest()
    print('pwd -P: '+p+'；验收器 '+RULES['version']+'；sem.rs SHA256 '+source['lab8-sync/src/sem.rs'],flush=True)
    report={'version':RULES['version'],'complete':False,'status':'running','exit_code':None,'project_path':str(PROJECT.resolve()),'root':p,'source_sha256':source,'config':{**RULES,'repeats':args.repeats,'build_timeout':args.build_timeout,'kernel_runtime_timeout':args.runtime_timeout,'cargo_net_offline':os.environ.get('CARGO_NET_OFFLINE','unset')},'cases':[],'manual_review_required':['计数修改均受指定锁保护','未持自旋锁进入阻塞','Guard不持计数锁且不可复制/克隆','先更新计数并解锁再通知，使用条件重检避免丢失唤醒','不能仅以结束证明所有上下文和交错都正确']};code=0;begin=time.monotonic()
    def save():
        report['seconds']=round(time.monotonic()-begin,3);report['exit_code']=code
        data=json.dumps(report,ensure_ascii=False,indent=2)+'\n'
        for result in (out/'result.json',ROOT/'result.json'):
            tmp=result.with_suffix('.tmp');tmp.write_text(data);tmp.replace(result)
    def add(r):
        nonlocal code
        text=r.pop('text','');report['cases'].append(r)
        if r['state'] not in ('passed','observed','observation_timeout','observed_abnormal'):code=max(code,{'compile_error':2,'environment_error':3,'timeout':4}.get(r['state'],1))
        print('END '+r['name']+'：'+r['state'],flush=True);save();return text
    save()
    try:
        if args.selection in ('demos','all'):
            cc=shlex.split(os.environ.get('CC','cc'));bin_dir=out/'bin';bin_dir.mkdir()
            for name in ('race','atomic','controlled'):
                for opt in ('0','2'):
                    binary=bin_dir/(name+'-O'+opt)
                    build=run('build-'+name+'-O'+opt,cc+['-std=c11','-Wall','-Wextra','-Werror','-pthread','-O'+opt,str(ROOT/'demos'/(name+'.c')),'-o',str(binary)],ROOT,out,RULES['c_compile_timeout']);add(build)
                    if build['state']!='passed':continue
                    for n in range(args.repeats):
                        r=run(name+'-O'+opt+'-'+str(n+1),[str(binary)],ROOT,out,RULES['c_run_timeout'],observation=name=='race')
                        if r['state']=='passed':
                            text=r['text'];pattern='Final counter value: ([0-9]+)\n' if name!='controlled' else 'Controlled counter value: ([0-9]+)\n'
                            m=re.fullmatch(pattern,text)
                            if not m:r.update(state='observed_abnormal' if name=='race' else 'failed',reason='不是完整结果行')
                            else:
                                r['value']=int(m[1])
                                if name=='race':r['state']='observed'
                                elif r['value']!=RULES['atomic_expected' if name=='atomic' else 'controlled_expected']:r.update(state='failed',reason='最终值不符合')
                        add(r)
        if args.selection in ('semaphore','all'):
            r=run('semaphore',['make','test'],PROJECT,out,args.build_timeout,args.runtime_timeout)
            if r['state']=='passed':
                try:r['ktest']=inspect_kernel(r['text'])
                except AssertionError as e:r.update(state='failed',reason=str(e))
            add(r)
        report.update(complete=True,status='passed' if code==0 else 'failed')
    except KeyboardInterrupt:
        code=130;report['status']='interrupted'
        if LAST_RUN and LAST_RUN.get('state')=='interrupted':
            LAST_RUN.pop('text',None);report['cases'].append(LAST_RUN)
    except Exception as e:code=3;report.update(status='environment_error',reason=str(e))
    save();print('RESULT '+str(out/'result.json')+'；'+report['status']+'；exit='+str(code),flush=True);return code
if __name__=='__main__':
    def interrupt(sig,frame):raise KeyboardInterrupt
    signal.signal(signal.SIGINT,interrupt);signal.signal(signal.SIGTERM,interrupt)
    try:raise SystemExit(main())
    except AssertionError as e:
        print('启动检查失败：'+str(e),file=sys.stderr);raise SystemExit(3)
