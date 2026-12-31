/* Offer discovery: every player discovers mission offers in lockstep, at the same tick on every PC.
 * X4 discovers an offer when a menu lists it: that changes the player's offer memory and raises an MD event
 * on that client only. Menus now only ask; once a second the gate runs X4's own discovery for each player.
 * Turn on: native_gate_offer_discovery (on by default; needs native_gate_missions_per_player).
 * Limits: off in mixed Windows/Linux games (no Linux twin). Found only in its player's space and radius.
 * History: docs/native/history/offer_discovery.md */

#ifndef X4MP_RUST_OFFER_DISCOVERY /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * X4's offer routine is hooked at its entry. Outside the gate's pass it answers "listed" with X4's own checks
 * and changes nothing, so every client's menus list what X4 would. In the slots' pass X4's own routine runs
 * for every offer of slot k or of nobody, inside slot k's scope: the memory and the event are slot k's,
 * at the same tick on every client. A behaviour change: discovery no longer waits for a menu to ask.
 * With sectors shared out (perf/sector_owner) a player is at another place on each PC: there one PC says for
 * all which offers are new to that player, and every PC lets X4 note it in the step of that word
 * (ofd_find_out). */

/* Entry points (Lua method in players/missions/lua/offer_discovery_lua.h; other callers named).
 *   ofd_install()          gate.mpp_discovery(1): the probe, after missions per player
 *   ofd_pass(tick)         players/slots/pilot_slots.h: the slots' pass, frame thread; acts once a second
 *   ofd_find_out(k, id)    perf/sector_owner/come_near: slot k's player finds the offer, on every PC at once
 *   ofd_entry(entry)       called by X4: the hooked entry of the offer routine (offer lists, the map's list)
 *   ofd_restore()          players/missions/mission_owners.h mpp_restore_hook: at the session's end
 *   ofd_status(out, cap)   players/missions/mission_owners.h: the " discovery=" part of the MPP status row */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_offer_discovery       on by default; set off for mixed Windows/Linux games
 *   native_gate_missions_per_player   needed: the slots' scopes and the offers' owners are its
 *   No stop reason: a failed pin or patch leaves it off, and a lost entry stops the pass ("lost").
 *   Status: ofd_status, part of the MPP row; tools parse its keys. */

/* Parts: offer_discovery/types.h (X4's code it uses, its offsets, the entry's head),
 * offer_discovery/c_shared.h (the state and the tests' stand-ins); both C in both builds. */
#include "players/missions/offer_discovery/types.h"
#include "players/missions/offer_discovery/c_shared.h"

/* ---- X4's routine, and its answer without changes ---- */

/* X4's own routine through the trampoline: it changes the memory and posts the event. */
static ofd_fn ofd_original(void) {
    return ofd_original_test ? ofd_original_test : (ofd_fn)(void *)(ofd_page + OFD_TRAMPOLINE);
}
/* X4's player as the routine reads it: the universe's player. */
static unsigned char *ofd_player(void) {
    unsigned char *universe = NULL, *player = NULL;
    if (!read_local(X4P(OFD_UNIVERSE), &universe, 8) || !universe ||
        !read_local(universe + OFD_PLAYER, &player, 8)) {
        return NULL;
    }
    return player;
}
static unsigned ofd_owner(const unsigned char *entry);
/* Which slot's presentation asks now, or 0 in a simulation scope, canonical probe frame, or unbound slot. */
static unsigned ofd_viewer(void) {
    if (pstk_scope_slot || InterlockedCompareExchange(&rid_probe_frame, 0, 0) != 0) {
        return 0u;
    }
    if (InterlockedCompareExchange(&pres_open, 0, 0) != 0) {
        return pres_slot >= 2u && pres_slot <= PILOT_SLOTS ? pres_slot : 0u;
    }
    return stats.slot >= 1u && stats.slot <= PILOT_SLOTS ? (unsigned)stats.slot : 0u;
}
/* The routine's answer without its changes: X4's checks in X4's order, with this client's slot's own owner filter
 * and offer memory during local presentation. */
