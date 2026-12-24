// 保留非原子共享访问的数据竞争，行为未定义，仅观察，不要求复现某个数字。
#include "demo.h"
static unsigned long counter=0;
static const unsigned long N=1000000;
static void *worker(void *arg) {
    (void)arg;
    while(counter<N)counter++;
    return NULL;
}
int main(void) {
    int rc=run_threads(worker,20);if(rc)return rc;
    printf("Final counter value: %lu\n",counter);
    return 0;
}
