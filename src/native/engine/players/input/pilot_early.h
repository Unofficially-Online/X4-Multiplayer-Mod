/* Pilot early: pilot records and UI events apply in the step their inputs arrive in: one step less delay.
 * The gate stages the stock and UI sections itself at the top of the pilot pass, so the plan's delay may be
 * k+1; a ledger hash in each record proves every client applied every input at the same step.
 * Turn on: native_gate_pilot_early (the launcher sets it in adaptive sessions; X4LS_PILOT_EARLY=0 turns it
 * off; protocol 5 only). Without it no byte and no step differs.
 * History: docs/native/history/pilot_early.md */

#ifndef X4MP_RUST_PILOT_EARLY /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   pearly_configure(on)        pilot_early_lua gate.pilot_early: before the start (later: the same value)
 *   pearly_ready()              core/net/adaptive.h, pilot_inputs: every slot flies by stock records
 *   pearly_delay(tick)          players/input/pilot_native.h: first in the pilot pass (MoveWorker)
 *   pearly_stage(tick, why)     the pilot pass, before this tick's replays
 *   pearly_note(tick)           the pilot pass, after this tick's replays: the ledger
 *   pearly_ledger_at(tick, out) players/input/pilot_stock.h: the ledger of a tick, for the record it builds
 *   pearly_unhex(...)           also players/input/pilot_fresh.h
 *   pearly_status(out, size)    pilot_early_lua gate.pilot_early_status
 * A refusal fails the pilot pass with its name: early_blob, _source, _refused, _ui or _ledger.
 * A client without this refuses a k+1 plan (ADAPT_STOP_PLAN). */

/* Switches.
 *   native_gate_pilot_early   set by the launcher in adaptive sessions; with relay --adaptive-early */

/* ---- State ---- */

/* Parts: pilot_early/types.h (the ledger's rows), pilot_early/c_shared.h (the adaptive session's names it
 * reads); both C in both builds. */
#include "players/input/pilot_early/types.h"
static pearly_row pearly_rows[PEARLY_ROWS];
static uint64_t pearly_state, pearly_staged, pearly_ui, pearly_checked, pearly_unchecked, pearly_same_step,
        pearly_helds, pearly_gones;
static const char *pearly_why = "-";
#include "players/input/pilot_early/c_shared.h"

/* ---- Hex ---- */

static int pearly_hex(char c) {
    return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : -1;
}
static int pearly_unhex(const char *text, size_t length, unsigned char *out, size_t capacity, unsigned *n) {
    if (length % 2 || length / 2 > capacity) {
        return 0;
    }
    for (size_t i = 0; i < length / 2; i++) {
        const int hi = pearly_hex(text[2 * i]), lo = pearly_hex(text[2 * i + 1]);
        if (hi < 0 || lo < 0) {
            return 0;
        }
        out[i] = (unsigned char)(hi << 4 | lo);
    }
    *n = (unsigned)(length / 2);
    return 1;
}

/* ---- Configure and readiness ---- */

/* gate.pilot_early(on): before the start; afterwards the same value only. */
static int pearly_configure(int on) {
    if (used) {
        return pilot_early == (on != 0);
    }
    pilot_early = on != 0;
    memset(pearly_rows, 0, sizeof(pearly_rows));
    pearly_state = pearly_staged = pearly_ui = pearly_checked = pearly_unchecked = pearly_same_step =
            pearly_helds = pearly_gones = 0;
    pearly_why = "-";
    return 1;
}
/* Every pilot slot flies by stock records (the only ones staged here): else a k+1 plan is refused. */
static int pearly_ready(void) {
    const unsigned all =
            pilot_slot_count ? (pilot_slot_count >= 32u ? ~0u : (1u << pilot_slot_count) - 1u) : 0u;
    return all && pnat_armed && pnat_mode == PNAT_MODE_STOCK && (pstk_slot_mask & all) == all;
}

/* ---- The ledger ---- */

/* None once a held stop dropped a pass here (core/gate/split_hold_pilot.h): the running hash lacks that step for
 * good, and comparing it (early_ledger) would end the game the hold keeps. */
static int pearly_ledger_at(uint64_t tick, uint32_t *out) {
    const pearly_row *r = &pearly_rows[tick % PEARLY_ROWS];
    if (!pilot_early || !tick || r->tick != tick || gate_split.dropped) {
        return 0;
    }
    *out = r->hash;
    return 1;
}
/* The pilot pass, after this tick's replays: what was applied at it joins the ledger. */
static void pearly_note(uint64_t tick) {
    if (!pilot_early) {
        return;
    }
    uint64_t row[2 + PILOT_SLOTS];
    unsigned n = 0;
    row[n++] = tick;
    row[n++] = uirep_frame_tick == tick ? uirep_frame_hash : 0;
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        row[n++] = !(pstk_slot_mask >> (k - 1) & 1u)      ? 0
                   : k == 1                               ? pstk_frame_hash
                   : pstk_slot_frames[k - 1].tick == tick ? pstk_slot_frames[k - 1].hash
                                                          : 0;
    }
    pearly_state =
            pstk_fnv((const unsigned char *)row, n * (unsigned)sizeof(*row), pearly_state ^ PSTK_DOMAIN);
    pearly_row *r = &pearly_rows[tick % PEARLY_ROWS];
    r->tick = tick;
    r->hash = (uint32_t)(pearly_state ^ (pearly_state >> 32));
}

