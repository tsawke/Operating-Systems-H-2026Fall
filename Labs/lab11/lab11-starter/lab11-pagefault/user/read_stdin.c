#include <stdio.h>

int main(int argc, char *argv[])
{
    // Disable buffer in STDOUT
    setvbuf(stdout, NULL, _IONBF, 0);

    printf("Ready to receive console input!\n");

    char input[64];
    if (scanf("%63s", input) != 1) return 1;

    printf("Here is your input: %s\n", input);
}