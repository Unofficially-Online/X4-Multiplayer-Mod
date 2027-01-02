/* Mission owners, part: the status row. */

/* ---- Status ---- */

static int fnot_status(char *out, size_t capacity); /* players/factions/faction_notices.h */
/* mpp_status's fields armed= to hook= */
static void mpp_status_armed(status_row *row) {
    status_int(row, "armed", mpp_armed);
    status_uint(row, "owners", mpp_count);
    status_hex64(row, "hash", mpp_owners_hash());
    status_i64(row, "claims", mpp_claims);
    status_i64(row, "gone", mpp_claim_gone);
    status_i64(row, "full", mpp_full);
    status_i64(row, "most", mpp_most);
    status_i64(row, "frames", mpp_frames);
    status_i64(row, "entered", mpp_entered);
    status_i64(row, "inside", mpp_inside);
    status_i64(row, "conflicts", mpp_conflicts);
    status_i64(row, "refused", mpp_refused);
    status_i64(row, "calls", mpp_calls);
    status_i64(row, "call_refused", mpp_call_refused);
    status_i64(row, "leave_failed", mpp_leave_failed);
    status_key(row, "active");
    status_append_hex_u64(row, mpp_active[2]);
    status_append_text(row, "/");
    status_append_hex_u64(row, mpp_active[3]);
    status_append_text(row, "/");
    status_append_hex_u64(row, mpp_active[4]);
    status_i64(row, "swaps", mpp_active_swaps);
    status_i64(row, "active_gone", mpp_active_gone);
    status_key(row, "shown");
    status_append_i64(row, mpp_active_shown);
    status_append_text(row, "/");
    status_append_i64(row, mpp_active_shown_changed);
    status_append_text(row, "/");
    status_append_hex_u64(row, mpp_active_shown_id);
    status_i64(row, "generations", mpp_generations);
    status_key(row, "generated");
    status_append_i64(row, mpp_generated);
    status_append_text(row, "/");
    status_append_i64(row, mpp_created);
    status_i64(row, "pruned", mpp_pruned);
    status_uint(row, "depth", mpp_depth);
    status_key(row, "hook");
    status_append_int(row, mpp_site_installed[0] + mpp_site_installed[1]);
    status_append_text(row, "/");
    status_append_text(row, mpp_hook_why);
}
/* mpp_status's fields faction= to guidance= */
static void mpp_status_faction(status_row *row) {
    status_key(row, "faction");
    status_append_i64(row, mpp_faction_swaps);
    status_append_text(row, "/");
    status_append_i64(row, mpp_faction_same);
    status_append_text(row, "/");
    status_append_i64(row, mpp_faction_changed);
    status_key(row, "story");
    status_append_i64(row, mpp_story_asked);
    status_append_text(row, "/");
    status_append_i64(row, mpp_story_claimed);
    status_append_text(row, "/");
    status_append_i64(row, mpp_story_passed);
    status_key(row, "ai");
    status_append_int(row, mpp_ai_on);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ai_frames);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ai_entered);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ai_inside);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ai_conflicts);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ai_refused);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ai_aboard);
    status_i64(row, "ai_scrap", mpp_ai_scrapped);
    status_key(row, "company");
    status_append_int(row, mpp_ai_company_on);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ai_company);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ai_company_thread);
    status_key(row, "sched");
    status_append_int(row, mpp_sched_installed[0] + mpp_sched_installed[1] + mpp_sched_installed[2]);
    status_append_text(row, "/");
    status_append_i64(row, mpp_sched_calls[0]);
    status_append_text(row, "/");
    status_append_i64(row, mpp_sched_calls[1]);
    status_append_text(row, "/");
    status_append_i64(row, mpp_sched_calls[2]);
    status_key(row, "guidance");
    status_append_i64(row, mpp_active_guidance);
    status_append_text(row, "/");
    status_append_i64(row, mpp_active_guidance_refused);
}
/* mpp_status's fields notices= to course= */
static void mpp_status_notices(status_row *row) {
    status_key(row, "notices");
    status_append_int(row, mpp_notices_on);
    status_append_text(row, "/");
    status_append_i64(row, mpp_notice_frames);
    status_append_text(row, "/");
    status_append_i64(row, mpp_notice_claims);
    status_append_text(row, "/");
    status_append_i64(row, mpp_notice_forwarded);
    status_append_text(row, "/");
    status_append_i64(row, mpp_notice_scoped);
    status_append_text(row, "/");
    status_append_i64(row, mpp_notice_param);
    status_key(row, "place");
    status_append_i64(row, mpp_place_frames);
    status_append_text(row, "/");
    status_append_i64(row, mpp_place_claims);
    status_append_text(row, "/");
    status_append_i64(row, mpp_place_released);
    status_append_text(row, "/");
    status_append_i64(row, mpp_place_denials);
    status_key(row, "offers1");
    status_append_i64(row, mpp_gen1_frames);
    status_append_text(row, "/");
    status_append_i64(row, mpp_gen1_claims);
    status_key(row, "course");
    status_append_hex_u64(row, mpp_course[1]);
    status_append_text(row, "/");
    status_append_hex_u64(row, mpp_course[2]);
    status_append_text(row, "/");
    status_append_hex_u64(row, mpp_course[3]);
    status_append_text(row, "/");
    status_append_hex_u64(row, mpp_course[4]);
}
static void mpp_status_related(status_row *row) {
    /* the parts of other modules at the row's end */
    if (status_fits(row)) {
        status_counted(row, hudev_news_status(status_at(row), status_room(row)));
    }
    if (status_fits(row)) {
        status_counted(row, ofd_status(status_at(row), status_room(row)));
    }
    if (status_fits(row)) {
        status_key(row, "chains");
        status_append_int(row, pvehk_chains_on);
        status_append_text(row, "/");
        status_append_i64(row, pvehk_chain_calls);
    }
    if (status_fits(row)) {
        status_counted(row, pvehk_kinds_status(status_at(row), status_room(row)));
    }
    if (status_fits(row)) {
        status_counted(row, fnot_status(status_at(row), status_room(row)));
    }
}

