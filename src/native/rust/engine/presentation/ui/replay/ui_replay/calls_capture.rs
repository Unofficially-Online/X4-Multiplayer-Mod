//! The orders' clear calls and the generic calls: captured as events of this client's slot or passed to X4 as
//! they are (the families' hooks, the cinematic camera's repeats, another player's ship refused), the bytes a call
//! takes on the wire, and the UI's move (C's ui_replay/calls.h).
use x4::guard;
use x4::{Address, CText, Ordering};

use super::components_describe::{self, Place};
use super::state::STATE;
use super::types::{ARGS, DETAIL, EVENT_MAX, REF, STRING_MAX, VECTOR, answer, hook, op};
use super::{activities_capture, c_api, events_push, refs_encode, refusals_note, ships_check, targets_stub};

/// One orders' clear (ClearOrders(id)): the event of this client's slot, or X4's own function (C's
/// uirep_orders_clear).
pub fn orders_clear(args: &[u64; ARGS]) -> u64 {
    if !events_push::capture_now() {
        STATE.passed.fetch_add(1, Ordering::SeqCst);
        return c_api::forward(hook::CLEAR, args);
    }
    let mut data = [0u8; REF];
    refs_encode::put_ref(&mut data, args[0]);
    u64::from(events_push::push(op::ORDERS_CLEAR, &data))
}

/// The orders' clear with its two flags (C's uirep_orders_clear2): the flags as bits 0 and 1 of the last byte.
pub fn orders_clear2(args: &[u64; ARGS]) -> u64 {
    if !events_push::capture_now() {
        STATE.passed.fetch_add(1, Ordering::SeqCst);
        return c_api::forward(hook::CLEAR2, args);
    }
    let mut data = [0u8; REF + 1];
    let place: &mut [u8; REF] = (&mut data[..REF]).try_into().expect("reference");
    refs_encode::put_ref(place, args[0]);
    data[REF] = u8::from(args[1] & 0xff != 0) | (u8::from(args[2] & 0xff != 0) << 1);
    u64::from(events_push::push(op::ORDERS_CLEAR2, &data))
}

/// The argument place of a spec's check-only flag (C's uirep_spec_checkonly).
fn check_only_at(spec: &[u8]) -> Option<usize> {
    spec.iter().position(|&letter| letter == b'k')
}

/// The generic calls whose component arguments (I, i) are the calling player's own objects: all but a dock
/// request's container (C's uirep_call_own_objects).
fn call_own_objects(hook_index: u32) -> bool {
    hook_index != hook::DOCKAT && hook_index != hook::DOCKREASON
}

/// Whether a call names another player's ship as the caller's own object (C's uirep_call_other_ship): refused at
/// capture and skipped at the apply, the same on every client (the menus grey it out).
pub fn call_other_ship(spec: &[u8], hook_index: u32, args: &[u64; ARGS], slot: u32) -> bool {
    if !call_own_objects(hook_index) {
        return false;
    }
    spec.iter().take(ARGS).enumerate().any(|(i, &letter)| {
        matches!(letter, b'I' | b'i') && args[i] != 0 && ships_check::other_slot_ship(args[i], slot)
    })
}

// The cutscene manager may set them again and again while a camera runs; an activate, live stream or deactivate
// starts over.
/// The cinematic camera's target and location: only a change is captured (per hook, this client's own; C's
/// uirep_cine_repeat): true = the same value again.
pub fn cine_repeat(hook_index: u32, args: &[u64; ARGS]) -> bool {
    if !(hook::CINE_ACTIVATE..=hook::CINE_DEACTIVATE).contains(&hook_index) {
        return false;
    }
    STATE.calls.cine_calls[(hook_index - hook::CINE_ACTIVATE) as usize].fetch_add(1, Ordering::SeqCst);
    if matches!(hook_index, hook::CINE_ACTIVATE | hook::CINE_LIVESTREAM | hook::CINE_DEACTIVATE) {
        STATE.calls.cine_have.set([0; 2]);
        return false;
    }
    let i = usize::from(hook_index != hook::CINE_TARGET);
    let value = args[1] & 0xffff_ffff;
    if STATE.calls.cine_have.at(i) != 0 && STATE.calls.cine_last.at(i) == value {
        STATE.calls.cine_repeats.fetch_add(1, Ordering::SeqCst);
        return true;
    }
    STATE.calls.cine_have.set_at(i, 1);
    STATE.calls.cine_last.set_at(i, value);
    false
}

/// The bytes of `detail` up to its first 0 (C passes the char array as a string).
fn text_of(detail: &[u8]) -> &[u8] {
    &detail[..detail.iter().position(|&b| b == 0).unwrap_or(detail.len())]
}

