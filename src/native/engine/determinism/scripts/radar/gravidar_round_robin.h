/* Gravidar round-robin (ai_schedule): the radar visits the same sectors in each pass on every PC.
 * X4's radar pass scans a tenth of its sectors per pass from a cursor, over a list in memory-address order,
 * and runs a load pass at once: two PCs scanned different sectors, so different scripts woke on has_scanned.
 * Here the cursor is zeroed and followed, the load pass is held to the first gated step, and each pass sees
 * the list in saved-sector-ID order. Turn on: native_gate_ai_schedule (mask 1), _gravidar_load_pass (2),
 * _gravidar_sector_order (4): all on in every session. Limits: failures stop the gate (84).
 * History: docs/native/history/gravidar_round_robin.md */

#ifndef X4MP_RUST_GRAVIDAR_ROUND_ROBIN /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The radar thread keeps its cursor in a stack local of its loop. We find that slot once by Run's frame on
 * the Gravidar thread's stack and re-check the frame before every access; only an idle worker is touched.
 * Mask 1 zeroes the idle cursor before the load pass and checks the native advance before each gated publish.
 * Mask 2 marks the idle, still disabled worker busy, so the first pass is the first gated frame's. Mask 4
 * permutes the sector list into saved-ID order while the kicked pass waits, and puts it back after the pass.
 * No code byte is patched. The Linux gate includes this file with AI_SCHED_OWN_PLATFORM. */

/* Entry points (callers in core/gate.c unless named).
 * The gate.* methods are in determinism/scripts/radar/lua/gravidar_round_robin_lua.h.
 *   ai_sched_arm(mask)          gate.ai_schedule, before load (UI thread)
 *   ai_sched_boot(phase)        main thread, boot phases 0-2 before FrameTick: zero the idle cursor, hold
 *   ai_sched_release()          main thread, phase 3 entry, before the Gravidar boot drain: ready byte back
 *   ai_sched_admit()            main thread, phase 3 entry after the drain: the cursor checked
 *   ai_sched_frame()            MoveWorker, every gated frame, before the publish: the cursor checked
 *   ai_sched_publish(w, reset)  MoveWorker, in place of X4's publish: with mask 4 the list permuted
 *   ai_sched_settle()           MoveWorker, after the Gravidar pass joined: the address order back
 *   ai_sched_restore()          at the stop
 *   ai_sched_status(out, size)  the AI_SCHEDULE status row; ai_sched_fallbacks(...) its fallback keys
 *   ai_sched_step, _advance     the cursor model: also radar/gravidar_players.h and session/join/join_world.h
 *   ai_sched_turn, _divisor     set by radar/gravidar_turn.h: the divisor of the next pass */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_ai_schedule                default on: mask 1, the cursor
 *   native_gate_gravidar_load_pass         default on: mask 2, the load pass held
 *   native_gate_gravidar_sector_order      default on: mask 4, the sectors in saved-ID order
 * Stop reason: 84 (core/gate.c), after any failure. */

#include "determinism/scripts/radar/gravidar_round_robin/types.h"
#include "determinism/scripts/radar/gravidar_round_robin/c_shared.h"

static uint64_t ai_sched_step(uint64_t count) {
    uint64_t n = count / ai_sched_divisor;
    return n ? n : 1;
}
static uint64_t ai_sched_advance(uint64_t cursor, uint64_t count) {
    for (uint64_t i = ai_sched_step(count); i; i--) {
        cursor = cursor + 1 < count ? cursor + 1 : 0;
    }
    return cursor;
}

/* ---- Finding the radar thread's cursor ---- */

/* The Linux gate has its own thread access. */
#ifdef AI_SCHED_OWN_PLATFORM
static int ai_sched_frame_ok(void);
static int ai_sched_bind(void);
#else
/* One trampoline->Run frame in a stack window: [E]=return, [E+8]=worker. */
static int ai_sched_scan(const uint64_t *words, size_t count, uintptr_t low, uintptr_t limit, uint64_t ret,
                         uint64_t worker, uintptr_t *entry) {
    unsigned matches = 0;
    uintptr_t found = 0;
    for (size_t i = 0; i + 1 < count; i++) {
        if (words[i] == ret && words[i + 1] == worker) {
            found = low + i * 8;
            ++matches;
        }
    }
    if (matches != 1 || found < limit + AI_SCHED_CURSOR || found - AI_SCHED_CURSOR < limit) {
        return 0;
    }
    *entry = found;
    return 1;
}
#include "determinism/scripts/radar/gravidar_round_robin/c_kept_thread.h"
static int ai_sched_frame_ok(void) {
    uint64_t frame[2];
    return ai_sched_entry && read_local((void *)ai_sched_entry, frame, sizeof(frame)) &&
           frame[0] == (uint64_t)(uintptr_t)(X4P(AI_SCHED_RETURN)) &&
           frame[1] == (uint64_t)(uintptr_t)ai_sched_worker;
}
/* The worker must be the one bound first; the frame is found once and then
 * re-checked, so a recreated thread or worker fails closed. */
