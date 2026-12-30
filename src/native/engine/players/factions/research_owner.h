/* Research owner: research and blueprints belong to a faction (shared in coop, own in factions mode).
 * X4 keeps one library in its one player object; every slot has a player object with its own library.
 * Here the right library is swapped into X4's player for a scope; a production module credits its slot.
 * Turn on: native_gate_research_per_faction (on by default; needs native_gate_missions_per_player).
 * Limits: swaps never nest. A refused arming stops the session: research would go to nobody.
 * History: docs/native/history/research_owner.md */

#ifndef X4MP_RUST_RESEARCH_OWNER /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * X4 code reads the library of the universe's player: slot k's player inside slot k's scope, player 1's
 * elsewhere. For a scope the two players' library vectors are exchanged, and exchanged back when it closes.
 * A production module of a slot's own faction is answered "the player faction's" at its four owner
 * questions; the call after each is given that slot's player. Library notices of a slot with its own
 * faction reach only that slot's own cues. */

/* Entry points (Lua methods in players/factions/lua/research_owner_lua.h; other callers named).
 *   rsch_arm()                        gate.research_per_faction(1): the probe, before the first tick, after
 *                                      the stock slots armed
 *   rsch_restore()                     presentation/ui/replay/ui_replay.h: the restore at the session's end
 *   rsch_known_arm()                   gate.research_known(1): after rsch_arm, before the first tick
 *   rsch_diplomacy_arm()               gate.research_diplomacy(1): after rsch_arm, before the first tick
 *   rsch_status(out, capacity)         gate.research_status(): the status row
 *   rsch_receipt(out, capacity)        gate.research_receipt(): the receipt's part, probe's frame
 *   rsch_read(k, ...), rsch_read_blueprints(k, ...)
 *                                      gate.research_list(k): slot k's lists, probe's frame
 *   rsch_slot_enter(k), rsch_slot_leave(k)
 *                                      players/slots/pilot_slots.h: slot k's own scope opens and closes
 *   rsch_view_enter(k), rsch_view_leave(k)
 *                                      where player 1 stands for slot k: players/slots/pilot_present.h,
 *                                      faction_present.h, presentation/ui/menus/ui_trade.h
 *   rsch_event_private(k, type)        players/slots/pilot_death.h: an event on slot k's player, in its scope
 *   rsch_owner_hook, rsch_post_hook, rsch_knows_hook, rsch_add_hook
 *                                      called by X4 through the stub page, in a production module's update */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_research_per_faction    on by default; needs native_gate_missions_per_player
 *   native_gate_research_known          the researchables list goes with the library; needs the one above
 *   native_gate_diplomacy_company       influence and diplomacy agents go with it too; needs the first one
 *   Stop reason: none of its own; the probe asserts on a refused arming, which stops the session.
 *   Status: rsch_status, one row; rsch_why says what refused arming. Receipt: rsch_receipt, "RSCH_2:...". */

/* ---- The X4 facts ---- */

#include "players/factions/research_owner/types.h"
/* owner: the owner question's call; use: the call after it that takes the universe's player */
static const struct {
    unsigned owner, use, target, kind;
} rsch_sites[RSCH_SITES] = {{0x762423u, 0x7624bfu, RSCH_POST, RSCH_USE_POST}, /* production started */
                            {0x762525u, 0x762592u, RSCH_KNOWS, RSCH_USE_KNOWS}, /* is the item known */
                            {0x762a4bu, 0x762aacu, RSCH_ADD, RSCH_USE_ADD}, /* a finished research */
                            {0x762e05u, 0x762e9fu, RSCH_POST, RSCH_USE_POST}, /* production finished */
                            {0x763cafu, 0x763d3fu, RSCH_POST, RSCH_USE_POST}}; /* production cancelled */

/* ---- State (frame thread; the counters are interlocked) ---- */

/* Arming and install: the stub page and the bytes of the ten sites. */
static int rsch_armed, rsch_installed;
static const char *rsch_why = "-";
static unsigned char *rsch_page;
static unsigned char rsch_owner_original[RSCH_SITES][6], rsch_owner_patched[RSCH_SITES][6],
        rsch_use_original[RSCH_SITES][5], rsch_use_patched[RSCH_SITES][5];
static unsigned rsch_open; /* the slot whose library and player 1's are exchanged now, 0 none */
static unsigned
        rsch_pending; /* between an owner question and the call after it: the slot whose module it is */
static unsigned char
        rsch_kind[PILOT_SLOTS + 1]; /* the last known: a slot without a ship has no faction to ask */
