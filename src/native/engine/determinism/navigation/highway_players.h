/* Highway players: every player in a superhighway is that highway's player, as X4 makes its one player.
 * X4 asks "who is the player" for a highway's tube, its scene, its traffic and the highway flight model, and
 * always got slot 1: player 2 entered a highway as traffic, saw no tube, and sat at the entry at 0 m/s.
 * Fifteen of those calls go to a rule: a highway's player is X4's when that ship is in it, else the first
 * player 2..N ship it took. Every input is the simulation's, so all PCs answer alike. Stop reason 237.
 * On in every session: native_gate_highway_players (Windows gate); needs native_gate_view_points.
 * History: docs/native/history/highway_players.md */

#ifndef X4MP_RUST_HIGHWAY_PLAYERS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Each site's call goes to a trampoline on this module's page near the image, which passes the call's context
 * (and the highway) to its rule. The camera and ship kinds answer through an out pointer, the ID kind returns
 * a runtime ID. A highway records its first player 2..N ship at the add slot and forgets it at the remove
 * slot; the record holds while that ship lives and is still in the highway.
 * A ship whose controls a player takes counts as that player's from the take's first moment (hwp_take_begin):
 * the take itself can make the highway's scene, whose first question would else make the ship traffic. One that
 * is traffic already (it hangs in the scene, where the player's controls find no way out) is taken out first, by
 * X4's own call for its one player. X4's change of a player's parent gives the ship they left to the traffic: that call
 * waits until no player is aboard (hwp_hand), and it is left out while a player only leaves the tree, their seat going
 * on, because somebody is on foot (hwp_park). */

/* Entry points (callers in core/gate.c unless named).
 *   hwp_arm()                       gate.highway_players: UI thread, before the snapshot load
 *   hwp_rule_0 .. hwp_rule_14       called by X4 through the trampolines at the fifteen sites, any thread
 *   hwp_take_begin(k, ship), hwp_take_end()   players/slots/pilot_slots: around slot k's take of a ship, UI thread
 *   hwp_park(on)                    players/on_foot/pilot_foot_body, players/slots/pilot_teleport: around a park
 *   hwp_player_left(ship)           players/slots/pilot_death: a parked player goes into their suit, the seat has ended
 *   hwp_check()                     every gate tick: the sites still ours, else stop 237
 *   hwp_uninstall()                 at the stop
 *   hwp_original_view(rva, ...)     determinism/attention/region_camera.h: its pins see X4's bytes
 *   hwp_status(out, capacity)       gate.highway_players_status: the HIGHWAY_PLAYERS row
 * The gate.* methods are in determinism/navigation/lua/highway_players_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_highway_players   on; needs native_gate_view_points
 * Stop reason 237 (HWP_STOP_REASON): a site changed under us.
 * Status HIGHWAY_PLAYERS: calls by kind, answers, the records (live and used entries), why; takes= takes on a
 * highway, freed= ships taken out of its traffic for them, left= ships still in it behind the take and in_scene=
 * players' ships in it now (both 0, else their players cannot leave the highway by hand); hand= 1 the hand-over's
 * site is ours (from the first take or park on), kept_out= ships it kept out of the traffic at a park or because a
 * player is still aboard, given= ships that got there after all, as their last player left them for good while parked
 * (hwp_player_left). */

#include "determinism/navigation/highway_players/types.h"

/* ---- State ---- */

static int hwp_armed, hwp_installed;
#include "determinism/navigation/highway_players/c_shared.h"
static hwp_record hwp_records[HWP_RECORDS];
static SRWLOCK hwp_lock = SRWLOCK_INIT;
static volatile LONG64 hwp_calls[3], hwp_follow, hwp_players, hwp_ids, hwp_recorded_count, hwp_released,
        hwp_full, hwp_no_highway, hwp_stale, hwp_shared;
static volatile LONG64 hwp_takes, hwp_freed, hwp_left;
static unsigned char *volatile hwp_taking_ship; /* slot hwp_taking's take of it is under way (UI thread) */
static volatile LONG hwp_taking;                /* its slot, 0 none */
static volatile LONG64 hwp_camera_local, hwp_last_local_tick = -1;
static volatile LONG hwp_local_mask, hwp_last_local_site = -1;
static volatile uint64_t hwp_last_local_ids[3];
static hwp_fns hwp_fn; /* X4's, or a test's */
static unsigned char *(*hwp_slot_ship)(unsigned k); /* tests; NULL: the seated slot's ship (pslots) */

/* ---- Players and highways ---- */

static unsigned char *hwp_seated_ship(unsigned k) {
    if (k && hwp_taking == (LONG)k) {
        return hwp_taking_ship;
    }
    if (hwp_slot_ship) {
        return hwp_slot_ship(k);
    }
    const pslot_slot *s = &pslots[k];
    return s->seated && s->ship ? s->ship : NULL;
}
static uint64_t hwp_id_of(const unsigned char *p) {
    uint64_t id = 0;
    if (p) {
        read_local(p + 8, &id, 8);
    }
    return id;
}
/* The first U::Highway at p or up its parents; NULL none or unreadable. */
static unsigned char *hwp_highway_of(unsigned char *p) {
    for (unsigned depth = 0; p && depth < HWP_DEPTH; depth++) {
        const unsigned char *vt = NULL;
        if (!read_local(p, &vt, 8)) {
            return NULL;
        }
        if (vt == hwp_fn.highway_vt) {
            return p;
        }
        if (!read_local(p + 0x70, &p, 8)) {
            return NULL;
        }
    }
    return NULL;
}
/* The highway's scene when the ship hangs in it, as its traffic does; NULL: it does not. */
static unsigned char *hwp_scene_of(const unsigned char *ship, unsigned char *highway) {
    unsigned char *parent = NULL, *scene = NULL;
    if (!ship || !highway || !read_local(ship + 0x70, &parent, 8) || !parent) {
        return NULL;
    }
    return read_local(highway + HWP_SCENE, &scene, 8) && parent == scene ? scene : NULL;
}
/* A ship in the highway: its parent is the highway or the highway's scene. */
static int hwp_in(const unsigned char *ship, unsigned char *highway) {
    unsigned char *parent = NULL;
    if (!ship || !highway || !read_local(ship + 0x70, &parent, 8) || !parent) {
        return 0;
    }
    return parent == highway || hwp_scene_of(ship, highway) != NULL;
}
static unsigned hwp_slot_of(const unsigned char *ship) {
    for (unsigned k = 2; ship && k <= PILOT_SLOTS; k++) {
        if (hwp_seated_ship(k) == ship) {
            return k;
        }
    }
    return 0;
}
/* A record holds while its ship is alive (its ID) and still in its highway (header, 3
 * Dec); else it is stale or empty. */
static int hwp_record_live(const hwp_record *r) {
    return r->ship && hwp_id_of(r->ship) == r->id && hwp_in(r->ship, r->highway);
}
/* Under hwp_lock: the highway's recorded player while its record holds, else NULL. */
static unsigned char *hwp_record_of(const unsigned char *highway) {
    for (unsigned i = 0; i < HWP_RECORDS; i++) {
        if (hwp_records[i].highway == highway && hwp_records[i].ship) {
            return hwp_record_live(&hwp_records[i]) ? hwp_records[i].ship : NULL;
        }
    }
    return NULL;
}
static unsigned char *hwp_slot1_ship(void) {
    return pilot_slots[0].dead ? NULL : pilot_slots[0].object;
}

/* Prefer the live simulation ship in slot one, then a recorded or seated rider. */
static unsigned char *hwp_player_of(unsigned char *highway) {
    if (!highway) {
        return NULL;
    }
    unsigned char *first = hwp_slot1_ship();
    if (first && hwp_in(first, highway)) {
        return first;
    }
    AcquireSRWLockShared(&hwp_lock);
    unsigned char *recorded = hwp_record_of(highway);
    ReleaseSRWLockShared(&hwp_lock);
    if (recorded && hwp_in(recorded, highway)) {
        return recorded;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        unsigned char *ship = hwp_seated_ship(k);
        if (ship && hwp_in(ship, highway)) {
            return ship;
        }
    }
    return NULL;
}

/* ---- A highway's record of its player ---- */

/* Slot 129 / 701 (add): the asked slot ship becomes the highway's player when it
 * has none; 1 = it is its player. */
static int hwp_record_add(unsigned char *highway, unsigned char *ship) {
    int is = 0;
    AcquireSRWLockExclusive(&hwp_lock);
    unsigned char *recorded = hwp_record_of(highway);
    if (recorded == ship) {
        is = 1;
    } else if (!recorded) {
        unsigned free_at = HWP_RECORDS;
        for (unsigned i = 0; i < HWP_RECORDS; i++) {
            if (hwp_records[i].highway == highway) {
                free_at = i;
                break;
            } /* this highway's own entry (stale: no live record) */
            if (free_at == HWP_RECORDS && !hwp_record_live(&hwp_records[i])) {
                free_at = i; /* empty, or stale: its ship left */
            }
        }
        if (free_at < HWP_RECORDS) {
            if (hwp_records[free_at].ship) {
                InterlockedIncrement64(&hwp_stale);
            }
            hwp_records[free_at].highway = highway;
            hwp_records[free_at].ship = ship;
            hwp_records[free_at].id = hwp_id_of(ship);
            is = 1;
            InterlockedIncrement64(&hwp_recorded_count);
        } else {
            InterlockedIncrement64(&hwp_full);
        }
    }
    ReleaseSRWLockExclusive(&hwp_lock);
    return is;
}
/* Slot 130 (remove): 1 = the leaving ship was the highway's player (the record goes). */
static int hwp_record_remove(unsigned char *highway, unsigned char *ship) {
    int was = 0;
    AcquireSRWLockExclusive(&hwp_lock);
    for (unsigned i = 0; i < HWP_RECORDS; i++) {
        if (hwp_records[i].highway == highway && hwp_records[i].ship == ship) {
            memset(&hwp_records[i], 0, sizeof(hwp_records[i]));
            was = 1;
            InterlockedIncrement64(&hwp_released);
        }
    }
    ReleaseSRWLockExclusive(&hwp_lock);
    return was;
}

/* ---- The rules ---- */

/* X4 takes the scene of the highway down: its level is below 8 already, and every ship is let out of the scene first. Each
 * asks at once whether the scene's player is in the highway, and would go back into the scene if so. X4's one player never
 * is by then. But where sectors are shared out a PC no longer looks at a player whose sector another PC works out, and that
 * one flies in the highway still. */
static int hwp_scene_ends(unsigned i, const unsigned char *highway) {
    int32_t level = HWP_SCENE_LEVEL;
    return i == HWP_SITE_IN_SCENE && read_local(highway + X4_OFF_COMPONENT_ATTENTION, &level, 4) &&
           level < HWP_SCENE_LEVEL;
}

static unsigned char *hwp_context_highway(const hwp_site *s, unsigned char *ctx) {
    if (s->ctx == HWP_CTX_CONTROLLER && ctx && !x4_movement_controller_read_owner_at(ctx, &ctx, 8)) {
        return NULL;
    }
    return hwp_highway_of(ctx);
}
/* The camera and ship kinds: out in rdx, the context in r8, the highway in r9 (add, remove). */
static void hwp_note_local(unsigned i, unsigned char *highway, unsigned char *native, unsigned char *player) {
    unsigned char *seen = native && hwp_in(native, highway) ? native : NULL;
    if (seen != player) {
        InterlockedIncrement64(&hwp_camera_local);
        InterlockedOr(&hwp_local_mask, (LONG)(1u << i));
        hwp_last_local_ids[0] = hwp_id_of(highway);
        hwp_last_local_ids[1] = hwp_id_of(seen);
        hwp_last_local_ids[2] = hwp_id_of(player);
        InterlockedExchange(&hwp_last_local_site, (LONG)i);
        InterlockedExchange64(&hwp_last_local_tick, (LONG64)stats.issued);
    }
}

static void **hwp_out_rule(unsigned i, void *unused, void **out, unsigned char *ctx, unsigned char *highway) {
    const hwp_site *s = &hwp_sites[i];
    void **answer = (s->kind == HWP_KIND_CAMERA ? hwp_fn.camera : hwp_fn.ship)(unused, out);
    InterlockedIncrement64(&hwp_calls[s->kind]);
    if (!hwp_installed || !out) {
        return answer;
    }
    unsigned char *native = (unsigned char *)*out;
    unsigned char *first = hwp_slot1_ship() ? hwp_slot1_ship() : native;
    if (s->ctx == HWP_CTX_OBJECT || s->ctx == HWP_CTX_CONTROLLER) { /* the player of the context's highway */
        unsigned char *at = hwp_context_highway(s, ctx);
        if (!at) {
            InterlockedIncrement64(&hwp_no_highway);
            *out = first;
            return answer;
        }
        if (hwp_scene_ends(i, at)) {
            *out = NULL;
            return answer;
        }
        unsigned char *player = hwp_player_of(at);
        hwp_note_local(i, at, native, player);
        if (player && player != native) {
            InterlockedIncrement64(&hwp_follow);
        }
        *out = player ? player : first;
        return answer;
    }
    /* "is this ship X4's player's" for a ship that enters / leaves: every slot ship that enters
     * (header: never the scene's traffic), recorded when its highway has no player yet; a leaving
     * one that was the recorded player */
    if (highway) {
        hwp_note_local(i, highway, native && hwp_in(native, highway) ? native : NULL,
                       first && hwp_in(first, highway) ? first : NULL);
    }
    *out = first;
    if (!ctx || ctx == first || !highway || !hwp_slot_of(ctx)) {
        return answer;
    }
    if (s->ctx == HWP_CTX_ADD) {
        if (!(first && hwp_in(first, highway)) && hwp_record_add(highway, ctx)) {
            InterlockedIncrement64(&hwp_players);
        } else {
            InterlockedIncrement64(
                    &hwp_shared); /* beside X4's own player or another slot's recorded one (or the table full) */
        }
        *out = ctx;
    } else if (hwp_record_remove(highway, ctx)) {
        *out = ctx;
        InterlockedIncrement64(&hwp_players);
    }
    return answer;
}
/* The ID kind (rcx X4's, the ship's runtime ID in rdx): that ID when its ship is a slot 2..N
 * ship in a highway (header: every player's flight model is the player's, beside another
 * player in the same highway too). */
static uint64_t hwp_id_rule(unsigned i, void *rcx, uint64_t id) {
    const uint64_t answer = hwp_fn.id(rcx);
    InterlockedIncrement64(&hwp_calls[HWP_KIND_ID]);
    (void)i;
    if (!hwp_installed || !id || id == answer) {
        return answer;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        unsigned char *ship = hwp_seated_ship(k);
        if (!ship || hwp_id_of(ship) != id) {
            continue;
        }
        unsigned char *highway = hwp_highway_of(ship);
        if (highway && hwp_in(ship, highway)) {
            InterlockedIncrement64(&hwp_ids);
            return id;
        }
        return answer;
    }
    return answer;
}
#define HWP_RULE(n)                                                                     \
    static void **hwp_rule_##n(void *a, void **b, unsigned char *c, unsigned char *d) { \
        return hwp_out_rule(n, a, b, c, d);                                             \
    }
