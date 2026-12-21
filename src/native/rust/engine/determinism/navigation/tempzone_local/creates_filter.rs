//! CreateTempZone through this module: a local caller gets no zone (GetZoneAt and the objective route: the sector
//! itself; map, route, and build plot placement: 0/refused; unknown callers: X4's, counted); the simulation's calls stay X4's.
use x4::c::Word;
use x4::data::component;
use x4::{Address, Ordering, gate, image, os};

use super::callers_resolve::{caller_of, whose};
use super::state::{STATE, is_on};
use super::types::{Answer, Caller};

/// Count an own create of `caller` and mark it the last, with the gate tick (C's tzl_note).
fn create_count(caller: Caller) {
    let counts = &STATE.counts;
    counts.local_creates[caller.value() as usize].fetch_add(1, Ordering::SeqCst);
    counts.last_caller.swap(caller.value() as i32, Ordering::SeqCst);
    counts.last_tick.swap(gate::tick() as i64, Ordering::SeqCst);
}

/// The hand-over was this thread's: taken back (C's `InterlockedCompareExchange(&tzl_handoff, 0, me) == me`).
fn handoff_take(me: i32) -> bool {
    STATE.handoff.compare_exchange(me, 0, Ordering::SeqCst, Ordering::SeqCst).is_ok()
}

/// The answer to a CreateTempZone call returning to `from` (C's tzl_create_impl, X4's call left to the caller).
/// GetZoneAt's call right after its find was answered as none on this thread is this client's own without asking.
pub fn create_filter(from: Address, sector: Address, zone: Option<Word<i64>>) -> Answer {
    let on = is_on();
    let first = if on { caller_of(from, Address::new(image::base() as usize)) } else { Caller::OTHER };
    let me = os::thread_id() as i32;
    let handed = on && first == Caller::ZONE_AT && handoff_take(me);
    let mut objective = false;
    let local = on
        && zone.is_some()
        && (handed || {
            let whose = whose(false);
            objective = whose.objective;
            whose.local
        });
    if let Some(zone) = zone
        && on
        && (local || (objective && first == Caller::FINDMAKE))
    {
        let caller = if first == Caller::FINDMAKE && objective { Caller::OBJECTIVE } else { first };
        create_count(caller);
        if caller == Caller::OTHER || caller == Caller::FINDMAKE || sector.is_null()
        {
            return Answer::X4;
        }
        if caller == Caller::ZONE_AT || caller == Caller::OBJECTIVE {
            if caller == Caller::ZONE_AT
                && let Some(id) = sector.offset(component::RUNTIME_ID.offset).read::<u64>()
            {
                STATE.course_sector.swap(id as i64, Ordering::SeqCst);
                STATE.course_sequence.fetch_add(1, Ordering::SeqCst);
            }
            zone.set(sector.value() as i64);
        } else {
            zone.set(0);
        }
        return Answer::Own;
    }
    if is_on() {
        STATE.counts.sim_creates.fetch_add(1, Ordering::SeqCst);
    }
    Answer::X4
}
