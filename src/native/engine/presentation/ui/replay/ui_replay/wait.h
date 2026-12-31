/* UI replay, part: a section that waits (sector sharing, the rule 'near'; perf/sector_owner/clicks_wait.rs says
 * why and for how long). A player's place that one PC works out is the same everywhere only for what its owner
 * has just told. So a section that does something there leaves its tick, on every client, and comes back in a
 * later one, the same on every client, before the world moves again: what Lua runs in the frame in which the
 * owner's records were done, what runs natively at the head of the next tick. The sections of one player keep
 * their order: behind one that waits all others wait, and one comes back a tick. Without sharing nothing waits.
 * Limit: with 32 waiting the next one runs at once, before them, the same on every client (line_full in the
 * status row, 0 in a sound game). */

#ifndef X4MP_RUST_UI_REPLAY /* this part's C; the Rust twin of the replay has no waiting sections yet */
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_click_waits(uint32_t slot); /* 1: the slot's sections wait now */
extern uint64_t x4sown_click_begin(uint32_t slot, uint64_t tick, const unsigned char *bytes,
                                   size_t length); /* its number; 0: no room */
extern int32_t x4sown_click_take(uint64_t number, uint64_t tick); /* 1: it runs in this tick */
#else
static int32_t x4sown_click_waits(uint32_t slot) {
    (void)slot;
    return 0;
}
static uint64_t x4sown_click_begin(uint32_t slot, uint64_t tick, const unsigned char *bytes, size_t length) {
    (void)slot;
    (void)tick;
    (void)bytes;
    (void)length;
    return 0;
}
static int32_t x4sown_click_take(uint64_t number, uint64_t tick) {
    (void)number;
    (void)tick;
    return 1;
}
#endif
/* Tests: in place of the three. */
static struct {
    int32_t (*waits)(uint32_t);
    uint64_t (*begin)(uint32_t, uint64_t, const unsigned char *, size_t);
    int32_t (*take)(uint64_t, uint64_t);
} uirep_wait_fn = {x4sown_click_waits, x4sown_click_begin, x4sown_click_take};

#define UIREP_LINE 32u /* sections of one player that wait, at most */
static struct {
    uint64_t number[UIREP_LINE];
    uirep_staged section[UIREP_LINE];
    unsigned first, count;
    uirep_staged due; /* the one that runs in its tick */
} uirep_line[PILOT_SLOTS];
/* Sections that found no room in the line, and ran at once: none should. The same on every client. */
static volatile LONG64 uirep_line_full;

static void uirep_line_reset(void) {
    memset(uirep_line, 0, sizeof(uirep_line));
}
/* A call that takes, makes or finds something in the world around the player; the others set their own ship. */
static int uirep_call_acts(unsigned hook) {
    switch (hook) {
        case UIREP_H_QUICKDOCK:
        case UIREP_H_DOCKAT:
        case UIREP_H_DOCKREASON:
        case UIREP_H_UNDOCK:
        case UIREP_H_LAUNCH_LASERTOWER:
        case UIREP_H_LAUNCH_MINE:
        case UIREP_H_LAUNCH_NAVBEACON:
        case UIREP_H_LAUNCH_PROBE:
        case UIREP_H_LAUNCH_SATELLITE:
        case UIREP_H_ACTIVATE:
        case UIREP_H_SELF_DESTRUCT:
        case UIREP_H_DROP_CARGO:
        case UIREP_H_SCAN_START:
            return 1;
        default:
            return 0;
    }
}
/* What a PC tells of its own player by itself, every few steps, as events of the mission op, by the first byte:
 * what the player's things are and what is seen of them (players/factions/players_property), where the player
 * is, the ship's hull, hold and fittings (players/slots: pilot_places, ship_health, ship_hold, ship_fittings).
 * Nobody clicked. It holds for the step it was made in, names nothing that has to be told first, and is made to
 * be done when it comes. MEASURED (test-meets-0510, 3,700 steps, nobody clicked): 645 of them waited like
 * clicks, 24 steps as a mean, each with a piece of the ship over the line, and one was always under way. A trade
 * that is over (0x47), a lost ship and a player in a suit (0x43, 0x44) do something: they wait as before. */
