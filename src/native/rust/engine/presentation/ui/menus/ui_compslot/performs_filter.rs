//! The peek: the containers' perform hooks run X4's perform outside a call of ours, note the action's class in a
//! peek, and in an apply run X4's perform only for the class the event names; slot 1's seat runs with its check
//! answered yes through a shadow copy of the action's vtable.
use x4::guard::{self, Filter};
use x4::{Address, CText, Ordering, data, image, os};

use super::c_api::{self, PerformFn, SlotArg};
use super::classes_read::{CLASS_CONTROL, action, class};
use super::state::{STATE, bump};
use super::types::{MODE_PASS, MODE_PEEK, WAY_CLICK, WAY_HIDDEN};

/// Windows' access violation code: what C's call through a NULL function pointer raises.
const ACCESS_VIOLATION: u32 = 0xc000_0005;

/// Calls a C function pointer C would call without a check: NULL raises the access violation C's call raises.
fn call_or_fault(original: Option<PerformFn>, container: Address, index: u32) -> u8 {
    match original {
        Some(original) => c_api::perform(original, container, index),
        None => {
            guard::raise(ACCESS_VIOLATION);
            0
        }
    }
}

/// A control position's number as the peek notes it: 0 for none, unreadable or out of range.
pub fn position_of(action: Address) -> i32 {
    if action.is_null() {
        return 0;
    }
    match action.offset(data::control_position_action::POSITION).read::<i32>() {
        Some(position) if position > 0 && position < 0xff_ffff => position,
        _ => 0,
    }
}

/// The action gets its own vtable back, after the call and again after a fault from `call` (uics_shadow_restore).
pub fn shadow_restore() {
    let action = STATE.shadow.action.get();
    if action.is_null() {
        return;
    }
    STATE.shadow.action.set(Address::NULL);
    if action.read::<Address>() == Some(c_api::shadow_vtable_address()) {
        action.store_plain(c_api::shadow_vtable());
    }
}

/// Slot 1's seat at the apply: X4's perform with the action's check answered yes (uics_perform_seat).
pub fn perform_seat(original: Option<PerformFn>, container: Address, index: u32, multi: i32) -> u8 {
    let action = action(container, index, multi != 0);
    let base = c_api::image_base();
    // The action's own vtable when its words are copied into the shadow and match the pins; None: the plain perform.
    let copied = || -> Option<Address> {
        if !STATE.arming.seat_pinned.is_set() || !STATE.shadow.action.get().is_null() || action.is_null() {
            return None;
        }
        let vtable = action.read::<Address>()?;
        if vtable.is_null() {
            return None;
        }
        // The word before the vtable and its slots, read straight into the shadow (C's read_local into uics_shadow).
        if !STATE.shadow.words.with_mut(|words| vtable.offset(0usize.wrapping_sub(8)).read_slice(words)) {
            return None;
        }
        if STATE.shadow.words.at(2)
            != image::address_in(base, data::control_position_action::proposed::pin::IS_POSSIBLE_WHOLE.rva)
                .value() as u64
            || STATE.shadow.words.at(3)
                != image::address_in(base, data::control_position_action::proposed::function::EXECUTE.rva)
                    .value() as u64
        {
            return None;
        }
        Some(vtable)
    };
    let Some(vtable) = copied() else {
        bump(&STATE.counts.seat_plain);
        return call_or_fault(original, container, index);
    };
    STATE.shadow.words.set_at(2, c_api::possible_yes_address());
    c_api::set_shadow_vtable(vtable);
    STATE.shadow.action.set(action);
    action.store_plain(c_api::shadow_vtable_address());
    let done = call_or_fault(original, container, index);
    shadow_restore();
    bump(&STATE.counts.seat_forced);
    done
}

/// A container's perform: X4's own outside a call of ours; in a peek the class noted and nothing run; in an apply
/// X4's perform when the class is the one the event names (uics_perform; `which` 0 single, 1 multi).
pub fn perform(which: u32, container: Address, index: u32) -> u8 {
    let original = match STATE.seams.perform.at(which as usize) {
        Some(test) => Some(test),
        None => c_api::code::<PerformFn>(c_api::hook_trampoline(which)),
    };
    let mode = STATE.call.mode.load(Ordering::SeqCst);
    if mode == MODE_PASS || os::thread_id() != STATE.call.thread.get() {
        bump(&STATE.counts.passed);
        return call_or_fault(original, container, index);
    }
    let class = class(container, index, which as i32);
    STATE.call.seen.set(class);
    let seen = if class == CLASS_CONTROL { action(container, index, which != 0) } else { Address::NULL };
    STATE.call.seen_position.set(position_of(seen));
    if mode == MODE_PEEK {
        return 0; // asked, not done
    }
    if class == 0 || class != STATE.call.expected.get() {
        return 0; // another action now: nothing on any client
    }
    STATE.call.ran.set(1);
    if class != CLASS_CONTROL {
        let did = call_or_fault(original, container, index);
        STATE.call.did.set(i32::from(did));
        return did;
    }
    let mut done = 0;
    let way = c_api::seat_way(); // the pilot in the seat: X4's click sends him away, the hidden one seats
    if way & WAY_CLICK != 0 {
        done = perform_seat(original, container, index, which as i32);
    }
    if way & WAY_HIDDEN != 0 && c_api::seat_hide(action(container, index, which != 0)) != 0 {
        done = perform_seat(original, container, index, which as i32);
        c_api::seat_unhide();
    }
    done
}

/// The export through the guard's trampoline in one mode: true, or false with a fault counted (uics_call).
pub fn call(mode: i32, component: u64, connection: CText, index: u32, expected: u32) -> bool {
    let export_index = STATE.arming.export_index.get();
    let f = match STATE.seams.export.get() {
        Some(test) => Some(test),
        None if export_index < c_api::guard_max() => c_api::code(c_api::guard_trampoline(export_index)),
        None => None,
    };
    let slot = SlotArg::of_ctext(component, connection);
    let Some(f) = f else { return false };
    STATE.call.thread.set(os::thread_id());
    STATE.call.seen.set(0);
    STATE.call.seen_position.set(0);
    STATE.call.expected.set(expected);
    STATE.call.ran.set(0);
    STATE.call.did.set(0);
    STATE.call.mode.swap(mode, Ordering::SeqCst);
    let fault = guard::catch(Filter::AccessViolation, || c_api::export(f, &slot, index)).is_err();
    STATE.call.mode.swap(MODE_PASS, Ordering::SeqCst);
    shadow_restore(); // a fault inside a seat's apply: the action still has its own vtable after
    c_api::seat_unhide();
    if fault {
        bump(&STATE.counts.faults);
    }
    !fault
}
