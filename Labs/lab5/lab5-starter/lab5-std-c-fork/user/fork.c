#include <errno.h>
#include <stdio.h>
#include <unistd.h>

int main(void)
{
    printf("Hello Fork!, my pid: %d\n", getpid());
    fflush(stdout);
    
    pid_t fork_result = fork();
    if (fork_result < 0)
    {
        printf("FORK_FAILED errno=%d\n", errno);
        return 1;
    }
    if (fork_result == 0)
    {
        // Child process
        printf("Hello from Child Process!, my pid: %d\n", getpid());
        printf("[Child] My Parent's pid: %d\n", getppid());
        printf("[Child] fork returned: %d\n", fork_result);
    }
    else
    {
        // Parent process
        printf("Hello from Parent Process!, my pid: %d\n", getpid());
        printf("[Parent] My Parent's pid: %d\n", getppid());
        printf("[Parent] fork returned: %d\n", fork_result);
    }
    return 0;
}
