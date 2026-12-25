//! X4's calls through C_k's vtable copy: the entries that run in slot k's scope (upkeep, environment, owner,
//! the environment's change, the docking's questions, a contact of the ship), the answers from slot k's last
//! values outside it, a call that comes from another slot's scope (that scope left, slot k's entered, the
//! call, that scope entered again), the first refused entry for the stop's row and the authority test. Its
//! state (the refusal, the counters, the switch's and the walk's test hooks) stays C (wrapped_calls_state.h:
//! the tests read and replace it by name).
use core::ffi::{CStr, c_char, c_int, c_void};

use x4::data::{component, controller, player_controller};
use x4::guard::{self, Filter};
use x4::{Address, CText, Row, image, os, stack};

use super::c_api::{self, PslotSlot};
use super::types::{CALLER_RING, PLAYER_SLOTS};
use super::{far_upkeep, scope, scope_store};

/// The frames the refusal's stack walk looks at (C's unwind_capture(1, 16, ..)).
const REFUSAL_WALK: usize = 16;
/// The image's callers the refusal keeps (C's pslot_refusal.rva[6]).
const REFUSAL_CALLERS: u32 = 6;
/// The 9.00 RVAs below this count as the image's (C's 0x8000000u).
const IMAGE_RVA_END: usize = 0x800_0000;

// ---- Refusals ----

/// The refusal's stack walk: the tests' own when set (pslot_capture_test), else the gate's; the count.
fn capture(frames: &mut [*mut c_void; REFUSAL_WALK]) -> usize {
    if c_api::capture_test_set() != 0 {
        return usize::from(c_api::capture_test(frames.as_mut_ptr()));
    }
    stack::capture(1, frames)
}

/// Only a frame-thread call with no open simulation scope can belong to the local presentation.
fn presentation_only(scope: u32, open: bool, on_frame: bool) -> bool {
    scope == 0 && open && on_frame
}

/// Keep the first skipped presentation call for the status without recording a refusal.
fn present_skip(k: u32, why: CText) {
    if c_api::present_skip_add() != 1 {
        return;
    }
    let mut frames = [core::ptr::null_mut::<c_void>(); REFUSAL_WALK];
    let got = guard::catch(Filter::AccessViolation, || capture(&mut frames)).unwrap_or(0);
    c_api::present_first(c_api::issued(), k, why);
    let base = image::base().addr();
    for frame in frames.iter().take(got) {
        if c_api::present_frames() == REFUSAL_CALLERS {
            break;
        }
        let at = frame.addr();
        if base != 0 && at > base && image::rva900(at - base) < IMAGE_RVA_END {
            c_api::present_caller_add(image::rva900(at - base) as u32);
        }
    }
}

/// Skips followed by the first call's tick, slot, reason and image callers.
pub fn present_text(row: &mut Row<'_>) {
    row.append_text(" slot_present_skips=").append_i64(c_api::present_skips());
    if !row.fits() || c_api::present_why().is_null() {
        return;
    }
    row.append_char(b'/').append_u64(c_api::present_tick());
    row.append_char(b'/').append_uint(c_api::present_slot());
    row.append_char(b'/').append_ctext(c_api::present_why()).append_char(b'/');
    let frames = c_api::present_frames();
    for i in 0..frames {
        if i != 0 {
            row.append_char(b',');
        }
        row.append_hex(c_api::present_caller(i));
    }
    if frames == 0 {
        row.append_char(b'-');
    }
}

/// A refused entry counted; the first of the session kept for the stop's row: the tick, the slot, the scope
/// that was open, frame thread or not, the thread, the why and the image's first callers.
fn note_refusal(k: u32, why: CText) {
    c_api::refusals_add();
    if c_api::refusal_noted() != 0 {
        return;
    }
    let mut frames = [core::ptr::null_mut::<c_void>(); REFUSAL_WALK];
    // C's __try/__except(EXCEPTION_ACCESS_VIOLATION): a walk that faults found nothing.
    let got = guard::catch(Filter::AccessViolation, || capture(&mut frames)).unwrap_or(0);
    c_api::refusal_tick_set(c_api::issued());
    c_api::refusal_slot_set(k);
    c_api::refusal_scope_set(c_api::scope_slot());
    c_api::refusal_frame_set(u32::from(scope_store::frame_thread()));
    c_api::refusal_thread_set(os::thread_id());
    c_api::refusal_frames_set(0);
    let base = image::base().addr();
    let mut kept = 0;
    for frame in frames.iter().take(got) {
        if kept == REFUSAL_CALLERS {
            break;
        }
        let at = frame.addr();
        if base != 0 && at > base && image::rva900(at - base) < IMAGE_RVA_END {
            c_api::refusal_caller_set(kept, image::rva900(at - base) as u32);
            kept += 1;
            c_api::refusal_frames_set(kept);
        }
    }
    c_api::refusal_why_set(why);
}

