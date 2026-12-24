#ifndef LAB10_PROBE_H
#define LAB10_PROBE_H
#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <unistd.h>

static inline void checked(int ok, const char *expr, int line) {
    if (!ok) {
        fprintf(stderr, "[TEST FAIL] line=%d errno=%d %s\n", line, errno, expr);
        _exit(23);
    }
}
#define CHECK(e) checked((e), #e, __LINE__)
static inline void close_fd(int fd) { CHECK(close(fd) == 0); }
static inline void reap(pid_t pid) {
    int status = -1;
    CHECK(waitpid(pid, &status, 0) == pid);
    CHECK(WIFEXITED(status) && WEXITSTATUS(status) == 0);
    printf("[TEST] child-reaped parent=%d child=%d\n", getpid(), pid);
}
static inline void write_bytes(int fd, const void *p, size_t n) {
    CHECK(write(fd, p, n) == (ssize_t)n);
}
static inline void read_bytes(int fd, void *p, size_t n) {
    CHECK(read(fd, p, n) == (ssize_t)n);
}
static inline unsigned char byte_at(size_t i) {
    return (unsigned char)((i * 37 + (i >> 8) * 29 + 11) % 251 + 1);
}
#endif
