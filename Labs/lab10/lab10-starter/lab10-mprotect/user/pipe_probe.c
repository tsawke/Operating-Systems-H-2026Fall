#include "probe.h"

enum { CAP = 65536 };
static unsigned char input[CAP + 12000], output[CAP + 12000];

static void check_data(size_t start, size_t len) {
    for (size_t i = 0; i < len; ++i) CHECK(output[i] == byte_at(start + i));
}

static void wrap(void) {
    int fds[2];
    CHECK(pipe(fds) == 0);
    write_bytes(fds[1], input, 60000);
    read_bytes(fds[0], output, 59000);
    check_data(0, 59000);
    write_bytes(fds[1], input + 60000, 12000);
    CHECK(read(fds[0], output, sizeof output) == 13000);
    check_data(59000, 13000);
    close_fd(fds[1]);
    CHECK(read(fds[0], output, sizeof output) == 0);
    close_fd(fds[0]);
    puts("[TEST] wrap write=60000+12000 read=59000+13000 content ok");
}

static void writer_first(void) {
    int fds[2], gate[2];
    CHECK(pipe(fds) == 0 && pipe(gate) == 0);
    CHECK(write(fds[1], input, CAP + 19) == CAP);
    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) {
        close_fd(fds[1]); close_fd(gate[1]);
        read_bytes(fds[0], output, 777);
        check_data(0, 777);
        read_bytes(gate[0], output, 1);
        CHECK(output[0] == 1);
        read_bytes(fds[0], output, CAP);
        check_data(777, CAP);
        CHECK(read(fds[0], output, 1) == 0);
        close_fd(fds[0]); close_fd(gate[0]);
        puts("[TEST] writer-first child content ok");
        _exit(0);
    }
    close_fd(fds[0]); close_fd(gate[0]);
    CHECK(write(fds[1], input + CAP, 2000) == 777);
    close_fd(fds[1]);
    unsigned char go = 1;
    write_bytes(gate[1], &go, 1);
    close_fd(gate[1]);
    reap(child);
    puts("[TEST] full writer resume short=777 ok");
}

static void exit_wakes_reader(void) {
    int fds[2];
    CHECK(pipe(fds) == 0);
    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) _exit(0); // 两端仍在文件表，由进程退出归还引用。
    close_fd(fds[1]);
    CHECK(read(fds[0], output, 1) == 0);
    close_fd(fds[0]); reap(child);
    puts("[TEST] blocked reader exit-eof ok");
}

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    for (size_t i = 0; i < sizeof input; ++i) input[i] = byte_at(i);
    wrap(); writer_first(); exit_wakes_reader();
    puts("[TEST] pipe-probe ok");
    return 0;
}
