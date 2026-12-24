#include <stdio.h>
#include <unistd.h>
#include <sched.h>
int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    int parent = getpid();
    int child = fork();
    if (child < 0) return 1;
    if (child > 0) {
        printf("[REP-LIVE] parent=%d child=%d exiting\n", parent, child);
        return 0;
    }
    while (getppid() == parent) sched_yield();
    printf("[REP-LIVE] child=%d original=%d ppid=%d\n", getpid(), parent, getppid());
    return getppid() == 1 ? 0 : 2;
}
