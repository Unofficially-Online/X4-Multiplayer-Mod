/* Conversation owner: the world's one conversation belongs to the player who started it.
 * X4 has one conversation for everybody and its MD cues act on "the player"; players 2..N could not talk.
 * The replayed start takes it for its slot; only the owner answers; the four conversation events run in the
 * owner's scope; its dialog and menus show on the owner's screen only. One conversation at a time.
 * Turn on: native_gate_conversation_slots, native_gate_conversation_ends (on; ends off with Linux players).
 * Limits: a conversation MD starts by itself has no owner (player 1's, shown everywhere).
 * History: docs/native/history/conversation_owner.md */

#ifndef X4MP_RUST_CONVERSATION_OWNER /* the C module; Rust: src/native/rust/engine */
/* Entry points (the Lua surface is presentation/ui/replay/lua/conversation_owner_lua.h).
 *   cvo_arm()                     gate.conversation_owner(1): before the first tick; arms the cancel too
 *   cvo_ends_arm()                gate.conversation_ends(1): after cvo_arm, before the first tick
 *   cvo_check(), cvo_frame(tick)  gate.conversation_owner_frame: once per tick in the probe's frame.
 *                                 A dispatch slot no longer ours stops the probe (cvo_why slot_changed).
 *   cvo_take_for(slot, tick, g)   gate.conversation_owner_take: the apply of a replayed start or answer
 *   cvo_click(slot, tick)         gate.conversation_owner_take(slot, 2): slot's click names a person this PC
 *                                 does not have
 *   cvo_free(), cvo_clicked_since(tick), cvo_next_alone(slot), cvo_alone(slot)
 *                                 players/missions/ui_missions sends_push: the question before a click for the
 *                                 conversation, with dynamic sector loading
 *   cvo_may(slot)                 gate.conversation_owner_may at the apply; at the capture,
 *                                 players/missions/ui_missions.h and ui_missions/ui_missions_lua.h
 *   cvo_blocks_stand(slot)        players/on_foot/pilot_foot_slots and players/slots/pilot_teleport, slot 1's
 *                                 GetUpEvent: a player's key to get up or to go to its ship, carried out
 *   cvo_key_kept(slot, id)        players/input/pilot_stock and pilot_foot_guard.h, before they record that
 *                                 key, with dynamic sector loading
 *   cvo_talk_aside(), _back()     players/input/pilot_stock: around X4's own key handler for slot 1
 *   cvo_owner_now()               presentation/ui/menus/md_media.h and md_presentation.h,
 *                                 players/slots/pilot_death.h, presentation/ui/replay/conversation_cancel.h
 *   cvo_join_state(), _restore()  gate.conversation_owner_state, _restore: hot join
 *   cvo_status(out, cap)          gate.conversation_owner_status: the CONVERSATION_OWNER row (bots parse it)
 *   cvo_restore()                 presentation/ui/replay/ui_replay.h uirep_restore, at the stop
 *   called by X4, UI thread       cvo_dispatch_0..3 (event vtable slot 2), cvo_dialog_start (dialog listener
 *                                 slot 322), cvo_menu_open (UI object slot 59) */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_conversation_slots   default on; needs native_gate_missions_per_player and the
 *                                    conversation family
 *   native_gate_conversation_ends    default on; needs the one above. Off in play sessions with Linux players
 *                                    (tools/build_play_overlay.py): the Linux gate has no twin. */

#include "presentation/ui/replay/conversation_owner/types.h"
#include "presentation/ui/replay/conversation_owner/c_shared.h" /* cvo_events: both builds */

/* ---- State ---- */

