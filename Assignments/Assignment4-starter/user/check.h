#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sched.h>
#include <sys/eventfd.h>
#include <sys/wait.h>
#include <sys/syscall.h>
#define CHECK(x) do { if (!(x)) { fprintf(stderr,"A4_ASSERT line=%d errno=%d %s\n",__LINE__,errno,#x); exit(23); } } while (0)
static void done(void) { CHECK(syscall(1004,9,0)==0); puts("A4_CHECKS_DONE"); }
