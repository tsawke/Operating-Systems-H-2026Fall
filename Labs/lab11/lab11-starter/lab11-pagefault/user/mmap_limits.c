#include "vm_probe.h"

static void expect_error(long error, uintptr_t addr, size_t len, int flags, int fd) {
    errno = 0;
    long result = syscall(SYS_mmap, addr, len, PROT_READ, flags, fd, 0);
    CHECK(result == -1 && errno == error);
}

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    expect_error(EINVAL, 0, 0, MAP_PRIVATE | MAP_ANONYMOUS, -1);
    expect_error(EINVAL, 0, SIZE_MAX, MAP_PRIVATE | MAP_ANONYMOUS, -1);
    expect_error(EINVAL, 0x30000001, PAGE, MAP_PRIVATE | MAP_FIXED, -1);
    expect_error(EBADF, 0x30000000, PAGE, MAP_PRIVATE | MAP_FIXED, -1);

    int fd = open("lab11-overlap", O_CREAT | O_RDWR, 0600);
    CHECK(fd >= 0);
    uintptr_t addr = 0x31000000;
    CHECK(syscall(SYS_mmap, addr, PAGE, PROT_READ, MAP_PRIVATE | MAP_FIXED, fd, 0) == (long)addr);
    expect_error(EEXIST, addr, PAGE, MAP_PRIVATE | MAP_FIXED, fd);
    close_fd(fd);
    puts("[TEST] range errors and overlap checked");
    return 0;
}
