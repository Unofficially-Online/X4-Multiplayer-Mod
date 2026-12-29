/* Mission owners, part: the module's types and constants (no variable, no function). */

/* ---- The ownership table ---- */

#define MPP_OWNERS 2048u
#define MPP_OWNERS_SWEEP 512u /* from here on the claims of gone cues leave at every 64th place */
#define MPP_OWNERS_KEPT 64u /* its last places: for missions taken, never for a script's made parts */
#define MPP_DEPTH 24u /* parents from a frame's cue up to its owner (JOIN_CUE_DEPTH is 64 for any tree) */
#define MPP_CUE_PARENT 0x158u /* the parent cue (JOIN_CUE_PARENT) */
#define MPP_CUE_ROOT 0x170u /* an instance's root instance (JOIN_CUE_ROOT; a static cue: 0) */
#define MPP_CUE_ID X4_OFF_CUE_ID /* the cue's runtime ID, its key in the universe map */
typedef struct {
    uint64_t cue;
    unsigned slot;
} mpp_owner_rec;
/* A claim's slot is its low bits. MPP_SLOT_ONCE marks a static cue taken by the first player whose place
 * event made it fire (mpp_place_fired): that claim goes when the cue waits again. */
#define MPP_SLOT_MASK 0x0fu
#define MPP_SLOT_ONCE 0x10u

/* ---- Scripts owned by name (gate.mpp_first) ---- */

/* plot copies (up to five a player with a company each: 35), the cover lines (7), the players' relays (8),
 * Timelines (8), approaches (8), research (8 and 2), the stock scripts the copies leave to player 1 */
#define MPP_FIRST 128u
#define MPP_FIRST_SEEN 1024u
/* The scripts of the session's mods (gate.mpp_mod_script), and those asked for by their address. */
#define MPP_MODS 2048u
#define MPP_MOD_SEEN 4096u
#define MPP_MOD_ROWS 256u /* the first so many of their frames have an MPP_NOTICE row */
#define mpp_first_add_slot(script, k) mpp_first_add_slot_tree((script), (k), 0)
#define mpp_first_add(script) mpp_first_add_slot((script), 1u) /* player 1's own (the tests name it so) */

/* ---- A player's own notices (native_gate_notices_per_player, native_gate_shared_groups) ---- */

/* the cue's event record (script RNG: SR_CUE reads it at +0x18): event.object's kind */
#define MPP_EVENT_OBJECT_KIND 0x20u
#define MPP_EVENT_OBJECT 0x28u /* ...and its value: a component's ID */
#define MPP_VALUE_COMPONENT 10u
#define MPP_NOTICE_SCRIPTS 4u
#define MPP_NOTICE_CAMERA 4u /* mpp_notice_script's answer for md CinematicCamera, the live stream */
#define MPP_CAMERA_START "CinematicCamera.CinematicCameraManager" /* the cue that starts a stream */
#define MPP_EVENT_PARAM_KIND 0x30u /* ...the record's next typed value: event.param's kind */
#define MPP_EVENT_PARAM 0x38u /* ...and its value */
/* MPP_NOTICE rows, one per notice frame, for gate.mpp_notice_rows(): a ring of the frame thread; the oldest
 * are lost past MPP_NOTICE_ROWS between two reads. */
#define MPP_NOTICE_ROWS 64u
typedef struct {
    uint64_t tick;
    unsigned slot, scope, keyword;
    char cue[56];
} mpp_notice_rec;

/* ---- A place event's first player (players/slots/pilot_death.h pvehk_place) ---- */

#define MPP_CUE_STATE 0x180u /* JOIN_CUE_STATE: 1 waiting, 2 active, 3 complete */
/* the state X4 gives it next; as the state while nothing is due */
#define MPP_CUE_WANTED X4_OFF_CUE_TARGET_STATE
#define MPP_STATE_DISABLED 0u
#define MPP_STATE_WAITING 1u
#define MPP_STATE_ACTIVE 2u
#define MPP_STATE_COMPLETE 3u
/* The scripts of one player space or per-client state: the generic missions manager, the client's own
 * guidance, and the two managers of the player's sector. */
#define MPP_PLACE_DENIED_SCRIPTS 4u
/* The step our patches add to a stock story nobody owns: fired in a slot's approach tree, the whole story is that
 * slot's. */
#define MPP_STORY_STEP "X4LAN_StoryTake"
/* ...and the step that also takes a story somebody holds: the whole script passes to that slot (two ways
 * to one headquarters in one company: the way that ends first has the script behind it). */
