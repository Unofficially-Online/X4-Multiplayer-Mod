/* Join part: X4's save call, the thread's clock block, the deflate level.
 * Included by session/join/join.h only. In Rust (src/native/rust/engine, levels_set.rs): join_tls_block,
 * the deflate level's site, write, begin and end, and the state below them. Kept C: X4's save call (its
 * MSVC strings) and the save with the worker's thread block (__try / __finally around X4's call: no Rust
 * frame while X4 saves). */

/* ---- X4's save call ---- */

/* A player joins, and company vision's tables are filled from X4's radars alone on every PC, behind the save's
 * step on those that play and before the first step on the one that joins (Rust: vision_even.rs). */
#ifdef X4_RUST_BRIDGE
extern void x4vis_join_even(uint64_t tick);
extern int32_t x4vis_join_text(char *out, uint32_t room);
#else
static __attribute__((unused)) void x4vis_join_even(uint64_t tick) {
    (void)tick;
}
static __attribute__((unused)) int32_t x4vis_join_text(char *out, uint32_t room) {
    (void)out;
    (void)room;
    return 0;
}
#endif
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
extern void x4netm_look(void); /* rust determinism/attention/network_mend: a traffic network's address, one too low */
extern void x4nones_told(uint64_t numbers, uint32_t call); /* rust determinism/attention/none_saved: whose */
extern void x4lost_lift(void); /* rust players/slots/ship_lost: our floor under the players' hulls stays out of a save */
extern void x4sown_last_save_comes(void); /* rust perf/sector_owner/last_save: who has no script yet begins */
/* rust session/save_question: a question on this PC's monitor alone has no say in a save */
extern int x4saveq_hold(void);
extern void x4saveq_back(int shown);
#else
static int x4saveq_hold(void) {
    return 0;
}
static void x4saveq_back(int shown) {
    (void)shown;
}
#endif

typedef struct {
    union {
        char buf[16];
        char *ptr;
    } u;
    uint64_t size, cap;
} join_msvc_string;
static void join_string(join_msvc_string *s, char *storage, const char *text) {
    size_t n = strlen(text);
    memset(s, 0, sizeof(*s));
    if (n < 16) {
        memcpy(s->u.buf, text, n + 1);
        s->cap = 15;
    } else {
        memcpy(storage, text, n + 1);
        s->u.ptr = storage;
        s->cap = n;
    }
    s->size = n;
}
typedef unsigned char (*join_save_fn)(void *game, const join_msvc_string *file, const join_msvc_string *name,
                                      char online);
typedef int (*join_possible_fn)(void *game, char online);
/* X4's GameClass::Save; tests replace the call. */
static unsigned char join_save_native(const char *file, const char *name) {
    char store_file[64], store_name[64];
    join_msvc_string f, n;
    join_string(&f, store_file, file);
    join_string(&n, store_name, name);
    return ((join_save_fn)(X4P(JOIN_SAVE)))(X4P(JOIN_SAVE_GAME), &f, &n, 0);
}
static unsigned char (*join_save_call)(const char *, const char *) = join_save_native;

/* X4's 'may I save?' as every PC answers it: 1 yes, else X4's reason. */
static unsigned join_save_possible(void) {
    const int shown = x4saveq_hold();
    const int possible = ((join_possible_fn)(X4P(JOIN_SAVE_POSSIBLE)))(X4P(JOIN_SAVE_GAME), 0);
    x4saveq_back(shown);
    return (unsigned)possible;
}

#ifndef X4MP_RUST_JOIN /* the part's C; Rust: src/native/rust/engine */
/* This thread's block of X4's thread-local data, where the thread clock and the RNG word live. */

static unsigned char *join_tls_block(void) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return slots ? (unsigned char *)slots[0] : NULL;
}
#endif /* X4MP_RUST_JOIN */

/* ---- The deflate level of one save call ---- */