/* The arming, and the owner of now with its tick and hold: UI thread, the apply and the probe's frame. */
static int cvo_armed, cvo_installed;
static unsigned cvo_owner;
static uint64_t cvo_owner_tick;
static unsigned cvo_owner_grace = CVO_GRACE; /* the owner's hold while the manager stays idle */
/* The slot whose click for the conversation was applied last, and its tick. */
static unsigned cvo_click_slot;
static uint64_t cvo_click_tick;
static unsigned cvo_alone_slot; /* the slot whose next click names a person whom not every PC has, 0 none */
static int cvo_talk_alone; /* the owner's talk is with such a person */
static struct {
    volatile LONG64 again, taken;
    volatile LONG64 queued;
    cvo_execute_fn original;
    int installed;
    unsigned pending;
    uint64_t tick;
    unsigned char *(*manager)(void);
} cvo_md;
#define cvo_again cvo_md.again
#define cvo_md_taken cvo_md.taken
#define cvo_md_queued cvo_md.queued
#define cvo_start_original cvo_md.original
#define cvo_start_installed cvo_md.installed
#define cvo_md_pending cvo_md.pending
#define cvo_md_pending_tick cvo_md.tick
#define cvo_manager cvo_md.manager
static int cvo_owner_left_idle;
/* The owner a release ended, whose finished event comes in the next pass of due events. */
static int cvo_ends_on; /* native_gate_conversation_ends */
static unsigned cvo_ended; /* the owner the last release ended, and that release's tick */
static uint64_t cvo_ended_tick;
static volatile LONG64 cvo_ended_dispatches;
static cvo_dispatch_fn cvo_original[CVO_EVENTS]; /* X4's four dispatch functions */
static int (*cvo_state)(
        int *, int *); /* the manager's state and whether it holds a conversation (tests replace it) */
/* Counters: interlocked. */
static volatile LONG64 cvo_taken, cvo_busy, cvo_released, cvo_expired, cvo_dispatches, cvo_scoped, cvo_inside,
        cvo_unscoped, cvo_leave_failed, cvo_refused;
static const char *cvo_why = "-"; /* why arming failed, or slot_changed */
/* The owner's screen: X4's dialog listener and menu entries, set at arming and the stop. */
static cvo_dialog_fn cvo_dialog_original;
static cvo_menu_fn cvo_menu_original;
static void **cvo_menu_slot_at;
static int cvo_dialog_installed, cvo_menu_installed;
static uintptr_t cvo_menu_vtable_rva;
static volatile LONG64 cvo_dialogs_shown, cvo_dialogs_hidden, cvo_menus_shown, cvo_menus_hidden;

/* ---- Ownership: take, may, release ---- */

/* The manager is idle and holds no conversation. */
static int cvo_idle(void) {
    int state = -1, current = 0;
    return cvo_state && cvo_state(&state, &current) && state == CVO_IDLE && !current;
}
#include "presentation/ui/replay/conversation_owner/talk_waits.h"
/* Once per tick, the probe's frame: the owner of now (0 nobody). */
static unsigned cvo_frame(uint64_t tick) {
    if (cvo_armed) {
        cvo_waits_settle();
    }
    if (!cvo_armed || !cvo_owner) {
        return 0;
    }
    if (!cvo_idle()) {
        cvo_owner_left_idle = 1;
        return cvo_owner;
    }
    if (cvo_owner_left_idle) {
        if (cvo_ends_on) {
            cvo_ended = cvo_owner;
            cvo_ended_tick = tick;
        } /* its finished event comes in the next pass */
        cvo_owner = 0;
        cvo_owner_left_idle = 0;
        InterlockedIncrement64(&cvo_released);
    } else if (tick > cvo_owner_tick + cvo_owner_grace) {
        cvo_owner = 0;
        InterlockedIncrement64(&cvo_expired);
    }
    return cvo_owner;
}
/* The answer to a question for the conversation, on this PC: nobody has it, a script neither. With dynamic sector
 * loading a talk with a person whom only one PC has runs there alone, so a click asks every PC first
 * (players/missions/ui_missions asks_run). Stricter than cvo_take_for: between a take and X4's start a PC that took
 * nothing would say yes, so the one that took says no, its own slot asking or another. */
static __attribute__((unused)) int cvo_free(void) {
    return cvo_armed && !cvo_owner && cvo_idle();
}
/* The slot whose click for the conversation was applied after `tick`, whatever became of it; 0 nobody's. */
static __attribute__((unused)) unsigned cvo_clicked_since(uint64_t tick) {
    return cvo_armed && cvo_click_tick > tick ? cvo_click_slot : 0;
}
/* The apply of slot's click for the conversation: with a person this PC does not have (gone) nothing more.
 * 1 when the answers said that not every PC has the person. */
static int cvo_click(unsigned slot, uint64_t tick) {
    const int alone = cvo_alone_slot == slot;
    cvo_click_slot = slot;
    cvo_click_tick = tick;
    cvo_alone_slot = 0;
    return alone;
}
/* The answers to slot's question said that not every PC has the person of the talk that begins next; 0: a new
 * question. */