#define MPP_STORY_PASS "X4LAN_StoryPass"
/* X4's one step that tells an offer that its leak was opened: GenericMissions.Signal_Leak_Offer's, copied
 * into every generic mission's script. */
#define MPP_LEAK_STEP "Signal_Leak_Unlocked_Finished"

/* ---- Place trees: what a place event starts, and the scripts shown to a slot ---- */

#define MPP_TREE_WATCH 32u
/* Shown scripts: a claim an approach tree makes marks its script as shown to the tree's slot. An unowned
 * frame of that script outside every scope runs as before, but what it shows and says is that slot's
 * while the claim stands. */
#define MPP_SHOWN 8u
typedef struct {
    uintptr_t script;
    uint64_t id;
    unsigned slot;
} mpp_shown_rec;

/* ---- New root instances follow their slot: the constructor's hook ---- */

#define MPP_CREATE 0x1111a40u /* MD::Cue's instance constructor (this, the static cue, the parent) */
#define MPP_CREATE_SITES 2u
typedef void *(*mpp_create_fn)(void *self, void *model, void *parent);

/* ---- The MD scheduler's own calls ---- */

#define MPP_SCHED_SITES 3u
#define MPP_SCHED_BLOCK 0x1122020u
#define MPP_SCHED_BLOCK_SIZE 0x68u
#define MPP_SCHED_BLOCK_SHA "945b45bf7410124607adef410af9843aea1ac1893d60ab6b82b52603f549ead0"
/* on mpp_page, after the constructor's stub: kind 2's 64 bytes, then 32 for each call */
#define MPP_SCHED_STUBS 64u
#define MPP_SCHED_BRANCH 0x1122037u /* the branch to kind 2's call, then the next kind's test */
#define MPP_SCHED_BRANCH_BACK 0x112203cu
#define MPP_SCHED_LOOP 0x1121fd3u /* where every kind's case jumps when it is done */
#define MPP_SCHED_ACTIONS 0x111c5f0u /* MD::Cue_RunActions(cue) */
/* The hold behind a load (hold.h): the steps in which every cue waits; X4's own millisecond at a load
 * (Cue_ResumeAfterLoad); the longest hold the probe may ask. */
#define MPP_HOLD_FIRST 1u
#define MPP_HOLD_NEXT 0.001
#define MPP_HOLD_MAX 600u
/* MissionManager::RemoveMission's call of U::Mission::NotifyRemoved (posts the HUD banner + sound). */
#define MPP_REMOVE_NOTIFY_SITE 0x113c4a9u /* call 0x1141700 after mov rcx, rdi (48 8b cf) */
#define MPP_REMOVE_NOTIFY 0x1141700u /* U::Mission::NotifyRemoved(mission, kind, text, is_active) */
#define MPP_REMOVE_NOTIFY_STUB 192u /* on mpp_page, after the scheduler's stubs (64 + 64 + 32 * 2) */
typedef void (*mpp_remove_notify_fn)(void *mission, uint32_t kind, void *text, unsigned char is_active);
/* Constant-folded faction.player resolution inside split-company slot 2..N mission scopes:
 * Scripts::Expression_Evaluate literal push (0xc97e26..0xc97e33) and Scripts::Value_Evaluate constant copy. */
#define MPP_FACTION_VALUE_TAG 0x49u
#define MPP_FACTION_EXPR_SITE 0xc97e26u
#define MPP_FACTION_EXPR_BACK 0xc97e33u
#define MPP_FACTION_EXPR_BYTES 13u
#define MPP_FACTION_EXPR_STUB 224u /* on mpp_page, after MPP_REMOVE_NOTIFY_STUB (192 + 32) */
#define MPP_FACTION_EXPR_STUB_ROOM 96u
#define MPP_FACTION_CONST_SITE 0xcc5fcfu /* call 0xccd540 after mov rcx, r8 (49 8b c8) */
#define MPP_FACTION_CONST_TARGET 0xccd540u /* Scripts::Value::Copy(out, src) */
#define MPP_FACTION_CONST_STUB 320u /* on mpp_page, after MPP_FACTION_EXPR_STUB (224 + 96) */
/* Scripts::TransferMoneyAction (9.00 RVAs): Execute's place in its table, X4's own, and the action's parts */
#define MPP_PAY_ENTRY 0x2c0bd58u
#define MPP_PAY_EXECUTE 0xc024d0u
#define MPP_PAY_ACTION_BYTES 0x78u /* payer, receiver, sum (16 bytes each), result (32) end here */
#define MPP_PAY_PAYER 0x28u /* a value: its tag, at +8 what it holds */
#define MPP_PAY_RECEIVER 0x38u
typedef void (*mpp_value_copy_fn)(void *out, void *src);

