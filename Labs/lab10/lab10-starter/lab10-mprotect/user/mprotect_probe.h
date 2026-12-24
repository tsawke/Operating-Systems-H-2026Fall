#ifndef LAB10_MPROTECT_PROBE_H
#define LAB10_MPROTECT_PROBE_H
#define _GNU_SOURCE
#include "probe.h"
#include <stdint.h>
#include <sys/mman.h>
#include <sys/syscall.h>

enum { PAGE = 4096, EXPECTED_STORE_EXIT = 197 };
static volatile unsigned char arena[5 * PAGE] __attribute__((aligned(PAGE)));

// 显式标记这一条真实用户态 store 的 PC，两种交叉工具使用同一源文件。
__asm__(
    ".text\n.balign 4\n.global lab10_store\n.type lab10_store,@function\n"
    "lab10_store:\n.global lab10_store_pc\nlab10_store_pc:\n"
    "sb a1, 0(a0)\nret\n.size lab10_store,.-lab10_store\n");
extern void lab10_store(volatile unsigned char *where, unsigned long value);
extern const char lab10_store_pc[];

static void protect(size_t start, size_t bytes, int flags) {
    CHECK(mprotect((void *)(arena + start), bytes, flags) == 0);
}

static void consistency(size_t start, size_t bytes, int flags) {
    CHECK(syscall(1005, 2, arena + start, bytes, flags) == 0);
}

static void initialize(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    CHECK(getpagesize() == PAGE);
    for (size_t i = 0; i < sizeof arena; ++i) arena[i] = byte_at(i);
}

static void verify_data(void) {
    for (size_t i = 0; i < sizeof arena; ++i) CHECK(arena[i] == byte_at(i));
}

static void arm_and_store(size_t offset, int phase) {
    printf("[L10 TEST] pid=%d phase=%d target=%p store=%p\n", getpid(), phase,
           (const void *)(arena + offset), (const void *)lab10_store_pc);
    CHECK(syscall(1005, 1, arena + offset, lab10_store_pc, phase) == 0);
    lab10_store(arena + offset, 200);
    CHECK(!"expected StorePageFault did not occur");
}

static void reap_store(pid_t child, int phase) {
    int status = -1;
    CHECK(waitpid(child, &status, 0) == child);
    CHECK(WIFEXITED(status) && WEXITSTATUS(status) == EXPECTED_STORE_EXIT);
    printf("[L10 REAP] parent=%d child=%d phase=%d code=%d\n", getpid(), child, phase, EXPECTED_STORE_EXIT);
}
#endif
