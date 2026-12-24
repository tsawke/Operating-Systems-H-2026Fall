#include "check.h"
static void empty(int fd) {
    uint64_t n=999;
    errno=0;
    CHECK(read(fd,&n,sizeof n)==-1);
    CHECK(errno==EAGAIN);
}
int main(void) {
    setvbuf(stdout,NULL,_IONBF,0);
    int fd=eventfd(0,EFD_SEMAPHORE|EFD_NONBLOCK);
    CHECK(fd>=0);
    uint64_t n=4;
    CHECK(write(fd,&n,sizeof n)==sizeof n);
    for (int i=0;i<4;i++) {n=777; CHECK(read(fd,&n,sizeof n)==sizeof n); CHECK(n==1);}
    empty(fd); empty(fd);
    n=4; CHECK(write(fd,&n,sizeof n)==sizeof n);
    for (int i=0;i<2;i++) {CHECK(read(fd,&n,sizeof n)==sizeof n); CHECK(n==1);}
    n=2; CHECK(write(fd,&n,sizeof n)==sizeof n);
    for (int i=0;i<4;i++) {CHECK(read(fd,&n,sizeof n)==sizeof n); CHECK(n==1);}
    for(int i=0;i<100;i++) empty(fd);
    CHECK(close(fd)==0);
    fd=eventfd(2,EFD_NONBLOCK); CHECK(fd>=0);
    n=3; CHECK(write(fd,&n,sizeof n)==sizeof n);
    CHECK(read(fd,&n,sizeof n)==sizeof n); CHECK(n==5); empty(fd);
    CHECK(close(fd)==0); done(); return 0;
}
