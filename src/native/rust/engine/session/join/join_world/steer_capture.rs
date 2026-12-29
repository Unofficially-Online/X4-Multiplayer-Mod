//! STEER's, STEERPT's and UNDK's saver and writes (session/join/join_world/steering.h): a steering model's carried
//! ranges, IDs, behaviours by class and path points; the undock behaviour's record and its write back into the
//! joiner's behaviour; the carried bytes' places and the orders. Every X4 read goes through the join's reader, every
//! write through the joiner's join_poke (kept C). The tables join_steer_ranges / join_steer_classes, the points'
//! scratch join_steer_points and the UNDK capacity join_undk_capn stay C, reached by import.
use x4::Address;
use x4::c::*;
use x4::image::{self, IMAGE_SPAN};

use super::c_api::{self, Tables};
use super::flight_read::{self, AGENT_WAYPOINT};
use super::records::*;
use super::route_capture::{self, Entry, ROUTE_SUBSIZE};
use super::shapes_flight::STEER_VTABLE;
use super::steers_carry::{STEER_LIST, place, steer_class_of, steer_ranges};
use super::x4_needs::{DOCKP_BYTES, DOCKP_VTABLE};

/// The model's Agent (C's JOIN_FLIGHT_OWNER).
pub const FLIGHT_OWNER: usize = 0x10;
/// The target's runtime ID, SetState's third argument (C's JOIN_STEER_IDS_AT0).
pub const STEER_IDS_AT0: usize = 0x60;
/// The runtime ID of the target's ancestor of class 0x49 (C's JOIN_STEER_IDS_AT1).
pub const STEER_IDS_AT1: usize = 0x80;
/// The active behaviour, then the default one (C's JOIN_STEER_BEHAVIOURS).
pub const STEER_BEHAVIOURS: usize = 0x70;
/// The avoidance cache {begin, end, capacity} of contacts (C's JOIN_STEER_CONTACTS).
pub const STEER_CONTACTS: usize = 0x90;
/// A contact's bytes (C's JOIN_STEER_CONTACT).
pub const STEER_CONTACT: usize = 0x80;
/// The path {begin, end, capacity} of FlightPoints (C's JOIN_STEER_PATH).
pub const STEER_PATH: usize = 0x360;
/// The pending async path job, 0 none (C's JOIN_STEER_JOB_AT).
pub const STEER_JOB_AT: usize = 0x388;
/// The wander's two angles, one pair in the whole session: carried (C's JOIN_STEER_LOCAL).
pub const STEER_LOCAL: u32 = 0x33c;
/// Their bytes (C's JOIN_STEER_LOCAL_LEN).
pub const STEER_LOCAL_LEN: usize = 8;
/// STEER: a pending path job, counted (C's JOIN_STEER_JOB).
pub const STEER_JOB: u32 = 32;
/// The UndockPathBehaviour's vtable (C's JOIN_UNDK_VTABLE).
pub const UNDK_VTABLE: u32 = x4::data::undock_path_behaviour::global::VTABLE.rva;
/// Where an UNDK record's bytes start in the behaviour (C's JOIN_UNDK_FROM).
pub const UNDK_FROM: usize = 0x10;
/// HalfLoopBehaviour's vtable (C's JOIN_STEER_HALF_LOOP).
const HALF_LOOP: u32 = x4::data::half_loop_behaviour::global::VTABLE.rva;
/// FullLoopBehaviour's vtable (C's JOIN_STEER_FULL_LOOP).
const FULL_LOOP: u32 = x4::data::full_loop_behaviour::global::VTABLE.rva;
/// CrazyIvanBehaviour's vtable (C's JOIN_STEER_CRAZY_IVAN).
const CRAZY_IVAN: u32 = x4::data::crazy_ivan_behaviour::global::VTABLE.rva;
/// ObserveBehaviour's vtable (C's JOIN_STEER_OBSERVE).
const OBSERVE: u32 = x4::data::observe_behaviour::global::VTABLE.rva;
/// What its constructor writes at +0x30 (C's JOIN_STEER_OBSERVE_FRESH).
const OBSERVE_FRESH: u32 = 0x5015_02f9;
/// PlayerAutoPilotBehaviour2's vtable (C's JOIN_STEER_AUTOPILOT).
pub const AUTOPILOT: u32 = x4::data::player_auto_pilot_behaviour2::global::VTABLE.rva;
/// The runtime ID its box and place belong to (C's JOIN_STEER_AUTOPILOT_TARGET).
pub const AUTOPILOT_TARGET: u32 = 0x90;
/// A behaviour's model.
const BEHAVIOUR_MODEL: usize = 8;
/// UNDK: embedded slot k rides raw (C's JOIN_UNDK_RAW << k).
pub const UNDK_RAW: u32 = 2;
/// UNDK: embedded slot k is a heap pointer the joiner keeps (C's JOIN_UNDK_HEAP << k).
pub const UNDK_HEAP: u32 = 8;
/// UNDK records with this flag carry the shorter docking path state.
pub const UNDK_DOCK: u32 = 0x20;
/// Maximum number of uncarried steering classes reported per admission.
pub const OTHER_CLASSES: u32 = 12;
/// The embedded objects' vtable slots in the behaviour (C's join_undk_vt_at).
const UNDK_VT_AT: [usize; 2] = [0x38, 0x98];
/// Where the heap lies: an aligned value in [4 GB, 0x7fffffffffff).
const HEAP: core::ops::Range<usize> = 0x1_0000_0000..0x7fff_ffff_ffff;