/* The researchables list is exchanged with the library (native_gate_research_known); why it is not. */
static int rsch_known;
static const char *rsch_known_why = "off";
/* Influence and diplomacy agents are exchanged with it (native_gate_diplomacy_company); why they are not. */
static int rsch_diplomacy;
static const char *rsch_diplomacy_why = "off";
static volatile LONG64 rsch_exchanges, rsch_nested, rsch_finishes, rsch_credited, rsch_told, rsch_asked,
        rsch_unscoped, rsch_lost, rsch_offthread, rsch_private;

/* ---- Library notices stay the faction's ---- */

#include "players/factions/research_owner/c_shared.h" /* the notices' getters and types (tests read them) */
static int rsch_notices_ok;
/* Each getter reads "return type" in X4's code; else the notices are forwarded as before. */
static int rsch_notices_check(const unsigned char *image) {
    for (unsigned i = 0; i < RSCH_NOTICES; i++) {
        unsigned char code[6];
        const unsigned type = rsch_notices[i].type;
        const unsigned char want[6] = {0xb8,
                                       (unsigned char)type,
                                       (unsigned char)(type >> 8),
                                       (unsigned char)(type >> 16),
                                       (unsigned char)(type >> 24),
                                       0xc3};
        if (!image || !read_local(X4P(rsch_notices[i].getter), code, 6) || memcmp(code, want, 6)) {
            return 0;
        }
    }
    return 1;
}
/* The last credited research, for the status row. */
static unsigned rsch_last_slot;
static char rsch_last_ware[48] = "-";

/* ---- Players, factions and scopes ---- */

/* tests replace these: the players, a slot's faction, X4's own player faction, slot k's scope */
static unsigned char *rsch_player_native(unsigned k) {
    return k == 1 ? pslot_p1 : k >= 2 && k <= PILOT_SLOTS ? pslots[k].player : NULL;
}
static void *rsch_faction_native(unsigned k) {
    return uitrade_slot_faction(k);
}
static void *rsch_canonical_native(void) {
    if (uitrade_scope_open) {
        return uitrade_scope_saved; /* a replayed call's faction scope holds a slot's now */
    }
    if (mpp_faction_open) {
        return mpp_faction_saved; /* a mission scope too */
    }
    if (fpres_open) {
        return fpres_canonical; /* and client k's presentation (players/factions/faction_present.h) */
    }
    if (fpres_sim_slot) {
        return fpres_sim_saved; /* and the update of a container of a slot's own faction */
    }
    return pnat_base ? *uitrade_player_faction() : NULL;
}
static int rsch_scope_enter_native(unsigned k) {
    return !pstk_scope_slot && pslot_enter(k);
}
static void rsch_scope_leave_native(unsigned k) {
    if (pstk_scope_slot == k) {
        (void)pslot_leave(k);
    }
}
static unsigned char *(*rsch_player)(unsigned) = rsch_player_native;
static void *(*rsch_faction)(unsigned) = rsch_faction_native;
static void *(*rsch_canonical)(void) = rsch_canonical_native;
static int (*rsch_scope_enter)(unsigned) = rsch_scope_enter_native;
static void (*rsch_scope_leave)(unsigned) = rsch_scope_leave_native;

/* Slot k's faction is its own (RSCH_OWN) or X4's player faction (RSCH_SHARED); unreadable: the last known. */
static unsigned rsch_kind_of(unsigned k) {
    if (k < 2 || k > PILOT_SLOTS) {
        return RSCH_UNKNOWN;
    }
    void *faction = rsch_faction(k), *canonical = rsch_canonical();
    if (faction && canonical) {
        rsch_kind[k] = faction != canonical ? RSCH_OWN : RSCH_SHARED;
    }
    return rsch_kind[k];
}
/* pvehk_forward asks: an event of this type on slot k's player, inside slot k's scope. 1 = slot k's own cues only. */
static int rsch_event_private(unsigned k, unsigned type) {
    if (!rsch_armed || !rsch_notices_ok || rsch_kind_of(k) != RSCH_OWN) {
        return 0;
    }
    for (unsigned i = 0; i < RSCH_NOTICES; i++) {
        if (rsch_notices[i].type == type) {
            InterlockedIncrement64(&rsch_private);
            return 1;
        }
    }
    return 0;
}

/* ---- Exchanging libraries ---- */

