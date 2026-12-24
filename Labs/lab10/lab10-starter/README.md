# Lab10 页表与 mprotect

本实验沿用已经完成 Lab9 的工程。RamFS、FD、Pipe 和进程基础功能已预置。唯一答案文件为 `lab10-mprotect/src/syscall/mprotect.rs` 的 `TODO-MPROTECT`。

在含本文件的 `lab10-starter` 目录执行：

```sh
./scripts/verify.sh
./scripts/check-env.sh
./scripts/build.sh
./scripts/selftest.sh base
./scripts/selftest.sh mprotect
```

起点能构建，base 应通过。起始 mprotect 仅返回 0，权限没有改变，核心验收应失败。填好答案后执行 `./scripts/selftest.sh all`。也可单独运行 `mprotect_demo`、`mprotect_restore`、`mprotect_multi`、`mprotect_fork`，以及 `diagnostic`。


