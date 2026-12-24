#!/usr/bin/env python3
import os,shutil,subprocess,sys,json,signal
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def command(args):
 p=subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,start_new_session=True,text=True)
 try:
  text=p.communicate(timeout=20)[0]
  if p.returncode:raise RuntimeError('命令失败 '+repr(args)+'\n'+text)
  return text.strip()
 finally:
  try:os.killpg(p.pid,signal.SIGKILL)
  except ProcessLookupError:pass
  p.wait(timeout=2)
def main():
 physical=os.getcwd();target=str(ROOT.resolve());print('pwd -P: '+physical+'；工程 '+target,flush=True)
 if '/.Trash/' in target or '/.Trashes/' in target:raise RuntimeError('废纸篓中的旧工程，请重新cd')
 if not target.isascii() or any(c.isspace() for c in target):raise RuntimeError('OSDK 0.16.1要求无空白ASCII工程路径')
 for tool in ('python3','cargo','rustc','rustup','qemu-system-riscv64','make',os.environ.get('CC','cc').split()[0]):
  if not shutil.which(tool):raise RuntimeError('PATH缺少 '+tool+'；先恢复已有环境，确认缺失后再安装')
 if 'nightly-2025-02-01' not in command(['rustup','toolchain','list']):raise RuntimeError('缺少nightly-2025-02-01，请按课程安装已有版本')
 versions={}
 for args in (['rustc','+nightly-2025-02-01','--version'],['cargo','+nightly-2025-02-01','--version'],['cargo','+nightly-2025-02-01','osdk','--version'],['qemu-system-riscv64','--version'],[os.environ.get('CC','cc').split()[0],'--version'],['python3','--version']):versions[' '.join(args)]=command(args)
 if versions['cargo +nightly-2025-02-01 osdk --version']!='cargo-osdk 0.16.1':raise RuntimeError('OSDK需要0.16.1，请保留课程版本')
 print(json.dumps({'host':sys.platform,'arch':os.uname().machine,'versions':versions,'cargo_net_offline':os.getenv('CARGO_NET_OFFLINE','unset')},ensure_ascii=False,indent=2))
 print('Lab8无需Linux用户态交叉GCC、Zig或libc；C示例使用宿主cc。原有自定义CARGO_HOME/RUSTUP_HOME应保留。')
if __name__=='__main__':
 try:main()
 except Exception as e:print('环境检查失败：'+str(e),file=sys.stderr);sys.exit(3)
