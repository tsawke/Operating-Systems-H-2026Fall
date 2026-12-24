#include "vm_probe.h"

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    const size_t len = 8 * PAGE + 33;
    volatile unsigned char *p = anonymous(len);
    if (p == MAP_FAILED && errno == ENOSYS) {
        printf("[TEST] anonymous unsupported errno=%d\n", errno);
        return 77;
    }
    CHECK(present(p));
    layout("anon-reserved", p, len, 0);
    volatile unsigned char *q = anonymous(3 * PAGE);
    CHECK(present(q));
    CHECK((uintptr_t)q >= (uintptr_t)p + 9 * PAGE
          || (uintptr_t)p >= (uintptr_t)q + 3 * PAGE);
    layout("anon-second", q, 3 * PAGE, 0);

    const size_t offsets[] = {0, 4 * PAGE + 17, len - 1};
    for (size_t i = 0; i < sizeof(offsets) / sizeof(offsets[0]); ++i) {
        size_t at = offsets[i];
        CHECK(p[at] == 0);
        p[at] = byte_at(at);
        CHECK(p[at] == byte_at(at));
    }
    CHECK(p[17] == 0 && p[len - 1] == byte_at(len - 1));
    layout("anon-touched", p, len, 3);
    CHECK(q[PAGE + 31] == 0);
    q[PAGE + 31] = 43;
    layout("anon-second-touched", q, 3 * PAGE, 1);

    int from_child[2], to_child[2];
    CHECK(pipe(from_child) == 0 && pipe(to_child) == 0);
    pid_t parent = getpid();
    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) {
        close_fd(from_child[0]);
        close_fd(to_child[1]);
        layout("anon-child-inherited", p, len, 3);
        CHECK(p[0] == byte_at(0) && p[offsets[1]] == byte_at(offsets[1]));
        CHECK(p[len - 1] == byte_at(len - 1) && q[PAGE + 31] == 43);
        CHECK(p[2 * PAGE] == 0);
        p[0] = 213;
        p[2 * PAGE] = 199;
        layout("anon-child-hole", p, len, 4);
        write_bytes(from_child[1], "C", 1);
        char reply;
        read_bytes(to_child[0], &reply, 1);
        CHECK(reply == 'P' && p[0] == 213 && p[2 * PAGE] == 199);
        _exit(0);
    }

    close_fd(from_child[1]);
    close_fd(to_child[0]);
    char reply;
    read_bytes(from_child[0], &reply, 1);
    CHECK(reply == 'C');
    layout("anon-parent-before-hole", p, len, 3);
    CHECK(p[0] == byte_at(0) && p[2 * PAGE] == 0);
    p[0] = 35;
    p[2 * PAGE] = 167;
    layout("anon-parent-after-hole", p, len, 4);
    write_bytes(to_child[1], "P", 1);
    reap(child);
    CHECK(p[0] == 35 && p[2 * PAGE] == 167 && q[PAGE + 31] == 43);
    printf("[TEST] anonymous private parent=%d child=%d\n", parent, child);
    return 0;
}
