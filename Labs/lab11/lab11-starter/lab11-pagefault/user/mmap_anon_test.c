#include "vm_probe.h"
#include <time.h>

#define ALLOC_SIZE (100UL * 1024 * 1024)
#define FORK_COUNT 100

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    volatile unsigned char *p = anonymous(ALLOC_SIZE);
    if (p == MAP_FAILED && errno == ENOSYS) {
        printf("[TEST] anonymous unsupported errno=%d\n", errno);
        return 77;
    }
    CHECK(present(p));
    layout("large-reserved", p, ALLOC_SIZE, 0);
    CHECK(p[0] == 0 && p[ALLOC_SIZE - 1] == 0);
    p[0] = 55;
    p[ALLOC_SIZE - 1] = 66;
    layout("large-parent-touched", p, ALLOC_SIZE, 2);

    struct timespec start, end;
    CHECK(clock_gettime(CLOCK_MONOTONIC, &start) == 0);
    pid_t children[FORK_COUNT];
    for (size_t i = 0; i < FORK_COUNT; ++i) {
        pid_t pid = fork();
        CHECK(pid >= 0);
        if (pid == 0) {
            size_t hole = (i + 1) * PAGE;
            CHECK(p[0] == 55 && p[ALLOC_SIZE - 1] == 66 && p[hole] == 0);
            p[hole] = byte_at(i);
            p[0] = 71;
            CHECK(p[hole] == byte_at(i) && p[0] == 71);
            _exit(0);
        }
        children[i] = pid;
    }
    for (size_t i = 0; i < FORK_COUNT; ++i) reap(children[i]);
    CHECK(clock_gettime(CLOCK_MONOTONIC, &end) == 0);
    layout("large-parent-after-fork", p, ALLOC_SIZE, 2);
    CHECK(p[0] == 55 && p[ALLOC_SIZE - 1] == 66 && p[PAGE] == 0);
    long elapsed_ms = (end.tv_sec - start.tv_sec) * 1000 + (end.tv_nsec - start.tv_nsec) / 1000000;
    printf("[TEST] anonymous workload bytes=%lu forks=%d elapsed_ms=%ld\n",
           ALLOC_SIZE, FORK_COUNT, elapsed_ms);
    return 0;
}