HWP_RULE(0)
HWP_RULE(1)
HWP_RULE(2)
HWP_RULE(3)
HWP_RULE(4)
HWP_RULE(5)
HWP_RULE(6)
HWP_RULE(7)
HWP_RULE(8)
HWP_RULE(9)
HWP_RULE(10)
HWP_RULE(11)
HWP_RULE(12)
#undef HWP_RULE
static uint64_t hwp_rule_13(void *a, uint64_t id) {
    return hwp_id_rule(13, a, id);
}
static uint64_t hwp_rule_14(void *a, uint64_t id) {
    return hwp_id_rule(14, a, id);
}
#include "determinism/navigation/highway_players/c_kept.h"

/* ---- A player takes a ship's controls ---- */

/* Before slot k's take of the ship: it counts as slot k's from here on, and it leaves the highway's traffic. 0
 * X4's call failed or the hand-over's site is not X4's. */
static int hwp_take_begin(unsigned k, unsigned char *ship) {
    hwp_taking_ship = ship;
    InterlockedExchange(&hwp_taking, (LONG)k);
    if (hwp_installed && !hwp_hand_install()) {
        return 0;
    }
    unsigned char *highway = hwp_installed ? hwp_highway_of(ship) : NULL;
    if (!hwp_in(ship, highway)) {
        return 1;
    }
    InterlockedIncrement64(&hwp_takes);
    unsigned char *scene = hwp_scene_of(ship, highway);
    if (!scene) {
        return 1;
    }
    InterlockedIncrement64(&hwp_freed);
    return hwp_free_ship(scene, ship);
}
/* Behind the take, done or not. */
static void hwp_take_end(void) {
    unsigned char *ship = hwp_taking_ship;
    if (hwp_installed && hwp_scene_of(ship, hwp_highway_of(ship))) {
        InterlockedIncrement64(&hwp_left);
    }
    InterlockedExchange(&hwp_taking, 0);
    hwp_taking_ship = NULL;
}

