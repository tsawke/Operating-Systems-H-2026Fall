#include "mprotect_probe.h"

int main(void) {
    initialize();
    protect(PAGE, PAGE, PROT_READ);
    consistency(PAGE, PAGE, PROT_READ);
    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) {
        consistency(PAGE, PAGE, PROT_READ);
        CHECK(arena[PAGE + 123] == byte_at(PAGE + 123));
        arm_and_store(PAGE + 123, 1);
        return 24;
    }
    reap_store(child, 1);
    protect(PAGE, PAGE, PROT_READ | PROT_WRITE);
    arena[PAGE + 123] = 44;
    CHECK(arena[PAGE + 123] == 44);
    puts("[L10 TEST] fork preserves permissions complete");
    return 0;
}
