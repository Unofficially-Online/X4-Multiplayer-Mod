/* UI compslot, part: the verdict rows and the module's state. */

static int uics_is_bomb(uint32_t klass) {
    return klass == UICS_CLASS_BOMB_TRIGGER || klass == UICS_CLASS_BOMB_TRIGGER_ALL ||
           klass == UICS_CLASS_BOMB_DEFUSE || klass == UICS_CLASS_BOMB_DETACH;
}
/* A device's on and off, or match speed (header, switches). */
static int uics_is_switch(uint32_t klass) {
    return klass == UICS_CLASS_LASER_TOWER || klass == UICS_CLASS_NAV_BEACON ||
           klass == UICS_CLASS_RESOURCE_PROBE || klass == UICS_CLASS_SATELLITE ||
           klass == UICS_CLASS_SWITCHABLE || klass == UICS_CLASS_MATCH_SPEED;
}
static int uics_slot_performs(uint32_t klass) {
    return uics_is_bomb(klass) || klass == UICS_CLASS_LOCKBOX || uics_is_switch(klass);
}
static const uics_verdict_row uics_verdicts[] = {
        {UICS_CLASS_AIRLOCK, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "CycleAirlockAction"},
        {UICS_CLASS_CONTROL, UICS_SLOT_ONE | UICS_SLOT_OTHERS,
         "ControlPositionAction"}, /* a slot 2..N: a seat in another ship than its own (c_kept_seat.h) */
        {UICS_CLASS_TRANSPORT, UICS_SLOT_ONE | UICS_SLOT_OTHERS,
         "TransportPlayerToTargetAction"}, /* a slot 2..N: a place only (uics_run) */
        {UICS_CLASS_HACK, UICS_SLOT_ONE | UICS_SLOT_OTHERS,
         "HackPanelAction"}, /* the question's Yes only (header, hack) */
        {UICS_CLASS_TELEPORT, UICS_SLOT_ONE | UICS_SLOT_OTHERS,
         "TeleportPlayerTo"}, /* on foot, instant, never the seat (header, go to) */
        {UICS_CLASS_BOMB_TRIGGER, UICS_SLOT_ONE | UICS_SLOT_OTHERS,
         "TriggerBombAction"}, /* a placed bomb's menu: as the */
        {UICS_CLASS_BOMB_TRIGGER_ALL, UICS_SLOT_ONE | UICS_SLOT_OTHERS,
         "TriggerAllBombsAction"}, /* slot's player (uics_run) */
        {UICS_CLASS_BOMB_DEFUSE, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "DefuseBombAction"},
        {UICS_CLASS_BOMB_DETACH, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "DetachBombAction"},
        {UICS_CLASS_TRIGGER, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "TriggerPartAction"},
        {UICS_CLASS_CRATE, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "OpenCrateAction"},
        {UICS_CLASS_LOCKBOX, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "OpenLockboxAction"},
        {UICS_CLASS_DOOR, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "OpenDoorAction"},
        {UICS_CLASS_LASER_TOWER, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "ToggleLaserTowerAction"},
        {UICS_CLASS_NAV_BEACON, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "ToggleNavBeaconAction"},
        {UICS_CLASS_RESOURCE_PROBE, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "ToggleResourceProbeAction"},
        {UICS_CLASS_SATELLITE, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "ToggleSatelliteAction"},
        {UICS_CLASS_SWITCHABLE, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "ToggleSwitchableAction"},
        {UICS_CLASS_MATCH_SPEED, UICS_SLOT_ONE | UICS_SLOT_OTHERS, "ToggleMatchSpeedAction"}};
#define UICS_VERDICTS (sizeof(uics_verdicts) / sizeof(*uics_verdicts))

/* ---- State ---- */