/* ---- Status ---- */

/* live= the records that hold now, entries= the table's used entries (live or stale), of HWP_RECORDS. */
static int hwp_status(char *out, size_t capacity) {
    unsigned live = 0, entries = 0, in_scene = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        unsigned char *ship = hwp_seated_ship(k);
        in_scene += hwp_installed && hwp_scene_of(ship, hwp_highway_of(ship)) != NULL;
    }
    AcquireSRWLockShared(&hwp_lock);
    for (unsigned i = 0; i < HWP_RECORDS; i++) {
        if (hwp_records[i].ship) {
            entries++;
            live += hwp_record_live(&hwp_records[i]) != 0;
        }
    }
    ReleaseSRWLockShared(&hwp_lock);
    status_row row = status_begin(out, capacity);
    status_int(&row, "installed", hwp_installed);
    status_key(&row, "calls");
    status_append_i64(&row, hwp_calls[0]);
    status_append_text(&row, "/");
    status_append_i64(&row, hwp_calls[1]);
    status_append_text(&row, "/");
    status_append_i64(&row, hwp_calls[2]);
    status_i64(&row, "follow", hwp_follow);
    status_i64(&row, "players", hwp_players);
    status_i64(&row, "ids", hwp_ids);
    status_i64(&row, "recorded", hwp_recorded_count);
    status_i64(&row, "released", hwp_released);
    status_i64(&row, "stale", hwp_stale);
    status_i64(&row, "shared", hwp_shared);
    status_i64(&row, "takes", hwp_takes);
    status_i64(&row, "freed", hwp_freed);
    status_i64(&row, "left", hwp_left);
    status_uint(&row, "in_scene", in_scene);
    status_int(&row, "hand", hwp_hand_installed);
    status_i64(&row, "kept_out", hwp_kept_out);
    status_i64(&row, "given", hwp_given);
    status_uint(&row, "live", live);
    status_key(&row, "entries");
    status_append_uint(&row, entries);
    status_append_text(&row, "/");
    status_append_uint(&row, HWP_RECORDS);
    status_i64(&row, "table_full", hwp_full);
    status_i64(&row, "no_highway", hwp_no_highway);
    status_key(&row, "camera_local");
    status_append_i64(&row, hwp_camera_local);
    status_append_text(&row, "/");
    status_append_hex_u64(&row, (uint32_t)hwp_local_mask);
    status_key(&row, "last_local");
    status_append_int(&row, (int)hwp_last_local_site);
    for (unsigned i = 0; i < 3; ++i) {
        status_append_text(&row, ":");
        status_append_hex_u64(&row, hwp_last_local_ids[i]);
    }
    status_append_text(&row, "@");
    status_append_i64(&row, hwp_last_local_tick);
    status_text(&row, "why", hwp_why);
    status_text(&row, "check", hwp_check_why);
    return status_end(&row);
}
#else
#include "determinism/navigation/highway_players/rust.h"
#endif
