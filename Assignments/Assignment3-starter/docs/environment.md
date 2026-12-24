# 环境与准备

在已安装课程工具的 Linux Docker 容器中执行。需要 nightly-2025-02-01（含rust-src、llvm-tools-preview）、cargo-osdk/OSTD 0.16.1、QEMU RISC-V、Python3、make、RISC-V Linux GNU GCC/libc及binutils。不能用裸机riscv64-elf-gcc替代Linux用户态编译器。

prepare.sh 检查工具、固定OSDK版本、Cargo清单，并同步答案。初次构建会下载缺失的实际目标依赖，需要网络；有完整目标缓存时可设置 CARGO_NET_OFFLINE=true。不要删除Cargo.lock或升级全局工具来碰运气。Cargo.lock来自已验证的后端镜像，unwinding精确约束为0.2.5。

OSDK 0.16.1 使用无空格英文目录。macOS宿主可以运行Linux Docker容器，但应在容器内执行脚本，不是在macOS终端直接运行自测。课程评分服务器不接受学生的Docker参数、测试脚本或整个项目，只接收ans.rs。

`src/ans.rs`、`src/progs/progs.rs`、`user/case.h` 由运行脚本生成；编译产物在target。脚本每轮重新生成用户ELF和程序表，按根目录已保存的ans.rs构建。

关闭终端后重新进入同一个工程，确认 `pwd -P`、`sha256sum ans.rs`，再运行prepare/selftest。测试开始打印实际路径、评分版本；JSON还记录答案哈希，避免读取旧结果。
