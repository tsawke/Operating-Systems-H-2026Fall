#include "probe.h"

static unsigned char data[4][8192], output[8192];
static const char *names[] = {"note", "notes", "note-very-long", "note-8192"};
static const size_t lengths[] = {13, 57, 1025, 8192};

static int opened(const char *name, int flags) {
    int fd = open(name, flags, 0644);
    CHECK(fd >= 0);
    return fd;
}

static void verify(size_t i) {
    int fd = opened(names[i], O_RDONLY);
    size_t n = lengths[i];
    memset(output, 0, sizeof output);
    if (n == sizeof output) {
        read_bytes(fd, output, n);
    } else {
        read_bytes(fd, output, 3);
        read_bytes(fd, output + 3, n - 3);
    }
    CHECK(memcmp(output, data[i], n) == 0);
    CHECK(read(fd, output, 1) == 0);
    close_fd(fd);
    printf("[TEST] file name=%s bytes=%zu pid=%d\n", names[i], n, getpid());
}

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    for (size_t i = 0; i < 4; ++i) {
        for (size_t j = 0; j < lengths[i]; ++j) data[i][j] = byte_at(j + i * 307 + (size_t)getpid());
        int fd = opened(names[i], O_CREAT | O_WRONLY);
        CHECK(read(fd, output, 1) == -1 && errno == EBADF);
        if (i == 3) {
            write_bytes(fd, data[i], lengths[i]);
        } else {
            write_bytes(fd, data[i], 3);
            write_bytes(fd, data[i] + 3, lengths[i] - 3);
        }
        close_fd(fd);
    }
    for (size_t i = 0; i < 4; ++i) verify(i);

    int old = opened(names[0], O_RDONLY);
    int writer = opened(names[0], O_WRONLY);
    data[0][0] ^= 0x55;
    write_bytes(writer, data[0], 1);
    close_fd(writer);
    read_bytes(old, output, 1);
    CHECK(output[0] == data[0][0]);
    int another = opened(names[0], O_RDONLY);
    CHECK(write(another, "x", 1) == -1 && errno == EBADF);
    read_bytes(another, output, 1);
    CHECK(output[0] == data[0][0]);
    close_fd(another);

    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) {
        read_bytes(old, output, 1);
        CHECK(output[0] == data[0][1]); // 继承的同一打开对象共享偏移。
        close_fd(old);
        for (size_t i = 0; i < 4; ++i) verify(i); // 新 open 的偏移从零开始。
        return 0;
    }
    reap(child);
    read_bytes(old, output, 1);
    CHECK(output[0] == data[0][2]);
    close_fd(old);
    puts("[TEST] ramfs-probe shared offset retained data 8192 ok");
    return 0;
}