static __attribute__((unused)) void cvo_next_alone(unsigned slot) {
    cvo_alone_slot = slot;
}
/* The conversation is slot's, with a person whom not every PC has: it changes nothing all of them share. */
static __attribute__((unused)) int cvo_alone(unsigned slot) {
    return cvo_armed && cvo_owner == slot && cvo_talk_alone;
}
/* Arming: a new session has seen no click and no talk. */
static void cvo_clicks_reset(void) {
    cvo_click_slot = cvo_alone_slot = 0;
    cvo_click_tick = 0;
    cvo_talk_alone = 0;
}
/* The apply of slot's replayed start (grace CVO_GRACE) or answer (CVO_ANSWER_GRACE).
 * 1 the conversation is slot's, 0 busy: the same on every client. */
static int cvo_take_for(unsigned slot, uint64_t tick, unsigned grace) {
    if (!cvo_armed || slot < 1 || slot > PILOT_SLOTS) {
        return 0;
    }
    const int alone = cvo_click(slot, tick);
    if (cvo_owner == slot && !cvo_owner_left_idle && cvo_idle()) { /* its own again: nothing started yet */
        cvo_waits.runs = 0;
        cvo_talk_alone = alone;
        cvo_owner_tick = tick;
        cvo_owner_grace = grace;
        InterlockedIncrement64(&cvo_again);
        return 1;
    }
    if (cvo_owner || !cvo_idle()) {
        InterlockedIncrement64(&cvo_busy);
        return 0;
    }
    cvo_owner = slot;
    cvo_talk_alone = alone;
    cvo_owner_tick = tick;
    cvo_owner_left_idle = 0;
    cvo_waits.runs = 0;
    cvo_owner_grace = grace;
    InterlockedIncrement64(&cvo_taken);
    return 1;
}
/* A start's take: the tests' shorthand. */
static __attribute__((unused)) int cvo_take(unsigned slot, uint64_t tick) {
    return cvo_take_for(slot, tick, CVO_GRACE);
}
/* The conversation's owner slot, 0 nobody or not armed: whose client shows its picture (md_media.h talk). */
/* A choice wheel removes only its own player's local walking controls. */
static int cvo_own_choices(unsigned slot) {
    int state = -1, current = 0;
    return slot && cvo_armed && (cvo_owner == slot || (slot == 1 && !cvo_owner)) && cvo_state &&
           cvo_state(&state, &current) && state == 5 && current;
}
/* This client's own active speech or choice wheel legitimately holds one first-person count. */
static int cvo_own_speaking(unsigned slot) {
    int state = -1, current = 0;
    return slot && cvo_armed && (cvo_owner == slot || (slot == 1 && !cvo_owner)) && cvo_state &&
           cvo_state(&state, &current) && current && state >= 3 && state <= 5;
}
static int uimis_conv_state(int *state, int *current);
/* Another player's active talk that took one hold on the walking keys (c_kept_mode.h). */
static int cvo_mode_unheld(void);
static int cvo_other_speaking(unsigned slot) {
    int state = -1, current = 0;
    return slot && cvo_armed && cvo_owner && cvo_owner != slot && cvo_state && cvo_state(&state, &current) &&
           current && state >= 3 && state <= 5 && !cvo_mode_unheld();
}
/* Whether a conversation blocks `slot` from standing up or teleporting to its ship when its key is carried out, on
 * every PC. With sector loading on no PC asks its own conversation then: the presser's PC did (c_kept_stand.h). */
static int cvo_blocks_stand(unsigned slot) {
    return !cvo_talk_local() && cvo_talk_keeps(slot);
}
static unsigned cvo_event_slot;
static unsigned cvo_event_slot_now(void) {
    return cvo_armed ? cvo_event_slot : 0;
}
static unsigned cvo_owner_now(void) {
    return cvo_armed ? cvo_owner : 0;
}
/* May slot answer the conversation of now? Its owner may; slot 1 also when nobody owns it (MD started it). */
static int cvo_may(unsigned slot) {
    if (!cvo_armed) {
        return slot == 1;
    }
    if (cvo_owner ? cvo_owner == slot : slot == 1) {
        return 1;
    }
    InterlockedIncrement64(&cvo_refused);
    return 0;
}

/* ---- Event dispatch in the owner's scope ---- */

