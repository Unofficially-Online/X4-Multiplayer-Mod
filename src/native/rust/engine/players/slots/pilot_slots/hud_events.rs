//! X4's flight control events reach this client's HUD for its own slot, not for slot 1. The stock crosshair
//! script shows its reticle and bars on flightControlStarted and takes them down on flightControlStopped,
//! from two UI listeners registered on slot 1's player: every client's crosshair followed slot 1. Both
//! events' dispatch is re-pointed: on a client of slot 2..N the UI listeners are noted, slot 1's events do
//! not reach them, and this client's own slot's replayed SPACE edge calls their handlers. Every other
//! listener passes. Client local, UI only; pinned, else not installed (status hud=). The state is C's
//! (hud_state.h: the status row, the hooks and the tests read it by name).
use core::ffi::{c_int, c_void};
use core::ptr::null_mut;

use x4::Address;
use x4::call::vtable_entry_of_live;
use x4::data::{
    anark_flight_control_started_event_interface as started_ui,
    anark_flight_control_stopped_event_interface as stopped_ui, component, event_listener,
    flight_control_started_event as started_event, flight_control_stopped_event as stopped_event,
};
use x4::guard::{self, Filter};
use x4::image;
use x4::mem::{hash_ok_c, image_slice};

use super::c_api;
use super::types::HUD_LISTENERS;

/// A UI listener's typed handler: (listener, source, time, ship).
type HandlerFn = extern "C" fn(*mut c_void, *mut c_void, f64, *mut c_void);

/// The event's class: 1 started, 0 stopped (C's `which`, the listeners' table's first index).
const STARTED: u32 = 1;

/// The address of a 9.00 RVA from pilot native's base (C's X4B(pnat_base, rva)).
fn native(rva: u32) -> Address {
    c_api::native_base().offset(image::rva(rva))
}

/// The UI listener's vtable of this event class.
fn ui_vtable(which: u32) -> u32 {
    if which == STARTED {
        started_ui::global::LISTENER_VTABLE.rva
    } else {
        stopped_ui::global::LISTENER_VTABLE.rva
    }
}

/// X4's dispatch function of this event class.
fn dispatch_rva(which: u32) -> u32 {
    if which == STARTED {
        started_event::function::DISPATCH.rva
    } else {
        stopped_event::function::DISPATCH.rva
    }
}

/// The dispatch's entry in this event class's vtable.
fn dispatch_entry(which: u32) -> Address {
    let vtable =
        if which == STARTED { started_event::global::VTABLE.rva } else { stopped_event::global::VTABLE.rva };
    native(vtable).offset(c_api::hud_dispatch_slot() as usize)
}

/// Our wrapper of this event class as the C unit names it (the hooks compare the entry with it).
fn wrapper(which: u32) -> Address {
    if which == STARTED { c_api::hud_started_entry() } else { c_api::hud_stopped_entry() }
}

/// Both dispatch entries hold our wrappers (the hooks' intact check).
pub(super) fn ours() -> bool {
    [STARTED, 0].into_iter().all(|which| dispatch_entry(which).read::<Address>() == Some(wrapper(which)))
}

/// The listener is the UI's listener of this event class (C's phud_is_ui: its vtable read guarded).
fn is_ui(which: u32, listener: Address) -> bool {
    !listener.is_null()
        && !c_api::native_base().is_null()
        && listener.read::<Address>() == Some(native(ui_vtable(which)))
}

/// Record one delivery in the recent diagnostic ring.
fn record_delivery(which: u32) {
    let at = c_api::hud_recent_count();
    c_api::hud_recent_which_set(at, which);
    c_api::hud_recent_tick_set(at, c_api::issued());
    c_api::hud_recent_next();
}

/// The listener's typed handler of this event class called; an access violation in it is counted, not
/// passed on (C's phud_call); the delivery noted in the recent list. Returns true when it did not fault.
fn call(which: u32, listener: Address, now: f64) -> bool {
    let slot = if which == STARTED {
        event_listener::slot::ON_FLIGHT_CONTROL_STARTED
    } else {
        event_listener::slot::ON_FLIGHT_CONTROL_STOPPED
    };
    let object = listener.as_c().cast::<c_void>();
    let faulted = guard::catch(Filter::AccessViolation, || {
        vtable_entry_of_live::<HandlerFn>(object, slot)(object, null_mut(), now, null_mut());
    })
    .is_err();
    if faulted {
        c_api::hud_faults_add();
    } else {
        c_api::hud_delivered_add();
    }
    record_delivery(which);
    !faulted
}

/// The event's source is the canonical player, by object or by its runtime ID (as X4 hands it on).
fn from_canonical(source: *mut c_void) -> bool {
    let p1 = c_api::canonical_player();
    if p1.is_null() {
        return false;
    }
    source.addr() == p1.value()
        || matches!(p1.offset(component::RUNTIME_ID.offset).read::<u64>(),
                    Some(id) if id != 0 && source.addr() as u64 == id)
}

