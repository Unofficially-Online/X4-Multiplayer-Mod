//! Flight models, their Agents and the drift controllers restored before physics bodies.
//! Spline models discard an unreadable route as a unit. Linear models distinguish a read failure
//! from a leg whose data cannot be carried.

use x4::Address;
use x4::data::highway_flight_control_model::proposed as highway_model;
use x4::data::{composite_spline, linear_deceleration_controller, navigation_agent};
use x4::data::{navigation_controller, pathing_state};
use x4::image;

use super::super::agent_state::{
    self, AGCB_AT, AGENT_MODEL, ARES_AT, CONTROLLER, PSLOT_VTABLE, SPLINE_VTABLE,
};
use super::super::health_read::NAV_VTABLE;
use super::super::nav_capture::NAVT_FROM;
use super::super::records::*;
use super::super::shapes_flight::{
    FLIGHT_BEZIER_AT, FLIGHT_LINEAR, HIGHWAY_LEADER, HIGHWAY_UNWRITTEN, HIGHWAY_VTABLE, HIGHWAY_WORDS,
    STEER_VTABLE,
};
use super::super::solver_capture::BULLET_LINEAR;
use super::super::x4_needs::*;
use super::super::{flight_read, route_capture, solver_capture, steer_capture};
use super::records::{BupdRecord, LDC_ACCEL, LDC_SLOWING, LDC_STATE, LDC_STEADY, LdcRecord};
use super::{Tables, add, c_api, object_at, resolve, source};

/// A pilot slot with an Agent but no flight control model.
pub const FLIGHT_NOMODEL: u32 = 1;
/// The linear model's SetState argument was nonzero.
pub const FLIGHT_WORD: u32 = 2;
/// A saved pending transition refers to a portable component.
pub const NAV_SAVED: u8 = 1;

/// The two route lists sort by model, list and position.
pub fn entry_order(a: &SplmeRecord, b: &SplmeRecord) -> i32 {
    (a.portable, a.list, a.index).cmp(&(b.portable, b.list, b.index)) as i32
}

