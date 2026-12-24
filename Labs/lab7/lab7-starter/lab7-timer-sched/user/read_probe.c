#include <stdio.h>
#include <unistd.h>
int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    struct { char data[4]; char guard[4]; } b = {{0}, {'G','U','A','R'}};
    puts("[READ] ready");
    int n = read(0, b.data, 4);
    printf("[READ] n=%d bytes=%02x,%02x,%02x,%02x guard=%c%c%c%c\n", n,
        (unsigned char)b.data[0], (unsigned char)b.data[1], (unsigned char)b.data[2],
        (unsigned char)b.data[3], b.guard[0],b.guard[1],b.guard[2],b.guard[3]);
    return 0;
}
