//! Restore linear models, Agent inputs, waypoint vectors, parameter slots and dock controllers.
use x4::c::{c_int, slice};
use x4::data::highway_flight_control_model::proposed as highway;
use x4::data::{composite_spline, flight_point, linear_flight_control_model as linear};
use x4::{Address, Row, image};

use super::super::agent_state::{AGENT_MODEL, CONTROLLER, SPLINE_VTABLE, nav_agent};
use super::super::c_api::{self, Tables, poke};
use super::super::flight_read::{
    AGENT_PENDING, AGENT_WAITED, AGENT_WAYPOINT, AGENT_WAYPOINTS, agent_read, flight_vector,
};
use super::super::health_read::read_in_place;
use super::super::records::*;
use super::super::route_capture::*;
use super::super::shapes_flight::{
    FLIGHT_LINEAR, HIGHWAY_LEADER, HIGHWAY_VTABLE, HIGHWAY_WORDS, STEER_VTABLE, UNDOCK_VTABLE, route_count,
};
use super::super::status_write::{AGENT_FIELDS, AGENT_MADE_FIELD, agent_field};
use super::super::x4_needs::{
    MODEL_OWNER, MODEL_SPLINE, PARAM_TURN, POINT_REFERENCE, POINT_STATE, POINT_TAIL,
};
use super::{nav_runtime, runtime_of, world_row};

/// A model missing from the session's slot ship.
const FLIGHT_NOMODEL: u32 = 1;
/// Before version 7 the model word could only be reported.
const FLIGHT_WORD: u32 = 2;
/// All the input words except the last are writable.
const AGENT_WRITTEN: usize = 17;