static int ai_sched_bind(void) {
    unsigned char *worker = *(unsigned char **)(X4P(AI_SCHED_WORKER));
    void *vtable = NULL;
    if (!worker || !read_local(worker, &vtable, 8) || vtable != X4P(AI_SCHED_VTABLE)) {
        ai_sched_stage = "worker";
        return 0;
    }
    if (ai_sched_worker) {
        if (worker != ai_sched_worker || !ai_sched_frame_ok()) {
            ai_sched_stage = "frame_moved";
            return 0;
        }
        return 1;
    }
    unsigned char *teb = ai_sched_find_teb();
    uintptr_t base = 0, limit = 0, entry = 0;
    if (!teb || !read_local(teb + 8, &base, 8) || !read_local(teb + 16, &limit, 8) || !base ||
        base <= limit || (base & 7) || (limit & 7)) {
        ai_sched_stage = "thread";
        return 0;
    }
    uintptr_t low = base - limit > AI_SCHED_WINDOW ? base - AI_SCHED_WINDOW : limit;
    if (!read_local((void *)low, ai_sched_window, base - low) ||
        !ai_sched_scan(ai_sched_window, (base - low) / 8, low, limit,
                       (uint64_t)(uintptr_t)(X4P(AI_SCHED_RETURN)), (uint64_t)(uintptr_t)worker, &entry)) {
        ai_sched_stage = "frame";
        return 0;
    }
    ai_sched_worker = worker;
    ai_sched_entry = entry;
    ai_sched_slot = (volatile uint64_t *)(entry - AI_SCHED_CURSOR);
    ++ai_sched_binds;
    if (!ai_sched_frame_ok()) {
        ai_sched_stage = "frame";
        return 0;
    }
    return 1;
}
#endif

/* ---- Reading the worker ---- */

static int ai_sched_list(unsigned char *w, uint64_t *count) {
    uintptr_t bounds[2];
    if (!read_local(w + AI_SCHED_W_LIST, bounds, sizeof(bounds)) || bounds[1] < bounds[0] ||
        ((bounds[1] - bounds[0]) & 31) || (!bounds[0] && bounds[1]) ||
        (bounds[1] - bounds[0]) / 32 > AI_SCHED_ENTRIES) {
        return 0;
    }
    *count = (bounds[1] - bounds[0]) / 32;
    *count = *count > ai_sched_left ? *count - ai_sched_left : 0; /* the round has no place for these */
    return 1;
}
/* Under the worker's ready lock: 1 idle (values read, optional zeroing done
 * while the slot cannot be in use), 0 busy, -1 unreadable. */
enum {
    AI_SCHED_READ = 0,
    AI_SCHED_ZERO = 1,
    AI_SCHED_ZERO_DISABLED = 2
};
static int ai_sched_peek(int mode, uint64_t *cursor, uint64_t *count, uint32_t *enabled, uint64_t *prior) {
    unsigned char *w = ai_sched_worker;
    int result = 0;
    *prior = 0;
    EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    if (*(volatile unsigned char *)(w + AI_SCHED_W_READY) == 1) {
        result = -1;
        if (ai_sched_frame_ok() && read_local((const void *)ai_sched_slot, cursor, 8) &&
            ai_sched_list(w, count) && read_local(w + 0x44, enabled, 4) && *cursor <= AI_SCHED_ENTRIES) {
            result = 1;
            if (*cursor && (mode == AI_SCHED_ZERO || (mode == AI_SCHED_ZERO_DISABLED && !*enabled))) {
                *prior = *cursor;
                *ai_sched_slot = 0;
                *cursor = 0;
            }
        }
    }
    LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    return result;
}
static uint64_t ai_sched_fnv(uint64_t hash, uint64_t value) {
    for (unsigned i = 0; i < 8; i++) {
        hash ^= (unsigned char)(value >> (i * 8));
        hash *= 0x100000001b3ULL;
    }
    return hash;
}
/* Hold (mask 2): an idle, still disabled worker is marked busy, under the ready lock, together with a zero
 * cursor. 1 held, 2 enabled (cannot hold), 0 busy, -1 unreadable. */
