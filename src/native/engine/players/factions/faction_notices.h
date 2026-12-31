/* Faction notices: a company notice about player k's ship, or its own company's object, goes to player k.
 * X4 asks "is it the player faction's" and posts the notice on the universe's player: player 1.
 * Here each question records the object and slot; each post goes to that slot's player, scripts first.
 * Turn on: native_gate_faction_notices (on by default; needs native_gate_shared_listeners); with
 * native_gate_company_attacked (on by default) "is under attack" for an own company's objects too.
 * Limits: off in mixed Windows/Linux games (no Linux twin). Posts without a question stay player 1's.
 * History: docs/native/history/faction_notices.md */

#ifndef X4MP_RUST_FACTION_NOTICES /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Each question site and each post site calls a stub on a page of ours near the image. A question gives X4's
 * answer and records the object on the thread; in factions mode an object of slot k's own company is answered
 * yes and slot k recorded. A post takes the latest yes of its own questions: slot k's ship or company means
 * player k. An immediate post on player k first goes to the scripts nobody owns, inside slot k's scope, then
 * X4 posts it on player k. A due post is forwarded later by the event order in slot k's scope. */

/* Entry points (Lua method in players/factions/lua/faction_notices_lua.h; other callers named).
 *   fnot_arm()                          gate.faction_notices(1, attacked): the probe at the session's start, after
 *                                       gate.shared_listeners(1), before the first tick
 *   fnot_restore()                      core/gate.c, the stop: every site back to X4's
 *   fnot_overlaps(source, bytes), fnot_unpatch_copy(source, copy, bytes)
 *                                       core/gate.c's pin readers: other modules' pins read X4's bytes
 *   fnot_status(out, capacity)          players/missions/mission_owners.h: a part of mpp_status's row
 *   fnot_q0..fnot_q19, fnot_p0..fnot_p17
 *                                       called by X4 through the stub page: the questions and the posts */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_faction_notices      on by default; needs native_gate_shared_listeners; off in mixed games
 *   native_gate_company_attacked     on by default; needs native_gate_faction_notices; off: that one is X4's
 *   Stop reason: none. A refused arming logs an ERROR line and company notices stay the universe player's.
 *   Status: fnot_status, part of mpp_status's row; tools read its fields by position:
 *   " notices=installed/asked/posted/moved/forwarded/unscoped/company/crossed/away attacked=on/moved/aside". */

/* ---- The X4 sites ---- */
#include "players/factions/faction_notices/types.h"
#include "players/factions/faction_notices/c_shared.h" /* the sites' tables, the records (tests read them) */

/* ---- State ---- */

/* Install state (frame thread, at arming and the stop); fnot_stage is the last step or why it failed. */
static int fnot_installed, fnot_pins_checked, fnot_attacked_on;
static unsigned char *fnot_page;
static const char *fnot_stage = "off";
/* Counters of the status row (any thread, interlocked). */
static volatile LONG64 fnot_asked, fnot_posted, fnot_moved, fnot_forwarded, fnot_unscoped,
        fnot_company_answers, fnot_crossed, fnot_away, fnot_attacked, fnot_aside;
/* tests: an object's true owner, X4's player faction cell, X4's post, and the scope-and-forward step */
static void *(*fnot_owner_test)(void *object);
#include "players/factions/faction_notices/c_shared_cell.h" /* the tests' cell (nested volatile) */
static void (*fnot_post_test)(unsigned char *target, unsigned char *event, double time,
                              unsigned char immediate);
static void (*fnot_told_test)(unsigned k, unsigned char *event, double time);

/* ---- Questions ---- */