/// Write one sample after the common side and portable ID.
pub fn sample(rows: &mut u32, source: &str, portable: u64, write: impl FnOnce(&mut Row<'_>)) {
    world_row(rows, |row| {
        row.append_text(source).append_hex64(portable);
        write(row);
    });
}

/// Resolve an object before inspecting its controller, sampling a missing runtime even when it is zero.
pub fn lookup(
    mine: Tables,
    key: u64,
    rows: &mut u32,
    source: &str,
    missing: extern "C" fn(),
) -> Option<(u64, Address)> {
    let runtime = runtime_of(mine, key);
    let object = c_api::object(runtime);
    if object.is_null() {
        missing();
        sample(rows, source, key, |row| {
            row.append_text(" why=missing runtime=").append_hex_u64(runtime);
        });
        return None;
    }
    Some((runtime, object))
}

/// Read one non-null game pointer.
pub fn pointer(at: Address) -> Option<Address> {
    c_api::reader().read::<usize>(at).filter(|&p| p != 0).map(Address::new)
}

/// A well-formed vector's begin, length and capacity in elements.
pub fn vector(at: Address, element: usize) -> Option<(usize, u64, u64)> {
    let (mut v, mut n, mut room) = ([0usize; 3], 0, 0);
    flight_vector(at, element, &mut v, &mut n, &mut room).then_some((v[0], n, room))
}

/// Outcome accumulated across both vectors and the model's carried bytes.
#[derive(Default)]
pub struct Update {
    /// At least one empty vector received a new allocation.
    pub allocated: bool,
    /// At least one byte or end pointer differed.
    pub changed: bool,
}

/// A vector can be malformed, or its new buffer could not be allocated.
pub enum PutError {
    /// Unreadable vector.
    Shape,
    /// The engine declined the new buffer.
    Alloc,
}

/// Bytes from which X4's vectors hold an aligned block; its own address stands before the first element.
const ALIGNED_BLOCK: usize = 0x1000;

/// Give a vector's old buffer of `bytes` back to X4, as the vector's own growth does.
fn release(begin: usize, bytes: usize) {
    let block = if bytes < ALIGNED_BLOCK {
        Some(begin)
    } else {
        // X4 lets at most 0x27 bytes lie between a block and its first element.
        pointer(Address::new(begin - size_of::<usize>()))
            .map(|block| block.value())
            .filter(|&block| (size_of::<usize>()..0x28).contains(&begin.wrapping_sub(block)))
    };
    if let Some(block) = block {
        c_api::door_free(Address::new(block), bytes);
    }
}

impl Update {
    /// Reuse an existing vector, or put a new buffer of exactly this capacity in the place of one too small.
    pub fn put(&mut self, at: Address, element: usize, data: &[u8]) -> Result<(), PutError> {
        let (mut begin, _, room) = vector(at, element).ok_or(PutError::Shape)?;
        if (data.len() / element) as u64 > room {
            let old = begin;
            begin = c_api::flight_alloc(data.len()).value();
            if begin == 0 {
                return Err(PutError::Alloc);
            }
            at.store_plain(begin);
            at.offset(2 * size_of::<usize>()).store_plain(begin.wrapping_add(data.len()));
            if old != 0 {
                release(old, room as usize * element);
            }
            self.allocated = true;
        }
        if !data.is_empty() {
            self.changed |= poke(Address::new(begin), data) != 0;
        }
        let end = begin.wrapping_add(data.len());
        self.changed |= poke(at.offset(size_of::<usize>()), &end.to_le_bytes()) != 0;
        Ok(())
    }
}

/// Install this process's Bezier vtable in a carried segment.
pub fn rebase_segment(segment: &mut [u8], data: &[u8; FLIGHT_SEGMENT]) {
    let vt = image::address(x4::data::bezier_spline::global::VTABLE.rva);
    segment.copy_from_slice(data);
    let at = super::super::shapes_flight::FLIGHT_BEZIER_AT;
    segment[at..at + 8].copy_from_slice(&vt.value().to_le_bytes());
}

/// Restore a linear spline before writing its model state. A failed second vector leaves the first in place.
fn linear_state(model: Address, r: &FlightRecord, blocks: &[SplineRecord]) -> Result<Update, PutError> {
    let (segments, pairs) = c_api::flight_buffers(r.segments as usize, r.pairs as usize);
    for (segment, block) in segments.chunks_exact_mut(FLIGHT_SEGMENT).zip(blocks) {
        rebase_segment(segment, &block.data);
    }
    for (pair, block) in pairs.chunks_mut(FLIGHT_PAIRS_PER as usize * 8).zip(&blocks[r.segments as usize..]) {
        pair.copy_from_slice(&block.data[..pair.len()]);
    }
    let mut update = Update::default();
    update.put(model.offset(linear::SPLINE_SEGMENTS), FLIGHT_SEGMENT, segments)?;
    update.put(model.offset(linear::SPLINE_PAIRS), 8, pairs)?;
    let mut start = 0;
    for (offset, len) in c_api::flight_ranges() {
        update.changed |= poke(model.offset(offset), &r.state[start..start + len]) != 0;
        start += len;
    }
    Ok(update)
}

/// The Agent of a navigation controller or of a player's ship, which flies a flight model on the autopilot.
/// A readable null model is a kind mismatch.
pub(super) fn flight_agent(object: Address) -> Option<(Address, Address)> {
    let agent = nav_agent(object);
    if agent.is_null() {
        return None;
    }
    let model = c_api::reader().read::<usize>(agent.offset(AGENT_MODEL))?;
    Some((agent, Address::new(model)))
}

/// The session's words into a highway model, the ship it follows as this PC knows it; without that ship none is written.
fn admit_highway(mine: Tables, model: Address, r: &FlightRecord, rows: &mut u32) {
    let mut words = [0; HIGHWAY_WORDS];
    words.copy_from_slice(&r.state[..HIGHWAY_WORDS]);
    let mut key = [0; 8];
    key.copy_from_slice(&words[HIGHWAY_LEADER..HIGHWAY_LEADER + 8]);
    let leader = u64::from_le_bytes(key);
    let runtime = if leader == 0 { 0 } else { runtime_of(mine, leader) };
    if leader != 0 && runtime == 0 {
        c_api::flight_missing_c();
        sample(rows, "flight side=session id=", r.portable, |row| {
            row.append_text(" why=leader");
        });
        return;
    }
    words[HIGHWAY_LEADER..HIGHWAY_LEADER + 8].copy_from_slice(&runtime.to_le_bytes());
    c_api::flight_applied_c();
    if poke(model.offset(highway::TARGET), &words) != 0 {
        c_api::flight_fixed_c();
    }
}

/// Check the Agent, the local model kind and finally the linear owner and spline. A highway model is done here.
fn linear_model(
    mine: Tables,
    object: Address,
    r: &FlightRecord,
    version: u32,
    rows: &mut u32,
) -> Option<Address> {
    let Some((agent, model)) = flight_agent(object) else {
        c_api::flight_shape_c();
        sample(rows, "flight side=joiner id=", r.portable, |row| {
            row.append_text(" why=shape check=agent");
        });
        return None;
    };
    let mut vt = 0usize;
    if model.is_null()
        || !read_in_place(c_api::reader(), model, &mut vt)
        || vt != image::address(r.kind).value()
    {
        c_api::flight_kind_c();
        let kind = if vt == 0 { 0 } else { image::rva900(vt.wrapping_sub(image::base() as usize)) };
        sample(rows, "flight side=joiner id=", r.portable, |row| {
            row.append_text(" why=kind kind=")
                .append_hex(r.kind)
                .append_text("/")
                .append_hex_u64(kind as u64);
        });
        return None;
    }
    if r.kind == HIGHWAY_VTABLE && r.flags == 0 {
        admit_highway(mine, model, r, rows);
        return None;
    }
    if r.flags == FLIGHT_OTHER
        && ((r.kind == STEER_VTABLE && version >= 9) || (r.kind == SPLINE_VTABLE && version >= 12))
    {
        return None;
    }
    if r.flags & (FLIGHT_OTHER | FLIGHT_UNCARRIED) != 0 {
        c_api::flight_other_c();
        sample(rows, "flight side=session id=", r.portable, |row| {
            row.append_text(" why=other kind=").append_hex(r.kind).append_text(" flags=").append_hex(r.flags);
        });
        return None;
    }
    if pointer(model.offset(MODEL_OWNER)) != Some(agent)
        || pointer(model.offset(MODEL_SPLINE)) != Some(image::address(composite_spline::global::VTABLE.rva))
    {
        c_api::flight_shape_c();
        sample(rows, "flight side=joiner id=", r.portable, |row| {
            row.append_text(" why=shape check=linear");
        });
        return None;
    }
    Some(model)
}

/// Apply FLIGHT and its ordered SPLINE records and restart the T+1 list with successful models only.
pub fn admit_flight(s: Tables, mine: Tables) -> c_int {
    let mut rows = 0;
    c_api::reset_probe();
    let mut blocks = s.spline();
    for r in s.flight() {
        if r.kind == FLIGHT_NOMODEL && r.flags == FLIGHT_OTHER {
            c_api::flight_other_c();
            continue;
        }
        while blocks.first().is_some_and(|b| b.portable < r.portable) {
            blocks = &blocks[1..];
        }
        let source = "flight side=session id=";
        let Some((runtime, object)) = lookup(mine, r.portable, &mut rows, source, c_api::flight_missing_c)
        else {
            continue;
        };
        let Some(model) = linear_model(mine, object, r, s.version(), &mut rows) else {
            continue;
        };
        let update = match linear_state(model, r, blocks) {
            Ok(update) => update,
            Err(error) => {
                let why = match error {
                    PutError::Alloc => {
                        c_api::flight_alloc_failure_c();
                        "alloc"
                    }
                    PutError::Shape => {
                        c_api::flight_shape_c();
                        "spline"
                    }
                };
                sample(&mut rows, "flight side=joiner id=", r.portable, |row| {
                    row.append_text(" why=")
                        .append_text(why)
                        .append_text(" segments=")
                        .append_uint(r.segments)
                        .append_text(" pairs=")
                        .append_uint(r.pairs);
                });
                continue;
            }
        };
        if r.flags & FLIGHT_WORD != 0 && s.version() < 7 {
            c_api::flight_word_c();
            sample(&mut rows, source, r.portable, |row| {
                row.append_text(" why=word");
            });
        }
        c_api::flight_applied_c();
        if update.changed {
            c_api::flight_fixed_c();
        }
        if update.allocated {
            c_api::flight_spline_c();
        }
        c_api::list_flight(runtime, &r.state);
    }
    1
}

/// Record differences in field order, writing only the writable inputs, version 7 flags, the updates since the last
/// of them was set and the limits of its making.
fn agent_changes(
    agent: Address,
    r: &AgentRecord,
    own: &AgentRecord,
    v7: bool,
    names: &mut [u8],
) -> (Option<u32>, bool) {
    let mut text = Row::begin(names);
    let (mut first, mut fixed, mut state) = (None, false, false);
    let flags_end = AGENT_VALUES + AGENT_FLAG_COUNT;
    for f in 0..AGENT_FIELDS {
        if agent_field(r, f) == agent_field(own, f) {
            continue;
        }
        c_api::count_agent_field_c(f);
        first.get_or_insert(f);
        if !text.is_empty() {
            text.append_text(",");
        }
        text.append_ctext(c_api::agent_name(f));
        let i = f as usize;
        if i < AGENT_WRITTEN {
            poke(agent.offset(c_api::agent_value_at(i)), &r.value[i].to_le_bytes());
            fixed = true;
        } else if v7 && (AGENT_VALUES..flags_end).contains(&i) {
            let flag = i - AGENT_VALUES;
            poke(agent.offset(c_api::agent_flag_at(flag)), &[r.flag[flag]]);
            fixed = true;
        } else if i >= AGENT_MADE_FIELD {
            let made = i - AGENT_MADE_FIELD;
            poke(agent.offset(c_api::agent_made_at(made)), &r.made[made].to_le_bytes());
            fixed = true;
        } else if v7 && i == AGENT_MADE_FIELD - 1 {
            poke(agent.offset(AGENT_WAITED), &r.waited.to_le_bytes());
            fixed = true;
        } else if !v7 || !(flags_end..flags_end + 2).contains(&i) {
            state = true;
        }
    }
    // Where this PC's ship waited for nothing, `own` has 0 for what is left of its last wait: 0 told is no difference then.
    if v7 && r.flag[AGENT_FLAG_COUNT - 1] != 0 {
        poke(agent.offset(AGENT_WAITED), &r.waited.to_le_bytes());
    }
    (first.filter(|_| fixed), state)
}

/// Compare AGENT inputs and counts, keeping a separate sample limit for diagnostic-only state.
pub fn admit_agent(s: Tables, mine: Tables) -> c_int {
    let (mut rows, mut state_rows) = (0, 0);
    let v7 = s.version() >= 7;
    let source = "agent side=joiner id=";
    for r in s.agent() {
        let Some((_, object)) =
            lookup(mine, r.portable, &mut rows, "agent side=session id=", c_api::agent_missing_c)
        else {
            continue;
        };
        let agent = nav_agent(object);
        let mut own = AgentRecord { portable: r.portable, ..AgentRecord::ZERO };
        if agent.is_null() || !agent_read(agent, &mut own) {
            c_api::agent_shape_c();
            sample(&mut rows, source, r.portable, |row| {
                row.append_text(" why=shape");
            });
            continue;
        }
        c_api::agent_applied_c();
        let mut names = [0u8; 256];
        let (fixed, state) = agent_changes(agent, r, &own, v7, &mut names);
        if let Some(first) = fixed {
            c_api::agent_fixed_c();
            sample(&mut rows, source, r.portable, |row| {
                row.append_text(" why=values fields=")
                    .append_chars(&names)
                    .append_text(" first=")
                    .append_ctext(c_api::agent_name(first))
                    .append_text(":")
                    .append_hex_digits(agent_field(r, first), 8)
                    .append_text("/")
                    .append_hex_digits(agent_field(&own, first), 8);
            });
        }
        if state {
            c_api::agent_state_c();
            sample(&mut state_rows, source, r.portable, |row| {
                row.append_text(" why=state fields=").append_chars(&names);
                for (label, a, b) in [
                    (" f33=", u16::from(r.flag[4]), u16::from(own.flag[4])),
                    (" waypoints=", r.waypoints, own.waypoints),
                    (" pending=", r.pending, own.pending),
                    (" members=", r.members, own.members),
                    (" formation=", r.formation, own.formation),
                ] {
                    row.append_text(label)
                        .append_uint(u32::from(a))
                        .append_text("/")
                        .append_uint(u32::from(b));
                }
            });
        }
    }
    1
}

/// Resolve a carried reference without clearing a previous mapping failure.
pub fn route_runtime(mine: Tables, portable: u64, flags: u32, slot: u32, ok: &mut c_int) -> u64 {
    if flags >> slot & 1 == 0
        && let Some(runtime) = nav_runtime(mine, portable)
    {
        return runtime;
    }
    *ok = 0;
    0
}

/// A little-endian word from a packed record.
fn word(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("eight bytes"))
}

