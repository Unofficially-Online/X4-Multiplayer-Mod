/* Pilot stock, part: the state the parts share, and declarations of other modules' names. */

/* ---- State ---- */

static pstk_fns pstk_fn;
/* 2..N inside a slot scope (players/slots/pilot_slots.h), else 0; C in both builds: pilot_foot declares it */
static unsigned pstk_scope_slot;
static pstk_record pstk_build; /* the tick being captured (the capture's) */
/* Each player's own flight options (c_kept_flight.h; C in both builds), PSTK_FLY_* bits: every slot's as its record
 * of this step has them, the same on every client; this PC's player's; those X4's option bytes hold now. */
static unsigned char pstk_fly_slots[PILOT_SLOTS], pstk_fly_own, pstk_fly_placed;
static int pstk_fly_known, pstk_fly_ended; /* this PC's were read; the session gave them back */
static volatile LONG64 pstk_fly_turned, pstk_fly_told; /* the player turned one; a slot's changed at a step */
#ifndef X4MP_RUST_PILOT_STOCK /* the rest: Rust's state.rs in the Rust build */
static int pstk_capturing; /* this client records its own slot's input */
static unsigned pstk_slot; /* 1: the slot flown through the canonical player */
static unsigned pstk_capture_slot; /* the slot this client records (1 in slot-1 mode) */
static unsigned pstk_slot_mask; /* bit s-1: slot s is flown through the stock path */
/* 1 while the gate's frame replays this step's records (players/input/pilot_native.h) */
static volatile LONG pstk_replay_phase;
static float pstk_cursor_live[3];
static int pstk_cursor_live_set, pstk_local_active = -1;
static float pstk_cursor_script[3];
static int pstk_cursor_scripted; /* test only: the next record's mouse steering (gate.pilot_stock_cursor) */
static pstk_staged pstk_ring[PILOT_SLOTS][PSTK_RING];
/* Slots 2..N: this tick's record, replayed in the slot's scope after the canonical update. */
static pstk_slot_frame pstk_slot_frames[PILOT_SLOTS];
static pstk_local pstk_locals[PSTK_RING];
static float pstk_cursor_replay[3];
static uint64_t pstk_cursor_tick, pstk_capture_start, pstk_first_apply, pstk_frame_tick, pstk_frame_hash,
        pstk_settings;
static unsigned pstk_frame_events, pstk_flight, pstk_flight_known;
/* Counters of the status row; the *_unfocused ones are the focus rule's drops. */
static volatile LONG64 pstk_recorded, pstk_dropped, pstk_replayed, pstk_records, pstk_staged_count,
        pstk_space_local, pstk_space_replayed, pstk_cursor_calls, pstk_injected, pstk_overflows,
        pstk_max_events, pstk_unfocused, pstk_cursor_unfocused, pstk_aim_unfocused, pstk_local_unfocused;
static volatile LONG64 pstk_quiet_kept;
/* The trigger of the record applied at each slot's last tick (native_gate_pilot_fire). */
static uint64_t pstk_fire_tick[PILOT_SLOTS];
/* Each slot's camera pick of the replayed tick (PSTK_FLAG_PICK, pilot_bomb): tick, portable ID (0 none). */
static pstk_pick_state pstk_picks[PILOT_SLOTS];
static unsigned char pstk_fire_on[PILOT_SLOTS], pstk_fire2_on[PILOT_SLOTS];
/* gate.ui_replay_missile_hold: a scripted secondary trigger for runs without people */
static int pstk_fire2_scripted;
/* Aim: the replayed sample of this tick, the vtable slot's state, counters. */
static float pstk_aim_replay[3];
static unsigned char pstk_aim_steer_replay;
static int pstk_aim_valid_replay, pstk_aim_installed;
static uint64_t pstk_aim_tick;
/* gate.pilot_stock's third argument (native_gate_pilot_aim_own_options): the aim assist words and
 * the "shoot at the cursor" option are each player's own: neither held nor in the receipt; X4's
 * player aim runs on the record's bits. */
static int pstk_own_options;
static volatile LONG pstk_aim_on;
static volatile LONG64 pstk_aim_calls, pstk_aim_replaced, pstk_aim_neutral, pstk_aim_samples,
        pstk_aim_sample_failures, pstk_aim_foreign, pstk_aim_scoped;
#endif

/* ---- The held settings' names (settings.h; the tests read them, the Rust part through its import) ---- */

/* The session's value of each option, held: one turned over in X4's options menu is put back as soon as X4's
 * UI has run (pres_ui_move) and before every step's receipt and replay. Not held: the response curve's
 * points. */
