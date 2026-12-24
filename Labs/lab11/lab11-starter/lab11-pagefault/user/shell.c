#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/wait.h>

#define NUM 1024

int execute(char *command)
{
    if (strcmp(command, "exit") == 0) {
        printf("[SHELL] exit pid=%d\n", getpid());
        exit(0);
    }
    pid_t child = fork();
    if (child < 0) { perror("fork"); return -1; }
    if (child == 0) {
        execl(command, command, (char *)NULL);
        fprintf(stderr, "[SHELL] exec failed command=%s errno=%d\n", command, errno);
        _exit(127);
    }
    int status = 0;
    pid_t got;
    do { got = waitpid(child, &status, 0); } while (got < 0 && errno == EINTR);
    printf("[SHELL] wait expected=%d got=%d status=%d\n", child, got, status);
    return got == child ? status : -1;
}

int main(void)
{
    setvbuf(stdout, NULL, _IONBF, 0);
    printf("[SHELL] start pid=%d ppid=%d\n", getpid(), getppid());
    for (;;) {
        char command[NUM];
        printf("~ # ");
        if (!fgets(command, sizeof(command), stdin)) {
            printf("[SHELL] EOF pid=%d\n", getpid());
            return 0;
        }
        size_t n = strcspn(command, "\r\n");
        if (command[n] == '\0' && n == sizeof(command)-1) {
            int c;
            while ((c = getchar()) != '\n' && c != EOF) {}
            puts("[SHELL] input too long");
            continue;
        }
        command[n] = '\0';
        if (n == 0) continue;
        printf("[SHELL] command=%s pid=%d\n", command, getpid());
        execute(command);
    }
}