/* The manager can post the start after the initiating MD frame has returned. The next
 * unowned start takes the recent mark, unless its own frame already supplies a player. */
static void cvo_md_take(unsigned i) {
    if (!cvo_armed || i || GetCurrentThreadId() != ui_thread) {
        return;
    }
    const unsigned frame = mpp_show_slot(), framed = frame >= 2 && frame <= PILOT_SLOTS;
    const int marked = cvo_md_pending && stats.issued <= cvo_md_pending_tick + CVO_MD_PENDING;
    unsigned k = framed ? frame : marked ? cvo_md_pending : 0;
    int handed = 0;
    if (cvo_waits.on) {
        /* asked although somebody holds the talk: this one has left the line. One of ours that is nobody's stays
         * nobody's; a talk that is none of ours is the player's whose frame runs. */
        const unsigned own = cvo_waits_begin(cvo_manager ? cvo_manager() : NULL, k);
        k = own != CVO_WAIT_UNKNOWN ? own : framed ? frame : 0;
        handed = cvo_waits_hands(own);
        if (cvo_waits_follows(own)) {
            InterlockedIncrement64(&cvo_waits.followed);
            cvo_owner = 0; /* nobody's stays nobody's; its finished event came before this one */
            cvo_owner_left_idle = 0;
            cvo_talk_alone = 0;
        }
    }
    if (handed) {
        InterlockedIncrement64(&cvo_waits.handed);
    } else if (cvo_owner) {
        cvo_waits.runs = 1;
        return;
    }
    if (k) {
        cvo_owner = k;
        cvo_owner_tick = stats.issued;
        cvo_owner_left_idle = 0;
        cvo_owner_grace = CVO_GRACE;
        cvo_talk_alone = 0;
        cvo_md_pending = 0;
        InterlockedIncrement64(&cvo_md_taken);
        cvo_waits.runs = 1;
    }
}

/* One conversation event to one listener, inside the owner's scope with the generation open.
 * MD's conversation cues then see that player, and the instances they make are that player's. */
static uint64_t cvo_dispatch(unsigned i, void *event, void *listener, void *source, double time) {
    cvo_md_take(i);
    unsigned k = cvo_armed ? cvo_owner : 0;
    int entered = 0, opened = 0;
    if (cvo_armed && cvo_ends_on && i == CVO_FINISHED && cvo_ended &&
        stats.issued <= cvo_ended_tick + CVO_ENDED) { /* the ended one: X4 delivers it a pass late */
        k = cvo_ended;
        InterlockedIncrement64(&cvo_ended_dispatches);
    }
    InterlockedIncrement64(&cvo_dispatches);
    if (k >= 2 && GetCurrentThreadId() == ui_thread) {
        if (pstk_scope_slot == k) {
            InterlockedIncrement64(&cvo_inside);
            if (!mpp_generating) {
                opened = mpp_generate(k);
            }
        } else if (!pstk_scope_slot && mpp_call_enter(k)) {
            entered = 1;
            InterlockedIncrement64(&cvo_scoped);
            mpp_generate(k);
        } else {
            InterlockedIncrement64(&cvo_unscoped);
        }
    }
    /* A script called by this event can open a menu from an otherwise unowned frame. */
    const unsigned previous = cvo_event_slot;
    if (GetCurrentThreadId() == ui_thread) {
        cvo_event_slot = k <= PILOT_SLOTS ? k : 0;
    }
    const uint64_t result = cvo_original[i](event, listener, source, time);
    cvo_event_slot = previous;
    if (entered) {
        if (!mpp_call_leave(k)) {
            InterlockedIncrement64(&cvo_leave_failed);
        }
    } else if (opened) {
        mpp_generate(0);
    }
    return result;
}
static uint64_t cvo_dispatch_0(void *e, void *l, void *s, double t) {
    return cvo_dispatch(0, e, l, s, t);
}
static uint64_t cvo_dispatch_1(void *e, void *l, void *s, double t) {
    return cvo_dispatch(1, e, l, s, t);
}
static uint64_t cvo_dispatch_2(void *e, void *l, void *s, double t) {
    return cvo_dispatch(2, e, l, s, t);
}
static uint64_t cvo_dispatch_3(void *e, void *l, void *s, double t) {
    return cvo_dispatch(3, e, l, s, t);
}
#include "presentation/ui/replay/conversation_owner/c_kept_wrappers.h" /* cvo_wrappers: both builds */