static int ai_sched_try_hold(uint64_t *prior) {
    unsigned char *w = ai_sched_worker;
    int result = 0;
    uint64_t cursor = 0, count = 0;
    uint32_t enabled = 0;
    *prior = 0;
    EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    if (*(volatile unsigned char *)(w + AI_SCHED_W_READY) == 1) {
        result = -1;
        if (ai_sched_frame_ok() && read_local((const void *)ai_sched_slot, &cursor, 8) &&
            ai_sched_list(w, &count) && read_local(w + 0x44, &enabled, 4) && cursor <= AI_SCHED_ENTRIES) {
            result = enabled ? 2 : 1;
            if (result == 1) {
                if (cursor) {
                    *prior = cursor;
                    *ai_sched_slot = 0;
                }
                *(volatile unsigned char *)(w + AI_SCHED_W_READY) = 0;
            }
        }
    }
    LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    return result;
}

/* ---- Boot, release, admission ---- */

/* Main thread, boot phases 0-2, before FrameTick. */
static int ai_sched_boot(int phase) {
    if (!ai_sched_armed || ai_sched_latched || ai_sched_admitted || ai_sched_held) {
        return 1;
    }
    uint64_t cursor = 0, count = 0, prior = 0;
    uint32_t enabled = 0;
    if (!ai_sched_bind()) {
        return 0;
    }
    ++ai_sched_boot_checks;
    if (phase && (ai_sched_mask & AI_SCHED_HOLD)) {
        int held = ai_sched_try_hold(&prior);
        if (held < 0) {
            ai_sched_stage = "hold_read";
            return 0;
        }
        if (!held) {
            ++ai_sched_boot_busy;
            return 1;
        }
        if (held == 1) {
            if (prior) {
                ai_sched_boot_prior = prior;
                ++ai_sched_boot_writes;
            }
            ai_sched_held = 1;
            ai_sched_zeroed = 1;
            ai_sched_hold_phase = (uint64_t)phase;
            ai_sched_stage = "boot_hold";
            return 1;
        }
        ++ai_sched_hold_enabled; /* a world is already enabled: fall through, release refuses */
    }
    int mode = !phase ? AI_SCHED_ZERO_DISABLED : ai_sched_zeroed ? AI_SCHED_READ : AI_SCHED_ZERO;
    int state = ai_sched_peek(mode, &cursor, &count, &enabled, &prior);
    if (state < 0) {
        ai_sched_stage = "boot_read";
        return 0;
    }
    if (!state) {
        ++ai_sched_boot_busy;
        return 1;
    }
    if (prior) {
        ai_sched_boot_prior = prior;
        ++ai_sched_boot_writes;
    }
    if (!phase) {
        ai_sched_zeroed = !enabled;
        ai_sched_stage = enabled ? "boot_menu" : "boot_zero";
        return 1;
    }
    if (ai_sched_zeroed && cursor) {
        ai_sched_latched = 1;
        ai_sched_boot_cursor = cursor;
        ai_sched_boot_count = count;
        ai_sched_stage = "boot_pass";
        return 1;
    }
    /* Zero now, or still zero: no pass yet (or a list of one entry). */
    ai_sched_zeroed = 1;
    ai_sched_stage = "boot_zero";
    return 1;
}
/* Main thread, phase 3 entry, before the Gravidar boot drain: give the worker its ready byte back. Init must
 * have enabled it, and no pass may have run (the cursor is still the zero written with the hold). */
static int ai_sched_release(void) {
    if (!ai_sched_armed || !(ai_sched_mask & AI_SCHED_HOLD)) {
        return 1;
    }
    if (!ai_sched_held) {
        ai_sched_stage = ai_sched_hold_enabled ? "hold_enabled" : "hold_missed";
        return 0;
    }
    if (!ai_sched_bind()) {
        return 0;
    }
    unsigned char *w = ai_sched_worker;
    uint64_t cursor = 1;
    uint32_t enabled = 0;
    int ok = 0;
    EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    if (*(volatile unsigned char *)(w + AI_SCHED_W_READY) == 0) {
        ok = read_local((const void *)ai_sched_slot, &cursor, 8) && read_local(w + 0x44, &enabled, 4) &&
             enabled == 1 && !cursor;
        *(volatile unsigned char *)(w + AI_SCHED_W_READY) = 1;
        ai_sched_held = 0;
        ai_sched_released = 1;
    }
    LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    if (!ai_sched_released) {
        ai_sched_stage = "hold_lost";
        return 0;
    }
    if (!ok) {
        ai_sched_stage = enabled != 1 ? "hold_no_init" : "hold_pass";
        return 0;
    }
    return 1;
}
/* Main thread, phase 3 entry, after the Gravidar boot drain. */
static int ai_sched_admit(void) {
    if (!ai_sched_armed) {
        return 1;
    }
    uint64_t cursor = 0, count = 0, prior = 0;
    uint32_t enabled = 0;
    if (!ai_sched_bind()) {
        return 0;
    }
    int state = ai_sched_peek(AI_SCHED_READ, &cursor, &count, &enabled, &prior);
    if (state <= 0) {
        ai_sched_stage = state ? "admit_read" : "admit_busy";
        return 0;
    }
    ai_sched_boot_cursor = cursor;
    ai_sched_boot_count = count;
    if (!ai_sched_zeroed) {
        ai_sched_stage = "admit_unzeroed";
        return 0;
    }
    /* After one pass from 0 the cursor is max(1,count/10) (count >= 2); any other start, or a start >= count,
     * ends elsewhere. A held load pass never ran, so the cursor is still 0. */
    if (cursor != ((ai_sched_mask & AI_SCHED_HOLD) ? 0 : ai_sched_advance(0, count))) {
        ai_sched_stage = "admit_phase";
        return 0;
    }
    ai_sched_latched = cursor != 0;
    ai_sched_cursor = cursor;
    ai_sched_count = count;
    ai_sched_pending = 0;
    ai_sched_hash = ai_sched_fnv(ai_sched_fnv(ai_sched_hash, cursor), count);
    ai_sched_admitted = 1;
    ai_sched_stage = "admitted";
    return 1;
}

