/* UI replay, part: install, check, uninstall; the pass, the restore, the arming. */

/* ---- Install, check, uninstall ---- */

/* The page is searched from the image's middle; each stride reaches the code between these two RVAs. */
#define UIREP_PAGE_NEAR 0x800000u
#define UIREP_REACH_LOW 0x100000u
#define UIREP_REACH_HIGH 0xe00000u
#ifndef X4MP_RUST_UI_REPLAY /* the install; Rust: hooks_install.rs */
static unsigned char *uirep_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4B(pnat_base, UIREP_PAGE_NEAR)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), UIREP_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            intptr_t a = (intptr_t)p - (intptr_t)(X4B(pnat_base, UIREP_REACH_LOW)),
                     b = (intptr_t)p - (intptr_t)(X4B(pnat_base, UIREP_REACH_HIGH));
            if (a > INT32_MIN + 0x10000 && a < INT32_MAX - 0x10000 && b > INT32_MIN + 0x10000 &&
                b < INT32_MAX - 0x10000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
#endif /* X4MP_RUST_UI_REPLAY */
static int uics_hooks_wanted(
        void); /* presentation/ui/menus/ui_compslot.h: its two perform hooks only while it is armed */
#ifndef X4MP_RUST_UI_REPLAY
static int uirep_hook_used(unsigned i) {
    if (i == UIREP_H_CS_SINGLE || i == UIREP_H_CS_MULTI) {
        return uics_hooks_wanted();
    }
    return !uirep_hooks[i].family || (uirep_families & uirep_hooks[i].family);
}
static unsigned char *uirep_stride(unsigned i) {
    return uirep_page + UIREP_STRIDE * i;
}
static int uirep_site_used(unsigned i) {
    return (uirep_families & (i == UIREP_S_POINT_LABEL ? UIREP_FAMILY_QUEUE : UIREP_FAMILY_TARGET)) != 0;
}
static unsigned char *uirep_site_stride(unsigned i) {
    return uirep_page + UIREP_STRIDE * (UIREP_HOOKS + i);
}
/* The label's block: the number without its company's thousands, X4's test again, and its two ways on. */
static unsigned uirep_write_label(unsigned char *p) {
    static const unsigned char number[21] = {
            0x81, 0xfe, 0xe8, 0x03, 0x00, 0x00, 0x72, 0x08, /* again: cmp esi,1000; jb test */
            0x81, 0xee, 0xe8, 0x03, 0x00, 0x00, 0xeb, 0xf0, /* sub esi,1000; jmp again */
            0x83, 0xfe, 0x18, 0x77, 0x0e};                  /* test: cmp esi,24; ja over the 14-byte jump */
    unsigned n = sizeof(number);
    memcpy(p, number, sizeof(number));
    n += pview_abs_jump(p + n, X4B(pnat_base, uirep_sites[UIREP_S_POINT_LABEL].resume));
    n += pview_abs_jump(p + n, X4B(pnat_base, UIREP_LABEL_NUMBERED));
    return n;
}
/* mov rcx,rbx; [mov rdx,r13;] mov rax,stub; call rax; jmp [rip] resume: the frame is X4's, aligned, with its
 * shadow space, and rbx, r13 and rdi (zero) survive the stub. */
static unsigned uirep_write_site(unsigned i, unsigned char *p) {
    static const unsigned char head[8] = {0x48, 0x8b, 0xd8, 0x48, 0x85, 0xc0, 0x75, 0x0e},
                               mov_rcx[3] = {0x48, 0x89, 0xd9}, mov_rdx[3] = {0x4c, 0x89, 0xea},
                               call_rax[3] = {0xff, 0xd0, 0x90}; /* and a nop: x4/unwind.h, Wine */
    void *stub = i == UIREP_S_TARGET_SET ? (void *)uirep_target_set_stub : (void *)uirep_target_clear_stub;
    unsigned n = 0;
    memset(p, 0xcc, UIREP_STRIDE);
    if (i == UIREP_S_POINT_LABEL) {
        return uirep_write_label(p);
    }
    if (i ==
        UIREP_S_TARGET_CLEAR) { /* no component: the stock error path; the jne hops over this 14-byte jump */
        memcpy(p, head, 8);
        n = 8;
        n += pview_abs_jump(p + n, X4B(pnat_base, UIREP_CLEAR_ERROR));
    }
    memcpy(p + n, mov_rcx, 3);
    n += 3;
    if (i == UIREP_S_TARGET_SET) {
        memcpy(p + n, mov_rdx, 3);
        n += 3;
    }
    n += pview_mov_rax(p + n, stub);
    memcpy(p + n, call_rax, 3);
    n += 3;
    n += pview_abs_jump(p + n, X4B(pnat_base, uirep_sites[i].resume));
    return n;
}
/* The site blocks' unwind entries (x4/unwind.h): each runs in its site's frame (jumped to), moves no stack to
 * its call. */
static int uirep_unwind(void) {
    for (unsigned i = 0; i < UIREP_SITES; i++) {
        if (!unwind_stub_add_in(pnat_base, "ui_replay target", uirep_site_stride(i), UIREP_STRIDE,
                                uirep_sites[i].rva, NULL, 0)) {
            return 0;
        }
    }
    return 1;
}
static void uirep_write_hook(unsigned i, unsigned char *p) {
    memset(p, 0xcc, UIREP_STRIDE);
    const unsigned copied = uirep_hook_copy(i, p);
    pview_abs_jump(p + copied, X4B(pnat_base, uirep_hooks[i].rva) + uirep_hooks[i].prefix);
    pview_abs_jump(p + UIREP_STUB, uirep_hooks[i].wrapper);
}
static int uirep_write(unsigned rva, const unsigned char *expected, const unsigned char *value) {
    return pview_cas(rva, expected, value, 5);
}
static void uirep_uninstall(void) {
    ppar_ui_thread_restore();
    x4step_move_reset();
    for (unsigned i = UIREP_SITES; i-- > 0;) {
        if (!uirep_site_used(i) || !uirep_page ||
            memcmp(X4B(pnat_base, uirep_sites[i].rva), uirep_site_patched[i], 5)) {
            continue;
        }
        uirep_write(uirep_sites[i].rva, uirep_site_patched[i], uirep_sites[i].bytes);
    }
    for (unsigned i = UIREP_HOOKS; i-- > 0;) {
        if (!uirep_hook_used(i) || !uirep_page ||
            memcmp(X4B(pnat_base, uirep_hooks[i].rva), uirep_patched[i], 5)) {
            continue;
        }
        uirep_write(uirep_hooks[i].rva, uirep_patched[i], UIREP_HOOK_BYTES(i));
    }
    int clean = 1;
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        if (uirep_hook_used(i) && uirep_page &&
            memcmp(X4B(pnat_base, uirep_hooks[i].rva), UIREP_HOOK_BYTES(i), 5)) {
            clean = 0;
        }
    }
    for (unsigned i = 0; i < UIREP_SITES; i++) {
        if (uirep_site_used(i) && uirep_page &&
            memcmp(X4B(pnat_base, uirep_sites[i].rva), uirep_sites[i].bytes, 5)) {
            clean = 0;
        }
    }
    uirep_restored = clean;
    if (clean) {
        uirep_installed = 0;
    }
}
static int uirep_install(void) {
    if (uirep_installed) {
        return 1;
    }
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        if (uirep_hook_used(i) &&
            memcmp(X4B(pnat_base, uirep_hooks[i].rva), UIREP_HOOK_BYTES(i), uirep_hooks[i].prefix)) {
            return 0;
        }
    }
    for (unsigned i = 0; i < UIREP_SITES; i++) {
        if (uirep_site_used(i) && memcmp(X4B(pnat_base, uirep_sites[i].rva), uirep_sites[i].bytes, 5)) {
            return 0;
        }
    }
    if (!uirep_page && !(uirep_page = uirep_alloc_page())) {
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(uirep_page, UIREP_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        uirep_write_hook(i, uirep_stride(i));
    }
    for (unsigned i = 0; i < UIREP_SITES; i++) {
        uirep_write_site(i, uirep_site_stride(i));
    }
    if (!VirtualProtect(uirep_page, UIREP_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), uirep_page, UIREP_PAGE);
    if (!uirep_unwind()) {
        return 0;
    }
    if (!uirep_fn.ui_move) {
        uirep_fn.ui_move = (void (*)(void *))uirep_stride(UIREP_H_UI);
    }
    if (!uirep_fn.start) {
        uirep_fn.start = (uirep_activity_fn)uirep_stride(UIREP_H_START);
    }
    if (!uirep_fn.stop) {
        uirep_fn.stop = (uirep_activity_fn)uirep_stride(UIREP_H_STOP);
    }
    for (unsigned i = UIREP_H_CLEAR; i < UIREP_HOOKS; i++) {
        if (!uirep_fn.forward[i]) {
            uirep_fn.forward[i] = (uirep_forward_fn)uirep_stride(i); /* guards and calls */
        }
    }
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        int32_t rel = (int32_t)((intptr_t)(uirep_stride(i) + UIREP_STUB) -
                                (intptr_t)(X4B(pnat_base, uirep_hooks[i].rva) + 5));
        uirep_patched[i][0] = 0xe9;
        memcpy(uirep_patched[i] + 1, &rel, 4);
    }
    for (unsigned i = 0; i < UIREP_SITES; i++) {
        int32_t rel = (int32_t)((intptr_t)uirep_site_stride(i) -
                                (intptr_t)(X4B(pnat_base, uirep_sites[i].rva) + 5));
        uirep_site_patched[i][0] = 0xe9;
        memcpy(uirep_site_patched[i] + 1, &rel, 4);
    }
    uirep_restored = 0;
    uirep_installed = 1;
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        if (uirep_hook_used(i) && !uirep_write(uirep_hooks[i].rva, UIREP_HOOK_BYTES(i), uirep_patched[i])) {
            uirep_uninstall();
            uirep_installed = 0;
            return 0;
        }
    }
    for (unsigned i = 0; i < UIREP_SITES; i++) {
        if (uirep_site_used(i) && !uirep_write(uirep_sites[i].rva, uirep_sites[i].bytes, uirep_site_patched[i])) {
            uirep_uninstall();
            uirep_installed = 0;
            return 0;
        }
    }
    uicode_installed();
    ppar_ui_thread_install();
    return 1;
}
static int uirep_intact(void) {
    if (!uirep_installed || !uirep_page) {
        return 0;
    }
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        if (uirep_hook_used(i) && memcmp(X4B(pnat_base, uirep_hooks[i].rva), uirep_patched[i], 5)) {
            return 0;
        }
    }
    for (unsigned i = 0; i < UIREP_SITES; i++) {
        if (uirep_site_used(i) && memcmp(X4B(pnat_base, uirep_sites[i].rva), uirep_site_patched[i], 5)) {
            return 0;
        }
    }
    return 1;
}
#endif /* X4MP_RUST_UI_REPLAY */

