# Lab6：Exec、Wait 与 Shell

完成 Shell 的 `execute` 和孤儿进程收养；关机为选做。任务见 [实验任务](docs/实验任务.md)。

## 开始

解压到无空格的英文路径，恢复自己 Lab5 的终端环境，然后在本目录执行：

```sh
./scripts/verify.sh
./scripts/check-env.sh
./scripts/run.sh exec
```

看到同一 PID 的 exec 前输出和 Hello 后，按 `Ctrl-A`，松开再按 `X`。继续阅读 [环境准备](docs/环境准备.md) 和任务说明。

## 自测

```sh
./scripts/selftest.sh base
./scripts/selftest.sh shell
./scripts/selftest.sh reparent
./scripts/selftest.sh all
./scripts/selftest.sh poweroff   # 选做，单独检查
```

起始版的 Shell、Reparent 和关机尚未完成，对应检查失败是正常现象。`all` 只检查基础与必做项；日志和 JSON 保存在 `test-results/`。每项开始即显示名称，等待期间每 5 秒显示已用时间和剩余时间，日志实时写入。默认每项限时 120 秒，超时后清理进程组；详细规则见 [验收说明](docs/验收说明.md)。