/* ---- Per frame ---- */

/* MoveWorker, every gated frame, before the gated publish kicks a pass. */
static int ai_sched_frame(void) {
    if (!ai_sched_armed) {
        return 1;
    }
    uint64_t cursor = 0, count = 0, prior = 0;
    uint32_t enabled = 0;
    if (!ai_sched_admitted || !ai_sched_slot) {
        ai_sched_stage = "frame_unadmitted";
        return 0;
    }
    if (ai_sched_permuted) {
        ai_sched_stage = "order_unrestored";
        return 0;
    }
    if (!ai_sched_bind()) {
        return 0;
    }
    int state = ai_sched_peek(AI_SCHED_READ, &cursor, &count, &enabled, &prior);
    if (state <= 0) {
        ai_sched_stage = state ? "frame_read" : "frame_busy";
        return 0;
    }
    if (enabled != 1) {
        ai_sched_stage = "disabled";
        return 0;
    }
    /* The list only changes in a publish, which precedes the pass it kicks. */
    uint64_t expected = ai_sched_pending ? ai_sched_advance(ai_sched_cursor, count) : ai_sched_cursor;
    if (cursor != expected) {
        ++ai_sched_irregular;
        ai_sched_stage = "irregular";
        return 0;
    }
    ai_sched_hash =
            ai_sched_fnv(ai_sched_fnv(ai_sched_fnv(ai_sched_fnv(ai_sched_hash, stats.issued), cursor), count),
                         ai_sched_order_hash);
    ai_sched_cursor = cursor;
    ai_sched_count = count;
    ai_sched_pending = 1;
    ai_sched_sample_tick = stats.issued;
    ++ai_sched_samples;
    if (ai_sched_turn && !ai_sched_turn()) {
        ai_sched_stage = "turn";
        return 0;
    }
    ai_sched_stage = "frame";
    return 1;
}

/* ---- Portable sector order ---- */

/* The Linux gate reads macro names its own way. */
#ifdef AI_SCHED_OWN_PLATFORM
static int ai_sched_macro(const unsigned char *component, char out[96]);
#else
/* Macro name through U::Macro's name getter (an MSVC string): lower-case identifier characters only. */
static int ai_sched_macro(const unsigned char *component, char out[96]) {
    unsigned char *macro = NULL;
    void *vtable = NULL, *getter = NULL;
    uint64_t length = 0, capacity = 0;
    const unsigned char *data;
    if (!read_local(component + 0x60, &macro, 8) || !macro || !read_local(macro, &vtable, 8) ||
        vtable != X4P(0x2ba5430) || !read_local((unsigned char *)vtable + 18 * 8, &getter, 8) ||
        getter != X4P(0xefb10) || !read_local(macro + 0x30, &length, 8) || !length || length >= 96 ||
        !read_local(macro + 0x38, &capacity, 8) || capacity < length) {
        return 0;
    }
    data = macro + 0x20;
    if (capacity >= 16 && (!read_local(data, &data, 8) || !data)) {
        return 0;
    }
    if (!read_local(data, out, (size_t)length + 1) || out[length]) {
        return 0;
    }
    for (uint64_t i = 0; i < length; i++) {
        char c = out[i];
        if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '_')) {
            return 0;
        }
    }
    return 1;
}
#endif
static uint64_t ai_sched_text_hash(const char *text) {
    uint64_t hash = 0xcbf29ce484222325ULL;
    for (; *text; text++) {
        hash ^= (unsigned char)*text;
        hash *= 0x100000001b3ULL;
    }
    return hash;
}
/* Portable key of an entry whose sector has no saved ID. Notes (bounded)
 * carry process-local runtime IDs for diagnosis only. */
