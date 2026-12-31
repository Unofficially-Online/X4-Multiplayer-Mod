/* Tempzone order: X4's new temporary zones made by the same request, at the same place, on every PC.
 * X4 lets one new zone wait at a time. The pathing job that wins the lock makes it, at its own ship.
 * The gate parks that slot during the pass and grants the smallest request after the join, on the MoveWorker.
 * The region pass's cell zones come from the simulation and a record, not from the view this PC last drew.
 * On in every session: native_gate_tempzone_order = 'order', _record and _near; _live is off.
 * Stop reason 144. Limits: the record needs native_gate_region_pass 'sync'; the Linux gate has no record.
 * History: docs/native/history/tempzone_order.md */

#ifndef X4MP_RUST_TEMPZONE_ORDER /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * FUN_140785db0's entry jumps to tz_find (thunk slot 3024), which sees every zone request. Before a joined
 * pass the gate does RunPass's slot clear itself and parks the slot, so every job asks with create=0 and the
 * misses are noted. After the join the slot goes back and, if it was free, the smallest request by (sector
 * key, position, site) is granted on the MoveWorker as the winning job would have made it. create=1 requests
 * of other code (the region pass) are answered by the record, or by the pending table without it. */

/* Entry points (callers in core/gate.c unless named).
 *   tz_arm(mode, options)            gate.tempzone_order: UI thread, before the first admitted frame; needs
 *                                    the pathing join (options bit 1) and the world identities
 *   tz_record_arm(), tz_live_arm()   gate.tempzone_record, gate.tempzone_live: right after tz_arm('order')
 *   tz_near_arm()                    gate.tempzone_near: likewise
 *   tz_find(sector, out, pos, create)   X4 through the thunk (x4/thunk_emit.h, slot 3024): every call of
 *                                    FUN_140785db0 while armed, on any thread
 *   tz_before_release()              path_release: MoveWorker, pathing thread idle, before the pass
 *   tz_after_join()                  path_release: MoveWorker after the join and the late splices
 *   tz_check()                       the gate tick check on its turn
 *   tz_owned()                       the gate's checks of every patched site
 *   tz_restore()                     at the stop
 *   tz_status, tz_row                gate.tempzone_order_status, gate.tempzone_order_row
 *   tz_installed, tz_failures        the gate's restore check and stops; session/join/join.h
 *   tz_active_view, tz_live_sector   determinism/attention/region_camera.h
 *   tz_is_class                      presentation/ui/map_fresh.h, presentation/ui/map_specs.h
 * tz_before_release, tz_after_join and tz_check return 0 to stop the gate with reason 144.
 * Declared here, defined in determinism/physics/mass_traffic.h: mt_region_synced_now, mt_record_wait_stats.
 * The Linux gate (linux/gate_tempzone_order.h) includes this file with TZ_OWN_PLATFORM and brings its own
 * sites, hooks, arming, pins, check, restore, thread context and native calls (the #ifndef blocks here).
 * Tests (tests/test_tempzone_order.h): tz_*_override, tz_after_join_with, tz_last_ret.
 * The gate.* methods are in determinism/navigation/lua/tempzone_order_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_tempzone_order    on: 'order' (or true), after the world identities, serial pathing and
 *                                 travel determinism; 'observe' changes nothing and rows create=1 requests
 *   native_gate_tempzone_record   on: the region pass's cell zones from the record; needs 'order' and
 *                                 native_gate_region_pass 'sync'
 *   native_gate_tempzone_live     experiment, off: the slot's clear, the store and the choice read the
 *                                 simulation's zones (Windows only)
 *   native_gate_tempzone_near     on: a ship thrown out of its sector asks for a zone near the middle
 * Stop reason 144 (TZ_STOP_REASON); stage= says why: unjoined, slot_changed, grant_exception, entry_changed,
 * block_changed, live_changed, record_key, record_zone_at, record_create, record_full.
 * Status: the slot (passes, blocks, open, cleared, granted, stored, found, waits, overflow, gone), the
 * requests (finds, misses, creates, other_*), live_*, near and near_asks, record and rec_*. Rows TEMPZONE_ROW: kind grant, wait,
 * create, other, covered, unsynced, timeout. */

