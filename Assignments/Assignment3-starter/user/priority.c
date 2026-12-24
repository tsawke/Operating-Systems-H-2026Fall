#include <stdio.h>
#include <stdint.h>
#include <unistd.h>
#include <sys/wait.h>
#include <sys/reboot.h>
#include <sys/resource.h>
#include <time.h>
#include <sched.h>
#include "case.h"
static volatile uint64_t sink;
static uint64_t ms(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return (uint64_t)t.tv_sec*1000+t.tv_nsec/1000000;}
int main(void){
 setvbuf(stdout,0,_IONBF,0);
 int priorities[]={20,40,60,80,10},pids[5],seen[5]={0};uint64_t start=ms();
 for(int i=0;i<5;i++){
  int child=fork();if(child<0)return 20;
  if(child==0){
   if(i<4 && setpriority(PRIO_PROCESS,0,priorities[i])!=0)return 21;
   uint64_t count=0,x=1;
   do {for(int j=0;j<128;j++){x^=x>>13;x=x*6364136223846793005ULL+1;}sink=x;count++;}while(ms()-start<4000);
   syscall(404,count);
   int rank=ORDERMODE==0?i:ORDERMODE==1?4-i:(i*2)%5;
   while(ms()-start<4000+rank*400)sched_yield();
   return 0;
  }
  pids[i]=child;syscall(403,child,priorities[i]);
  printf("A3_PRIORITY_CREATE index=%d pid=%d priority=%d\n",i,child,priorities[i]);
 }
 for(int n=0;n<5;n++){
  int status=-1,got=waitpid(-1,&status,0),index=-1;
  for(int i=0;i<5;i++)if(pids[i]==got)index=i;
  if(index<0||seen[index]++||status!=0){reboot(RB_POWER_OFF);return 22;}
  printf("A3_PRIORITY_WAIT pid=%d priority=%d status=%d\n",got,priorities[index],status);
 }
 syscall(405,2);puts("A3_PRIORITY_COMPLETE");reboot(RB_POWER_OFF);return 0;
}