static unsigned char ofd_listed(unsigned char *entry) {
    uint64_t valid = 0;
    unsigned char *place = NULL;
    if (!entry || !read_local(entry + OFD_ENTRY_VALID, &valid, 8) || !valid) {
        return 0;
    }
    const unsigned viewer = ofd_viewer();
    if (viewer) {
        const unsigned owner = ofd_owner(entry);
        if (owner && owner != viewer) {
            return 0;
        }
    }
    if (read_local(entry + OFD_ENTRY_PLACE, &place, 8) && place) {
        unsigned char *vtable = NULL;
        ofd_class_fn is_class = NULL;
        unsigned char flag = 0;
        if (!read_local(place, &vtable, 8) || !vtable || !read_local(vtable + OFD_IS_CLASS, &is_class, 8) ||
            !is_class) {
            return 0;
        }
        if (is_class(place, OFD_PLACE_CLASS) && (!read_local(place + OFD_FLAG, &flag, 1) || !flag)) {
            return 0;
        }
    }
    if (!(ofd_ancestor_test ? ofd_ancestor_test : (ofd_fn)(void *)(X4P(OFD_ANCESTOR)))(entry)) {
        return 0;
    }
    unsigned char *player = viewer >= 2u && pslots[viewer].player ? pslots[viewer].player : ofd_player();
    if (player) {
        unsigned char *memory = player + OFD_MEMORY, *vtable = NULL;
        ofd_has_fn has = NULL;
        uint64_t id = 0;
        if (read_local(memory, &vtable, 8) && vtable && read_local(vtable + OFD_MEMORY_HAS, &has, 8) && has &&
            read_local(entry, &id, 8) && has(memory, id)) {
            return 1;
        }
    }
    return (ofd_seen_test ? ofd_seen_test : (ofd_fn)(void *)(X4P(OFD_SEEN)))(entry) ? 1 : 0;
}

/* ---- The hook ---- */

/* X4's own routine inside the gate's pass, on its thread; the answer without changes everywhere else. */
static unsigned char ofd_dispatch(unsigned char *entry) {
    if (ofd_depth > 0 && GetCurrentThreadId() == ofd_thread) {
        InterlockedIncrement64(&ofd_own);
        return ofd_original()(entry);
    }
    InterlockedIncrement64(&ofd_asked);
    return ofd_listed(entry);
}
/* The stub's jump lands here: one fixed address for X4's callers. */
__attribute__((noinline)) static unsigned char ofd_entry(void *entry) {
    return ofd_dispatch((unsigned char *)entry);
}
/* Accepted-mission filter for UniverseMapBehavior (0xdd9d00): returns entry when visible to the local
 * viewer (own slot, unowned, or canonical/simulation scope), or NULL to skip a foreign mission's HoloMap
 * markers and InteractMenu componentmissions entries. */
__attribute__((noinline)) static void *ofd_map_mission(void *entry) {
    if (!entry) {
        return NULL;
    }
    const unsigned viewer = ofd_viewer();
    if (viewer) {
        const unsigned owner = ofd_owner((const unsigned char *)entry);
        if (owner && owner != viewer) {
            return NULL;
        }
    }
    return entry;
}

/* ---- The pass ---- */

/* Whose offer this is (lua_mpp_owner's rule, mission_owners/mission_owners_lua.h): the slot of its cue or
 * nearest claimed ancestor, 0 nobody's; ofd_owner_test may answer in its place. */