#include "determinism/navigation/tempzone_order/types.h"

/* ---- State ---- */

/* Set on the UI thread at arm and restore; tz_blocked and tz_open by the MoveWorker from release to join. */
static int tz_mode, tz_installed, tz_restored, tz_blocked, tz_open;
static volatile LONG tz_active;
#ifndef TZ_OWN_PLATFORM
static uint64_t tz_original_word, tz_patched_word, tz_saved_zone;
#else
static uint64_t tz_saved_zone;
#endif
static LONG tz_saved_flag;
/* The last arm step, or why the gate stops (any thread that fails). */
static const char *tz_stage = "idle";
/* Interlocked counters of the requests, on any thread. */
static volatile LONG64 tz_noted, tz_rows, tz_failures, tz_finds, tz_misses, tz_creates, tz_unblocked,
        tz_other_creates, tz_other_made, tz_other_in_pass, tz_outside;
/* The slot's counters (MoveWorker). */
static uint64_t tz_passes, tz_blocks, tz_opens, tz_cleared, tz_granted, tz_stored, tz_found, tz_waits,
        tz_overflow, tz_requests, tz_max, tz_drew, tz_unmapped, tz_gone;
/* The pass's noted requests (job threads, a slot each by tz_noted) and the rows (interlocked append). */
static tz_candidate_t tz_candidates[TZ_CANDIDATES];
static tz_row_t tz_ring[TZ_RING];
/* The pending table, under the spin lock tz_pending_lock. */
static tz_pending_t tz_pending[TZ_PENDING];
static volatile LONG tz_pending_lock;
static volatile LONG64 tz_other_same, tz_pending_evicted;
/* native_gate_tempzone_live: set at its arm; the counters are the MoveWorker's. */
static int tz_live;
static uint64_t tz_live_checks;
static uint64_t tz_live_covered;
static uint64_t tz_live_kinds;
static uint64_t tz_live_early;
/* native_gate_tempzone_near: set at its arm; the requests from out there (interlocked, any thread). */
static int tz_near;
static volatile LONG64 tz_near_asks;
/* The record, under the spin lock tz_record_lock (tz_rec_* interlocked); tz_record: set at arm and stop. */
static tz_record_t tz_records[TZ_RECORD_CAP];
static volatile LONG tz_record_lock;
static int tz_record;
static unsigned tz_rec_held, tz_rec_max;
static volatile LONG64 tz_rec_live, tz_rec_kinds, tz_rec_dropped, tz_rec_unsynced, tz_rec_sweeps,
        tz_rec_timeout;
/* Zones that joined their sector: given a created identity, or left without one (none recorded, or a request took it
 * out of the record). */
static volatile LONG64 tz_rec_named, tz_rec_nameless;
static volatile LONG64 tz_rec_owned;               /* left without one, their sector has an owner */
static int created_note_zone(void *zone);          /* determinism/creation/world_created.h */
static int tz_record_owned(uint64_t sector, int64_t zone); /* determinism/navigation/tempzone_order/c_kept_slot.h */
static uint64_t tz_timeout_tick; /* the last request whose park was not seen in time */
/* The first request outside the synced pass (region thread): its image return addresses, count, tick. */
static uint32_t tz_unsynced_stack[TZ_UNSYNCED_FRAMES];
static unsigned tz_unsynced_depth;
static uint64_t tz_unsynced_tick;
/* Tests only. */
static uintptr_t tz_last_ret; /* the latest active call's return address (ABI tests) */
static tz_find_fn tz_original_override; /* tests only; NULL runs FUN_140785db0 through the thunk */
static tz_release_fn tz_release_override; /* tests only; NULL runs 0x96940 */
static tz_zone_at_fn tz_zone_at_override; /* tests only; NULL runs U::Sector::FindZoneAt */
/* In place of the MoveWorker's park: 1 synced, 0 not, 2 timeout. */
static int (*tz_record_synced_override)(void);
static tz_create_fn tz_create_override; /* tests only: in place of the creator 0x7877d0 */

