#include "demo.h"
static atomic_ulong counter=0;
static const unsigned long N=1000000;
static void *worker(void *arg) {
    (void)arg;
    for(;;) {
        unsigned long current=atomic_load(&counter);
        if(current>=N)break;
        atomic_compare_exchange_weak(&counter,&current,current+1);
    }
    return NULL;
}
int main(void) {
    int rc=run_threads(worker,20);if(rc)return rc;
    unsigned long value=atomic_load(&counter);
    printf("Final counter value: %lu\n",value);
    return value==N ? 0 : 1;
}