/// A point must name the same local object and have no connection.
fn mapped(bytes: &[u8], id: u64) -> bool {
    word(bytes, POINT_REFERENCE) == id && word(bytes, flight_point::CONNECTION) == 0
}

/// Check a FlightPoint and optional NavPoint, ignoring the same padding as capture.
pub fn route_equal(at: usize, p: &RouteRecord, ids: [u64; 2]) -> bool {
    let (mut entry, mut sub, mut subp) = ([0; AGENT_WAYPOINT], [0; ROUTE_SUBSIZE], 0);
    if route_entry(at, &mut entry, &mut sub, &mut subp) != Entry::Point
        || (subp != 0) != (p.flags & ROUTE_SUB != 0)
        || !mapped(&entry, ids[0])
        || (subp != 0 && !mapped(&sub, ids[1]))
    {
        return false;
    }
    let mut have = [0; ROUTE_DATA];
    route_pack(&entry, (subp != 0).then_some(&sub[..]), &mut have);
    have == p.data
}

/// Resolve all points in order even if an earlier head or point reference failed.
pub fn map_points(mine: Tables, points: &[RouteRecord], refs: &mut [[u64; 2]], ok: &mut c_int) {
    for (p, pair) in points.iter().zip(refs) {
        for (i, id) in pair.iter_mut().enumerate() {
            *id = route_runtime(mine, p.refs[i], p.flags, i as u32, ok);
        }
    }
}

