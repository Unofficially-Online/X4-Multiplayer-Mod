/* Pilot present, part: X4's presentation calls that open the scope: the UI move, the render, a module's own
 * call, the camera's view-bank refill and pick, and the probe's own frame. */

/* ---- The UI's move (VBI slot 6) ---- */

static int pres_lent; /* the scope is open on the HUD helper (pres_ui_lend) */

static int ophud_enter(void);
static void ophud_leave(void);
static int ophud_in_ui; /* presentation/ui/own_predict_hud.h: the HUD on the displayed camera */
static void pres_ui_move_scoped(void *self);
/* The step's word around the whole UI move (determinism/random/frame_word.h: the guard keys the word slot 7 and
 * later see, so no draw of this PC's UI reaches them). */
static void pres_ui_move(void *self) {
    const int fw_entered = fw_ui_enter();
    __try {
        pres_ui_move_scoped(self);
    } __finally {
        fw_ui_leave(fw_entered);
    }
}
static void pres_ui_move_scoped(void *self) {
    ophud_in_ui = 1;
    /* before the scope, as slot 10 orders them: the poses, the camera bank, then the presentation */
    ophud_enter();
    /* drain any flight-control HUD fallback latched on main_thread before X4's UI processes its queue */
    phud_fallback_drain();
    if (!pres_enter()) {
        fpres_view_mark(stats.slot); /* this client's company view in a frame without the scope */
        pstk_fly_show(); /* its own flight options in the menu and on the HUD */
        __try {
            pres_fn.ui_move(self);
        } __finally {
            pstk_fly_shown();
            fpres_view_mark(0);
            ophud_leave();
            ophud_in_ui = 0;
        }
        pstk_settings_after_ui();
        return;
    }
    InterlockedIncrement64(&pres_ui);
    /* the HUD's zone scanners on this slot's zone, before X4's UI move (pilot_hud_zone.h) */
    phz_scope_pass();
    phr_scope_pass();
    /* a gate this slot's ship passed: X4's cockpit effect of the player (pilot_transit.h) */
    ptran_scope_pass();
    /* a field that hurt the ship this slot's player is in: X4's cockpit effect of that field */
    ptran_field_pass();
    __try {
        pres_fn.ui_move(self);
        pres_leave(); /* nothing when the move went to the helper with the scope (pres_ui_lend) */
        pres_paused = 0;
    } __except (pres_fault_filter(GetExceptionInformation(), "ui")) {
        pres_fault_stop();
        /* The fault skipped X4's LeaveCriticalSection at the bottom of the entry. */
        CRITICAL_SECTION *lock = (CRITICAL_SECTION *)((unsigned char *)self + PRES_UI_LOCK);
        if (lock->OwningThread == (HANDLE)(uintptr_t)GetCurrentThreadId()) {
            LeaveCriticalSection(lock);
        }
    }
    ophud_leave();
    ophud_in_ui = 0;
    if (!pres_lent) {
        pstk_settings_after_ui();
    }
    pcen_arm(1); /* census.h: a test switch, off unless set */
}
/* X4MP_PIPE_HUD (perf/pipe_hud): X4's UI move goes to the HUD helper while this thread runs slots 7..9. The presentation
 * scope stays open for it, on the helper's side alone (pres_open is per thread): X4's code of those slots sees slot k's
 * values in X4's player, ours the simulation's rules. The display scope (own_predict_hud.h) closes: those slots read the
 * simulated poses. 1: lent (or nothing to lend); 0: the move stays here. On the MoveWorker, inside pres_ui_move. */
static __attribute__((unused)) int pres_ui_lend(void) {
    if (!pres_active) {
        return 1; /* client 1: X4's player is its own */
    }
    if (!pres_open) {
        return 0;
    }
    pres_leave();
    ophud_leave();
    if (!pres_enter()) {
        return 0;
    }
    pres_opens[1] = 1;
    fpres_opens[1] = fpres_opens[0];
    pres_lent = 1;
    return 1;
}
/* The hand-over's result: `sent` 0 takes the scope back to this thread, still open. */
static __attribute__((unused)) void pres_ui_lent(int sent) {
    if (!pres_lent) {
        return;
    }
    const unsigned closed = sent ? 0u : 1u;
    pres_opens[closed] = 0;
    fpres_opens[closed] = 0;
    pres_lent = sent;
}
/* The helper is done (the MoveWorker waited): the scope is this thread's again, still open. */
static __attribute__((unused)) void pres_ui_mine(void) {
    if (!pres_lent) {
        return;
    }
    pres_opens[0] = pres_opens[1]; /* 0: a stop on the helper closed it */
    fpres_opens[0] = fpres_opens[1];
    pres_opens[1] = 0;
    fpres_opens[1] = 0;
}
/* ... and closes, once the helper's queued events are applied. */
static __attribute__((unused)) void pres_ui_back(void) {
    if (!pres_lent) {
        return;
    }
    pres_lent = 0;
    pres_leave();
    pres_paused = 0;
    pstk_settings_after_ui();
}

/* X4MP_PIPE_HUD=3 (perf/pipe_hud/cameras.rs): the UI move runs on the helper while this thread draws the player's camera,
 * all inside slot 10's scope (pres_render_call): it stays open and both threads are in it. 0: this step has no scope. */
static int pres_settings_due; /* the UI ran in slot 10: its settings pass follows the scope */
static __attribute__((unused)) int pres_ui_share(void) {
    if (!pres_active) {
        return 1;
    }
    if (!pres_open) {
        return 0;
    }
    pres_opens[1] = 1;
    fpres_opens[1] = fpres_opens[0];
    return 1;
}
/* `shared` 0: nothing. The UI move ended (or never went): the scope is this thread's alone again, still open. */
static __attribute__((unused)) void pres_ui_unshare(int shared) {
    if (shared && pres_active) {
        pres_opens[1] = 0;
        fpres_opens[1] = 0;
        pres_settings_due = 1;
    }
}