/* ---- The frame rule: codes, offers of player 1, whose screen, a start's story ---- */

/* A frame's code goes back to mpp_frame_leave: the slot whose scope this frame entered (low byte, 0 none),
 * and the bits below for what else it opened. MPP_FRAME_OWNED: one of the open scope's slot's own frames. */
#define MPP_FRAME_OWNED 0x100u
/* this frame opened its slot's faction (a mission frame inside a piloting scope does too) */
#define MPP_FRAME_FACTION 0x200u
/* a frame of a cue slot 1 owns (no scope: the canonical player is slot 1's) */
#define MPP_FRAME_OWNED1 0x400u
#define MPP_FRAME_NOTICE 0x800u /* ...that is a notice about this slot's ship (the notices above) */
/* ...that is the generic missions manager's own generation (player 1's offers, below) */
#define MPP_FRAME_GEN1 0x1000u
/* ...that is a place tree's root (player 1's own place event, a forwarded one; above) */
#define MPP_FRAME_TREE 0x4000u
#define MPP_FRAME_WATCH 0x8000u /* ...in which a static cue nobody owns is watched (mpp_tree_enter_watch) */
/* An owned cue's frame inside another slot's scope switches to its owner's scope, and back at its end. */
/* ...that left another slot's scope (bits 24..27: that slot, entered again at the end) */
#define MPP_FRAME_SWITCH 0x20000u
/* ...and, for slot 1, entered slot 1's simulation active mission (mpp_a1_enter) */
#define MPP_FRAME_SWITCH_A1 0x40000u
#define MPP_FRAME_OUTER_SHIFT 24u
#define MPP_FRAME_PRES (1u << 29) /* resume this client's presentation at frame leave */
#define MPP_FRAME_SWITCH_FACTION (1u << 30) /* cross-slot switch suspended the outer slot's faction */
#define MPP_FRAME_ORDER (1u << 31) /* a Guidance frame: the order of the active missions goes back */
#define MPP_FRAME_SHOWN 0x80000u /* a nobody's frame of a script shown to a slot (mpp_shown_of above) */
/* Player 1's offers: a frame of the generic missions manager outside every scope and every slot's
 * generation is slot 1's, so the offers it makes are claimed for slot 1. */
#define MPP_GEN1_PREFIX "GenericMissions.Manager."
/* an outermost frame outside every scope runs on slot 1's simulation active mission */
#define MPP_FRAME_A1 0x2000u
/* an AI frame of a player's own entities: the slot (bits 20..23) shows what it shows
 * (0x4000 is MPP_FRAME_TREE, 0x8000 MPP_FRAME_WATCH) */
#define MPP_CMD_MAX 64u
#define MPP_FRAME_CMD_SHOW (1u << 28)
#define MPP_FRAME_AI_SHOW 0x10000u
#define MPP_FRAME_AI_SHOW_SHIFT 20u

/* ---- Switching to an owner's scope ---- */

#define MPP_SWITCH_ROWS 32u

/* ---- AI frames of a slot's own entities (native_gate_missions_per_player_ai_frames) ---- */

#define MPP_AI_ENTITY X4_OFF_AI_SCRIPT_CONTEXT_ENTITY /* AI::AIScriptContext: the entity that runs the script */
#define MPP_AI_PARENT X4_OFF_COMPONENT_PARENT /* a component's parent */
#define MPP_AI_ABOARD_DEPTH 4u /* entity -> its post's room or the ship itself -> ... -> the ship */
/* X4's getter of a true owner, virtual slot X4_SLOT_COMPONENT_OWNER, is one load: mov rax, [rcx + place]; ret. */
#define MPP_OWNER_GETTER(place) (0xc300000000818b48ull | (uint64_t)(place) << 24)

/* ---- The active mission per slot ---- */

#define MPP_MGR_ACTIVE 0x78u
#define MPP_MGR_ACTIVE_INDEX 0x80u
#define MPP_MISSIONS_MAX 4096u
#define MPP_OFFERS_MAX 4096u
#define MPP_MGR_ACTIVE_NEXT 0x88u /* u32: the number the next mission to become active gets */
#define MPP_MISSION_ACTIVE_NUMBER 0x580u /* u32 in the mission: that number, 0 none */
#define MPP_ORDER_MAX 512u /* more missions than this: the numbers are left alone (counted) */

/* The plot can create an unowned mission well after the research click. */
#define MPP_ACTOR_WINDOW 900u
#define MPP_GONE_KEEP 2u
typedef struct {
    uint64_t tick, id;
    char frame[48];
} mpp_gone_rec;
