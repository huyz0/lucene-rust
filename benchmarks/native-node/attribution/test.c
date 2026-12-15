// One known copy, two nested calls and one allocation. Build without builtin memcpy.
#include <stdio.h>
#include <string.h>
#include <unistd.h>
void attr_enter(unsigned);
void attr_exit(void);
void attr_alloc(size_t);
void attr_dump(void);
int main(void) {
    char src[1024]={1}, dest[1024];
    attr_enter(1);
    attr_enter(2);
    attr_alloc(513);
    memcpy(dest,src,sizeof src);
    attr_exit();
    attr_exit();
    attr_dump();
    printf("native-%d.csv\n", getpid());
    return dest[0] != 1;
}
