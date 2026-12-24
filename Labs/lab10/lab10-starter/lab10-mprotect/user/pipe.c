#include "probe.h"

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    const char message[] = "Hello from parent!";
    int fds[2];
    CHECK(pipe(fds) == 0);
    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) {
        close_fd(fds[1]);
        char received[sizeof message];
        read_bytes(fds[0], received, sizeof message - 1);
        CHECK(memcmp(received, message, sizeof message - 1) == 0);
        CHECK(read(fds[0], received + sizeof message - 1, 1) == 0);
        received[sizeof message - 1] = '\0';
        printf("Child: Read '%s' from pipe\n", received);
        close_fd(fds[0]);
        return 0;
    }
    close_fd(fds[0]);
    sched_yield(); // 默认 FIFO 中先让已入队的孩子执行空读。
    write_bytes(fds[1], message, sizeof message - 1);
    close_fd(fds[1]);
    reap(child);
    puts("[TEST] pipe-demo ok");
    return 0;
}
