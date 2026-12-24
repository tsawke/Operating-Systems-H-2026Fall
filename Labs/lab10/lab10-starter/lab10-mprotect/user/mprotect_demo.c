#include "mprotect_probe.h"

int main(void) {
    initialize();
    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) {
        protect(PAGE, PAGE, PROT_READ | PROT_WRITE);
        arena[PAGE + 123] = 100;
        CHECK(arena[PAGE + 123] == 100);
        puts("[L10 TEST] rw write readback=100");
        protect(PAGE, PAGE, PROT_READ);
        CHECK(arena[PAGE + 123] == 100);
        puts("[L10 TEST] ro readback=100");
        arm_and_store(PAGE + 123, 1);
        return 24;
    }
    reap_store(child, 1);
    puts("[L10 TEST] demo complete");
    return 0;
}
