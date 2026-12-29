/* Script RNG MD checks: the three direct calls of X4's cue condition check get per-cue streams too.
 * Timed checks (MDScheduler_Update), a cue entering its waiting state and the listeners of a raised cue event
 * call MD::Cue_CheckConditions directly, outside the event handler the script RNG scopes. Each call goes
 * through a thunk, and its return address names the source.
 * Turn on: native_gate_md_timed_rng (on in every session; needs the script RNG's MD bit).
 * Limits: a call from any other return address runs unscoped and counts as a failure (stop 86).
 * History: docs/native/history/script_rng_md.md */

#ifndef X4MP_RUST_SCRIPT_RNG_MD /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Each call's rel32 is pointed at thunk MD_TIMED_THUNK by one 16-byte compare-and-swap over its aligned block.
 * The thunk jumps to script_rng_md_check, whose return address is the call's: it names the source.
 * The scope is the script RNG's cue scope (md/script_rng.h), with the same nesting rules. */

/* Entry points (callers in core/gate.c unless named).
 * The gate.* methods are in determinism/scripts/md/lua/script_rng_md_lua.h.
 *   md_timed_arm()                  gate.md_timed_rng: before the load, after the script RNG is armed
 *   md_timed_owned()                every gate tick (also determinism/creation/guidance_local.h)
 *   md_timed_restore()              at the stop: the three calls back
 *   md_timed_status(out, capacity)  the MD_TIMED_RNG status row
 *   script_rng_md_check(cue)        called by X4 through the thunk from the three rewritten calls */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_md_timed_rng   default on; needs native_gate_script_rng with the MD bit
 *   Stop 86 (core/gate.c): md_timed_failures (shared with the boot hold). */

/* ---- Call sites ---- */

#include "determinism/scripts/md/script_rng_md/types.h"
static int md_timed_armed, md_timed_restored, md_timed_installed[MD_TIMED_SITES];
#include "determinism/scripts/md/script_rng_md/c_kept_blocks.h"
static volatile LONG64 md_timed_calls[MD_TIMED_SITES], md_timed_foreign, md_timed_failures;

/* ---- The scoped check ---- */

/* Index of the site whose return address this is, MD_TIMED_SITES if none. */
static unsigned md_timed_site_of(uintptr_t back) {
    for (unsigned i = 0; i < MD_TIMED_SITES; i++) {
        if (back == (uintptr_t)(X4P(md_timed_site[i]) + 5)) {
            return i;
        }
    }
    return MD_TIMED_SITES;
}
static void md_timed_run(uintptr_t back, script_rng_event_fn original, uint64_t *rng, void *cue) {
    unsigned i = md_timed_site_of(back);
    if (i == MD_TIMED_SITES) {
        InterlockedIncrement64(&md_timed_foreign);
        InterlockedIncrement64(&md_timed_failures);
        original(cue, NULL, NULL, NULL);
        return;
    }
    InterlockedIncrement64(&md_timed_calls[i]);
    if (md_timed_source[i] == SR_TIMED && md_timed_held(cue)) {
        return; /* behind a load, its player does not sit yet: the next step */
    }
    if (md_timed_source[i] == SR_RAISE && md_timed_silent(cue)) {
        return; /* one client's own course: the missions' scripts do not hear of it */
    }
    script_rng_event_run(md_timed_source[i], original, rng, cue, NULL, NULL, NULL);
}
/* noinline: the return address is the native caller's (the thunk jumps). */
static __attribute__((noinline)) void script_rng_md_check(void *cue) {
    md_timed_run((uintptr_t)__builtin_return_address(0), (script_rng_event_fn)(X4P(MD_TIMED_CHECK)),
                 interrupt_rng(), cue);
}

/* ---- Patch ---- */

