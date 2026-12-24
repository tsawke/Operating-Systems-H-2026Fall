# Assignment3：Timer 与 Priority + RR

只编辑根目录 `ans.rs`。Timer、Priority 各50分，总分100分。正式评分环境是 Linux Docker；本包没有原生 macOS 自测支持。

在课程 Linux 容器中的无空格英文目录执行：

```sh
./scripts/prepare.sh
./scripts/selftest.sh timer
./scripts/selftest.sh priority
./scripts/selftest.sh all
```

每次构建自动把根目录答案同步到 `src/ans.rs`，不要手动编辑生成副本。运行时显示进度和日志位置，结果保存在根目录 `result.json`。仅 `complete=true` 且总分100才是完整通过。

提交前执行：

```sh
./scripts/package-answer.sh
```

上传生成的 `submission.zip`，其中根目录仅含 `ans.rs`；不要提交整个工程、target 或日志。不再使用 GitHub Classroom workflow。

详见 [题目](docs/assignment.md)、[环境](docs/environment.md)、[公开评分规则](docs/testing.md)、[来源与许可证](docs/source.md)。