static int uirep_told_by_itself(unsigned kind) {
    switch (kind) {
        case 0x40u:
        case 0x41u:
        case 0x42u:
        case 0x45u:
        case 0x46u:
        case 0x48u:
            return 1;
        default:
            return 0;
    }
}
/* The section does something with the world: travel mode, a target, the ship's own settings and the faction's
 * do not, nor what a PC tells by itself. */
static int uirep_section_acts(const uirep_staged *e) {
    unsigned count = e->bytes[3], at = UIREP_HEAD;
    for (unsigned i = 0; i < count; i++) {
        switch (e->bytes[at]) {
            case UIREP_OP_ACTIVITY_START:
            case UIREP_OP_ACTIVITY_STOP:
            case UIREP_OP_TARGET_SET:
            case UIREP_OP_TARGET_CLEAR:
            case UIREP_OP_LUA_GLOBAL:
            case UIPEV_OP:
            case UIFAC_OP_PART:
                break;
            case UIREP_OP_CALL:
                if (uirep_call_acts(e->bytes[at + 2])) {
                    return 1;
                }
                break;
            case UIREP_OP_MISSION:
                if (!e->bytes[at + 1] || !uirep_told_by_itself(e->bytes[at + 2])) {
                    return 1;
                }
                break;
            default:
                return 1;
        }
        at += 2u + e->bytes[at + 1];
    }
    return 0;
}
/* The section slot k has staged for this tick, or NULL. */
static uirep_staged *uirep_arrived(unsigned k, uint64_t tick) {
    uirep_staged *e = &uirep_ring[k - 1][tick % UIREP_RING];
    return e->present && e->tick == tick ? e : NULL;
}
/* What slot k does in this tick: the section that came out of the line, else the one that arrived; NULL: none. */
static uirep_staged *uirep_section_now(unsigned k, uint64_t tick) {
    uirep_staged *due = &uirep_line[k - 1].due;
    return due->present && due->tick == tick ? due : uirep_arrived(k, tick);
}
static int uirep_has_native(const uirep_staged *e); /* frame.h */
/* The first of slot k's line comes out when it may run and nothing else of that slot does in this tick.
 * `native`: at the head of the tick, for a section with a native part; else in Lua's frame, for the others. */
static void uirep_line_out(unsigned k, uint64_t tick, int native) {
    __typeof__(uirep_line[0]) *line = &uirep_line[k - 1];
    const uirep_staged *first = &line->section[line->first];
    if (!line->count || uirep_section_now(k, tick) || uirep_has_native(first) != native ||
        !uirep_wait_fn.take(line->number[line->first], tick)) {
        return;
    }
    line->due = *first;
    line->due.tick = tick;
    line->first = (line->first + 1u) % UIREP_LINE;
    line->count--;
}
/* At the head of each tick, before slot k's section runs: the one that arrived goes to the end of the line when
 * it has to wait or others do. */
static void uirep_line_in(unsigned k, uint64_t tick) {
    __typeof__(uirep_line[0]) *line = &uirep_line[k - 1];
    uirep_staged *e = uirep_arrived(k, tick);
    line->due.present = 0;
    if (e && (line->count || (uirep_section_acts(e) && uirep_wait_fn.waits(k)))) {
        const uint64_t number =
                line->count < UIREP_LINE ? uirep_wait_fn.begin(k, tick, e->bytes, e->length) : 0;
        if (number) {
            const unsigned at = (line->first + line->count++) % UIREP_LINE;
            line->number[at] = number;
            line->section[at] = *e;
            e->present = 0;
        } else {
            InterlockedIncrement64(&uirep_line_full);
        }
    }
}
#endif /* X4MP_RUST_UI_REPLAY */
