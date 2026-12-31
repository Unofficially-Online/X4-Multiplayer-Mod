//! The package's shape checks of the flight sections (C's join_path_shape, join_flight_shape, join_agent_shape,
//! join_route_shape, join_param_shape, join_dock_shape, join_steer_shape and join_splm_shape): pure checks of the
//! received records, each true when the section is exactly what a saver writes. Every comparison is C's, in C's
//! order; u32 arithmetic wraps where C's does.
use super::records::*;
use super::steers_carry::{STEER_LIST, steer_bytes, steer_class_of, steer_model_bytes};

/// The BezierSpline vtable's place inside a SPLINE segment (C's JOIN_FLIGHT_BEZIER_AT): 8 bytes, carried as 0.
pub const FLIGHT_BEZIER_AT: usize = 0x10;
/// The batches a PATH vector may hold (C's JOIN_PATH_BATCHES_MAX).
pub const PATH_BATCHES_MAX: u32 = 4096;
/// The members a PATH batch may hold (C's JOIN_PATH_LIST_MAX).
pub const PATH_LIST_MAX: u32 = 1_000_000;
/// The linear flight model's vtable (C's JOIN_FLIGHT_LINEAR).
pub const FLIGHT_LINEAR: u32 = x4::data::linear_flight_control_model::global::VTABLE.rva;
/// The steering flight model's vtable (C's JOIN_STEER_VTABLE).
pub const STEER_VTABLE: u32 = x4::data::steering_flight_control_model::global::VTABLE.rva;
/// The flight model of a ship in a highway's tube.
pub const HIGHWAY_VTABLE: u32 = x4::data::highway_flight_control_model::global::VTABLE.rva;
/// Its own words, the head of the record's state.
pub const HIGHWAY_WORDS: usize = x4::data::highway_flight_control_model::proposed::WORDS as usize;
/// The place of the ship it follows among them: a runtime ID in the model, a portable one in the record.
pub const HIGHWAY_LEADER: usize = {
    use x4::data::highway_flight_control_model::proposed::{LEADER, TARGET};
    LEADER - TARGET
};
/// The place of the one byte among them X4 never writes: each PC has there what lay in its memory before.
pub const HIGHWAY_UNWRITTEN: usize = {
    use x4::data::highway_flight_control_model::proposed::{TARGET, UNWRITTEN};
    UNWRITTEN - TARGET
};
/// The dock movement controller's vtable (C's DOCK_CONTROLLER_VTABLE).
pub const DOCK_VTABLE: u32 = x4::data::dock_movement_controller::global::VTABLE.rva;
/// The undock movement controller's vtable (C's UNDOCK_CONTROLLER_VTABLE).
pub const UNDOCK_VTABLE: u32 = x4::data::undock_movement_controller::global::VTABLE.rva;

/// True when every byte is 0 (C's memcmp with a zero block, join_steer_zero).
pub fn zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|&b| b == 0)
}

/// The record at `i`, or None past the table (C's `i >= n` test before the read).
fn at<T>(records: &[T], i: u32) -> Option<&T> {
    records.get(i as usize)
}

/// join_path_shape: the two vector records, each one's batches, each batch's members, then the new agents;
/// positions run on; a member has a portable ID exactly when its local flag is clear.
pub fn path(r: &[PathRecord]) -> bool {
    let mut i = 0u32;
    let mut batches = [0u32; 2];
    for (v, count) in (0u32..).zip(batches.iter_mut()) {
        let Some(m) = at(r, i) else { return false };
        if m.kind != PATH_KIND_MANAGER
            || m.vector != v
            || m.position != 0
            || m.portable != 0
            || m.flags != 0
            || m.batch > PATH_BATCHES_MAX
            || (if m.batch != 0 { m.value >= m.batch } else { m.value != 0 })
        {
            return false;
        }
        *count = m.batch;
        i += 1;
    }
    let first = i;
    for (v, &count) in (0u32..).zip(batches.iter()) {
        for b in 0..count {
            let Some(x) = at(r, i) else { return false };
            if x.kind != PATH_KIND_BATCH
                || x.vector != v
                || x.batch != b
                || x.portable != 0
                || x.flags > 255
                || x.value > PATH_LIST_MAX
                || (if x.value != 0 { x.position >= x.value } else { x.position != 0 })
            {
                return false;
            }
            i += 1;
        }
    }
    let mut batch_at = first;
    for (v, &count) in (0u32..).zip(batches.iter()) {
        for b in 0..count {
            for p in 0..r[batch_at as usize].value {
                let Some(x) = at(r, i) else { return false };
                if x.kind != PATH_KIND_MEMBER
                    || x.vector != v
                    || x.batch != b
                    || x.position != p
                    || x.value != 0
                    || (x.flags & !PATH_LOCAL) != 0
                    || (x.portable == 0) != ((x.flags & PATH_LOCAL) != 0)
                {
                    return false;
                }
                i += 1;
            }
            batch_at += 1;
        }
    }
    let rest = r.get(i as usize..).unwrap_or(&[]);
    rest.iter().zip(0u32..).all(|(x, p)| {
        x.kind == PATH_KIND_PENDING
            && x.vector == 0
            && x.batch == 0
            && x.position == p
            && x.value == 0
            && (x.flags & !PATH_LOCAL) == 0
            && (x.portable == 0) == ((x.flags & PATH_LOCAL) != 0)
    })
}