/* What makes a research show. The headquarters' research menu lists a research only when it is known as one of the
 * 'researchables' (Lua IsKnownItem); MD's add_encyclopedia_entry type="researchables" puts it there; both use the
 * universe's player. Inside slot k's own scope that is P_k, so a script run as slot k (a player's Timelines reward,
 * X4LAN_TimelinesP<k>; a plot copy) unhid its research in P_k's list, which no menu reads (measured 15 Dec in a coop
 * save: slot 2's Odachi research unhidden, absent from X4's player's list, never offered). With
 * native_gate_research_known that one list is exchanged with the library in the same scopes: coop, slot k's scope
 * shows the one shared list (X4's player's: saved, carried by a join); factions, client k's menus and replayed calls
 * show slot k's own. */
static void rsch_swap(unsigned char *a, unsigned char *b, unsigned at, unsigned size) {
    unsigned char held[RSCH_LIBRARY_SIZE];
    memcpy(held, a + at, size);
    memcpy(a + at, b + at, size);
    memcpy(b + at, held, size);
}
/* The two players' library vectors (with the switch, their researchables lists too) change places; nothing is
 * copied. */
static void rsch_exchange(unsigned char *a, unsigned char *b) {
    rsch_swap(a, b, RSCH_LIBRARY, RSCH_LIBRARY_SIZE);
    if (rsch_known) {
        rsch_swap(a, b, RSCH_KNOWN_AT, RSCH_KNOWN_VECTOR);
    }
    if (rsch_diplomacy) {
        rsch_swap(a, b, RSCH_INFLUENCE_AT, RSCH_INFLUENCE_SIZE);
        rsch_swap(a, b, RSCH_AGENTS_AT, RSCH_AGENTS_SIZE);
    }
    InterlockedIncrement64(&rsch_exchanges);
}
/* gate.research_known(1): after gate.research_per_faction(1), before the first tick (no scope open). 1 = armed. */
static int rsch_known_arm(void) {
    unsigned char tail[RSCH_KNOWN_READ_TAIL_SIZE];
    if (rsch_known) {
        return 1;
    }
    if (!rsch_armed) {
        rsch_known_why = "library_off";
        return 0;
    }
    if (rsch_open) {
        rsch_known_why = "open";
        return 0;
    }
    if (!read_local(X4P(RSCH_KNOWN_READ + RSCH_KNOWN_READ_TAIL), tail, sizeof(tail)) ||
        memcmp(tail, rsch_known_read_tail, sizeof(tail))) {
        rsch_known_why = "pins";
        return 0;
    }
    const rsch_name name = {"researchables", 13};
    if (((rsch_lookup_fn)(void *)X4P(RSCH_KNOWN_LOOKUP))(name.length, &name) != RSCH_KNOWN_TYPE) {
        rsch_known_why = "type";
        return 0;
    }
    rsch_known = 1;
    rsch_known_why = "-";
    return 1;
}
/* gate.research_diplomacy(1): after gate.research_per_faction(1), before the first tick (no scope open). 1 = armed.
 * An agent hired and influence earned in slot k's own scope would else be P_k's alone, which no page of one shared
 * company reads; and with own companies client k's page would show player 1's. */
static int rsch_diplomacy_arm(void) {
    unsigned char influence[RSCH_INFLUENCE_READ_TAIL_SIZE], agents[RSCH_AGENTS_READ_TAIL_SIZE];
    if (rsch_diplomacy) {
        return 1;
    }
    if (!rsch_armed) {
        rsch_diplomacy_why = "library_off";
    } else if (rsch_open) {
        rsch_diplomacy_why = "open";
    } else if (!read_local(X4P(RSCH_INFLUENCE_READ + RSCH_INFLUENCE_READ_TAIL), influence, sizeof(influence)) ||
               memcmp(influence, rsch_influence_read_tail, sizeof(influence)) ||
               !read_local(X4P(RSCH_AGENTS_READ + RSCH_AGENTS_READ_TAIL), agents, sizeof(agents)) ||
               memcmp(agents, rsch_agents_read_tail, sizeof(agents))) {
        rsch_diplomacy_why = "pins";
    } else {
        rsch_diplomacy = 1;
        rsch_diplomacy_why = "-";
    }
    return rsch_diplomacy;
}
/* Player 1 and slot k's player exchange libraries until rsch_close(k). 1: this call did it. */
static int rsch_open_for(unsigned k) {
    unsigned char *p1 = rsch_player(1), *pk = rsch_player(k);
    if (!rsch_armed || k < 2 || !p1 || !pk || p1 == pk) {
        return 0;
    }
    if (rsch_open) {
        InterlockedIncrement64(&rsch_nested);
        return 0;
    }
    rsch_exchange(p1, pk);
    rsch_open = k;
    return 1;
}
/* The exchange of rsch_open_for(k) back. */
static void rsch_close(unsigned k) {
    unsigned char *p1 = rsch_player(1), *pk = rsch_player(k);
    if (!rsch_open || rsch_open != k) {
        return;
    }
    if (p1 && pk) {
        rsch_exchange(p1, pk);
    }
    rsch_open = 0;
}
/* Slot k's own scope, where the universe's player is slot k's: in coop it shows the one shared library. */
static void rsch_slot_enter(unsigned k) {
    if (rsch_armed && rsch_kind_of(k) == RSCH_SHARED) {
        (void)rsch_open_for(k);
    }
}
static void rsch_slot_leave(unsigned k) {
    if (rsch_armed) {
        rsch_close(k);
    }
}
/* A scope in which X4's own player stands for slot k: client k's presentation, a replayed call's faction
 * scope. In factions mode it shows slot k's library. */
