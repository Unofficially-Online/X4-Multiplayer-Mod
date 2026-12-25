//! The apply of the tick's native events (path_release): a slot's section runs its native ops in order, slot 1
//! canonical, slot k inside its scope; a component that is gone is the same on every client, an identity that
//! differs stops (C's ui_replay/apply.h).
use x4::data::{component, universe_id};
use x4::{Address, CText, Ordering, image, registry};

use super::c_api::{self, Why};
use super::state::STATE;
use super::types::{ARGS, HEAD, INPUT_DOCK, OFFSET, REF, STRING_MAX, Staged, VECTOR, Vector, hook, op};
use super::{activities_adapt, calls_capture, refs_encode, targets_stub};

/// The object of a runtime ID through X4's map (C's uirep_component): NULL when X4's find is unknown, the map
/// unreadable or the ID unknown.
pub fn component(runtime: u64) -> Address {
    if !c_api::x4_find_known() {
        return Address::NULL;
    }
    let Some(map) = image::address_in(c_api::pnat_base(), universe_id::global::MAP.rva).read::<Address>()
    else {
        return Address::NULL;
    };
    c_api::x4_find(map, runtime, registry::FIND_MODE_COMPONENT)
}

/// The life byte of an object X4 has ended.
const ENDED: u8 = 2;

/// X4 has ended this object (C's uirep_ended): in one step on every client, while it leaves the ID table only when
/// its last handle is given up, which a client's own menus hold. A wreck is not ended.
pub(super) fn ended(object: Address) -> bool {
    object.offset(component::LIFECYCLE).read::<u8>() == Some(ENDED)
}

/// The object of a runtime ID, NULL when there is none or X4 has ended it.
pub(super) fn living(runtime: u64) -> Address {
    let object = if runtime != 0 { component(runtime) } else { Address::NULL };
    if !object.is_null() && ended(object) { Address::NULL } else { object }
}

/// A reference as this client finds it (C's uirep_resolve's answer).
#[derive(Clone, Copy)]
pub enum Resolved {
    /// The object, the identities equal.
    Found(Address),
    /// Gone (the same on every client).
    Gone,
    /// The identities differ: stop.
    Mismatch,
}

/// Combine saved and created portable-check lookups; returns `Some(runtime)` only when a single unique ID matches.
fn combine_portable_matches(
    saved: crate::determinism::creation::world_identity::PortableFound,
    created: crate::determinism::creation::world_identity::PortableFound,
) -> Option<u64> {
    use crate::determinism::creation::world_identity::PortableFound;

    match (saved, created) {
        (PortableFound::One(rt), PortableFound::Nothing)
        | (PortableFound::Nothing, PortableFound::One(rt)) => Some(rt),
        (PortableFound::One(a), PortableFound::One(b)) if a == b => Some(a),
        _ => None,
    }
}

/// Resolve a shifted runtime ID uniquely by its portable check across saved and created tables (split-attention only).
fn resolve_portable_by_check(check: u32) -> Option<(u64, Address)> {
    if check == 0 {
        return None;
    }
    let saved = crate::determinism::creation::world_identity::find_by_portable_check(check);
    let created = crate::determinism::creation::world_created::find_by_portable_check(check);
    let alt_rt = combine_portable_matches(saved, created)?;
    let alt_obj = living(alt_rt);
    if alt_obj.is_null() || refs_encode::check_of(alt_rt) != check {
        return None;
    }
    Some((alt_rt, alt_obj))
}

/// C's `x4replay_runtime_by_check` (ui_replay/apply.h, built as C by default): the one object with this saved identity in
/// the saved and the created tables together, 0 when there is none or more than one.
mod to_c {
    use crate::determinism::creation::{world_created, world_identity};

    x4::c_api_function! {
        [] x4replay runtime_by_check(check: u32) -> u64 = super::combine_portable_matches(
            world_identity::find_by_portable_check(check),
            world_created::find_by_portable_check(check),
        )
        .unwrap_or(0)
    }
}

/// A reference's object (C's uirep_resolve), with the runtime ID and the object as found (NULL when gone).
pub fn resolve(bytes: &[u8; REF]) -> (Resolved, u64, Address) {
    let (runtime, check) = refs_encode::get_ref(bytes);
    let object = living(runtime);
    // With sector loading on a runtime ID alone names nothing: it can be a stranger's on another PC. So a reference
    // sent without an identity is gone on every PC, the sender's too, and an identity that is not here is gone as well.
    let apart = x4::perf_hooks::satt_mode() == 2;
    if apart && check == 0 {
        return (Resolved::Gone, runtime, Address::NULL);
    }
    if !object.is_null() {
        let now = refs_encode::check_of(runtime);
        if now == check {
            return (Resolved::Found(object), runtime, object);
        }
        if check == 0 && now != 0 {
            // Captured mid-tick on a freshly spawned object (e.g. a lockbox drop/crate) before created_frame
            // assigned its deterministic portable ID at the end of the capture tick.
            return (Resolved::Found(object), runtime, object);
        }
    }
    // Split-attention portable fallback: when X4MP_SPLIT_ATTENTION=2 is active and a runtime ID shifted
    // across disjoint bubbles, resolve the component uniquely by its portable identity check.
    // A journal replay (test only) does the same: another build gives the recorded objects other runtime IDs; what it
    // does not find is gone, the same on every client that replays.
    let replay = crate::core::net::adaptive::replays();
    if check != 0
        && (replay || apart)
        && let Some((alt_rt, alt_obj)) = resolve_portable_by_check(check)
    {
        return (Resolved::Found(alt_obj), alt_rt, alt_obj);
    }
    if object.is_null() || replay || apart {
        (Resolved::Gone, runtime, Address::NULL)
    } else {
        (Resolved::Mismatch, runtime, object)
    }
}

