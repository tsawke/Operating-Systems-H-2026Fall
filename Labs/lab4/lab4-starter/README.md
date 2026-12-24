# Lab4 学生起始包

在终端进入解压后的 `lab4-starter` 文件夹，再执行：

```sh
cd lab4-syscall
mkdir -p logs
set -o pipefail
bash run.sh 2>&1 | tee logs/01-hello.log
```

正确起始结果：出现 `LAB4 ELF entry = ...` 和 `Hello, world`，然后返回终端；不能出现 IllegalInstruction。首次运行可能需要联网下载 Cargo 依赖。看到 Hello 代表准备完成，