/* The switch, arming and the guard's entries this module claimed: the UI thread at arming. */
static int uics_on, uics_armed;
static unsigned uics_index = UINT_MAX;
static unsigned uics_transport_index = UINT_MAX;
static unsigned uics_action_index = UINT_MAX;
static unsigned uics_hack_index = UINT_MAX;
static unsigned uics_teleport_index = UINT_MAX;
static int uics_hack_pinned;
static int uics_seat_pinned;
/* X4's functions this module calls: set at arming; tests set their own. */
static unsigned char *(*uics_message_fn)(uint32_t);
static uics_message_details *(*uics_details_fn)(uics_message_details *, uint32_t);
static double (*uics_lua_number)(void *L, int index);
static void *(*uics_panel_info_fn)(void *, const void *);
/* A call of ours through the export: its mode and thread, the class the hooks saw and the one expected, the
 * control position of a peeked ControlPositionAction, whether the perform ran, X4's answer to it (a control
 * position's is not kept). Written by the thread that
 * runs uics_call: the UI thread at a capture, the frame thread at an apply. */
static volatile LONG uics_mode;
static DWORD uics_thread;
static uint32_t uics_seen, uics_expected;
static int uics_seen_position;
static int uics_ran, uics_did;
static uint32_t uics_last;
/* Slot 1's seat at the apply: the action's vtable copied with its check answered yes, the action that has the
 * copy, its own vtable. The thread of the apply. */
static uint64_t uics_shadow[1 + UICS_SHADOW_SLOTS];
static unsigned char *uics_shadow_action;
#include "presentation/ui/menus/ui_compslot/c_shared.h"
/* A person clicked on foot, kept for the Lua core's frame: the UI thread. */
static uint64_t uics_talk;
/* Counters of the status row: interlocked. uics_scans counts the deep scan's menu clicks run as X4's own;
 * uics_travels counts slot 1's transports to a place, not a spacesuit. */
static volatile LONG64 uics_captured, uics_refused, uics_applied, uics_stale, uics_passed, uics_peeks,
        uics_faults;
static volatile LONG64 uics_scans;
static volatile LONG64 uics_crate_stale;
static volatile LONG64 uics_crate_applied;
static volatile LONG64 uics_consoles;
static volatile LONG64 uics_seat_whys, uics_seat_picks;
static volatile LONG64 uics_seat_clicks, uics_instant, uics_menus, uics_transports, uics_travels;
static volatile LONG64 uics_goto_captured, uics_goto_refused, uics_goto_applied, uics_goto_stale;
static volatile LONG64 uics_hack_menus, uics_hack_refused, uics_hack_captured, uics_hack_applied,
        uics_hack_stale;
static volatile LONG64 uics_seat_forced, uics_seat_plain;
static volatile LONG64 uics_other_seats;
static volatile LONG64 uics_posts_aboard;
static volatile LONG64 uics_talks, uics_talks_taken;
static volatile LONG64 uics_bomb_applied, uics_bomb_stale;
/* A device or match speed, any slot: done; nothing asked of X4; X4 asked and answered no. */
static volatile LONG64 uics_switch_applied, uics_switch_stale, uics_switch_refused;
/* Test seams: each in place of X4's function or the guard's trampoline when set. */
static int (*uics_lua_original)(void *L); /* tests: in place of the guard's trampoline of PerformAction */
static int (*uics_zone_test)(unsigned char *); /* tests: in place of X4's class test */
/* tests: in place of the guard's trampoline of TransportPlayerToTarget */
static void (*uics_transport_test)(const void *);
/* tests: in place of the guard's trampoline of StartControlPanelHack */
static void (*uics_hack_test)(const void *, const char *);
static int (*uics_ishack_test)(uint64_t, const char *); /* tests: in place of X4's GetControlPanelInfo */
static uics_teleport_fn uics_teleport_test;
static int (*uics_canon_seated_test)(void); /* tests: in place of pfslot_canon_seated (X4's player sits) */
static uics_export_fn uics_export_test; /* tests: in place of the guard's trampoline */
static uics_perform_fn uics_perform_test[2]; /* tests: in place of the hooks' trampolines */
static int (*uics_post_seated_test)(void); /* tests: in place of pfslot_canon_seated */
static int uics_pilot_position_test; /* tests: the pilot's control position in place of X4's */