/* An object's true owner. */
static void *fnot_owner_of(void *object) {
    return fnot_owner_test ? fnot_owner_test(object) : uitrade_owner(object);
}
/* Slot k (2..N) whose own company `owner` is (persistent company faction, pilot ship, or seated ship), 0 none. */
static unsigned fnot_company(void *owner) {
    if (!owner) {
        return 0;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!fnot_owner_test) {
            void *const faction = uitrade_slot_faction(k);
            if (faction && faction == owner) {
                return k;
            }
        }
        unsigned char *ship = k <= pilot_slot_count ? pilot_slots[k - 1].object : NULL;
        if (!fnot_owner_test && ship &&
            (pilot_slots[k - 1].dead ||
             (pilot_slots[k - 1].runtime && uirep_component(pilot_slots[k - 1].runtime) != ship))) {
            ship = NULL;
        }
        if (ship && fnot_owner_of(ship) == owner) {
            return k;
        }
        unsigned char *seat = pslots[k].ship;
        if (!fnot_owner_test && seat &&
            (!pslots[k].seated || (pslots[k].runtime && uirep_component(pslots[k].runtime) != seat))) {
            seat = NULL;
        }
        if (seat && seat != ship && fnot_owner_of(seat) == owner) {
            return k;
        }
    }
    return 0;
}
/* Records what question q saw on this thread. */
static void fnot_note(unsigned q, unsigned char *object, unsigned company, int yes) {
    fnot_record *const r = &fnot_records[q];
    r->object = object;
    r->company = company;
    r->yes = (unsigned char)(yes != 0);
    r->seq = ++fnot_seq;
    InterlockedIncrement64(&fnot_asked);
}
/* The company question q answers for (slot k), 0 none; the attacked object's with its switch on, while slot k has a
 * player (its post would go to player 1) and on the frame thread only (its post elsewhere would stay player 1's: counted
 * as aside). */
static unsigned fnot_answer(unsigned q, void *owner) {
    if (!fnot_questions[q].answer || (q == FNOT_ATTACKED && !fnot_attacked_on)) {
        return 0;
    }
    const unsigned company = fnot_company(owner);
    if (q == FNOT_ATTACKED && company && !pslots[company].player) {
        return 0;
    }
    if (q == FNOT_ATTACKED && company && GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&fnot_aside);
        return 0;
    }
    return company;
}
/* An inline question: X4's owner, or X4's player faction of the moment for slot k's company. */
static void *fnot_owner(unsigned q, void *object) {
    if (!object) {
        return NULL;
    }
    void *const owner = fnot_owner_of(object);
    void *volatile *const cell = fnot_cell_test ? fnot_cell_test() : uitrade_player_faction();
    void *const now = cell ? *cell : NULL;
    const unsigned company =
            owner && now && owner != now ? fnot_answer(q, owner) : 0u;
    fnot_note(q, (unsigned char *)object, company, (owner && owner == now) || company);
    if (company) {
        InterlockedIncrement64(&fnot_company_answers);
        return now;
    }
    return owner;
}
/* A question as a call: yes when X4 says so, or for slot k's company. */
static unsigned char fnot_is_players(unsigned q, void *object) {
    if (!object) {
        return 0;
    }
    void *const owner = fnot_owner_of(object);
    void *volatile *const cell = fnot_cell_test ? fnot_cell_test() : uitrade_player_faction();
    void *const now = cell ? *cell : NULL;
    const unsigned company =
            owner && now && owner != now ? fnot_answer(q, owner) : 0u;
    const int yes = (owner && owner == now) || company;
    fnot_note(q, (unsigned char *)object, company, yes);
    if (company) {
        InterlockedIncrement64(&fnot_company_answers);
    }
    return (unsigned char)yes;
}

/* ---- Posts ---- */

/* The slot (1..N) whose ship the object is: its pilot ship, or the ship its player sits in, not one they gave away (the
 * notice is its new owner's); 0 none. */
