//! The Lua methods: arming, claims and call scopes, the switches, the rows, join and continue. All guard
//! accept_ui(). Replayed order calls follow the command adapter, which casts an in-range slot.
use x4::Row;
use x4::float::{floor, to_u32_c};
use x4::lua::Lua;

use super::c_api::{self, decimal_of};
use super::state::STATE;
use super::types::{
    ACTIVE_DIGITS_MAX, ACTIVE_TEXT_BYTES, DEPTH, FIRST_TEXT_BYTES, HOLD_MAX, NOTICE_TEXT_BYTES,
    OWNER_DIGITS_MAX, REPAIR_TEXT_BYTES, SCHED_SITES, SLOT_ONCE, SLOTS, STATUS_TEXT_BYTES, SWITCH_TEXT_BYTES,
};
use super::{
    active_set, calls_apply, claims_set, hold_apply, hooks_install, mod_events_resolve, notice_rows_write,
    offers_set, owners_arm, owners_find, scripts_find, status_write, story_latch, switch_rows_write,
    table_decode, table_encode, ties_apply,
};

/// A slot argument: finite, from..=N and whole (C's isfinite, range and floor checks, in that order).
fn slot_ok(slot: f64, from: f64) -> bool {
    slot.is_finite() && slot >= from && slot <= SLOTS as f64 && floor(slot) == slot
}

/// The slot argument as C's `(unsigned)slot` (after slot_ok).
fn slot_of(slot: f64) -> u32 {
    to_u32_c(slot)
}

/// gate.missions_per_player(1): the probe arms the module before step 1.
pub fn missions_per_player(lua: &mut Lua) -> i32 {
    let on = lua.number(1) == 1.0 && c_api::accept_ui() != 0 && owners_arm::arm();
    lua.push_flag(on);
    1
}

/// gate.mpp_claim_up(slot, decimal cue ID, up): the claim of the cue `up` parents above it (0: itself).
pub fn mpp_claim_up(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let up = lua.number(3);
    let text = lua.text_c(2);
    let (whole, id) = if text.is_null() { (false, 0) } else { decimal_of(text) };
    let ok = c_api::accept_ui() != 0
        && slot_ok(slot, 1.0)
        && up.is_finite()
        && up >= 0.0
        && up < f64::from(DEPTH)
        && floor(up) == up
        && !text.is_null()
        && whole
        && id != 0
        && claims_set::claim_up(slot_of(slot), id, to_u32_c(up));
    lua.push_flag(ok);
    1
}

/// gate.mpp_claim(slot, decimal cue ID): slot k's replayed accept; slot + 16 = a first player's claim of a static cue,
/// until it waits again (SLOT_ONCE: the save's, given back).
pub fn mpp_claim(lua: &mut Lua) -> i32 {
    let asked = lua.number(1);
    let once = if asked > f64::from(SLOT_ONCE) { SLOT_ONCE } else { 0 };
    let slot = asked - f64::from(once);
    let text = lua.text_c(2);
    let (whole, id) = if text.is_null() { (false, 0) } else { decimal_of(text) };
    let ok = c_api::accept_ui() != 0
        && slot_ok(slot, 1.0)
        && !text.is_null()
        && whole
        && id != 0
        && claims_set::claim(slot_of(slot) | once, id);
    lua.push_flag(ok);
    1
}

/// gate.mpp_scope(slot): slot k's replayed call begins.
pub fn mpp_scope(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let ok = c_api::accept_ui() != 0 && slot_ok(slot, 2.0) && calls_apply::call_enter(slot_of(slot));
    lua.push_flag(ok);
    1
}

/// Register the last player to start or cancel research on all clients.
pub fn mpp_actor(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let kind = lua.text_c(2);
    let ok = c_api::accept_ui() != 0
        && c_api::armed() != 0
        && slot_ok(slot, 1.0)
        && super::actor_apply::note(slot_of(slot), kind.bytes());
    lua.push_flag(ok);
    1
}