static void rsch_view_enter(unsigned k) {
    if (rsch_armed && rsch_kind_of(k) == RSCH_OWN) {
        (void)rsch_open_for(k);
    }
}
static void rsch_view_leave(unsigned k) {
    if (rsch_armed) {
        rsch_close(k);
    }
}

/* ---- A production module's update ---- */

/* The owner question: owner is the module's, now is X4's player faction as it stands. A module of a slot's
 * own faction answers now and its slot becomes rsch_pending, whatever stands there. */
static void *rsch_finish_owner(void *owner, void *now) {
    rsch_pending = 0;
    InterlockedIncrement64(&rsch_finishes);
    if (!rsch_armed || !owner) {
        return owner;
    }
    if (GetCurrentThreadId() != ui_thread) {
        if (owner != now) {
            InterlockedIncrement64(&rsch_offthread);
        }
        return owner;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (rsch_player(k) && rsch_faction(k) == owner && rsch_kind_of(k) == RSCH_OWN) {
            rsch_pending = k;
            return now;
        }
    }
    return owner; /* X4's own player faction (coop: every slot's), or another faction's module: as X4 has it */
}
/* The owner questions' call: the module's owner through its vtable, then the answer above. */
static void *rsch_owner_hook(void *module) {
    void *owner = ((void *(*)(void *))(*(void ***)module)[RSCH_OWNER_VSLOT])(module);
    return rsch_finish_owner(owner, *uitrade_player_faction());
}
/* The pending slot, once; 0 none. */
static unsigned rsch_take(void) {
    const unsigned k = rsch_pending;
    rsch_pending = 0;
    return k && rsch_player(k) ? k : 0;
}
/* A production event: the slot's player is its source. */
static uint64_t rsch_use_post(rsch_post_fn post, void *source, void *event, double time,
                              unsigned char immediate) {
    const unsigned k = rsch_take();
    if (k) {
        source = rsch_player(k);
        InterlockedIncrement64(&rsch_told);
    }
    return post(source, event, time, immediate);
}
/* The question about an item: asked of the player that holds the slot's library now. */
static uint64_t rsch_use_knows(rsch_knows_fn knows, void *player, void *key) {
    const unsigned k = rsch_take();
    if (k) {
        player = rsch_open == k ? (void *)rsch_player(1) : (void *)rsch_player(k);
        InterlockedIncrement64(&rsch_asked);
    }
    return knows(player, key);
}
/* A finished research: added on the slot's player with its own library in it, inside its scope where one opens. */
static void rsch_finish_add(rsch_add_fn add, void *player, void *ware, double a, double b, double c) {
    const unsigned k = rsch_take();
    if (!k) {
        add(player, ware, a, b, c);
        return;
    }
    const int reopen = rsch_open == k;
    if (reopen) {
        rsch_close(k); /* its library goes back to slot k's player for the add */
    }
    const int scoped =
            !reopen && !rsch_open && rsch_scope_enter(k); /* never inside a call's or a menu's scope */
    if (!scoped) {
        InterlockedIncrement64(&rsch_unscoped);
    }
    add(rsch_player(k), ware, a, b, c);
    if (scoped) {
        rsch_scope_leave(k);
    }
    if (reopen && !rsch_open_for(k)) {
        InterlockedIncrement64(&rsch_lost);
    }
    rsch_last_slot = k;
    sw_ware_id_cap(ware, rsch_last_ware, sizeof(rsch_last_ware));
    InterlockedIncrement64(&rsch_credited);
}
/* The use sites' calls: X4's function, through the rules above. */
/* A cancellation can arrive before the slot's menu changes. Keep the scopes as they stood at PostEvent,
 * before taking the pending owner. Raw return addresses relative to this build are only for diagnosis. */
