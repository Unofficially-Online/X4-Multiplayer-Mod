//! R1: slot k's player and seat rebuilt with the session's runtime IDs (one replay around both) and its created
//! identities.
use x4::{CText, Row};

use super::c_api;
use super::state::STATE;
use super::types::{STEP_CONSTRUCT, STEP_SEAT};

/// The session's created identities of slot k's first `n` rebuilt objects, entered before the boundary resolves
/// this frame's creations: 1 entered (or the table is off), 0 a clash or a full table (pjoin_created_keys).
pub fn created_keys(k: u32, n: u32) -> i32 {
    let r = STATE.received.at(k as usize);
    if c_api::created_enabled() == 0 {
        return 1;
    }
    let mut ok = 1;
    c_api::created_lock_exclusive();
    let mut i = 0u32;
    while ok != 0 && i < n && i < r.n {
        let at = i as usize;
        if r.created[at] != 0 {
            if c_api::created_find_runtime(r.ids[at]) != 0 || c_api::created_find_id(r.created[at]) != 0 {
                ok = 0;
            } else {
                ok = c_api::created_live_add(r.ids[at], r.created[at], r.tick[at]);
            }
        }
        i += 1;
    }
    if ok != 0 {
        c_api::created_generation_bump();
    }
    c_api::created_unlock_exclusive();
    ok
}

/// Refuse with `why` (pjoin_resume_why) and answer 0.
fn refuse(why: CText) -> i32 {
    STATE.resume_why.set(why);
    0
}

/// R1 for slot k: its player and seat as the session built them at take-2 and take-1, with the session's runtime
/// IDs and created identities; 1 rebuilt, 0 refused (pjoin_rebuild_slot).
pub fn rebuild_slot(k: u32) -> i32 {
    let r = STATE.received.at(k as usize);
    if !c_api::slot_player(k).is_null() {
        return refuse(CText::of(c"rebuild_player_exists"));
    }
    // The loaded ship has its PlayerController already: the seat adopts it, so only the construct's IDs are
    // replayed; the session's take() allocation stays an unused slot here (set mode never hands a slot out twice).
    let ship = if c_api::pilot_slot_resolved(k - 1) != 0 {
        c_api::pilot_slot_object(k - 1)
    } else {
        x4::Address::NULL
    };
    let adopt = !ship.is_null() && c_api::controller_has_class(ship) == 1;
    // At a secondary post at T (m5's post, pslot_start_post): the seat there takes no controller, so only the
    // construct's IDs as well; the session's own take allocations stay unused slots here.
    let post = c_api::slot_start_posted(k) != 0;
    let n =
        if adopt || post { r.range[STEP_CONSTRUCT][1].wrapping_sub(r.range[STEP_CONSTRUCT][0]) } else { r.n };
    if n == 0 || n > r.n {
        return refuse(CText::of(c"rebuild_count"));
    }
    if c_api::ids_replay_of(k as usize, n) == 0 {
        arm_text_write(k, n);
        return refuse(c_api::why_text_ctext());
    }
    c_api::set_slot_adopt(i32::from(adopt));
    c_api::set_chair_hold(1);
    c_api::set_helm_hold(1); // the save holds this seat's chair and NPC pilot state: no chair post, no signal
    let built = c_api::slot_construct(k) != 0 && c_api::slot_seat(k) != 0;
    c_api::set_slot_adopt(0);
    c_api::set_chair_hold(0);
    c_api::set_helm_hold(0);
    let placed = c_api::ids_replay_end();
    if !built {
        return refuse(c_api::slot_why());
    }
    if placed == 0 {
        why_text_write(k, adopt);
        return refuse(c_api::why_text_ctext());
    }
    if adopt && (c_api::adopted() >> (k - 1)) & 1 == 0 {
        return refuse(CText::of(c"rebuild_adopt"));
    }
    if post && c_api::slot_at_post(k) == 0 {
        return refuse(CText::of(c"rebuild_post"));
    }
    if created_keys(k, n) == 0 {
        return refuse(CText::of(c"rebuild_created"));
    }
    took_adopt(k);
    1
}

/// The steps' own IDs as the session has them, those not replayed here as well: every client writes the next join's
/// package, and the packages must be the same. The body's connect is redone here and notes its own.
fn took_adopt(k: u32) {
    let r = STATE.received.at(k as usize);
    for step in [STEP_CONSTRUCT, STEP_SEAT] {
        let [first, end] = r.range[step];
        c_api::took_set(k, step as u32, 0, u64::from(end - first));
        (first..end).for_each(|at| c_api::took_set(k, step as u32, at - first + 1, r.ids[at as usize]));
    }
}

/// "rebuild_ids_arm:slot%u:n%u:id%llx:why%u" into pjoin_why_text: the first ID that can not be replayed, and why
/// (join_ids' reasons).
fn arm_text_write(k: u32, n: u32) {
    let mut row = Row::begin(STATE.why_text.bytes_mut());
    row.append_text("rebuild_ids_arm:slot").append_uint(k).append_text(":n").append_uint(n);
    row.append_text(":id").append_hex_u64(c_api::replay_got(0));
    row.append_text(":why").append_uint(c_api::replay_got(1) as u32);
}

/// "rebuild_ids:slot%u:adopt%d:n%u:done%u:other%u:wrong%u:got%llx,%llx" into pjoin_why_text (C's snprintf).
fn why_text_write(k: u32, adopt: bool) {
    let mut row = Row::begin(STATE.why_text.bytes_mut());
    row.append_text("rebuild_ids:slot").append_uint(k).append_text(":adopt").append_int(i32::from(adopt));
    row.append_text(":n")
        .append_uint(c_api::ids_replay_n())
        .append_text(":done")
        .append_uint(c_api::ids_replay_done());
    row.append_text(":other").append_uint(c_api::ids_replay_other());
    row.append_text(":wrong").append_uint(c_api::ids_replay_wrong());
    row.append_text(":got")
        .append_hex_u64(c_api::replay_got(0))
        .append_text(",")
        .append_hex_u64(c_api::replay_got(1));
}