/// A SPLINE pair record's unused tail is 0: `pairs - k * FLIGHT_PAIRS_PER` pairs used, at most FLIGHT_PAIRS_PER.
fn pair_tail_zero(data: &[u8; FLIGHT_SEGMENT], pairs: u32, k: u32) -> bool {
    let used = pairs.wrapping_sub(k.wrapping_mul(FLIGHT_PAIRS_PER)).min(FLIGHT_PAIRS_PER);
    zero(&data[used as usize * 8..])
}

/// join_flight_shape: the records a FLIGHT section names in SPLINE, in order; false when they differ in any way.
pub fn flight(f: &[FlightRecord], sp: &[SplineRecord]) -> bool {
    let mut j = 0u32;
    for r in f {
        if r.portable == 0
            || r.kind == 0
            || r.reserved != 0
            || (r.flags & !7) != 0
            || r.segments > FLIGHT_SEGMENTS
            || r.pairs > FLIGHT_PAIRS
        {
            return false;
        }
        if (r.flags & FLIGHT_OTHER) != 0 {
            if r.flags != FLIGHT_OTHER || r.kind == FLIGHT_LINEAR || !zero(&r.state) {
                return false;
            }
        } else if r.kind == HIGHWAY_VTABLE {
            if r.flags != 0 || r.segments != 0 || r.pairs != 0 || !zero(&r.state[HIGHWAY_WORDS..]) {
                return false;
            }
        } else if r.kind != FLIGHT_LINEAR {
            return false;
        }
        if (r.flags & (FLIGHT_OTHER | FLIGHT_UNCARRIED)) != 0 && (r.segments != 0 || r.pairs != 0) {
            return false;
        }
        for k in 0..r.segments {
            let Some(s) = at(sp, j) else { return false };
            if s.portable != r.portable || s.part != 0 || s.index != k {
                return false;
            }
            if !zero(&s.data[FLIGHT_BEZIER_AT..FLIGHT_BEZIER_AT + 8]) {
                return false;
            }
            j += 1;
        }
        let mut k = 0u32;
        while k * FLIGHT_PAIRS_PER < r.pairs {
            let Some(s) = at(sp, j) else { return false };
            if s.portable != r.portable || s.part != 1 || s.index != k || !pair_tail_zero(&s.data, r.pairs, k)
            {
                return false;
            }
            k += 1;
            j += 1;
        }
    }
    j as usize == sp.len()
}

/// join_agent_shape: exactly one record per FLIGHT record, in its order; unused flag bytes 0, formation 0 or 1.
pub fn agent(f: &[FlightRecord], a: &[AgentRecord]) -> bool {
    a.len() == f.len()
        && a.iter()
            .zip(f)
            .all(|(x, r)| x.portable == r.portable && x.formation <= 1 && zero(&x.flag[AGENT_FLAG_COUNT..]))
}

/// join_route_count: a ROUTE head's count of list 0 or 1 (its data's first two u16s).
pub fn route_count(h: &RouteRecord, list: usize) -> u16 {
    u16::from_ne_bytes([h.data[2 * list], h.data[2 * list + 1]])
}

/// A ROUTE or STEERPT point record (C's tests shared by join_route_shape and join_steer_point_shape): the
/// list, the index, unused fields 0, a reference beside its unmapped bit refused, a sub-point only with SUB.
pub fn route_point(p: &RouteRecord, portable: u64, list: u16, index: u32) -> bool {
    if p.portable != portable
        || p.kind != ROUTE_POINT
        || p.list != list
        || u32::from(p.index) != index
        || p.reserved != 0
        || (p.flags & !(3 | ROUTE_SUB | ROUTE_CONN | ROUTE_SUB_CONN)) != 0
        || p.refs[2] != 0
        || p.refs[3] != 0
        || p.refs[4] != 0
        || p.data[0x48 + 0xf] != 0
        || (p.refs[0] != 0 && (p.flags & 1) != 0)
        || (p.refs[1] != 0 && (p.flags & 2) != 0)
    {
        return false;
    }
    (p.flags & ROUTE_SUB) != 0
        || (p.refs[1] == 0 && (p.flags & (2 | ROUTE_SUB_CONN)) == 0 && zero(&p.data[0x68..0x68 + 0x40]))
}