static int ai_sched_fallback_key(const unsigned char *sector, uint64_t runtime, uint64_t *key, size_t *note) {
    char macro[96] = "?", parent_macro[96];
    unsigned char *parent = NULL;
    uintptr_t vtable = 0;
    uint64_t parent_runtime = 0, parent_key = 0;
    int ok = ai_sched_macro(sector, macro);
    read_local(sector, &vtable, 8);
    if (ok && read_local(sector + 0x70, &parent, 8) && parent && read_local(parent + 8, &parent_runtime, 8) &&
        parent_runtime) {
        parent_key = world_identity_lookup(parent_runtime);
        if (parent_key >= AI_SCHED_FALLBACK_BIT) {
            ok = 0;
        } else if (!parent_key && ai_sched_macro(parent, parent_macro)) {
            parent_key = AI_SCHED_FALLBACK_BIT | ai_sched_text_hash(parent_macro);
        }
    }
    if (ok) {
        *key = AI_SCHED_FALLBACK_BIT |
               (ai_sched_fnv(ai_sched_text_hash(macro), parent_key) & 0x3fffffffffffffffULL);
    }
    if (ai_sched_order_fallback + ai_sched_order_unmapped < AI_SCHED_NOTES &&
        *note < sizeof(ai_sched_fallback_note)) {
        int n = snprintf(ai_sched_fallback_note + *note, sizeof(ai_sched_fallback_note) - *note,
                         " [runtime=%llx vt=%llx macro=%s parent=%llx/%llx key=%016llx]",
                         (unsigned long long)runtime,
                         (unsigned long long)(vtable >= (uintptr_t)image ? X4R(vtable) : vtable), macro,
                         (unsigned long long)parent_runtime, (unsigned long long)parent_key,
                         (unsigned long long)(ok ? *key : 0));
        if (n > 0) {
            *note = *note + (size_t)n < sizeof(ai_sched_fallback_note) ? *note + (size_t)n
                                                                       : sizeof(ai_sched_fallback_note) - 1;
        }
    }
    return ok;
}
/* Entries left out of the round go behind all others; the rest by key. */
static int ai_sched_after(const uint64_t *keys, uint32_t a, uint32_t b) {
    return ai_sched_left_out[a] != ai_sched_left_out[b] ? ai_sched_left_out[a] > ai_sched_left_out[b]
                                                        : keys[a] > keys[b];
}
/* Order (mask 4). Keys: saved ID of the entry's sector (runtime ID at +8), else the fallback key; empty
 * entries sort last, in address order. perm[new]=old. 1 planned, 0 no portable key, -1 equal keys (sorted all
 * the same). */
static int ai_sched_order_plan(const unsigned char *entries, unsigned count, uint64_t *keys, uint32_t *perm) {
    size_t note = 0;
    ai_sched_order_unmapped = ai_sched_order_fallback = 0;
    ai_sched_fallback_note[0] = 0;
    for (unsigned i = 0; i < count; i++) {
        const unsigned char *sector = *(unsigned char *const *)(entries + (size_t)i * 32);
        uint64_t runtime = 0;
        perm[i] = i;
        if (!sector) {
            keys[i] = UINT64_MAX;
            continue;
        }
        if (!read_local(sector + 8, &runtime, 8) || !runtime) {
            ++ai_sched_order_unmapped;
            return 0;
        }
        keys[i] = world_identity_lookup(runtime);
        if (keys[i] >= AI_SCHED_FALLBACK_BIT) {
            ++ai_sched_order_unmapped;
            return 0;
        }
        if (!keys[i]) {
            if (!ai_sched_fallback_key(sector, runtime, &keys[i], &note)) {
                ++ai_sched_order_unmapped;
                return 0;
            }
            ++ai_sched_order_fallback;
        }
    }
    for (unsigned i = 1; i < count; i++) { /* stable insertion sort */
        uint32_t v = perm[i];
        unsigned j = i;
        while (j && ai_sched_after(keys, perm[j - 1], v)) {
            perm[j] = perm[j - 1];
            --j;
        }
        perm[j] = v;
    }
    for (unsigned i = 1; i < count; i++) {
        if (keys[perm[i]] == keys[perm[i - 1]] && keys[perm[i]] != UINT64_MAX && !ai_sched_left_out[perm[i]]) {
            ++ai_sched_order_collisions;
            return -1;
        }
    }
    return 1;
}
/* A late joiner, at its admission. X4 builds the list at a load and never again, so a sector made in the running
 * game (the empty one behind a presentation) is in the joiner's list and not in the session's: a longer round, in
 * which every place is another sector's. `session` is the session's round as keys, in its order; what this list has
 * beside them is left out of every pass. 1 the two are alike now, 0 this list lacks one of the session's (then
 * nothing is left out) or cannot be read. */