/// The refusal kept and the slots failed (C's pslot_note_refusal and pslot_async); false.
fn refuse(k: u32, why: CText) -> bool {
    note_refusal(k, why);
    scope::async_fail(why);
    false
}

/// Slot k's scope opened for one call of `why` from outside every scope on the frame thread; false (counted,
/// the first refusal kept, the slots failed) where it cannot open.
pub fn scope_begin(k: u32, s: *const PslotSlot, why: CText) -> bool {
    if c_api::scope_slot() != 0 || !scope_store::frame_thread() {
        c_api::record_refused_add(s);
        return refuse(k, why);
    }
    scope::enter(k) || refuse(k, why)
}

// ---- A call from another slot's scope ----

/// Slot k's scope opened for one call of `why`, also from inside slot j's scope (a highway controller over a
/// slot ship hands its calls on): j's left first and named in `outer`; false (refused) where it cannot.
pub fn call_begin(k: u32, s: *const PslotSlot, why: CText, outer: &mut u32) -> bool {
    *outer = 0;
    let j = c_api::scope_slot();
    let open = j == 0 && c_api::presentation_open() != 0;
    if presentation_only(j, open, open && scope_store::frame_thread()) {
        present_skip(k, why);
        return false;
    }
    let cannot_switch = j != 0 && (c_api::switch_on() == 0 || !(2..=PLAYER_SLOTS).contains(&j) || j == k);
    if !scope_store::frame_thread() || cannot_switch {
        c_api::record_refused_add(s);
        return refuse(k, why);
    }
    if j != 0 {
        if c_api::switch_leave(j) == 0 {
            c_api::record_refused_add(s);
            return refuse(k, why);
        }
        *outer = j;
        c_api::switches_add();
    }
    if c_api::switch_enter(k) == 0 {
        c_api::record_refused_add(s);
        if *outer != 0 && c_api::switch_enter(*outer) == 0 {
            c_api::switch_back_fails_add();
        }
        *outer = 0;
        // the row names the scope the call came from
        return refuse(k, why);
    }
    true
}

/// Slot k's scope closed after the call (a failure named `why` when it does not) and slot `outer`'s entered
/// again.
pub fn call_end(k: u32, outer: u32, why: CText) {
    if c_api::switch_leave(k) == 0 {
        scope::async_fail(why);
    }
    if outer != 0 && c_api::switch_enter(outer) == 0 {
        c_api::switch_back_fails_add();
        scope::async_fail(CText::of(c"switch_back"));
    }
}

/// The stop row's part (pilot_why_text): the switches, the refusals, the highway's first resolve, the first
/// refusal with its callers; as C, no callers more once the text counted `capacity`.
pub fn refusal_text(row: &mut Row<'_>, capacity: usize) {
    row.append_text(" slot_switches=").append_i64(c_api::switches());
    row.append_char(b'/').append_i64(c_api::switch_back_fails());
    row.append_text(" slot_refusals=").append_i64(c_api::refusals());
    row.append_text(" slot_highway=").append_u64(c_api::highway_first());
    row.append_char(b'/').append_uint(c_api::highway_slot());
    row.append_char(b'/').append_i64(c_api::highway_ticks());
    if row.len() >= capacity || c_api::refusal_noted() == 0 {
        return;
    }
    row.append_text(" slot_refusal=").append_u64(c_api::refusal_tick());
    row.append_char(b'/').append_uint(c_api::refusal_slot());
    row.append_char(b'/').append_uint(c_api::refusal_scope());
    row.append_char(b'/').append_uint(c_api::refusal_frame());
    row.append_char(b'/').append_hex(c_api::refusal_thread());
    row.append_char(b'/').append_ctext(c_api::refusal_why()).append_char(b'/');
    let callers = c_api::refusal_frames();
    for i in 0..callers {
        if row.len() >= capacity {
            break;
        }
        if i != 0 {
            row.append_char(b',');
        }
        row.append_hex(c_api::refusal_caller(i));
    }
    if callers == 0 && row.len() < capacity {
        row.append_char(b'-');
    }
}

// ---- Answers outside the scope ----

/// Who asked getter `slot`: counted in a scope, in the render's slot, or outside both, where X4's caller goes
/// into the ring for the caller table (the thunks write it too).
fn note_caller(slot: u32, caller: Address) {
    if c_api::scope_slot() != 0 {
        c_api::getter_in_add(slot);
        return;
    }
    if c_api::render_in_slot() != 0 {
        c_api::getter_render_add(slot);
        return;
    }
    c_api::getter_out_add(slot);
    let at = c_api::caller_head_take() & (CALLER_RING - 1);
    c_api::caller_ring_set(at, caller.value() as u64, slot);
}