static unsigned fnot_ship_slot(const unsigned char *object) {
    if (!object) {
        return 0;
    }
    if (pilot_slot_count >= 1 && pilot_slots[0].object == object && !uitrade_ship_given(1, object)) {
        return 1;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].player && ((pslots[k].ship && pslots[k].ship == object) ||
                                 (k <= pilot_slot_count && pilot_slots[k - 1].object == object)) &&
            !uitrade_ship_given(k, object)) {
            return k;
        }
    }
    return 0;
}
/* X4's own post on target. */
static void fnot_x4_post(unsigned char *target, unsigned char *event, double time, unsigned char immediate) {
    if (fnot_post_test) {
        fnot_post_test(target, event, time, immediate);
        return;
    }
    ((void (*)(void *, void *, double, unsigned char))(void *)(X4P(FNOT_POST_EVENT)))(target, event, time,
                                                                                      immediate);
}
/* X4 keeps this event for later (its flag says only that it may go at once: a finished trade has it and a time one
 * second ahead), and its queue tells the scripts nobody owns then, in slot j's scope: while its player is seated and
 * the deliveries are ours (pvehk_deliver_enter). The tests: a time above 0 is ahead. */
static int fnot_told_later(unsigned j, double time) {
    double now = 0.0;
    const int ahead = fnot_post_test ? time > 0.0 : !(pnat_time_tls(&now) && time < now + 0.0001);
    return ahead && pslots[j].seated && pvehk_events_more;
}
/* Post p: the latest yes of its questions says whose notice it is; then X4's post on that player.
 * Off the frame thread X4's post is unchanged. */
static void fnot_post(unsigned p, unsigned char *source, unsigned char *event, double time,
                      unsigned char immediate) {
    const fnot_post_site *const s = &fnot_posts[p];
    const fnot_record *best = NULL;
    for (unsigned i = s->first; i < (unsigned)s->first + s->count; i++) {
        if (fnot_records[i].yes && (!best || (int32_t)(fnot_records[i].seq - best->seq) > 0)) {
            best = &fnot_records[i];
        }
    }
    unsigned char *const object = best ? best->object : NULL;
    const unsigned company = best ? best->company : 0u;
    for (unsigned i = s->first; i < (unsigned)s->first + s->count; i++) {
        fnot_records[i].yes = 0;
    }
    InterlockedIncrement64(&fnot_posted);
    if (!event || !source || GetCurrentThreadId() != ui_thread) {
        if (event && (object || company)) {
            InterlockedIncrement64(&fnot_away);
        }
        fnot_x4_post(source, event, time, immediate);
        return;
    }
    /* An attacked object: its own company's player; the shared company's (coop) stays X4's post. */
    unsigned k = p == FNOT_ATTACKED_POST ? 0u : fnot_ship_slot(object);
    if (!k) {
        k = company;
    }
    /* Player 1's ship inside another slot's scope: X4's, as it was. */
    if (k == 1 && pslot_p1 && source != pslot_p1) {
        InterlockedIncrement64(&fnot_crossed);
        fnot_x4_post(source, event, time, immediate);
        return;
    }
    unsigned char *target = source;
    if (k >= 2 && k <= PILOT_SLOTS && pslots[k].player) {
        target = pslots[k].player;
    }
    if (target != source) {
        InterlockedIncrement64(&fnot_moved);
        if (p == FNOT_ATTACKED_POST) {
            InterlockedIncrement64(&fnot_attacked);
        }
    }
    unsigned j = 0;
    for (unsigned i = 2; i <= PILOT_SLOTS && !j; i++) {
        if (pslots[i].player && pslots[i].player == target) {
            j = i;
        }
    }
    if (!j || !immediate || fnot_told_later(j, time)) {
        fnot_x4_post(target, event, time, immediate);
        return;
    }
    /* At once on player j, or later with nobody seated there: the scripts nobody owns first, in slot j's scope with its faction. */
    if (fnot_told_test) {
        fnot_told_test(j, event, time);
        InterlockedIncrement64(&fnot_forwarded);
        fnot_x4_post(target, event, time, immediate);
        return;
    }
    const int entered = pstk_scope_slot == j ? 0 : pslot_enter(j);
    int faction = 0;
    if (pstk_scope_slot == j) {
        faction = mpp_faction_enter(j);
        pvehk_forward(j, event, time);
        InterlockedIncrement64(&fnot_forwarded);
    } else {
        InterlockedIncrement64(&fnot_unscoped);
    }
    fnot_x4_post(target, event, time, immediate);
    if (faction) {
        mpp_faction_leave(j);
    }
    if (entered) {
        (void)pslot_leave(j);
    }
}

