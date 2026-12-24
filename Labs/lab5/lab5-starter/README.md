# Lab5 学生起始包

这是 Lab5 的统一答题起点。包内已经处理课程原始构建脚本的跨平台问题，并保留两项上手练习的 `TODO-1` 和 `TODO-2`。

## 解压后立即开始

请把整个 `lab5-starter` 放在只含英文字母、数字、下划线、短横线和点的路径中。ZIP 文件名可以是中文；OSDK 0.16.1 已在 Ubuntu/macOS 实测分别因“仅空格路径”和“仅中文路径”构建失败。仅含英文括号的路径在两端实测能构建，但仍建议使用简单 ASCII 路径，减少 shell 命令转义问题。

```sh
cd lab5-starter/lab5-std-c-fork
make check
make run PROGRAM=hello_world LOG_LEVEL=error
```

看到 `LAB5 user program: hello_world` 和 `Hello World!` 即表示初始示例正常。课程代码不会自动关闭 QEMU；按 `Ctrl-A`，松开后再按 `X` 退出。

然后阅读：

- [环境准备](环境准备.md)：只补 Lab5 相对 Lab4 新增的 Linux 用户态交叉编译能力。
- [实验任务](实验任务.md)：两个 TODO 的位置、要求和自测方法。

## 目录


不要只运行 `cargo osdk run`：用户态 C 程序必须先交叉编译并嵌入内核。使用 `make run` 会按正确顺序完成这些步骤。

## 可运行程序

| `PROGRAM` | 用途 | 起始版的预期现象 |
|---|---|---|
| `hello_world` | 讲义第 1 节初始示例 | 打印 Hello 与实际 PID |
| `prlimit_probe` | 练习一测试器 | TODO 未完成时栈软限制为 0，且不支持资源仍可能错误地成功 |
| `fork` | 练习二测试器 | TODO 未完成时只有一个进程走“子进程”分支；完成后父、子两条分支都出现 |

切换不需要改源码入口：

```sh
make run PROGRAM=prlimit_probe LOG_LEVEL=debug
make run PROGRAM=fork LOG_LEVEL=debug
```

每次 QEMU 运行结束后仍用 `Ctrl-A`、`X` 退出。

正式验收使用 `LOG_LEVEL=debug`，等待 `Process <PID> exited with code 0`；fork 需父子两个 PID 均正常退出。测试器还打印真实 fork 返回值：父进程得到子 PID，子进程得到 0。若输出后出现异常，不能按成功验收。

macOS/musl 的 Hello 不会像 Ubuntu/glibc 一样在启动时查询 `prlimit64`。第一题用上述 `prlimit_probe` 命令观察 261 号调用，具体参数见任务说明。


可以使用如下指令测试代码是否符合验收预期，测试结果供参考
```
LAB5_TOOLS=../tools
LAB5_PROJECT=../lab5-std-c-fork
python3 "$LAB5_TOOLS/capture_qemu.py" --cwd "$LAB5_PROJECT" \
  --log "$LAB5_PROJECT/prlimit-check.log" --profile prlimit \
  -- make run PROGRAM=prlimit_probe LOG_LEVEL=debug
python3 "$LAB5_TOOLS/capture_qemu.py" --cwd "$LAB5_PROJECT" \
  --log "$LAB5_PROJECT/fork-check.log" --profile fork \
  -- make run PROGRAM=fork LOG_LEVEL=debug
```

