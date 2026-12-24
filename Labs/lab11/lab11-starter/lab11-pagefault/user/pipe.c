#include "probe.h"

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    int fd[2];
    CHECK(pipe(fd) == 0);
    int child = fork();
    CHECK(child >= 0);
    const char message[] = "Hello from parent!";
    if (child == 0) {
        unsigned char buffer[sizeof(message)];
        close_fd(fd[1]);
        read_bytes(fd[0], buffer, sizeof(buffer));
        CHECK(memcmp(buffer, message, sizeof(message)) == 0);
        CHECK(read(fd[0], buffer, 1) == 0);
        close_fd(fd[0]);
        _exit(0);
    }
    close_fd(fd[0]);
    write_bytes(fd[1], message, sizeof(message));
    close_fd(fd[1]);
    reap(child);
    puts("[TEST] pipe data and EOF checked");
    return 0;
}
