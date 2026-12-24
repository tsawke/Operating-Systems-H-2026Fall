#include <stdio.h>
#include <unistd.h>
#include <sys/wait.h>
#include <sys/reboot.h>
int main(void){
 setvbuf(stdout,0,_IONBF,0);
 int requests[]={1000,5000};
 for(int i=0;i<2;i++){
  int child=fork();if(child<0)return 10;
  if(child==0){long rc=syscall(401,requests[i]);return rc==0?0:11;}
  syscall(403,child,requests[i]);
  int status=-1,got;
  do {syscall(402);got=waitpid(child,&status,WNOHANG);}while(got<0);
  printf("A3_TIMER_WAIT pid=%d request_ms=%d got=%d status=%d\n",child,requests[i],got,status);
  if(got!=child||status!=0){reboot(RB_POWER_OFF);return 12;}
 }
 syscall(405,1);
 puts("A3_TIMER_COMPLETE");reboot(RB_POWER_OFF);return 0;
}