static int ai_sched_leave_out(const uint64_t *session, unsigned n) {
    unsigned char *w = ai_sched_worker;
    int ok = !n;
    ai_sched_left = 0;
    memset(ai_sched_left_out, 0, sizeof(ai_sched_left_out));
    if (!n || !w) {
        return ok;
    }
    EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    if (*(volatile unsigned char *)(w + AI_SCHED_W_READY) == 1 && !ai_sched_permuted) {
        uint64_t count = 0;
        unsigned char *v = NULL;
        EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_LIST_LOCK));
        if (ai_sched_list(w, &count) && count <= AI_SCHED_ORDER_CAP && read_local(w + AI_SCHED_W_LIST, &v, 8) &&
            ai_sched_order_plan(v, (unsigned)count, ai_sched_keys, ai_sched_perm)) {
            unsigned at = 0, left = 0;
            for (unsigned i = 0; i < count; i++) {
                uint32_t entry = ai_sched_perm[i];
                if (at < n && session[at] == ai_sched_keys[entry]) {
                    ++at;
                } else {
                    ai_sched_left_out[entry] = 1;
                    ++left;
                }
            }
            ok = at == n;
            if (ok) {
                ai_sched_left = left;
            } else {
                memset(ai_sched_left_out, 0, sizeof(ai_sched_left_out));
            }
        }
        LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_LIST_LOCK));
    }
    LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    return ok;
}
/* MoveWorker, inside the gated publish, ready lock held: the kicked pass waits. A late joiner's list ends, for the
 * pass, before the entries that are left out. */
static int ai_sched_order_apply(unsigned char *w) {
    uintptr_t bounds[2];
    uint64_t priority = 0;
    int ok = 0, plan = 0;
    EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_LIST_LOCK));
    if (read_local(w + AI_SCHED_W_LIST, bounds, sizeof(bounds)) && bounds[1] >= bounds[0] &&
        !((bounds[1] - bounds[0]) & 31) && (bounds[1] - bounds[0]) / 32 <= AI_SCHED_ORDER_CAP &&
        (bounds[0] || !bounds[1]) && read_local(w + AI_SCHED_W_PRIORITY, &priority, 8)) {
        unsigned count = (unsigned)((bounds[1] - bounds[0]) / 32);
        unsigned char *v = (unsigned char *)bounds[0];
        plan = ai_sched_order_plan(v, count, ai_sched_keys, ai_sched_perm);
        if (plan == 1) {
            uint64_t moved = 0, hash = 0xcbf29ce484222325ULL, portable = priority;
            unsigned kept = count > ai_sched_left ? count - ai_sched_left : 0;
            if (count) {
                memcpy(ai_sched_order_copy, v, (size_t)count * 32);
            }
            for (unsigned i = 0; i < count; i++) {
                memcpy(v + (size_t)i * 32, ai_sched_order_copy[ai_sched_perm[i]], 32);
                ai_sched_order_sectors[i] = *(uintptr_t *)(v + (size_t)i * 32);
                if (ai_sched_perm[i] != i) {
                    ++moved;
                }
                if (priority < count && ai_sched_perm[i] == priority) {
                    portable = i;
                }
                if (i < kept) {
                    hash = ai_sched_fnv(hash, ai_sched_keys[ai_sched_perm[i]]);
                }
            }
            if (ai_sched_left) {
                bounds[1] = bounds[0] + (uintptr_t)kept * 32;
                *(volatile uintptr_t *)(w + AI_SCHED_W_LIST + 8) = bounds[1];
                ++ai_sched_left_passes;
            }
            *(volatile uint64_t *)(w + AI_SCHED_W_PRIORITY) = portable;
            ai_sched_order_bounds[0] = bounds[0];
            ai_sched_order_bounds[1] = bounds[1];
            ai_sched_order_count = count;
            ai_sched_priority_native = priority;
            ai_sched_priority_portable = portable;
            ai_sched_order_moved += moved;
            ai_sched_order_hash =
                    ai_sched_fnv(hash, portable < kept ? ai_sched_keys[ai_sched_perm[portable]] : UINT64_MAX);
            ai_sched_permuted = 1;
            ++ai_sched_orders;
            ok = 1;
        }
    }
    LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_LIST_LOCK));
    if (!ok) {
        ai_sched_stage = plan < 0                  ? "order_collision"
                         : ai_sched_order_unmapped ? "order_unmapped"
                                                   : "order_read";
    }
    return ok;
}
static int ai_sched_publish_with(ai_sched_publish_fn native, void *worker, unsigned char reset) {
    CRITICAL_SECTION *ready = (CRITICAL_SECTION *)((unsigned char *)worker + AI_SCHED_W_READY_LOCK);
    int ok = 1;
    if (!(ai_sched_mask & AI_SCHED_ORDER) || !ai_sched_armed || ai_sched_restored || ai_sched_permuted) {
        native(worker, reset);
        return !ai_sched_permuted;
    }
    EnterCriticalSection(ready);
    __try {
        native(worker, reset);
        ok = ai_sched_order_apply((unsigned char *)worker);
    } __finally {
        LeaveCriticalSection(ready);
    }
    return ok;
}
static void ai_sched_publish(void *worker, unsigned char reset) {
    if (!ai_sched_publish_with((ai_sched_publish_fn)(X4P(AI_SCHED_PUBLISH)), worker, reset)) {
        InterlockedIncrement64(&ai_sched_failures);
    }
}
/* Idle worker only: the address order and the player's index come back before any publish, Init or reset can
 * see the vector. 1 restored (or nothing to do), 0 busy, -1 the vector changed while permuted. */