/* The Linux gate defines its own pins, swap and call rewrite (linux/gate_script_rng.h). */
#ifdef SCRIPT_RNG_OWN_PLATFORM
static int md_timed_pinned(void);
static int md_timed_swap(unsigned i, unsigned __int128 expected, unsigned __int128 value);
static int md_timed_prepare(unsigned i);
#else
/* The three callers and the callee, unpatched. */
static int md_timed_pinned(void) {
    return hash_ok(X4P(X4_RVA_MD_SCHEDULER_UPDATE), 394,
                   "1a73fd8bd775643c09f921a2b0e956b23ff8d934f524067466f34b93d3e2b8d1") &&
           hash_ok(X4P(X4_RVA_CUE_ENTER_WAITING), 710,
                   "99e01e788a0b995d5e99f85a0cbfd835e190fd3199e625636b9445f97a78d3f7") &&
           hash_ok(X4P(X4_RVA_CUE_RAISE_CUE_EVENT), 520,
                   "d0662b4ba856fe88f7f78f5a188c19a929606a772b12a940022f841c6f007e5b") &&
           hash_ok(X4P(MD_TIMED_CHECK), 712,
                   "5f9346c838fde113044bdca972ea8c18f13dadf33fb48dde50e69664ac5688d1");
}
#include "determinism/scripts/md/script_rng_md/c_kept.h"
#endif
static int md_timed_unswap(void) {
    int ok = 1;
    for (unsigned i = 0; i < MD_TIMED_SITES; i++) {
        if (md_timed_installed[i]) {
            if (md_timed_swap(i, md_timed_patched[i], md_timed_original[i])) {
                md_timed_installed[i] = 0;
            } else {
                ok = 0;
            }
        }
    }
    return ok;
}
static int md_timed_owned(void) {
    for (unsigned i = 0; i < MD_TIMED_SITES; i++) {
        if (md_timed_installed[i] && memcmp(X4P((md_timed_site[i] & ~15u)), &md_timed_patched[i], 16)) {
            return 0;
        }
    }
    return 1;
}
static unsigned md_timed_sites_installed(void) {
    unsigned n = 0;
    for (unsigned i = 0; i < MD_TIMED_SITES; i++) {
        n += md_timed_installed[i] != 0;
    }
    return n;
}

/* ---- Arm, restore, status ---- */

/* Armed once at boot, before load, after the script RNG (idempotent on a
 * loading-UI reload). Refuses without the script RNG MD bit, the thunk slot
 * or any pin; a partial install is rolled back. */
static int md_timed_arm(void) {
    if (md_timed_armed) {
        return stats.active && md_timed_sites_installed() == MD_TIMED_SITES;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!script_rng_armed || !(script_rng_mask & SCRIPT_RNG_MD) || !thunk || !md_timed_pinned() ||
        !thunk_slot_ready(MD_TIMED_THUNK)) {
        return 0;
    }
    for (unsigned i = 0; i < MD_TIMED_SITES; i++) {
        if (!md_timed_prepare(i)) {
            return 0;
        }
    }
    for (unsigned i = 0; i < MD_TIMED_SITES; i++) {
        if (!md_timed_swap(i, md_timed_original[i], md_timed_patched[i])) {
            md_timed_unswap();
            return 0;
        }
        md_timed_installed[i] = 1;
    }
    md_timed_armed = 1;
    return 1;
}
/* Scopes already pass through once the script RNG is inactive; this only
 * gives the three calls back. A foreign owner keeps the stats unrestored. */
static void md_timed_restore(void) {
    if (!md_timed_armed) {
        return;
    }
    md_timed_restored = md_timed_unswap();
}
static int md_timed_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_int(&row, "armed", md_timed_armed);
    status_uint(&row, "sites", md_timed_sites_installed());
    status_i64(&row, "timed_calls", md_timed_calls[0]);
    status_i64(&row, "wait_calls", md_timed_calls[1]);
    status_i64(&row, "raise_calls", md_timed_calls[2]);
    status_i64(&row, "foreign", md_timed_foreign);
    status_int(&row, "restored", md_timed_restored);
    status_i64(&row, "failures", md_timed_failures);
    return status_end(&row);
}
#else
#include "determinism/scripts/md/script_rng_md/rust.h"
#endif
