#include "mprotect_probe.h"

int main(void) {
    initialize();
    protect(PAGE, PAGE, PROT_READ);
    verify_data();
    consistency(PAGE, PAGE, PROT_READ);
    protect(PAGE, PAGE, PROT_READ | PROT_WRITE);
    consistency(PAGE, PAGE, PROT_READ | PROT_WRITE);
    verify_data();
    arena[PAGE + 123] = 181;
    CHECK(arena[PAGE + 123] == 181);
    arena[PAGE + 123] = byte_at(PAGE + 123);
    verify_data();
    puts("[L10 TEST] restore retained data and writes complete");
    return 0;
}