static int ai_sched_order_restore(unsigned char *w) {
    if (!ai_sched_permuted) {
        return 1;
    }
    int result = 0;
    EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    if (*(volatile unsigned char *)(w + AI_SCHED_W_READY) == 1) {
        uintptr_t bounds[2];
        uint64_t priority = 0;
        result = -1;
        EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_LIST_LOCK));
        if (read_local(w + AI_SCHED_W_LIST, bounds, sizeof(bounds)) &&
            bounds[0] == ai_sched_order_bounds[0] && bounds[1] == ai_sched_order_bounds[1] &&
            read_local(w + AI_SCHED_W_PRIORITY, &priority, 8) && priority == ai_sched_priority_portable) {
            unsigned char *v = (unsigned char *)bounds[0];
            unsigned count = ai_sched_order_count, i = 0;
            while (i < count && *(uintptr_t *)(v + (size_t)i * 32) == ai_sched_order_sectors[i]) {
                ++i;
            }
            if (i == count) {
                if (count) {
                    memcpy(ai_sched_order_copy, v, (size_t)count * 32);
                }
                for (i = 0; i < count; i++) {
                    memcpy(v + (size_t)ai_sched_perm[i] * 32, ai_sched_order_copy[i], 32);
                }
                *(volatile uint64_t *)(w + AI_SCHED_W_PRIORITY) = ai_sched_priority_native;
                if (ai_sched_left) {
                    *(volatile uintptr_t *)(w + AI_SCHED_W_LIST + 8) = bounds[0] + (uintptr_t)count * 32;
                }
                ai_sched_permuted = 0;
                ++ai_sched_order_restores;
                result = 1;
            }
        }
        LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_LIST_LOCK));
    }
    LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    if (result < 0) {
        ai_sched_stage = "order_changed";
    }
    return result;
}
/* MoveWorker, after the gated Gravidar frame joined its pass. */
static int ai_sched_settle(void) {
    if (!ai_sched_armed || !ai_sched_permuted) {
        return 1;
    }
    int state = ai_sched_order_restore(ai_sched_worker);
    if (state == 1) {
        return 1;
    }
    if (!state) {
        ai_sched_stage = "order_busy";
    }
    return 0;
}

/* ---- Pins, arming, restore ---- */

static void ai_sched_restore(void) {
    if (!ai_sched_armed || ai_sched_restored) {
        return;
    }
    unsigned char *w = ai_sched_worker;
    if (w && ai_sched_held) {
        EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
        if (*(volatile unsigned char *)(w + AI_SCHED_W_READY) == 0) {
            *(volatile unsigned char *)(w + AI_SCHED_W_READY) = 1;
        }
        ai_sched_held = 0;
        LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    }
    /* A pass may still run on the permuted vector: wait for it (bounded). */
    for (ULONGLONG started = GetTickCount64(); w && ai_sched_permuted; Sleep(1)) {
        if (ai_sched_order_restore(w) < 0 || GetTickCount64() - started >= 5000) {
            break;
        }
    }
    ai_sched_slot = NULL;
    ai_sched_entry = 0;
    ai_sched_restored = !ai_sched_permuted;
}
/* The Linux gate checks its sites' pins at its start. */
#ifdef AI_SCHED_OWN_PLATFORM
static int ai_sched_pins(void) {
    return 1;
}
#else
/* Run (frame layout, cursor init/read/store, ready barrier, round-robin, player index), the trampoline's
 * slot-1 call, the scan's list bound, Init's address-ordered insertion and its enable-and-kick tail (no kick
 * while the ready byte is 0), and the publish (ready lock, ready test, kick). */