/// Decimal runtime ID following the gate's unsigned arithmetic.
fn decimal_id(text: &[u8]) -> Option<u64> {
    if text.is_empty() || text.len() > OWNER_DIGITS_MAX || !text.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(text.iter().fold(0u64, |id, &c| id.wrapping_mul(10).wrapping_add(u64::from(c - b'0'))))
}

/// The last player to issue an order or clear receives this ship's calls.
pub fn mpp_cmd_note(lua: &mut Lua) -> i32 {
    let id = lua.text(1).and_then(decimal_id);
    let slot = lua.number(2);
    let mut noted = false;
    if let Some(ship) = id
        && c_api::accept_ui() != 0
        && (1.0..=SLOTS as f64).contains(&slot)
    {
        let before = STATE.counts.cmd_notes.load(x4::Ordering::SeqCst);
        super::commands::note(slot_of(slot), ship);
        noted = STATE.counts.cmd_notes.load(x4::Ordering::SeqCst) != before;
    }
    lua.push_flag(noted);
    1
}

/// gate.mpp_unscope(slot): ...and ends.
pub fn mpp_unscope(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let ok = c_api::accept_ui() != 0 && slot_ok(slot, 2.0) && calls_apply::call_leave(slot_of(slot));
    lua.push_flag(ok);
    1
}

/// gate.mpp_sched(): the scheduler's own calls, after the MD modules armed; how many are in. With a step (a continued
/// world): the hold up to it (hold_apply), once all are in.
pub fn mpp_sched(lua: &mut Lua) -> i32 {
    let until = lua.number(1);
    let n = if c_api::accept_ui() != 0 { hooks_install::sched_arm() } else { 0 };
    if n == SCHED_SITES as i32 && (1.0..=HOLD_MAX).contains(&until) {
        hold_apply::set(to_u32_c(until));
    }
    lua.push_number(f64::from(n));
    1
}

/// gate.mpp_ties(): every waiting step of players 2..N tied anew to what it waits for, in its player's frame
/// (ties_apply). How many; -1 refused.
pub fn mpp_ties(lua: &mut Lua) -> i32 {
    let n = if c_api::accept_ui() != 0 { ties_apply::run() } else { -1 };
    lua.push_number(f64::from(n));
    1
}

/// gate.mpp_status(): the MPP row ("" when it does not fit). gate.mpp_status('counts'): two of its numbers instead, the
/// first of active_refused= and the third of coursemsg= (the probe looks at them in every step).
pub fn mpp_status(lua: &mut Lua) -> i32 {
    if lua.text(1).is_some_and(|what| what == b"counts") {
        let counts = &STATE.counts;
        for number in [&counts.active_refused, &counts.course_kept] {
            lua.push_number(number.load(x4::Ordering::SeqCst) as f64);
        }
        return 2;
    }
    let mut out = [0u8; STATUS_TEXT_BYTES];
    let n = {
        let mut row = Row::begin(&mut out);
        status_write::status(&mut row);
        row.length()
    };
    let length = if n > 0 && (n as usize) < STATUS_TEXT_BYTES { n as usize } else { 0 };
    lua.push_text(&out[..length]);
    1
}

/// gate.mpp_owner(decimal mission or cue ID): the slot whose mission this is, 0 nobody's (up to 20 digits, no
/// overflow check, as the C).
pub fn mpp_owner(lua: &mut Lua) -> i32 {
    let Some(id) = lua.text(1).and_then(decimal_id) else {
        lua.push_number(0.0);
        return 1;
    };
    let owned = c_api::armed() != 0 && (STATE.count.get() != 0 || STATE.first_count.get() != 0);
    let slot = if owned { f64::from(owners_find::slot_of(c_api::mission_cue(id))) } else { 0.0 };
    lua.push_number(slot);
    1
}

/// gate.mpp_generate(slot): inside gate.mpp_scope(slot), slot k's generic offers until gate.mpp_generate(0).
pub fn mpp_generate(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let ok = c_api::accept_ui() != 0 && slot_ok(slot, 0.0) && offers_set::generate(slot_of(slot));
    lua.push_flag(ok);
    1
}

