#include "check.h"
#include "case.h"
int main(void) {
    setvbuf(stdout,NULL,_IONBF,0);
    CHECK(symlink(A4_TARGET,"/link")==0);
    int fd=open("/link",O_RDONLY); CHECK(fd==-1);
    fd=open(A4_TARGET,O_CREAT|O_WRONLY,0644); CHECK(fd>=0);
    const char value[]=A4_VALUE;
    CHECK(write(fd,value,sizeof value-1)==sizeof value-1); CHECK(close(fd)==0);
    fd=open("/link",O_RDONLY); CHECK(fd>=0);
    char buf[128]={0}; ssize_t n=read(fd,buf,sizeof buf);
    CHECK(n==sizeof value-1); CHECK(memcmp(buf,value,sizeof value-1)==0);
    CHECK(close(fd)==0); done(); return 0;
}