#include "determinism/navigation/tempzone_order/c_kept_sites.h"

/* ---- Zone tests ---- */

/* The stock lookup's class tests of a zone: a zone (0x6d) and not of the kind it skips (0x33). */
static int tz_zone_kind_ok(unsigned char *zone) {
    return tz_is_class(zone, TZ_CLASS_ZONE) && !tz_is_class(zone, TZ_CLASS_SKIPPED);
}
/* X4MP_PATH_EARLY: the pass that runs is the next step's, before X4 publishes this step's view (core/gate/path_early.h). */
static int tz_view_latest;
#ifndef TZ_VIEW_LATEST /* the Linux gate makes no early pass */
#define TZ_VIEW_LATEST TZ_VIEW
#endif
/* 0x69ed50 with the published view (as the jobs and RunPass read it), whatever thread asks. */
static int tz_active_view(const unsigned char *zone) {
    uint32_t flags = 0, view = 0, index = 0;
    if (!zone || !read_local(zone + 0x1e4, &flags, 4) || (flags & 0x20000) ||
        !read_local(tz_view_latest ? X4P(TZ_VIEW_LATEST) : X4P(TZ_VIEW), &index, 4) || index > 3 ||
        !read_local(zone + X4_OFF_COMPONENT_VIEW_BANK_FLAGS + index * 0x80, &view, 4)) {
        return 0;
    }
    return !(view & 0x40000) && (view & 0x10000);
}
/* The simulation's answer (tz_live): the sector a zone is in; NULL before its AddTempZoneEvent connects
 * it, or once it is destroyed. The same on every client at the same step, whatever each one has drawn. */
static unsigned char *tz_live_sector(const unsigned char *zone) {
    uint32_t flags = 0;
    unsigned char *parent = NULL;
    if (!zone) {
        return NULL;
    }
    if (!read_local(zone + TZ_COMPONENT_FLAGS, &flags, 4) || (flags & TZ_DESTROYED)) {
        return NULL;
    }
    if (!read_local(zone + TZ_PARENT, &parent, 8) || !parent) {
        return NULL;
    }
    if (!tz_is_class(parent, TZ_CLASS_SECTOR)) {
        return NULL;
    }
    return parent;
}
static int tz_attached(const unsigned char *zone) {
    return tz_live_sector(zone) != NULL;
}
/* Active for the slot and the grant: in the published view natively, in its sector with tz_live. */
static int tz_is_active(const unsigned char *zone) {
    if (tz_live) {
        return tz_attached(zone);
    }
    return tz_active_view(zone);
}
/* The reference a slot store takes (0xe911a9..0xe911bd). */
static void tz_addref(unsigned char *zone) {
    InterlockedCompareExchange((volatile LONG *)(zone + 0x44), 2, 1);
    InterlockedIncrement((volatile LONG *)(zone + 0x40));
}
static int tz_destroyed(const unsigned char *zone) {
    uint32_t flags = 0;
    return !zone || !read_local(zone + TZ_COMPONENT_FLAGS, &flags, 4) || (flags & TZ_DESTROYED);
}

/* ---- Rows ---- */