/// gate.mpp_story(slot, "<Script>.<Cue>"): a start's story; gate.mpp_story(0) ends the ask.
pub fn mpp_story(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let path = lua.text_c(2);
    let ok = c_api::accept_ui() != 0 && slot_ok(slot, 0.0) && story_latch::story(slot_of(slot), path.bytes());
    lua.push_flag(ok);
    1
}

/// gate.mpp_first("<Script>"[, slot[, tree]]): a script owned by name; gate.mpp_first(): "first=<scripts>/<kept>
/// owned=<names of other slots>".
pub fn mpp_first(lua: &mut Lua) -> i32 {
    let script = lua.text_c(1);
    if script.is_null() {
        let count = STATE.first_count.get() as usize;
        let owned = (0..count).filter(|&i| STATE.first_slot.at(i) != 1).count() as u32;
        let mut out = [0u8; FIRST_TEXT_BYTES];
        let n = {
            let mut row = Row::begin(&mut out);
            row.key("first")
                .append_uint(STATE.first_count.get())
                .append_text("/")
                .append_i64(STATE.counts.first_kept.load(x4::Ordering::SeqCst));
            row.uint("owned", owned);
            row.length()
        };
        lua.push_text(&out[..n.max(0) as usize]);
        return 1;
    }
    let slot = lua.number(2);
    let tree = lua.number(3);
    // no slot (NaN, or 0 as a missing number may read): slot 1; tree 1: its frames open a place tree of slot k
    let k = if !slot.is_finite() || slot == 0.0 {
        1
    } else if floor(slot) == slot && slot >= 1.0 && slot <= SLOTS as f64 {
        slot_of(slot)
    } else {
        0
    };
    let ok = c_api::accept_ui() != 0
        && c_api::armed() != 0
        && c_api::issued() == 0
        && k != 0
        && scripts_find::add_slot_tree(script.bytes(), k, tree.is_finite() && tree == 1.0);
    lua.push_flag(ok);
    1
}

/// gate.mpp_mod_script("<Script>"): a script of the session's mods; before the first tick, after
/// gate.missions_per_player; 1 on the list.
pub fn mpp_mod_script(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() != 0
        && c_api::armed() != 0
        && c_api::issued() == 0
        && mod_events_resolve::add(lua.text_c(1).bytes());
    lua.push_flag(ok);
    1
}

/// gate.mpp_mod_word(): 1 when the replay may mark a word as player 1's own.
pub fn mpp_mod_word(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() != 0 && mod_events_resolve::word_heard();
    lua.push_flag(ok);
    1
}

/// A switch set before the first tick (gate.mpp_ai_frames, gate.mpp_notices): 1 = set.
fn switch_set(lua: &mut Lua, set: impl FnOnce(i32)) -> i32 {
    let ok = c_api::accept_ui() != 0 && c_api::armed() != 0 && c_api::issued() == 0;
    if ok {
        set(i32::from(lua.number(1) == 1.0));
    }
    lua.push_flag(ok);
    1
}

/// gate.mpp_ai_frames(1|0): AI frames of a slot's own player and its ship computer run in that slot's scope.
pub fn mpp_ai_frames(lua: &mut Lua) -> i32 {
    switch_set(lua, |on| STATE.ai_on.set(on))
}

/// gate.mpp_company_ai(1|0): own companies: AI frames of a player 2+ company's ships and stations run in that
/// player's scope.
pub fn mpp_company_ai(lua: &mut Lua) -> i32 {
    switch_set(lua, |on| STATE.company_on.set(on))
}

/// gate.mpp_notices(1|0): X4's notices about a player's ship are that player's.
pub fn mpp_notices(lua: &mut Lua) -> i32 {
    switch_set(lua, |on| STATE.notices_on.set(on))
}

/// gate.shared_groups(1|0): an event about slot k's ship reaches a script nobody owns in slot k's frame.
pub fn shared_groups(lua: &mut Lua) -> i32 {
    switch_set(lua, |on| {
        STATE.groups_on.set(on);
        STATE.counts.group_frames.store(0, x4::Ordering::SeqCst);
    })
}