impl SteerRecord {
    /// All zero (C's memset).
    pub const ZERO: SteerRecord = SteerRecord {
        portable: 0,
        flags: 0,
        kind: 0,
        refs: [0; 2],
        behaviour: [0; 2],
        points: 0,
        contacts: 0,
        reserved: 0,
        model: [0; STEER_MODEL],
        state: [[0; STEER_STATE]; 2],
    };
}

impl UndkRecord {
    /// All zero (C's memset).
    pub const ZERO: UndkRecord =
        UndkRecord { portable: 0, reference: 0, flags: 0, reserved: 0, state: [0; UNDK_BYTES] };
}

/// The u64 at `at` of a byte buffer.
fn word(bytes: &[u8], at: usize) -> u64 {
    u64::from_ne_bytes(bytes[at..at + 8].try_into().expect("8 bytes"))
}

/// A range's carried pieces {offset in the object, bytes}: the range whole, or 12 of each 16 bytes of a vector one.
fn pieces(r: &SteerRange) -> impl Iterator<Item = (usize, usize)> {
    let (at, len) = (usize::from(r.at), usize::from(r.len));
    let vectors = r.vectors != 0;
    let n = if vectors { len / 16 } else { 1 };
    (0..n).map(move |v| if vectors { (at + 16 * v, 12) } else { (at, len) })
}

/// The carried bytes of `at` (a model or a behaviour) into `out`, in range order (C's join_steer_read). False
/// unreadable (`out` partly written, as C's).
pub fn steer_read(at: Address, ranges: &[SteerRange], out: &mut [u8]) -> bool {
    let reader = c_api::reader();
    let mut o = 0;
    for (from, len) in ranges.iter().flat_map(pieces) {
        if !reader.read_into(at.offset(from), &mut out[o..o + len]) {
            return false;
        }
        o += len;
    }
    true
}

/// A behaviour's carried bytes, the same on every PC (C's join_steer_state). A loop's two angles, an observer's
/// first vector and a CrazyIvan's point hold the memory's old bytes until a step sets them: zeros till then. The
/// autopilot's runtime ID is this process's: 1 when it is its model's target, else 0 (X4 then looks it up again).
fn steer_state(at: Address, class: &SteerClass, out: &mut [u8]) -> bool {
    let ranges = &class.r[..class.n as usize];
    if !steer_read(at, ranges, out) {
        return false;
    }
    let found = |offset| usize::try_from(place(ranges, offset)).expect("a carried field");
    let fresh = |out: &[u8], offset, value: u32| out[found(offset)..][..4] == value.to_ne_bytes();
    match class.vtable {
        HALF_LOOP | FULL_LOOP if fresh(out, 0x18, 0) => out[found(0x1c)..][..8].fill(0),
        CRAZY_IVAN if fresh(out, 0x18, 0) => out[found(0x40)..][..12].fill(0),
        OBSERVE if fresh(out, 0x30, OBSERVE_FRESH) => out[found(0x20)..][..12].fill(0),
        AUTOPILOT => {
            let own = found(AUTOPILOT_TARGET);
            let id = word(out, own);
            let reader = c_api::reader();
            let model = || reader.read::<Address>(at.offset(BEHAVIOUR_MODEL)).filter(|m| !m.is_null());
            let target = if id == 0 {
                Some(0)
            } else {
                model().and_then(|m| reader.read::<u64>(m.offset(STEER_IDS_AT0)))
            };
            let Some(target) = target else {
                return false;
            };
            out[own..own + 8].copy_from_slice(&u64::from(id != 0 && id == target).to_ne_bytes());
        }
        _ => {}
    }
    true
}

