#include "probe.h"

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    char buf[5] = {0, 0, 0, 0, 'G'};
    puts("[TEST] stdin ready");
    read_bytes(0, buf, 4);
    CHECK(memcmp(buf, "abcd", 4) == 0 && buf[4] == 'G');
    read_bytes(0, buf, 1);
    CHECK(buf[0] == '\n' && buf[4] == 'G');
    puts("[TEST] stdin bound ok");
    CHECK(read(0, buf, 1) == 0);
    puts("[TEST] stdin eof ok");
    return 0;
}
