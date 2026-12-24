#define _GNU_SOURCE
#include "probe.h"
#include <sys/syscall.h>

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    char buf[8];
    CHECK(close(-1) == -1 && errno == EBADF);
    CHECK(read(-1, buf, 1) == -1 && errno == EBADF);
    CHECK(write(0, "x", 1) == -1 && errno == EBADF);
    CHECK(read(1, buf, 1) == -1 && errno == EBADF);
    CHECK(syscall(SYS_openat, AT_FDCWD, 0, O_RDONLY, 0) == -1 && errno == EFAULT);
    CHECK(syscall(SYS_openat, AT_FDCWD, 0x1000, O_RDONLY, 0) == -1 && errno == EFAULT);
    CHECK(open("nested/name", O_RDONLY) == -1 && errno == EINVAL);
    char long_name[257];
    memset(long_name, 'a', sizeof long_name);
    long_name[256] = 0;
    CHECK(open(long_name, O_RDONLY) == -1 && errno == ENAMETOOLONG);
    int fds[2], reuse[2];
    CHECK(pipe(fds) == 0);
    close_fd(fds[0]);
    CHECK(close(fds[0]) == -1 && errno == EBADF);
    CHECK(pipe(reuse) == 0 && reuse[0] == fds[0]);
    CHECK(write(fds[1], "x", 1) == -1 && errno == EPIPE);
    close_fd(fds[1]);
    struct iovec iov[] = {{(void *)"xy", 2}, {(void *)"Z!", 2}};
    CHECK(writev(-1, iov, 2) == -1 && errno == EBADF);
    CHECK(syscall(SYS_write, reuse[1], 0, 1) == -1 && errno == EFAULT);
    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) {
        close_fd(reuse[0]);
        CHECK(writev(reuse[1], iov, 2) == 4);
        return 0; // 保留写端，由 exit 清理。
    }
    close_fd(reuse[1]);
    read_bytes(reuse[0], buf, 4);
    CHECK(memcmp(buf, "xyZ!", 4) == 0);
    CHECK(read(reuse[0], buf, sizeof buf) == 0);
    close_fd(reuse[0]);
    reap(child);
    CHECK(write(2, "[TEST] stderr ok\n", 17) == 17);
    puts("[TEST] fd close reuse fork writev exit-eof ok");
    return 0;
}
