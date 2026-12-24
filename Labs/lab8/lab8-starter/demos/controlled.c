// 所有共享访问都是原子操作，因此没有C数据竞争；拆开的load/store仍会丢失逻辑更新。
#include "demo.h"
static atomic_ulong counter=0;
static atomic_int ready=0;
static void *worker(void *arg) {
    (void)arg;
    unsigned long old=atomic_load(&counter);
    atomic_fetch_add(&ready,1);
    while(atomic_load(&ready)!=2)sched_yield();
    atomic_store(&counter,old+1);
    return NULL;
}
int main(void) {
    int rc=run_threads(worker,2);if(rc)return rc;
    unsigned long value=atomic_load(&counter);
    printf("Controlled counter value: %lu\n",value);
    return value==1 ? 0 : 1;
}
