/* Own predict HUD: the HUD's markers are placed for the camera the picture is drawn with.
 * The own ship and its cockpit camera are drawn ahead of the simulation. The UI's screen projections must use
 * the same displayed pose, or every bracket and lead mark slides off its target while the ship turns.
 * It puts the displayed poses in place around X4's UI step and takes them out at its return. Display only.
 * Turn on: native_gate_own_predict_hud (on in every session; needs native_gate_own_predict = 'present').
 * Limits: render-only frames run no UI step, so markers use the mean display offset of the last step.
 * History: docs/native/history/own_predict_hud.md */

#ifndef X4MP_RUST_OWN_PREDICT_HUD /* the C module; Rust: src/native/rust/engine */
/* Entry points (the Lua bindings are in presentation/render/own_predict/own_predict_lua.h).
 *   ophud_arm()              gate.own_predict_hud_arm: at arming (UI thread)
 *   ophud_ui_move(self)      called by X4: UI::CUIController::Move's entry, on a client with no presentation
 *   ophud_enter(), ophud_leave(), ophud_in_ui
 *                            players/slots/pilot_present.h pres_ui_move: around the presentation scope
 *   ophud_enter_as(force)    gate.own_predict_hud(1|2): after the probe's frame
 *   ophud_restore()          players/input/pilot_native.h: at the session's end, before the presentation's
 *   ophud_status(out, cap)   gate.own_predict_hud_status
 * It calls out through ophud_more_enter and ophud_more_leave (set by presentation/render/render_ahead.h). */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_own_predict_hud   default on; needs native_gate_own_predict = 'present'. A nested entry or a
 *                                 failed restore stops the gate with 184 (own_predict's stop). */

/* ---- State (UI thread) ---- */

static void fpres_view_mark(unsigned slot); /* players/factions/faction_present.h: company vision's frame */
static void phr_first_pass(void); /* players/camera/pilot_hud_rooms.h: player 1's rooms of a dock */

static int ophud_armed, ophud_open, ophud_presented, ophud_followed, ophud_ui_installed, ophud_restored;
#include "presentation/ui/own_predict_hud/c_shared.h"
static uint64_t ophud_enters, ophud_applied, ophud_nested, ophud_unbalanced, ophud_ui_calls, ophud_forced,
        ophud_outside;
static const char *ophud_why = "-";

/* ---- Display scope: enter and leave ---- */

/* 1 = the displayed poses are in place until ophud_leave.
 * force: the diagnostic's own scope, closed by its caller, also when not armed. Otherwise only inside a UI
 * entry of ours, which closes the scope at its return. */
static int ophud_enter_as(int force) {
    if (!force && !ophud_armed) {
        return 0;
    }
    if (!force && !ophud_in_ui) {
        ++ophud_outside;
        return 0;
    }
    if (ophud_open) {
        ++ophud_nested;
        return 0;
    }
    ++ophud_enters;
    ophud_presented = opred_present_enter_as(1);
    if (!ophud_presented) {
        return 0;
    }
    ophud_followed = rdisp_follow_enter(0);
    ophud_open = 1;
    ++ophud_applied;
    if (ophud_more_enter) {
        ophud_more_enter(); /* presentation/render/render_ahead.h: the target's drawn pose */
    }
    if (force && !ophud_armed) {
        ++ophud_forced;
    }
    return 1;
}
static int ophud_enter(void) {
    return ophud_enter_as(0);
}
static void ophud_leave(void) {
    if (!ophud_open) {
        return;
    }
    if (ophud_more_leave) {
        ophud_more_leave();
    }
    rdisp_follow_leave(ophud_followed);
    opred_present_leave(ophud_presented);
    ophud_open = 0;
    ophud_presented = ophud_followed = 0;
}

/* ---- The UI entry on a client without a presentation ---- */

static void ophud_ui_move(void *self) {
    void (*const original)(void *) = (void (*)(void *))(X4P(PRES_UI_MOVE));
    ++ophud_ui_calls;
    const int fw_entered = fw_ui_enter(); /* determinism/random/frame_word.h: client 1's whole UI */
    ophud_in_ui = 1;
    ophud_enter();
    fpres_view_mark(stats.slot); /* this client's company view (company vision's map) */
    phr_first_pass(); /* the rooms of a dock player 1 reached in another player's ship */
    __try {
        original(self);
    } __finally {
        fpres_view_mark(0);
        ophud_leave();
        ophud_in_ui = 0;
        fw_ui_leave(fw_entered);
    }
}

/* ---- Arm and restore ---- */

static int ophud_arm(void) {
    if (ophud_armed) {
        return 1;
    }
    if (GetCurrentThreadId() != ui_thread) {
        ophud_why = "thread";
        return 0;
    }
    if (!opred_armed || opred_mode != OPRED_PRESENT) {
        ophud_why = "own_predict_present";
        return 0;
    }
    if (!rdisp_pins() || !pres_pins()) {
        ophud_why = "pins";
        return 0;
    }
    if (!pres_slot) { /* no presentation here, so pres_ui_move never takes the UI entry: it is ours */
        if (!pnat_swap8(X4B(pnat_base, PRES_UI_ENTRY), (void *)(X4P(PRES_UI_MOVE)), (void *)ophud_ui_move,
                        1)) {
            ophud_why = "ui_entry";
            return 0;
        }
        ophud_ui_installed = 1;
    }
    ophud_restored = 0;
    ophud_armed = 1;
    return 1;
}
/* The session's end (with the pilot pieces): the entry back; a scope still open is closed first. */
static void ophud_restore(void) {
    if (!ophud_armed) {
        return;
    }
    if (GetCurrentThreadId() == ui_thread) {
        ophud_leave();
    }
    if (ophud_ui_installed &&
        pnat_swap8(X4B(pnat_base, PRES_UI_ENTRY), (void *)ophud_ui_move, (void *)(X4P(PRES_UI_MOVE)), 1)) {
        ophud_ui_installed = 0;
    }
    ophud_restored = !ophud_ui_installed;
    ophud_armed = 0;
}

/* ---- Status ---- */

static int ophud_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_int(&row, "armed", ophud_armed);
    status_text(&row, "why", ophud_why);
    status_int(&row, "open", ophud_open);
    status_int(&row, "entry", ophud_ui_installed);
    status_int(&row, "restored", ophud_restored);
    status_u64(&row, "ui_calls", ophud_ui_calls);
    status_u64(&row, "enters", ophud_enters);
    status_u64(&row, "applied", ophud_applied);
    status_u64(&row, "exact", opred_hud_exact);
    status_u64(&row, "provisional", opred_hud_provisional);
    status_u64(&row, "stale", opred_hud_stale);
    status_u64(&row, "refused", opred_hud_refused);
    status_u64(&row, "nested", ophud_nested);
    status_u64(&row, "unbalanced", ophud_unbalanced);
    status_u64(&row, "forced", ophud_forced);
    status_u64(&row, "outside", ophud_outside);
    status_fixed(&row, "offset", opred_hud_offset(), 3);
    return status_length(&row);
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/own_predict_hud/rust_check.h"
#endif
#else
#include "presentation/ui/own_predict_hud/rust.h"
#endif
