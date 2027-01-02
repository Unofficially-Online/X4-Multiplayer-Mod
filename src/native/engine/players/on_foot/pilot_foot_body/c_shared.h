/* Pilot foot body, part: the state of the parts (transport, doors, agent, people) that they write and this
 * module's status row reads; C-declared while those parts are C (also with pilot_foot_body in Rust). */
#include "diagnostics/status_builder.h" /* this C row writer stays in the all-Rust DLL too */

/* ---- The parts' state, declared here for the status row ---- */

/* players/on_foot/pilot_foot_transport.h: a slot's travel by X4's transporter. */
static int pftr_installed;
typedef struct {
    volatile LONG64 noted, carried, skipped, idle, rest_carries, rested, last;
} pftr_counts;
static pftr_counts pftr_travel;
#define pftr_notes pftr_travel.noted
#define pftr_carried pftr_travel.carried
#define pftr_skipped pftr_travel.skipped
#define pftr_idle pftr_travel.idle
#define pftr_rest_carries pftr_travel.rest_carries
#define pftr_rested pftr_travel.rested
#define pftr_rest_last pftr_travel.last
static void pftr_install(int on);
/* Its booth doors held closed during a carry (status booth_door=): the switch (X4LS_BOOTH_DOORS=0 restores the
 * old door pass), the last tick a press's locked door is held, the doors pass's answers it held and those of a
 * door that was closing. Written by the transport's install, the press (presentation/ui/menus/ui_compslot/
 * c_kept_booth.h) and the doors' presence test (players/on_foot/pilot_foot_doors.h). */
static int pftr_doors_on = 1;
static uint64_t pftr_door_until;
static volatile LONG64 pftr_door_hits, pftr_door_closing;
/* players/on_foot/pilot_foot_doors.h: X4's doors open for a walking slot as for its own player. */
static struct {
    int installed;
    int lock_installed;
    volatile LONG64 lock_updates, lock_changed, lock_faults;
    volatile LONG64 asks, slot_asks, opened, other_room, too_far, early;
    int nobody_installed; /* pilot_foot_doors/c_kept_nobody.h */
    volatile LONG64 nobody_asks, nobody_held;
} pfdoor_counts;
#define pfnobody_installed pfdoor_counts.nobody_installed
#define pfnobody_asks pfdoor_counts.nobody_asks
#define pfnobody_held pfdoor_counts.nobody_held
#define pfdoor_installed pfdoor_counts.installed
#define pflock_installed pfdoor_counts.lock_installed
#define pflock_updates pfdoor_counts.lock_updates
#define pflock_changed pfdoor_counts.lock_changed
#define pflock_faults pfdoor_counts.lock_faults
#define pfdoor_asks pfdoor_counts.asks
#define pfdoor_slot_asks pfdoor_counts.slot_asks
#define pfdoor_opened pfdoor_counts.opened
#define pfdoor_other_room pfdoor_counts.other_room
#define pfdoor_far pfdoor_counts.too_far
#define pfdoor_early pfdoor_counts.early /* answered yes for somebody on their way (pilot_foot_doors/ahead.h) */
static void pfdoor_install(int on);
/* players/on_foot/pilot_foot_agent.h: a slot's player keeps its own crowd agent. */
static int pfagent_installed;
static volatile LONG64 pfagent_checks, pfagent_kept, pfagent_stale, pfagent_foreign, pfagent_removed,
        pfagent_none, pfagent_faults;
static void pfagent_install(int on);
/* players/on_foot/pilot_foot_people.h: people have their click body while any slot walks. */
static int pfppl_installed;
static volatile LONG64 pfppl_changes;
static volatile unsigned char pfppl_cell;
static void pfppl_install(int on);

/* Last observed floor and held room, with the last mismatch kept for the stock status row. */
typedef struct {
    unsigned char *floor, *held;
    int same_room;
    uint64_t none, same, other, tick, floor_id, room_id, ship_id, held_id;
} pfground_slot;
static pfground_slot pfground[PILOT_SLOTS + 1];

static void pfground_change(unsigned k, unsigned char *floor, unsigned char *held, uint64_t room,
                            uint64_t mine) {
    pfground_slot *g = &pfground[k];
    g->floor = floor;
    g->held = held;
    g->same_room = room && room == mine;
    if (!g->same_room) {
        g->tick = stats.issued;
        g->room_id = room;
        g->held_id = mine;
        if (!x4_component_read_runtime_id_at(floor, &g->floor_id, 8)) {
            g->floor_id = 0;
        }
    }
}
static int pfground_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_append_text(&row, " ground=");
    int any = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS && status_fits(&row); ++k) {
        const pfground_slot *g = &pfground[k];
        if (!g->none && !g->same && !g->other) {
            continue;
        }
        any = 1;
        status_append_uint(&row, k);
        status_append_text(&row, ":");
        status_append_u64(&row, g->none);
        status_append_text(&row, "/");
        status_append_u64(&row, g->same);
        status_append_text(&row, "/");
        status_append_u64(&row, g->other);
        if (g->tick) {
            status_append_text(&row, ":");
            status_append_u64(&row, g->tick);
            const uint64_t ids[] = {g->floor_id, g->room_id, g->ship_id, g->held_id};
            for (unsigned i = 0; i < 4; ++i) {
                status_append_text(&row, ":");
                status_append_hex_u64(&row, ids[i]);
            }
        }
        status_append_text(&row, ",");
    }
    if (!any) {
        status_append_text(&row, "-");
    }
    return status_end(&row);
}