static unsigned ofd_owner(const unsigned char *entry) {
    uint64_t id = 0;
    if (!read_local(entry, &id, 8) || !id) {
        return 0;
    }
    if (ofd_owner_test) {
        return ofd_owner_test(id);
    }
    return mpp_count || mpp_first_count ? mpp_slot_of(uimis_cue(id)) : 0u;
}
#ifdef X4_RUST_BRIDGE
extern uint32_t x4sown_offer_teller(uint32_t k); /* perf/sector_owner/come_near: as ofd_teller_test */
extern void x4sown_offer_tell(uint32_t k, const uint64_t *ids, uint32_t n);
#else
static uint32_t x4sown_offer_teller(uint32_t k) {
    (void)k;
    return 0;
}
static void x4sown_offer_tell(uint32_t k, const uint64_t *ids, uint32_t n) {
    (void)k;
    (void)ids;
    (void)n;
}
#endif
#define OFD_FOUND_MAX 16u /* offers one pass tells of a player: the next pass, a second later, has the rest */
/* The offer is in the memory of X4's player of now. */
static int ofd_remembered(const unsigned char *entry) {
    unsigned char *player = ofd_player(), *vtable = NULL;
    ofd_has_fn has = NULL;
    uint64_t id = 0;
    return player && read_local(player + OFD_MEMORY, &vtable, 8) && vtable &&
           read_local(vtable + OFD_MEMORY_HAS, &has, 8) && has && read_local(entry, &id, 8) &&
           has(player + OFD_MEMORY, id);
}
/* X4's own routine for every offer the list exports would ask about that is slot k's or nobody's, for X4's
 * player of now (slot k's); 1 when the manager's list could be read. */
static int ofd_discover_all(unsigned char *m, unsigned k) {
    unsigned char *begin = NULL, *end = NULL;
    if (!m || !read_local(m + UIMIS_OFFERS, &begin, 8) || !read_local(m + UIMIS_OFFERS + 8, &end, 8) ||
        !begin || end < begin) {
        return 0;
    }
    const size_t n = (size_t)(end - begin) / UIMIS_OFFER_SIZE;
    if (n > OFD_OFFERS_MAX) {
        return 0;
    }
    const uint32_t teller = ofd_teller_test >= 0 ? (uint32_t)ofd_teller_test : x4sown_offer_teller(k);
    if (teller == 2u) {
        return 1; /* another PC says what is new to this player */
    }
    uint64_t found[OFD_FOUND_MAX];
    unsigned found_n = 0;
    ofd_thread = GetCurrentThreadId();
    ++ofd_depth;
    for (size_t i = 0; i < n; i++) {
        unsigned char *entry = begin + i * UIMIS_OFFER_SIZE, flag = 0;
        if (!read_local(entry + OFD_FLAG, &flag, 1) || flag) {
            continue; /* the list exports skip such an entry */
        }
        const unsigned owner = ofd_owner(entry);
        if (owner && owner != k) {
            continue;
        }
        if (teller == 1u && !ofd_remembered(entry) && ofd_listed(entry)) {
            if (found_n < OFD_FOUND_MAX && read_local(entry, &found[found_n], 8)) {
                ++found_n;
            }
            continue;
        }
        if (ofd_entry(entry)) {
            InterlockedIncrement64(&ofd_listed_count);
        }
    }
    --ofd_depth;
    if (ofd_tell_test) {
        ofd_tell_test(k, found, found_n);
    } else {
        x4sown_offer_tell(k, found, found_n);
    }
    return 1;
}
/* Every PC in the same step: X4 puts offer id into the memory of slot k's player and says that it was
 * discovered, inside that slot's scope: 1 it was new, 0 it was not, -1 nobody was there to find it. */
__attribute__((unused)) static int ofd_find_out(unsigned k, uint64_t id) {
    if (!ofd_installed || !k || k > PILOT_SLOTS) {
        return -1;
    }
    if (k >= 2 && (!pslots[k].player || !(ofd_scope_test ? ofd_scope_test(k, 1) : pslot_enter(k)))) {
        InterlockedIncrement64(&ofd_refused);
        return -1;
    }
    unsigned char *const player = ofd_player();
    const ofd_add_fn add = ofd_add_test ? ofd_add_test : (ofd_add_fn)(void *)(X4P(OFD_ADD));
    const int is_new = player ? add(player, &id, 1) != 0 : -1;
    if (k >= 2) {
        if (ofd_scope_test) {
            ofd_scope_test(k, 0);
        } else {
            pslot_leave(k);
        }
    }
    return is_new;
}
static int ofd_intact(void);
/* The slots' pass at its phase, no scope open: slot 1 as X4's own player, slot k inside its scope.
 * An entry somebody else rewrote stops the pass ("lost"): the menus would change the memory again. */
