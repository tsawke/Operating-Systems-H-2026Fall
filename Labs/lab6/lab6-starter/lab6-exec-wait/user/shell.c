#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/wait.h>

#define NUM 1024

int execute(char *command)
{
    // TODO-SHELL：exit 退出 Shell；其他命令使用 fork、exec、wait。
    if (strcmp(command, "exit") == 0) exit(0);

    pid_t child = fork();
    if (child < 0) {
        perror("fork");
        return -1;
    }
    if (child == 0) {
        execl(command, command, (char *)NULL);
        perror(command);
        _exit(127);
    }

    pid_t result;
    do {
        result = waitpid(child, NULL, 0);
    } while (result < 0 && errno == EINTR);
    if (result < 0) {
        perror("waitpid");
        return -1;
    }
    return 0;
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
