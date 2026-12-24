#include "mprotect_probe.h"

int main(void) {
    initialize();
    CHECK(syscall(SYS_mprotect, (void *)(arena + 1), PAGE, PROT_READ) == -1 && errno == EINVAL);
    CHECK(syscall(SYS_mprotect, (void *)arena, (size_t)-1, PROT_READ) == -1 && errno == EINVAL);
    CHECK(syscall(SYS_mprotect, (void *)0x1000, PAGE, PROT_READ) == -1 && errno == ENOMEM);
    CHECK(syscall(SYS_mprotect, (void *)arena, PAGE, PROT_NONE) == -1 && errno == EINVAL);
    CHECK(syscall(SYS_mprotect, (void *)arena, PAGE, PROT_WRITE) == -1 && errno == EINVAL);
    CHECK(syscall(SYS_mprotect, (void *)arena, 0, PROT_READ) == 0);
    verify_data();
    puts("[L10 TEST] bounded invalid parameters complete");
    return 0;
}