/* mpp_status's fields a1= to shownscripts= */
static void mpp_status_a1(status_row *row) {
    status_key(row, "a1");
    status_append_hex_u64(row, mpp_active[1]);
    status_append_text(row, "/");
    status_append_i64(row, mpp_a1_frames);
    status_append_text(row, "/");
    status_append_i64(row, mpp_a1_swaps);
    status_append_text(row, "/");
    status_append_i64(row, mpp_a1_outside);
    status_append_text(row, "/");
    status_append_i64(row, mpp_a1_moved);
    status_key(row, "placetree");
    status_append_i64(row, mpp_place1_frames);
    status_append_text(row, "/");
    status_append_i64(row, mpp_tree_watched);
    status_append_text(row, "/");
    status_append_i64(row, mpp_tree_claims);
    status_append_text(row, "/");
    status_append_i64(row, mpp_tree_full);
    status_key(row, "ai_show");
    status_append_i64(row, mpp_ai_show_frames);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ai_show1_frames);
    status_key(row, "active_refused");
    status_append_i64(row, mpp_active_refused);
    status_append_text(row, "/");
    status_append_i64(row, mpp_active_repaired);
    status_key(row, "treescripts");
    status_append_uint(row, mpp_first_trees);
    status_append_text(row, "/");
    status_append_i64(row, mpp_first_tree_frames);
    status_key(row, "switched");
    status_append_i64(row, mpp_switched);
    status_append_text(row, "/");
    status_append_i64(row, mpp_switch_refused);
    status_append_text(row, "/");
    status_append_i64(row, mpp_switch_back_fails);
    status_key(row, "shownscripts");
    status_append_uint(row, mpp_shown_count);
    status_append_text(row, "/");
    status_append_i64(row, mpp_shown_frames);
}
static void mpp_status_changes(status_row *row) {
    status_i64(row, "newactive", mpp_new_kept);
    status_append_text(row, "/");
    status_append_i64(row, mpp_new_refused);
    status_append_text(row, "/");
    status_append_i64(row, mpp_new_given);
    status_append_text(row, "/");
    status_append_i64(row, mpp_actor_noted);
    status_i64(row, "coursemsg", mpp_course_unheard);
    status_append_text(row, "/");
    status_append_i64(row, mpp_course_ended);
    status_append_text(row, "/");
    status_append_i64(row, mpp_course_kept);
    status_append_text(row, "/");
    status_append_i64(row, mpp_order_back);
    status_append_text(row, "/");
    status_append_i64(row, mpp_order_left);
    const LONG64 n = mpp_gone_seen;
    status_i64(row, "gone_by", n);
    for (LONG64 i = n > MPP_GONE_KEEP ? n - MPP_GONE_KEEP : 0; i < n; i++) {
        const mpp_gone_rec *r = &mpp_gone_recs[(uint64_t)i % MPP_GONE_KEEP];
        status_append_text(row, "/");
        status_append_u64(row, r->tick);
        status_append_text(row, ":");
        status_append_hex_u64(row, r->id);
        status_append_text(row, ":");
        status_append_text(row, r->frame);
    }
}
/* What waits for its player behind a load, what was tied anew, the leaks' owners, the mods' scripts. */
static void mpp_status_behind_load(status_row *row) {
    if (status_fits(row)) {
        mpp_status_hold(row);
    }
    if (status_fits(row)) {
        mpp_status_ties(row);
    }
    if (status_fits(row)) {
        mpp_status_leaks(row);
    }
    if (status_fits(row)) {
        mpp_status_mods(row);
    }
}

