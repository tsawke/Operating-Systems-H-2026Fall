#include "mprotect_probe.h"

int main(void) {
    initialize();
    // 非整页长度向上取整，两页都要改权限，左右仍可读写。
    protect(PAGE, 2 * PAGE - 17, PROT_READ);
    consistency(PAGE, 2 * PAGE, PROT_READ);
    verify_data();
    arena[17] = 55;
    arena[3 * PAGE + 17] = 66;
    CHECK(arena[17] == 55 && arena[3 * PAGE + 17] == 66);
    for (int phase = 1; phase <= 2; ++phase) {
        pid_t child = fork();
        CHECK(child >= 0);
        if (child == 0) {
            arm_and_store((size_t)phase * PAGE + 123, phase);
            return 24;
        }
        reap_store(child, phase);
    }
    protect(PAGE, 2 * PAGE - 17, PROT_READ | PROT_WRITE);
    consistency(PAGE, 2 * PAGE, PROT_READ | PROT_WRITE);
    arena[PAGE + 123] = 71;
    arena[2 * PAGE + 123] = 72;
    CHECK(arena[PAGE + 123] == 71 && arena[2 * PAGE + 123] == 72);
    CHECK(arena[17] == 55 && arena[3 * PAGE + 17] == 66);
    puts("[L10 TEST] two pages and untouched neighbors complete");
    return 0;
}