/* X4's deflate level for one save call: native_gate_save_level for the periodic, milestone and player saves
 * (session/periodic_save.h), native_gate_join_save_level for the join save. deflateInit2_'s choice of the
 * default level is rewritten for the call and put back right after it; the file is a standard .xml.gz either
 * way. Bytes that are not the expected ones: X4's own level. */
#define PSAVE_LEVEL_AT 0x12d52b6u
static const unsigned char psave_level_form[11] = {0x83, 0xfa, 0xff, 0xbe, 0x06, 0x00,
                                                   0x00, 0x00, 0x0f, 0x45, 0xf2}; /* the tests' copy too */
#ifndef X4MP_RUST_JOIN /* the part's C; Rust: src/native/rust/engine */
static unsigned char *psave_level_test; /* tests: their own 11 bytes, written without VirtualProtect */
static unsigned char *psave_level_site(void) {
    if (psave_level_test) {
        return memcmp(psave_level_test, psave_level_form, 11) ? NULL : psave_level_test;
    }
    if (!image) {
        return NULL;
    }
    unsigned char *const at = (unsigned char *)X4P(PSAVE_LEVEL_AT);
    return memcmp(at, psave_level_form, 11) ? NULL : at;
}
static int psave_level_write(unsigned char *at, const unsigned char *bytes) {
    DWORD old;
    if (at != psave_level_test && !VirtualProtect(at, 11, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    memcpy(at, bytes, 11);
    if (at != psave_level_test) {
        VirtualProtect(at, 11, old, &old);
        FlushInstructionCache(GetCurrentProcess(), at, 11);
    }
    return 1;
}
/* Level 1-9 for the next save call: the written site (give it to save_level_end after the call), or NULL: no
 * level (0), or the bytes are not the expected ones or could not be written (counted in *missing). */
static unsigned char *save_level_begin(int level, unsigned *saves, unsigned *missing) {
    if (level < 1 || level > 9) {
        return NULL;
    }
    unsigned char *const site = psave_level_site();
    const unsigned char mine[11] = {0xbe, (unsigned char)level, 0, 0, 0, 0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00};
    if (!site || !psave_level_write(site, mine)) {
        ++*missing;
        return NULL;
    }
    ++*saves;
    return site;
}
static void save_level_end(unsigned char *site) {
    if (site) {
        psave_level_write(site, psave_level_form);
    }
}
/* The join save's level (gate.join_save_level; 0: X4's own) and its counts. */
static int join_save_level;
static unsigned join_level_saves, join_level_missing;
#endif /* X4MP_RUST_JOIN */
/* What a world needs before X4 writes it: our floors off the hulls, the traffic networks' addresses right. */
static void join_save_look(void) {
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
    x4lost_lift();
    x4netm_look();
    x4sown_last_save_comes();
#endif
}
/* The same for a save X4 makes by itself once the session ended (SaveGame: X4 writes it some frames later). The
 * hook at the formatter stays from then on; it writes a number that is none as 0 and every other one as X4 does.
 * Before the next session in this X4 loads its own copy of the library, gate.unhook puts X4's code back
 * (session/image_restore.h). Returns the calls guarded. */
static unsigned join_save_ready(void) {
    if (!image || !thunk) {
        return 0;
    }
    join_save_look();
    x4saveq_hold(); /* for good: X4 asks once more when it writes, some frames later */
    return join_fmt_install() ? (unsigned)(JOIN_FMT_SITES + JOIN_FMTF_SITES) - join_fmt_open(1) : 0;
}
static void join_scripts_last(uintptr_t worker); /* cues.h: the scripts X4's save would run, as the step's thread */
#if defined(_WIN32) && !defined(JOIN_OWN_PLATFORM)
#include "x4/save_lanes/crc_join.h"
#include "x4/save_lanes/text_cut.h"
#include "x4/save_lanes/line.h"
#include "x4/save_lanes/sector.h"
#include "x4/save_lanes/writer_job.h"
#include "x4/save_lanes/known.h"
#include "x4/save_lanes/save.h"
#else
static unsigned char svl_save(const char *file, const char *name, int notes, int swapped) {
    (void)notes;
    (void)swapped;
    return join_save_call(file, name);
}
#endif
/* X4's save with the MoveWorker's clock, view and RNG word copied onto this thread; 1 saved. */
static int join_save_with_tls(const char *file, const char *name, uintptr_t worker_tls) {
    join_scripts_last(worker_tls);
    unsigned char *mine = join_tls_block(), *worker = (unsigned char *)worker_tls, saved_time[8],
                  saved_view[4], saved_rng[8];
    int swap = mine && worker && mine != worker;
    if (swap) {
        memcpy(saved_time, mine + 0x300, 8);
        memcpy(saved_view, mine + 0x314, 4);
        memcpy(saved_rng, mine + 0x318, 8);
        memcpy(mine + 0x300, worker + 0x300, 8);
        memcpy(mine + 0x314, worker + 0x314, 4);
        memcpy(mine + 0x318, worker + 0x318, 8);
    }
    join_save_look();
    unsigned char ok = 0;
    /* the hook stands at every save of ours: it also keeps a number that is none out of X4's formatter */
    const int hooked = join_save_call == join_save_native && join_fmt_install();
    const unsigned open = join_save_call == join_save_native ? join_fmt_open(hooked) : 0;
    const LONG64 nones = join_fmt_none;
    if (hooked && join_precise_on) {
        join_fmt_thread = GetCurrentThreadId();
    }
    const int sref = join_save_call == join_save_native &&
                     join_sref_save_begin(); /* the <ref> writers' values noted (SREF) */
    /* X4's Player::Save (0x6fedee) writes <flightcontrols enabled="0"/> for slot 1 from the
     * process-global controls-enabled byte (0x2f4b7e0). On a slot 2..N saver, K1 holds that byte
     * for its own seat, which omits enabled="0" when slot 1 walks and leaks +1 onto PFOOT_COUNTER
     * at Player::Load (0x6fbb03) on every client. Present slot 1's canonical state during the save. */
    volatile unsigned char *const controls_enabled =
            pfoot_armed && pnat_base ? (volatile unsigned char *)X4B(pnat_base, PFOOT_CONTROLS_ENABLED)
                                     : NULL;
    const unsigned char saved_controls_enabled = controls_enabled ? *controls_enabled : 0;
    if (controls_enabled) {
        *controls_enabled = (unsigned char)(pfoot_state != PFOOT_WALKING);
    }
    const int shown = x4saveq_hold(); /* X4's Save asks 'may I save?' again before it writes */
    __try {
        ok = join_save_call == join_save_native ? svl_save(file, name, sref, swap)
                                                : join_save_call(file, name);
    } __finally {
        x4saveq_back(shown);
        if (controls_enabled) {
            *controls_enabled = saved_controls_enabled;
        }
        if (swap) {
            memcpy(mine + 0x300, saved_time, 8);
            memcpy(mine + 0x314, saved_view, 4);
            memcpy(mine + 0x318, saved_rng, 8);
        }
        if (hooked) {
            join_fmt_thread = 0;
            join_fmt_leave();
        }
        if (sref) {
            join_sref_save_end(ok != 0);
        }
        pstk_hold_ms = GetTickCount64(); /* a save holds the step on purpose: no stall mark */
    }
    join_fmt_tell(open);
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
    if (join_fmt_none != nones) {
        x4nones_told((uint64_t)(join_fmt_none - nones), (uint32_t)join_fmt_none_call);
    }
#else
    (void)nones;
#endif
    return ok != 0;
}
static int join_save_with_worker_tls(const char *file, const char *name) {
    return join_save_with_tls(file, name, join_cap.mw_tls);
}
/* The join save at its level: the capture's call. */
static int join_save_leveled(const char *file, const char *name) {
    unsigned char *const site = save_level_begin(join_save_level, &join_level_saves, &join_level_missing);
    const int saved = join_save_with_worker_tls(file, name);
    save_level_end(site);
    return saved;
}