/// gate.mpp_notice_rows(): the MPP_NOTICE rows, the MPP_SWITCH rows and view_scenes' ask rows since the last call,
/// one per line; nil when none.
pub fn mpp_notice_rows(lua: &mut Lua) -> i32 {
    let out = STATE.rows_text.bytes_mut();
    let mut n = if c_api::accept_ui() != 0 {
        notice_rows_write::write_rows(&mut out[..NOTICE_TEXT_BYTES])
    } else {
        0
    };
    if n >= 0 && c_api::accept_ui() != 0 {
        let at = n as usize;
        n += switch_rows_write::write_rows(&mut out[at..at + SWITCH_TEXT_BYTES]);
    }
    if n >= 0 && c_api::accept_ui() != 0 {
        let at = n as usize;
        n += c_api::ask_rows_into(&mut out[at..]);
    }
    if n > 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.mpp_state(): the table as one line for the join package (nil without room).
pub fn mpp_state(lua: &mut Lua) -> i32 {
    let out = STATE.state_text.bytes_mut();
    let n = table_encode::state(out);
    if n > 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.mpp_restore(text): a joiner's table (1 restored).
pub fn mpp_restore(lua: &mut Lua) -> i32 {
    let text = lua.text(1);
    let ok = c_api::accept_ui() != 0 && text.is_some() && table_decode::restore(text);
    lua.push_flag(ok);
    1
}

/// gate.mpp_active_set(slot, decimal mission ID): slot 1..N's saved active mission back ("0": none).
pub fn mpp_active_set(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let text = lua.text(2);
    let digits = text.unwrap_or_default();
    let mut ok = c_api::accept_ui() != 0
        && slot_ok(slot, 1.0)
        && text.is_some()
        && !digits.is_empty()
        && digits.len() <= ACTIVE_DIGITS_MAX;
    let mut id = 0u64;
    for &c in digits {
        if !ok {
            break;
        }
        if c.is_ascii_digit() {
            id = id.wrapping_mul(10).wrapping_add(u64::from(c - b'0'));
        } else {
            ok = false;
        }
    }
    let set = ok && active_set::active_set(slot_of(slot), id);
    lua.push_flag(set);
    1
}

/// gate.mpp_active_of(slot): slot 1..N's active mission in the simulation as a decimal ID ("" unavailable).
pub fn mpp_active_of(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let mut out = [0u8; ACTIVE_TEXT_BYTES];
    let mut n = 0;
    if c_api::accept_ui() != 0 && slot_ok(slot, 1.0) {
        let mut id = 0u64;
        if active_set::active_of(slot_of(slot), &mut id) {
            let mut row = Row::begin(&mut out);
            row.append_u64(id);
            n = row.length();
        }
    }
    let length = if n > 0 && (n as usize) < ACTIVE_TEXT_BYTES { n as usize } else { 0 };
    lua.push_text(&out[..length]);
    1
}

/// gate.mpp_active_repair(): another slot's mission taken from every slot that has it as its active one
/// ("k:hexid,..." repaired, "-" none, "" unavailable).
pub fn mpp_active_repair(lua: &mut Lua) -> i32 {
    let mut out = [0u8; REPAIR_TEXT_BYTES];
    let n = if c_api::accept_ui() != 0 { active_set::active_repair(&mut out) } else { 0 };
    let length = if n > 0 && (n as usize) < REPAIR_TEXT_BYTES { n as usize } else { 0 };
    lua.push_text(&out[..length]);
    1
}

/// The Lua order adapter must preserve all runtime ID bits.
#[cfg(test)]
mod order_tests {
    use super::decimal_id;

    /// Nondecimal and oversized strings are invalid, including suffixes after a NUL.
    #[test]
    fn decimal_ship_ids() {
        assert_eq!(decimal_id(b"18446744073709551615"), Some(u64::MAX));
        assert_eq!(decimal_id(b"18446744073709551616"), Some(0));
        assert_eq!(decimal_id(b""), None);
        assert_eq!(decimal_id(b"123x"), None);
        assert_eq!(decimal_id(b"123\0"), None);
        assert_eq!(decimal_id(&[b'1'; 21]), None);
    }
}
