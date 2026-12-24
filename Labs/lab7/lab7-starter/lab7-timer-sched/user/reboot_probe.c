#include <errno.h>
#include <stdio.h>
#include <unistd.h>
int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    errno = 0;
    long a = syscall(142, 0, 672274793, 0x4321fedc, 0);
    printf("[REBOOT-ABI] bad_magic rc=%ld errno=%d\n", a, errno);
    errno = 0;
    long b = syscall(142, 0xfee1dead, 672274793, 0x12345678, 0);
    printf("[REBOOT-ABI] bad_command rc=%ld errno=%d\n", b, errno);
    return a == -1 && b == -1 && errno == EINVAL ? 0 : 1;
}
