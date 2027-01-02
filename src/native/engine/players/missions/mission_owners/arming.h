/* Mission owners, part: arming. */

/* ---- Arming ---- */

static void mpp_ai_reset(void) {
    mpp_ai_frames = mpp_ai_entered = mpp_ai_inside = mpp_ai_conflicts = mpp_ai_refused = mpp_ai_aboard =
            mpp_ai_scrapped = 0;
    mpp_ai_show_frames = mpp_ai_show1_frames = 0;
    mpp_ai_company = mpp_ai_company_thread = 0;
    mpp_companies.step = 0; /* the companies are read again at the next frame */
    memset(mpp_ai_show_depth, 0, sizeof(mpp_ai_show_depth));
    mpp_cmd_reset();
    memset(mpp_cmd_show_depth, 0, sizeof(mpp_cmd_show_depth));
}

static void mpp_reset_story(void) {
    mpp_story_slot = 0;
    mpp_story_key = 0;
    mpp_story_missed = 0;
    mpp_first_count = 0;
    mpp_first_trees = 0;
    mpp_first_tree_frames = 0;
    mpp_switched = mpp_switch_refused = mpp_switch_back_fails = 0;
    mpp_switch_rows_written = mpp_switch_rows_read = 0;
    mpp_shown_count = mpp_shown_slot = mpp_shown_depth = mpp_tree_first = 0;
    mpp_shown_frames = 0;
    mpp_mod_arm();
    memset(mpp_first_scripts, 0, sizeof(mpp_first_scripts));
    memset(mpp_first_not, 0, sizeof(mpp_first_not));
}

/* Installs the constructor's hook and resets every state; before the first tick, once. */
static int mpp_arm(void) {
    if (mpp_armed) {
        return 1;
    }
    if (stats.issued) {
        return 0; /* before the first tick, as every module the probe arms */
    }
    if (!mpp_hook_install()) {
        return 0;
    }
    mpp_count = 0;
    memset(mpp_active, 0, sizeof(mpp_active));
    memset(mpp_course, 0, sizeof(mpp_course));
    memset(mpp_course_base, 0, sizeof(mpp_course_base));
    mpp_active_open = 0;
    mpp_order_open = 0;
    mpp_active_pres = 0;
    mpp_active_presented = 0;
    mpp_a1_open = mpp_a1_known = mpp_a1_guidance = 0;
    mpp_a1_put = mpp_a1_left = 0;
    mpp_a1_frames = mpp_a1_swaps = mpp_a1_outside = mpp_a1_moved = 0;
    mpp_active_refused = mpp_active_repaired = mpp_active_courses = 0;
    mpp_actor_slot = 0;
    mpp_actor_step = 0;
    mpp_new_kept = mpp_new_refused = mpp_new_given = mpp_actor_noted = 0;
    mpp_depth = 0;
    mpp_depth1 = 0;
    mpp_generating = 0;
    mpp_gen1_depth = 0;
    mpp_gen1_frames = mpp_gen1_claims = 0;
    mpp_expect_count = 0;
    mpp_expect_seq = 0;
    mpp_expect_pushed = mpp_expect_claimed = mpp_expect_dropped = 0;
    mpp_remove_notify_held = 0;
    mpp_pays = mpp_pay_in = mpp_pay_out = 0;
    mpp_hold_until = 0;
    mpp_held = mpp_held_first = 0;
    mpp_ties = mpp_tie_passes = mpp_tie_left = mpp_tie_over = 0;
    mpp_leaks = mpp_leak_claims = mpp_leak_none = 0;
    mpp_reset_story();
    mpp_notice_open = mpp_notice_depth = 0;
    mpp_notice_frames = mpp_notice_claims = mpp_notice_forwarded = 0;
    memset(mpp_notice_scripts, 0, sizeof(mpp_notice_scripts));
    memset(mpp_notice_not, 0, sizeof(mpp_notice_not));
    mpp_ai_reset();
    mpp_once_count = 0;
    mpp_place_slot = 0;
    mpp_place_cue = NULL;
    mpp_place_frames = mpp_place_claims = mpp_place_released = mpp_place_denials = 0;
    mpp_tree_slot = mpp_tree_roots = mpp_tree_top = 0;
    mpp_place1_frames = mpp_tree_watched = mpp_tree_claims = mpp_tree_full = 0;
    mpp_notice_scoped = mpp_notice_param = mpp_notice_other = mpp_notice_deeds1 = 0;
    mpp_camera_by = 0;
    mpp_camera_frames = 0;
    memset(mpp_place_scripts_denied, 0, sizeof(mpp_place_scripts_denied));
    memset(mpp_place_scripts_allowed, 0, sizeof(mpp_place_scripts_allowed));
    mpp_armed = 1;
    (void)hudev_news_install();
    return 1;
}