/// Slot k's own scope is open on the frame thread.
fn in_own_scope(k: u32) -> bool {
    c_api::scope_slot() == k && scope_store::frame_thread()
}

/// The slot of a getter's controller when it answers from slot k's last values (outside k's own scope); 0
/// when X4's own getter answers.
fn answering_slot(controller: *mut c_void, getter: u32, caller: Address) -> u32 {
    let k = scope_store::of(controller);
    note_caller(getter, caller);
    if k == 0 || in_own_scope(k) { 0 } else { k }
}

/// Getter 49 (the flight assist asked by `argument`), pure reads of slot state scripts reach too.
pub fn assist(controller: *mut c_void, argument: u8, caller: Address) -> u8 {
    match answering_slot(controller, player_controller::slot::ASSIST.0, caller) {
        0 => c_api::getter_assist(controller, argument),
        k => c_api::slot_assist(k, u32::from(argument != 0)),
    }
}

/// Getter 50 (the agent mode: flight control, autopilot).
pub fn agent_mode(controller: *mut c_void, caller: Address) -> u8 {
    match answering_slot(controller, player_controller::slot::AGENT_MODE.0, caller) {
        0 => c_api::getter_agent_mode(controller),
        k => c_api::slot_agent_mode(k),
    }
}

/// Getter 14 (the smoothed throttle).
pub fn throttle(controller: *mut c_void, caller: Address) -> f32 {
    match answering_slot(controller, player_controller::slot::SMOOTHED_THROTTLE.0, caller) {
        0 => c_api::getter_throttle(controller),
        k => c_api::slot_throttle(k),
    }
}

/// Getter 23 (no highway).
pub fn no_highway(controller: *mut c_void, caller: Address) -> u8 {
    match answering_slot(controller, player_controller::slot::NO_HIGHWAY.0, caller) {
        0 => c_api::getter_no_highway(controller),
        k => c_api::slot_no_highway(k),
    }
}

// ---- Entries run in the scope ----

/// The failure names of one of entries 33..36: a controller of no slot, a scope that does not open, one that
/// does not close.
struct EntryNames {
    /// The controller is no slot's and not retired.
    unknown: &'static CStr,
    /// Slot k's scope did not open.
    scope: &'static CStr,
    /// Slot k's scope did not close.
    leave: &'static CStr,
}

/// One of X4's entries 33..36 for C_k: counted; run straight in slot k's own scope, else in its scope opened
/// for it and closed also when X4 throws (C's __finally); dropped for a retired controller.
fn entry(
    controller: *mut c_void,
    names: &EntryNames,
    count: impl FnOnce(*const PslotSlot),
    call: impl FnOnce(),
) {
    let k = scope_store::of(controller);
    if k == 0 {
        if !scope_store::is_retired(controller) {
            scope::async_fail(CText::of(names.unknown));
        }
        return;
    }
    let s = c_api::slot_record(k).cast_const();
    count(s);
    if in_own_scope(k) {
        call();
        return;
    }
    let mut outer = 0;
    if call_begin(k, s, CText::of(names.scope), &mut outer) {
        guard::finally(call, || call_end(k, outer, CText::of(names.leave)));
    }
}

/// Entry 33: the controller's upkeep.
pub fn upkeep(controller: *mut c_void, now: f64) {
    let names = EntryNames { unknown: c"upkeep_unknown", scope: c"upkeep_scope", leave: c"upkeep_leave" };
    let call = || c_api::fn_upkeep_call(controller, now);
    let count = |s| {
        c_api::record_upkeep_add(s);
        far_upkeep::ran(scope_store::of(controller));
    };
    entry(controller, &names, count, call);
}

/// Entry 34: the controller's environment.
pub fn environment(controller: *mut c_void, a: *mut c_void, b: *mut c_void) {
    let names = EntryNames {
        unknown: c"environment_unknown",
        scope: c"environment_scope",
        leave: c"environment_leave",
    };
    let call = || c_api::fn_environment_call(controller, a, b);
    entry(controller, &names, |s| c_api::record_environment_add(s), call);
}

/// Entry 35: the controller's owner.
pub fn owner(controller: *mut c_void, a: *mut c_void, b: *mut c_void, c: *mut c_void) {
    let names = EntryNames { unknown: c"owner_unknown", scope: c"owner_scope", leave: c"owner_leave" };
    let call = || c_api::fn_owner_call(controller, a, b, c);
    entry(controller, &names, |s| c_api::record_owner_add(s), call);
}

