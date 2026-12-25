/* UI compslot, part: the variable that stays C while the module is in Rust (a core need: a Rust state
 * entry of type uint64_t *, RESHAPE CORE-REQUESTS.md). Included at its old place in classes.h and by
 * rust.h. */
static uint64_t *uics_shadow_vtable; /* the action's own vtable while it points at the shadow */
/* Slot 1's click on the pilot's seat at the apply (c_kept_seat.h). */
#define UICS_SEAT_CLICK 1 /* X4's click as it is */
#define UICS_SEAT_HIDDEN 2 /* X4's click with the NPC pilot hidden from it: it seats the player */
static int uics_seat_way(void);
static int uics_seat_hide(unsigned char *action);
static void uics_seat_unhide(void);

/* Shared ABI for the four pinned engine calls, test doubles and status counters. */
typedef void *uics_part_object;
typedef unsigned char *(*uics_entry_fn)(uics_part_object player, uics_part_object component,
                                        uics_part_object record);
typedef void (*uics_toggle_fn)(uics_part_object player, uics_part_object component, uics_part_object record);
#define PFLIFT_COCKPIT X4_RVA_SHIP_COCKPIT
#define PFLIFT_COCKPIT_SIZE 117u
#define PFLIFT_COCKPIT_SHA "6252c759309065569caed6fbf541bb9ea8dccd2146370adab9cf48e2f49baa0d"
#define PFLIFT_RECENT 1.0
#define PFLIFT_REACH 1.0f
#define PFLIFT_AFTER 0.5
#define PFLIFT_RIDE 8.0
typedef uics_part_object *(*pflift_cockpit_fn)(uics_part_object ship, uics_part_object *out);
typedef struct {
    uint64_t ship_id;
    unsigned char *ship, *room;
    double until;
    float x, z;
    int anchored, move;
} pflift_window;
/* The press, body driver and physics latch share the same simulation time. */
typedef struct {
    pflift_window rides[PILOT_SLOTS + 1];
    uint64_t ground[PILOT_SLOTS + 1];
    double sampled[PILOT_SLOTS + 1];
    struct {
        uics_part_object ship;
        uint64_t id;
    } shapes[PILOT_SLOTS - 1];
    unsigned shape_count;
    volatile LONG64 forced, future, native;
    volatile LONG64 windows, moved, held, ended;
    volatile LONG64 timed, untimed; /* presses that reached the ride: with X4's animation times / without */
    volatile LONG64 floor_used,
            floor_changed; /* X4LS_LIFT_FLOOR: the rider's floor's room taken / not the cockpit */
    volatile LONG64 module_rides, module_missed; /* X4LS_LIFT_MODULE: the presser held in the bay / not */
    const char *why;
    int on, armed, hull_on, floor_on, module_on;
    pflift_cockpit_fn cockpit;
    pftr_relative_fn relative;
} pflift_storage;
static struct {
    int on, wanted, pinned;
    int after_on, update_on, none_tested, none_test;
    volatile LONG64 group_calls, group_rested, update_rested, group_cuts;
    uics_entry_fn lookup[2], entry_test;
    uics_toggle_fn toggle, toggle_test;
    int (*docked_test)(unsigned char *, unsigned char *);
    unsigned char *(*player_test)(unsigned);
    unsigned char *(*record_test)(unsigned char *, const char *);
    volatile LONG64 pressed, toggled, moving, ended, undocked, none, p1;
    pflift_storage lift;
    int door_rest_on; /* X4LS_DOOR_REST (groups_settle.h uics_door_rest) */
    volatile LONG64 door_opened, door_closed, door_busy; /* status door_rest=opened/closed/busy */
} uics_parts = {.wanted = 1, .after_on = 1, .update_on = 1, .lift = {.why = "-", .on = 1, .hull_on = 1}};
#define uics_group_after_on uics_parts.after_on
#define uics_door_rest_on uics_parts.door_rest_on
#define uics_door_opened uics_parts.door_opened
#define uics_door_closed uics_parts.door_closed
#define uics_door_busy uics_parts.door_busy
#define uics_group_update_on uics_parts.update_on
#define uics_group_none_tested uics_parts.none_tested
#define uics_group_none_test uics_parts.none_test
#define uics_group_calls uics_parts.group_calls
#define uics_group_rested uics_parts.group_rested
#define uics_update_rested uics_parts.update_rested
#define uics_group_cuts uics_parts.group_cuts

/* A record, entry or list can become unavailable during an engine callback. */
static int uics_part_read(const unsigned char *source, uics_part_object dest, size_t size) {
    return read_local(source, dest, size);
}

#define uics_parts_on uics_parts.on
#define uics_parts_wanted uics_parts.wanted
#define uics_parts_pinned uics_parts.pinned
#define uics_entry_fns uics_parts.lookup
#define uics_toggle_x4 uics_parts.toggle
#define uics_entry_test uics_parts.entry_test
#define uics_toggle_test uics_parts.toggle_test
#define uics_docked_test uics_parts.docked_test
#define uics_slot_player_test uics_parts.player_test
#define uics_part_record_test uics_parts.record_test
#define uics_part_pressed uics_parts.pressed
#define uics_part_toggled uics_parts.toggled
#define uics_part_moving uics_parts.moving
#define uics_part_ended uics_parts.ended
#define uics_part_undocked uics_parts.undocked
#define uics_part_none uics_parts.none
#define uics_part_p1 uics_parts.p1

#include "presentation/ui/menus/ui_compslot/lift_state.h"

/* Never accept either action until all four functions match this build. */
static void uics_parts_arm(void) {
    pflift_reset();
    pflift_switch_read();
    uics_parts_pinned =
            pnat_base &&
            hash_ok(X4B(pnat_base, UICS_TRIGGER_EXECUTE), UICS_TRIGGER_EXECUTE_SIZE,
                    UICS_TRIGGER_EXECUTE_SHA) &&
            hash_ok(X4B(pnat_base, UICS_PART_TOGGLE), UICS_PART_TOGGLE_SIZE, UICS_PART_TOGGLE_SHA) &&
            hash_ok(X4B(pnat_base, UICS_PART_ENTRY), UICS_PART_ENTRY_SIZE, UICS_PART_ENTRY_SHA) &&
            hash_ok(X4B(pnat_base, UICS_PART_ENTRY_ABOVE), UICS_PART_ENTRY_ABOVE_SIZE,
                    UICS_PART_ENTRY_ABOVE_SHA);
    if (uics_parts_pinned) {
        uics_toggle_x4 = (uics_toggle_fn)(X4B(pnat_base, UICS_PART_TOGGLE));
        uics_entry_fns[0] = (uics_entry_fn)(X4B(pnat_base, UICS_PART_ENTRY));
        uics_entry_fns[1] = (uics_entry_fn)(X4B(pnat_base, UICS_PART_ENTRY_ABOVE));
    }
    uics_parts_on = uics_parts_wanted && uics_parts_pinned;
    uics_group_calls = uics_group_rested = uics_update_rested = uics_group_cuts = 0;
    uics_part_pressed = uics_part_toggled = uics_part_moving = uics_part_ended = uics_part_undocked =
            uics_part_none = uics_part_p1 = 0;
}

static int uics_is_part(uint32_t klass) {
    return klass == UICS_CLASS_TRIGGER || klass == UICS_CLASS_DOOR;
}
