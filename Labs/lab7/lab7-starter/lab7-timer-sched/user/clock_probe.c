#include <errno.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>
int main(void) {
    struct timespec a,b;
    if (clock_gettime(CLOCK_MONOTONIC,&a)) return 1;
    do { if (clock_gettime(CLOCK_MONOTONIC,&b)) return 2; }
    while (b.tv_sec==a.tv_sec && b.tv_nsec==a.tv_nsec);
    printf("[CLOCK] a_sec=%ld a_nsec=%ld b_sec=%ld b_nsec=%ld\n",a.tv_sec,a.tv_nsec,b.tv_sec,b.tv_nsec);
    errno=0; long rc=syscall(SYS_clock_gettime,999,&b); int e=errno;
    printf("[CLOCK] bad_id rc=%ld errno=%d\n",rc,e);
    errno=0; rc=syscall(SYS_clock_gettime,CLOCK_MONOTONIC,0); e=errno;
    printf("[CLOCK] bad_addr rc=%ld errno=%d\n",rc,e);
    errno=0; rc=syscall(SYS_clock_gettime,CLOCK_MONOTONIC,(void*)-16L); e=errno;
    printf("[CLOCK] high_addr rc=%ld errno=%d\n",rc,e);
    return 0;
}
