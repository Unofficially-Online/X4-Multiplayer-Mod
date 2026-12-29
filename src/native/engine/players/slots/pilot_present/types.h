/* Pilot present: X4's code and data the parts use, and the table of X4's functions
 * (players/slots/pilot_present.h; shared by the C module, its Rust twin's shell and the tests). */

/* ---- X4's code and data the parts use ---- */

#define PRES_STOP_REASON 162u
#define PRES_UI_ENTRY 0x2bc07d8u        /* UI::CUIController, XVbiHandler vtable 0x2bc07d0 slot 1 */
#define PRES_UI_MOVE 0xb3bad0u
#define PRES_UI_LOCK 0x70u              /* its critical section: entered at the top, left at the bottom */
#define PRES_REFILL_CALL 0x9fe573u      /* UniverseFrameUpdate: call 0x979ce0 for each listed camera */
#define PRES_REFILL 0x979ce0u
#define PRES_PICK_CALL 0x9fe5d0u        /* UniverseFrameUpdate: call 0x717ed0 with the player */
#define PRES_PICK 0x717ed0u
#define PRES_PICK_STUB 0x60u            /* on the slots' near page, after the refill's stub */
#define PRES_CLICK 0x718d50u            /* the click's pick, called at 9fe5ed */
/* its request flag: a dword, set by a click, cleared by 9fe5e3 before the call */
#define PRES_CLICK_ASKED 0x3d19b08u
/* the flag's test, its clear and the call, right after the frame pick's call */
#define PRES_CLICK_SITE 0x9fe5d5u
#define PRES_ATTENTION 0x1ecu           /* Component: attention */
#define PRES_VIEW_ATTENTION 0x118u      /* Component: its published attention, +bank*0x80 */
#define PRES_ROOM_ATTENTION 11
#define PRES_DIFF_SHIP 0xc00u
#define PRES_DIFF_ROOM 0x400u
#define PRES_UI_ANCHORS 0x8e8450u       /* Universe: connects the UI anchor to the player's cockpit room */
#define PRES_UI_ANCHOR 0x470u           /* Universe: the anchor, +0x478 the cutscene one */
#define PRES_CAMERA_SCENE 0x428u        /* Universe: the camera's own scene, on the camera's anchor */
#define PRES_PARENT 0x70u               /* Component */
#define PRES_COVER 0x2c8u               /* Entity: the faction whose cover it wears, 0 for none */
#define PRES_VECTOR 0x308u              /* Player: controlled-object vector (begin, end, capacity) */
#define PRES_LAST_SHIP 0x6a30u          /* Player: last controlled ship ID (0xde5925, 0x1e4f2c) */
#define PRES_POSITION 0x6ab8u           /* Player: control position */
#define PRES_TARGET 0x6dd0u             /* Player: soft target */
#define PRES_VIEW_CACHE 0xe0u /* Component: view cache [A] at +0xe0+A*0x80, +0 the published parent */
#define PRES_VIEW_STRIDE 0x80u
/* the bank a thread with the MoveWorker's TLS flag reads (0x3de630, 0x3d91e0): the render walks */
#define PRES_VIEW_INDEX 0x38f4ee0u
/* the bank every other thread reads (0x979f0e): X4's own readers inside the scope, the HUD's */
#define PRES_MAIN_INDEX 0x38f4eb4u
#define PRES_OCCUPIED 0xb05e30u /* GetPlayerOccupiedShipID */
#define PRES_CONTROLLED 0x1e9bd0u /* GetPlayerControlledShipID */
#define PRES_ZONE 0x1a4f90u /* GetPlayerZoneID */
/* the view-cache ancestor lookup (component, out, class, 0: from the published parent) */
#define PRES_ANCESTOR 0x3d91e0u
#define PRES_STUB_OFFSET 0x40u /* on the slots' near page, after the d95180 jump */
#define PRES_CAMERA 0x3d0u /* Universe: the local camera */
#define PRES_MODE 0x868u
#define PRES_ID 8u /* Component: its runtime ID */
#define PRES_CHAIN_MAX 24u
/* The sound update and its listener (sound.h). */
#define PRES_SOUND_ENTRY 0x2caf290u /* XSfx::Base, XVbiHandler vtable 0x2caf288 slot 1 (VBI slot 9) */
#define PRES_SOUND_MOVE 0x14ea490u /* XSfx::Base::Move */
#define PRES_SOUND_MOVE_SIZE 0x1eeu
#define PRES_SOUND_MOVE_SHA "c47bb5a417ee26077e37ee59df3b27a93b6f37307cc80b9b9c794f4555ee653a"
/* U::Player (player, 0): the sound manager's listener room from the camera anchor's */
#define PRES_LISTENER 0x70bc10u
#define PRES_LISTENER_SIZE 0x2bau
#define PRES_LISTENER_SHA "617a4a7ddd2ad40af350cf847dfa5b094249460e2bc2428b819ff98f85845720"
#define PRES_SOUND_MANAGER 0x6cf15b8u /* the sound manager; +0x88 the listener's room (a component's +0x30) */
#define PRES_LISTENER_ROOM 0x88u
/* player sound: the sound update, the sound's source, pilot_death.h's ship computer */
#define PSND_STOP_REASON 221u

/* X4's functions the scope and the entries call (pres_use_image), or a test's. */
typedef struct {
    void (*ui_move)(void *);
    void (*refill)(void *);
    void (*anchors)(void *);
    uint64_t (*occupied)(void);
    uint64_t (*controlled)(void);
    uint64_t (*zone)(void);
    void **(*ancestor)(void *, void **, int, char);
    void (*pick)(void *);
    void (*click)(void *);
} pres_fns;

/* The UI's game plan, cockpit or first person: one byte of the UI manager's presenter, which X4's own two
 * handlers set. While presenting it follows this client's own slot (game_plan.h). */
#define PRES_UI_MANAGER 0x6cf18f8u
#define PRES_PLAN_FLAG 0x6cu
#define PRES_PLAN_COCKPIT 0xb3be20u
#define PRES_PLAN_FIRSTPERSON 0xb3be90u
#define PRES_PLAN_SIZE 0x6eu
#define PRES_PLAN_COCKPIT_SHA "1510368a3704f153ee09042dbb68a600e919f3642f776895e5bf216529d59940"
#define PRES_PLAN_FIRSTPERSON_SHA "01ddbd01d92235a1efc3e5dde7db325c5602d8579a4bae116cd82b51988f0aa9"
#define PRES_PLAN_KICKS 2u /* the plan told again: at the start of presenting and once more a little later */
#define PRES_PLAN_KICK_LATER 150u
