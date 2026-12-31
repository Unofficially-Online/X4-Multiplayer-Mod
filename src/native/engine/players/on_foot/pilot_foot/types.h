/* Pilot foot, part: the module's types and constants (no variable, no function). */

/* ---- X4's input ids, the walking bank and slot 1's states ---- */

#define PFOOT_STOP_REASON 185u
#define PFOOT_CONTEXT 0xdu                /* INPUT_CONTEXT_FIRST_PERSON */
#define PFOOT_CONTEXT_RVA 0xd7d6c0u       /* its callback in the input object's context vector */
#define PFOOT_STATE_HANDLER 0xd7d3b0u
#define PFOOT_RANGE_HANDLER 0xd7d5c0u
#define PFOOT_ACTION_HANDLER 0xd7d690u
#define PFOOT_GET_UP 0x115u               /* INPUT_ACTION_GET_UP */
/* the value of a slot 2..N's GET_UP that is its click on its own seat (pfslot_get_up) */
#define PFOOT_SEAT_CLICK 1u
/* above the low byte of that value: the seat's control position plus one, 0 the pilot's seat, or this plus
 * 1..3: the pilot's seat as the PC of the player who clicked had it (PHELM_FREE, _TAKEN, _REFUSES) */
#define PFOOT_SEAT_TOLD 0xfffff0u
/* or this plus that position plus one: a seat of the ship around the player that carries the ship they flew last */
#define PFOOT_SEAT_ABOARD 0x400000u
/* pfslot_sit_down_at's told for such a seat (1..3: PFOOT_SEAT_TOLD's) */
#define PFOOT_TOLD_ABOARD 4
#define PFOOT_PICK_CLICK 0x78u            /* INPUT_STATE_FP_INTERACTION_MENU_MOUSECLICK */
#define PFOOT_BANK 0x38f4e40u             /* the walking bank, through 0x38f4e93 */
#define PFOOT_BANK_SIZE 0x54u
#define PFOOT_ACTIVE 0x38f4e7du           /* the bank's FIRST_PERSON flag (d7d6c0) */
/* a counter inside the bank that seating, conversations and others move: not hashed */
#define PFOOT_COUNTER X4_RVA_WALKING_BANK_SEAT_COUNT
#define PFOOT_INPUT_FLAG 0x9063u          /* input object: this client's FIRST_PERSON context */
#define PFOOT_PLAYER_FLAG 0x6a0du         /* player: first person controls started (70ecf0 / 70ed50) */
#define PFOOT_GRACE 24u                   /* ticks after a transition without the flight control check */
#define PFOOT_LEAVE_TICKS 90u             /* a GET_UP X4 did not take (still seated) is over after this */
#define PFOOT_DOMAIN 0x50464f4f54314cULL  /* "PFOOT1L" */
/* the FPC's input contexts requested (d81d20): this client's own, not hashed */
#define PFOOT_FP_REQUESTED X4_RVA_WALKING_BANK_CONTEXTS_REQUESTED
/* the FPC's context refresh, d9cc30's twin: FIRST_PERSON, FIRST_PERSON_INTERACTION */
#define PFOOT_FP_REFRESH_RVA 0xd81d20u
#define PFOOT_CONTROLS_ENABLED 0x2f4b7e0u /* the PlayerController's controls enabled (d9cc30 reads it) */
/* Slot 1's states. DOCKED: in its seat in a docked ship, whose PlayerController X4 replaced with its docking
 * controller. POST: at a secondary control post of its ship, without a PlayerController. Both pass as
 * walking passes with the player seated, and count as off the controls for pfoot_walking(). */
enum {
    PFOOT_SEATED = 0,
    PFOOT_LEAVING = 1,
    PFOOT_WALKING = 2,
    PFOOT_DOCKED = 3,
    PFOOT_POST = 4
};
#define PFOOT_POSITION 0x6ab8u /* Player: control position */
#define PFOOT_PILOT_POSITION 0x395cdb0u /* the pilot control position (runtime) */
#define PFOOT_POSITION_NONE 0x6d113d0u /* the control position of a player that stands (716e20) */
#define PFOOT_POST_DEPTH 4u /* player -> cockpit / room (-> bridge) -> ship */
#define PFOOT_DOCK_VTABLE 0x2c3fdc0u /* U::DockMovementController (determinism/flight/dock.h) */
#define PFOOT_UNDOCK_VTABLE 0x2c3e568u /* the undocking's */
enum {
    PFOOT_NONE = 0,
    PFOOT_WALK_ID = 1,
    PFOOT_SPLIT_ID = 2,
    PFOOT_REFUSE_ID = 3
};
typedef void (*pfoot_context_fn)(int, unsigned char);

/* ---- The run's double-tap clock ---- */

#define PFOOT_TIME_LOCK 0x6b60e10u /* TimerBase's lock (e9f90: EnterCriticalSection, LeaveCriticalSection) */
#define PFOOT_REAL_TIME 0x6b60e40u /* TimerBase's real time (REAL_RVA) */
#define PFOOT_TAP_TIME 0x38f4e70u /* the bank's last forward press (d7d4cb), -1.0 after a reset */
#define PFOOT_RUNS 0x38f4e79u /* the bank's run flag: the input sets it, the walking update (d7f8d0) takes it off */

