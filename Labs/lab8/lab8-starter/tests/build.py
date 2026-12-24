#!/usr/bin/env python3
import json,signal,time
import acceptance
from acceptance import run,RULES,ROOT,PROJECT
out=ROOT/'results'/('build-'+str(time.time_ns()));out.mkdir(parents=True)
def interrupt(sig,frame):raise KeyboardInterrupt
signal.signal(signal.SIGINT,interrupt);signal.signal(signal.SIGTERM,interrupt)
code=0
try:
 r=run('build',['make','build'],PROJECT,out,RULES['build_timeout']);r.pop('text',None);code=0 if r['state']=='passed' else 2
except KeyboardInterrupt:
 r=acceptance.LAST_RUN or {'state':'interrupted'};r.pop('text',None);code=130
r.update(complete=code!=130,exit_code=code)
(out/'result.json').write_text(json.dumps(r,ensure_ascii=False,indent=2)+'\n')
print(r)
raise SystemExit(code)
