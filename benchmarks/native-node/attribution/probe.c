// Disposable Linux profiler. Each outermost downcall owns its synchronous work.
#include <stdatomic.h>
#include <stdint.h>
#include <time.h>
#include <unistd.h>
#include <stdio.h>
#include <stddef.h>
typedef uint64_t U;
enum { CALLS, WALL, CPU, ALLOC, COPY, METRICS };
static _Atomic U totals[512][METRICS];
static _Thread_local struct { U wall, cpu, alloc, copy; unsigned depth, id; } frame;

static U now(clockid_t clock) {
    struct timespec t;
    clock_gettime(clock,&t);
    return t.tv_sec*1000000000ull + t.tv_nsec;
}
void attr_enter(unsigned id) {
    if (frame.depth++ == 0) {
        frame.id = id;
        frame.alloc = frame.copy = 0;
        frame.wall = now(CLOCK_MONOTONIC);
        frame.cpu = now(CLOCK_THREAD_CPUTIME_ID);
    }
}
void attr_exit(void) {
    if (--frame.depth == 0) {
        U cpu = now(CLOCK_THREAD_CPUTIME_ID) - frame.cpu;
        U ns = now(CLOCK_MONOTONIC) - frame.wall;
        _Atomic U *r = totals[frame.id];
        atomic_fetch_add_explicit(r+CALLS, 1, memory_order_relaxed);
        atomic_fetch_add_explicit(r+WALL, ns, memory_order_relaxed);
        atomic_fetch_add_explicit(r+CPU, cpu, memory_order_relaxed);
        atomic_fetch_add_explicit(r+ALLOC, frame.alloc, memory_order_relaxed);
        atomic_fetch_add_explicit(r+COPY, frame.copy, memory_order_relaxed);
    }
}
void attr_alloc(size_t n) {
    if (frame.depth) frame.alloc += n;
    else atomic_fetch_add_explicit(&totals[0][ALLOC],n,memory_order_relaxed);
}
extern void *__real_memcpy(void *, const void *, size_t);
extern void *__real_memmove(void *, const void *, size_t);
void *__wrap_memcpy(void *dst,const void *src,size_t n) {
    if (frame.depth) frame.copy += n;
    return __real_memcpy(dst,src,n);
}
void *__wrap_memmove(void *dst,const void *src,size_t n) {
    if (frame.depth) frame.copy += n;
    return __real_memmove(dst,src,n);
}
void attr_dump(void) {
    char path[128];
    snprintf(path,sizeof(path),"/tmp/hot/native-%d.csv",getpid());
    FILE *f=fopen(path,"w");
    if (!f) return;
    for (int i=0;i<512;i++) {
        if (i && !totals[i][CALLS]) continue;
        fprintf(f,"%d",i);
        for (int j=0;j<METRICS;j++) fprintf(f,",%llu",(unsigned long long)totals[i][j]);
        fputc('\n',f);
    }
    fclose(f);
}
