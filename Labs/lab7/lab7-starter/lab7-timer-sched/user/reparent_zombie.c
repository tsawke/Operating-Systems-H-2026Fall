#include <stdio.h>
#include <unistd.h>
#include <sched.h>
int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    int parent = getpid();
    int child = fork();
    if (child < 0) return 1;
    if (child == 0) {
        printf("[REP-ZOMBIE] child=%d parent=%d exit=23\n", getpid(), parent);
        return 23;
    }
    // 公开诊断 syscall 1000：只观察自己的子进程 Zombie，不回收。
    while (syscall(1000, child) == 0) sched_yield();
    printf("[REP-ZOMBIE] parent=%d child=%d confirmed_zombie=1\n", parent, child);
    return 0;
}