static struct {
    volatile LONG64 seen;
    rsch_cancel_rec kept[RSCH_CANCEL_KEEP];
} rsch_cancel_history;
#define rsch_cancels rsch_cancel_history.seen
#define rsch_cancel_recs rsch_cancel_history.kept

static int rsch_event_cancelled(const void *event) {
    const uintptr_t vt = event ? x4_read_address((uintptr_t)event) : 0;
    return vt && x4_read_address(vt + sizeof(uintptr_t)) == X4B((uintptr_t)image, RSCH_CANCEL_GETTER);
}

static __attribute__((noinline)) void rsch_cancel_note(void) {
    rsch_cancel_rec *r = &rsch_cancel_recs[(uint64_t)rsch_cancels % RSCH_CANCEL_KEEP];
    memset(r, 0, sizeof(*r));
    r->tick = stats.issued;
    r->scope = pstk_scope_slot;
    r->open = rsch_open;
    r->pending = rsch_pending;
    r->thread = GetCurrentThreadId() == ui_thread ? 'u' : 'o';
    void *frames[RSCH_CANCEL_FRAMES + 6];
    const USHORT got = RtlCaptureStackBackTrace(0, RSCH_CANCEL_FRAMES + 6, frames, NULL);
    unsigned kept = 0;
    for (unsigned i = 0; i < got && kept < RSCH_CANCEL_FRAMES; i++) {
        const uintptr_t offset = X4R(frames[i]); /* 9.00 RVAs; out-of-image frames stay large */
        if (offset && offset < RSCH_IMAGE_LIMIT) {
            r->frames[kept++] = (uint32_t)offset;
        }
    }
    InterlockedIncrement64(&rsch_cancels);
}

static void rsch_cancel_status(status_row *row) {
    const LONG64 n = rsch_cancels;
    status_i64(row, "cancels", n);
    const LONG64 start = n > RSCH_CANCEL_KEEP ? n - RSCH_CANCEL_KEEP : 0;
    for (LONG64 i = start; i < n; i++) {
        const rsch_cancel_rec *r = &rsch_cancel_recs[(uint64_t)i % RSCH_CANCEL_KEEP];
        status_append_text(row, i == start ? " [" : ";");
        status_append_u64(row, r->tick);
        status_append_text(row, "/s");
        status_append_uint(row, r->scope);
        status_append_text(row, "/o");
        status_append_uint(row, r->open);
        status_append_text(row, "/p");
        status_append_uint(row, r->pending);
        status_append_char(row, '/');
        status_append_char(row, (char)r->thread);
        status_append_char(row, '/');
        for (unsigned j = 0; j < RSCH_CANCEL_FRAMES && r->frames[j]; j++) {
            if (j) {
                status_append_char(row, ',');
            }
            status_append_hex(row, r->frames[j]);
        }
    }
    if (n) {
        status_append_char(row, ']');
    }
}

static uint64_t rsch_post_hook(void *source, void *event, double time, unsigned char immediate) {
    if (rsch_event_cancelled(event)) {
        rsch_cancel_note();
    }
    return rsch_use_post((rsch_post_fn)(void *)(X4P(RSCH_POST)), source, event, time, immediate);
}
static uint64_t rsch_knows_hook(void *player, void *key) {
    return rsch_use_knows((rsch_knows_fn)(void *)(X4P(RSCH_KNOWS)), player, key);
}
static void rsch_add_hook(void *player, void *ware, double a, double b, double c) {
    rsch_finish_add((rsch_add_fn)(void *)(X4P(RSCH_ADD)), player, ware, a, b, c);
}

/* ---- Reading a list and the receipt (the probe's frame: no scope is open) ---- */

