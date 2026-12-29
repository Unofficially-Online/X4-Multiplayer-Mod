/* ---- State ---- */

#define CPROT_PAGES 4096u /* pages held by writers at once (the coverage window keeps up to 2048 open) */
#define CPROT_KEPT 4u /* raised requests remembered */
/* Protections with the right to run, and with a right to write. */
#define CPROT_RUN (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)
#define CPROT_WRITE (PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)
/* The pages writers hold now, under cprot_lock. */
typedef struct {
    uintptr_t page;
    DWORD original; /* the protection the first writer found */
    unsigned writers; /* writers that hold it */
} cprot_page;
static cprot_page cprot_pages[CPROT_PAGES];
static unsigned cprot_count, cprot_max_writers;
/* The lock, an SRW lock made re-entrant by its owner's thread and a depth. */
static SRWLOCK cprot_lock = SRWLOCK_INIT;
static volatile DWORD cprot_owner;
static unsigned cprot_depth;
/* The status row's counters (interlocked); the first raised requests' pages and callers (under the lock). */
static volatile LONG64 cprot_calls, cprot_passed, cprot_opened, cprot_joined, cprot_left, cprot_closed,
        cprot_raised, cprot_untracked, cprot_failed;
static uintptr_t cprot_raised_page[CPROT_KEPT], cprot_raised_by[CPROT_KEPT];

/* The lock if it is free now: 1, cprot_leave() gives it back; 0: another thread has it. For whoever halts ONE other
 * thread for a look. Two threads that halt each other in the same moment both stand for good, so nobody halts a
 * thread without this lock: pmath_freeze and patch::freeze, which halt all the others, have it all the while. */
static __attribute__((unused)) int cprot_try_enter(void) {
    const DWORD self = GetCurrentThreadId();
    if (cprot_owner != self) {
        if (!TryAcquireSRWLockExclusive(&cprot_lock)) {
            return 0;
        }
        cprot_depth = 0;
        cprot_owner = self;
    }
    ++cprot_depth;
    return 1;
}

#ifndef X4MP_RUST_CODE_PROTECT
#include "x4/code_protect/c_kept_lock.h"
#ifdef X4_RUST_BRIDGE
#include "x4/code_protect/c_kept_windows.h"
#endif
#endif
