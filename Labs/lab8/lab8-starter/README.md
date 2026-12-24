# Lab8：同步与计数信号量

假定已完成Lab7。解压后进入lab8-starter，在无空格英文路径执行：

```sh
./scripts/verify.sh
./scripts/check-env.sh
./scripts/build.sh
./scripts/selftest.sh demos
```

C演示由宿主cc编译，Ubuntu/macOS都使用pthread；非原子版本只观察，不能要求每次复现错误。原子版必须返回0且完整输出最终值1000000。

本次只编辑`lab8-sync/src/sem.rs`的三个TODO，实现acquire、try_acquire和Guard Drop。构造函数和完整内核准备已提供。完成后：

```sh
./scripts/selftest.sh semaphore
./scripts/selftest.sh all
```

最终通过须同时满足result.json中的`complete=true`、`status=passed`、`exit_code=0`。每轮原始日志在独立results子目录，控制事件另存；按Ctrl-C可停止并清理本轮进程。

[环境与目录](docs/环境.md) · [实验任务](docs/实验任务.md) · [公开验收](docs/公开验收.md) · [来源许可证](docs/来源.md)