/// One spline model per controller.
pub fn model_order(a: &SplmRecord, b: &SplmRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// Linear and route splines share the same record and ordering.
pub fn spline_order(a: &SplineRecord, b: &SplineRecord) -> i32 {
    (a.portable, a.part, a.index).cmp(&(b.portable, b.part, b.index)) as i32
}

/// Flight records sort by their controller's portable key.
pub fn flight_order(a: &FlightRecord, b: &FlightRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// An empty deque ignores its other words. Otherwise publish each block as soon as it is read.
pub fn deque(at: Address, cap: u32, mut save: impl FnMut(usize, usize)) -> Option<u32> {
    let [_, map, size, first, count] = c_api::reader().read::<[usize; 5]>(at)?;
    if count == 0 {
        return Some(0);
    }
    if map == 0 || !size.is_power_of_two() || count >= size || count > cap as usize {
        return None;
    }
    for i in 0..count {
        let index = first.wrapping_add(i) & (size - 1);
        let slot = Address::new(map).offset(index.wrapping_mul(8));
        save(i, object_at(slot)?.value());
    }
    Some(count as u32)
}

/// A validated vector's start and size, in elements.
struct Vector {
    /// First element or null for an absent vector.
    start: Address,
    /// Number of complete elements.
    count: u64,
}

/// Keep the vector's full 64-bit count until it has passed the record limit.
fn vector(at: Address, stride: usize) -> Option<Vector> {
    let mut v = [0; 3];
    let (mut count, mut room) = (0, 0);
    if !flight_read::flight_vector(at, stride, &mut v, &mut count, &mut room) {
        return None;
    }
    Some(Vector { start: Address::new(v[0]), count })
}

/// A pair of validated curve vectors, still in the game.
struct Curve {
    /// Bezier segments of the curve.
    segments: Vector,
    /// Parameter pairs for the same curve.
    pairs: Vector,
}

impl Curve {
    /// Read the segment vector first and the pair vector even if the first count is too large.
    fn at(segments: Address, pairs: Address) -> Option<Self> {
        Some(Self { segments: vector(segments, FLIGHT_SEGMENT)?, pairs: vector(pairs, 8)? })
    }

    /// Both vectors must fit before either payload can be read.
    fn fits(&self) -> bool {
        self.segments.count <= u64::from(FLIGHT_SEGMENTS) && self.pairs.count <= u64::from(FLIGHT_PAIRS)
    }

    /// Copy nonempty vectors into the corresponding C scratch buffers, preserving partial reads.
    fn load(&self, model: bool) -> Option<Payload> {
        let (segments, pairs) = c_api::spline_buffers(model);
        let segments = &mut segments[..self.segments.count as usize * FLIGHT_SEGMENT];
        let pairs = &mut pairs[..self.pairs.count as usize * 8];
        let reader = c_api::reader();
        if !segments.is_empty() && !reader.read_into(self.segments.start, segments) {
            return None;
        }
        if !pairs.is_empty() && !reader.read_into(self.pairs.start, pairs) {
            return None;
        }
        Some(Payload { segments, pairs })
    }
}

/// The occupied portions of the C scratch buffers, used until the next curve is read.
struct Payload {
    /// Segment bytes in the shared capture buffer.
    segments: &'static mut [u8],
    /// Pair bytes before packing into records.
    pairs: &'static mut [u8],
}

/// The first machine word of an unaligned byte range.
fn word(bytes: &[u8]) -> usize {
    usize::from_ne_bytes(bytes[..8].try_into().expect("eight-byte word"))
}

/// A segment's embedded Bezier spline has its own class test.
fn bezier(segment: &[u8]) -> bool {
    word(&segment[FLIGHT_BEZIER_AT..]) == image::address(FLIGHT_BEZIER_VT).value()
}

impl Payload {
    /// Emit segments first and then packed pairs. The last pair record is zero padded.
    fn emit(
        &self,
        portable: u64,
        list: u32,
        element: u32,
        mut push: impl FnMut(&SplineRecord) -> bool,
    ) -> bool {
        let chunks = [(&*self.segments, FLIGHT_SEGMENT), (&*self.pairs, FLIGHT_PAIRS_PER as usize * 8)];
        for (kind, (data, stride)) in chunks.into_iter().enumerate() {
            let part = list * 2 + kind as u32;
            for (k, bytes) in data.chunks(stride).enumerate() {
                let index = element << 16 | k as u32;
                let mut g = SplineRecord { portable, part, index, data: [0; FLIGHT_SEGMENT] };
                g.data[..bytes.len()].copy_from_slice(bytes);
                if kind == 0 {
                    g.data[FLIGHT_BEZIER_AT..FLIGHT_BEZIER_AT + 8].fill(0);
                }
                if !push(&g) {
                    return false;
                }
            }
        }
        true
    }
}

/// A malformed route discards its appended rows. An allocation failure leaves them and refuses the join.
enum RouteError {
    /// The model is carried without its route.
    Uncarried,
    /// An append failed.
    Memory,
}

/// Copy a composite spline and strip each validated Bezier vtable from the scratch array in order.
fn composite(cs: Address, head: &mut [u8; SPLM_CS]) -> Option<Payload> {
    use composite_spline::proposed::{PAIRS, SEGMENTS};
    if !c_api::reader().read_into(cs, head) || word(head) != image::address(FLIGHT_SPLINE_VT).value() {
        return None;
    }
    let curve = Curve::at(cs.offset(SEGMENTS), cs.offset(PAIRS))?;
    if !curve.fits() {
        return None;
    }
    let payload = curve.load(true)?;
    for segment in payload.segments.chunks_exact_mut(FLIGHT_SEGMENT) {
        if !bezier(segment) {
            return None;
        }
        segment[FLIGHT_BEZIER_AT..FLIGHT_BEZIER_AT + 8].fill(0);
    }
    head[..8].fill(0);
    head[SEGMENTS..PAIRS + 3 * 8].fill(0);
    Some(payload)
}

/// Append the segments and pair blocks of one route spline and return its element counts.
fn append_curve(
    t: Tables,
    at: Address,
    head: &mut [u8; SPLM_CS],
    portable: u64,
    list: u32,
    index: u32,
) -> Result<(u32, u32), RouteError> {
    let payload = composite(at, head).ok_or(RouteError::Uncarried)?;
    if !payload.emit(portable, list, index, |g| t.push_splmseg(g)) {
        return Err(RouteError::Memory);
    }
    Ok(((payload.segments.len() / FLIGHT_SEGMENT) as u32, (payload.pairs.len() / 8) as u32))
}

/// A deque entry carries neither the local spline pointer nor the following uninitialised word.
fn append_entry(t: Tables, at: Address, portable: u64, list: u32, index: u32) -> Result<(), RouteError> {
    let mut e = SplmeRecord {
        portable,
        list,
        index,
        flags: 0,
        segments: 0,
        pairs: 0,
        reserved: 0,
        entry: [0; SPLM_CS],
        spline: [0; SPLM_CS],
    };
    if !c_api::reader().read_into(at, &mut e.entry) {
        return Err(RouteError::Uncarried);
    }
    let cs = Address::new(word(&e.entry));
    e.entry[..SPLM_UNSET].fill(0);
    if !cs.is_null() {
        (e.segments, e.pairs) = append_curve(t, cs, &mut e.spline, portable, 2 + list, index)?;
        e.flags = SPLME_SPLINE;
    }
    t.push_splme(&e).then_some(()).ok_or(RouteError::Memory)
}

/// Both embedded splines precede either deque. Each deque's block pointers precede its entries.
fn route(t: Tables, model: Address, r: &mut SplmRecord) -> Result<(), RouteError> {
    for list in 0..2 {
        let cs = model.offset(SPLM_EMB0 + list * SPLM_CS);
        (r.segments[list], r.pairs[list]) =
            append_curve(t, cs, &mut [0; SPLM_CS], r.portable, list as u32, 0)?;
    }
    for list in 0..2 {
        let mut blocks = [0; SPLM_ENTRIES as usize];
        let at = model.offset(SPLM_DEQUE0 + list * SPLM_DEQUE_BYTES);
        let n = deque(at, SPLM_ENTRIES, |i, p| blocks[i] = p).ok_or(RouteError::Uncarried)?;
        for (k, &p) in blocks[..n as usize].iter().enumerate() {
            append_entry(t, Address::new(p), r.portable, list as u32, k as u32)?;
        }
        r.entries[list] = n;
    }
    Ok(())
}

/// Keep even a partially read model, with local ranges blanked and any incomplete route rolled back.
pub fn capture_splm(t: Tables, model: Address, portable: u64) -> bool {
    let mut r = SplmRecord {
        portable,
        flags: 0,
        entries: [0; 2],
        requests: 0,
        segments: [0; 2],
        pairs: [0; 2],
        reserved: [0; 2],
        model: [0; SPLM_BYTES],
    };
    let before = t.spline_counts();
    let ok = c_api::reader().read_into(model, &mut r.model);
    for (at, len) in c_api::spline_skips() {
        r.model[at..at + len].fill(0);
    }
    let result = if ok {
        let requests = c_api::reader().read::<u64>(model.offset(SPLM_REQ_COUNT)).unwrap_or(0);
        if requests != 0 {
            r.flags |= SPLM_REQUESTS;
            r.requests = requests.min(u64::from(u32::MAX)) as u32;
        }
        route(t, model, &mut r)
    } else {
        Err(RouteError::Uncarried)
    };
    match result {
        Ok(()) => {}
        Err(RouteError::Memory) => return c_api::note_text(c"memory"),
        Err(RouteError::Uncarried) => {
            r.flags |= SPLM_UNCARRIED;
            r.entries = [0; 2];
            r.segments = [0; 2];
            r.pairs = [0; 2];
            t.discard_route(before);
        }
    }
    t.push_splm(&r) || c_api::note_text(c"memory")
}

/// The eight capacities that the C navigation walk keeps across controllers.
pub struct Caps<'a> {
    /// Flight models.
    pub flight: &'a mut u32,
    /// Linear splines.
    pub spline: &'a mut u32,
    /// Agents.
    pub agent: &'a mut u32,
    /// Waypoint routes.
    pub route: &'a mut u32,
    /// Parameter records.
    pub param: &'a mut u32,
    /// Steering models.
    pub steer: &'a mut u32,
    /// Steering points.
    pub points: &'a mut u32,
    /// Motion solvers.
    pub solver: &'a mut u32,
}

/// Validate the linear model and reread its SetState word after the route and solver captures.
fn linear_curve(model: Address, agent: Address, r: &mut FlightRecord) -> Option<Curve> {
    let reader = c_api::reader();
    if reader.read::<Address>(model.offset(steer_capture::FLIGHT_OWNER))? != agent
        || !flight_read::flight_state_read(model, &mut r.state)
    {
        return None;
    }
    let state_word = reader.read::<u64>(model.offset(FLIGHT_WORD_AT))?;
    if reader.read::<Address>(model.offset(FLIGHT_SPLINE))? != image::address(FLIGHT_SPLINE_VT) {
        return None;
    }
    let curve = Curve::at(model.offset(FLIGHT_SEGMENTS_AT), model.offset(FLIGHT_PAIRS_AT))?;
    if state_word != 0 {
        r.flags |= FLIGHT_WORD;
    }
    Some(curve)
}

/// Oversize or bad-class legs are uncarried. A failed read of an in-range leg is a capture fault.
fn linear_payload(curve: Curve, r: &mut FlightRecord) -> Result<Option<Payload>, ()> {
    if curve.fits() {
        let payload = curve.load(false).ok_or(())?;
        for segment in payload.segments.chunks_exact(FLIGHT_SEGMENT) {
            if !bezier(segment) {
                r.flags |= FLIGHT_UNCARRIED;
            }
        }
        if r.flags & FLIGHT_UNCARRIED == 0 {
            r.segments = curve.segments.count as u32;
            r.pairs = curve.pairs.count as u32;
            return Ok(Some(payload));
        }
    }
    r.flags |= FLIGHT_UNCARRIED;
    Ok(None)
}

/// List the model for the next tick's diagnostic probe only after its flight record was appended.
fn capture_linear(
    t: Tables,
    model: Address,
    agent: Address,
    runtime: u64,
    mut r: FlightRecord,
    caps: Caps<'_>,
) -> bool {
    let Some(curve) = linear_curve(model, agent, &mut r) else {
        return c_api::note_flight(r.portable, c"linear");
    };
    let Ok(payload) = linear_payload(curve, &mut r) else {
        return c_api::note_flight(r.portable, c"spline");
    };
    if !t.push_flight(caps.flight, &r) {
        return c_api::note_text(c"memory");
    }
    c_api::list_flight(runtime, &r.state);
    payload.is_none_or(|leg| leg.emit(r.portable, 0, 0, |g| t.push_spline(caps.spline, g)))
        || c_api::note_text(c"memory")
}

/// The Agent, times and parameter slots precede the route, including for a pilot slot without a model.
fn capture_agent(t: Tables, agent: Address, portable: u64, caps: &mut Caps<'_>) -> bool {
    let mut a = AgentRecord { portable, ..AgentRecord::ZERO };
    if !flight_read::agent_read(agent, &mut a) {
        return c_api::note_agent(portable);
    }
    if !t.push_agent(caps.agent, &a) || !agent_state::agtt_push(t, agent, portable) {
        return c_api::note_text(c"memory");
    }
    route_capture::capture_param(t, agent, portable, caps.param)
}

/// A highway model's words, the ship it follows by its portable ID and the byte X4 never writes as 0.
/// None when that ship has no such ID.
fn highway_words(model: Address) -> Option<[u8; FLIGHT_STATE]> {
    let mut state = [0; FLIGHT_STATE];
    let words: [u8; HIGHWAY_WORDS] = c_api::reader().read(model.offset(highway_model::TARGET))?;
    state[..HIGHWAY_WORDS].copy_from_slice(&words);
    state[HIGHWAY_UNWRITTEN] = 0;
    let place = &mut state[HIGHWAY_LEADER..HIGHWAY_LEADER + 8];
    let leader = u64::from_le_bytes(place.try_into().ok()?);
    if leader != 0 {
        let key = c_api::portable_key(leader);
        if key == 0 {
            return None;
        }
        place.copy_from_slice(&key.to_le_bytes());
    }
    // X4 never writes it: each PC has what lay there before.
    state[HIGHWAY_UNWRITTEN] = 0;
    Some(state)
}

/// For non-linear models, capture steering and omega state or the model's own route before FLIGHT.
fn capture_other(t: Tables, agent: Address, model: Address, mut r: FlightRecord, caps: Caps<'_>) -> bool {
    r.flags = FLIGHT_OTHER;
    let portable = r.portable;
    let ok = match r.kind {
        STEER_VTABLE => {
            steer_capture::capture_steer(t, agent, model, portable, caps.steer, caps.points)
                && c_api::capture_omega(t, agent, portable)
        }
        SPLINE_VTABLE => capture_splm(t, model, portable),
        HIGHWAY_VTABLE => {
            if let Some(state) = highway_words(model) {
                (r.flags, r.state) = (0, state);
            }
            true
        }
        _ => true,
    };
    ok && (t.push_flight(caps.flight, &r) || c_api::note_text(c"memory"))
}

/// A null model is recorded only on a pilot slot. Validate a live model before reading Agent state.
pub fn capture_flight(
    t: Tables,
    controller: Address,
    runtime: u64,
    portable: u64,
    mut caps: Caps<'_>,
) -> bool {
    let reader = c_api::reader();
    let Some(agent) = object_at(controller.offset(navigation_controller::AGENT)) else {
        return c_api::note_flight(portable, c"agent");
    };
    let Some(model) = reader.read::<Address>(agent.offset(AGENT_MODEL)) else {
        return c_api::note_flight(portable, c"agent");
    };
    let class = if model.is_null() {
        let vt = reader.read::<usize>(controller).map(c_api::canonical_vtable);
        if vt != Some(image::address(PSLOT_VTABLE).value()) {
            return true;
        }
        None
    } else {
        let Some(vt) = reader.read::<Address>(model) else {
            return c_api::note_flight(portable, c"vtable");
        };
        if vt.value() < c_api::image_start() || vt.value() >= image::address(image::IMAGE_SPAN).value() {
            return c_api::note_flight(portable, c"vtable");
        }
        Some(vt)
    };
    if !capture_agent(t, agent, portable, &mut caps) {
        return false;
    }
    let linear = class.is_some_and(|vt| vt == image::address(FLIGHT_LINEAR));
    let mut state_word = 0;
    if linear {
        let Some(value) = reader.read(model.offset(FLIGHT_WORD_AT)) else {
            return c_api::note_flight(portable, c"word");
        };
        state_word = value;
    }
    if !route_capture::capture_route(t, agent, portable, linear, state_word, caps.route) {
        return false;
    }
    let kind = || class.map_or(FLIGHT_NOMODEL, |vt| image::rva900_of(vt) as u32);
    if !solver_capture::capture_solver(t, agent, runtime, portable, kind(), caps.solver) {
        return false;
    }
    let r = FlightRecord {
        portable,
        kind: kind(),
        flags: 0,
        segments: 0,
        pairs: 0,
        state: [0; FLIGHT_STATE],
        reserved: 0,
    };
    if r.kind == FLIGHT_LINEAR {
        capture_linear(t, model, agent, runtime, r, caps)
    } else {
        capture_other(t, agent, model, r, caps)
    }
}

/// Last build updates sort by build object.
pub fn build_order(a: &BupdRecord, b: &BupdRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// Drift controllers sort by the object they move.
pub fn drift_order(a: &LdcRecord, b: &LdcRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// A controller that flies its object by a formula, and its kind. A towed ship's is one that slows down, with a tug.
fn drift_controller(o: Address) -> Option<(Address, u8)> {
    if o.is_null() {
        return None;
    }
    let c = object_at(o.offset(CONTROLLER))?;
    let vtable = c_api::reader().read::<Address>(c)?;
    let kinds = [
        (LDC_VTABLE, LDC_SLOWING),
        (TOW_VTABLE, LDC_SLOWING),
        (BULLET_LINEAR, LDC_STEADY),
        (ACCEL_VTABLE, LDC_ACCEL),
    ];
    kinds.iter().find(|(class, _)| vtable == image::address(*class)).map(|&(_, kind)| (c, kind))
}

/// The fields of a steady and of an accelerating controller: three floats of each vector, the fourth is never set.
/// Behind a steady one's spin X4's virtual base begins, so the kinds' fields must not be mixed.
const DRIFT_LANES: [(usize, usize); 9] = [
    (DRIFT_POSE, 12),
    (DRIFT_POSE + 0x10, 12),
    (DRIFT_POSE + 0x20, 12),
    (DRIFT_POSE + 0x30, 12),
    (DRIFT_START, 8),
    (DRIFT_VELOCITY, 12),
    (DRIFT_VELOCITY + 0x10, 12),
    (DRIFT_ACCELERATION, 12),
    (DRIFT_ACCELERATION + 0x10, 12),
];

/// The kind's fields, in the order the record holds them.
fn fields_of(kind: u8) -> impl Iterator<Item = (usize, usize)> {
    let lanes = match kind {
        LDC_SLOWING => 0,
        LDC_STEADY => 7,
        _ => DRIFT_LANES.len(),
    };
    c_api::drift_fields().filter(move |_| kind == LDC_SLOWING).chain(DRIFT_LANES[..lanes].iter().copied())
}

/// Pack the kind's fields and reject the record on the first failed read.
fn drift_state(c: Address, kind: u8) -> Option<[u8; LDC_STATE]> {
    let mut state = [0; LDC_STATE];
    let mut used = 0;
    for (at, len) in fields_of(kind) {
        if !c_api::reader().read_into(c.offset(at), &mut state[used..used + len]) {
            return None;
        }
        used += len;
    }
    Some(state)
}

/// Save each complete controller state, sorting only once the walk succeeds.
pub fn capture_ldc(t: Tables) {
    let mut cap = 0;
    for i in 0..t.id_count() {
        let Some((c, kind)) = drift_controller(source(t, i)) else { continue };
        let Some(state) = drift_state(c, kind) else { continue };
        let (_, portable) = t.id(i);
        if !t.push_ldc(&mut cap, &LdcRecord { portable, state, kind, pad: [0; 6] }) {
            return;
        }
    }
    t.sort_ldc();
}

/// The same velocity calculation must still be pinned before any drift fields are written.
pub fn admit_ldc(s: Tables, mine: Tables) {
    if s.ldc_count() == 0 {
        return;
    }
    if !x4::pin_ok(&linear_deceleration_controller::proposed::pin::GET_VELOCITY) {
        c_api::ldc_shape.set(c_api::ldc_shape.get().wrapping_add(u64::from(s.ldc_count())));
        return;
    }
    for r in s.ldc() {
        let Some((c, _)) = drift_controller(resolve(mine, r.portable)).filter(|&(_, kind)| kind == r.kind)
        else {
            add(&c_api::ldc_missing);
            continue;
        };
        let (mut used, mut changed) = (0, 0);
        for (at, len) in fields_of(r.kind) {
            changed |= c_api::poke(c.offset(at), &r.state[used..used + len]);
            used += len;
        }
        add(if changed != 0 { &c_api::ldc_written } else { &c_api::ldc_equal });
    }
}

/// Keep both the object and its Agent for the command block's second controller check.
fn local_agent(mine: Tables, portable: u64) -> Option<(Address, Address)> {
    let o = resolve(mine, portable);
    if o.is_null() {
        return None;
    }
    let agent = agent_state::nav_agent(o);
    (!agent.is_null()).then_some((o, agent))
}

/// Zero is a portable null. A missing nonzero key leaves the corresponding field untouched.
fn local_reference(mine: Tables, portable: u64, unmapped: bool) -> Option<u64> {
    if unmapped {
        return None;
    }
    if portable == 0 {
        return Some(0);
    }
    let runtime = c_api::runtime_of(mine, portable);
    (runtime != 0).then_some(runtime)
}

/// Write three coordinates per vector, preserving the fourth lane even when it differs.
fn write_vectors(start: Address, lanes: &[u32]) -> i32 {
    let mut changed = 0;
    for (i, xyz) in lanes.chunks_exact(3).enumerate() {
        let mut bytes = [0; 12];
        for (lane, value) in bytes.chunks_exact_mut(4).zip(xyz) {
            lane.copy_from_slice(&value.to_ne_bytes());
        }
        changed |= c_api::poke(start.offset(i * BANK_VECTOR_BYTES), &bytes);
    }
    changed
}

/// Restore a single role through the joiner's selector. An unresolved pending ID also leaves its count.
fn write_bank(mine: Tables, agent: Address, r: &PbnkRecord, role: usize, selector: u32) -> i32 {
    let b = &r.bank[role];
    let flags = r.flags >> (3 * role);
    let bank = agent.offset(navigation_agent::STATE_BANKS + selector as usize * NAV_BANK_BYTES);
    let pending = agent.offset(navigation_agent::TRANSITIONS + selector as usize * BANK_PENDING_BYTES);
    let mut changed = write_vectors(bank, &b.xyz);
    for (k, &key) in b.refs.iter().enumerate() {
        if let Some(want) = local_reference(mine, key, flags >> k & 1 != 0) {
            changed |= c_api::poke(bank.offset(pathing_state::REFERENCES + 8 * k), &want.to_ne_bytes());
        } else {
            add(&c_api::pbnk_unmapped);
        }
    }
    changed |= c_api::poke(bank.offset(pathing_state::FLIGHT_BEHAVIOUR), &b.mode.to_ne_bytes());
    changed |= c_api::poke(bank.offset(pathing_state::APPROACHING_WAYPOINT_TIME), &b.eta.to_ne_bytes());
    changed |= c_api::poke(bank.offset(pathing_state::ARRIVED), &[b.arrived]);
    changed |= c_api::poke(bank.offset(pathing_state::NOTIFIED.offset), &[b.notified]);
    changed |= c_api::poke(bank.offset(pathing_state::MASS_TRAFFIC), &[b.layer]);
    let key = if b.pending_state == NAV_SAVED { b.pending_ref } else { 0 };
    if let Some(want) = local_reference(mine, key, flags & 4 != 0) {
        changed |= c_api::poke(pending, &want.to_ne_bytes());
        changed |= c_api::poke(pending.offset(8), &b.pending_count.to_ne_bytes());
    } else {
        add(&c_api::pbnk_unmapped);
    }
    changed | write_vectors(bank.offset(NAVT_FROM), &r.tail[role])
}

/// Read the selectors once, then restore both roles for every pilot slot with a local Agent.
pub fn admit_pbnk(s: Tables, mine: Tables) {
    if s.pbnk_count() == 0 {
        return;
    }
    let Some((read, write)) = route_capture::param_selectors() else {
        c_api::pbnk_missing.set(c_api::pbnk_missing.get().wrapping_add(u64::from(s.pbnk_count())));
        return;
    };
    for r in s.pbnk() {
        let Some((_, agent)) = local_agent(mine, r.portable) else {
            add(&c_api::pbnk_missing);
            continue;
        };
        let mut changed = write_bank(mine, agent, r, 0, read);
        changed |= write_bank(mine, agent, r, 1, write);
        add(if changed != 0 { &c_api::pbnk_written } else { &c_api::pbnk_equal });
    }
}

/// Only a positively identified navigation controller requires the extra command-block switch.
fn navigation(o: Address) -> bool {
    let Some(c) = object_at(o.offset(CONTROLLER)) else { return false };
    c_api::reader().read::<usize>(c).map(c_api::canonical_vtable) == Some(image::address(NAV_VTABLE).value())
}

/// Apply the Agent command block to pilot slots and optionally to navigation ships; with JOIN_FLAG_PROBE_ROLES the
/// probe banks by role into this client's banks, targets mapped, the last vector left (NAV or PBNK restore it).
pub fn admit_agcb(s: Tables, mine: Tables) {
    let roles = s.flags() & FLAG_PROBE_ROLES != 0;
    if s.agcb().is_empty() {
        return;
    }
    let read = if roles {
        let Some((read, _)) = route_capture::param_selectors() else {
            c_api::agcb_missing.set(c_api::agcb_missing.get().wrapping_add(s.agcb().len() as u64));
            return;
        };
        read
    } else {
        0
    };
    for r in s.agcb() {
        let Some((o, agent)) = local_agent(mine, r.portable) else {
            add(&c_api::agcb_missing);
            continue;
        };
        if navigation(o) && c_api::agcb_nav_on.get() == 0 {
            continue;
        }
        let mut local = r.block;
        let block: &[u8] = if roles {
            agent_state::probe_order(&mut local, read);
            agent_state::probe_targets(&mut local, Some(mine));
            &local[..agent_state::PROBE_BYTES]
        } else {
            &r.block
        };
        let changed = c_api::poke(agent.offset(AGCB_AT), block);
        add(if changed != 0 { &c_api::agcb_written } else { &c_api::agcb_equal });
    }
}

/// Resolve both result references before changing either bank. A missing mapping returns minus one.
pub fn write_results(agent: Address, r: &AresRecord, mine: Tables, sel: u32) -> i32 {
    let mut banks = r.bank;
    for (role, bank) in banks.iter_mut().enumerate() {
        let Some(want) = local_reference(mine, r.refs[role], r.flags >> role & 1 != 0) else {
            return -1;
        };
        bank[..8].copy_from_slice(&want.to_ne_bytes());
    }
    let mut changed = 0;
    for (bank, index) in banks.iter().zip([sel, 1u32.wrapping_sub(sel)]) {
        let offset = (ARES_BANK as u32).wrapping_mul(index) as usize;
        changed |= c_api::poke(agent.offset(ARES_AT + offset), bank);
    }
    changed
}

/// A bad read selector counts the whole table as missing before any object lookup.
pub fn admit_ares(s: Tables, mine: Tables) {
    for counter in [&c_api::ares_unmapped, &c_api::ares_missing, &c_api::ares_equal, &c_api::ares_written] {
        counter.set(0);
    }
    if c_api::ares_on.get() == 0 {
        return;
    }
    let sel = c_api::read_selector();
    if sel > 1 {
        c_api::ares_missing.set(u64::from(s.ares_count()));
        return;
    }
    for r in s.ares() {
        let Some((_, agent)) = local_agent(mine, r.portable) else {
            add(&c_api::ares_missing);
            continue;
        };
        match write_results(agent, r, mine, sel) {
            n if n < 0 => add(&c_api::ares_unmapped),
            0 => add(&c_api::ares_equal),
            _ => add(&c_api::ares_written),
        }
    }
}

/// Restore every nonzero time slot and how a script told the Agent to fly, counting a changed Agent just once.
pub fn admit_agtt(s: Tables, mine: Tables) {
    for r in s.agtt() {
        let Some((_, agent)) = local_agent(mine, r.portable) else {
            add(&c_api::agtt_missing);
            continue;
        };
        let mut changed = 0;
        for (k, value) in r.v.iter().enumerate() {
            let at = c_api::agtt_at(k as u32);
            if at != 0 {
                changed |= c_api::poke(agent.offset(at as usize), &value.to_ne_bytes());
            }
        }
        changed |= c_api::poke(agent.offset(c_api::AGTT_FLY_AT), &r.fly.to_ne_bytes());
        for (k, flag) in r.flag[..AGTT_WAY].iter().enumerate() {
            changed |= c_api::poke(agent.offset(c_api::agtt_flag_at(k)), &[*flag]);
        }
        add(if changed != 0 { &c_api::agtt_written } else { &c_api::agtt_equal });
    }
}
