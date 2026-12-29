//! Which of a client's own samples are held: listeners wait on the unit (rules 'any' and 'events'), one waits for
//! the unit's next state (rule 'next', a comparison), or with rule 'events' the unit's state machine takes events
//! and its owner is a weapon, a docking bay or a production module. A held sample leaves no answer in the
//! sequence's cache.
use core::ffi::c_void;
use core::sync::atomic::Ordering;

use x4::{Address, image};

use super::c_api;
use super::context_find::context;
use super::definition_keep::{self, Entry};
use super::state::STATE;
use super::types::{
    DOCK_VT, Definition, IMAGE_END, LIST_MAX, LISTENER_STATE_SLOT, PRODUCTION_VT, SEQ_CACHED_TIME, SEQ_OWNER,
    SEQ_SLOT6, UNIT_NEXT, UNIT_WAIT_BEGIN, UNIT_WAIT_END, WEAPON_VT,
};

/// An animation state listener's state (its vtable's slot at LISTENER_STATE_SLOT).
pub type ListenerStateFn = extern "C" fn(*mut c_void) -> *const u64;

/// A pointer-sized word at `at`.
fn word(at: usize) -> Option<usize> {
    Address::new(at).read::<usize>()
}

/// A held sample leaves no answer in the sequence's cache, so a later sample at the same time walks again
/// (C: animc_uncache).
pub fn uncache(sequence: usize) {
    if sequence == 0 {
        return;
    }
    Address::new(sequence).offset(SEQ_CACHED_TIME).store_plain(f64::INFINITY);
}

/// Rule 'next': whether a listener waits for the state the unit goes on to, compared as X4's serve compares them
/// (C: animc_waits_for_next).
pub fn waits_for_next(unit: usize) -> bool {
    let Some(next) = word(unit + UNIT_NEXT) else {
        return false;
    };
    if next == 0 {
        return false;
    }
    let Some(want) = Address::new(next).read::<u64>() else {
        return false;
    };
    let (Some(begin), Some(end)) = (word(unit + UNIT_WAIT_BEGIN), word(unit + UNIT_WAIT_END)) else {
        return false;
    };
    if begin == end || end < begin || (end - begin) / 8 > LIST_MAX {
        return false;
    }
    (begin..end).step_by(8).any(|at| listener_waits_for(at, want))
}

/// The listener at `at` waits for the state `want`.
fn listener_waits_for(at: usize, want: u64) -> bool {
    let Some(listener) = word(at).filter(|&listener| listener != 0) else {
        return false;
    };
    let Some(vt) = word(listener).filter(|&vt| vt != 0) else {
        return false;
    };
    let state_fn = word(vt + LISTENER_STATE_SLOT).and_then(|f| Address::new(f).as_c_fn::<ListenerStateFn>());
    let Some(state_of) = state_fn else {
        return false;
    };
    let state = state_of(listener as *mut c_void) as usize;
    state != 0 && Address::new(state).read::<u64>() == Some(want)
}

/// The primary vtable (a 9.00 RVA) of a unit's owner, 0 none or not readable (C: animc_owner_vt).
pub fn owner_vt(unit: usize) -> u32 {
    if unit == 0 {
        return 0;
    }
    let Some(sequence) = word(unit + 8).filter(|&sequence| sequence != 0) else {
        return 0;
    };
    let Some(id) = Address::new(sequence + SEQ_OWNER).read::<u64>().filter(|&id| id != 0) else {
        return 0;
    };
    let object = match STATE.owner_test.get() {
        Some(test) => test(id) as usize,
        None => c_api::registry_live(id),
    };
    if object == 0 {
        return 0;
    }
    let Some(vt) = word(object) else {
        return 0;
    };
    let base = image::base() as usize;
    if vt < base {
        return 0;
    }
    let rva = image::rva900(vt - base);
    if rva >= IMAGE_END {
        return 0;
    }
    rva as u32
}

/// A weapon's primary vtable (C: animc_weapon_class).
pub fn weapon_class(vt: u32) -> bool {
    WEAPON_VT.contains(&vt)
}

/// The owners 'events' holds: a weapon, a docking bay, a production module. The catch-up did not reach every unit
/// of a bay, so bays and production modules stay held; other owners are caught up before a TriggerAnimationEvent
/// (C: animc_held_class).
pub fn held_class(vt: u32) -> bool {
    weapon_class(vt) || vt == DOCK_VT || vt == PRODUCTION_VT
}

// A unit of an event-driven definition with another owner counts as passed; `kept` gets the kept definition.
/// Whether 'events' holds a unit nobody waits on: it takes events, its owner is held (C: animc_event_driven).
fn event_driven(unit: usize, kept: &mut Option<&'static Definition>) -> bool {
    let entry = definition_keep::entry(unit);
    *kept = match entry {
        Some(Entry::Kept(definition)) => Some(definition),
        _ => None,
    };
    if !entry.as_ref().is_some_and(Entry::takes) {
        return false;
    }
    let vt = owner_vt(unit);
    if let Some(definition) = kept {
        definition.owner_vt.set(vt);
    }
    if held_class(vt) {
        return true;
    }
    if let Some(definition) = kept {
        definition.passed.fetch_add(1, Ordering::SeqCst);
    }
    STATE.events_passed.fetch_add(1, Ordering::SeqCst);
    false
}

// Rule 'next' is a comparison only: a state with an unconditional transition goes on at once in the same
// set-state, so the next state's listener would still be served in what the client draws.
/// Whether a client's own sample is held: 1 listeners wait, 2 'events' holds it, 0 not (C: animc_local_hold).
pub fn local_hold(unit: usize, function: u64, held: &mut Option<&'static Definition>) -> i32 {
    *held = None;
    let rule = STATE.local_rule.get();
    if rule == 0 || unit == 0 || function != image::p(SEQ_SLOT6) as u64 {
        return 0;
    }
    let mut why = 1;
    if rule == 2 {
        if !waits_for_next(unit) {
            return 0;
        }
    } else {
        let begin = word(unit + UNIT_WAIT_BEGIN);
        let end = begin.and_then(|_| word(unit + UNIT_WAIT_END));
        let nobody = match (begin, end) {
            (Some(begin), Some(end)) => begin == end,
            _ => true,
        };
        if nobody {
            if rule != 3 || !event_driven(unit, held) {
                return 0;
            }
            why = 2; // 'events': nobody waits, but the state it goes on to decides which events it takes
        }
    }
    if context() != 0 { why } else { 0 }
}
