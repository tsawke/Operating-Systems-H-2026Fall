# Lab11 　缺页与按需分配

本实验通过栈和文件映射观察缺页处理，练习为 `MAP_PRIVATE | MAP_ANONYMOUS` 实现匿名按需分配。

1. 将 ZIP 解压到纯 ASCII、无空白的实际路径，进入 `lab11-starter`。按[环境说明](docs/环境.md)检查已有工具。
2. 运行 `scripts/verify.sh`、`scripts/check-env.sh`、`scripts/build.sh`。
3. 运行 `scripts/selftest.sh base` 和 `scripts/selftest.sh mmap`，观察基础示例。
4. 按[练习要求](docs/练习.md)完成 `lab11-pagefault/src/syscall/mmap.rs` 中的 `TODO(Lab11)`。
5. 运行 `scripts/selftest.sh anon` 和 `scripts/selftest.sh all`，按[验收说明](docs/验收.md)核对结果。