/* Slot k's list at offset list: its count and an FNV-1a hash of its ware IDs; names, comma-separated. */
static int rsch_read_at(unsigned k, unsigned list, unsigned entry, unsigned *count, uint64_t *hash,
                        char *names, size_t capacity) {
    unsigned char *player = rsch_player(k), *vector[3];
    size_t used = 0;
    if (names && capacity) {
        names[0] = 0;
    }
    *count = 0;
    *hash = 1469598103934665603ULL;
    if (!player || rsch_open || !read_local(player + list, vector, sizeof(vector))) {
        return 0;
    }
    if (!vector[0] && !vector[1]) {
        return 1;
    }
    if (vector[1] < vector[0] || (size_t)(vector[1] - vector[0]) % entry ||
        (size_t)(vector[1] - vector[0]) / entry > RSCH_ENTRIES_MAX) {
        return 0;
    }
    for (unsigned char *e = vector[0]; e < vector[1]; e += entry) {
        void *ware = NULL;
        char id[48];
        if (!read_local(e, &ware, 8)) {
            return 0;
        }
        sw_ware_id_cap(ware, id, sizeof(id));
        for (const char *c = id; *c; c++) {
            *hash = (*hash ^ (unsigned char)*c) * 1099511628211ULL;
        }
        *hash = (*hash ^ 0x2cu) * 1099511628211ULL;
        if (names && used + strlen(id) + 2 < capacity) {
            used += (size_t)snprintf(names + used, capacity - used, "%s%s", used ? "," : "", id);
        }
        ++*count;
    }
    return 1;
}
static int rsch_read(unsigned k, unsigned *count, uint64_t *hash, char *names, size_t capacity) {
    return rsch_read_at(k, RSCH_LIST, RSCH_ENTRY, count, hash, names, capacity);
}
static int rsch_read_blueprints(unsigned k, unsigned *count, uint64_t *hash, char *names, size_t capacity) {
    return rsch_read_at(k, RSCH_BLUEPRINTS, RSCH_BLUEPRINT_ENTRY, count, hash, names, capacity);
}
/* "RSCH_2:<slot>=<research count>.<hash>/<blueprint count>.<hash>;...", once a slot from 2 on has any. */
static size_t rsch_receipt(char *out, size_t capacity) {
    unsigned any = 0;
    if (!rsch_armed || !capacity) {
        return 0;
    }
    out[0] = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS && !any; k++) {
        unsigned n = 0, b = 0;
        uint64_t h;
        if (rsch_player(k) &&
            ((rsch_read(k, &n, &h, NULL, 0) && n) || (rsch_read_blueprints(k, &b, &h, NULL, 0) && b))) {
            any = 1;
        }
    }
    if (!any) {
        return 0;
    }
    status_row row = status_begin(out, capacity);
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        unsigned n, b;
        uint64_t h, bh;
        if (!rsch_player(k)) {
            continue;
        }
        const int readable = rsch_read(k, &n, &h, NULL, 0) && rsch_read_blueprints(k, &b, &bh, NULL, 0);
        status_append_text(&row, status_length(&row) ? ";" : "RSCH_2:");
        status_append_uint(&row, k);
        status_append_text(&row, "=");
        if (readable) {
            status_append_uint(&row, n);
            status_append_text(&row, ".");
            status_append_hex64(&row, h);
            status_append_text(&row, "/");
            status_append_uint(&row, b);
            status_append_text(&row, ".");
            status_append_hex64(&row, bh);
        } else {
            status_append_text(&row, "unreadable");
        }
        if (!status_fits(&row)) { /* every slot whole or no receipt */
            return 0;
        }
    }
    return (size_t)status_length(&row);
}

/* ---- Status ---- */

static size_t rsch_status(char *out, size_t capacity) {
    char kinds[PILOT_SLOTS + 2];
    unsigned n = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (rsch_player(k)) {
            kinds[n++] = rsch_kind[k] == RSCH_OWN ? 'o' : rsch_kind[k] == RSCH_SHARED ? 's' : '?';
        }
    }
    kinds[n] = 0;
    status_row row = status_begin(out, capacity);
    status_text(&row, "research", rsch_armed ? "armed" : "off");
    status_text(&row, "why", rsch_why);
    status_int(&row, "sites", rsch_installed ? (int)(2u * RSCH_SITES) : 0);
    status_text(&row, "kinds", n ? kinds : "-");
    status_i64(&row, "exchanges", rsch_exchanges);
    status_i64(&row, "nested", rsch_nested);
    status_i64(&row, "finishes", rsch_finishes);
    status_i64(&row, "credited", rsch_credited);
    status_i64(&row, "told", rsch_told);
    status_i64(&row, "asked", rsch_asked);
    status_i64(&row, "unscoped", rsch_unscoped);
    status_i64(&row, "lost", rsch_lost);
    status_i64(&row, "offthread", rsch_offthread);
    status_key(&row, "private");
    status_append_text(&row, rsch_notices_ok ? "" : "off/");
    status_append_i64(&row, rsch_private);
    status_text(&row, "known", rsch_known ? "on" : rsch_known_why);
    status_text(&row, "diplomacy", rsch_diplomacy ? "on" : rsch_diplomacy_why);
    status_uint(&row, "open", rsch_open);
    status_key(&row, "last");
    status_append_uint(&row, rsch_last_slot);
    status_append_text(&row, ":");
    status_append_text(&row, rsch_last_ware);
    rsch_cancel_status(&row);
    return (size_t)status_end(&row);
}

