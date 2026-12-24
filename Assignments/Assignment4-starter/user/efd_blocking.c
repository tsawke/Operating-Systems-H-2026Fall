#include "check.h"
int main(void) {
    setvbuf(stdout,NULL,_IONBF,0);
    int fd=eventfd(0,EFD_SEMAPHORE); CHECK(fd>=0);
    pid_t children[2];
    for(int i=0;i<2;i++) {
        pid_t pid=fork(); CHECK(pid>=0);
        if(pid==0) {
            CHECK(syscall(1004,1,fd)==0);
            uint64_t n=999;
            for(int j=0;j<2;j++) {CHECK(read(fd,&n,sizeof n)==sizeof n); CHECK(n==1);}
            CHECK(close(fd)==0); return 0;
        }
        children[i]=pid;
    }
    // FIFO 下先运行已入队的两位读者。观察 syscall 尚未返回，不依赖耗时窗口。
    CHECK(sched_yield()==0);
    CHECK(syscall(1004,2,0)==0);
    uint64_t n=4; CHECK(write(fd,&n,sizeof n)==sizeof n);
    for(int i=0;i<2;i++) {
        int status=-1; CHECK(waitpid(children[i],&status,0)==children[i]);
        CHECK(WIFEXITED(status) && WEXITSTATUS(status)==0);
    }
    CHECK(close(fd)==0); done(); return 0;
}
