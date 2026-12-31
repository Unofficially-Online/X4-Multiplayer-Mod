//! The routines' posts on X4's player: inside slot k's scope that is P_k, and X4 delivers at once to P_k's own
//! listeners only; after X4's post a copy goes to the scripts nobody owns as slot k's (pilot_death's forward),
//! only for an event X4 delivered at once (immediate, due before now + X4's epsilon).
use x4::{Address, Ordering, data, image, os, tls};

use super::c_api::{self, EventCopy, PLAYER_SLOTS};
use super::state::STATE;
use super::types::{DEFAULT_EPSILON_SECONDS, EVENT_COPY_BYTES, KIND_POST};

/// X4 delivers an event of this time at once, the tests' own post one of time <= 0 (ptrv_due_now).
fn due_now(time: f64) -> bool {
    if STATE.tests.post.get().is_some() { time <= 0.0 } else { is_due(time) }
}

/// X4 delivers an event of this time at once, when its post allows that: before the thread's game time plus X4's
/// epsilon; false without the thread's block or its time. A later one waits in X4's queue.
pub(crate) fn is_due(time: f64) -> bool {
    let slots = tls::slot_array();
    if slots.is_null() {
        return false;
    }
    let block = slots.load_plain::<Address>();
    if block.is_null() {
        return false;
    }
    let Some(now) = block.offset(data::thread_state::GAME_TIME).read::<f64>() else { return false };
    let epsilon_at = image::address(data::constants::global::CONSTANT_DOUBLE_0_0001_2CBE470.rva);
    let epsilon = epsilon_at.read::<f64>().unwrap_or(DEFAULT_EPSILON_SECONDS);
    time < now + epsilon
}

/// The slot whose player gets a copy of this post, 0 when none: installed, an immediate event of a known size,
/// slot k's scope open with its player as the source, on the UI thread, due now, and the event read into `copy`.
fn told_slot(
    site: u32,
    source: Address,
    event: Address,
    time: f64,
    immediate: u8,
    copy: &mut EventCopy,
) -> u32 {
    let size = c_api::site_event_size(site) as usize;
    if c_api::installed() != 0
        && !event.is_null()
        && immediate != 0
        && size <= EVENT_COPY_BYTES
        && c_api::scope_slot() >= 2
        && c_api::scope_slot() as usize <= PLAYER_SLOTS
        && source == c_api::slot_player(c_api::scope_slot())
        && os::thread_id() == c_api::ui_thread()
        && due_now(time)
        && event.read_into(&mut copy.0[..size])
    {
        c_api::scope_slot()
    } else {
        0
    }
}

/// The rule at post site i (ptrv_post_rule): X4's post as it is, then the copy to slot k's scripts.
pub fn post_rule(site: u32, source: Address, event: Address, time: f64, immediate: u8) -> usize {
    let mut copy = EventCopy([0; EVENT_COPY_BYTES]);
    STATE.counts.calls[KIND_POST as usize].fetch_add(1, Ordering::SeqCst);
    let k = told_slot(site, source, event, time, immediate, &mut copy);
    let answer = match STATE.tests.post.get() {
        Some(test) => c_api::call_post_test(test, source, event, time, immediate),
        None => c_api::call_x4_post(source, event, time, immediate),
    };
    if k != 0 {
        STATE.counts.told.fetch_add(1, Ordering::SeqCst);
        match STATE.tests.tell.get() {
            Some(test) => c_api::call_tell_test(test, k, &copy, time),
            None => c_api::forward(k, &copy, time),
        }
    }
    answer
}
