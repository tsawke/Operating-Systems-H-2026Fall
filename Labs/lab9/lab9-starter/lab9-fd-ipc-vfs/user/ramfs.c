#include "probe.h"

static void put(const char *name, const char *value) {
    int fd = open(name, O_WRONLY | O_CREAT, 0644);
    CHECK(fd >= 0);
    write_bytes(fd, value, 5);
    close_fd(fd);
}

static int show(const char *name, const char *expected) {
    char buffer[6] = {0};
    int fd = open(name, O_RDONLY);
    CHECK(fd >= 0);
    read_bytes(fd, buffer, 5);
    close_fd(fd);
    printf("Content of %s: %s\n", name, buffer);
    return memcmp(buffer, expected, 5) == 0;
}

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    put("hello", "Hello"); put("world", "World");
    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) {
        int first = show("hello", "Hello");
        int second = show("world", "World");
        return first && second ? 0 : 1;
    }
    reap(child);
    puts("[TEST] ramfs-demo ok");
    return 0;
}
