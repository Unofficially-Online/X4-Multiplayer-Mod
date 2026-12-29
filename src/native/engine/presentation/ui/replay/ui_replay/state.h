/* UI replay, part: functions of other modules declared ahead, and the module's state. */

/* ---- Modules included later ---- */

static void cvo_restore(void); /* presentation/ui/replay/conversation_owner.h */
static int mpp_armed;
/* players/missions/mission_owners.h: slots 2+ apply the events family in their own scope when armed */
static void mpp_restore_hook(void);

/* ---- Other families' rules, declared before the hooks ---- */

/* Component slot player actions (presentation/ui/menus/ui_compslot.h, included at the end): one native op,
 * its section rule and its apply; the two perform hooks' wrappers for the table below. */
static int uics_event_ok(unsigned slot, unsigned op, const unsigned char *data, unsigned n, const char **why);
static int uics_run(unsigned slot, const unsigned char *data, const char **why);
static int uics_status(char *out, size_t capacity);
static int uipev_event_ok(unsigned slot, const unsigned char *data, unsigned n, const char **why);
static int uipev_run(unsigned slot, const unsigned char *data, const char **why);
static int uipev_status(char *out, size_t capacity);
static unsigned char uics_perform_single(void *container, unsigned index);
static unsigned char uics_perform_multi(void *container, unsigned index);
/* The trade family (presentation/ui/menus/ui_trade.h, included at the end): its two Lua-run ops, its section
 * rule and its part of a pass. */
static int uitrade_event_ok(unsigned slot, unsigned op, const unsigned char *data, unsigned n,
                            const char **why);
static int uitrade_pass(uint64_t tick);
static void uitrade_restore(void);
#ifndef X4MP_RUST_UI_TRADE
static const char *uitrade_why_text;
#else /* the Rust state as presentation/ui/menus/ui_trade/rust.h declares it, needed before it */
const char **x4uitrade_state_uitrade_why_text(void);
#define uitrade_why_text (*x4uitrade_state_uitrade_why_text())
#endif

/* ---- State ---- */

/* X4's functions and the arming: the UI thread, before the first tick. */
static uirep_fns uirep_fn;
/* A word of X4's scripts that is nobody's is being heard, and another PC gives the answer: a call about a
 * thing of this player's own company goes out from here all the same (gate.ui_replay_mute's third). */
static int uirep_owners_word;
#ifndef X4MP_RUST_UI_REPLAY /* the state below; Rust: src/native/rust/engine (rust.h gives it) */
static const char *uirep_stage_name = "off", *uirep_why = "-";
static int uirep_installed, uirep_restored = 1, uirep_pins_checked;
static volatile LONG uirep_replaying; /* the probe applies replayed calls now: they run as they are */
static struct {
    int slot; /* another PC gives this answer: this client's calls go nowhere; -1: this one gives it */
    unsigned calls; /* taken there, or made here */
    unsigned made; /* that answer has run already: its next create here is this rule there; 0: not yet */
    unsigned creates; /* rules made in calls taken here */
} uirep_mutes;
static int uirep_stopped; /* past the window: every wrapper is stock again, wherever the patches still are */
#endif /* X4MP_RUST_UI_REPLAY */
/* The install: the frame thread's pass, and the stop (Rust: hooks_install.rs). */
#ifndef X4MP_RUST_UI_REPLAY
static unsigned char *uirep_page;
static unsigned char uirep_patched[UIREP_HOOKS][5], uirep_site_patched[UIREP_SITES][5];
#endif /* X4MP_RUST_UI_REPLAY */
#ifndef X4MP_RUST_UI_REPLAY /* the state below; Rust: src/native/rust/engine (rust.h gives it) */
/* This client's captured events, and the refusals for the probe's log: the UI thread. */
static uirep_event uirep_queue[UIREP_QUEUE];
static unsigned uirep_queue_head, uirep_queue_count;
static uirep_staged uirep_ring[PILOT_SLOTS][UIREP_RING]; /* staged sections: Lua stages, the apply reads */
static uirep_refusal uirep_refusals[UIREP_REFUSALS];
static unsigned uirep_refusal_head, uirep_refusal_tail;
/* The receipt of the last apply. */
static uint64_t uirep_frame_tick, uirep_frame_hash, uirep_results_hash, uirep_results_tick;
static unsigned uirep_frame_events;
/* Counters of the status row: interlocked. */
static volatile LONG64 uirep_captured, uirep_refused, uirep_taken, uirep_staged_count, uirep_applied_native,
        uirep_applied_lua, uirep_stale, uirep_passed, uirep_scope_start, uirep_scope_stop,
        uirep_scope_refused, uirep_scope_nested, uirep_unavailable, uirep_guard_refused, uirep_target_passed,
        uirep_lua_errors, uirep_waits, uirep_calls_applied, uirep_travel_left;
static volatile LONG64 uirep_ap_placed, uirep_ap_rotated,
        uirep_ap_unnamed; /* AutopilotStart's target sent as its sector and place */
static char uirep_ap_last[UIREP_DETAIL + 48] = "-";
#endif /* X4MP_RUST_UI_REPLAY */