/// Both prototype entries are aligned for the engine's copy constructors.
#[repr(align(16))]
struct Prototype<const N: usize>([u8; N]);

/// Supply a temporary, aligned point to X4's copying push, preserving its sub-point until the call returns.
pub fn push_point(vector: Address, p: &RouteRecord, ids: [u64; 2]) {
    let mut entry = Prototype([0; AGENT_WAYPOINT]);
    let mut sub = Prototype([0; ROUTE_SUBSIZE]);
    let first = ROUTE_SUBPOINT - POINT_STATE;
    let end = first + AGENT_WAYPOINT - POINT_TAIL;
    entry.0[POINT_REFERENCE..POINT_REFERENCE + 8].copy_from_slice(&ids[0].to_le_bytes());
    entry.0[POINT_STATE..ROUTE_SUBPOINT].copy_from_slice(&p.data[..first]);
    entry.0[POINT_TAIL..].copy_from_slice(&p.data[first..end]);
    if p.flags & ROUTE_SUB != 0 {
        let ptr = sub.0.as_ptr() as usize;
        entry.0[ROUTE_SUBPOINT..POINT_TAIL].copy_from_slice(&ptr.to_le_bytes());
        sub.0[POINT_REFERENCE..POINT_REFERENCE + 8].copy_from_slice(&ids[1].to_le_bytes());
        sub.0[POINT_STATE..].copy_from_slice(&p.data[end..]);
    }
    c_api::route_push_c(vector, entry.0.as_ptr());
}