/* ---- Install and restore: the ten sites ---- */

/* The regions and functions hold the pinned bytes; each site holds its call, each use reaches its target. */
static int rsch_pins(void) {
    static const unsigned char owner_call[6] = {0xff, 0x90, 0x20, 0x16, 0x00, 0x00};
    if (!hash_ok(X4P(RSCH_REGION), RSCH_REGION_SIZE, RSCH_REGION_SHA) ||
        !hash_ok(X4P(RSCH_CANCEL_REGION), RSCH_CANCEL_REGION_SIZE, RSCH_CANCEL_REGION_SHA) ||
        !hash_ok(X4P(RSCH_ADD), RSCH_ADD_SIZE, RSCH_ADD_SHA) ||
        !hash_ok(X4P(RSCH_HAS), RSCH_HAS_SIZE, RSCH_HAS_SHA) ||
        !hash_ok(X4P(RSCH_FIND_BLUEPRINT), RSCH_FIND_BLUEPRINT_SIZE, RSCH_FIND_BLUEPRINT_SHA) ||
        !hash_ok(X4P(RSCH_KNOWS), RSCH_KNOWS_SIZE, RSCH_KNOWS_SHA) ||
        !hash_ok(X4P(RSCH_POST), RSCH_POST_SIZE, RSCH_POST_SHA)) {
        return 0;
    }
    for (unsigned i = 0; i < RSCH_SITES; i++) {
        unsigned char bytes[5];
        int32_t rel;
        const int first = rsch_sites[i].owner >= RSCH_REGION &&
                          rsch_sites[i].use + 5u <= RSCH_REGION + RSCH_REGION_SIZE;
        const int second = rsch_sites[i].owner >= RSCH_CANCEL_REGION &&
                           rsch_sites[i].use + 5u <= RSCH_CANCEL_REGION + RSCH_CANCEL_REGION_SIZE;
        if ((!first && !second) || memcmp(X4P(rsch_sites[i].owner), owner_call, 6) ||
            !read_local(X4P(rsch_sites[i].use), bytes, 5) || bytes[0] != 0xe8) {
            return 0;
        }
        memcpy(&rel, bytes + 1, 4);
        if (X4REL(rsch_sites[i].use + 5u, rel) != rsch_sites[i].target) {
            return 0;
        }
    }
    return 1;
}
/* One write of a site's bytes; nothing runs in the regions then. */
static int rsch_write(unsigned site, const unsigned char *bytes, unsigned size) {
    unsigned char *at = X4P(site);
    DWORD old, ignored;
    if (!VirtualProtect(at, size, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    memcpy(at, bytes, size);
    VirtualProtect(at, size, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), at, size);
    return 1;
}
/* Our sites go back, the owner questions first: a use site without its question only passes on. */
static int rsch_uninstall(void) {
    int ok = 1;
    if (!rsch_installed) {
        return 1;
    }
    for (unsigned i = 0; i < RSCH_SITES; i++) {
        if (!memcmp(X4P(rsch_sites[i].owner), rsch_owner_patched[i], 6) &&
            !rsch_write(rsch_sites[i].owner, rsch_owner_original[i], 6)) {
            ok = 0;
        }
    }
    for (unsigned i = 0; i < RSCH_SITES; i++) {
        if (!memcmp(X4P(rsch_sites[i].owner), rsch_owner_patched[i], 6)) {
            ok = 0;
        }
    }
    if (!ok) {
        return 0;
    }
    rsch_pending = 0;
    for (unsigned i = 0; i < RSCH_SITES; i++) {
        if (!memcmp(X4P(rsch_sites[i].use), rsch_use_patched[i], 5) &&
            !rsch_write(rsch_sites[i].use, rsch_use_original[i], 5)) {
            ok = 0;
        }
    }
    if (ok) {
        rsch_installed = 0;
    }
    return ok;
}
/* The stub page, then the sites. On the frame thread, which runs the simulation: no call is in the region. */
static int rsch_install(void) {
    DWORD old, ignored;
    static void *const hooks[RSCH_USES] = {(void *)rsch_post_hook, (void *)rsch_knows_hook,
                                           (void *)rsch_add_hook};
    if (rsch_installed) {
        return 1;
    }
    if (GetCurrentThreadId() != ui_thread) {
        rsch_why = "thread";
        return 0;
    }
    if (!rsch_pins()) {
        rsch_why = "pins";
        return 0;
    }
    if (!rsch_page) {
        const uintptr_t at = (uintptr_t)(X4P(RSCH_REGION)) & ~(uintptr_t)65535;
        for (uintptr_t distance = 65536; distance < 0x70000000 && !rsch_page; distance += 65536) {
            for (int sign = -1; sign <= 1 && !rsch_page; sign += 2) {
                unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), 0x1000,
                                                MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
                if (!p) {
                    continue;
                }
                const intptr_t d = (intptr_t)p - (intptr_t)(X4P(RSCH_REGION));
                if (d > INT32_MIN + 0x1000000 && d < INT32_MAX - 0x1000000) {
                    rsch_page = p;
                } else {
                    VirtualFree(p, 0, MEM_RELEASE);
                }
            }
        }
        if (!rsch_page) {
            rsch_why = "page";
            return 0;
        }
    }
    if (!VirtualProtect(rsch_page, 0x1000, PAGE_READWRITE, &old)) {
        rsch_why = "page_protect";
        return 0;
    }
    memset(rsch_page, 0xcc, (1u + RSCH_USES) * RSCH_STUB);
    pview_abs_jump(rsch_page, (void *)rsch_owner_hook);
    for (unsigned u = 0; u < RSCH_USES; u++) {
        pview_abs_jump(rsch_page + (1u + u) * RSCH_STUB, hooks[u]);
    }
    if (!VirtualProtect(rsch_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        rsch_why = "page_protect";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), rsch_page, 0x1000);
    for (unsigned i = 0; i < RSCH_SITES; i++) {
        const int32_t owner = (int32_t)((intptr_t)rsch_page - (intptr_t)(X4P(rsch_sites[i].owner) + 5));
        const int32_t use = (int32_t)((intptr_t)(rsch_page + (1u + rsch_sites[i].kind) * RSCH_STUB) -
                                      (intptr_t)(X4P(rsch_sites[i].use) + 5));
        memcpy(rsch_owner_original[i], X4P(rsch_sites[i].owner), 6);
        memcpy(rsch_use_original[i], X4P(rsch_sites[i].use), 5);
        rsch_owner_patched[i][0] = 0xe8;
        memcpy(rsch_owner_patched[i] + 1, &owner, 4);
        rsch_owner_patched[i][5] = 0x90;
        rsch_use_patched[i][0] = 0xe8;
        memcpy(rsch_use_patched[i] + 1, &use, 4);
    }
    /* Use sites first: with only an owner question in, a slot's module reaches X4's call with X4's player. */
    rsch_installed = 1;
    for (unsigned i = 0; i < RSCH_SITES; i++) {
        if (!rsch_write(rsch_sites[i].use, rsch_use_patched[i], 5)) {
            rsch_why = "site_write";
            (void)rsch_uninstall();
            return 0;
        }
    }
    for (unsigned i = 0; i < RSCH_SITES; i++) {
        if (!rsch_write(rsch_sites[i].owner, rsch_owner_patched[i], 6)) {
            rsch_why = "site_write";
            (void)rsch_uninstall();
            return 0;
        }
    }
    return 1;
}

/* ---- Arming ---- */

/* gate.research_per_faction(1): before the first tick, after the stock slots armed. 1 = armed. */
static int rsch_arm(void) {
    if (rsch_armed) {
        return 1;
    }
    if (!pnat_base) {
        rsch_why = "no_image";
        return 0;
    }
    if (!rsch_install()) {
        return 0;
    }
    rsch_notices_ok = rsch_notices_check(pnat_base);
    rsch_armed = 1;
    rsch_why = "-";
    return 1;
}
/* The session's end (uirep_restore): the calls go back; a library still exchanged goes back first. */
static void rsch_restore(void) {
    if (rsch_open) {
        rsch_close(rsch_open);
    }
    rsch_known = 0;
    rsch_known_why = "off";
    rsch_diplomacy = 0;
    rsch_diplomacy_why = "off";
    rsch_pending = 0;
    if (rsch_armed && rsch_uninstall()) {
        rsch_armed = 0;
    }
}
#else
#include "players/factions/research_owner/rust.h"
#endif