static void tz_append(const tz_row_t *r) {
    LONG64 index = InterlockedIncrement64(&tz_rows) - 1;
    tz_ring[(uint64_t)index % TZ_RING] = *r;
}
/* Job side: one request of the pass found no zone (lock-free append; the join orders them). */
static void tz_note(void *sector, const void *position, uint32_t site) {
    LONG64 index = InterlockedIncrement64(&tz_noted) - 1;
    if (index >= (LONG64)TZ_CANDIDATES) {
        return; /* tz_noted keeps counting: the pass is not granted */
    }
    tz_candidate_t *c = &tz_candidates[index];
    memset(c, 0, sizeof(*c));
    c->sector = sector;
    c->site = site;
    if (!sector || !read_local((unsigned char *)sector + 8, &c->runtime, 8)) {
        c->runtime = 0;
    }
    if (!read_local(position, c->position, 16)) {
        memset(c->position, 0xff, 16);
    }
}
static void tz_observe_row(uint8_t kind, void *sector, const void *position, uint32_t site, int64_t zone,
                           unsigned thread) {
    tz_row_t r;
    memset(&r, 0, sizeof(r));
    r.tick = stats.issued;
    r.kind = kind;
    r.site = site;
    r.thread = (uint8_t)thread;
    if (sector) {
        read_local((unsigned char *)sector + 8, &r.sector, 8); /* runtime ID; keyed when printed */
    }
    r.klass = WORLD_KEY_NONE + 1; /* marks a runtime ID */
    if (!read_local(position, r.position, 12)) {
        memset(r.position, 0xff, 12);
    }
    if (zone) {
        read_local((unsigned char *)zone + 8, &r.zone, 8);
        r.active = (uint8_t)tz_active_view((unsigned char *)zone);
    }
    tz_append(&r);
}
static void tz_record_row(uint8_t kind, void *sector, const void *position, uint32_t site, int64_t zone,
                          unsigned thread) {
    tz_observe_row(kind, sector, position, site, zone, thread);
}
static const char *tz_kind_name(uint8_t kind) {
    return kind == TZ_ROW_GRANT      ? "grant"
           : kind == TZ_ROW_WAIT     ? "wait"
           : kind == TZ_ROW_CREATE   ? "create"
           : kind == TZ_ROW_OTHER    ? "other"
           : kind == TZ_ROW_COVERED  ? "covered"
           : kind == TZ_ROW_UNSYNCED ? "unsynced"
           : kind == TZ_ROW_TIMEOUT  ? "timeout"
                                     : "?";
}
static int tz_row(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&tz_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)TZ_RING && index < (uint64_t)(count - (LONG64)TZ_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const tz_row_t *r = &tz_ring[index % TZ_RING];
    uint64_t sector = r->sector;
    unsigned klass = r->klass;
    if (klass == WORLD_KEY_NONE + 1) { /* create/other rows: a runtime ID, keyed now */
        uint64_t key = sector ? world_identity_key(sector, &klass) : 0;
        if (key) {
            sector = key;
        } else {
            klass = WORLD_KEY_NONE;
        }
    }
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_text(&row, "kind", tz_kind_name(r->kind));
    status_hex(&row, "site", r->site);
    status_text(&row, "thread", path_thread_name(r->thread));
    status_key(&row, "sector");
    status_append_char(&row, klass == WORLD_KEY_CREATED ? 'c' : klass == WORLD_KEY_SAVED ? 's' : '-');
    status_append_text(&row, ":");
    status_append_hex64(&row, sector);
    status_key(&row, "pos");
    status_append_hex_digits(&row, r->position[0], 8);
    status_append_text(&row, ",");
    status_append_hex_digits(&row, r->position[1], 8);
    status_append_text(&row, ",");
    status_append_hex_digits(&row, r->position[2], 8);
    status_hex64(&row, "zone", r->zone);
    status_uint(&row, "active", r->active);
    status_uint(&row, "n", r->n);
    status_hex64(&row, "set", r->set);
    status_uint(&row, "draws", r->draws);
    return status_end(&row);
}

/* ---- Zones of other code not active yet (without the record) ---- */

/* The zones that other code's create=1 requests made, not active yet. A create=1 request for the same
 * sector and position gets that zone, not a second one (other_same=). The table holds a reference to each,
 * so a zone in it is alive; an entry goes when its zone is active, after TZ_PENDING_TICKS ticks, or at the
 * stop. Used when the record is off: the Linux gate, or a session without it. */
