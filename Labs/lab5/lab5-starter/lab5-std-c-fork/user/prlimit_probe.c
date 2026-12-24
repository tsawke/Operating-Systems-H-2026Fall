#include <errno.h>
#include <stdio.h>
#include <sys/resource.h>

int main(void)
{
    struct rlimit stack_limit;
    int stack_rc = getrlimit(RLIMIT_STACK, &stack_limit);
    printf("PRLIMIT stack rc=%d soft=%llu hard=%llu\n",
           stack_rc,
           (unsigned long long)stack_limit.rlim_cur,
           (unsigned long long)stack_limit.rlim_max);

    struct rlimit nofile_limit;
    errno = 0;
    int nofile_rc = getrlimit(RLIMIT_NOFILE, &nofile_limit);
    printf("PRLIMIT unsupported rc=%d errno=%d\n", nofile_rc, errno);
    return 0;
}
