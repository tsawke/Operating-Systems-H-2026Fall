#include <errno.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

enum { TOTAL = 10, SECONDS = 10, WORK = 256 };
static volatile uint64_t sink;

// 固定且有限的整数工作负载。volatile 写使 -O2 后仍保留计算。
__attribute__((noinline)) static void delay(void) {
    uint64_t x = sink + 1;
    for (unsigned i = 0; i < WORK; ++i) {
        x ^= x >> 13;
        x = x * UINT64_C(6364136223846793005) + i + 1;
    }
    sink = x;
}
static uint64_t ns(struct timespec t) { return (uint64_t)t.tv_sec * UINT64_C(1000000000) + t.tv_nsec; }
static void record(const char *line, int n) {
    // 一条记录一次 write；内核 early_print 的 IRQ 自旋锁保护整条记录。
    if (n <= 0 || n >= 240 || write(1, line, (size_t)n) != n) _exit(90);
}
int main(void) {
    struct timespec start, now;
    pid_t children[TOTAL];
    char line[240];
    if (clock_gettime(CLOCK_MONOTONIC, &start)) return 91;
    pid_t parent = getpid();
    record(line, snprintf(line, sizeof(line), "[RR] begin parent=%d total=%d window_ns=10000000000 start_ns=%" PRIu64 " work=%d\n", parent, TOTAL, ns(start), WORK));
    for (int i = 0; i < TOTAL; ++i) {
        pid_t child = fork();
        if (child < 0) { perror("fork"); return 92; }
        if (child == 0) {
            uint64_t count = 0;
            if (clock_gettime(CLOCK_MONOTONIC, &now)) _exit(91);
            record(line, snprintf(line, sizeof(line), "[RR] start parent=%d pid=%d offset_ns=%" PRIu64 "\n", parent, getpid(), ns(now)-ns(start)));
            do {
                delay(); ++count;
                if (clock_gettime(CLOCK_MONOTONIC, &now)) _exit(91);
            } while (ns(now) - ns(start) < UINT64_C(10000000000));
            record(line, snprintf(line, sizeof(line), "[RR] result parent=%d pid=%d count=%" PRIu64 " elapsed_ns=%" PRIu64 " checksum=%" PRIu64 "\n", parent, getpid(), count, ns(now)-ns(start), sink));
            _exit(0);
        }
        children[i] = child;
    }
    for (int i = 0; i < TOTAL; ++i) {
        int status = -1;
        pid_t got;
        do { got = waitpid(children[i], &status, 0); } while (got < 0 && errno == EINTR);
        record(line, snprintf(line, sizeof(line), "[RR] wait parent=%d expected=%d got=%d raw=%d exited=%d code=%d\n", parent, children[i], got, status, WIFEXITED(status), WIFEXITED(status) ? WEXITSTATUS(status) : -1));
        if (got != children[i] || !WIFEXITED(status) || WEXITSTATUS(status)) return 93;
    }
    syscall(1001);
    record(line, snprintf(line, sizeof(line), "[RR] done parent=%d reaped=%d\n", parent, TOTAL));
    return 0;
}
