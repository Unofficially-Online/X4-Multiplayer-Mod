/* Weapon fire: every weapon shot draws from its own keyed word, so a shot's time, spread and effects match.
 * X4's per-shot function (slot 998 of Weapon and Turret) draws the shot's time jitter, spread and effect
 * chances from the thread's random word. The gate takes both slot-998 entries: in an admitted frame and in
 * the load's last frame (tick 0) a shot runs on a word seeded from (tick, the weapon's portable key, shot
 * index, call ordinal); the caller's word is put back. On in every session: native_gate_weapon_fire_rng (needs native_gate_world_identities).
 * A joiner's guns make no shot until its admission. History: docs/native/history/weapon_fire.md */

#ifndef X4MP_RUST_WEAPON_FIRE /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   wfire_arm()                    Lua gate.weapon_fire_rng, UI thread, before the first step
 *   wfire_shot(weapon, ...)        called by X4 through slot 998; keyed on the simulation thread (wfire_session)
 *   wfire_check(), wfire_restore() core/gate.c: every gate tick (stop 132); the stop
 *   wfire_hold, wfire_held         session/join/join.h: set before a joiner's load, cleared at T+1
 *   wfire_status(out, capacity)    Lua gate.weapon_fire_rng_status: the WEAPON_FIRE_RNG row
 * The Linux gate defines WFIRE_OWN_PLATFORM: it shares the domain, the ordinals, the counters and the status;
 * the shot's signature, the slots, the pins and the swap are each platform's own.
 * The Lua methods are in determinism/physics/lua/weapon_fire_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_weapon_fire_rng   default on; needs native_gate_world_identities
 *   native_gate_join_hold_fire    on in every joinable session (tools/dev/native_gate_join_overlays.py)
 * Stop: WFIRE_STOP_REASON (132), an entry or pin changed, a full ordinal table, or an unwound shot. */

/* ---- Constants and state ---- */

#include "determinism/physics/weapon_fire/types.h"
static int wfire_installed, wfire_restored;
static unsigned wfire_swapped;
static uint64_t wfire_keyed, wfire_native, wfire_unmapped, wfire_tick = UINT64_MAX, wfire_frame_keyed,
                                                           wfire_table_full;
static volatile LONG64 wfire_failures;
static const char *wfire_stage = "idle";
static wfire_ordinal_t wfire_ordinals[WFIRE_ORDINALS];
/* The frame's first keyed shots (wfire_shot_t). */
static wfire_shot_t wfire_frame_shot[WFIRE_FRAME_SHOTS];
/* The join hold (native_gate_join_hold_fire, session/join/join.h): while set, a shot is not made, so a
 * joiner's loading frames fire nothing the session never had. WFIRE_NO_SHOT is X4's own answer for a shot
 * not made. The held shot still writes its time as the weapon's last shot time, else X4's fire loop never
 * ends. Windows only: the Linux weapon's field is not placed yet. */
static volatile LONG wfire_hold;
static volatile LONG64 wfire_held;

/* ---- Ordinals and the frame's shots ---- */

/* The weapon's call ordinal in this tick, from 1; 0 when the table is full. */
static uint64_t wfire_ordinal(uint64_t key) {
    unsigned h = (unsigned)lockstep_mix(key) & (WFIRE_ORDINALS - 1u);
    for (unsigned n = 0; n < 64; n++, h = (h + 1) & (WFIRE_ORDINALS - 1u)) {
        if (wfire_ordinals[h].tick != stats.issued || !wfire_ordinals[h].key) {
            wfire_ordinals[h].key = key;
            wfire_ordinals[h].tick = stats.issued;
            wfire_ordinals[h].count = 1;
            return 1;
        }
        if (wfire_ordinals[h].key == key) {
            return ++wfire_ordinals[h].count;
        }
    }
    ++wfire_table_full;
    return 0;
}
static void wfire_frame_note(uint64_t key, uint64_t shot) {
    ++wfire_keyed;
    ++wfire_frame_keyed;
    if (wfire_frame_keyed <= WFIRE_FRAME_SHOTS) {
        wfire_frame_shot[wfire_frame_keyed - 1].key = key;
        wfire_frame_shot[wfire_frame_keyed - 1].shot = shot;
    }
}