/// The reference at `at` in an event's data.
fn reference_at(data: &[u8], at: usize) -> &[u8; REF] {
    data[at..at + REF].try_into().expect("reference")
}

/// Whether a component hangs in the universe's tree (a destroyed one leaves the ID table at a moment that differs
/// by client: out of the world counts as gone).
fn in_world(object: Address) -> bool {
    object.offset(component::IN_UNIVERSE.offset).read::<u8>().is_some_and(|alive| alive != 0)
}

/// How an event's run ended (C's return paths of uirep_run_native).
enum Ran {
    /// Applied (counted as a native event applied).
    Applied,
    /// A component gone: counted stale, the event applied (C's early return 1 inside the call).
    Gone,
    /// Stop with the reason.
    Stop,
}

/// The soft target's set or clear on a component, the cycling hint kept as this client's UI left it.
fn run_target(code: u32, data: &[u8], why: Why) -> Ran {
    let (resolved, _, object) = resolve(reference_at(data, 0));
    let object = match resolved {
        Resolved::Mismatch => {
            if !object.is_null() && !in_world(object) {
                STATE.stale.fetch_add(1, Ordering::SeqCst);
                return Ran::Applied;
            }
            why.set(MISMATCH);
            return Ran::Stop;
        }
        Resolved::Gone => {
            STATE.stale.fetch_add(1, Ordering::SeqCst);
            return Ran::Applied;
        }
        Resolved::Found(object) => object,
    };
    if !in_world(object) {
        STATE.stale.fetch_add(1, Ordering::SeqCst);
        return Ran::Applied;
    }
    // the stock functions also write the cycling hint: it stays what this client's UI left
    let hint = targets_stub::get_hint();
    let association = object.offset(component::UI_ASSOCIATION);
    if code == op::TARGET_SET {
        let offset: [u8; OFFSET] = data[REF + 1..REF + 1 + OFFSET].try_into().expect("offset");
        c_api::x4_target_set(association, &offset, data[REF]);
    } else {
        c_api::x4_target_clear(association);
    }
    targets_stub::set_hint(hint);
    Ran::Applied
}

/// The address of argument place `i`'s vector, its bytes copied in (X4 reads them during the call).
fn keep_vector(i: usize, bytes: &[u8]) -> u64 {
    let mut vector = Vector::EMPTY;
    vector.bytes.copy_from_slice(bytes);
    STATE.apply.vectors.set_at(i, vector);
    c_api::vector_word(i)
}

/// The address of argument place `i`'s text, kept 0-terminated (X4 reads it during the call).
fn keep_text(i: usize, text: &[u8]) -> u64 {
    let mut kept = [0u8; STRING_MAX + 1];
    kept[..text.len()].copy_from_slice(text);
    STATE.apply.strings.set_at(i, kept);
    c_api::text_word(i)
}