static const char *const pstk_held_names[] = {
        "Auto roll",           "Stop ship in menus", "Aim assist",          "Aim assist",
        "Aim assist",          "Aim assist",         "Aim assist",          "Aim assist",
        "Aim assist",          "Aim assist",         "Collision avoidance", "Toggle boost",
        "Shoot at the cursor", "Inverted steering",  "Inverted steering",   "Yaw into roll",
        "Yaw into roll",       "Yaw into roll",      "Yaw into roll",       "Control settings",
        "Control settings",    "Control settings",   "Control settings",    "Control settings",
        "Control settings",    "Aim assist",         "Aim assist"};
_Static_assert(sizeof(pstk_held_names) / sizeof(*pstk_held_names) == PSTK_HELD, "a name per held setting");

/* ---- Declared here, defined in parts and modules included later ---- */

/* SETA for every player armed (session/seta.h); its only declaration, C in both builds: ui_replay and
 * session/seta.h read it; the Rust part reads it through its import. */
static int seta_armed;
static int pfire_armed; /* players/slots/pilot_fire.h */
/* presentation/ui/replay/conversation_owner/c_kept_stand.h: a conversation that only one PC has */
static int cvo_key_kept(unsigned slot, unsigned id);
static LONG cvo_talk_aside(LONG volatile **at);
static LONG cvo_talk_aside_view(unsigned slot, LONG volatile **at);
static void cvo_talk_back(LONG volatile *at, LONG state);
/* presentation/ui/menus/ui_compslot/c_kept_comm.h: the comm key */
static int uics_comm_on(void);
static int uics_comm_key(const void *handler, int id);
static volatile LONG64 uics_comm_asked, uics_comm_refused, uics_comm_lost;
/* presentation/ui/menus/ui_compslot/c_kept_teleport.h: the two teleport keys */
static int uics_go_on(void);
static int uics_go_key(const void *handler, int id);
static volatile LONG64 uics_go_asked, uics_go_refused;
/* presentation/ui/menus/ui_compslot/c_kept_repeat.h: the keys that put out the last item again */
static int uics_repeat_key(const void *handler, int id);
static volatile LONG64 uics_repeat_sent, uics_repeat_none;
/* presentation/ui/menus/ui_compslot/c_kept_wing.h: the two wing keys */
static int uics_wing_on(void);
static int uics_wing_key(const void *handler, int id);
static volatile LONG64 uics_wing_asked;
static int pbomb_installed; /* players/slots/pilot_bomb.h: the bomb launchers by each slot's record */
static int pbomb_capture_pick(pstk_record *r);
static volatile LONG64 pbomb_pick_crowded;
static int pstk_focused(void);
static int pstk_aim_take(float aim[3], unsigned char *steer); /* the focus rule's aim */
static int paim_armed, paim_script_fire; /* the second: a scripted primary trigger for runs without people */
static int paim_take(unsigned slot, float aim[3], unsigned char *steer);
/* The other pilot modules' status parts and switches the status row (status.h) reads. */
static int pdeath_status(char *out, size_t capacity); /* players/slots/pilot_death.h */
static int pslot_armed;
static int pslot_status(char *out, size_t capacity); /* players/slots/pilot_slots.h */
#ifndef X4MP_RUST_PILOT_PRESENT
static int pres_armed;
#else /* the Rust state as players/slots/pilot_present/rust.h declares it, needed before it */
int *x4pres_state_pres_armed(void);
#define pres_armed (*x4pres_state_pres_armed())
#endif
static int pres_status(char *out, size_t capacity); /* players/slots/pilot_present.h */
#ifndef X4MP_RUST_PILOT_FOOT_BODY
static int pfbody_armed;
#else /* the Rust state as players/on_foot/pilot_foot_body/rust.h declares it, needed before it */
int *x4pfbody_state_pfbody_armed(void);
#define pfbody_armed (*x4pfbody_state_pfbody_armed())
#endif
static int pfbody_status(char *out, size_t capacity); /* players/on_foot/pilot_foot_body.h */
static int pfground_status(char *out, size_t capacity);
static int pfwhy_status(char *out, size_t capacity);
#ifndef X4MP_RUST_PILOT_TELEPORT
static int ptele_armed;
#else /* the Rust state as players/slots/pilot_teleport/rust.h declares it, needed before it */
int *x4ptele_state_ptele_armed(void);
#define ptele_armed (*x4ptele_state_ptele_armed())
#endif
static int ptele_status(char *out, size_t capacity); /* players/slots/pilot_teleport.h */
