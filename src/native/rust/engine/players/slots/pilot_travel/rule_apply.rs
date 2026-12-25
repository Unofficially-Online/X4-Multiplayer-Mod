//! The rule at the eleven travel call sites: X4's routine inside slot k's scope when the ship is slot k's, the
//! travel start's adapter deferred and resumed, a disrupt with no travel activity stopping the drive.
use x4::guard;
use x4::{Address, Ordering, data};

use super::c_api::{self, ACTIVITY_TRAVEL};
use super::rows_log::note;
use super::scope_apply::{enter, leave};
use super::slot_find::{activity, slot_of};
use super::state::STATE;
use super::types::{KIND_DISRUPT, KIND_START, KIND_STOP};

/// The routine of site i as X4 has it (or the tests' in its place) (ptrv_call).
fn call(site: u32, ship: Address, duration: f64) -> usize {
    match STATE.tests.target.get() {
        Some(test) => c_api::call_target_test(test, c_api::site_kind(site), ship, duration),
        None => c_api::call_routine(c_api::site_target(site), ship, duration),
    }
}

/// After X4's travel start in slot k's scope: the deferred adapter's travel start, resumed as md/modes.xml's
/// start does it for X4's player (the ship as the last one, then the activity setter).
fn resume_start(k: u32, ship: Address) {
    let held = c_api::travel_held();
    c_api::set_travel_defer(0);
    c_api::set_travel_held(Address::NULL);
    if held.is_null() || activity(k) == ACTIVITY_TRAVEL {
        return;
    }
    if let Some(id) = ship.offset(data::component::RUNTIME_ID.offset).read::<u64>() {
        c_api::held_player(held).offset(data::player::LAST_CONTROLLED_SHIP_ID).store_plain(id);
    }
    match STATE.tests.resume.get() {
        Some(test) => c_api::call_resume_test(test, k),
        None => c_api::set_activity(held, ACTIVITY_TRAVEL),
    }
    STATE.counts.resumed.fetch_add(1, Ordering::SeqCst);
}

/// The body of C's __try in slot k's scope: the routine, the start's resume, the disrupt's own stop.
fn run_scoped(site: u32, kind: u32, k: u32, ship: Address, duration: f64, before: i32) -> usize {
    if kind == KIND_START {
        c_api::set_travel_defer(1);
        c_api::set_travel_held(Address::NULL);
    }
    let answer = call(site, ship, duration);
    if kind == KIND_START {
        resume_start(k, ship);
    }
    if kind == KIND_DISRUPT && before != ACTIVITY_TRAVEL {
        STATE.counts.stops.fetch_add(1, Ordering::SeqCst);
        match STATE.tests.target.get() {
            Some(test) => {
                c_api::call_target_test(test, KIND_STOP, ship, 0.0);
            }
            None => {
                c_api::call_routine(data::ship::proposed::function::STOP_TRAVEL_MODE.rva, ship, 0.0);
            }
        }
    }
    answer
}

/// The rule of call site i (ptrv_rule): X4's routine as it is, unless the ship is slot k's; then inside slot k's
/// own replay as it is, else in slot k's scope (refused or busy: as it is); a row for each slot call.
pub fn rule(site: u32, ship: Address, duration: f64) -> usize {
    let kind = c_api::site_kind(site);
    STATE.counts.calls[kind as usize].fetch_add(1, Ordering::SeqCst);
    let k = if c_api::installed() != 0 { slot_of(ship) } else { 0 };
    if k == 0 {
        crate::perf::pipe_path::before_player_write(ship); // it may suspend player 1's flight assist
        return call(site, ship, duration);
    }
    STATE.counts.slot_calls[kind as usize].fetch_add(1, Ordering::SeqCst);
    let before = activity(k);
    if c_api::scope_slot() == k {
        STATE.counts.inside.fetch_add(1, Ordering::SeqCst);
        let answer = call(site, ship, duration);
        note(site, k, before, activity(k), b'I');
        return answer;
    }
    if !enter(k) {
        let counter = if c_api::scope_slot() != 0 { &STATE.counts.busy } else { &STATE.counts.refused };
        counter.fetch_add(1, Ordering::SeqCst);
        let answer = call(site, ship, duration);
        note(site, k, before, activity(k), if c_api::scope_slot() != 0 { b'B' } else { b'R' });
        return answer;
    }
    let answer = guard::finally(
        || run_scoped(site, kind, k, ship, duration, before),
        || {
            c_api::set_travel_defer(0);
            c_api::set_travel_held(Address::NULL);
            leave(k);
        },
    );
    STATE.counts.scoped[kind as usize].fetch_add(1, Ordering::SeqCst);
    note(site, k, before, activity(k), b'S');
    answer
}