/// A generic call's arguments from the wire, then X4's function (another player's ship skipped, a walking slot's
/// dock request through its airlock).
fn run_call(slot: u32, data: &[u8], why: Why) -> Ran {
    let hook_index = u32::from(data[0]);
    let Some((spec, _)) = c_api::call_spec(hook_index) else {
        // C reads the missing spec and faults inside the frame's guard: its stop reason
        why.set(CText::of(c"ui_fault"));
        return Ran::Stop;
    };
    let mut a = [0u64; ARGS];
    let mut at = 1;
    for (i, &letter) in spec.iter().enumerate() {
        match letter {
            b'P' => a[i] = c_api::p1_player().value() as u64,
            b'C' | b'I' | b'i' => {
                if letter == b'i' && refs_encode::get_ref(reference_at(data, at)) == (0, 0) {
                    // 0 as sent
                    at += REF;
                    a[i] = 0;
                    continue;
                }
                let (resolved, runtime, object) = resolve(reference_at(data, at));
                at += REF;
                match resolved {
                    Resolved::Mismatch => {
                        why.set(MISMATCH);
                        return Ran::Stop;
                    }
                    Resolved::Gone => return Ran::Gone,
                    Resolved::Found(..) => {
                        a[i] = if letter == b'C' { object.value() as u64 } else { runtime };
                    }
                }
            }
            b'b' => {
                a[i] = u64::from(data[at]);
                at += 1;
            }
            b'w' => {
                a[i] = u64::from(u32::from_le_bytes(data[at..at + 4].try_into().expect("word")));
                at += 4;
            }
            b'V' => {
                a[i] = keep_vector(i, &data[at..at + VECTOR]);
                at += VECTOR;
            }
            b's' => {
                let length = usize::from(data[at]);
                at += 1;
                a[i] = keep_text(i, &data[at..at + length]);
                at += length;
            }
            _ => a[i] = 0,
        }
    }
    // another player's ship as this player's own: refused at capture, skipped here everywhere
    if calls_capture::call_other_ship(spec, hook_index, &a, slot) {
        STATE.calls.other_ship_skipped.fetch_add(1, Ordering::SeqCst);
        return Ran::Applied;
    }
    // A walking slot's dock request is its way out through the airlock (players/slots/pilot_death); a slot in its
    // own spacesuit gets X4's handler, as in the plain game (0 from the home key, the tick noted).
    if slot >= 2
        && matches!(hook_index, hook::QUICKDOCK | hook::DOCKAT | hook::DOCKREASON)
        && c_api::home_key(slot, INPUT_DOCK)
    {
        STATE.calls_applied.fetch_add(1, Ordering::SeqCst);
        return Ran::Applied;
    }
    c_api::forward(hook_index, &a);
    if slot == 1 && hook_index == hook::UNDOCK {
        c_api::vehicle_allow(c_api::stats_issued());
    }
    STATE.calls_applied.fetch_add(1, Ordering::SeqCst);
    Ran::Applied
}

/// One native event of slot `slot` (C's uirep_run_native): false = stop with `why` set.
fn run_native(slot: u32, code: u32, data: &[u8], why: Why) -> bool {
    let ran = match code {
        op::ACTIVITY_START => {
            if slot >= 2 {
                activities_adapt::adapter_start(slot, i32::from(data[0]));
            } else {
                c_api::x4_activity_start(Address::NULL, i32::from(data[0]), data[1]);
            }
            Ran::Applied
        }
        op::ACTIVITY_STOP => {
            if slot >= 2 {
                activities_adapt::adapter_stop(slot, i32::from(data[0]));
            } else {
                c_api::x4_activity_stop(Address::NULL, i32::from(data[0]), data[1]);
            }
            Ran::Applied
        }
        op::TARGET_SET | op::TARGET_CLEAR => run_target(code, data, why),
        op::CALL => run_call(slot, data, why),
        op::PLAN_EVENT => {
            if c_api::plan_run(slot, data, why) {
                Ran::Applied
            } else {
                Ran::Stop
            }
        }
        op::COMPSLOT => {
            if c_api::compslot_run(slot, data, why) {
                Ran::Applied
            } else {
                Ran::Stop
            }
        }
        _ => Ran::Applied,
    };
    match ran {
        Ran::Stop => return false,
        Ran::Gone => {
            STATE.stale.fetch_add(1, Ordering::SeqCst);
        }
        Ran::Applied => {}
    }
    STATE.applied_native.fetch_add(1, Ordering::SeqCst);
    true
}

/// A staged section's native events in order (C's uirep_run_section); Lua's ops wait for the probe's frame.
pub fn run_section(slot: u32, entry: &Staged, why: Why) -> bool {
    let count = entry.bytes[3];
    let mut at = HEAD;
    for _ in 0..count {
        let (code, length) = (u32::from(entry.bytes[at]), usize::from(entry.bytes[at + 1]));
        if code < op::LUA_FIRST && !run_native(slot, code, &entry.bytes[at + 2..], why) {
            return false;
        }
        at += 2 + length;
    }
    true
}

/// The stop reason of an identity that differs (C's literal).
const MISMATCH: CText = CText::of(c"ui_ref_mismatch");

#[cfg(test)]
mod portable_fallback_tests {
    use super::combine_portable_matches;
    use crate::determinism::creation::world_identity::PortableFound;

    /// A unique match across either saved or created portable tables resolves the shifted runtime ID.
    #[test]
    fn unique_portable_match_resolves_shifted_runtime_id() {
        assert_eq!(combine_portable_matches(PortableFound::One(0x1056), PortableFound::Nothing), Some(0x1056));
        assert_eq!(combine_portable_matches(PortableFound::Nothing, PortableFound::One(0x2056)), Some(0x2056));
        assert_eq!(
            combine_portable_matches(PortableFound::One(0x3056), PortableFound::One(0x3056)),
            Some(0x3056)
        );
    }

    /// Ambiguous or absent matches always fail closed without guessing a runtime ID.
    #[test]
    fn ambiguous_or_missing_portable_matches_fail_closed() {
        assert_eq!(combine_portable_matches(PortableFound::Nothing, PortableFound::Nothing), None);
        assert_eq!(combine_portable_matches(PortableFound::Several, PortableFound::Nothing), None);
        assert_eq!(combine_portable_matches(PortableFound::Nothing, PortableFound::Several), None);
        assert_eq!(combine_portable_matches(PortableFound::One(0x1056), PortableFound::One(0x2056)), None);
    }
}
