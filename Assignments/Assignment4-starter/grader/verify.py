import hashlib,json
from pathlib import Path
root=Path(__file__).resolve().parents[1]
for name,sha in json.loads((root/'grader/manifest.json').read_text()).items():
    assert hashlib.sha256((root/name).read_bytes()).hexdigest()==sha, '框架文件被修改 '+name
print('公开框架文件校验通过')