/* ---- One function per site, for its stub ---- */

#define FNOT_I(i)                             \
    static unsigned char fnot_q##i(void *o) { \
        return fnot_is_players(i, o);         \
    }
#define FNOT_Q(i)                     \
    static void *fnot_q##i(void *o) { \
        return fnot_owner(i, o);      \
    }
#define FNOT_P(i)                                                                            \
    static void fnot_p##i(unsigned char *s, unsigned char *e, double t, unsigned char now) { \
        fnot_post(i, s, e, t, now);                                                          \
    }
FNOT_I(0)
FNOT_I(1)
FNOT_Q(2)
FNOT_Q(3)
FNOT_Q(4)
FNOT_Q(5)
FNOT_Q(6)
FNOT_Q(7)
FNOT_Q(8)
FNOT_Q(9)
FNOT_Q(10)
FNOT_Q(11)
FNOT_Q(12)
FNOT_Q(13)
FNOT_Q(14)
FNOT_Q(15)
FNOT_Q(16)
FNOT_Q(17)
FNOT_Q(18)
FNOT_Q(19)
FNOT_P(0)
FNOT_P(1)
FNOT_P(2)
FNOT_P(3)
FNOT_P(4)
FNOT_P(5)
FNOT_P(6)
FNOT_P(7)
FNOT_P(8)
FNOT_P(9)
FNOT_P(10)
FNOT_P(11)
FNOT_P(12)
FNOT_P(13)
FNOT_P(14)
FNOT_P(15)
FNOT_P(16)
FNOT_P(17)
#undef FNOT_I
#undef FNOT_Q
#undef FNOT_P
#include "players/factions/faction_notices/c_kept.h" /* the stub targets (tests read them) */
_Static_assert(FNOT_QUESTIONS == 20 && FNOT_POSTS == 18, "one function per site");

/* ---- Site bytes ---- */

/* Site i (questions first, then posts): its address and length. */
static unsigned fnot_site_rva(unsigned i) {
    return i < FNOT_QUESTIONS ? fnot_questions[i].rva : fnot_posts[i - FNOT_QUESTIONS].rva;
}
static unsigned fnot_site_size(unsigned i) {
    return i < FNOT_QUESTIONS && !fnot_questions[i].call ? 6u : 5u;
}
/* A site's bytes: X4's (0) or the call of its stub (1), a nop to the end of an inline question. */
static void fnot_site_bytes(unsigned i, int ours, unsigned char out[6]) {
    const unsigned rva = fnot_site_rva(i);
    if (i < FNOT_QUESTIONS && !fnot_questions[i].call && !ours) {
        memcpy(out, fnot_inline_original, 6);
        return;
    }
    const unsigned char *const to =
            ours ? fnot_page + FNOT_STUB * i : X4P(i < FNOT_QUESTIONS ? FNOT_IS_PLAYERS : FNOT_POST_EVENT);
    const int32_t rel = (int32_t)((intptr_t)to - (intptr_t)(X4P(rva) + 5));
    out[0] = 0xe8;
    memcpy(out + 1, &rel, 4);
    out[5] = 0x90;
}
/* Site i crosses a 16-byte block, so it cannot be swapped by compare-and-swap. */
static int fnot_crossing(unsigned i) {
    const unsigned rva = fnot_site_rva(i);
    return ((rva + fnot_site_size(i) - 1u) & ~15u) != (rva & ~15u);
}
/* 0 every site X4's, 1 every site ours, -1 anything else. */
static int fnot_state(void) {
    unsigned char now[6], want[6];
    int all[2] = {1, 1};
    for (unsigned i = 0; i < FNOT_SITES; i++) {
        /* The raw bytes: read_local shows X4's while the sites are ours. */
        memcpy(now, X4P(fnot_site_rva(i)), fnot_site_size(i));
        for (int ours = 0; ours <= 1; ours++) {
            if (ours && !fnot_page) {
                all[1] = 0;
                continue;
            }
            fnot_site_bytes(i, ours, want);
            if (memcmp(now, want, fnot_site_size(i))) {
                all[ours] = 0;
            }
        }
    }
    return all[0] ? 0 : all[1] ? 1 : -1;
}