/// The re-pointed dispatch (C's phud_dispatch): on a client of slot 2..N a UI listener is noted (and, noted
/// late, gets the state its slot is in) and slot 1's events are kept from it; everything else goes to X4.
fn dispatch(which: u32, event: *mut c_void, listener: *mut c_void, source: *mut c_void, time: f64) {
    let ui = Address::new(listener.addr());
    if c_api::capture_slot() >= 2 && is_ui(which, ui) {
        let known = (0..HUD_LISTENERS).any(|i| c_api::hud_listener(which, i) == ui);
        if !known && let Some(i) = (0..HUD_LISTENERS).find(|&i| c_api::hud_listener(which, i).is_null()) {
            c_api::hud_listener_set(which, i, ui);
            c_api::hud_seen_add();
            if c_api::hud_state() == which as c_int {
                call(which, ui, time);
            }
        }
        if from_canonical(source) {
            c_api::hud_kept_add();
            return;
        }
    }
    c_api::hud_original_call(which, event, listener, source, time);
}

/// X4's flightControlStarted dispatch, re-pointed (C's phud_started).
pub fn started(event: *mut c_void, listener: *mut c_void, source: *mut c_void, time: f64) {
    dispatch(STARTED, event, listener, source, time);
}

/// X4's flightControlStopped dispatch, re-pointed (C's phud_stopped).
pub fn stopped(event: *mut c_void, listener: *mut c_void, source: *mut c_void, time: f64) {
    dispatch(0, event, listener, source, time);
}

/// The noted listeners of one class get their own typed handler called; one that is no UI listener any more
/// (a UI reload) is dropped. When no listener succeeded (Player 1 never fired that class, or a UI reload
/// dropped it), fall back to queuing the named Lua event on X4's UI controller (C's phud_deliver).
fn deliver(which: u32, now: f64) {
    if c_api::hud_installed() == 0 {
        return;
    }
    let mut delivered = 0u32;
    for i in 0..HUD_LISTENERS {
        let listener = c_api::hud_listener(which, i);
        if listener.is_null() {
            continue;
        }
        if !is_ui(which, listener) {
            c_api::hud_listener_set(which, i, Address::NULL);
            continue;
        }
        if call(which, listener, now) {
            delivered += 1;
        }
    }
    if delivered > 0 {
        c_api::hud_fallback_clear();
    } else if c_api::hud_fallback_raise(which) != 0 {
        c_api::hud_delivered_add();
        record_delivery(which);
    }
}

/// This client's own slot's replayed SPACE edge (pilot_stock): its HUD's listeners of that class (C's
/// phud_edge).
pub fn edge(slot: u32, active: bool, now: f64) {
    if slot < 2 || slot != c_api::capture_slot() {
        return;
    }
    let which = u32::from(active);
    c_api::hud_state_set(c_int::from(active));
    deliver(which, now);
}

/// X4's dispatch function of this class hashes as pinned.
fn pinned(which: u32) -> bool {
    let at = native(dispatch_rva(which));
    hash_ok_c(image_slice(at.as_c(), c_api::hud_dispatch_size() as usize), c_api::hud_dispatch_sha(which))
}

/// Both dispatch entries re-pointed, when both functions hash as pinned; the first put back when the second
/// fails (C's phud_install).
pub fn install() -> bool {
    if c_api::hud_installed() != 0 {
        return true;
    }
    if c_api::native_base().is_null() || !pinned(STARTED) || !pinned(0) {
        return false;
    }
    c_api::hud_original_set(STARTED, native(dispatch_rva(STARTED)));
    c_api::hud_original_set(0, native(dispatch_rva(0)));
    c_api::hud_listeners_clear();
    c_api::hud_state_set(-1);
    c_api::hud_fallback_clear();
    if c_api::swap8(dispatch_entry(STARTED), c_api::hud_original(STARTED), wrapper(STARTED)) == 0 {
        return false;
    }
    if c_api::swap8(dispatch_entry(0), c_api::hud_original(0), wrapper(0)) == 0 {
        let _ = c_api::swap8(dispatch_entry(STARTED), wrapper(STARTED), c_api::hud_original(STARTED));
        return false;
    }
    c_api::hud_installed_set(1);
    true
}

/// Both dispatch entries back to X4's, the noted listeners forgotten (C's phud_uninstall).
pub fn uninstall() -> bool {
    if c_api::hud_installed() == 0 {
        return true;
    }
    if c_api::swap8(dispatch_entry(STARTED), wrapper(STARTED), c_api::hud_original(STARTED)) == 0
        || c_api::swap8(dispatch_entry(0), wrapper(0), c_api::hud_original(0)) == 0
    {
        return false;
    }
    c_api::hud_installed_set(0);
    c_api::hud_listeners_clear();
    c_api::hud_fallback_clear();
    true
}
