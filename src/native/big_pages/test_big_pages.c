/* The test of libx4mp_big_pages.so: a program that calls itself X4 and holds memory of the kinds X4 has. It never runs
 * X4. tools/dev/build_big_pages.py --test starts it with the library in front of it, by a name that is X4's and by one
 * that is not. For its first 3 seconds it has a child, as a save by fork() has: the library must rest then. Prints one line, 'failures=0' when all is right. */
#define _GNU_SOURCE
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define PIECE 0x200000ul
#define PIECES 64ul

static volatile int stop;
static uint64_t longest_us, rounds, longest_new_us, new_over_1ms, news;
static int failures;

static void check(int right, const char *what) {
    if (right) return;
    failures++;
    printf("WRONG: %s\n", what);
}

static uint64_t now_us(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000u + (uint64_t)t.tv_nsec / 1000u;
}

/* Whole pieces, begun on a piece's border so that no neighbour joins them (a page nobody may read lies between). */
static uint64_t *memory(int mode, int against) {
    char *all = mmap(NULL, (PIECES + 2) * PIECE, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (all == MAP_FAILED) exit(2);
    char *at = (char *)(((uintptr_t)all + PIECE) & ~(PIECE - 1));
    if (mprotect(at, PIECES * PIECE, PROT_READ | PROT_WRITE | mode)) exit(2);
    if (against) madvise(at, PIECES * PIECE, MADV_NOHUGEPAGE);
    return (uint64_t *)at;
}

static void fill(uint64_t *at, uint64_t seed) {
    for (uint64_t i = 0; i < PIECES * PIECE / 8; i++) at[i] = i * 0x9e3779b97f4a7c15u + seed;
}

static int same(const uint64_t *at, uint64_t seed) {
    for (uint64_t i = 0; i < PIECES * PIECE / 8; i++) if (at[i] != i * 0x9e3779b97f4a7c15u + seed) return 0;
    return 1;
}

/* A thread that works in the memory while it is exchanged: each round adds 1 to one word a page. */
static void *work(void *memory) {
    uint64_t *at = memory;
    while (!stop) {
        uint64_t before = now_us();
        for (uint64_t i = 0; i < PIECES * PIECE / 8; i += 512) at[i]++;
        uint64_t us = now_us() - before;
        if (us > longest_us) longest_us = us;
        rounds++;
    }
    return NULL;
}

/* A thread that asks for new memory all the time, as X4's do: how long the longest of it waits for the process's lock. */
static void *ask_for_new(void *unused) {
    (void)unused;
    while (!stop) {
        uint64_t before = now_us();
        char *at = mmap(NULL, 65536, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        if (at == MAP_FAILED) exit(2);
        for (int i = 0; i < 65536; i += 4096) at[i] = 1;
        munmap(at, 65536);
        uint64_t us = now_us() - before;
        if (us > longest_new_us) longest_new_us = us;
        new_over_1ms += us > 1000;
        news++;
        usleep(50);
    }
    return NULL;
}

/* 1: this PC gives big pages to everybody unasked ('always'); then 'nothing in big pages' cannot be checked. */
static int unasked(void) {
    char text[128] = "";
    FILE *f = fopen("/sys/kernel/mm/transparent_hugepage/enabled", "r");
    if (f) { if (!fgets(text, sizeof text, f)) *text = 0; fclose(f); }
    return strstr(text, "[always]") != NULL;
}

/* What the kernel says of the area at `at`: kB in big pages. */
static long huge_kb(const void *at) {
    char line[512];
    unsigned long start, end;
    long kb = -1;
    int here = 0;
    FILE *f = fopen("/proc/self/smaps", "r");
    while (f && fgets(line, sizeof line, f)) {
        if (sscanf(line, "%lx-%lx ", &start, &end) == 2) here = start <= (uintptr_t)at && (uintptr_t)at < end;
        else if (here) sscanf(line, "AnonHugePages: %ld", &kb);
    }
    if (f) fclose(f);
    return kb;
}

int main(int argc, char **argv) {
    int seconds = argc > 1 ? atoi(argv[1]) : 6, big = argc > 2 && !strcmp(argv[2], "big");
    int some = argc > 2 && !strcmp(argv[2], "some"); /* it stops before all is asked for */
    uint64_t *heap = memory(0, 0), *worked = memory(0, 0), *sparse = memory(0, 0);
    uint64_t *against = memory(0, 1), *code = memory(PROT_EXEC, 0);
    fill(heap, 1); fill(worked, 2); fill(against, 3); fill(code, 4);
    for (uint64_t i = 0; i < PIECES; i++) sparse[i * PIECE / 8] = i;
    pthread_t worker, asker;
    if (pthread_create(&worker, NULL, work, worked) || pthread_create(&asker, NULL, ask_for_new, NULL)) return 2;
    pid_t child = fork();
    if (!child) { sleep(3); _exit(0); }
    usleep(2500000);
    long early = huge_kb(heap) + huge_kb(worked);
    waitpid(child, NULL, 0);
    for (uint64_t i = 0; i < PIECES; i++) { /* the kernel exchanges no piece that nobody has written to since the fork */
        volatile uint64_t *word = &heap[i * PIECE / 8];
        *word = *word;
    }
    sleep((unsigned)seconds);
    stop = 1;
    pthread_join(worker, NULL);
    pthread_join(asker, NULL);
    long kb[5] = {huge_kb(heap), huge_kb(worked), huge_kb(sparse), huge_kb(against), huge_kb(code)};
    for (uint64_t i = 0; i < PIECES * PIECE / 8; i += 512) worked[i] -= rounds;
    check(same(heap, 1) && same(worked, 2) && same(against, 3) && same(code, 4), "a byte has changed");
    for (uint64_t i = 0; i < PIECES; i++) check(sparse[i * PIECE / 8] == i, "a word of the sparse memory has changed");
    check(!big || (kb[0] > 0 && kb[1] > 0), "nothing in big pages");
    check(kb[3] == 0, "memory that is to stay in small pages was moved");
    if (!unasked()) {
        check(big || some || (kb[0] == 0 && kb[1] == 0), "big pages unasked");
        check(early == 0, "big pages while a child lived");
        check(kb[2] == 0, "sparse memory in big pages");
        check(kb[4] == 0, "memory that may hold code was moved");
    }
    printf("big kB of %lu: heap %ld, worked in %ld, sparse %ld, against %ld, code %ld; rounds %llu, longest %llu us; "
           "new memory %llu times, longest %llu us, over 1 ms %llu; failures=%d\n",
           PIECES * PIECE / 1024, kb[0], kb[1], kb[2], kb[3], kb[4], (unsigned long long)rounds,
           (unsigned long long)longest_us, (unsigned long long)news, (unsigned long long)longest_new_us,
           (unsigned long long)new_over_1ms, failures);
    return failures != 0;
}