/* The MPP status row, then the parts of mission_waypoint, offer_discovery, pilot_death's chains and kinds,
 * the faction notices and the groups. Tools parse its keys. */
static int mpp_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    mpp_status_armed(&row);
    mpp_status_faction(&row);
    mpp_status_notices(&row);
    mpp_status_a1(&row);
    mpp_status_related(&row);
    if (status_fits(&row)) {
        status_key(&row, "groups");
        status_append_int(&row, mpp_groups_on);
        status_append_text(&row, "/");
        status_append_i64(&row, mpp_group_frames);
    }
    if (status_fits(&row)) {
        status_i64(&row, "deeds1", mpp_notice_deeds1);
    }
    if (status_fits(&row)) {
        status_i64(&row, "otherside", mpp_notice_other);
    }
    if (status_fits(&row)) {
        status_uint(&row, "camera", mpp_camera_by);
        status_append_text(&row, "/");
        status_append_i64(&row, mpp_camera_frames);
    }
    if (status_fits(&row)) {
        status_i64(&row, "courses", mpp_active_courses);
    }
    if (status_fits(&row)) {
        status_i64(&row, "expect", mpp_expect_pushed);
        status_append_text(&row, "/");
        status_append_i64(&row, mpp_expect_claimed);
        status_append_text(&row, "/");
        status_append_i64(&row, mpp_expect_dropped);
        status_append_text(&row, "/");
        status_append_uint(&row, mpp_expect_count);
    }
    if (status_fits(&row)) {
        status_i64(&row, "cmd", mpp_cmd_notes);
        status_append_text(&row, "/");
        status_append_i64(&row, mpp_cmd_frames);
    }
    if (status_fits(&row)) {
        status_i64(&row, "pres_lent", mpp_pres_paused);
        status_append_text(&row, "/");
        status_append_i64(&row, mpp_pres_resumed);
        status_append_text(&row, "/");
        status_append_i64(&row, mpp_pres_resume_failed);
    }
    if (status_fits(&row)) {
        mpp_status_changes(&row);
    }
    if (status_fits(&row)) {
        mpp_status_pay(&row);
    }
    mpp_status_behind_load(&row);
    return status_length(&row);
}
