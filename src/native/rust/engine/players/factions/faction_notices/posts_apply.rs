//! The posts: the latest yes of a post's own questions says whose notice it is; the notice goes to that slot's
//! player, one X4 delivers at once through the scripts nobody owns first, in the slot's scope. SIMULATION-AFFECTING.
use x4::{Address, Ordering};

use super::c_api;
use super::state::STATE;
use super::types::{ATTACKED_POST, LAST_SLOT, Record};
use crate::players::slots::pilot_travel::is_due;

/// The slot (1..N) whose ship the object is: its pilot ship, or the ship its player sits in, not one they gave away
/// (the notice is its new owner's); 0 none (fnot_ship_slot).
fn ship_slot(object: Address) -> u32 {
    if object.is_null() {
        return 0;
    }
    if c_api::pilot_slot_count() >= 1
        && c_api::pilot_slot_object(0) == object
        && c_api::ship_given(1, object) == 0
    {
        return 1;
    }
    for k in 2..=LAST_SLOT {
        if c_api::slot_player(k).is_null() {
            continue;
        }
        let ship = c_api::slot_ship(k);
        if ((!ship.is_null() && ship == object)
            || (k <= c_api::pilot_slot_count() && c_api::pilot_slot_object(k - 1) == object))
            && c_api::ship_given(k, object) == 0
        {
            return k;
        }
    }
    0
}

/// X4's own post on `target` (a C test's, else X4's PostEvent) (fnot_x4_post).
fn x4_post(target: Address, event: Address, time: f64, immediate: u8) {
    match STATE.post_test.get() {
        Some(test) => c_api::post_by_test(test, target, event, time, immediate),
        None => c_api::post_event(target, event, time, immediate),
    }
}

/// X4 keeps this event for later, and its queue tells the scripts nobody owns when it is due: in slot j's scope, while
/// its player is seated and the deliveries are ours (`pilot_death::deliver`). X4's flag says only that it may go at
/// once: a finished trade has it and a time one second ahead. The tests: a time above 0 is ahead.
fn is_told_later(j: u32, time: f64) -> bool {
    let is_ahead = if STATE.post_test.get().is_some() { time > 0.0 } else { !is_due(time) };
    is_ahead && c_api::slot_seated(j) != 0 && c_api::are_deliveries_ours() != 0
}

/// The record of post p's questions that said yes last on this thread, its yes flags cleared: (object, company).
fn take_latest(p: u32) -> (Address, u32) {
    let first = c_api::post_first(p);
    let end = first + c_api::post_count(p);
    let record = |i: u32| c_api::records.at(i as usize).expect("fnot_records index");
    let mut best: Option<Record> = None;
    for i in first..end {
        let r = record(i);
        if r.yes != 0 && best.is_none_or(|b| (r.seq.wrapping_sub(b.seq) as i32) > 0) {
            best = Some(r);
        }
    }
    let object = best.map_or(Address::NULL, |b| b.object);
    let company = best.map_or(0, |b| b.company);
    for i in first..end {
        c_api::records.modify(|all| all[i as usize].yes = 0);
    }
    (object, company)
}

/// Post p: whose notice it is, then X4's post on that player; off the frame thread X4's post is unchanged
/// (fnot_post).
pub fn post(p: u32, source: Address, event: Address, time: f64, immediate: u8) {
    let (object, company) = take_latest(p);
    STATE.posted.fetch_add(1, Ordering::SeqCst);
    if event.is_null() || source.is_null() || x4::os::thread_id() != c_api::ui_thread() {
        if !event.is_null() && (!object.is_null() || company != 0) {
            STATE.away.fetch_add(1, Ordering::SeqCst);
        }
        x4_post(source, event, time, immediate);
        return;
    }
    // An attacked object: its own company's player; the shared company's (coop) stays X4's post.
    let mut k = if p == ATTACKED_POST { 0 } else { ship_slot(object) };
    if k == 0 {
        k = company;
    }
    // Player 1's ship inside another slot's scope: X4's, as it was.
    let p1 = c_api::slot_one_player();
    if k == 1 && !p1.is_null() && source != p1 {
        STATE.crossed.fetch_add(1, Ordering::SeqCst);
        x4_post(source, event, time, immediate);
        return;
    }
    let mut target = source;
    if (2..=LAST_SLOT).contains(&k) && !c_api::slot_player(k).is_null() {
        target = c_api::slot_player(k);
    }
    if target != source {
        STATE.moved.fetch_add(1, Ordering::SeqCst);
        if p == ATTACKED_POST {
            STATE.attacked.fetch_add(1, Ordering::SeqCst);
        }
    }
    let mut j = 0;
    let mut i = 2;
    while i <= LAST_SLOT && j == 0 {
        let player = c_api::slot_player(i);
        if !player.is_null() && player == target {
            j = i;
        }
        i += 1;
    }
    if j == 0 || immediate == 0 || is_told_later(j, time) {
        x4_post(target, event, time, immediate);
        return;
    }
    forward_then_post(j, target, event, time, immediate);
}

/// At once on player j, or later with nobody seated there: the scripts nobody owns first, in slot j's scope with its
/// faction, then X4's post.
fn forward_then_post(j: u32, target: Address, event: Address, time: f64, immediate: u8) {
    if let Some(test) = STATE.told_test.get() {
        c_api::told_by_test(test, j, event, time);
        STATE.forwarded.fetch_add(1, Ordering::SeqCst);
        x4_post(target, event, time, immediate);
        return;
    }
    let entered = if c_api::stock_scope_slot() == j { false } else { c_api::slots_enter(j) != 0 };
    let mut faction = false;
    if c_api::stock_scope_slot() == j {
        faction = c_api::mission_faction_enter(j) != 0;
        c_api::forward_shared(j, event, time);
        STATE.forwarded.fetch_add(1, Ordering::SeqCst);
    } else {
        STATE.unscoped.fetch_add(1, Ordering::SeqCst);
    }
    x4_post(target, event, time, immediate);
    if faction {
        c_api::mission_faction_leave(j);
    }
    if entered {
        c_api::slots_leave(j);
    }
}