/* ---- Pass, restore, arming ---- */

/* The UI guard (presentation/ui/replay/ui_guard.h, included at the end): its pass and restore ride the
 * replay's. */
static int uiguard_armed;
#ifndef X4MP_RUST_UI_GUARD
static const char *uiguard_why_text;
#else /* the Rust state as presentation/ui/replay/ui_guard/rust.h declares it, needed before it */
const char **x4uig_state_uiguard_why_text(void);
#define uiguard_why_text (*x4uig_state_uiguard_why_text())
#endif
static int uiguard_pass(uint64_t tick);
static void uiguard_admit_wait(void); /* core/gate/boot.h: the load comes next */
static int uiguard_end_wait(void);
static void uiguard_restore(void);
static int uibuild_plot_intact(void);
static void uibuild_plot_restore(void);
#ifndef X4MP_RUST_UI_REPLAY /* Rust: passes_run.rs */
static int uirep_guard_pass(uint64_t tick) {
    return (uitrade_pass(tick) || uirep_fail(uitrade_why_text)) &&
           (uifac_pass(tick) || uirep_fail(uifac_why)) &&
           (uiguard_pass(tick) || uirep_fail(uiguard_why_text));
}
#endif /* X4MP_RUST_UI_REPLAY */
static int uimis_ready(void); /* players/missions/ui_missions.h, included at the end */
#ifndef X4MP_RUST_UI_MISSIONS
static const char *uimis_why;
#else /* the Rust state as players/missions/ui_missions/rust.h declares it, needed before it */
const char **x4uimis_state_uimis_why(void);
#define uimis_why (*x4uimis_state_uimis_why())
#endif
#ifndef X4MP_RUST_UI_REPLAY /* Rust: passes_run.rs */
/* Lua found a problem (a refused section, a reference): the next pass stops, on the frame thread. A
 * reference that differs in a game known out of sync is refused instead (apply.h's uirep_split). */
