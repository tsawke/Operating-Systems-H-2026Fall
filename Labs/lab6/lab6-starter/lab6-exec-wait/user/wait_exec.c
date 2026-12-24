#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <sys/wait.h>
int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    int child = fork();
    if (child == 0) {
        printf("[COMBO] before exec pid=%d\n", getpid());
        execl("hello_world", "hello_world", (char *)NULL);
        _exit(127);
    }
    int status = 0;
    int got = waitpid(child, &status, 0);
    printf("[COMBO] expected=%d got=%d status=%d\n", child, got, status);
    return got == child && status == 0 ? 0 : 1;
}