/* ---- The keyed shot ---- */

/* This shot is every client's: an admitted frame, or the frame that ends a load (boot phase 2, tick 0), in which a
 * gun that is ready at once shoots on all of them. */
static int wfire_session(void) {
    return stats.active && (boot_phase == 3 || (boot_phase == 2 && boot_mode && !stats.issued)) &&
           GetCurrentThreadId() == ui_thread;
}
#ifndef WFIRE_OWN_PLATFORM
/* One shot: the keyed scope around the original (testable with any original and word). */
static double wfire_run(wfire_fn original, uint64_t *rng, void *weapon, void *a2, void *a3, uint64_t shot,
                        uint64_t a5, uint64_t a6, uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10,
                        uint64_t a11, uint64_t a12) {
    if (wfire_tick != stats.issued) {
        wfire_tick = stats.issued;
        wfire_frame_keyed = 0;
    }
    uint64_t runtime = 0, key = 0;
    unsigned klass = WORLD_KEY_NONE;
    if (read_local((unsigned char *)weapon + 8, &runtime, 8) && runtime) {
        key = world_identity_key(runtime, &klass);
    }
    if (!key || !rng) {
        ++wfire_unmapped;
        return original(weapon, a2, a3, shot, a5, a6, a7, a8, a9, a10, a11, a12);
    }
    uint64_t ordinal = wfire_ordinal(key), saved = *rng;
    double result = 0;
    wfire_frame_note(key, shot);
    __try {
        *rng = lockstep_seed(WFIRE_DOMAIN, stats.issued, key, shot, ordinal, klass);
        result = original(weapon, a2, a3, shot, a5, a6, a7, a8, a9, a10, a11, a12);
    } __finally {
        DWORD error = GetLastError();
        *rng = saved;
        if (AbnormalTermination()) {
            InterlockedIncrement64(&wfire_failures);
        }
        SetLastError(error);
    }
    return result;
}
/* The hook in slot 998: held during a joiner's load, keyed on the simulation thread, else X4's own. */
static double wfire_shot(void *weapon, void *a2, void *a3, uint64_t shot, uint64_t a5, uint64_t a6,
                         uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11, uint64_t a12) {
    wfire_fn original = (wfire_fn)(void *)(X4P(WFIRE_FN));
    if (InterlockedCompareExchange(&wfire_hold, 0, 0)) {
        *(uint64_t *)((unsigned char *)weapon + WFIRE_LASTSHOT) = a5;
        InterlockedIncrement64(&wfire_held);
        return WFIRE_NO_SHOT;
    }
    if (!wfire_session()) {
        ++wfire_native;
        return original(weapon, a2, a3, shot, a5, a6, a7, a8, a9, a10, a11, a12);
    }
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    uint64_t *rng =
            tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
    return wfire_run(original, rng, weapon, a2, a3, shot, a5, a6, a7, a8, a9, a10, a11, a12);
}

/* ---- The vtable slots ---- */