/* ---- The delay ---- */

/* The pilot pass, first: the delay of the record this step applies, or none (it follows the step rate). */
static void pearly_delay(uint64_t tick) {
    pilot_held = 0;
    if (!pilot_delay_of) {
        return;
    }
    if (adapt_source_set) {
        if (adapt_source < tick && tick - adapt_source <= PILOT_DELAY_MAX) {
            pilot_delay = (unsigned)(tick - adapt_source);
        }
    } else if (tick >= pstk_first_apply) {
        pilot_held = 1;
        ++pearly_helds;
    }
}

/* ---- Staging ---- */

static int pearly_fail(const char **why, const char *name) {
    pearly_why = name;
    *why = name;
    return 0;
}
/* The relay's word that the player of a joined slot is gone (ABORT, tools/dev/native_gate_join.py): it stands in
 * the first row that is not the slot's own, and that row has no record. This step already needs one of it, so the
 * word counts from here; the probe takes it again later in the step and finds it done. */
static void pearly_gone(unsigned slot, const unsigned char *p, unsigned size, uint64_t tick) {
    if (size == PEARLY_ABORT_BYTES && p[0] == PEARLY_JOIN_VERSION && p[1] == PEARLY_JOIN_ABORT &&
        p[2] == slot && adapt_source_set && pilot_abort_apply(slot, tick, wire_lookahead)) {
        ++pearly_gones;
    }
}
/* The pilot pass, before this tick's replays: the stock and UI sections of the inputs this step admitted, and the
 * word that a slot is gone. */
static int pearly_stage(uint64_t tick, const char **why) {
    if (!pilot_early || !wire_adaptive || !tick) {
        return 1;
    }
    for (unsigned i = 0; i < wire_clients && i < GATE_CLIENTS_MAX; i++) {
        unsigned char b[256];
        unsigned n = 0;
        const char *hex = blob_inputs[i];
        const size_t length = strlen(hex);
        if (!length) {
            continue;
        }
        if (!pearly_unhex(hex, length, b, sizeof(b), &n)) {
            return pearly_fail(why, "early_blob");
        }
        if (n < 2 || b[0] != 0x4d || b[1] != 1) {
            continue; /* the legacy forms carry neither section */
        }
        for (unsigned at = 2; at < n;) {
            if (n - at < 2) {
                return pearly_fail(why, "early_blob");
            }
            const unsigned kind = b[at], size = b[at + 1];
            at += 2;
            if (!size || size > n - at) {
                return pearly_fail(why, "early_blob");
            }
            const unsigned char *p = b + at;
            at += size;
            if (kind == PEARLY_SECTION_JOIN) {
                pearly_gone(i + 1, p, size, tick);
            }
            if (kind != 0x53 && kind != 0x55) {
                continue;
            }
            if (size < 4) {
                return pearly_fail(why, "early_blob");
            }
            const uint16_t capture16 =
                    kind == 0x53 ? (uint16_t)(p[2] | p[3] << 8) : (uint16_t)(p[1] | p[2] << 8);
            if (!adapt_source_set || capture16 != (uint16_t)adapt_source) {
                return pearly_fail(why, "early_source");
            }
            if (kind == 0x53) {
                pstk_record r;
                uint32_t mine = 0;
                if (!pstk_decode(p, size, &r) || !pstk_stage(i + 1, p, size, tick - 1)) {
                    return pearly_fail(why, "early_refused");
                }
                if (r.has_ledger && pearly_ledger_at(adapt_source, &mine)) {
                    if (mine != r.ledger) {
                        return pearly_fail(why, "early_ledger");
                    }
                    ++pearly_checked;
                } else {
                    ++pearly_unchecked;
                }
                ++pearly_staged;
            } else {
                const char *ui = "-";
                if (!uirep_stage(i + 1, p, size, tick - 1, &ui)) {
                    return pearly_fail(why, "early_ui");
                }
                ++pearly_ui;
            }
            if (adapt_source + pilot_delay == tick) {
                ++pearly_same_step;
            }
        }
    }
    return 1;
}

/* ---- Status ---- */

static int pearly_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "on=%d delay=%u lookahead=%u staged=%llu ui=%llu same_step=%llu checked=%llu unchecked=%llu follows=%d held=%llu gone=%llu why=%s",
            pilot_early, pilot_delay, wire_lookahead, (unsigned long long)pearly_staged,
            (unsigned long long)pearly_ui, (unsigned long long)pearly_same_step,
            (unsigned long long)pearly_checked, (unsigned long long)pearly_unchecked, pilot_delay_of != NULL,
            (unsigned long long)pearly_helds, (unsigned long long)pearly_gones, pearly_why);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#else
#include "players/input/pilot_early/rust.h"
#endif
