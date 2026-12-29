/* Anim clock, part: the constants and types of every part. */

/* ---- Constants and types ---- */

#define ANIMC_STOP_REASON 249u
#define ANIMC_SAMPLE 0x1165ee0u /* a sequence's stage at time t (the cached sample) */
#define ANIMC_SAMPLE_SIZE 0x16au
#define ANIMC_SAMPLE_SHA "431c0b83746871eecc329327a4bcb250ef4593ac8e5a79b744b9474304fec8f5"
typedef unsigned char (*animc_unit_fn)(void *unit, unsigned char next, void *unused);
#define ANIMC_SEQ_SLOT6 0x1169f40u /* the SequenceControlUnit's slot 6 (pinned below) */
/* a SequenceControlUnit's waiting listeners (presentation/render/anim_listeners.h) */
#define ANIMC_UNIT_WAIT_BEGIN 0x40u
#define ANIMC_UNIT_WAIT_END 0x48u
#define ANIMC_SEQ_CACHED_TIME 0x68u /* the sequence's cached sample: its time */
#define ANIMC_UNIT_NEXT 0x30u /* a SequenceControlUnit's next state (slot 6 sets it and clears this) */
#define ANIMC_LISTENER_STATE_SLOT 0x11b0u /* an animation state listener's state (0x1169a90 reads it) */
/* a SequenceControlUnit's state machine: {begin, end} of state pointers (constructor, 4th argument) */
#define ANIMC_UNIT_DEFINITION 0x38u
#define ANIMC_STATE_TRANSITIONS 0x30u /* a state's transitions {begin, end} (Attach 0x116a089) */
#define ANIMC_TRANSITION 0x90u /* one transition's size */
/* its triggers {begin, end}: none, it is taken at once (Attach 0x116a0ba) */
#define ANIMC_TRANSITION_TRIGGERS 0x58u
/* the event type Attach registers for every transition with triggers (TriggerAnimationEvent) */
#define ANIMC_TRIGGER_EVENT 0x1fcu
/* the event types it registers the unit's face for, four bytes each (Attach 0x116a0cf) */
#define ANIMC_TRANSITION_EVENTS 0x70u
#define ANIMC_DEFINITIONS 4096u /* definitions whose verdict is kept (a hash by address) */
#define ANIMC_DEF_TYPES 8u /* event types a definition's row keeps */
#define ANIMC_SEQ_OWNER 0x58u /* [unit+8] the sequence, [sequence+0x58] the owner's runtime ID */
#define ANIMC_WEAPONS 5u
/* U::DockingBay and U::ProductionModule: primary vtables, owners whose units are held too */
#define ANIMC_DOCK_VT 0x2ad9ca0u
#define ANIMC_PRODUCTION_VT 0x2b2e9c0u
#define ANIMC_UNIT_VT 0x2c80090u /* U::Animation::SequenceControlUnit's primary vtable */
/* a component's animations: [component+0x208] -> its sequences {begin, end}, 0x90 bytes each
 * (Positional::vfunc622) */
#define ANIMC_SEQUENCES 0x208u
#define ANIMC_SEQUENCE 0x90u
#define ANIMC_SETS 0x30u /* [component+0x208]+0x30: the parts' animation sets {begin, end} */
#define ANIMC_SET 0x40u
#define ANIMC_SEQ_UNIT 0x50u /* a sequence's control unit (the sample's slot 6 call) */
/* its animation asset; +0x130 set once loaded (0x1165340, as vfunc622 asks first) */
#define ANIMC_SEQ_ASSET 0x48u
#define ANIMC_SEQ_LOAD 0x1165340u
#define ANIMC_CATCH_UP_STEPS 4u /* the changes of state a catch-up takes one by one; the rest X4 walks */
#define ANIMC_PICK 0x4759e0u /* the weighted target pick (Random::I32 0x14ddf70 on the thread's word) */
#define ANIMC_PICK_SITE_A 0x1169ec5u /* 0x1169dd0's two calls of it, the unit in rdi */
#define ANIMC_PICK_SITE_B 0x1169eefu
#define ANIMC_PICK_STUB_A 0x80u
#define ANIMC_PICK_STUB_B 0xa0u
#define ANIMC_PICK_DOMAIN 0x58344c414e504b31ULL /* "X4LANPK1" */
#define ANIMC_HOLD_RING 4096u
#define ANIMC_HOLD_RECENT 64u
typedef struct {
    uint64_t tick, owner, end_bits;
    uint32_t kind, context, count, classes[4], frames[8];
} animc_hold_row;
/* A definition rule 'events' has read: whether its state machine takes events (the verdict), its first event
 * types, the last owner's class, and its holds and passes. A definition does not change while it lives;
 * {begin, end} tell it from a later one at the same address. */
typedef struct {
    const unsigned char *definition;
    const void *begin, *end;
    uint64_t first_key;
    uint32_t states, type_count, types[ANIMC_DEF_TYPES], owner_vt;
    int takes;
    volatile LONG64 holds, passed;
} animc_definition_t;
/* U::Weapon, U::Turret, U::MissileTurret, U::MissileLauncher, U::BombLauncher: primary vtables, as
 * session/join/join_world.h's SHOOT set (the Rust rules have them as WEAPON_VT; the tests read this) */
static const uint32_t animc_weapon_vt[ANIMC_WEAPONS]
        __attribute__((unused)) = {0x2b68278u, 0x2b6e910u, 0x2b00620u, 0x2b02988u, 0x2b5fce8u};