static int ai_sched_pins(void) {
    return hash_ok(X4P(AI_SCHED_RUN), 4688,
                   "d7c4d4cafbec8c8de0fd0cf68f2331452aadb35870f1817a57b05bd59421c29c") &&
           hash_ok(X4P(0x10b12c0), 317, "89362a2325ff0149e2e41e08628ad92eb2405e592c3dfc6f3e3e148667399daa") &&
           hash_ok(X4P(0x10b0233), 221, "428a43fc4b9f8340dda82ecc8350f8de5bf5a9342c24b3807f887312ce254e9e") &&
           hash_ok(X4P(0xefb10), 5, "a8adead0a89e8bcc0f6079669194e35b31c483df478a1515e46c55a9cf74fb51") &&
           hash_ok(X4P(AI_SCHED_TRAMPOLINE), 125,
                   "cc0621b1d70386cded5da0181270d6ac97940f66e3c6f068b12fe62fc7093ba9") &&
           hash_ok(X4P(0x10b34c0), 96, "061fd637db836b4c611e1a3d5c91c4994d739cdcdf4076864a09585341b3754a") &&
           hash_ok(X4P(0x10b0fd0), 84, "def46a64a906241ae9d43a461a99eaed6a13a6ab8aead15c9b9341f775d12cc9");
}
#endif
static int ai_sched_arm(unsigned mask) {
    /* A loading-UI reload reruns configuration: accept only the same mask. */
    if (ai_sched_armed) {
        return stats.active && ai_sched_mask == mask;
    }
    if (!(mask & AI_SCHED_GRAVIDAR) || mask > 7 || !stats.active || !boot_mode || boot_phase ||
        stats.issued || GetCurrentThreadId() != ui_thread || !path_installed || !(path_options & 1) ||
        !gravidar_installed || !gravidar_time_sync ||
        ((mask & AI_SCHED_ORDER) && !world_identity_installed) || !ai_sched_pins()) {
        return 0;
    }
    ai_sched_mask = mask;
    InterlockedExchange(&ai_sched_armed, 1);
    return 1;
}

/* ---- Status rows ---- */

static int ai_sched_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", ai_sched_armed);
    status_uint(&row, "mask", ai_sched_mask);
    status_u64(&row, "binds", ai_sched_binds);
    status_u64(&row, "boot_checks", ai_sched_boot_checks);
    status_u64(&row, "boot_busy", ai_sched_boot_busy);
    status_u64(&row, "boot_writes", ai_sched_boot_writes);
    status_u64(&row, "boot_prior", ai_sched_boot_prior);
    status_int(&row, "zeroed", ai_sched_zeroed);
    status_int(&row, "latched", ai_sched_latched);
    status_int(&row, "admitted", ai_sched_admitted);
    status_u64(&row, "boot_cursor", ai_sched_boot_cursor);
    status_u64(&row, "boot_count", ai_sched_boot_count);
    status_u64(&row, "samples", ai_sched_samples);
    status_u64(&row, "at", ai_sched_sample_tick);
    status_u64(&row, "cursor", ai_sched_cursor);
    status_u64(&row, "count", ai_sched_count);
    status_u64(&row, "irregular", ai_sched_irregular);
    status_hex64(&row, "hash", ai_sched_hash);
    status_int(&row, "held", ai_sched_held);
    status_int(&row, "released", ai_sched_released);
    status_u64(&row, "hold_phase", ai_sched_hold_phase);
    status_u64(&row, "hold_enabled", ai_sched_hold_enabled);
    status_u64(&row, "orders", ai_sched_orders);
    status_u64(&row, "order_restores", ai_sched_order_restores);
    status_int(&row, "permuted", ai_sched_permuted);
    status_uint(&row, "order_count", ai_sched_order_count);
    status_uint(&row, "left_out", ai_sched_left);
    status_u64(&row, "left_passes", ai_sched_left_passes);
    status_u64(&row, "order_moved", ai_sched_order_moved);
    status_u64(&row, "order_fallback", ai_sched_order_fallback);
    status_u64(&row, "order_unmapped", ai_sched_order_unmapped);
    status_u64(&row, "order_collisions", ai_sched_order_collisions);
    status_hex64(&row, "order_hash", ai_sched_order_hash);
    status_key(&row, "priority");
    status_append_u64(&row, ai_sched_priority_native);
    status_append_text(&row, "/");
    status_append_u64(&row, ai_sched_priority_portable);
    status_int(&row, "restored", ai_sched_restored);
    status_text(&row, "stage", ai_sched_stage);
    status_i64(&row, "failures", ai_sched_failures);
    return status_end(&row);
}
/* Bounded diagnostic of the entries without a saved ID in the last plan. */
static int ai_sched_fallbacks(char *out, size_t capacity) {
    if (!ai_sched_order_fallback && !ai_sched_order_unmapped) {
        return 0;
    }
    status_row row = status_begin(out, capacity);
    status_u64(&row, "fallback", ai_sched_order_fallback);
    status_u64(&row, "unmapped", ai_sched_order_unmapped);
    status_u64(&row, "collisions", ai_sched_order_collisions);
    status_text(&row, "entries", ai_sched_fallback_note[0] ? ai_sched_fallback_note + 1 : "-");
    return status_end(&row);
}
#else
#include "determinism/scripts/radar/gravidar_round_robin/rust.h"
#endif
