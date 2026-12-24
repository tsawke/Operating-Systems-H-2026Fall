"""核对共同框架完整性；不限制根目录答案修改。"""
import hashlib,json
from pathlib import Path
p=Path(__file__).resolve().parents[1]
for name,digest in json.loads((p/'grader/manifest.json').read_text()).items():
 if not (p/name).is_file() or hashlib.sha256((p/name).read_bytes()).hexdigest()!=digest:raise SystemExit('框架文件不一致：'+name)
print('共同验收框架校验通过；ans.rs 不受原始哈希限制。')
