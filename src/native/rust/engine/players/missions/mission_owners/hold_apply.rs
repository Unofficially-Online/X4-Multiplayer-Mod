//! Behind a load a part waits until its player sits. X4 wakes every waiting cue while it loads, a millisecond after
//! now at the earliest. Players 2..N sit about forty steps later, and a frame of theirs before that runs as nobody's,
//! which is player 1's: a story's 'is the player there' asked player 1, a reward due just then was player 1's. So in
//! these steps the scheduler's due check or delayed action of a cue whose player does not sit yet goes back for the
//! next step, through X4's own Schedule and with X4's own millisecond; the entries keep their order. In the first step
//! every cue waits: the save's owners are claimed at its end (the probe's M.give_back). Set by the probe for a
//! continued world only, with its last step (gate.mpp_sched); a slot without a player by then runs as before.
use x4::data::{md_scheduler, thread_state};
use x4::{Address, Ordering, Row, image, mem, tls};

use super::c_api;
use super::owners_find::slot_of;
use super::state::{STATE, count};
use super::types::{HOLD_FIRST, HOLD_NEXT, SLOTS_U32};

/// X4's Schedule(scheduler, time, kind, cue).
type Schedule = extern "C" fn(Address, f64, u32, Address);

/// Schedule's bytes and their SHA-256 on 9.00 (npc_provenance checks the same).
const SCHEDULE_PIN: (u32, &core::ffi::CStr) =
    (317, c"76023adb28e78e57d244d98ad62d4b833e7eedcb0d7b0aae51b8dcf06f85550e");

/// This cue's due entry waits for the next step (mpp_hold_due).
pub fn due(cue_at: Address) -> bool {
    let until = STATE.hold_until.get();
    if until == 0 || c_api::armed() == 0 {
        return false;
    }
    let step = c_api::issued();
    if step > u64::from(until) {
        STATE.hold_until.set(0);
        return false;
    }
    if step <= HOLD_FIRST {
        count(&STATE.counts.held_first);
        return true;
    }
    let k = slot_of(cue_at);
    if !(2..=SLOTS_U32).contains(&k) || (!c_api::slot_player(k).is_null() && c_api::slot_length(k) != 0) {
        return false;
    }
    count(&STATE.counts.held);
    true
}

/// A due entry of the scheduler (kind 1 the timed check, 2 the delayed actions): true when it was put back
/// (mpp_hold_back).
pub fn back(kind: u32, cue_at: Address) -> bool {
    // X4 has taken it off the heap and out of the cue's count; Schedule puts both back. False without the
    // step's time: an entry in the past would be due again in the same step, for ever.
    if !due(cue_at) {
        return false;
    }
    let now = tls::block_load::<f64>(thread_state::GAME_TIME).unwrap_or(0.0);
    if now <= 0.0 {
        return false;
    }
    let scheduler = image::load_value::<Address>(&md_scheduler::global::INSTANCE);
    md_scheduler::function::SCHEDULE.as_c_fn::<Schedule>()(scheduler, now + HOLD_NEXT, kind, cue_at);
    true
}

/// The hold up to and with this step; false on a build whose Schedule differs (X4's own times stay) (mpp_hold_set).
pub fn set(until: u32) -> bool {
    let (size, sha) = SCHEDULE_PIN;
    let ours = mem::hash_ok_at(md_scheduler::function::SCHEDULE.address(), size, sha);
    if ours {
        STATE.hold_until.set(until);
    }
    ours
}

/// ` hold=<the last step, 0 over or none>/<entries of players not sitting>/<entries of the first step>`: the same on
/// every PC (mpp_status_hold).
pub fn status(row: &mut Row<'_>) {
    row.key("hold").append_uint(STATE.hold_until.get());
    for counter in [&STATE.counts.held, &STATE.counts.held_first] {
        row.append_text("/").append_i64(counter.load(Ordering::SeqCst));
    }
}
