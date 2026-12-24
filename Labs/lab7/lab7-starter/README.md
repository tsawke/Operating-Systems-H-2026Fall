# Lab7 学生起始包

假定已完成 Lab6。将 ZIP 解压到无空格的英文路径，进入 `lab7-starter`：

```sh
pwd -P
./scripts/verify.sh
./scripts/check-env.sh
./scripts/run.sh
```

Shell 出现 `~ #` 后输入 `rr_test`。退出 QEMU：按 Ctrl-A，松开，再按 X。默认 FIFO、Debug；切换说明见 [实验任务](docs/实验任务.md)，新增/缺失工具见 [环境准备](docs/环境准备.md)。

```sh
./scripts/selftest.sh base
./scripts/selftest.sh fifo
./scripts/selftest.sh rr
./scripts/selftest.sh exercise
./scripts/selftest.sh all
```

唯一练习是 `lab7-timer-sched/src/sched/mod.rs` 的 `TODO-PID`。起始版基础与演示应通过，`exercise` 应拒绝尚未完成的固定时间片；`all` 包含该练习。验收规则及结果格式见 [验收说明](docs/验收说明.md)。

