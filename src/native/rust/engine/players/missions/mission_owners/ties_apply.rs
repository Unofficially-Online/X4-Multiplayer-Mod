//! A waiting step hears its own player, behind a load and a late join. X4 ties a cue to the objects its event
//! conditions name once, when it begins to wait: 'the player did it' and object="player.entity" to the universe's
//! player of that moment. A load ties every waiting cue of the save anew while player 1 is the universe's player, so a
//! step of player 2..N hung on player 1 from then on; behind a late join that is so on the guest's PC alone. So every
//! client ties them anew at one step (gate.mpp_ties), with X4's own function for it, each in its player's frame. X4
//! takes the cue off everything first, so nothing is heard twice. The order is the same on every PC: X4's scripts by
//! name, their cues by name, a cue, the instances it made, the cues under an instance. A cue whose player is not here
//! stays as it is.
use x4::data::{cue, md_scheduler};
use x4::{Address, Ordering, Row, image, mem};

use super::c_api::{self, sample_u32, sample_u64};
use super::frames_resolve::{frame_enter, frame_leave};
use super::owners_find::slot_of;
use super::place_latch::once_check;
use super::state::{STATE, count};
use super::types::{
    CUE_HEARS, CUE_WAITS, MAP_BEFORE, MAP_BEHIND, MAP_FIRST, MAP_HOLDS, SCRIPT_CUES, SLOTS_U32, TIE_CUES,
    TIE_LEVELS,
};

/// X4's tie(cue): off everything it waits for, then its conditions' objects anew.
type Tie = extern "C" fn(Address);

/// The tie's bytes and their SHA-256 on 9.00.
const TIE_PIN: (u32, &core::ffi::CStr) =
    (196, c"f3537956f31adad7c2fec5e922aa83bc50bd38136d901d8b3f03d6c27fed0a0f");

/// The address at `at`, null when unreadable (mpp_tie_word).
fn word(at: Address) -> Address {
    sample_u64(at).map_or(Address::NULL, |value| Address::new(value as usize))
}

/// The node of a sorted map behind this one; the map's head behind the last; null unreadable (mpp_map_next).
pub fn map_next(from: Address) -> Address {
    let mut node = from;
    let mut at = word(node.offset(MAP_BEHIND));
    let mut i = 0;
    while !at.is_null() && i < TIE_LEVELS {
        let before = word(at.offset(MAP_BEFORE));
        if before.is_null() {
            return at;
        }
        at = before;
        i += 1;
    }
    if !at.is_null() {
        return Address::NULL;
    }
    for _ in 0..TIE_LEVELS {
        let above = word(node);
        if above.is_null() || word(above.offset(MAP_BEFORE)) == node {
            return above;
        }
        node = above;
    }
    Address::NULL
}

/// One cue: tied anew in its player's frame when it waits for an event and is player 2..N's (mpp_tie_cue).
fn tie_cue(cue_at: Address) {
    if sample_u32(cue_at.offset(cue::STATE)) != Some(CUE_WAITS)
        || sample_u32(cue_at.offset(CUE_HEARS)).is_none_or(|flags| flags >> 24 == 0)
    {
        return;
    }
    once_check(cue_at);
    let k = slot_of(cue_at);
    if !(2..=SLOTS_U32).contains(&k) {
        return;
    }
    if c_api::slot_player(k).is_null() || c_api::slot_length(k) == 0 {
        count(&STATE.counts.tie_left);
        return;
    }
    let code = frame_enter(cue_at);
    if c_api::scope_slot() == k {
        cue::function::LISTEN_ANEW.as_c_fn::<Tie>()(cue_at);
        count(&STATE.counts.ties);
    } else {
        count(&STATE.counts.tie_left);
    }
    frame_leave(code);
}

/// The cue, the instances it made and, for an instance (a static cue's stand in the script's map), the cues under it
/// (mpp_tie_tree).
fn tie_tree(cue_at: Address, instance: bool, level: usize, cues: &mut u32) {
    if level > TIE_LEVELS || *cues >= TIE_CUES {
        count(&STATE.counts.tie_over);
        return;
    }
    *cues += 1;
    tie_cue(cue_at);
    let lists = [cue::CREATED_INSTANCES, cue::SUB_CUES];
    for list in &lists[..if instance { 2 } else { 1 }] {
        let end = word(cue_at.offset(list + 8));
        let mut at = word(cue_at.offset(*list));
        while !at.is_null() && at.value() < end.value() {
            let next = word(at);
            if !next.is_null() {
                tie_tree(next, true, level + 1, cues);
            }
            at = at.offset(8);
        }
    }
}

/// The same, on a build whose tie is X4's own as we know it; -1 else (mpp_ties_run).
pub fn run() -> i32 {
    let (size, sha) = TIE_PIN;
    if mem::hash_ok_at(cue::function::LISTEN_ANEW.address(), size, sha) { walk() } else { -1 }
}

/// Every waiting step of players 2..N, tied anew. The number of cues tied; -1: not armed or inside a scope (nothing is
/// touched); -2: a bound was met, steps were left out (mpp_ties_walk).
pub fn walk() -> i32 {
    if c_api::armed() == 0 || c_api::scope_slot() != 0 || c_api::slot_frame_thread() == 0 {
        return -1;
    }
    let scripts = word(image::address(md_scheduler::global::INSTANCE.rva));
    if scripts.is_null() {
        return -1;
    }
    let read = |counter: &x4::AtomicI64| counter.load(Ordering::SeqCst);
    let (before, over) = (read(&STATE.counts.ties), read(&STATE.counts.tie_over));
    let mut cues = 0;
    let mut at = word(scripts.offset(MAP_FIRST));
    while !at.is_null() && at != scripts && cues < TIE_CUES {
        let script = word(at.offset(MAP_HOLDS));
        let head = script.offset(SCRIPT_CUES);
        let mut node = if script.is_null() { Address::NULL } else { word(head.offset(MAP_FIRST)) };
        while !node.is_null() && node != head && cues < TIE_CUES {
            let made = word(node.offset(MAP_HOLDS));
            if !made.is_null() {
                tie_tree(made, false, 0, &mut cues);
            }
            node = map_next(node);
        }
        at = map_next(at);
    }
    if cues >= TIE_CUES {
        count(&STATE.counts.tie_over);
    }
    count(&STATE.counts.tie_passes);
    if read(&STATE.counts.tie_over) == over { (read(&STATE.counts.ties) - before) as i32 } else { -2 }
}

/// ` ties=<passes>/<cues tied anew>/<their player not here>/<a bound met>`: the same on every PC but the passes of joins
/// a client was not there for (mpp_status_ties).
pub fn status(row: &mut Row<'_>) {
    row.key("ties").append_i64(STATE.counts.tie_passes.load(Ordering::SeqCst));
    for counter in [&STATE.counts.ties, &STATE.counts.tie_left, &STATE.counts.tie_over] {
        row.append_text("/").append_i64(counter.load(Ordering::SeqCst));
    }
}
