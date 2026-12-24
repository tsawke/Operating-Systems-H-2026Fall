#define _GNU_SOURCE
#include <stdio.h>
#include <sys/syscall.h>
#include <unistd.h>

static volatile int global_value = 41;

int main(void)
{
    volatile int stack_value = 41;
    long heap_start = syscall(SYS_brk, 0);
    long expected_end = heap_start + 4096;
    if (syscall(SYS_brk, expected_end) != expected_end)
        return 1;
    volatile int *heap_value = (volatile int *)heap_start;
    *heap_value = 41;
    long heap_end = syscall(SYS_brk, 0);
    pid_t parent_pid = getpid();
    pid_t result = fork();
    if (result < 0)
        return 1;

    int ok = global_value == 41 && stack_value == 41 && *heap_value == 41;
    ok &= syscall(SYS_brk, 0) == heap_end;
    global_value = stack_value = *heap_value = result == 0 ? 77 : 99;
    if (result == 0)
        ok &= getpid() != parent_pid && getppid() == parent_pid;
    else
        ok &= getpid() == parent_pid && result != parent_pid;
    printf("FORK_MEMORY %s %s\n", result == 0 ? "child" : "parent", ok ? "PASS" : "FAIL");
    return ok ? 0 : 1;
}