static void tz_pending_enter(void) {
    while (InterlockedCompareExchange(&tz_pending_lock, 1, 0)) {
    }
}
static void tz_pending_leave(void) {
    InterlockedExchange(&tz_pending_lock, 0);
}
/* 1: *out is the zone made before for this cell and not active yet, with a reference for the caller. */
static int tz_pending_take(void *sector, const void *position, int64_t *out) {
    uint64_t runtime = 0;
    uint32_t at[3];
    int64_t gone[TZ_PENDING];
    unsigned n = 0;
    int taken = 0;
    if (tz_mode != TZ_ORDER || !out || !sector || !read_local((unsigned char *)sector + 8, &runtime, 8) ||
        !runtime || !read_local(position, at, 12)) {
        return 0;
    }
    tz_pending_enter();
    for (unsigned i = 0; i < TZ_PENDING; i++) {
        tz_pending_t *p = &tz_pending[i];
        if (!p->zone) {
            continue;
        }
        if (tz_active_view((const unsigned char *)p->zone) || stats.issued - p->tick > TZ_PENDING_TICKS) {
            gone[n++] = p->zone;
            memset(p, 0, sizeof(*p));
            continue;
        }
        if (!taken && p->sector == runtime && !memcmp(p->position, at, 12)) {
            tz_addref((unsigned char *)p->zone);
            *out = p->zone;
            taken = 1;
        }
    }
    tz_pending_leave();
    for (unsigned i = 0; i < n; i++) {
        tz_release_ref(&gone[i]);
    }
    return taken;
}
static void tz_pending_add(void *sector, const void *position, int64_t zone) {
    uint64_t runtime = 0;
    uint32_t at[3];
    int64_t gone = 0;
    if (tz_mode != TZ_ORDER || !zone || !sector || !read_local((unsigned char *)sector + 8, &runtime, 8) ||
        !runtime || !read_local(position, at, 12)) {
        return;
    }
    tz_pending_enter();
    tz_pending_t *slot = NULL, *oldest = &tz_pending[0];
    int known = 0;
    for (unsigned i = 0; i < TZ_PENDING; i++) {
        tz_pending_t *p = &tz_pending[i];
        if (p->zone == zone) {
            known = 1;
        }
        if (!p->zone) {
            if (!slot) {
                slot = p;
            }
        } else if (p->tick < oldest->tick || !oldest->zone) {
            oldest = p;
        }
    }
    if (!known) {
        if (!slot) {
            slot = oldest;
            gone = slot->zone;
            InterlockedIncrement64(&tz_pending_evicted);
        } /* full: the oldest one goes (counted) */
        tz_addref((unsigned char *)zone);
        slot->zone = zone;
        slot->sector = runtime;
        slot->tick = stats.issued;
        memcpy(slot->position, at, 12);
    }
    tz_pending_leave();
    if (gone) {
        tz_release_ref(&gone);
    }
}
static void tz_pending_clear(void) {
    int64_t gone[TZ_PENDING];
    unsigned n = 0;
    tz_pending_enter();
    for (unsigned i = 0; i < TZ_PENDING; i++) {
        if (tz_pending[i].zone) {
            gone[n++] = tz_pending[i].zone;
            memset(&tz_pending[i], 0, sizeof(tz_pending[i]));
        }
    }
    tz_pending_leave();
    for (unsigned i = 0; i < n; i++) {
        tz_release_ref(&gone[i]);
    }
}

#include "determinism/navigation/tempzone_order/c_kept_record.h"
#include "determinism/navigation/tempzone_order/c_kept_slot.h"
#include "determinism/navigation/tempzone_order/c_kept_hook.h"

/* ---- Status ---- */

