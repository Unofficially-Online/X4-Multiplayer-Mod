//! FLIGHT's and AGENT's reads (session/join/join_world/flight_1.h): an X4 vector's bounds, a linear flight model's
//! carried state ranges, an Agent's AGENT fields, and the AGENT order. Every X4 read goes through the join's reader;
//! what C reads into a caller's buffer or record is read there in place, so a failed read leaves it as C's.
use x4::Address;
use x4::c::*;

use super::c_api;
use super::health_read::read_in_place;
use super::records::{AGENT_FLAG_COUNT, AGENT_MADE, AGENT_VALUES, AgentRecord, FLIGHT_STATE};

/// An Agent's waypoints {begin, end} of WAYPOINT-byte entries (C's JOIN_AGENT_WAYPOINTS).
pub const AGENT_WAYPOINTS: usize = 0x6a8;
/// An Agent's waypoints not applied yet {begin, end} (C's JOIN_AGENT_PENDING).
pub const AGENT_PENDING: usize = 0x6c0;
/// A waypoint's bytes (C's JOIN_AGENT_WAYPOINT).
pub const AGENT_WAYPOINT: usize = 0x90;
/// The group the Agent leads: its member vector {begin, end} at +0x48 (C's JOIN_AGENT_GROUP).
pub const AGENT_GROUP: usize = 0xf18;
/// The formation the Agent follows (C's JOIN_AGENT_FORMATION).
pub const AGENT_FORMATION: usize = 0xf20;
/// The Agent's updates since it waits for a transition (C's JOIN_AGENT_WAITED).
pub const AGENT_WAITED: usize = x4::data::agent::proposed::TRANSITION_UPDATES;
/// A group's member vector.
const GROUP_MEMBERS: usize = 0x48;
/// Padding inside the carried ranges holds each process's own bytes: carried as 0 ({model offset, bytes}).
const FLIGHT_PADDING: [(usize, usize); 2] = [(0xac, 4), (0x133, 1)];
/// The fourth number of the place and of each row of the rotation the leg begins with (C's join_flight_fourths): a zero,
/// with a sign that is each process's own. The sum of a sector was another one for it alone (MEASURED, s84-pairs and
/// m85-late: 82c78, 1350a, 83bdf). So it is carried without that sign; any other number there goes as it is.
const FLIGHT_FOURTHS: [usize; 4] = [0x2c, 0x3c, 0x4c, 0x5c];
/// A zero with a minus.
const MINUS_ZERO: [u8; 4] = (-0.0f32).to_le_bytes();
/// The longest vector AGENT counts.
const AGENT_VECTOR_MAX: u64 = 0xffff;

// A NULL begin sets both counts 0 even when end or capacity is not NULL, as C's; `v` keeps a failed read's bytes.
/// A vector {begin, end, capacity} of `element`-byte elements read into `v` in place (C's join_flight_vector):
/// its length into `n` and its room into `room`. False malformed or unreadable.
pub fn flight_vector(at: Address, element: usize, v: &mut [usize], n: &mut u64, room: &mut u64) -> bool {
    if !c_api::reader().read_into(at, slice_mut(v.as_mut_ptr().cast::<u8>(), 24)) {
        return false;
    }
    let (begin, end, capacity) = (v[0], v[1], v[2]);
    if begin == 0 {
        *n = 0;
        *room = 0;
        return end == 0 && capacity == 0;
    }
    if end < begin || capacity < end || (end - begin) % element != 0 || (capacity - begin) % element != 0 {
        return false;
    }
    *n = ((end - begin) / element) as u64;
    *room = ((capacity - begin) / element) as u64;
    true
}

/// A linear flight model's carried ranges, back to back, into `state` in place with the padding inside them 0
/// (C's join_flight_state_read). False unreadable (`state` partly written, as C's).
pub fn flight_state_read(model: Address, state: &mut [u8]) -> bool {
    let reader = c_api::reader();
    let mut at = 0;
    for (lo, len) in c_api::flight_ranges() {
        if !reader.read_into(model.offset(lo), &mut state[at..at + len]) {
            return false;
        }
        for (pad, pad_len) in FLIGHT_PADDING {
            for b in (pad..pad + pad_len).filter(|b| (lo..lo + len).contains(b)) {
                state[at + b - lo] = 0;
            }
        }
        for own in FLIGHT_FOURTHS.into_iter().filter(|&own| own >= lo && own + 4 <= lo + len) {
            let fourth = &mut state[at + own - lo..at + own - lo + 4];
            if *fourth == MINUS_ZERO {
                fourth.fill(0);
            }
        }
        at += len;
    }
    debug_assert!(at == FLIGHT_STATE);
    true
}

/// A vector {begin, end} of `element`-byte entries: its length when readable, in shape and at most 0xffff (C's
/// join_vector_length).
fn short_vector(at: Address, element: usize) -> Option<u16> {
    let [begin, end] = c_api::reader().read::<[usize; 2]>(at)?;
    if end < begin || (end - begin) % element != 0 {
        return None;
    }
    let n = ((end - begin) / element) as u64;
    (n <= AGENT_VECTOR_MAX).then_some(n as u16)
}

/// An Agent's AGENT fields into `r`, its portable key kept (C's join_agent_read). False unreadable or a vector out
/// of shape (`r` then as far as C would have written it).
pub fn agent_read(agent: Address, r: &mut AgentRecord) -> bool {
    let reader = c_api::reader();
    *r = AgentRecord { portable: r.portable, ..AgentRecord::ZERO };
    for i in 0..AGENT_VALUES {
        if !read_in_place(reader, agent.offset(c_api::agent_value_at(i)), &mut r.value[i]) {
            return false;
        }
    }
    for i in 0..AGENT_FLAG_COUNT {
        if !read_in_place(reader, agent.offset(c_api::agent_flag_at(i)), &mut r.flag[i]) {
            return false;
        }
    }
    if !read_in_place(reader, agent.offset(AGENT_WAITED), &mut r.waited) {
        return false;
    }
    for i in 0..AGENT_MADE {
        if !read_in_place(reader, agent.offset(c_api::agent_made_at(i)), &mut r.made[i]) {
            return false;
        }
    }
    if r.flag[AGENT_FLAG_COUNT - 1] == 0 {
        r.waited = 0; // the rest of a wait that is over: X4 begins at 0 when it sets the flag +0xf7a
    }
    let Some(waypoints) = short_vector(agent.offset(AGENT_WAYPOINTS), AGENT_WAYPOINT) else {
        return false;
    };
    r.waypoints = waypoints;
    let Some(pending) = short_vector(agent.offset(AGENT_PENDING), AGENT_WAYPOINT) else {
        return false;
    };
    r.pending = pending;
    let group = reader.read::<Address>(agent.offset(AGENT_GROUP));
    let formation = group.and_then(|_| reader.read::<Address>(agent.offset(AGENT_FORMATION)));
    let (Some(group), Some(formation)) = (group, formation) else {
        return false;
    };
    if !group.is_null() {
        let Some(members) = short_vector(group.offset(GROUP_MEMBERS), 8) else {
            return false;
        };
        r.members = members;
    }
    r.formation = u16::from(!formation.is_null());
    true
}

/// AGENT records' order: by portable key (C's join_agent_cmp).
pub fn agent_order(a: &AgentRecord, b: &AgentRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}
