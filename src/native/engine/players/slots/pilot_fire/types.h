/* Pilot fire, types part (C in both builds: the umbrella includes it first, the Rust build's rust.h
 * too): X4's code and data the module uses, the pins the tests read, the gun and slot records pilot_aim,
 * pilot_attack, pilot_death, pilot_join_modules and pilot_aim_present read, and the neighbours' functions
 * it calls. */

/* ---- X4's code and data the parts use ---- */

#define PFIRE_WEAPON_VTABLE 0x2b68278u
#define PFIRE_MINDLESS_VTABLE 0x2b7cf68u
#define PFIRE_PLAYER_VTABLE 0x2b7d1a8u      /* U::PlayerShootController */
#define PFIRE_PLAYER_BOMB_VTABLE 0x2b7d2c8u /* U::PlayerBombLauncherShootController */
#define PFIRE_START 0x819480u
#define PFIRE_STOP 0x819680u
#define PFIRE_CONTROLLER 0x318u
#define PFIRE_FLAG 0xa0u
#define PFIRE_FIRING 0x30du
#define PFIRE_LAST_SHOT 0x310u
#define PFIRE_MAGAZINE 0x350u
#define PFIRE_RELOAD 0x81db10u          /* the lazy refill: gun, now */
#define PFIRE_GROUPS 0x638u
#define PFIRE_ACTIVE 0x668u
#define PFIRE_GUNS 16u
/* Missiles (the UI replay's missile family): the slot's secondary group and its U::MissileLauncher weapons,
 * as the group cycle 0x4e4e20 reads them. While the record's secondary trigger is held and the slot has a
 * soft target, each launcher gets the controller the AI's <shoot_at> installs (missiles.h). */
#define PFIRE_GROUPS2 0x650u
#define PFIRE_ACTIVE2 0x66cu
#define PFIRE_LAUNCHER_VTABLE 0x2b02988u  /* U::MissileLauncher */
#define PFIRE_SHOOT_AT 0x81ac60u
#define PFIRE_SOFT_TARGET 0x6dd0u
/* Both triggers (pfire_both_on). What a gun's groups say: it is in the ship's active primary group, in its active
 * secondary group, or in both; the same two bits are the triggers of a step. */
#define PFIRE_PRIMARY 1u
#define PFIRE_SECONDARY 2u
/* the slot is in the long-range scan mode: its secondary trigger charges the scan */
#define PFIRE_SCANNING 4u
/* A launcher's flag while it shoots: at the target (the controller <shoot_at> installs, stopped when the target
 * changes), or straight ahead (Mindless, the trigger set). */
#define PFIRE_AT_TARGET 1u
#define PFIRE_AHEAD 2u
#define PFIRE_AMMO 0x2e0u /* the launcher's missile macro */
#define PFIRE_UNGUIDED_SLOT 0x1f18u /* U::MissileLauncher slot 995: 1 for a missile that is not guided */
#define PFIRE_STOP_REASON 112u
#define PFIRE_DOMAIN 0x5046495245315631ULL /* "PFIRE1V1" */
enum {
    PFIRE_OFF,
    PFIRE_RECORD,
    PFIRE_SCRIPT
};
static const struct {
    unsigned rva, size;
    const char *sha;
} pfire_pins_list[] = {
        {0x8132d0u, 5713u,
         "0b79f8f9b390ea52241a6c13375953a9f07f0603febc82958d4213fdea7fe80f"}, /* Weapon::Move */
        {0x816d20u, 4047u,
         "c8a35140a1d105611fb540f6545cb9f27b9fcfe22f078e98f547b78185ad4b00"}, /* shoot decision */
        {PFIRE_START, 0x1f7u, "6536c679336d2b92f34066a34c62bc08dbfc540d4cb69daccdaebaa6ee090194"},
        {PFIRE_STOP, 0x25cu, "a323ec4c4597f75ad11b44a7b7527c45abb9e4a960f832e59dcc5d37bd669694"},
        {PFIRE_RELOAD, 250u, "e47963e6bdc2e6a0facf04d22d94c0ae8e58b166db860fda0d9edfcb85442849"},
        {0x7e58a0u, 0xbu,
         "9dd5800bf9ca5c2937f710272b8e16835452fc2c0d6dbcbbf0ee0e796f666176"}, /* Mindless slot 14: flag != 0 */
        {0x7e58b0u, 0x9u,
         "9babe5dc4dedce743a2daf48c90b7b0f48cc6759837f769fdc1a95034b815c99"}, /* Mindless slot 31: set flag */
        {PFIRE_SHOOT_AT, 0x3fcu,
         "4fc605b1000cc534a25f8249ac9d4b468ab46cc0c8b460f4b20bc5aef8662e88"}}; /* <shoot_at>'s controller installer (missiles) */
