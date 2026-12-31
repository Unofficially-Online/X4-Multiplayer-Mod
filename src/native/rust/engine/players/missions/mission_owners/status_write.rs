//! The MPP status row (gate.mpp_status), then the parts of mission_waypoint, offer_discovery, pilot_death's chains
//! and kinds, the faction notices and the groups. Tools parse its keys.
use x4::{AtomicI64, Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::table_encode::owners_hash;

/// A counter's value as the row prints it.
fn v(counter: &AtomicI64) -> i64 {
    counter.load(Ordering::SeqCst)
}

/// The fields armed= to hook= (mpp_status_armed).
fn armed_fields(row: &mut Row<'_>) {
    let c = &STATE.counts;
    let active = STATE.active.load();
    row.int("armed", c_api::armed())
        .uint("owners", STATE.count.get())
        .hex64("hash", owners_hash())
        .i64("claims", v(&c.claims))
        .i64("gone", v(&c.claim_gone))
        .i64("full", v(&c.full))
        .i64("most", v(&c.most))
        .i64("frames", v(&c.frames))
        .i64("entered", v(&c.entered))
        .i64("inside", v(&c.inside))
        .i64("conflicts", v(&c.conflicts))
        .i64("refused", v(&c.refused))
        .i64("calls", v(&c.calls))
        .i64("call_refused", v(&c.call_refused))
        .i64("leave_failed", v(&c.leave_failed));
    row.key("active")
        .append_hex_u64(active[2])
        .append_text("/")
        .append_hex_u64(active[3])
        .append_text("/")
        .append_hex_u64(active[4]);
    row.i64("swaps", v(&c.active_swaps)).i64("active_gone", v(&c.active_gone));
    row.key("shown")
        .append_i64(v(&c.active_shown))
        .append_text("/")
        .append_i64(v(&c.active_shown_changed))
        .append_text("/")
        .append_hex_u64(STATE.active_shown_id.get());
    row.i64("generations", v(&c.generations));
    row.key("generated").append_i64(v(&c.generated)).append_text("/").append_i64(v(&c.created));
    row.i64("pruned", v(&c.pruned)).uint("depth", STATE.depth.get());
    let installed = STATE.site_installed.get();
    row.key("hook")
        .append_int(installed[0] + installed[1])
        .append_text("/")
        .append_ctext(STATE.hook_why.get());
}

/// The fields faction= to guidance= (mpp_status_faction).
fn faction_fields(row: &mut Row<'_>) {
    let c = &STATE.counts;
    row.key("faction")
        .append_i64(v(&c.faction_swaps))
        .append_text("/")
        .append_i64(v(&c.faction_same))
        .append_text("/")
        .append_i64(v(&c.faction_changed));
    row.key("story").append_i64(v(&c.story_asked));
    for counter in [&c.story_claimed, &c.story_passed] {
        row.append_text("/").append_i64(v(counter));
    }
    row.key("ai").append_int(STATE.ai_on.get());
    for counter in [&c.ai_frames, &c.ai_entered, &c.ai_inside, &c.ai_conflicts, &c.ai_refused, &c.ai_aboard] {
        row.append_text("/").append_i64(v(counter));
    }
    row.i64("ai_scrap", v(&c.ai_scrapped));
    row.key("company")
        .append_int(STATE.company_on.get())
        .append_text("/")
        .append_i64(v(&c.ai_company))
        .append_text("/")
        .append_i64(v(&c.ai_company_thread));
    let installed = STATE.sched_installed.get();
    row.key("sched").append_int(installed[0] + installed[1] + installed[2]);
    for counter in &c.sched_calls {
        row.append_text("/").append_i64(v(counter));
    }
    row.key("guidance")
        .append_i64(v(&c.active_guidance))
        .append_text("/")
        .append_i64(v(&c.active_guidance_refused));
}

/// The fields notices= to course= (mpp_status_notices).
fn notices_fields(row: &mut Row<'_>) {
    let c = &STATE.counts;
    row.key("notices").append_int(STATE.notices_on.get());
    for counter in
        [&c.notice_frames, &c.notice_claims, &c.notice_forwarded, &c.notice_scoped, &c.notice_param]
    {
        row.append_text("/").append_i64(v(counter));
    }
    row.key("place").append_i64(v(&c.place_frames));
    for counter in [&c.place_claims, &c.place_released, &c.place_denials] {
        row.append_text("/").append_i64(v(counter));
    }
    row.key("offers1").append_i64(v(&c.gen1_frames)).append_text("/").append_i64(v(&c.gen1_claims));
    let course = STATE.course.load();
    row.key("course").append_hex_u64(course[1]);
    for value in &course[2..=4] {
        row.append_text("/").append_hex_u64(*value);
    }
}

/// The fields a1= to shown_talk= (mpp_status_a1).
fn a1_fields(row: &mut Row<'_>) {
    let c = &STATE.counts;
    row.key("a1").append_hex_u64(STATE.active.at(1));
    for counter in [&c.a1_frames, &c.a1_swaps, &c.a1_outside, &c.a1_moved] {
        row.append_text("/").append_i64(v(counter));
    }
    row.key("placetree").append_i64(v(&c.place1_frames));
    for counter in [&c.tree_watched, &c.tree_claims, &c.tree_full] {
        row.append_text("/").append_i64(v(counter));
    }
    row.key("ai_show").append_i64(v(&c.ai_show_frames)).append_text("/").append_i64(v(&c.ai_show1_frames));
    row.key("active_refused")
        .append_i64(v(&c.active_refused))
        .append_text("/")
        .append_i64(v(&c.active_repaired));
    row.key("treescripts")
        .append_uint(STATE.first_trees.get())
        .append_text("/")
        .append_i64(v(&c.first_tree_frames));
    row.key("switched")
        .append_i64(v(&c.switched))
        .append_text("/")
        .append_i64(v(&c.switch_refused))
        .append_text("/")
        .append_i64(v(&c.switch_back_fails));
    row.key("shownscripts")
        .append_uint(STATE.shown_count.get())
        .append_text("/")
        .append_i64(v(&c.shown_frames));
    row.key("shown_talk").append_i64(v(&c.talks_made)).append_text("/").append_i64(v(&c.talk_frames));
}

/// The MPP status row and the neighbours' parts at its end (mpp_status).
pub fn status(row: &mut Row<'_>) {
    armed_fields(row);
    faction_fields(row);
    notices_fields(row);
    a1_fields(row);
    // the parts of other modules at the row's end
    if row.fits() {
        row.write_part(c_api::status_part(c_api::waypoint_status));
    }
    if row.fits() {
        row.write_part(c_api::status_part(c_api::discovery_status));
    }
    if row.fits() {
        row.key("chains").append_int(c_api::chains_on()).append_text("/").append_i64(c_api::chain_calls());
    }
    if row.fits() {
        row.write_part(c_api::status_part(c_api::kinds_status));
    }
    if row.fits() {
        row.write_part(c_api::status_part(c_api::faction_notices_status));
    }
    if row.fits() {
        row.key("groups")
            .append_int(STATE.groups_on.get())
            .append_text("/")
            .append_i64(v(&STATE.counts.group_frames));
    }
    if row.fits() {
        row.i64("deeds1", v(&STATE.counts.notice_deeds1));
    }
    if row.fits() {
        row.i64("otherside", v(&STATE.counts.notice_other));
    }
    if row.fits() {
        row.uint("camera", STATE.camera_by.get());
        row.append_text("/").append_i64(v(&STATE.counts.camera_frames));
    }
    if row.fits() {
        row.i64("courses", v(&STATE.counts.active_courses));
    }
    if row.fits() {
        row.i64("expect", v(&STATE.counts.expect_pushed));
        row.append_text("/").append_i64(v(&STATE.counts.expect_claimed));
        row.append_text("/").append_i64(v(&STATE.counts.expect_dropped));
        row.append_text("/").append_uint(STATE.expect_count.get());
    }
    if row.fits() {
        let c = &STATE.counts;
        row.i64("cmd", v(&c.cmd_notes)).append_text("/").append_i64(v(&c.cmd_frames));
    }
    if row.fits() {
        let c = &STATE.counts;
        row.i64("pres_lent", v(&c.pres_paused))
            .append_text("/")
            .append_i64(v(&c.pres_resumed))
            .append_text("/")
            .append_i64(v(&c.pres_resume_failed));
    }
    if row.fits() {
        super::actor_apply::status(row);
    }
    if row.fits() {
        super::pay_apply::status(row);
    }
    if row.fits() {
        super::hold_apply::status(row);
    }
    if row.fits() {
        super::ties_apply::status(row);
    }
    if row.fits() {
        super::leak_latch::status(row);
    }
    if row.fits() {
        super::mod_events_resolve::status(row);
    }
}