/* ---- The four dispatch slots: pins, install, check, restore ---- */

#include "presentation/ui/replay/conversation_owner/c_kept_slots.h" /* both builds */
static int cvo_intact_at(const unsigned char *at) {
    for (unsigned i = 0; i < CVO_EVENTS; i++) {
        if (*cvo_slot(at, i) != (void *)cvo_wrappers[i]) {
            return 0;
        }
    }
    return 1;
}
static void cvo_restore_at(unsigned char *at) {
    if (!cvo_installed) {
        return;
    }
    for (unsigned i = CVO_EVENTS; i-- > 0;) {
        cvo_swap(at, i, (void *)cvo_wrappers[i], (void *)cvo_original[i]);
    }
    cvo_installed = 0;
    cvo_owner = 0;
    cvo_ended = 0;
}
static int cvo_install_at(unsigned char *at) {
    for (unsigned i = 0; i < CVO_EVENTS; i++) {
        cvo_original[i] = (cvo_dispatch_fn)*cvo_slot(at, i);
        if (!cvo_swap(at, i, (void *)cvo_original[i], (void *)cvo_wrappers[i])) {
            while (i-- > 0) {
                cvo_swap(at, i, (void *)cvo_wrappers[i], (void *)cvo_original[i]);
            }
            return 0;
        }
    }
    cvo_installed = 1;
    return 1;
}

/* ---- The owner's screen only ---- */

/* A dialog and the menus a conversation opens are UI: shown on the owner's client only.
 * The conversation itself runs on every client. */

/* This client shows nothing of the conversation of now: it has an owner, and the owner is another slot. */
static int cvo_foreign(void) {
    return cvo_armed && cvo_owner && cvo_owner != stats.slot;
}
#include "presentation/ui/replay/conversation_owner/c_kept_screen.h" /* both builds */
#include "presentation/ui/replay/conversation_owner/c_kept_stand.h" /* both builds */
static int cvo_screen_install(void) {
    void **dialog = (void **)(X4P(CVO_DIALOG_VTABLE) + 8u * CVO_DIALOG_SLOT);
    cvo_dialog_original = (cvo_dialog_fn)*dialog;
    if (!cvo_slot_swap(dialog, (void *)cvo_dialog_original, (void *)cvo_dialog_start)) {
        return 0;
    }
    cvo_dialog_installed = 1;
    void **menu = cvo_menu_slot_find();
    if (menu) {
        cvo_menu_original = (cvo_menu_fn)*menu;
        if (cvo_slot_swap(menu, (void *)cvo_menu_original, (void *)cvo_menu_open)) {
            cvo_menu_slot_at = menu;
            cvo_menu_installed = 1;
        }
    }
    return 1;
}
static void cvo_screen_restore(void) {
    if (cvo_menu_installed &&
        cvo_slot_swap(cvo_menu_slot_at, (void *)cvo_menu_open, (void *)cvo_menu_original)) {
        cvo_menu_installed = 0;
    }
    if (cvo_dialog_installed && cvo_slot_swap((void **)(X4P(CVO_DIALOG_VTABLE) + 8u * CVO_DIALOG_SLOT),
                                              (void *)cvo_dialog_start, (void *)cvo_dialog_original)) {
        cvo_dialog_installed = 0;
    }
}
static int cvo_screen_intact(void) {
    return (!cvo_dialog_installed ||
            *(void **)(X4P(CVO_DIALOG_VTABLE) + 8u * CVO_DIALOG_SLOT) == (void *)cvo_dialog_start) &&
           (!cvo_menu_installed || *cvo_menu_slot_at == (void *)cvo_menu_open);
}

#include "presentation/ui/replay/conversation_owner/start.h"

/* ---- Arm, check, restore ---- */