/// A component argument's reference into the event, or why not (C's I / i cases).
fn put_component(runtime: u64, data: &mut [u8], n: &mut usize, detail: &mut [u8]) -> Option<CText> {
    if c_api::component_of(runtime).is_null() || refs_encode::check_of(runtime) == 0 {
        components_describe::describe(c_api::component_of(runtime), runtime, detail);
        return Some(UNMAPPED);
    }
    let place: &mut [u8; REF] = (&mut data[*n..*n + REF]).try_into().expect("reference");
    refs_encode::put_ref(place, runtime);
    *n += REF;
    None
}

// A predicted call sets its check-only flag in the caller's arguments and answers what X4 answers.
/// One generic hooked call (C's uirep_call): captured as an event of this client's slot with its arguments on the
/// wire, refused with the reason and the detail, or passed to X4 (no capture now, a query, no spec).
pub fn call(hook_index: u32, a: &mut [u64; ARGS]) -> u64 {
    let spec = c_api::call_spec(hook_index);
    let Some((spec, returns)) = spec.filter(|_| events_push::capture_now()) else {
        STATE.passed.fetch_add(1, Ordering::SeqCst);
        return c_api::forward(hook_index, a);
    };
    let check_only = check_only_at(spec);
    if let Some(k) = check_only
        && a[k] & 0xff != 0
    {
        return c_api::forward(hook_index, a); // a query changes nothing
    }
    if cine_repeat(hook_index, a) {
        return 1; // the cutscene manager's target / location again: sent once
    }
    let mut data = [0u8; EVENT_MAX];
    let mut n = 0;
    let mut why: Option<CText> = None;
    let mut detail = [0u8; DETAIL];
    let mut args = *a; // what goes on the wire (AutopilotStart's target may become its place)
    let mut place = Place::default();
    if hook_index == hook::AP_START {
        why = components_describe::ap_place(&mut args, &mut place, &mut detail);
    }
    data[n] = hook_index as u8;
    n += 1;
    for (i, &letter) in spec.iter().enumerate() {
        if why.is_some() {
            break;
        }
        match letter {
            b'P' => {
                if args[i] != c_api::p1_player().value() as u64 {
                    why = Some(CText::of(c"not_the_player"));
                }
            }
            b'C' => {
                let component_at = Address::new(args[i] as usize);
                let id = if component_at.is_null() { 0 } else { targets_stub::component_id(component_at) };
                if id == 0 || refs_encode::check_of(id) == 0 {
                    why = Some(UNMAPPED);
                    if detail[0] == 0 {
                        components_describe::describe(component_at, id, &mut detail);
                    }
                } else {
                    let place: &mut [u8; REF] = (&mut data[n..n + REF]).try_into().expect("reference");
                    refs_encode::put_ref(place, id);
                    n += REF;
                }
            }
            b'I' => {
                if args[i] == 0 {
                    // no component: C describes NULL with ID 0
                    why = Some(UNMAPPED);
                    components_describe::describe(Address::NULL, 0, &mut detail);
                } else {
                    why = put_component(args[i], &mut data, &mut n, &mut detail);
                }
            }
            b'i' => {
                // a component or 0
                if args[i] == 0 {
                    data[n..n + REF].fill(0);
                    n += REF;
                } else {
                    why = put_component(args[i], &mut data, &mut n, &mut detail);
                }
            }
            b'b' => {
                data[n] = args[i] as u8;
                n += 1;
            }
            b'w' => {
                data[n..n + 4].copy_from_slice(&(args[i] as u32).to_le_bytes());
                n += 4;
            }
            b'V' => {
                if args[i] == 0 || !Address::new(args[i] as usize).read_into(&mut data[n..n + VECTOR]) {
                    why = Some(CText::of(c"vector"));
                } else {
                    n += VECTOR;
                }
            }
            b's' => match c_api::arg_text(args[i], STRING_MAX + 1) {
                Some(text) if text.len() <= STRING_MAX => {
                    data[n] = text.len() as u8;
                    data[n + 1..n + 1 + text.len()].copy_from_slice(text);
                    n += 1 + text.len();
                }
                _ => why = Some(CText::of(c"string")),
            },
            _ => {} // k, -
        }
    }
    if why.is_none() && call_other_ship(spec, hook_index, &args, c_api::capture_slot()) {
        why = Some(CText::of(c"other_slot_ship"));
        STATE.calls.other_ship_refused.fetch_add(1, Ordering::SeqCst);
    }
    if let Some(why) = why {
        refusals_note::note_detail(c_api::hook_name(hook_index), why, Some(text_of(&detail)));
        return 0;
    }
    if !events_push::push(op::CALL, &data[..n]) {
        return 0;
    }
    if hook_index == hook::AP_START || hook_index == hook::AP_STOP {
        // whose code asked
        activities_capture::act_note(b'a' as _, op::CALL, if hook_index == hook::AP_START { 1 } else { 2 });
    }
    if returns == answer::PREDICT
        && let Some(k) = check_only
    {
        a[k] = 1;
        return c_api::forward(hook_index, a);
    }
    1
}

