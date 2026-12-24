#include "vm_probe.h"

static void check_stack(void) {
    volatile unsigned char data[32 * PAGE];
    uintptr_t start = ((uintptr_t)data + PAGE - 1) & ~(PAGE - 1);
    volatile unsigned char *page = (volatile unsigned char *)(start + 8 * PAGE);
    CHECK((uintptr_t)(page + PAGE) <= (uintptr_t)data + sizeof(data));
    layout("stack-before", page, PAGE, 0);
    CHECK(*page == 0);
    *page = 87;
    CHECK(*page == 87);
    layout("stack-after", page, PAGE, 1);
}

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    check_stack();
    puts("[TEST] stack content checked");
    return 0;
}
