// Query the benchmark's accounting counters without stopping its display link.
#include <libproc.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
int main(int argc, char **argv) {
    struct rusage_info_v4 r = {0};
    if (argc!=2 || proc_pid_rusage(atoi(argv[1]), RUSAGE_INFO_V4, (rusage_info_t*)&r)) return 1;
    printf("physical=%.2f MiB rss=%.2f MiB\n", r.ri_phys_footprint/1048576.,r.ri_resident_size/1048576.);
}