#include "presentation/ui/replay/conversation_owner/c_kept_mode.h"
static void cvo_restore(void) {
    cvo_end_restore();
    cvo_mode_restore();
    cvc_restore();
    cvo_stand_restore_at(image);
    cvo_start_restore_at(image);
    cvo_screen_restore();
    cvo_restore_at(image);
    cvo_armed = 0;
}
static void cvo_arm_look(void) {
    cvo_mode_reset();
    if (!cvo_mode_install()) {
        cvo_mode_restore();
    }
    cvo_end_reset();
    if (!cvo_end_install()) {
        cvo_end_restore();
    }
}
static int cvo_arm(void) {
    if (cvo_armed) {
        return 1;
    }
    if (stats.issued) {
        cvo_why = "late";
        return 0;
    } /* before the first tick, as every module the probe arms */
    if (!mpp_armed) {
        cvo_why = "needs_missions_per_player";
        return 0;
    }
    if (!(uirep_families & UIREP_FAMILY_CONVERSATION)) {
        cvo_why = "needs_conversation_family";
        return 0;
    }
    if (!cvo_pins(image, (uintptr_t)image)) {
        cvo_why = "pins";
        return 0;
    }
    if (!cvo_screen_pins(image, (uintptr_t)image)) {
        cvo_why = "screen_pins";
        return 0;
    }
    if (!cvo_install_at(image)) {
        cvo_why = "install";
        return 0;
    }
    if (!cvo_screen_install()) {
        cvo_restore_at(image);
        cvo_why = "screen_install";
        return 0;
    }
    cvo_state = uimis_conv_state;
    cvo_owner = 0;
    cvo_owner_tick = 0;
    cvo_owner_left_idle = 0;
    cvo_owner_grace = CVO_GRACE;
    cvo_clicks_reset();
    cvo_again = 0;
    cvo_md_taken = 0;
    cvo_manager = cvo_manager_native;
    cvo_md_pending = 0;
    cvo_md_pending_tick = 0;
    cvo_md_queued = 0;
    cvo_waits_reset(cvo_waits_asked());
    if (cvo_start_pins(image, (uintptr_t)image)) {
        cvo_start_install_at(image);
    }
    cvo_taken = cvo_busy = cvo_released = cvo_expired = cvo_dispatches = cvo_scoped = cvo_inside =
            cvo_unscoped = cvo_leave_failed = cvo_refused = 0;
    cvo_dialogs_shown = cvo_dialogs_hidden = cvo_menus_shown = cvo_menus_hidden = 0;
    cvc_install(); /* a menu opened on one client cancels nobody else's conversation */
    (void)cvo_stand_install_at(image);
    cvo_arm_look();
    cvo_why = "-";
    cvo_armed = 1;
    return 1;
}
/* 1 while the four dispatch slots are ours (asked once per tick with the frame). */
static int cvo_check(void) {
    if (!cvo_armed) {
        return 1;
    }
    if (cvo_installed && cvo_intact_at(image) && cvo_screen_intact() && cvc_intact() &&
        cvo_stand_intact_at(image) && cvo_start_intact_at(image) && cvo_mode_intact() && cvo_end_intact()) {
        return 1;
    }
    cvo_why = "slot_changed";
    return 0;
}

/* ---- Hot join ---- */

#include "presentation/ui/replay/conversation_owner/c_kept_join.h" /* both builds */

/* ---- Status ---- */

static void cvo_cancel_status(status_row *row) {
    status_key(row, "cancel");
    status_append_int(row, cvc_installed);
    status_append_text(row, "/");
    status_append_i64(row, cvc_kept);
    status_append_text(row, "/");
    status_append_i64(row, cvc_refused);
    status_append_text(row, "/");
    status_append_i64(row, cvc_passed);
    status_append_text(row, "/");
    status_append_i64(row, cvc_sent);
    status_append_text(row, ":");
    status_append_text(row, cvc_why);
}