/// Entry 36: the environment's change (counted with the environment's, as C).
pub fn change(controller: *mut c_void, a: *mut c_void, b: *mut c_void, c: c_char) {
    let names = EntryNames { unknown: c"change_unknown", scope: c"change_scope", leave: c"change_leave" };
    let call = || c_api::fn_change_call(controller, a, b, c);
    entry(controller, &names, |s| c_api::record_environment_add(s), call);
}

// ---- The docking's questions ----

/// Slot k's scope opened for X4's docking questions (51..53 read the player's flight bank) to C_k outside it:
/// k, or 0 (X4's player, its own scope, or a scope that cannot open: X4's call as it is, counted).
fn dock_begin(controller: *mut c_void) -> u32 {
    let k = scope_store::of(controller);
    if k == 0 || in_own_scope(k) {
        return 0;
    }
    if !scope::enter(k) {
        c_api::dockq_plain_add();
        return 0;
    }
    c_api::dockq_scoped_add();
    k
}

/// The docking question's scope closed (a failure named `why` when it does not).
fn dock_end(k: u32, why: &'static CStr) {
    if k != 0 && !scope::leave(k) {
        scope::async_fail(CText::of(why));
    }
}

/// Entry 51: the dock's state changed.
pub fn dock_state(controller: *mut c_void, state: c_int) {
    let k = dock_begin(controller);
    c_api::getter_dock_state(controller, state);
    dock_end(k, c"dock_state_leave");
}

/// Entry 52: how the ship docks.
pub fn dock_mode(controller: *mut c_void) -> c_int {
    let k = dock_begin(controller);
    let mode = c_api::getter_dock_mode(controller);
    dock_end(k, c"dock_mode_leave");
    mode
}

/// Entry 53: the docking's reference object.
pub fn dock_reference(controller: *mut c_void, out: *mut c_void) -> *mut c_void {
    let k = dock_begin(controller);
    let answer = c_api::getter_dock_reference(controller, out);
    dock_end(k, c"dock_reference_leave");
    answer
}

// ---- A contact of the ship ----

/// Entry 22: a contact of the controller's ship; X4's answer is its own player's (a hard contact ends that
/// player's travel), so for C_k it runs in slot k's scope, closed also when X4 throws (status contact=).
pub fn contact(controller: *mut c_void, contact: *mut c_void, out: *mut c_void) {
    let k = scope_store::of(controller);
    let mut entered = 0;
    if k != 0 && !in_own_scope(k) {
        entered = if scope::enter(k) { k } else { 0 };
        if entered != 0 {
            c_api::contact_scoped_add();
        } else {
            c_api::contact_plain_add();
        }
    }
    guard::finally(
        || c_api::getter_contact(controller, contact, out),
        || {
            if entered != 0 && !scope::leave(entered) {
                scope::async_fail(CText::of(c"contact_leave"));
            }
        },
    );
}

// ---- The authority test ----

/// Pilot native's authority patch (d8dd50): Some(answer) for C_k outside its own scope (its snapshot) and for
/// the canonical controller while a slot's scope is open; None where X4's own test answers.
pub fn authority(controller: *mut c_void) -> Option<bool> {
    let k = scope_store::of(controller);
    if c_api::armed() == 0 || controller.is_null() {
        return None;
    }
    let me = Address::new(controller.addr());
    if k == 0 && scope_store::is_retired(controller) {
        return Some(true);
    }
    let global = if k != 0 {
        if in_own_scope(k) {
            return None;
        }
        c_api::slot_authority(k) != 0
    } else if me == c_api::native_canonical_controller() && c_api::scope_slot() != 0 {
        c_api::g1() != 0
    } else {
        return None;
    };
    if global {
        return Some(true);
    }
    // Yes also when the ship is unreadable, none, or not in the universe (C's read_local of both).
    let ship = me.offset(controller::OBJECT).read::<Address>().filter(|ship| !ship.is_null());
    let in_universe = ship.and_then(|ship| ship.offset(component::IN_UNIVERSE.offset).read::<u8>());
    Some(in_universe.is_none_or(|flag| flag == 0))
}

#[cfg(test)]
/// Boundary cases for this module.
mod tests {
    use super::presentation_only;

    /// Only an unnested presentation call may bypass a controller switch.
    #[test]
    fn preserve_nested_scope_switches_and_thread_refusals() {
        assert!(presentation_only(0, true, true));
        assert!(!presentation_only(0, false, true));
        assert!(!presentation_only(0, true, false));
        assert!(!presentation_only(3, true, true));
    }
}
