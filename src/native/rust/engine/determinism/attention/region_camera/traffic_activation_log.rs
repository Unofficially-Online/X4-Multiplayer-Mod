//! The policy's mass traffic calls that only pass through with a diagnostic row (C's rc_activate and its three
//! stubs, rc_collect): a traffic object switched on (its active byte before and after, its pending-build byte),
//! and a lane build's objects with cached waypoints (how many, and the thread's random word before the build).
//! X4's answer is always X4's own; the rows are written only while the policy rows' window is kept.
use x4::Address;
use x4::data::traffic_object;

use super::c_api::{
    build_dump, call_native_activate, call_native_collect, pick_rows_ticks, policy, stub_count, thread_word,
};
use super::object_standin_resolve::object_two;
use super::pick_rows_log::{Extra, note};
use super::traffic_camera_resolve::sort_components;
use super::types::{call, object};
use super::world_watch::world_gone;

/// The policy row's sites of the three switch-on calls (pass, update a, update b).
const ACTIVATE_ROWS: [u32; 3] = [0x105, 0x106, 0x107];
/// The policy row's site of the collection.
const COLLECT_ROW: u32 = 0x108;

/// An X4 vector's end pointer, after its begin pointer.
const VECTOR_END: usize = 8;
/// Bytes per element of the collected vector (pointers).
const VECTOR_ELEMENT: u64 = 8;

/// A traffic object's active byte (a plain load; 0 for none, as C reads it before the call).
fn active_byte(traffic: Address) -> u8 {
    traffic.offset(traffic_object::proposed::ACTIVE).load_plain::<u8>()
}

/// Switch-on call `which` (0 the pass's, 1 and 2 the updates'): X4's switch, then the row; a dump of the
/// object's build when it went from off to on.
pub fn activate(which: u32, traffic: Address) {
    let stub = call::ACTIVATE + which;
    stub_count(stub);
    let before = if traffic.is_null() { 0 } else { active_byte(traffic) };
    call_native_activate(stub, traffic);
    if before == 0 && !traffic.is_null() && active_byte(traffic) != 0 {
        crate::determinism::attention::network_groups::launched(traffic);
    }
    if pick_rows_ticks() != 0 && !traffic.is_null() {
        let two = i32::from(object_two(traffic, object::R12_TRAFFIC));
        let after = active_byte(traffic);
        let pending = traffic.offset(traffic_object::proposed::BUILD_PENDING).load_plain::<u8>();
        let counters = [u32::from(before), u32::from(after), u32::from(pending)];
        note(ACTIVATE_ROWS[which as usize], traffic, object::R12_TRAFFIC, two, Extra::Counters(counters));
        if before == 0 && active_byte(traffic) != 0 {
            build_dump(traffic);
        }
    }
}

/// The lane build's collection (call 17): X4's answer, deterministic RuntimeID sort, then a diagnostic row.
pub fn collect(traffic: Address, vector: Address) -> Address {
    stub_count(call::COLLECT);
    let answer = call_native_collect(traffic, vector);
    if policy() != 0 && !world_gone() && !vector.is_null() {
        sort_components(vector);
    }
    if pick_rows_ticks() != 0 && !traffic.is_null() && !vector.is_null() {
        let begin = vector.load_plain::<u64>();
        let end = vector.offset(VECTOR_END).load_plain::<u64>();
        let count = if end >= begin { (end - begin) / VECTOR_ELEMENT } else { 0 };
        let word = thread_word();
        let two = i32::from(object_two(traffic, object::R12_TRAFFIC));
        let counters = [count as u32, word as u32, (word >> 32) as u32];
        note(COLLECT_ROW, traffic, object::R12_TRAFFIC, two, Extra::Counters(counters));
    }
    answer
}