/// Read both vectors before checking either length.
fn path_vectors(agent: Address) -> Option<[(usize, u64, u64); 2]> {
    Some([
        vector(agent.offset(AGENT_WAYPOINTS), AGENT_WAYPOINT)?,
        vector(agent.offset(AGENT_PENDING), AGENT_WAYPOINT)?,
    ])
}

/// Compare the two complete vectors in waypoint then pending order.
fn paths_equal(agent: Address, points: &[RouteRecord], n: [u16; 2], refs: &[[u64; 2]]) -> bool {
    let Some(v) = path_vectors(agent) else {
        return false;
    };
    if v[0].1 != u64::from(n[0]) || v[1].1 != u64::from(n[1]) {
        return false;
    }
    let mut k = 0;
    for ((begin, _, _), len) in v.into_iter().zip(n) {
        for i in 0..usize::from(len) {
            if !route_equal(begin.wrapping_add(i * AGENT_WAYPOINT), &points[k], refs[k]) {
                return false;
            }
            k += 1;
        }
    }
    true
}

/// Keep both vectors when equal. Otherwise let X4 handle registration and verify the result before the head.
fn restore_paths(
    agent: Address,
    points: &[RouteRecord],
    n: [u16; 2],
    refs: &[[u64; 2]],
) -> Result<(), &'static str> {
    path_vectors(agent).ok_or("vectors")?;
    if paths_equal(agent, points, n, refs) {
        return Ok(());
    }
    c_api::route_clear_c(agent.offset(AGENT_WAYPOINTS));
    c_api::route_clear_c(agent.offset(AGENT_PENDING));
    for (p, &ids) in points.iter().zip(refs) {
        let offset = if p.list == 0 { AGENT_WAYPOINTS } else { AGENT_PENDING };
        push_point(agent.offset(offset), p, ids);
    }
    if !paths_equal(agent, points, n, refs) {
        return Err("rebuilt");
    }
    c_api::route_rebuilt_c();
    Ok(())
}