/// The bytes a call's arguments take on the wire after its hook byte, with it; 0 = not a valid call (C's
/// uirep_call_length).
pub fn call_length(spec: &[u8], data: &[u8]) -> u32 {
    let n = data.len() as u32;
    let mut at = 1u32;
    for &letter in spec {
        let mut need = match letter {
            b'C' | b'I' | b'i' => REF as u32,
            b'b' => 1,
            b'w' => 4,
            b'V' => VECTOR as u32,
            _ => 0,
        };
        if letter == b's' {
            if at >= n || usize::from(data[at as usize]) > STRING_MAX {
                return 0;
            }
            need = 1 + u32::from(data[at as usize]);
        }
        if need > n.wrapping_sub(at) {
            return 0;
        }
        at += need;
    }
    at
}

/// Notify both preview counters only when the outermost UI move starts or finishes.
fn preview_boundary(depth: crate::win_ffi::c_long, entering: bool, update: impl FnOnce(i32)) -> bool {
    if depth != crate::win_ffi::c_long::from(entering) {
        return false;
    }
    update(i32::from(entering));
    true
}

/// The editor and the ship preview share the same local window, including on a failed UI move.
fn preview_counters(enter: i32) {
    c_api::construct_ui(enter);
    c_api::codes_ui(enter);
}

/// X4's UI move on the frame thread: the outermost one marks the client-local scope; the depth drops however
/// X4's move ends (C's uirep_ui_move, __finally).
pub fn ui_move(object: Address) {
    super::ui_thread::before_move();
    let outer = preview_boundary(c_api::ui_depth_enter(), true, preview_counters);
    if outer && super::ui_thread::enabled() {
        super::ui_thread::run(object);
    } else {
        move_body(object, outer);
    }
}

/// The probe's step by itself inside the entry's depth, as `move_body` would run it after X4's UI move
/// (`perf::pipe_hud`); false: it did not run, `move_body` keeps X4's order.
pub(super) fn step_first() -> bool {
    c_api::frame_top();
    let scope = super::ui_scope::enter(false);
    guard::finally(super::step_driver::step_first, || super::ui_scope::leave(scope))
}

/// `work` of the step itself between the probe's step and X4's UI move: outside the entry's depth.
pub(super) fn outside_ui(work: fn()) {
    preview_boundary(c_api::ui_depth_leave(), false, preview_counters);
    guard::finally(work, || {
        preview_boundary(c_api::ui_depth_enter(), true, preview_counters);
    });
}

/// X4's UI move; what its menus ask of a container's needs lies in copies of their own until it ends.
fn x4_move(object: Address, outer: bool) {
    if !outer {
        return c_api::x4_ui_move(object);
    }
    c_api::needs_ui(1);
    guard::finally(|| c_api::x4_ui_move(object), || c_api::needs_ui(0));
}

/// Complete the depth acquired by the entry on whichever thread owns this Move.
pub(super) fn move_body(object: Address, outer: bool) {
    if outer {
        c_api::frame_top();
        super::handoff::sample();
    }
    let scope = super::ui_scope::enter(false);
    let driver = outer && super::step_driver::begin();
    guard::finally(
        || {
            let skipped = driver && super::step_driver::skip_move();
            if !skipped {
                crate::perf::pipe_copy::around(outer, object, || {
                    crate::perf::map_profile::around(outer, || x4_move(object, outer))
                });
            }
            if driver {
                super::step_driver::finish(skipped);
            }
        },
        || {
            if driver {
                super::step_driver::cancel();
            }
            super::ui_scope::leave(scope);
            preview_boundary(c_api::ui_depth_leave(), false, preview_counters);
        },
    );
}

/// A UI move that is left out: the entry's depth and the previews close as behind one that ran.
pub(super) fn leave_out() {
    preview_boundary(c_api::ui_depth_leave(), false, preview_counters);
}

/// A component argument no other client can name (C's literal).
const UNMAPPED: CText = CText::of(c"unmapped");

/// A nested move must leave the first ship preview's snapshot intact until outer cleanup.
#[cfg(test)]
mod preview_tests {
    use super::preview_boundary;

    /// Record the post-increment and post-decrement depths of two nested moves and a new frame.
    #[test]
    fn nested_moves_keep_one_snapshot_per_frame() {
        let mut edges = [0; 4];
        let mut count = 0;
        for (depth, entering) in [(1, true), (2, true), (1, false), (0, false), (1, true), (0, false)] {
            let outer = preview_boundary(depth, entering, |edge| {
                edges[count] = edge;
                count += 1;
            });
            assert_eq!(outer, matches!((depth, entering), (1, true) | (0, false)));
        }
        assert_eq!(count, 4);
        assert_eq!(edges, [1, 0, 1, 0]);
    }
}