/// join_route_shape: one head per AGENT record, in its order, each followed by exactly its points (none for a
/// head flagged other); unused fields 0, a reference without a portable ID 0.
pub fn route(a: &[AgentRecord], r: &[RouteRecord]) -> bool {
    let mut j = 0u32;
    for agent in a {
        let Some(h) = at(r, j) else { return false };
        j += 1;
        let n = [route_count(h, 0), route_count(h, 1)];
        // Every head carries the forced reference, or none (native_gate_join_forced_ref).
        let forced = h.flags & ROUTE_FORCED;
        let allowed = ROUTE_UNMAPPED
            | ROUTE_OTHER
            | ROUTE_LINEAR
            | if forced != 0 { ROUTE_FORCED | ROUTE_FORCE_UNMAPPED } else { 0 };
        let first = r.first().map_or(0, |x| x.flags & ROUTE_FORCED);
        let forced_key = &h.data[ROUTE_FORCE_AT..ROUTE_FORCE_AT + 8];
        if h.portable != agent.portable
            || h.kind != ROUTE_HEAD
            || h.list != 0
            || h.index != 0
            || h.reserved != 0
            || forced != first
            || (h.flags & !allowed) != 0
            || ((h.flags & ROUTE_LINEAR) == 0 && (h.refs[0] != 0 || (h.flags & 1) != 0))
            || ((forced == 0 || (h.flags & ROUTE_FORCE_UNMAPPED) != 0) && !zero(forced_key))
            || n[0] != agent.waypoints
            || n[1] != agent.pending
            || h.data[10] != 0
            || h.data[11] != 0
            || !zero(&h.data[ROUTE_FORCE_AT + 8..])
        {
            return false;
        }
        if (0..ROUTE_REFS).any(|s| h.refs[s] != 0 && (h.flags >> s & 1) != 0) {
            return false;
        }
        if (h.flags & ROUTE_OTHER) != 0 {
            continue;
        }
        if u32::from(n[0]) > ROUTE_POINTS || u32::from(n[1]) > ROUTE_POINTS {
            return false;
        }
        for (list, &count) in (0u16..).zip(n.iter()) {
            for k in 0..u32::from(count) {
                let Some(p) = at(r, j) else { return false };
                j += 1;
                if !route_point(p, h.portable, list, k) {
                    return false;
                }
            }
        }
    }
    j as usize == r.len()
}

/// A PARAM slot block's ID (C's JOIN_PARAMB_ID).
const PARAMB_ID: usize = 0x150;
/// A PARAM slot block's pad word (C's JOIN_PARAMB_PAD).
const PARAMB_PAD: usize = 0x17c;

/// join_param_shape: exactly one record per AGENT record, in its order; reserved, unused flags and each block's
/// pad 0, an unmapped ID 0.
pub fn param(a: &[AgentRecord], p: &[ParamRecord]) -> bool {
    if p.len() != a.len() {
        return false;
    }
    p.iter().zip(a).all(|(x, agent)| {
        x.portable == agent.portable
            && x.reserved == 0
            && (x.flags & !7) == 0
            && x.slot.iter().zip(0u32..).all(|(block, role)| {
                let id = u64::from_ne_bytes(block[PARAMB_ID..PARAMB_ID + 8].try_into().expect("8 bytes"));
                zero(&block[PARAMB_PAD..PARAMB_PAD + 4]) && (id == 0 || (x.flags >> role & 1) == 0)
            })
    })
}

/// join_dock_shape: DOCK records of a dock or undock controller; unused fields 0 (an undock controller's
/// second option and vectors 8..13).
pub fn dock(d: &[DockRecord]) -> bool {
    d.iter().all(|r| {
        r.portable != 0
            && (r.kind == DOCK_VTABLE || r.kind == UNDOCK_VTABLE)
            && r.flags == 0
            && r.reserved == 0
            && r.option[0] <= 1
            && r.option[1] <= 1
            && (r.kind != UNDOCK_VTABLE || (r.option[1] == 0 && r.xyz[8 * 3..].iter().all(|&w| w == 0)))
    })
}

