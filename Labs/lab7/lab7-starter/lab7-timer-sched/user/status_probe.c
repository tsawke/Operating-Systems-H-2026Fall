#include <stdio.h>
#include <unistd.h>
#include <sys/wait.h>
int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    int child = fork();
    if (child == 0) _exit(7);
    int status = 0;
    int got = waitpid(child, &status, 0);
    printf("[STATUS] expected=%d got=%d raw=%d exited=%d code=%d\n",
        child, got, status, WIFEXITED(status), WEXITSTATUS(status));
    return got == child && WIFEXITED(status) && WEXITSTATUS(status) == 7 ? 0 : 1;
}