static void uirep_async_fail(const char *why) {
    if (uirep_ref_refuse(why)) {
        return;
    }
    uirep_fail(why);
    pnat_async_fail(why);
}
/* The module's part of a pass (pnat_pass, every tick, frame thread, before the stock records). */
static int uirep_pass(uint64_t tick) {
    if (uirep_failed) {
        return uirep_fail(uirep_why);
    }
    if (!uiguard_end_wait()) { /* before the install below: the guard stood in for these hooks in the wait */
        return uirep_fail("ui_guard_wait");
    }
    if (tick > pilot_stop) {
        uirep_stopped = 1;
        uibuild_plot_restore();
        if (uirep_installed) {
            uirep_uninstall();
            if (!uirep_restored) {
                return uirep_fail("ui_restore");
            }
            uirep_stage_name = "stopped";
        }
        return uirep_guard_pass(tick);
    }
    if (!uirep_installed) {
        if (rid_mode != RID_SET) {
            return uirep_fail("ui_runtime_ids"); /* set right before the load, after the arming */
        }
        if ((uirep_families & UIREP_FAMILY_MISSILES) && !pfire_armed) {
            return uirep_fail("ui_missiles_need_fire"); /* the launchers: pilot fire */
        }
        if (!uimis_ready()) {
            return uirep_fail(uimis_why); /* missions, conversation: the guard with their groups */
        }
        if (!uifac_ready()) {
            return uirep_fail(uifac_why); /* faction: armed, with the guard */
        }
        if (!uirep_install()) {
            return uirep_fail("ui_install");
        }
        uirep_stage_name = "live";
        return uirep_guard_pass(tick);
    }
    if (!uirep_intact() || !uibuild_plot_intact()) {
        return uirep_fail("ui_hook_lost");
    }
    ppar_ui_thread_pass(tick);
    return uirep_guard_pass(tick);
}
#endif /* X4MP_RUST_UI_REPLAY */
/* presentation/ui/menus/player_settings.h, included at the end after players/factions/ui_faction.h */
static void pss_restore(void);
static void rsch_restore(void); /* players/factions/research_owner.h */
#ifndef X4MP_RUST_UI_REPLAY /* Rust: passes_run.rs, replays_arm.rs */
static void uirep_restore(void) {
    x4step_move_reset();
    if (!uirep_armed) {
        return;
    }
    uirep_stopped = 1;
    rsch_restore();
    mpp_restore_hook();
    cvo_restore();
    uibuild_plot_restore();
    uiguard_restore();
    uitrade_restore();
    pss_restore();
    if (uirep_installed) {
        uirep_uninstall();
    }
    if (uirep_installed) {
        uirep_stage_name = "restore_refused";
    }
}
/* Arming (Lua, before the first admitted tick, after gate.pilot_stock and gate.pilot_present). */
static const char *uirep_arm_why = "-";
static int uirep_refuse(const char *why) {
    uirep_arm_why = why;
    return 0;
}
static const unsigned char *uirep_slot_player(unsigned slot) {
    return slot == 1 ? pnat_player() : slot <= PILOT_SLOTS ? pslots[slot].player : NULL;
}
static int uirep_arm_using(unsigned families) {
    if (uirep_armed) {
        return uirep_families == families ? 1 : uirep_refuse("rerun");
    }
    if (!families || (families & ~UIREP_FAMILIES)) {
        return uirep_refuse("families");
    }
    /* Missiles fly at the slot's soft target: only the target family makes it the same on every client. */
    if ((families & UIREP_FAMILY_MISSILES) && !(families & UIREP_FAMILY_TARGET)) {
        return uirep_refuse("missiles_need_target");
    }
    if (!pnat_armed || pnat_mode != PNAT_MODE_STOCK || !pstk_capturing) {
        return uirep_refuse("needs_stock");
    }
    if (pilot_slot_count < 1 || pstk_slot_mask != (1u << pilot_slot_count) - 1u ||
        (pilot_slot_count >= 2 && !pslot_armed)) {
        return uirep_refuse("needs_all_stock_slots");
    }
    if (!pres_armed) {
        return uirep_refuse("needs_present");
    }
    uirep_families = families;
    uirep_failed = 0;
    InterlockedExchange(&uirep_split.apart, 0); /* a new session starts in sync */
    gate_split_reset(); /* and so does every stop's hold (core/gate/split_hold.h) */
    uirep_stopped = 0;
    uirep_stage_name = "armed";
    uirep_why = "-";
    uirep_restored = 1;
    uirep_installed = 0;
    uirep_arm_why = "-";
    memset(uirep_ring, 0, sizeof(uirep_ring));
    uirep_line_reset();
    uirep_queue_head = uirep_queue_count = 0;
    uirep_refusal_head = uirep_refusal_tail = 0;
    uirep_frame_tick = uirep_results_tick = 0;
    uirep_queue_reset();
    uirep_armed = 1;
    return 1;
}
#ifdef X4_RUST_BRIDGE
extern void x4pcopy_arm(void); /* perf/pipe_copy: its stubs go in before the load makes the game's Lua state */
extern void x4envb_arm(void);  /* perf/env_pool: before the load makes the players' cameras */
#else
static void x4pcopy_arm(void) {
}
static void x4envb_arm(void) {
}
#endif
static int uirep_arm(unsigned families) {
    if (uirep_armed) {
        return uirep_arm_using(families);
    }
    if (stats.issued) {
        return uirep_refuse("after_first_tick");
    }
    if (GetCurrentThreadId() != ui_thread) {
        return uirep_refuse("thread");
    }
    if (!uirep_pins()) {
        static char pin_why[32];
        snprintf(pin_why, sizeof(pin_why), "pins_ui_replay:%x", pin_failed_rva);
        return uirep_refuse(pin_why);
    }
    uirep_use_image();
    if (!uirep_arm_using(families)) {
        return 0;
    }
    x4pcopy_arm();
    x4envb_arm();
    return 1;
}
#endif /* X4MP_RUST_UI_REPLAY */
