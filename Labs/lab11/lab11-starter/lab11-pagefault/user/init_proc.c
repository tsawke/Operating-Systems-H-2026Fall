#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <sys/wait.h>
#include <sys/reboot.h>
#include <sched.h>

int main(void)
{
    setvbuf(stdout, NULL, _IONBF, 0);
    printf("[INIT] start pid=%d\n", getpid());
    int shell = fork();
    if (shell < 0) return 1;
    if (shell == 0) {
        execl("shell", "shell", (char *)NULL);
        _exit(127);
    }
    printf("[INIT] shell=%d\n", shell);
    for (;;) {
        int status = 0;
        int child = wait(&status);
        if (child > 0) {
            printf("[INIT] reap child=%d status=%d\n", child, status);
            if (child == shell) {
                puts("[INIT] shell exited; request poweroff");
                int rc = reboot(RB_POWER_OFF);
                printf("[INIT] poweroff returned=%d errno=%d (optional)\n", rc, errno);
            }
        } else {
            // 没有子进程时保留 init，不对 ECHILD 无限打印。
            sched_yield();
        }
    }
}