/* One pointer compare-and-swap of a vtable entry. */
static int wfire_swap(unsigned i, void *expected, void *value) {
    unsigned char *p = X4P(wfire_entries[i]);
    DWORD old, ignored;
    if (!VirtualProtect(p, 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)p, value, expected);
    VirtualProtect(p, 8, old, &ignored);
    return actual == expected;
}
static int wfire_pins(void) {
    return hash_ok(X4P(WFIRE_FN), 0x110,
                   "3087d540223f57a242f3dc851cac03c5ce61ab5bf52d5d573b8236fdf3484848") &&
           hash_ok(X4P(0x818120), 0x80, "706cfd677a54317fd43fcb37f671702cf418c3842da1b2fa4a998bf12291df0b");
}
/* Before the first admitted frame, on the MoveWorker; needs the world identities. */
static int wfire_arm(void) {
    if (wfire_installed) {
        return stats.active != 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!world_identity_installed) {
        wfire_stage = "needs";
        return 0;
    }
    if (!wfire_pins()) {
        wfire_stage = "pins";
        return 0;
    }
    for (unsigned i = 0; i < WFIRE_ENTRIES; i++) {
        if (*(void **)(X4P(wfire_entries[i])) != (void *)(X4P(WFIRE_FN))) {
            wfire_stage = "entry";
            return 0;
        }
    }
    memset(wfire_ordinals, 0, sizeof(wfire_ordinals));
    wfire_keyed = wfire_native = wfire_unmapped = wfire_frame_keyed = wfire_table_full = 0;
    wfire_tick = UINT64_MAX;
    wfire_failures = 0;
    wfire_restored = 0;
    for (unsigned i = 0; i < WFIRE_ENTRIES; i++) {
        if (!wfire_swap(i, X4P(WFIRE_FN), (void *)wfire_shot)) {
            for (unsigned j = 0; j < i; j++) {
                wfire_swap(j, (void *)wfire_shot, X4P(WFIRE_FN));
            }
            wfire_swapped = 0;
            wfire_stage = "cas";
            return 0;
        }
        wfire_swapped |= 1u << i;
    }
    wfire_installed = 1;
    wfire_stage = "armed";
    return 1;
}
static int wfire_owned(void) {
    for (unsigned i = 0; i < WFIRE_ENTRIES; i++) {
        if ((wfire_swapped & (1u << i)) && *(void **)(X4P(wfire_entries[i])) != (void *)wfire_shot) {
            return 0;
        }
    }
    return 1;
}
/* Every gate tick on the main thread; any failure stops the gate with reason 132. */
static int wfire_check(void) {
    if (InterlockedCompareExchange64(&wfire_failures, 0, 0)) {
        return 0;
    }
    const char *why = !wfire_owned()     ? "entry_changed"
                      : !wfire_pins()    ? "block_changed"
                      : wfire_table_full ? "ordinal_table"
                                         : NULL;
    if (why) {
        wfire_stage = why;
        InterlockedIncrement64(&wfire_failures);
        return 0;
    }
    return 1;
}
static void wfire_restore(void) {
    if (!wfire_installed) {
        return;
    }
    for (unsigned i = 0; i < WFIRE_ENTRIES; i++) {
        if ((wfire_swapped & (1u << i)) && wfire_swap(i, (void *)wfire_shot, X4P(WFIRE_FN))) {
            wfire_swapped &= ~(1u << i);
        }
    }
    if (!wfire_swapped) {
        wfire_installed = 0;
        wfire_restored = 1;
    }
}
#endif

/* ---- Status ---- */

static int wfire_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "installed", wfire_installed);
    status_u64(&row, "frame", stats.issued);
    status_u64(&row, "keyed", wfire_tick == stats.issued ? wfire_frame_keyed : 0);
    status_u64(&row, "total_keyed", wfire_keyed);
    status_u64(&row, "native", wfire_native);
    status_u64(&row, "unmapped", wfire_unmapped);
    status_u64(&row, "table_full", wfire_table_full);
    status_int(&row, "restored", wfire_restored);
    status_text(&row, "stage", wfire_stage);
    status_i64(&row, "failures", wfire_failures);
    if (!status_fits(&row)) {
        return 0;
    }
    /* the frame's shots while the row fits, then how many more; all or the row is nothing */
    const uint64_t frame = wfire_tick == stats.issued ? wfire_frame_keyed : 0,
                   listed = frame < WFIRE_FRAME_SHOTS ? frame : WFIRE_FRAME_SHOTS;
    status_text(&row, "shots", listed ? "" : "-");
    for (uint64_t i = 0; status_fits(&row) && i < listed; i++) {
        if (i) {
            status_append_text(&row, ",");
        }
        status_append_hex64(&row, wfire_frame_shot[i].key);
        status_append_text(&row, "/");
        status_append_u64(&row, wfire_frame_shot[i].shot);
    }
    if (status_fits(&row) && frame > listed) {
        status_append_text(&row, ",+");
        status_append_u64(&row, frame - listed);
    }
    return status_end(&row);
}
#else
#include "determinism/physics/weapon_fire/rust.h"
#endif
