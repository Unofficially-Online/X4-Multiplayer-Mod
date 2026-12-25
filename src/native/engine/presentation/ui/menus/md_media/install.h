/* MD media, part: the pin check, the arming, the install in the probe's frame, the restore. */

/* ---- Arm, install, restore ---- */

/* 1 when X4's functions, the action's vtable slot and the UI's four entries are as pinned; checked once. */
static int mdv_pins(void) {
    if (!mdv_pins_checked) {
        void *slot = NULL;
        int ok = hash_ok(X4P(MDV_ACTION), MDV_ACTION_SIZE, MDV_ACTION_SHA) &&
                 hash_ok(X4P(MDV_START), MDV_START_SIZE, MDV_START_SHA) &&
                 hash_ok(X4P(MDV_STOP), MDV_STOP_SIZE, MDV_STOP_SHA) &&
                 hash_ok(X4P(MDV_NOTE_END), MDV_NOTE_END_SIZE, MDV_NOTE_END_SHA) &&
                 hash_ok(X4P(MDV_FIND), MDV_FIND_SIZE, MDV_FIND_SHA) &&
                 hash_ok(X4P(MDV_REMOVE), MDV_REMOVE_SIZE, MDV_REMOVE_SHA) &&
                 hash_ok(X4P(MDV_TARGET), MDV_TARGET_SIZE, MDV_TARGET_SHA) &&
                 hash_ok(X4P(MDV_INTERACTION), MDV_INTERACTION_SIZE, MDV_INTERACTION_SHA) &&
                 hash_ok(X4P(MDV_RAISE), MDV_RAISE_SIZE, MDV_RAISE_SHA) &&
                 read_local(X4P(MDV_ACTION_VTABLE) + MDV_SLOT, &slot, 8) && slot == (void *)(X4P(MDV_ACTION));
        for (unsigned i = 0; ok && i < MDV_UI; i++) {
            ok = hash_ok(X4P(mdv_ui[i].rva), mdv_ui[i].size, mdv_ui[i].sha) &&
                 !memcmp(X4P(mdv_ui[i].rva), mdv_ui[i].head, 6);
        }
        mdv_pins_checked = ok ? 1 : -1;
    }
    return mdv_pins_checked == 1;
}
static int (*mdv_pin)(void) = mdv_pins; /* tests replace it */
#include "presentation/ui/menus/md_media/c_kept_slot.h" /* the vtable slot swap */
/* gate.md_media(1): before the first tick. The call and the vtable slot change in the probe's frame once
 * the slots' near page is there (mdv_frame); until then X4's own way. */
static int mdv_arm(void) {
    if (mdv_armed) {
        return stats.active != 0; /* an identical re-arm after a loading-UI reload */
    }
    if (!image || !stats.active) {
        mdv_why = "not_started";
        return 0;
    }
    if (stats.issued || GetCurrentThreadId() != ui_thread) {
        mdv_why = "late_or_thread";
        return 0;
    }
    if (!mdv_pin()) {
        mdv_why = "pins";
        return 0;
    }
    mdv_base = image;
    mdv_fn.action = (mdv_action_fn)(X4P(MDV_ACTION));
    mdv_fn.make = (mdv_make_fn)(X4P(MDV_MAKE));
    mdv_fn.start = (mdv_start_fn)(X4P(MDV_START));
    mdv_fn.stop = (mdv_stop_fn)(X4P(MDV_STOP));
    mdv_fn.find = (mdv_find_fn)(X4P(MDV_FIND));
    mdv_fn.remove = (mdv_remove_fn)(X4P(MDV_REMOVE));
    mdv_fn.target = (mdv_target_fn)(X4P(MDV_TARGET));
    mdv_fn.now = pnat_time_tls;
    mdv_fn.interaction = (mdv_interaction_fn)(X4P(MDV_INTERACTION));
    mdv_fn.raise = (mdv_raise_fn)(X4P(MDV_RAISE));
    mdv_fn.add = (mdv_add_fn)(X4P(MDV_ADD));
    mdv_conv_pinned = hash_ok(X4P(MDV_CONV_MOVE), MDV_CONV_MOVE_SIZE, MDV_CONV_MOVE_SHA);
    mdv_conv_adds = 0;
    memset(mdv, 0, sizeof(mdv));
    mdv_made = NULL;
    mdv_install_tried = 0;
    mdv_seq = 0;
    mdv_answers = mdv_answers_gone = 0;
    mdv_answers_scoped = mdv_answers_refused = mdv_answers_foreign = 0;
    mdv_actions = mdv_started = mdv_replaced = mdv_failed = mdv_interactive = mdv_full = mdv_timeouts =
            mdv_gone = 0;
    mdv_ui_starts = mdv_ui_none = mdv_ui_stops = mdv_ui_releases = mdv_ui_hidden = mdv_ui_shown =
            mdv_hidden_starts = mdv_refills = mdv_same_key = mdv_same_key_menu = 0;
    mdv_present_scope = mdv_present_world = mdv_present_cmd = mdv_present_ai = 0;
    mdv_armed = 1;
    mdv_why = "-";
    return 1;
}
#include "presentation/ui/menus/md_media/c_kept.h" /* the UI entries' and the sites' install and restore */
/* The session's end: X4's own way again; what runs is the UI's from here. */
static void mdv_restore(void) {
    if (!mdv_armed) {
        return;
    }
    if (!mdv_uninstall()) {
        mdv_why = "restore";
    }
    memset(mdv, 0, sizeof(mdv));
    mdv_made = NULL;
    mdv_armed = 0;
}
