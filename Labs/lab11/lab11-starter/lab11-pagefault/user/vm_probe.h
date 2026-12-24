#ifndef LAB11_VM_PROBE_H
#define LAB11_VM_PROBE_H

#include "probe.h"
#include <stdint.h>
#include <sys/mman.h>
#include <sys/syscall.h>

#define PAGE 4096UL

static inline long resident(const volatile void *base, size_t bytes) {
    return syscall(1011, (uintptr_t)base, bytes);
}

static inline void layout(const char *phase, const volatile void *base, size_t bytes, long expected) {
    long actual = resident(base, bytes);
    printf("[VM] phase=%s pid=%d base=%p bytes=%zu pages=%ld\n",
           phase, getpid(), (void *)base, bytes, actual);
    CHECK(actual == expected);
}

static inline volatile unsigned char *anonymous(size_t bytes) {
    return mmap(NULL, bytes, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
}

static inline int present(const volatile void *ptr) {
    return ptr != MAP_FAILED && ptr != NULL && (uintptr_t)ptr % PAGE == 0;
}

#endif