/* ---- The render (VBI slot 10) and a module's own call ---- */

static void hbox_frame(void); /* presentation/ui/hud_boxes.h: the HUD's boxes to this frame's projections */
/* render_smooth.h: what this call draws against the previous one (a diagnostic, reads only) */
static void rsm_frame(void);
static void pres_render_call(render_rng_fn original, void *self) {
    pcen_disarm(); /* the slots since the UI move (census.h, mid) */
    if (!pres_enter()) {
        if (!pres_failed) {
            hbox_frame();
        }
        rsm_frame();
        fpres_view_mark(stats.slot); /* this client's company view in a frame without the scope */
        pstk_fly_show(); /* the menus move in here too (perf/pipe_hud): this PC's own flight options */
        __try {
            original(self);
        } __finally {
            pstk_fly_shown();
            fpres_view_mark(0);
        }
        return;
    }
    InterlockedIncrement64(&pres_render);
    __try {
        if (pcen_early()) {
            pcen_arm(0); /* census.h, mode 5 */
        }
        hbox_frame();
        rsm_frame();
        if (!pcen_early()) {
            pcen_arm(0); /* census.h: a test switch, off unless set */
        }
        original(self);
        pcen_disarm();
        pres_leave();
    } __except (pres_fault_filter(GetExceptionInformation(), "render")) {
        pcen_disarm();
        pres_fault_stop();
    }
    if (pres_settings_due) {
        pres_settings_due = 0;
        pstk_settings_after_ui();
    }
}
static int pres_local_enter(void) {
    if (!pres_enter()) {
        return 0;
    }
    InterlockedIncrement64(&pres_local);
    return 1;
}
static void pres_local_leave(int entered) {
    if (entered) {
        pres_leave();
    }
}

/* ---- The camera's view-bank refill and pick ---- */

static void pres_refill_call_scoped(void *camera);
/* Each camera's refill draws per PC: under the frame word's guard the step's word is held around it. */
static void pres_refill_call(void *camera) {
    uint64_t word = 0, *rng = fw_hold(&word);
    pres_refill_call_scoped(camera);
    fw_back(rng, word);
}
static void pres_refill_call_scoped(void *camera) {
    if (camera != (void *)pres_camera || !pres_enter()) {
        pres_fn.refill(camera);
        return;
    }
    InterlockedIncrement64(&pres_refills);
    __try {
        pres_fn.refill(camera);
        pwcam_seat_refilled(camera); /* what hits this client's player shakes its picture in the seat too */
        pres_leave();
    } __except (pres_fault_filter(GetExceptionInformation(), "refill")) {
        pres_fault_stop();
    }
}
static void uics_seat_pick(unsigned char *player);
static void uics_seat_hover(unsigned char *player);
/* A click while a menu or the chat box is on this client's screen is that menu's, but X4 asks for the pick behind it
 * all the same. The chair help (uics_seat_pick) took such a click in the open map for one on the chair and seated a
 * player who stood behind it. How many are open the UI script tells once a frame (gate.pilot_foot_menus, the HUD's
 * bars left out). The click that closes a menu is still that menu's: PRES_MENU_AFTER steps. */
#define PRES_MENU_AFTER 3u
static uint64_t pres_menu_step; /* the last step with one open, plus one; 0 none yet */
static void pres_menu_note(void) {
    if (pfoot_lua_menus > 0) {
        pres_menu_step = stats.issued + 1u;
    }
}
static int pres_menu_click(void) {
    return pres_menu_step && stats.issued + 1u - pres_menu_step < PRES_MENU_AFTER;
}
/* The click's pick was asked for: taken over from X4's own call, in the scope that is open. */
static void pres_click_take(void *player) {
    uint32_t asked = 0;
    if (!pres_fn.click || !read_local(X4B(pnat_base, PRES_CLICK_ASKED), &asked, 4) || !asked) {
        return;
    }
    *(volatile uint32_t *)(X4B(pnat_base, PRES_CLICK_ASKED)) = 0; /* as 9fe5e3 does before its call */
    InterlockedIncrement64(&pres_clicks);
    pres_fn.click(player);
    if (!pres_menu_click()) {
        uics_seat_pick(player);
    } else if (pfslot_own_walking()) {
        InterlockedIncrement64(&pres_menu_clicks); /* held back */
    }
}
/* foot_figure.h: the own figure the picks pass, right before they run */
static void ffig_pick_refresh(void);
static void pres_pick_call(void *player) {
    ffig_pick_refresh();
    pres_menu_note();
    if (!pres_enter()) {
        pres_fn.pick(player);
        return;
    }
    InterlockedIncrement64(&pres_picks);
    __try {
        pres_fn.pick(player);
        uics_seat_hover(player);
        pres_click_take(player);
        pres_leave();
    } __except (pres_fault_filter(GetExceptionInformation(), "pick")) {
        pres_fault_stop();
    }
}

/* ---- The probe's own frame ---- */

/* gate.pilot_present_pause / resume: the probe's own frame runs canonical inside slot 6. The resume
 * answers 1 when it opened the scope again: the UI replay's scripted clicks run in it as a person's
 * would, then pause once more. */
static int pres_pause(void) {
    if (!pres_open || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    pres_leave();
    pres_paused = 1;
    return 1;
}
static int pres_resume(void) {
    if (pres_paused && !pres_open) {
        pres_paused = 0;
        return pres_enter();
    }
    return 0;
}