/// Write all head fields, including the linear model's state word when present.
fn route_head(
    agent: Address,
    model: Option<Address>,
    h: &RouteRecord,
    ids: &[u64; ROUTE_REFS],
    forced: Option<u64>,
) {
    let mut changed = false;
    for (i, id) in ids[1..].iter().enumerate() {
        changed |= poke(agent.offset(c_api::route_id_at(i)), &id.to_le_bytes()) != 0;
    }
    // An explicit 0 clears a stale override; a head without the flag leaves it alone.
    if let Some(id) = forced {
        changed |= poke(agent.offset(AGENT_FORCED_REF), &id.to_le_bytes()) != 0;
    }
    for (i, &byte) in h.data[4..10].iter().enumerate() {
        changed |= poke(agent.offset(c_api::route_byte_at(i)), &[byte]) != 0;
    }
    changed |= poke(agent.offset(ROUTE_F70), &h.data[12..16]) != 0;
    if let Some(model) = model {
        changed |= poke(model.offset(linear::proposed::STATE_WORD), &ids[0].to_le_bytes()) != 0;
    }
    if changed {
        c_api::route_fixed_c();
    }
    c_api::route_applied_c();
}

/// Report the first failing route guard and include lengths on a failed readback.
fn route_shape(rows: &mut u32, key: u64, check: &str, n: [u16; 2]) {
    c_api::route_shape_c();
    sample(rows, "route side=joiner id=", key, |row| {
        row.append_text(" why=shape check=").append_text(check);
        if check == "rebuilt" {
            route_lengths(row, n);
        }
    });
}

/// The applied and pending counts in a ROUTE row.
fn route_lengths(row: &mut Row<'_>, n: [u16; 2]) {
    row.append_text(" waypoints=")
        .append_uint(u32::from(n[0]))
        .append_text(" pending=")
        .append_uint(u32::from(n[1]));
}

/// Restore only routes whose entire set of references can be mapped before the first vector change.
pub fn admit_route(s: Tables, mine: Tables) -> c_int {
    let mut rows = 0;
    let mut records = s.route();
    let mut refs = [[0u64; 2]; 2 * ROUTE_POINTS as usize];
    let source = "route side=session id=";
    while let Some((h, rest)) = records.split_first() {
        let n = [route_count(h, 0), route_count(h, 1)];
        let other = h.flags & ROUTE_OTHER != 0;
        let count = if other { 0 } else { usize::from(n[0]) + usize::from(n[1]) };
        let (points, tail) = rest.split_at(count);
        records = tail;
        let Some((runtime, object)) = lookup(mine, h.portable, &mut rows, source, c_api::route_missing_c)
        else {
            continue;
        };
        let agent = nav_agent(object);
        if agent.is_null() {
            route_shape(&mut rows, h.portable, "agent", n);
            continue;
        }
        let connections = points.iter().fold(0, |mask, p| mask | p.flags) & (ROUTE_CONN | ROUTE_SUB_CONN);
        if other || connections != 0 {
            c_api::route_other_c();
            sample(&mut rows, source, h.portable, |row| {
                row.append_text(" why=other flags=")
                    .append_hex(h.flags)
                    .append_text(" points=")
                    .append_hex(connections);
                route_lengths(row, n);
            });
            continue;
        }
        let mut ok = 1;
        // The forced reference in the joiner's IDs; never the ship itself.
        let forced = (h.flags & ROUTE_FORCED != 0).then(|| {
            let key =
                u64::from_ne_bytes(h.data[ROUTE_FORCE_AT..ROUTE_FORCE_AT + 8].try_into().expect("8 bytes"));
            route_runtime(mine, key, h.flags, ROUTE_FORCE_BIT, &mut ok)
        });
        if let Some(id) = forced
            && id != 0
            && id == runtime
        {
            ok = 0;
        }
        let mut ids = [0; ROUTE_REFS];
        for (i, id) in ids.iter_mut().enumerate() {
            *id = route_runtime(mine, h.refs[i], h.flags, i as u32, &mut ok);
        }
        map_points(mine, points, &mut refs, &mut ok);
        if ok == 0 {
            c_api::route_unmapped_c();
            sample(&mut rows, source, h.portable, |row| {
                row.append_text(" why=unmapped flags=").append_hex(h.flags).append_text(" refs=");
                for (i, &id) in h.refs.iter().enumerate() {
                    if i != 0 {
                        row.append_text("/");
                    }
                    row.append_hex_u64(id);
                }
            });
            continue;
        }
        let model = if h.flags & ROUTE_LINEAR != 0 {
            let Some(at) = pointer(agent.offset(AGENT_MODEL))
                .filter(|&at| pointer(at) == Some(image::address(FLIGHT_LINEAR)))
            else {
                route_shape(&mut rows, h.portable, "model", n);
                continue;
            };
            Some(at)
        } else {
            None
        };
        if let Err(check) = restore_paths(agent, points, n, &refs) {
            route_shape(&mut rows, h.portable, check, n);
            continue;
        }
        route_head(agent, model, h, &ids, forced);
    }
    1
}

