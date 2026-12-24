// Linux/glibc user CPU samples for a separate replay. No perf privileges needed.
#define _GNU_SOURCE
#include <link.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

static unsigned short bins[1 << 22];

static int start(struct dl_phdr_info *info, size_t size, void *unused) {
    (void) size;
    (void) unused;
    // The first mapping is the main executable. Ignore shared libraries.
    if (profil(bins, sizeof bins, info->dlpi_addr, 4096) != 0) abort();
    return 1;
}

__attribute__((constructor)) static void init(void) {
    dl_iterate_phdr(start, NULL);
}

__attribute__((destructor)) static void finish(void) {
    profil(bins, 0, 0, 0);
    FILE *out = fopen(getenv("VALIDATE_SAMPLES"), "w");
    if (!out) abort();
    for (size_t i = 0; i < sizeof bins / sizeof bins[0]; ++i)
        if (bins[i]) fprintf(out, "%zx %u\n", i * 32, bins[i]);
    fclose(out);
}
