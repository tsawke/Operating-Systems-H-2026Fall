#ifndef LAB8_DEMO_H
#define LAB8_DEMO_H
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdatomic.h>
#include <sched.h>
static int run_threads(void *(*entry)(void *), int n) {
    pthread_t threads[20]; int made=0, failed=0;
    for(int i=0;i<n;i++) {
        int rc=pthread_create(&threads[i],NULL,entry,NULL);
        if(rc!=0) { fprintf(stderr,"pthread_create: %d\n",rc);failed=1;break; }
        made++;
    }
    for(int i=0;i<made;i++) {
        void *result=NULL;int rc=pthread_join(threads[i],&result);
        if(rc!=0||result!=NULL) {fprintf(stderr,"pthread_join: %d\n",rc);failed=1;}
    }
    return failed ? 2 : 0;
}
#endif