static int tz_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_text(&row, "mode", tz_mode == TZ_ORDER ? "order" : tz_mode == TZ_OBSERVE ? "observe" : "off");
    status_int(&row, "installed", tz_installed);
    status_u64(&row, "passes", tz_passes);
    status_u64(&row, "blocks", tz_blocks);
    status_u64(&row, "open", tz_opens);
    status_u64(&row, "cleared", tz_cleared);
    status_u64(&row, "granted", tz_granted);
    status_u64(&row, "stored", tz_stored);
    status_u64(&row, "found", tz_found);
    status_u64(&row, "waits", tz_waits);
    status_u64(&row, "overflow", tz_overflow);
    status_u64(&row, "gone", tz_gone);
    status_u64(&row, "requests", tz_requests);
    status_u64(&row, "max", tz_max);
    status_i64(&row, "finds", tz_finds);
    status_i64(&row, "misses", tz_misses);
    status_i64(&row, "creates", tz_creates);
    status_i64(&row, "unblocked", tz_unblocked);
    status_i64(&row, "other_creates", tz_other_creates);
    status_i64(&row, "other_made", tz_other_made);
    status_i64(&row, "other_in_pass", tz_other_in_pass);
    status_i64(&row, "outside", tz_outside);
    status_u64(&row, "drew", tz_drew);
    status_u64(&row, "unmapped", tz_unmapped);
    status_i64(&row, "rows", tz_rows);
    status_int(&row, "restored", tz_restored);
    status_text(&row, "stage", tz_stage);
    status_i64(&row, "failures", tz_failures);
    status_i64(&row, "other_same", tz_other_same);
    status_i64(&row, "pending_evicted", tz_pending_evicted);
    status_int(&row, "live", tz_live);
    status_u64(&row, "live_checks", tz_live_checks);
    status_u64(&row, "live_covered", tz_live_covered);
    status_u64(&row, "live_kinds", tz_live_kinds);
    status_u64(&row, "live_early", tz_live_early);
    status_int(&row, "near", tz_near);
    status_i64(&row, "near_asks", tz_near_asks);
    if (!status_fits(&row)) {
        return 0;
    }
    /* native_gate_tempzone_record: the first unsynced request (tick, stack), the region thread's waits. */
    LONG64 waits = 0, wait_max_us = 0;
    tz_record_platform_waits(&waits, &wait_max_us);
    char stack[TZ_UNSYNCED_FRAMES * 9 + 1] = "-";
    for (unsigned i = 0, at = 0; i < tz_unsynced_depth && i < TZ_UNSYNCED_FRAMES; i++) {
        const int w = snprintf(stack + at, sizeof(stack) - at, "%s%x", i ? "," : "", tz_unsynced_stack[i]);
        if (w <= 0 || (size_t)w >= sizeof(stack) - at) {
            break;
        }
        at += (unsigned)w;
    }
    status_int(&row, "record", tz_record);
    status_i64(&row, "rec_live", tz_rec_live);
    status_i64(&row, "rec_kinds", tz_rec_kinds);
    status_uint(&row, "rec_held", tz_rec_held);
    status_uint(&row, "rec_max", tz_rec_max);
    status_i64(&row, "rec_dropped", tz_rec_dropped);
    status_i64(&row, "rec_sweeps", tz_rec_sweeps);
    status_i64(&row, "rec_unsynced", tz_rec_unsynced);
    status_key(&row, "unsynced_at");
    status_append_u64(&row, tz_unsynced_tick);
    status_append_text(&row, ":");
    status_append_text(&row, stack);
    status_i64(&row, "rec_timeout", tz_rec_timeout);
    status_u64(&row, "timeout_at", tz_timeout_tick);
    status_i64(&row, "rec_waits", waits);
    status_i64(&row, "rec_wait_max_us", wait_max_us);
    status_i64(&row, "rec_named", tz_rec_named);
    status_i64(&row, "rec_nameless", tz_rec_nameless);
    status_i64(&row, "rec_owned", tz_rec_owned);
    if (!status_fits(&row)) {
        return 0;
    }
    return status_length(&row);
}
#else
#include "determinism/navigation/tempzone_order/rust.h"
#endif
