#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <unistd.h>

static int expect_error(long result, int expected)
{
    return result == -1 && errno == expected;
}

int main(void)
{
    struct rlimit limit = {1, 1};
    int ok = syscall(SYS_prlimit64, 0, RLIMIT_STACK, NULL, NULL) == 0;

    errno = 0;
    ok &= expect_error(syscall(SYS_prlimit64, 0, RLIMIT_STACK, &limit, NULL), EINVAL);
    errno = 0;
    ok &= expect_error(syscall(SYS_prlimit64, 0, RLIMIT_NOFILE, NULL, &limit), EINVAL);
    errno = 0;
    ok &= expect_error(syscall(SYS_prlimit64, 12345, RLIMIT_STACK, NULL, &limit), EINVAL);
    errno = 0;
    ok &= expect_error(syscall(SYS_prlimit64, 0, RLIMIT_STACK, NULL, (void *)0x4000000000ULL), EFAULT);
    errno = 0;
    ok &= expect_error(syscall(SYS_prlimit64, 0, RLIMIT_STACK, NULL, (void *)-1), EFAULT);
    errno = 0;
    ok &= expect_error(syscall(SYS_prlimit64, 0, RLIMIT_STACK, NULL, (void *)0x30000000), EFAULT);

    printf("PRLIMIT_EDGES %s\n", ok ? "PASS" : "FAIL");
    return ok ? 0 : 1;
}