/// First word that differed in slot and byte-offset order.
struct Difference {
    /// Read, write or own slot.
    role: u32,
    /// Byte offset within that slot.
    at: u32,
    /// Mapped value from the session.
    want: u32,
    /// Local value before any repair.
    own: u32,
}

/// Apply carried regions around the joiner's local data and restore all padding from that same slot.
fn slot_bytes(own: &[u8; PARAM_SPAN], b: &[u8; PARAM_SLOT]) -> [u8; PARAM_SPAN] {
    let mut want = *own;
    want[..PARAM_OBJECT].copy_from_slice(&b[..PARAM_OBJECT]);
    param_pad_copy(&mut want, Some(own));
    want[PARAM_VECTOR..PARAM_VECTOR + 16].copy_from_slice(&b[PARAMB_VECTOR..PARAMB_VECTOR + 16]);
    want[PARAM_TIME..PARAM_TIME + 8].copy_from_slice(&b[PARAMB_TIME..PARAMB_TIME + 8]);
    want[PARAM_TAIL..].copy_from_slice(&b[PARAMB_TAIL..PARAMB_TAIL + PARAM_TAIL_LEN]);
    want
}

/// Apply roles in order, preserving earlier writes and counts when a later slot is unreadable.
fn restore_slots(
    mine: Tables,
    agent: Address,
    r: &ParamRecord,
    (read, write): (u32, u32),
) -> Result<(bool, Option<Difference>), ()> {
    let (mut unmapped, mut first) = (false, None);
    for (role, b) in r.slot.iter().enumerate() {
        let role = role as u32;
        let slot = agent.offset(param_offset(role, read, write) as usize);
        let portable = word(b, PARAMB_ID);
        let mut own = [0; PARAM_SPAN];
        if !c_api::reader().read_into(slot, &mut own) {
            return Err(());
        }
        let mut want = slot_bytes(&own, b);
        let mut ok = 1;
        let id = route_runtime(mine, portable, r.flags, role, &mut ok);
        if ok != 0 {
            want[PARAM_ID..PARAM_ID + 8].copy_from_slice(&id.to_le_bytes());
        } else {
            unmapped = true;
        }
        if want == own {
            continue;
        }
        first.get_or_insert_with(|| {
            let at = want.iter().zip(own).position(|(&a, b)| a != b).expect("different slots") & !3;
            Difference {
                role,
                at: at as u32,
                want: u32::from_le_bytes(want[at..at + 4].try_into().expect("word")),
                own: u32::from_le_bytes(own[at..at + 4].try_into().expect("word")),
            }
        });
        if role == 2 && want[PARAM_TURN..PARAM_TURN + 12] != own[PARAM_TURN..PARAM_TURN + 12] {
            c_api::param_turn_c();
        }
        match role {
            0 => c_api::param_read_c(),
            1 => c_api::param_write_c(),
            _ => c_api::param_own_c(),
        }
        poke(slot, &want);
    }
    Ok((unmapped, first))
}