static void ofd_pass(uint64_t tick) {
    unsigned char *m;
    if (!ofd_installed || !mpp_armed || tick % OFD_PERIOD != OFD_PHASE || pstk_scope_slot ||
        mpp_active_open || pres_open || mpp_a1_open ||
        !(ofd_frame_test >= 0 ? ofd_frame_test : pslot_frame_thread()) ||
        !(m = uimis_manager(UIMIS_MISSION_MANAGER))) {
        return;
    }
    if (!ofd_intact()) {
        ofd_why = "lost";
        return;
    }
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        if (k >= 2 && !pslots[k].player) {
            continue;
        }
        if (k >= 2 && !(ofd_scope_test ? ofd_scope_test(k, 1) : pslot_enter(k))) {
            InterlockedIncrement64(&ofd_refused);
            continue;
        }
        if (ofd_discover_all(m, k)) {
            InterlockedIncrement64(&ofd_passes);
        }
        if (k >= 2) {
            if (ofd_scope_test) {
                ofd_scope_test(k, 0);
            } else {
                pslot_leave(k);
            }
        }
    }
}

/* ---- Install and restore ---- */

/* X4's code as pinned, and the entry's head as the trampoline copies it. */
static int ofd_pins(void) {
    return image && hash_ok(X4P(OFD_FN), OFD_FN_SIZE, OFD_FN_SHA) &&
           !memcmp(X4P(OFD_FN), ofd_head, OFD_HEAD) &&
           hash_ok(X4P(OFD_ANCESTOR), OFD_ANCESTOR_SIZE, OFD_ANCESTOR_SHA) &&
           hash_ok(X4P(OFD_SEEN), OFD_SEEN_SIZE, OFD_SEEN_SHA) &&
           hash_ok(X4P(OFD_ADD), OFD_ADD_SIZE, OFD_ADD_SHA) &&
           hash_ok(X4P(OFD_MAP_LOOP), OFD_MAP_LOOP_SIZE, OFD_MAP_LOOP_SHA) &&
           !memcmp(X4P(OFD_MAP_SITE), ofd_map_head, OFD_MAP_PATCH);
}
/* A page within a 32-bit jump's reach of the routine, for the stub and the trampoline. */
static unsigned char *ofd_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(OFD_FN)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            intptr_t d = (intptr_t)p - (intptr_t)(X4P(OFD_FN));
            if (d > INT32_MIN / 2 && d < INT32_MAX / 2) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* An absolute jump to target at p: mov rax, target; jmp rax (12 bytes). */
static void ofd_abs_jump(unsigned char *p, const void *target) {
    p[0] = 0x48;
    p[1] = 0xb8;
    memcpy(p + 2, &target, 8);
    p[10] = 0xff;
    p[11] = 0xe0;
}
/* Called from OFD_MAP_SITE (lea r15,[rdi+r8]; test r15,r15): sub rsp,0x28; lea rcx,[rdi+r8];
 * mov rax,target; call rax; add rsp,0x28; mov r15,rax; test r15,r15; ret (31 bytes). */
