#include "vm_probe.h"

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    const char content[] = "Hello World";
    int fd = open("lab11-mmap", O_RDWR | O_CREAT, 0644);
    CHECK(fd >= 0);

    // 两页都含有真实文件数据，尾页的剩余部分来自零填充。
    unsigned char data[PAGE + sizeof(content)];
    for (size_t i = 0; i < PAGE; ++i) data[i] = byte_at(i);
    memcpy(data + PAGE, content, sizeof(content));
    write_bytes(fd, data, sizeof(data));

    volatile unsigned char *base = mmap((void *)0x30000000, sizeof(data),
                                        PROT_READ, MAP_PRIVATE | MAP_FIXED, fd, 0);
    CHECK(present(base) && (uintptr_t)base == 0x30000000);
    close_fd(fd); // VmArea 持有文件后端，关闭原 FD 后仍应可访问。
    layout("file-before", base, sizeof(data), 0);
    CHECK(base[0] == byte_at(0) && base[PAGE - 1] == byte_at(PAGE - 1));
    layout("file-first", base, sizeof(data), 1);
    for (size_t i = 0; i < sizeof(content); ++i) CHECK(base[PAGE + i] == content[i]);
    CHECK(base[2 * PAGE - 1] == 0);
    layout("file-after", base, sizeof(data), 2);
    printf("[TEST] file content=%s\n", content);

    errno = 0;
    int result = munmap((void *)base, sizeof(data));
    CHECK(result == 0 || (result == -1 && errno == ENOSYS));
    printf("[TEST] file cleanup=%s\n", result == 0 ? "munmap" : "exit");
    return 0;
}