/// The carried bytes `input` back into `at` (the joiner's) by join_poke (C's join_steer_write): nonzero when one
/// differed (the pokes' answers or-ed, as C's).
pub fn steer_write(at: Address, ranges: &[SteerRange], input: &[u8]) -> c_int {
    let mut o = 0;
    let mut changed = 0;
    for (from, len) in ranges.iter().flat_map(pieces) {
        changed |= c_api::poke(at.offset(from), &input[o..o + len]);
        o += len;
    }
    changed
}

/// A model byte's place among the carried bytes; -1 not carried (C's join_steer_packed_at).
pub fn steer_packed_at(at: u32) -> i32 {
    place(steer_ranges(), at)
}

/// STEER records' order: by portable key (C's join_steer_cmp).
pub fn steer_order(a: &SteerRecord, b: &SteerRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// UNDK records' order: by portable key (C's join_undk_cmp).
pub fn undk_order(a: &UndkRecord, b: &UndkRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// Only the undocking subclass has the extra eight bytes at the end of the record.
fn path_bytes(flags: u32) -> usize {
    if flags & UNDK_DOCK != 0 { DOCKP_BYTES } else { UNDK_BYTES }
}

/// Count distinct uncarried classes in admission order. The two path classes have their own counters.
pub fn note_class(vtable: u32) {
    if matches!(vtable, 0 | UNDK_VTABLE | DOCKP_VTABLE) {
        return;
    }
    for i in 0..OTHER_CLASSES {
        let key = c_api::steer_class_key_c(i);
        if key == vtable {
            c_api::steer_class_inc_c(i);
            return;
        }
        if key == 0 {
            c_api::steer_class_start_c(i, vtable);
            return;
        }
    }
}

/// Pointer flags never change the length of a docking or undocking write.
#[test]
fn path_state_stops_at_the_end_of_each_behaviour() {
    for flags in 0..UNDK_DOCK {
        assert_eq!(path_bytes(flags), UNDK_BYTES);
        assert_eq!(path_bytes(flags | UNDK_DOCK), DOCKP_BYTES);
        assert_eq!(path_bytes(flags) - path_bytes(flags | UNDK_DOCK), 8);
    }
}

/// UNDK's saver (C's join_undk_push): ID portable, embedded image pointers as RVAs, heap pointers left, the rest
/// raw. True also when unreadable (nothing pushed, as C's); false when the table cannot grow.
pub fn undk_push(t: Tables, behaviour: Address, portable: u64, dock: bool) -> bool {
    let flags = if dock { UNDK_DOCK } else { 0 };
    let mut r = UndkRecord { portable, flags, ..UndkRecord::ZERO };
    let state = &mut r.state[..path_bytes(flags)];
    if !c_api::reader().read_into(behaviour.offset(UNDK_FROM), state) {
        return true;
    }
    let id = word(&r.state, 8);
    r.state[8..16].fill(0);
    if id != 0 {
        let mut unmapped = 0;
        r.reference = route_capture::route_portable(id, &mut unmapped, 0);
        if r.reference == 0 {
            r.flags |= 1;
        }
    }
    for (k, slot) in UNDK_VT_AT.iter().map(|at| at - UNDK_FROM).enumerate() {
        let v = word(&r.state, slot) as usize;
        let rva = image::rva900_of(Address::new(v));
        let keep = if v >= image::base() as usize && rva < IMAGE_SPAN as usize {
            rva as u64
        } else if HEAP.contains(&v) && v & 7 == 0 {
            r.flags |= UNDK_HEAP << k;
            0
        } else {
            r.flags |= UNDK_RAW << k;
            v as u64
        };
        r.state[slot..slot + 8].copy_from_slice(&keep.to_ne_bytes());
    }
    t.push_undk(&r)
}

/// One UNDK record into the joiner's behaviour of the class (C's join_undk_write): 1 written, 0 equal, -1 its ID
/// unmapped or a kept slot unreadable (left).
pub fn undk_write(behaviour: Address, r: &UndkRecord, mine: Tables) -> c_int {
    let mut want = r.state;
    if (r.flags & 1) != 0 {
        return -1;
    }
    let runtime = if r.reference != 0 { c_api::runtime_of(mine, r.reference) } else { 0 };
    if r.reference != 0 && runtime == 0 {
        return -1;
    }
    want[8..16].copy_from_slice(&runtime.to_ne_bytes());
    for (k, at) in UNDK_VT_AT.into_iter().enumerate() {
        let slot = at - UNDK_FROM;
        let rva = word(&want, slot);
        if (r.flags & (UNDK_RAW << k)) != 0 {
            continue;
        }
        let v = if (r.flags & (UNDK_HEAP << k)) != 0 {
            let Some(own) = c_api::reader().read::<usize>(behaviour.offset(at)) else {
                return -1;
            };
            own
        } else if rva != 0 {
            c_api::image_at(rva)
        } else {
            0
        };
        want[slot..slot + 8].copy_from_slice(&(v as u64).to_ne_bytes());
    }
    c_api::poke(behaviour.offset(UNDK_FROM), &want[..path_bytes(r.flags)])
}

/// The saver: a steering model's STEER record and its path's STEERPT points (C's join_capture_steer). False with
/// the refusal note.
pub fn capture_steer(
    t: Tables,
    agent: Address,
    model: Address,
    portable: u64,
    scap: &mut u32,
    pcap: &mut u32,
) -> bool {
    let reader = c_api::reader();
    let mut r = SteerRecord { portable, kind: STEER_VTABLE, ..SteerRecord::ZERO };
    let owner = reader.read::<usize>(model.offset(FLIGHT_OWNER));
    if owner != Some(agent.value()) || !steer_read(model, steer_ranges(), &mut r.model) {
        return c_api::note_steer(portable, c"model");
    }
    for (slot, at) in [STEER_IDS_AT0, STEER_IDS_AT1].into_iter().enumerate() {
        let Some(id) = reader.read::<u64>(model.offset(at)) else {
            return c_api::note_steer(portable, c"ids");
        };
        r.refs[slot] = route_capture::route_portable(id, &mut r.flags, slot as u32);
    }
    let mut v = [0usize; 3];
    let (mut n, mut room) = (0u64, 0u64);
    if !flight_read::flight_vector(model.offset(STEER_CONTACTS), STEER_CONTACT, &mut v, &mut n, &mut room) {
        return c_api::note_steer(portable, c"contacts");
    }
    r.contacts = n.min(0xffff) as u16;
    let Some(job) = reader.read::<usize>(model.offset(STEER_JOB_AT)) else {
        return c_api::note_steer(portable, c"job");
    };
    if job != 0 {
        r.flags |= STEER_JOB;
    }
    for b in 0..2 {
        let Some(behaviour) = reader.read::<Address>(model.offset(STEER_BEHAVIOURS + 8 * b)) else {
            return c_api::note_steer(portable, c"behaviour");
        };
        if behaviour.is_null() {
            continue;
        }
        let image_end = image::p(IMAGE_SPAN) as usize;
        let vtable = reader.read::<usize>(behaviour);
        let Some(vtable) = vtable.filter(|&vt| vt >= image::base() as usize && vt < image_end) else {
            return c_api::note_steer_slot(portable, c"behaviour_vtable", b as u32);
        };
        r.behaviour[b] = image::rva900_of(Address::new(vtable)) as u32;
        let dock = r.behaviour[b] == DOCKP_VTABLE && c_api::dockp_on.get() != 0;
        if b == 0 && (r.behaviour[b] == UNDK_VTABLE || dock) && !undk_push(t, behaviour, portable, dock) {
            return c_api::note_text(c"memory");
        }
        let Some(class) = steer_class_of(r.behaviour[b]) else {
            r.flags |= STEER_UNCARRIED0 << b;
            continue;
        };
        if !steer_state(behaviour, &class, &mut r.state[b]) {
            return c_api::note_steer_slot(portable, c"behaviour_state", b as u32);
        }
    }
    if !flight_read::flight_vector(model.offset(STEER_PATH), AGENT_WAYPOINT, &mut v, &mut n, &mut room) {
        return c_api::note_steer(portable, c"path");
    }
    r.points = n.min(0xffff) as u16;
    if n > u64::from(ROUTE_POINTS) {
        r.flags |= STEER_POINTS;
    }
    let points = c_api::steer_points();
    let mut np = 0;
    for k in 0..n {
        if (r.flags & STEER_POINTS) != 0 {
            break;
        }
        let (mut entry, mut sub, mut subp) = ([0u8; AGENT_WAYPOINT], [0u8; ROUTE_SUBSIZE], 0usize);
        let at = v[0].wrapping_add(k as usize * AGENT_WAYPOINT);
        match route_capture::route_entry(at, &mut entry, &mut sub, &mut subp) {
            Entry::Unreadable => return c_api::note_steer_point(portable, k),
            Entry::Other => r.flags |= STEER_POINTS,
            Entry::Point => {
                let sub = (subp != 0).then_some(&sub[..]);
                points[np] = route_capture::route_point(portable, STEER_LIST, k as u16, &entry, sub);
                np += 1;
            }
        }
    }
    if (r.flags & STEER_POINTS) != 0 {
        np = 0;
    }
    if !t.push_steer(scap, &r) {
        return c_api::note_text(c"memory");
    }
    for p in &points[..np] {
        if !t.push_steerpt(pcap, p) {
            return c_api::note_text(c"memory");
        }
    }
    true
}