/* ---- Pins and the stub page ---- */

/* Every post's pin holds; checked once. */
static int fnot_pins(void) {
    if (!fnot_pins_checked) {
        fnot_pins_checked = 1;
        for (unsigned i = 0; i < FNOT_POSTS; i++) {
            if (!hash_ok(X4P(fnot_posts[i].pin), fnot_posts[i].pin_size, fnot_posts[i].sha)) {
                fnot_pins_checked = -1;
            }
        }
    }
    return fnot_pins_checked == 1;
}
/* A page within a call's reach of every site. */
static unsigned char *fnot_alloc_page(void) {
    const uintptr_t at = (uintptr_t)(X4P(0x847b70u)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *const p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance),
                                                  FNOT_PAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int reach = 1;
            for (unsigned i = 0; i < FNOT_SITES; i++) {
                const intptr_t d = (intptr_t)p - (intptr_t)(X4P(fnot_site_rva(i)) + 5);
                if (!(d > INT32_MIN + 0x1000 && d < INT32_MAX - 0x1000)) {
                    reach = 0;
                }
            }
            if (reach) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* One stub per site: an absolute jump to its function. */
static void fnot_write_stubs(unsigned char *p) {
    static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
    memset(p, 0xcc, FNOT_STUB * FNOT_SITES);
    for (unsigned i = 0; i < FNOT_SITES; i++) {
        memcpy(p + FNOT_STUB * i, jump, 6);
        memcpy(p + FNOT_STUB * i + 6, &fnot_targets[i], 8);
    }
}
static int fnot_stubs_intact(void) {
    unsigned char want[FNOT_STUB * FNOT_SITES];
    if (!fnot_page) {
        return 0;
    }
    fnot_write_stubs(want);
    return !memcmp(fnot_page, want, sizeof(want));
}

/* ---- Install and restore ---- */

/* A site that crosses a 16-byte block: one write while nothing runs there (the session's start, its stop). */
static int fnot_write_whole(unsigned rva, const unsigned char *expected, const unsigned char *value,
                            unsigned n) {
    unsigned char *const at = X4P(rva);
    DWORD old, ignored;
    if (memcmp(at, expected, n) || !VirtualProtect(at, n, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    memcpy(at, value, n);
    VirtualProtect(at, n, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), at, n);
    return 1;
}
/* Site i from X4's bytes to ours (ours = 1) or back. */
static int fnot_site_swap(unsigned i, int ours) {
    unsigned char from[6], to[6];
    fnot_site_bytes(i, !ours, from);
    fnot_site_bytes(i, ours, to);
    return fnot_crossing(i) ? fnot_write_whole(fnot_site_rva(i), from, to, fnot_site_size(i))
                            : view_cas_bytes(fnot_site_rva(i), from, to, fnot_site_size(i));
}
/* The posts first (reached only through a question's yes), then the questions; one fails: none. */
static int fnot_swap(int ours) {
    if (ours) {
        unsigned done = 0;
        for (; done < FNOT_SITES; done++) {
            if (!fnot_site_swap(FNOT_SITES - 1u - done, 1)) {
                break;
            }
        }
        if (done == FNOT_SITES) {
            return 1;
        }
        while (done--) {
            (void)fnot_site_swap(FNOT_SITES - 1u - done, 0);
        }
        return 0;
    }
    int ok = 1;
    for (unsigned i = 0; i < FNOT_SITES; i++) {
        if (!fnot_site_swap(i, 0)) {
            ok = 0;
        }
    }
    return ok;
}
/* gate.faction_notices(1, attacked): at the session's start, frame thread, before the first tick; needs the shared
 * listeners' forward. 1, or 0 and fnot_stage. */
static int fnot_arm(int attacked) {
    if (fnot_installed) {
        return 1;
    }
    fnot_attacked_on = attacked != 0;
    if (!pnat_base || !pvehk_forward_on) {
        fnot_stage = "forward";
        return 0;
    }
    if (!fnot_pins() || fnot_state() != 0) {
        fnot_stage = "pins";
        return 0;
    }
    if (!fnot_page) {
        fnot_page = fnot_alloc_page();
    }
    DWORD old, ignored;
    if (!fnot_page || !VirtualProtect(fnot_page, FNOT_PAGE, PAGE_READWRITE, &old)) {
        fnot_stage = "page";
        return 0;
    }
    fnot_write_stubs(fnot_page);
    if (!VirtualProtect(fnot_page, FNOT_PAGE, PAGE_EXECUTE_READ, &ignored) || !fnot_stubs_intact()) {
        fnot_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), fnot_page, FNOT_PAGE);
    fnot_asked = fnot_posted = fnot_moved = fnot_forwarded = fnot_unscoped = fnot_company_answers =
            fnot_crossed = fnot_away = fnot_attacked = fnot_aside = 0;
    if (!fnot_swap(1)) {
        fnot_stage = "sites";
        return 0;
    }
    fnot_installed = 1;
    fnot_stage = "armed";
    return 1;
}
/* At stop: every site back (a foreign value is left); the page stays, so a call already past a site returns. */
static void fnot_restore(void) {
    if (!fnot_installed) {
        return;
    }
    if (fnot_state() == 1 && fnot_swap(0)) {
        fnot_installed = 0;
        fnot_stage = "restored";
    }
}

/* ---- Original bytes for other pins ---- */

/* While the sites are ours, another module's pin over one reads X4's own bytes (fp_patch_view in core/gate.c). */
static int fnot_overlaps(const void *source, size_t bytes) {
    const unsigned char *s = source;
    if (!fnot_installed || !image || s + bytes <= image || s >= X4P(0x6fa9000u)) {
        return 0;
    }
    for (unsigned i = 0; i < FNOT_SITES; i++) {
        const unsigned char *p = X4P(fnot_site_rva(i));
        if (p < s + bytes && p + fnot_site_size(i) > s) {
            return 1;
        }
    }
    return 0;
}
/* X4's bytes of our sites into a copy of the range at source. */
static void fnot_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!fnot_overlaps(source, bytes)) {
        return;
    }
    const unsigned char *s = source;
    unsigned char was[6];
    for (unsigned i = 0; i < FNOT_SITES; i++) {
        const unsigned char *p = X4P(fnot_site_rva(i));
        if (!(p < s + bytes && p + fnot_site_size(i) > s)) {
            continue;
        }
        fnot_site_bytes(i, 0, was);
        for (unsigned j = 0; j < fnot_site_size(i); j++) {
            if (p + j >= s && p + j < s + bytes) {
                ((unsigned char *)copy)[p + j - s] = was[j];
            }
        }
    }
}

/* ---- Status ---- */

/* A part of mpp_status's row; the fields are read by position. */
static int fnot_status(char *out, size_t capacity) {
    status_row row = status_continue(out, capacity);
    status_key(&row, "notices");
    status_append_int(&row, fnot_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_asked);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_posted);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_moved);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_forwarded);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_unscoped);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_company_answers);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_crossed);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_away);
    status_key(&row, "attacked");
    status_append_int(&row, fnot_attacked_on);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_attacked);
    status_append_text(&row, "/");
    status_append_i64(&row, fnot_aside);
    return status_end(&row);
}
#else
#include "players/factions/faction_notices/rust.h"
#endif