/* The CONVERSATION_OWNER row; the length, 0 when it does not fit. Bots parse it: keys and order stay. */
static void cvo_end_status(status_row *row) {
    if (cvo_end_installed[0] && cvo_end_installed[1]) {
        status_i64(row, "end", cvo_end_calls);
        status_append_text(row, "/");
        status_append_i64(row, cvo_end_scoped);
        status_append_text(row, "/");
        status_append_i64(row, cvo_end_inside);
        status_append_text(row, "/");
        status_append_i64(row, cvo_end_unscoped);
    } else {
        status_text(row, "end", "-");
    }
    status_i64(row, "look", cvo_look_stale);
    status_append_text(row, "/");
    status_append_uint(row, cvo_look_slot);
    status_i64(row, "camera", cvo_kind_camera);
}
static void cvo_mode_status(status_row *row) {
    if (cvo_mode_installed[0] && cvo_mode_installed[1]) {
        status_int(row, "mode", cvo_mode_last);
        status_append_text(row, "/");
        status_append_uint(row, cvo_mode_owner);
        status_append_text(row, "/");
        status_append_i64(row, cvo_mode_calls);
        status_append_text(row, "/");
        status_append_i64(row, cvo_mode_scoped);
        status_append_text(row, "/");
        status_append_i64(row, cvo_mode_inside);
        status_append_text(row, "/");
        status_append_i64(row, cvo_mode_unscoped);
    } else {
        status_text(row, "mode", "-");
    }
    if (cvo_turn_installed) {
        status_i64(row, "turn", cvo_turn_ours);
        status_append_text(row, "/");
        status_append_i64(row, cvo_turn_x4);
        status_append_text(row, "/");
        status_append_i64(row, cvo_turn_failed);
        status_append_text(row, " ");
        status_append_fixed(row, cvo_turn_last[0], 2);
        status_append_text(row, ",");
        status_append_fixed(row, cvo_turn_last[1], 2);
    } else {
        status_text(row, "turn", "-");
    }
}
static void cvo_screen_status(status_row *row) {
    status_key(row, "screen");
    status_append_int(row, cvo_dialog_installed);
    status_append_text(row, ":");
    status_append_text(row, cvo_menu_installed ? "menu" : "menu_absent");
    status_key(row, "dialogs");
    status_append_i64(row, cvo_dialogs_shown);
    status_append_text(row, "/");
    status_append_i64(row, cvo_dialogs_hidden);
    status_key(row, "menus");
    status_append_i64(row, cvo_menus_shown);
    status_append_text(row, "/");
    status_append_i64(row, cvo_menus_hidden);
    status_hex_u64(row, "menu_vtable", cvo_menu_vtable_rva);
    cvo_cancel_status(row);
}
static int cvo_status(char *out, size_t cap) {
    int state = -1, current = 0;
    if (cvo_state) {
        cvo_state(&state, &current);
    }
    status_row row = status_begin(out, cap);
    status_int(&row, "armed", cvo_armed);
    status_text(&row, "why", cvo_why);
    status_uint(&row, "owner", cvo_owner);
    status_u64(&row, "since", cvo_owner_tick);
    status_int(&row, "left_idle", cvo_owner_left_idle);
    status_key(&row, "manager");
    status_append_int(&row, state);
    status_append_text(&row, ".");
    status_append_int(&row, current);
    status_i64(&row, "taken", cvo_taken);
    status_i64(&row, "busy", cvo_busy);
    status_i64(&row, "released", cvo_released);
    status_i64(&row, "expired", cvo_expired);
    status_i64(&row, "refused", cvo_refused);
    status_i64(&row, "dispatches", cvo_dispatches);
    status_i64(&row, "scoped", cvo_scoped);
    status_i64(&row, "inside", cvo_inside);
    status_i64(&row, "unscoped", cvo_unscoped);
    status_i64(&row, "leave_failed", cvo_leave_failed);
    cvo_screen_status(&row);
    status_key(&row, "ends");
    status_append_int(&row, cvo_ends_on);
    status_append_text(&row, "/");
    status_append_uint(&row, cvo_ended);
    status_append_text(&row, "/");
    status_append_u64(&row, cvo_ended_tick);
    status_append_text(&row, "/");
    status_append_i64(&row, cvo_ended_dispatches);
    status_uint(&row, "grace", cvo_owner_grace);
    status_i64(&row, "again", cvo_again);
    if (status_fits(&row)) {
        const int more = cvc_status_more(status_at(&row), status_room(&row));
        if (more > 0) {
            status_counted(&row, more);
        } else if (status_room(&row)) {
            *status_at(&row) = 0;
        }
    }
    cvo_md_status(&row);
    cvo_mode_status(&row);
    cvo_end_status(&row);
    return status_end(&row);
}

/* ---- Conversation ends ---- */

/* gate.conversation_ends(1): after gate.conversation_owner(1), before the first tick. Later: yes when
 * it is on, and what it has noted stays (scripts that start again). */
static int cvo_ends_arm(void) {
    if (!cvo_armed || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (stats.issued) {
        return cvo_ends_on;
    }
    cvo_ended = 0;
    cvo_ended_dispatches = 0;
    cvo_ends_on = 1;
    return 1;
}
#else
#include "presentation/ui/replay/conversation_owner/rust.h"
#endif
