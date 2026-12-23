/* Linux Jolt job-barrier yield fix (100% simulation-identical).
 *
 * X4's Linux Jolt job-system wait loop (XPhys::XJobSystem::WaitForJobs, 611726: 0xeed5f0,
 * segment delta +192 on 634655 via LX()) calls usleep(0) at 0xeed782 when waiting for a
 * JobThread to finish a physics job:
 *   0xeed780: 31 ff              xor  %edi, %edi
 *   0xeed782: e8 <rel32>         call usleep@plt (0x6582e0)
 *   0xeed787: e9 74 fe ff ff     jmp  0xeed600
 *
 * On Windows, Sleep(0) yields (~1 us). On Linux (glibc + hrtimer_nanosleep + 50 us default
 * timer_slack_ns inside KVM), usleep(0) enters clock_nanosleep(0) and sleeps Movement worker
 * for ~60-100 us on EVERY iteration (~76 calls/tick = ~5-7 ms/tick of pure dead sleep!).
 *
 * This module redirects 0xeed782 to a near-page stub calling lx_jolt_yield(), which performs
 * a short pause spin (32x PAUSE) followed by sched_yield() with zero hrtimer_nanosleep, and
 * lowers Movement worker's timer slack to 1 ns (PR_SET_TIMERSLACK) so short sleeps never
 * inflate by 50 us. Opt out via X4MP_LINUX_JOLT_YIELD=0. Restored cleanly on finish(). */
#ifndef X4MP_LINUX_GATE_JOLT_YIELD_H
#define X4MP_LINUX_GATE_JOLT_YIELD_H

#include <sys/prctl.h>

#define LX_JOLT_YIELD_XOR_VA    0xeed780u
#define LX_JOLT_YIELD_CALL_VA   0xeed782u
#define LX_JOLT_YIELD_JMP_VA    0xeed787u
#define LX_JOLT_USLEEP_PLT_VA   0x6582e0u

static const unsigned char lx_jolt_yield_jmp_pin[5] = {0xe9, 0x74, 0xfe, 0xff, 0xff};

static unsigned char *lx_jolt_yield_page;
static unsigned char lx_jolt_yield_orig[5];
static unsigned char lx_jolt_yield_patch[5];
static volatile LONG lx_jolt_yield_installed;
static int lx_jolt_yield_checked;
static int lx_jolt_yield_slack_set;
static volatile uint64_t lx_jolt_yield_calls;

static int lx_jolt_yield_enabled(void) {
    const char *env = getenv("X4MP_LINUX_JOLT_YIELD");
    if (!env || !env[0]) {
        return 1;
    }
    return !(env[0] == '0' && env[1] == '\0') && strcmp(env, "off") != 0 && strcmp(env, "false") != 0;
}

static int lx_jolt_yield_fn(unsigned int usec) {
    (void)usec;
    uint64_t n = __atomic_add_fetch(&lx_jolt_yield_calls, 1, __ATOMIC_RELAXED);
    for (unsigned i = 0; i < 64u; i++) {
        YieldProcessor();
    }
    if ((n & 3u) == 0u) {
        sched_yield();
    }
    return 0;
}

static void lx_jolt_yield_lower_slack(void) {
    if (!lx_jolt_yield_slack_set) {
        lx_jolt_yield_slack_set = 1;
#ifdef PR_SET_TIMERSLACK
        (void)prctl(PR_SET_TIMERSLACK, 1ul, 0ul, 0ul, 0ul);
#endif
    }
}

static void lx_jolt_yield_ensure(void) {
    if (lx_jolt_yield_checked) {
        return;
    }
    lx_jolt_yield_checked = 1;
    if (!lx_jolt_yield_enabled()) {
        return;
    }
    unsigned char *xor_at = (unsigned char *)LX(LX_JOLT_YIELD_XOR_VA);
    unsigned char *call_at = (unsigned char *)LX(LX_JOLT_YIELD_CALL_VA);
    unsigned char *jmp_at = (unsigned char *)LX(LX_JOLT_YIELD_JMP_VA);
    unsigned char *usleep_plt = (unsigned char *)LX(LX_JOLT_USLEEP_PLT_VA);
    if (!xor_at || !call_at || !jmp_at || !usleep_plt) {
        return;
    }
    /* Verify: 31 ff (xor %edi,%edi) ; e8 <rel32 -> usleep@plt> ; e9 74 fe ff ff (jmp 0xeed600). */
    if (xor_at[0] != 0x31 || xor_at[1] != 0xff || call_at[0] != 0xe8 ||
        memcmp(jmp_at, lx_jolt_yield_jmp_pin, sizeof(lx_jolt_yield_jmp_pin)) != 0) {
        return;
    }
    int32_t orig_rel = 0;
    memcpy(&orig_rel, call_at + 1, 4);
    if ((uintptr_t)(call_at + 5) + (intptr_t)orig_rel != (uintptr_t)usleep_plt) {
        return;
    }
    if (!lx_jolt_yield_page) {
        lx_jolt_yield_page = gate_near_page(call_at);
        if (!lx_jolt_yield_page) {
            return;
        }
        /* Stub: ff 25 00 00 00 00 <abs64 lx_jolt_yield_fn> (14 bytes). */
        memset(lx_jolt_yield_page, 0xcc, GATE_PAGE);
        lx_jolt_yield_page[0] = 0xff;
        lx_jolt_yield_page[1] = 0x25;
        memset(lx_jolt_yield_page + 2, 0, 4);
        void *target = (void *)lx_jolt_yield_fn;
        memcpy(lx_jolt_yield_page + 6, &target, 8);
        if (mprotect(lx_jolt_yield_page, GATE_PAGE, PROT_READ | PROT_EXEC) != 0) {
            munmap(lx_jolt_yield_page, GATE_PAGE);
            lx_jolt_yield_page = NULL;
            return;
        }
    }
    intptr_t dist = (intptr_t)lx_jolt_yield_page - (intptr_t)(call_at + 5);
    if (dist < INT32_MIN || dist > INT32_MAX) {
        return;
    }
    memcpy(lx_jolt_yield_orig, call_at, 5);
    lx_jolt_yield_patch[0] = 0xe8;
    int32_t new_rel = (int32_t)dist;
    memcpy(lx_jolt_yield_patch + 1, &new_rel, 4);
    if (lx_park_write_site(LX_JOLT_YIELD_CALL_VA, lx_jolt_yield_orig, lx_jolt_yield_patch, 5)) {
        __atomic_store_n(&lx_jolt_yield_installed, 1, __ATOMIC_SEQ_CST);
    }
}

static int lx_jolt_yield_restore(void) {
    int ok = 1;
    if (__atomic_load_n(&lx_jolt_yield_installed, __ATOMIC_SEQ_CST) != 0) {
        if (lx_park_write_site(LX_JOLT_YIELD_CALL_VA, lx_jolt_yield_patch, lx_jolt_yield_orig, 5)) {
            __atomic_store_n(&lx_jolt_yield_installed, 0, __ATOMIC_SEQ_CST);
        } else {
            ok = 0;
        }
    }
    lx_jolt_yield_checked = 0;
    return ok;
}

#endif