/// Write each PARAM record by role using the joiner's selectors read once at entry.
pub fn admit_param(s: Tables, mine: Tables) -> c_int {
    let mut rows = 0;
    let selectors = param_selectors();
    let source = "param side=session id=";
    let local = "param side=joiner id=";
    for r in s.param() {
        let Some((_, object)) = lookup(mine, r.portable, &mut rows, source, c_api::param_missing_c) else {
            continue;
        };
        let agent = nav_agent(object);
        let Some(indices) = selectors.filter(|_| !agent.is_null()) else {
            c_api::param_shape_c();
            sample(&mut rows, local, r.portable, |row| {
                row.append_text(" why=shape check=").append_text(if agent.is_null() {
                    "agent"
                } else {
                    "selectors"
                });
            });
            continue;
        };
        let Ok((unmapped, first)) = restore_slots(mine, agent, r, indices) else {
            c_api::param_shape_c();
            sample(&mut rows, local, r.portable, |row| {
                row.append_text(" why=shape check=slot");
            });
            continue;
        };
        if unmapped {
            c_api::param_unmapped_c();
            sample(&mut rows, source, r.portable, |row| {
                row.append_text(" why=unmapped flags=").append_hex(r.flags);
            });
        }
        if let Some(diff) = first {
            c_api::param_fixed_c();
            sample(&mut rows, local, r.portable, |row| {
                row.append_text(" why=values first=")
                    .append_ctext(c_api::param_role(diff.role))
                    .append_text("+")
                    .append_hex(diff.at)
                    .append_text(":")
                    .append_hex_digits(diff.want, 8)
                    .append_text("/")
                    .append_hex_digits(diff.own, 8);
            });
        }
        c_api::param_applied_c();
    }
    1
}

/// Copy three lanes of each vector, leaving w and the extra undock option alone.
fn dock_fields(controller: Address, r: &DockRecord) {
    use x4::data::{
        dock_movement_controller as dock, movement_controller, undock_movement_controller as undock,
    };
    let (vectors, animation, option, options) = if r.kind == UNDOCK_VTABLE {
        (8, undock::TRAFFIC_LEVEL, undock::VERTICAL_LAUNCH, 1)
    } else {
        (DOCK_VECTORS, dock::TRAFFIC_LEVEL, dock::VERTICAL_APPROACH, 2)
    };
    for (i, lanes) in r.xyz.chunks_exact(3).take(vectors).enumerate() {
        let bytes = slice(lanes.as_ptr().cast::<u8>(), 12);
        poke(controller.offset(dock_at(i as u32) as usize), bytes);
    }
    poke(controller.offset(movement_controller::START_TIME), &r.time.to_le_bytes());
    poke(controller.offset(animation), &r.animation.to_le_bytes());
    poke(controller.offset(option), &r.option[..options]);
}

/// Compare the complete DOCK record before writing any fields.
pub fn admit_dock(s: Tables, mine: Tables) -> c_int {
    let mut rows = 0;
    let source = "dock side=joiner id=";
    for r in s.dock() {
        let Some((_, object)) =
            lookup(mine, r.portable, &mut rows, "dock side=session id=", c_api::dock_missing_c)
        else {
            continue;
        };
        let controller = pointer(object.offset(CONTROLLER)).unwrap_or(Address::NULL);
        let kind = if controller.is_null() {
            0
        } else {
            c_api::reader()
                .read::<u64>(controller)
                .and_then(|vt| image::rva900_in(vt, x4::data::image::rva::END))
                .unwrap_or(0)
        };
        if kind != r.kind {
            c_api::dock_kind_c();
            sample(&mut rows, source, r.portable, |row| {
                row.append_text(" why=kind kind=").append_hex(r.kind).append_text("/").append_hex(kind);
            });
            continue;
        }
        let mut own = DockRecord { portable: r.portable, ..DockRecord::ZERO };
        if !dock_read(controller, object, kind, &mut own) {
            c_api::dock_shape_c();
            sample(&mut rows, source, r.portable, |row| {
                row.append_text(" why=shape");
            });
            continue;
        }
        if own.flags != r.flags
            || own.time != r.time
            || own.animation != r.animation
            || own.option != r.option
            || own.reserved != r.reserved
            || own.xyz != r.xyz
        {
            sample(&mut rows, source, r.portable, |row| {
                row.append_text(" why=values time=")
                    .append_hex64(r.time)
                    .append_text("/")
                    .append_hex64(own.time);
            });
            dock_fields(controller, r);
            c_api::dock_fixed_c();
        }
        c_api::dock_applied_c();
    }
    1
}