/// join_steer_shape: exactly one STEER record per FLIGHT record of a steering model, in its order; STEERPT
/// exactly the points each names (none when flagged).
pub fn steer(f: &[FlightRecord], s: &[SteerRecord], p: &[RouteRecord]) -> bool {
    // Unused bytes 0; a behaviour's state only as its class carries it; an ID beside its unmapped bit refused.
    let model = steer_model_bytes() as usize;
    let mut k = 0u32;
    let mut j = 0u32;
    for flight in f.iter().filter(|x| x.kind == STEER_VTABLE) {
        let Some(r) = at(s, k) else { return false };
        k += 1;
        if r.portable != flight.portable
            || r.kind != STEER_VTABLE
            || r.reserved != 0
            || (r.flags & !63) != 0
            || !zero(r.model.get(model..).unwrap_or(&[]))
        {
            return false;
        }
        if (0..2).any(|slot| r.refs[slot] != 0 && (r.flags >> slot & 1) != 0) {
            return false;
        }
        for b in 0..2 {
            let behaviour = r.behaviour[b];
            let class = if behaviour != 0 { steer_class_of(behaviour) } else { None };
            let uncarried = (r.flags & (STEER_UNCARRIED0 << b)) != 0;
            if behaviour == 0 && uncarried {
                return false;
            }
            if behaviour != 0 && class.is_none() != uncarried {
                return false;
            }
            let used = class.map_or(0, |c| steer_bytes(&c.r[..c.n as usize])) as usize;
            if !zero(r.state[b].get(used..).unwrap_or(&[])) {
                return false;
            }
        }
        if (r.flags & STEER_POINTS) != 0 {
            continue;
        }
        if u32::from(r.points) > ROUTE_POINTS {
            return false;
        }
        for q in 0..u32::from(r.points) {
            let Some(point) = at(p, j) else { return false };
            if !route_point(point, r.portable, STEER_LIST, q) {
                return false;
            }
            j += 1;
        }
    }
    k as usize == s.len() && j as usize == p.len()
}

/// join_splm_shape: SPLM by portable ID with known flags, SPLME exactly each model's two deques' entries, SPLMSEG
/// exactly each spline's segments and pair records in (part, index) order.
pub fn splm(m: &[SplmRecord], e: &[SplmeRecord], g: &[SplineRecord]) -> bool {
    // Nothing under an uncarried record. SPLMSEG: segments as part list * 2, ceil(pairs / 20) pair records as part
    // list * 2 + 1; the BezierSpline vtable 0 in each segment, a pair record's unused tail 0.
    let mut ei = 0u32;
    let mut gi = 0u32;
    for (i, r) in m.iter().enumerate() {
        if r.portable == 0
            || (i > 0 && r.portable <= m[i - 1].portable)
            || (r.flags & !3) != 0
            || r.reserved[0] != 0
            || r.reserved[1] != 0
            || ((r.flags & SPLM_REQUESTS) == 0) != (r.requests == 0)
            || r.entries[0] > SPLM_ENTRIES
            || r.entries[1] > SPLM_ENTRIES
        {
            return false;
        }
        if (r.flags & SPLM_UNCARRIED) != 0
            && (r.entries != [0; 2] || r.segments != [0; 2] || r.pairs != [0; 2])
        {
            return false;
        }
        // Per spline list (the two embedded splines, then the two deques' entries): segments and pairs.
        let mut seg = [[0u32; SPLM_ENTRIES as usize + 1]; 4];
        let mut pair = [[0u32; SPLM_ENTRIES as usize + 1]; 4];
        let mut count = [1u32, 1, 0, 0];
        for l in 0..2 {
            seg[l][0] = r.segments[l];
            pair[l][0] = r.pairs[l];
        }
        for l in 0..2 {
            count[2 + l] = r.entries[l];
            for k in 0..r.entries[l] {
                let Some(x) = at(e, ei) else { return false };
                if x.portable != r.portable
                    || x.list as usize != l
                    || x.index != k
                    || (x.flags & !1) != 0
                    || x.reserved != 0
                    || ((x.flags & SPLME_SPLINE) == 0 && (x.segments != 0 || x.pairs != 0))
                    || x.segments > FLIGHT_SEGMENTS
                    || x.pairs > FLIGHT_PAIRS
                    || !zero(&x.entry[..8])
                {
                    return false;
                }
                seg[2 + l][k as usize] = x.segments;
                pair[2 + l][k as usize] = x.pairs;
                ei += 1;
            }
        }
        for (l, &n) in (0u32..).zip(count.iter()) {
            for kind in 0..2u32 {
                for el in 0..n {
                    let pairs = pair[l as usize][el as usize];
                    let want = if kind != 0 {
                        pairs.wrapping_add(FLIGHT_PAIRS_PER - 1) / FLIGHT_PAIRS_PER
                    } else {
                        seg[l as usize][el as usize]
                    };
                    for k in 0..want {
                        let Some(x) = at(g, gi) else { return false };
                        if x.portable != r.portable || x.part != l * 2 + kind || x.index != (el << 16 | k) {
                            return false;
                        }
                        let clean = if kind == 0 {
                            zero(&x.data[FLIGHT_BEZIER_AT..FLIGHT_BEZIER_AT + 8])
                        } else {
                            pair_tail_zero(&x.data, pairs, k)
                        };
                        if !clean {
                            return false;
                        }
                        gi += 1;
                    }
                }
            }
        }
    }
    ei as usize == e.len() && gi as usize == g.len()
}