static const struct {
    unsigned slot, target;
} pfire_vtable_slots[] = {{0x70u, 0x7e58a0u}, {0x88u, 0xa3a20u}, {0xe0u, 0x9c980u}, {0xf8u, 0x7e58b0u}};
/* The player controller classes, recognised by vtable: each pinned by slots
 * that only that class uses (PlayerShootController slots 10/11, the bomb
 * launcher's slot 14). */
static const struct {
    unsigned vtable, slot, target;
} pfire_player_slots[] = {{PFIRE_PLAYER_VTABLE, 0x50u, 0x7e5bd0u},
                          {PFIRE_PLAYER_VTABLE, 0x58u, 0x7e5be0u},
                          {PFIRE_PLAYER_BOMB_VTABLE, 0x70u, 0x7e5c20u}};

/* ---- Records ---- */

typedef unsigned char (*pfire_shoot_fn)(void *);
typedef unsigned char (*pfire_reload_fn)(void *, double);
typedef struct {
    unsigned char *object, *controller;
    uint64_t runtime;
    unsigned char flag, foreign;
    unsigned char groups; /* made anew at every step (pfire_follow), never sent to a joiner */
} pfire_gun;
typedef struct {
    unsigned count, leased, empty;
    int32_t group;
    pfire_gun guns[PFIRE_GUNS];
} pfire_slot;
typedef struct {
    unsigned count, shooting;
    int32_t group;
    uint64_t target;
    pfire_gun launchers[PFIRE_GUNS];
} pfire_missile_slot;
/* What one player's secondary trigger did, counted per player (status 2nd<k>=). Steps: held; none (nothing in the
 * group). Gun steps: guns (held by it), fired (such a gun in a shot). Launchers, by either trigger: started, launching
 * (in a shot), no_target (a guided missile without a target: not started). */
typedef struct {
    uint64_t held, none, guns, fired, started, launching, no_target;
} pfire_second_counts;
/* Leases let go: another player sits at the controls of the slot's last ship; its own player left them. */
typedef struct {
    uint64_t other, captain;
} pfire_yields;
typedef void (*pfire_shoot_at_fn)(void *, void *, void *, unsigned char, float, unsigned char);
/* Why a slot's ship had no gun to lease (pfire_why, the status's e<k>=). */
typedef struct {
    uint32_t groups, active, ids, vtable;
    unsigned char found, under;
} pfire_why_entry;

/* ---- Neighbours ---- */

/* ui_replay.h: P_1 or slot k's P_k */
static const unsigned char *uirep_slot_player(unsigned slot);
static int pslot_at_helm(unsigned k, const unsigned char *ship); /* pilot_slots/c_shared.h */
static int pslot_off_helm(unsigned k);                           /* the same */
static int uitrade_ship_given(unsigned slot, const unsigned char *ship); /* included later: ui_trade/factions.h */
static uint64_t paim_receipt_take(void); /* players/input/pilot_aim.h: the aims since the last receipt */
static int patk_arm(void);
static int patk_status(char *, size_t); /* players/slots/pilot_attack.h: slot k's shots are its player's */