/* ---- K1: this client's input contexts follow its own slot ---- */

/* X4's eject of the canonical player holds one count of the controls' deactivation for about two seconds.
 * On a client of slot 2..N that one is not its own. Read outside every scope only. */
#define PFOOT_EJECT_LOCK 0x6a0eu

/* ---- K1: the UI's walk flag, the get-up key, the message manager, the undock key ---- */

#define PFOOT_FP_UI_ON 0x70ecf0u
#define PFOOT_FP_UI_ON_SIZE 0x5cu
#define PFOOT_FP_UI_ON_SHA "b73bbad5c0fa74dd629c48048d0cf3b905d03b7bee3781e1506da882143c869e"
#define PFOOT_FP_UI_OFF 0x70ed50u
#define PFOOT_FP_UI_OFF_SIZE 0x181u
#define PFOOT_FP_UI_OFF_SHA "842523e1e3d4c2f8c72ade4a317af695befcc0fb48616e7d63aab6f20856a236"
#define PFOOT_UI_ROOT 0x6cf1520u /* [[root]+0x3b8] -> the UI controller, as 70ecf0 finds it */
#define PFOOT_UI_HOLDER 0x3b8u
#define PFOOT_UI_FP_FLAG 0x6fu /* the controller: first-person controls on */
/* The get-up key's context: requested exactly while this client's own slot has a seat, through X4's own
 * request and withdraw. The set is read first: X4 logs a second request. Pinned; else left to X4. */
#define PFOOT_GETUP_CONTEXT 0x47u
#define PFOOT_GETUP_REQUEST 0x730f30u
#define PFOOT_GETUP_REQUEST_SIZE 0xb4u
#define PFOOT_GETUP_REQUEST_SHA "a779d155c57a07c21652fe22a79373471d06542cf41b872d10e99ade1baa9328"
#define PFOOT_CONTEXT_WITHDRAW 0x1252850u /* (input object +0x10, context, requester) */
#define PFOOT_CONTEXT_WITHDRAW_SIZE 241u
#define PFOOT_CONTEXT_WITHDRAW_SHA "5fe3f1305271b133209201783f6adffe36e8ab1e64ccdd5eff7ecbbd9302d7f4"
#define PFOOT_CONTEXT_SET 0x4c50u /* the input object: its set of context requests (+8 root, +0x28 count) */
/* a node: three links at +0, +8, +0x10; context and requester (dwords) here */
#define PFOOT_CONTEXT_VALUE 0x1cu
#define PFOOT_CONTEXT_WALK 96u
/* The UI's message manager keeps "the player"; X4 sets it from handlers that may run in another slot's
 * scope. Every pass, outside any scope, it gets X4's own player back. Pinned; else left to X4. */
#define PFOOT_UI_MANAGER 0x20u /* the UI controller: its message manager */
#define PFOOT_UI_MANAGER_PLAYER 0x60u
#define PFOOT_UI_SET_PLAYER 0xaea500u
#define PFOOT_UI_SET_PLAYER_SIZE 0x151u
#define PFOOT_UI_SET_PLAYER_SHA "9b71ed71191fdc44740aeda13c9378871b317e07fca72bdcccba4fd738a9557d"
/* The UNDOCK key's context shuts the dock key out. Every pass, outside any scope, X4's own routine decides
 * it again for this client's own player; a request the routine does not know of is withdrawn first. */
#define PFOOT_UNDOCK_FLAG 0x38f0719u
#define PFOOT_UNDOCK_CONTEXT 0x46u
#define PFOOT_UNDOCK_SET 0x730df0u
#define PFOOT_UNDOCK_SET_SIZE 0x137u
#define PFOOT_UNDOCK_SET_SHA "bd8d5b94cce1b91758e02335d28d6f9d6aadc8cabe3e5531baa816feb36ae513"

/* ---- K3: mouse look without this process's device state ---- */

#define PFOOT_LOOK_SITE 0xd7f2edu
/* 48 8b 0d 6c 22 f7 05 | 80: mov rcx,[input]; cmp byte [rcx+0x9053],0 */
#define PFOOT_LOOK_ORIGINAL_900 0x8005f7226c0d8b48ULL
#define PFOOT_LOOK_PATCHED_900 0x8005f7226c0d51ebULL /* eb 51: jmp d7f340 (the FPC's own +0x2e0 test) */
#define PFOOT_LOOK_ORIGINAL pfoot_look_word(PFOOT_LOOK_ORIGINAL_900)
#define PFOOT_LOOK_PATCHED pfoot_look_word(PFOOT_LOOK_PATCHED_900)

/* ---- Pins and arming ---- */

#define PFOOT_PIN_COUNT (sizeof(pfoot_pin_table) / sizeof(*pfoot_pin_table))

/* ---- Diagnostic rows ---- */

#define PFOOT_FPC_VTABLE 0x2c3eec0u
