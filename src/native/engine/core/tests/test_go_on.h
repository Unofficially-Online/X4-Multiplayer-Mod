/* A failed check does not end the test program: it is printed as the C runtime prints it and the program goes on, so that
 * one run names every check that fails. A later one may follow from the first: read them from the top. A check that fails
 * again is printed once; one that fails TEST_FAILED_REPEATS times is a loop that waits for what it promised, and the
 * program ends there. So it does after TEST_FAILURES_SHOWN different ones, or TEST_FAILED_MS after the first. The exit
 * code is 3 once a check failed. */
#ifndef X4MP_TEST_GO_ON_H
#define X4MP_TEST_GO_ON_H
#define TEST_FAILURES_SHOWN 60
#define TEST_FAILED_REPEATS 10000u
#define TEST_FAILED_MS 120000u
static volatile LONG test_failures; /* the different checks that failed */
static struct {
    const char *file;
    unsigned line, times;
} test_failed_at[TEST_FAILURES_SHOWN];
static SRWLOCK test_failed_lock = SRWLOCK_INIT;
static int test_failed_exit(void) {
    return test_failures ? 3 : 0;
}
static void test_failed_stop(const char *why) {
    fprintf(stderr, "TEST FAILURE: %ld failed checks, the program stops here: %s\n", (long)test_failures, why);
    TerminateProcess(GetCurrentProcess(), 3);
}
static DWORD WINAPI test_failed_end(void *unused) {
    (void)unused;
    Sleep(TEST_FAILED_MS);
    test_failed_stop("the time after the first one is up");
    return 0;
}
static __attribute__((noinline)) void test_check_failed(const char *what, const char *file, unsigned line) {
    AcquireSRWLockExclusive(&test_failed_lock);
    const LONG n = test_failures;
    LONG i = 0;
    while (i < n && !(test_failed_at[i].line == line && !strcmp(test_failed_at[i].file, file))) {
        ++i;
    }
    if (i < n) {
        if (++test_failed_at[i].times == TEST_FAILED_REPEATS) {
            test_failed_stop("the last one fails for ever");
        }
        ReleaseSRWLockExclusive(&test_failed_lock);
        return;
    }
    test_failed_at[n].file = file;
    test_failed_at[n].line = line;
    test_failed_at[n].times = 1;
    test_failures = n + 1;
    fprintf(stderr, "Assertion failed: %s, file %s, line %u\n", what, file, line);
    if (!n) {
        HANDLE end = CreateThread(NULL, 0, test_failed_end, NULL, 0, NULL);
        if (end) {
            CloseHandle(end);
        }
    }
    if (n + 1 == TEST_FAILURES_SHOWN) {
        test_failed_stop("more are not listed");
    }
    ReleaseSRWLockExclusive(&test_failed_lock);
}
#define _assert test_check_failed /* what the runtime's assert calls (assert.h) */
#endif