static void ofd_write_map_stub(unsigned char *p, const void *target) {
    static const unsigned char head[10] = {0x48, 0x83, 0xec, 0x28, 0x4a, 0x8d, 0x0c, 0x07, 0x48, 0xb8};
    static const unsigned char tail[13] = {0xff, 0xd0, 0x48, 0x83, 0xc4, 0x28, 0x49,
                                           0x89, 0xc7, 0x4d, 0x85, 0xff, 0xc3};
    memcpy(p, head, sizeof(head));
    memcpy(p + 10, &target, 8);
    memcpy(p + 18, tail, sizeof(tail));
}
/* Points the routine's entry and map mission loop at the page; 1 when both are ours, else 0 and ofd_why. */
static int ofd_install(void) {
    if (ofd_installed) {
        return 1;
    }
    if (!ofd_pins()) {
        ofd_why = "pins";
        return 0;
    }
    if (!ofd_page && !(ofd_page = ofd_alloc_page())) {
        ofd_why = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(ofd_page, 0x1000, PAGE_READWRITE, &old)) {
        ofd_why = "page";
        return 0;
    }
    memset(ofd_page, 0xcc, 0x1000);
    ofd_abs_jump(ofd_page + OFD_STUB, (const void *)ofd_entry);
    memcpy(ofd_page + OFD_TRAMPOLINE, ofd_head, OFD_HEAD);
    ofd_abs_jump(ofd_page + OFD_TRAMPOLINE + OFD_HEAD, X4P(OFD_FN) + OFD_HEAD);
    ofd_write_map_stub(ofd_page + OFD_MAP_STUB, (const void *)ofd_map_mission);
    if (!VirtualProtect(ofd_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        ofd_why = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), ofd_page, 0x1000);
    {
        static const unwind_op_t map_ops[1] = {UNWIND_ALLOC(4, 0x28)};
        if (!unwind_stub_add("offer_discovery map", ofd_page + OFD_MAP_STUB, OFD_MAP_STUB_SIZE, 0, map_ops,
                             1)) {
            ofd_why = "unwind";
            return 0;
        }
    }
    const int32_t rel = (int32_t)((intptr_t)(ofd_page + OFD_STUB) - (intptr_t)(X4P(OFD_FN) + 5));
    ofd_patched[0] = 0xe9;
    memcpy(ofd_patched + 1, &rel, 4);
    const int32_t map_rel = (int32_t)((intptr_t)(ofd_page + OFD_MAP_STUB) - (intptr_t)(X4P(OFD_MAP_SITE) + 5));
    ofd_map_patched[0] = 0xe8;
    memcpy(ofd_map_patched + 1, &map_rel, 4);
    ofd_map_patched[5] = 0x66;
    ofd_map_patched[6] = 0x90;
    ofd_asked = ofd_own = ofd_passes = ofd_listed_count = ofd_refused = 0;
    ofd_depth = 0;
    if (!view_cas_bytes(OFD_FN, ofd_head, ofd_patched, 5)) {
        ofd_why = "entry";
        return 0;
    }
    if (!view_cas_bytes(OFD_MAP_SITE, ofd_map_head, ofd_map_patched, OFD_MAP_PATCH)) {
        view_cas_bytes(OFD_FN, ofd_patched, ofd_head, 5);
        ofd_why = "map";
        return 0;
    }
    ofd_installed = 1;
    ofd_why = "-";
    return 1;
}
/* X4's entries back; ofd_why says "restore" when the bytes were not ours any more. */
static void ofd_restore(void) {
    if (!ofd_installed) {
        return;
    }
    const int ok_fn = view_cas_bytes(OFD_FN, ofd_patched, ofd_head, 5);
    const int ok_map = view_cas_bytes(OFD_MAP_SITE, ofd_map_patched, ofd_map_head, OFD_MAP_PATCH);
    if (ok_fn && ok_map) {
        ofd_installed = 0;
        ofd_why = "off";
    } else {
        ofd_why = "restore";
    }
}
/* 1 while both patched entries are ours (or the hook is off). */
static int ofd_intact(void) {
    return !ofd_installed || (!memcmp(X4P(OFD_FN), ofd_patched, 5) &&
                              !memcmp(X4P(OFD_MAP_SITE), ofd_map_patched, OFD_MAP_PATCH));
}

/* ---- Status ---- */

/* " discovery=installed/asked/own/passes/listed/refused/why", appended to the MPP row. */
static int ofd_status(char *out, size_t cap) {
    status_row row = status_continue(out, cap);
    status_key(&row, "discovery");
    status_append_int(&row, ofd_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, ofd_asked);
    status_append_text(&row, "/");
    status_append_i64(&row, ofd_own);
    status_append_text(&row, "/");
    status_append_i64(&row, ofd_passes);
    status_append_text(&row, "/");
    status_append_i64(&row, ofd_listed_count);
    status_append_text(&row, "/");
    status_append_i64(&row, ofd_refused);
    status_append_text(&row, "/");
    status_append_text(&row, ofd_why);
    return status_length(&row);
}
#else
#include "players/missions/offer_discovery/rust.h"
#endif
