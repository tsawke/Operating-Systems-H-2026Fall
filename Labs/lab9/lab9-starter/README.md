# Lab9 文件描述符、管道和 RamFS

本实验使用 RISC-V guest，宿主为 Ubuntu 或原生 macOS。完成 Lab8 后，检查课程 Rust、OSDK 和 QEMU，并准备带 Linux libc 的 RISC-V C 交叉工具。请解压到无空白的 ASCII 路径。详细设置见 [实验环境](docs/环境.md)。

从含本文件的 `lab9-starter` 目录运行。

```sh
./scripts/verify.sh
./scripts/check-env.sh
./scripts/build.sh
./scripts/selftest.sh base
./scripts/selftest.sh pipe
./scripts/selftest.sh ramfs
```

`base` 和 `pipe` 应通过。起始版 `ramfs` 会将不同名字指向同一文件，示例会两次读到 `World` 并报告失败。

唯一练习入口是 [ramfs.rs](lab9-fd-ipc-vfs/src/fs/ramfs.rs) 的 `TODO-RAMFS`。按 [题目](docs/练习.md) 完成后运行 `./scripts/selftest.sh all`。查看 [公开验收规则与日志](docs/验收.md) 和 [课程来源与许可](docs/来源.md)。
