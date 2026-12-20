//! The capture's list of events (C: pilot_stock/record_event.h): each id this client's dispatch records goes
//! into the tick being captured, in dispatch order; a tick with more than EVENTS_MAX events stops the session
//! ("stock_overflow"). The tick being captured (pstk_build) and the counters are still C's state.
use core::ffi::c_uint;

use super::c_api;
use super::c_api::{
    build_count, build_count_set, build_event_id_set, build_event_kind_set, build_event_value_set,
    count_overflow, count_recorded, fail_overflow, max_events, max_events_set,
};
use super::types::{EVENTS_MAX, KIND_ACTION, KIND_RANGE, KIND_SPACE};

/// Whether `id` is an absolute analog axis safe to coalesce in place (flight `1..=6`, on-foot `0xd..=0x10`).
fn is_coalescable_analog_axis(id: u32) -> bool {
    (1..=6).contains(&id) || (0xd..=0x10).contains(&id)
}

/// Scan backwards for an existing event on the same analog axis, stopping at any SPACE or ACTION barrier.
fn analog_axis_event(events: impl Iterator<Item = (u32, u8, u32)>, id: u32) -> Option<u32> {
    for (index, kind, which) in events {
        if kind == KIND_SPACE || kind == KIND_ACTION {
            break;
        }
        if kind == KIND_RANGE && which == id {
            return Some(index);
        }
    }
    None
}

/// Adds the event (kind, id, value) to the tick being captured; false when the tick is full, which fails the
/// session closed (C: pstk_record_event). Coalesces repeated absolute analog axis ranges in place.
pub fn record_event(kind: c_uint, id: c_uint, value: u32) -> bool {
    let count = build_count();
    if kind == u32::from(KIND_RANGE) && is_coalescable_analog_axis(id) {
        let events = (0..count).rev().map(|i| {
            let k = c_api::build_event_kind(i);
            (i, k, u32::from(c_api::build_event_id(i)))
        });
        if let Some(index) = analog_axis_event(events, id) {
            build_event_value_set(index, value);
            count_recorded();
            return true;
        }
    }
    if count as usize >= EVENTS_MAX {
        count_overflow();
        fail_overflow();
        return false;
    }
    build_count_set(count + 1);
    build_event_kind_set(count, kind as u8); // C's (unsigned char) cast
    build_event_id_set(count, id as u16); // C's (uint16_t) cast
    build_event_value_set(count, value);
    let events = i64::from(count + 1);
    if events > max_events() {
        max_events_set(events);
    }
    count_recorded();
    true
}

/// Scan the current record backwards, stopping at the most recent first-person context edge.
fn look_event(events: impl Iterator<Item = (u32, u8, u32)>, id: u32) -> Option<u32> {
    for (index, kind, which) in events {
        if kind == KIND_SPACE && which == c_api::FOOT_CONTEXT {
            break;
        }
        if kind == KIND_RANGE && which == id {
            return Some(index);
        }
    }
    None
}

/// Add in single precision. On overflow leave the old event alone and append the new value.
pub fn merge_look(id: u32, value: f32) -> i32 {
    let events = (0..build_count()).rev().map(|i| {
        let kind = c_api::build_event_kind(i);
        (i, kind, u32::from(c_api::build_event_id(i)))
    });
    let Some(index) = look_event(events, id) else { return 0 };
    let sum = f32::from_bits(c_api::build_event_value(index)) + value;
    if !sum.is_finite() {
        return -1;
    }
    build_event_value_set(index, sum.to_bits());
    1
}

#[cfg(test)]
mod look_tests {
    use super::{
        KIND_ACTION, KIND_RANGE, KIND_SPACE, analog_axis_event, c_api, is_coalescable_analog_axis, look_event,
    };

    /// An intervening pitch event preserves yaw. A first-person edge resets both.
    #[test]
    fn merging_ends_at_a_context_change() {
        let yaw = (0, KIND_RANGE, 7);
        let pitch = (1, KIND_RANGE, 8);
        let reset = (2, KIND_SPACE, c_api::FOOT_CONTEXT);
        assert_eq!(look_event([pitch, yaw].into_iter(), 7), Some(0));
        assert_eq!(look_event([reset, pitch, yaw].into_iter(), 8), None);
        assert_eq!(look_event([pitch, reset, yaw].into_iter(), 8), Some(1));
    }

    /// Absolute flight/on-foot analog axes coalesce across ranges but stop at SPACE/ACTION barriers; wheel/look never do.
    #[test]
    fn analog_axis_coalescing_respects_barriers_and_exclusions() {
        for id in [1, 2, 3, 4, 5, 6, 0xd, 0xe, 0xf, 0x10] {
            assert!(is_coalescable_analog_axis(id));
        }
        for id in [0, 7, 8, 9, 0xa, 0xb, 0xc, 0x11, 0x15] {
            assert!(!is_coalescable_analog_axis(id));
        }
        let yaw = (0, KIND_RANGE, 1);
        let pitch = (1, KIND_RANGE, 2);
        let action = (2, KIND_ACTION, 0x7b);
        let space = (3, KIND_SPACE, 8);
        assert_eq!(analog_axis_event([pitch, yaw].into_iter(), 1), Some(0));
        assert_eq!(analog_axis_event([action, pitch, yaw].into_iter(), 1), None);
        assert_eq!(analog_axis_event([space, pitch, yaw].into_iter(), 2), None);
    }
}
