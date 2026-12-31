//! Restore steering, solver blocks and spline models, then replace timed events by source and type.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::{c_int, slice, slice_mut};
use x4::data::{composite_spline, event_queue, event_queue_node, event_source};
use x4::global::Global;
use x4::{Address, image};

use super::super::agent_state::{AGENT_MODEL, AGENT_SOLVER, PSLOT_VTABLE, SPLINE_VTABLE, nav_agent};
use super::super::c_api::{self, Tables, poke};
use super::super::capture::flight_models::FLIGHT_NOMODEL;
use super::super::events_capture::{
    EVQ_COUNT, EVQ_LEFT, EVQT_KILLCHECK, TURRET_OFF_EVENT, TURRET_OFF_TURRET, evq_next, evqt_is_rebuilt,
    evqt_source_is_object,
};
use super::super::flight_read::AGENT_WAYPOINT;
use super::super::health_read::read_in_place;
use super::super::poses_restore::KEEP_LIVE_PARENT;
use super::super::records::*;
use super::super::shapes_flight::STEER_VTABLE;
use super::super::solver_capture::{
    FLIGHT_IMAGE, PCSV_AT, SOLVER_ACTIVE, SOLVER_HEAP, is_a_number, pcsv_controller,
};
use super::super::state;
use super::super::steer_capture::{
    AUTOPILOT, AUTOPILOT_TARGET, STEER_BEHAVIOURS, STEER_IDS_AT0, STEER_IDS_AT1, STEER_JOB, STEER_PATH,
    UNDK_DOCK, UNDK_VTABLE, note_class, steer_write, undk_write,
};
use super::super::steers_carry::{place, steer_class_of, steer_ranges};
use super::super::x4_needs::{
    COMPOSITE_BYTES, DEQUE_SPAN, DOCKP_VTABLE, EVQ_SOURCE, EVQT_BYTES, EVQT_TURRET_BYTES, MODEL_OWNER,
    SPLM_BLOCK, SPLM_DEQUE, SPLM_EMBEDDED,
};
use super::flight_routes::{
    PutError, Update, flight_agent, lookup, map_points, pointer, push_point, rebase_segment, route_equal,
    route_runtime, sample, vector,
};
use super::{add, runtime_of};

/// The largest set of distinct source and type pairs to remove.
pub const PAIRS: usize = 65536;
/// The sources of the pairs to remove before reposting (the admission's scratch, main thread).
pub static EVQT_SOURCES: Global<[usize; PAIRS]> = Global::new([0; PAIRS]);
/// The types of the pairs to remove, beside EVQT_SOURCES.
pub static EVQT_TYPES: Global<[u32; PAIRS]> = Global::new([0; PAIRS]);

/// A vtable's full relative address, including a partial failed read when the caller wants it.
fn relative(vt: usize) -> u64 {
    image::rva900(vt.wrapping_sub(image::base() as usize)) as u64
}

/// A solver or spline kind is reported only at or above the image base.
fn model_kind(vt: usize) -> u64 {
    if vt >= image::base() as usize { relative(vt) } else { 0 }
}

/// Compare every point after a fresh read of the steering path.
fn path_equal(path: Address, points: &[RouteRecord], refs: &[[u64; 2]]) -> bool {
    let Some((begin, n, _)) = vector(path, AGENT_WAYPOINT) else {
        return false;
    };
    n == points.len() as u64
        && points
            .iter()
            .enumerate()
            .all(|(i, p)| route_equal(begin.wrapping_add(i * AGENT_WAYPOINT), p, refs[i]))
}

/// A connected or uncarried path stays local. All other differing paths must pass readback.
fn steer_path(
    model: Address,
    r: &SteerRecord,
    points: &[RouteRecord],
    refs: &[[u64; 2]],
) -> Result<u32, &'static str> {
    if r.flags & STEER_POINTS != 0 || points.iter().any(|p| p.flags & (ROUTE_CONN | ROUTE_SUB_CONN) != 0) {
        return Ok(1);
    }
    let path = model.offset(STEER_PATH);
    vector(path, AGENT_WAYPOINT).ok_or("path")?;
    if !path_equal(path, points, refs) {
        c_api::route_clear_c(path);
        for (p, &ids) in points.iter().zip(refs) {
            push_point(path, p, ids);
        }
        if !path_equal(path, points, refs) {
            return Err("rebuilt");
        }
        c_api::steer_rebuilt_c();
    }
    Ok(0)
}

/// Apply one carried behaviour. None marks a local or incompatible behaviour for the diagnostic mask. `own` takes the
/// joiner's kind, `target` is the model's target by this PC's number (0 unmapped).
fn behaviour(model: Address, r: &SteerRecord, b: usize, target: u64, own: &mut u32) -> Option<bool> {
    let at = model.offset(STEER_BEHAVIOURS + size_of::<usize>() * b);
    let object = Address::new(c_api::reader().read::<usize>(at)?);
    let have = if object.is_null() { 0 } else { model_kind(c_api::reader().read::<usize>(object)?) as u32 };
    *own = have;
    if have != r.behaviour[b] || r.flags & (STEER_UNCARRIED0 << b) != 0 {
        return (have == 0 && r.behaviour[b] == 0).then_some(false);
    }
    if object.is_null() {
        return Some(false);
    }
    let class = steer_class_of(have)?;
    let ranges = &class.r[..class.n as usize];
    let mut state = r.state[b];
    if have == AUTOPILOT {
        let at = usize::try_from(place(ranges, AUTOPILOT_TARGET)).expect("a carried field");
        let id = if state[at..at + 8] == [0; 8] { 0 } else { target };
        state[at..at + 8].copy_from_slice(&id.to_ne_bytes());
    }
    Some(steer_write(object, ranges, &state) != 0)
}

/// Restore the model ranges, then its two IDs and behaviours.
fn steer_state(model: Address, r: &SteerRecord, ids: Option<[u64; 2]>, mut other: u32, rows: &mut u32) {
    let mut changed = steer_write(model, steer_ranges(), &r.model) != 0;
    let source = "steer side=session id=";
    if let Some(ids) = ids {
        changed |= poke(model.offset(STEER_IDS_AT0), &ids[0].to_le_bytes()) != 0;
        changed |= poke(model.offset(STEER_IDS_AT1), &ids[1].to_le_bytes()) != 0;
    } else {
        c_api::steer_unmapped_c();
        sample(rows, source, r.portable, |row| {
            row.append_text(" why=unmapped check=ids flags=").append_hex(r.flags);
        });
    }
    let mut own = [0u32; 2];
    for (b, own) in own.iter_mut().enumerate() {
        match behaviour(model, r, b, ids.map_or(0, |ids| ids[0]), own) {
            Some(fixed) => changed |= fixed,
            None => other |= 2 << b,
        }
    }
    if other != 0 {
        for (b, &vtable) in r.behaviour.iter().enumerate() {
            if other & (2 << b) != 0 {
                note_class(vtable);
            }
        }
        c_api::steer_other_c();
        sample(rows, source, r.portable, |row| {
            row.append_text(" why=other what=")
                .append_hex(other)
                .append_text(" flags=")
                .append_hex(r.flags)
                .append_text(" behaviours=")
                .append_hex(r.behaviour[0])
                .append_text("/")
                .append_hex(r.behaviour[1])
                .append_text(" points=")
                .append_uint(u32::from(r.points))
                .append_text(" joiner=")
                .append_hex(own[0])
                .append_text("/")
                .append_hex(own[1]);
        });
    }
    if r.flags & STEER_JOB != 0 {
        c_api::steer_job_c();
        sample(rows, source, r.portable, |row| {
            row.append_text(" why=job");
        });
    }
    if changed {
        c_api::steer_fixed_c();
    }
    c_api::steer_applied_c();
}

/// Sample a shape refusal at the precise failing stage.
fn steer_shape(rows: &mut u32, r: &SteerRecord, check: &str) {
    c_api::steer_shape_c();
    sample(rows, "steer side=joiner id=", r.portable, |row| {
        row.append_text(" why=shape check=").append_text(check);
        if check == "rebuilt" {
            row.append_text(" points=").append_uint(u32::from(r.points));
        }
    });
}

/// Require a model of the session's kind owned by the joiner's Agent.
fn steering_model(object: Address, r: &SteerRecord, rows: &mut u32) -> Option<Address> {
    let agent = nav_agent(object);
    let model = if agent.is_null() { None } else { pointer(agent.offset(AGENT_MODEL)) };
    let Some(model) = model else {
        steer_shape(rows, r, "agent");
        return None;
    };
    let mut vt = 0usize;
    if !read_in_place(c_api::reader(), model, &mut vt) || vt != image::address(r.kind).value() {
        c_api::steer_kind_c();
        sample(rows, "steer side=joiner id=", r.portable, |row| {
            row.append_text(" why=kind kind=")
                .append_hex(r.kind)
                .append_text("/")
                .append_hex_u64(if vt == 0 { 0 } else { relative(vt) });
        });
        return None;
    }
    if pointer(model.offset(MODEL_OWNER)) != Some(agent) {
        steer_shape(rows, r, "owner");
        return None;
    }
    Some(model)
}

/// Models that steered at somebody without a name and steer at nobody since, put while the game runs (`names`).
pub static NOBODY: AtomicU64 = AtomicU64::new(0);

/// Whether the target and its container in a record with these `flags` go in by their names. `is_put`: the record is of a ship that is
/// told while the game runs, and the PC that told it takes it in, too.
///
/// A target that is gone, or that only the teller has, has no name. The others left what stood there, so they never became alike: at
/// the teller the model steered at the one that was gone, on the others at nobody, after every put (MEASURED, walk50f-meet-b: ship
/// 8de52, seven puts, both flags at one PC and none at the other, and the sector opened as it was in 1,520). That is no difference
/// of our books alone: X4 compares the target it is given next with the one that stands there and begins its way anew where they
/// differ (READING, 0xec5170). So then the model steers at nobody, on every PC. In a join nobody's model is touched: the host does
/// not take in what it told.
const fn names(flags: u32, is_put: bool) -> [bool; 2] {
    [!is_put || flags & 1 == 0, !is_put || flags & 3 == 0]
}

#[test]
fn a_target_without_a_name_is_nobody_once_it_is_put() {
    assert!([0, 1, 2, 3].iter().all(|&flags| names(flags, false) == [true; 2]), "a join leaves it");
    assert_eq!(
        [0, 1, 2, 3].map(|flags| names(flags, true)),
        [[true; 2], [false; 2], [true, false], [false; 2]]
    );
    assert_eq!(names(STEER_JOB, true), [true; 2]);
}

/// The two IDs of `r` by this PC's numbers, 0: nobody. None: one is not here, and both stay as they are.
fn steer_ids(mine: Tables, r: &SteerRecord) -> Option<[u64; 2]> {
    let names = names(r.flags, state::JOIN_WORLD_NARROW.get() != 0);
    if names != [true; 2] {
        NOBODY.fetch_add(1, Relaxed);
    }
    let mut ok = 1;
    let mut id = |slot: usize| {
        if names[slot] { route_runtime(mine, r.refs[slot], r.flags, slot as u32, &mut ok) } else { 0 }
    };
    let ids = [id(0), id(1)];
    (ok != 0).then_some(ids)
}

/// A missing point reference rejects the model. A missing model ID leaves both IDs local.
pub fn admit_steer(s: Tables, mine: Tables) -> c_int {
    c_api::steer_class_reset_c();
    let mut rows = 0;
    let mut refs = [[0u64; 2]; ROUTE_POINTS as usize];
    let mut rest = s.steerpt();
    let source = "steer side=session id=";
    for r in s.steer() {
        while rest.first().is_some_and(|p| p.portable < r.portable) {
            rest = &rest[1..];
        }
        let n = if r.flags & STEER_POINTS != 0 { 0 } else { usize::from(r.points) };
        let Some((_, object)) = lookup(mine, r.portable, &mut rows, source, c_api::steer_missing_c) else {
            continue;
        };
        let Some(model) = steering_model(object, r, &mut rows) else {
            continue;
        };
        let ids = steer_ids(mine, r);
        let points = &rest[..n];
        let mut ok = 1;
        map_points(mine, points, &mut refs, &mut ok);
        if ok == 0 {
            c_api::steer_unmapped_c();
            sample(&mut rows, source, r.portable, |row| {
                row.append_text(" why=unmapped check=points points=").append_uint(n as u32);
            });
            continue;
        }
        match steer_path(model, r, points, &refs) {
            Ok(other) => steer_state(model, r, ids, other, &mut rows),
            Err(check) => steer_shape(&mut rows, r, check),
        }
    }
    1
}

/// Whether this PC's map knows every place of X4 the record names. X4 calls through them at the first step, so a record
/// with one it does not know is refused whole; counted.
fn places_known(r: &SolverRecord) -> bool {
    let is_known = r.flags & SOLVER_UNKNOWN == 0
        && r.pointer[..r.pointers as usize].iter().all(|&entry| {
            let at = (entry >> 1) as usize * 8;
            entry & 1 == 0 || image::mapped(listed(r, at) as u32)
        });
    if !is_known {
        c_api::solver_unknown_c();
    }
    is_known
}

/// Whether the record names X4's tables as `own` does, the joiner's own block: the same table at every place, and no place
/// more or less. X4 sets them when it makes a solver and never again, the same in each. That the map knows a number is not
/// enough: it knows every place in X4's code, so another program's may lie in it. Where X4 keeps numbers there is no table.
fn tables_alike(r: &SolverRecord, own: &[u8]) -> bool {
    let x4s = image::base() as u64..image::p(FLIGHT_IMAGE) as u64;
    let told = r.pointer[..r.pointers as usize].iter().filter(|&&entry| entry & 1 != 0).map(|&entry| {
        let at = (entry >> 1) as usize * 8;
        (at, image::address(listed(r, at) as u32).value() as u64)
    });
    let here = own.chunks_exact(8).enumerate().map(|(word, bytes)| {
        (word * 8, u64::from_le_bytes(bytes.try_into().expect("solver word")))
    });
    told.eq(here.filter(|(at, q)| x4s.contains(q) && !is_a_number(at / 8)))
}

/// The listed word of a record at `at`.
fn listed(r: &SolverRecord, at: usize) -> u64 {
    u64::from_le_bytes(r.data[at..at + 8].try_into().expect("solver pointer"))
}

/// Keep this process's heap words, then relocate listed words from the original snapshot, X4's by their 9.00 RVAs. Whether
/// anything was written; None: refused whole and counted, the tables are not the joiner's own (`tables_alike`).
fn write_solver(r: &SolverRecord, solver: Address, version: u32) -> Option<bool> {
    let (bytes, own) = c_api::solver_buffers();
    if !c_api::reader().read_into(solver, own) || !tables_alike(r, own) {
        c_api::solver_unknown_c();
        return None;
    }
    bytes.copy_from_slice(&r.data);
    for (word, local) in bytes.chunks_exact_mut(8).zip(own.chunks_exact(8)) {
        let q = u64::from_le_bytes(word[..].try_into().expect("solver word"));
        let heap = if version >= 12 {
            q == SOLVER_HEAP
        } else {
            (0x1_0000_0000..0x8000_0000_0000).contains(&q) && q & 7 == 0
        };
        if heap {
            word.copy_from_slice(local);
            c_api::solver_heap_c();
        }
    }
    for &entry in &r.pointer[..r.pointers as usize] {
        let at = (entry >> 1) as usize * 8;
        let q = listed(r, at);
        let pointer = if entry & 1 != 0 {
            image::address(q as u32).value() as u64
        } else {
            q.wrapping_add(solver.value() as u64)
        };
        bytes[at..at + 8].copy_from_slice(&pointer.to_le_bytes());
    }
    Some(poke(solver, bytes) != 0)
}

/// Prepare a missing solver through the engine and reread its pointer from the Agent.
fn prepare_solver(agent: Address, r: &SolverRecord) -> Result<Address, &'static str> {
    if agent.is_null() {
        return Err("agent");
    }
    if r.flags & SOLVER_OVERFLOW != 0 {
        return Err("record");
    }
    let at = agent.offset(AGENT_SOLVER);
    let existing = c_api::reader().read::<usize>(at).ok_or("record")?;
    if !places_known(r) {
        return Err("place");
    }
    if existing != 0 {
        return Ok(Address::new(existing));
    }
    if c_api::solver_prepare_c(agent).is_null() {
        return Err("prepare");
    }
    let solver = pointer(at).ok_or("prepare")?;
    c_api::solver_created_c();
    Ok(solver)
}

/// Restore the solver even for a model kind mismatch and schedule active models for the T+1 probe.
pub fn admit_solver(s: Tables, mine: Tables) -> c_int {
    let mut rows = 0;
    let source = "solver side=session id=";
    let local = "solver side=joiner id=";
    for r in s.solver() {
        let Some((runtime, object)) = lookup(mine, r.portable, &mut rows, source, c_api::solver_missing_c)
        else {
            continue;
        };
        let agent = nav_agent(object);
        let written = prepare_solver(agent, r)
            .and_then(|solver| write_solver(r, solver, s.version()).ok_or("table"));
        let is_written = match written {
            Ok(is_written) => is_written,
            Err(check) => {
                c_api::solver_shape_c();
                sample(&mut rows, local, r.portable, |row| {
                    row.append_text(" why=shape check=").append_text(check);
                });
                continue;
            }
        };
        let mut vt = 0usize;
        // no flight model on either side (a docked ship) is the same kind
        let read = c_api::reader()
            .read::<usize>(agent.offset(AGENT_MODEL))
            .is_some_and(|model| model == 0 || read_in_place(c_api::reader(), Address::new(model), &mut vt));
        let session = if r.kind == FLIGHT_NOMODEL { 0 } else { image::address(r.kind).value() };
        if !read || vt != session {
            c_api::solver_kind_c();
            sample(&mut rows, local, r.portable, |row| {
                row.append_text(" why=kind kind=")
                    .append_hex(r.kind)
                    .append_text("/")
                    .append_hex_u64(model_kind(vt));
            });
        }
        if is_written {
            c_api::solver_fixed_c();
        }
        c_api::solver_applied_c();
        if r.flags & SOLVER_ACTIVE != 0 {
            c_api::t1x_add(runtime, r.portable);
        }
    }
    1
}

/// Apply the same solver restoration to the joiner's player controllers when enabled.
pub fn admit_pcsv(s: Tables, mine: Tables) {
    c_api::pcsv_reset_c();
    if c_api::pcsv_on_c() == 0 {
        return;
    }
    let mut rows = 0;
    for r in s.pcsv() {
        let controller = pcsv_controller(c_api::object(runtime_of(mine, r.portable)));
        if controller.is_null() {
            c_api::pcsv_missing_c();
        } else if r.flags & SOLVER_OVERFLOW != 0 || r.kind != PSLOT_VTABLE {
            c_api::pcsv_shape_c();
        } else if !places_known(r) {
            c_api::pcsv_shape_c();
            sample(&mut rows, "pcsv side=joiner id=", r.portable, |row| {
                row.append_text(" why=shape check=place");
            });
        } else {
            match write_solver(r, controller.offset(PCSV_AT), s.version()) {
                Some(true) => c_api::pcsv_written_c(),
                Some(false) => c_api::pcsv_equal_c(),
                None => {
                    c_api::pcsv_shape_c();
                    sample(&mut rows, "pcsv side=joiner id=", r.portable, |row| {
                        row.append_text(" why=shape check=table");
                    });
                }
            }
        }
    }
}

/// Gather one embedded or deque spline by list, upper index and block index.
fn gather(
    records: &[SplineRecord],
    list: u32,
    element: u32,
    segments: u32,
    pairs: u32,
) -> (&'static mut [u8], &'static mut [u8]) {
    let (segs, data) = c_api::splm_buffers(segments, pairs);
    let mut copied = 0;
    for x in records.iter().filter(|x| x.index >> 16 == element) {
        let index = (x.index & 0xffff) as usize;
        if x.part == list * 2 && copied < segments {
            let start = index * FLIGHT_SEGMENT;
            rebase_segment(&mut segs[start..start + FLIGHT_SEGMENT], &x.data);
            copied += 1;
        } else if x.part == list * 2 + 1 {
            let start = index * FLIGHT_PAIRS_PER as usize * 8;
            let used = data.len().saturating_sub(start).min(FLIGHT_PAIRS_PER as usize * 8);
            if used != 0 {
                data[start..start + used].copy_from_slice(&x.data[..used]);
            }
        }
    }
    (segs, data)
}

/// Obtain zero-filled storage that the engine can later release.
fn allocate(bytes: usize) -> Result<Address, PutError> {
    let at = c_api::flight_alloc(bytes);
    if at.is_null() {
        return Err(PutError::Alloc);
    }
    slice_mut(at.as_c(), bytes).fill(0);
    Ok(at)
}

/// A nonempty vector owns a buffer whose capacity equals its length.
fn spline_vector(at: Address, buffer: Option<Address>, data: &[u8]) {
    if let Some(begin) = buffer {
        slice_mut(begin.as_c(), data.len()).copy_from_slice(data);
        let end = begin.value().wrapping_add(data.len());
        at.store_plain([begin.value(), end, end]);
    }
}

/// Allocate both buffers before installing the local vtable and filling the new heap spline.
fn build_spline(entry: &SplmeRecord, records: &[SplineRecord]) -> Result<Address, PutError> {
    let spline = allocate(COMPOSITE_BYTES)?;
    let (segs, pairs) = gather(records, 2 + entry.list, entry.index, entry.segments, entry.pairs);
    let seg_buf = (!segs.is_empty()).then(|| allocate(segs.len())).transpose()?;
    let pair_buf = (!pairs.is_empty()).then(|| allocate(pairs.len())).transpose()?;
    slice_mut(spline.as_c(), COMPOSITE_BYTES).copy_from_slice(&entry.spline);
    spline.store_plain(image::address(composite_spline::global::VTABLE.rva).value());
    spline_vector(spline.offset(composite_spline::proposed::SEGMENTS), seg_buf, segs);
    spline_vector(spline.offset(composite_spline::proposed::PAIRS), pair_buf, pairs);
    Ok(spline)
}

/// Restore the carried runs between local fields, retaining the capture's skip table order.
fn carried_state(model: Address, r: &SplmRecord) -> bool {
    let (mut start, mut changed) = (0, false);
    for (end, len) in c_api::spline_skips().chain([(SPLM_BYTES, 0)]) {
        if end > start {
            changed |= poke(model.offset(start), &r.model[start..end]) != 0;
        }
        start = end + len;
    }
    changed
}

/// Read the deque map and allocate a larger power of two only when the current map cannot serve.
fn deque_map(deque: Address, n: u32) -> Result<(Address, u64), PutError> {
    let d = c_api::reader().read::<[u64; 5]>(deque).ok_or(PutError::Shape)?;
    if d[1] != 0 && d[2] > u64::from(n) && d[2].is_power_of_two() {
        return Ok((Address::new(d[1] as usize), d[2]));
    }
    let size = (u64::from(n) + 1).next_power_of_two().max(8);
    Ok((allocate(size as usize * size_of::<usize>())?, size))
}

/// Publish the deque head after installing all entries. On error the partial block writes remain.
fn fill_deque(
    deque: Address,
    list: u32,
    n: u32,
    entries: &[SplmeRecord],
    records: &[SplineRecord],
) -> Result<(), PutError> {
    let (map, size) = deque_map(deque, n)?;
    for k in 0..n {
        let x = entries.iter().find(|x| x.list == list && x.index == k).ok_or(PutError::Shape)?;
        let slot = map.offset(k as usize * size_of::<usize>());
        let at = c_api::reader().read::<usize>(slot).ok_or(PutError::Shape)?;
        let block = if at == 0 { allocate(SPLM_BLOCK)? } else { Address::new(at) };
        let spline = if x.flags & SPLME_SPLINE != 0 { build_spline(x, records)? } else { Address::NULL };
        let mut entry = x.entry;
        entry[..8].copy_from_slice(&spline.value().to_le_bytes());
        poke(block, &entry);
        poke(slot, &block.value().to_le_bytes());
        c_api::splm_entries_c();
    }
    let head = [map.value() as u64, size, 0, u64::from(n)];
    let bytes = slice(head.as_ptr().cast::<u8>(), core::mem::size_of_val(&head));
    poke(deque.offset(size_of::<u64>()), bytes);
    Ok(())
}

/// Count a shape or allocation refusal. Embedded failures also report which spline failed.
fn rebuild_error(error: PutError) -> &'static str {
    match error {
        PutError::Alloc => {
            c_api::splm_alloc_c();
            "alloc"
        }
        PutError::Shape => {
            c_api::splm_shape_c();
            "spline"
        }
    }
}

/// Restore both embedded splines before either deque, stopping at the first failure.
fn rebuild(
    model: Address,
    r: &SplmRecord,
    entries: &[SplmeRecord],
    records: &[SplineRecord],
    rows: &mut u32,
) -> Option<bool> {
    let mut update = Update { changed: carried_state(model, r), ..Update::default() };
    for list in 0..2 {
        let cs = model.offset(SPLM_EMBEDDED + list * COMPOSITE_BYTES);
        let (segments, pairs) = gather(records, list as u32, 0, r.segments[list], r.pairs[list]);
        let result = update.put(cs.offset(composite_spline::proposed::SEGMENTS), FLIGHT_SEGMENT, segments);
        let at = cs.offset(composite_spline::proposed::PAIRS);
        if let Err(error) = result.and_then(|()| update.put(at, 8, pairs)) {
            let why = rebuild_error(error);
            sample(rows, "splm side=joiner id=", r.portable, |row| {
                row.append_text(" why=").append_text(why).append_text(" spline=").append_uint(list as u32);
            });
            return None;
        }
    }
    for (list, &n) in r.entries.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let deque = model.offset(SPLM_DEQUE + list * DEQUE_SPAN);
        if let Err(error) = fill_deque(deque, list as u32, n, entries, records) {
            rebuild_error(error);
            return None;
        }
        update.changed = true;
    }
    Some(update.changed)
}

/// Check the model kind and require two readable, empty deques before any writes.
fn spline_model(object: Address, key: u64, rows: &mut u32) -> Option<Address> {
    let mut vt = 0usize;
    let model = flight_agent(object).map_or(Address::NULL, |(_, model)| model);
    let local = "splm side=joiner id=";
    if model.is_null()
        || !read_in_place(c_api::reader(), model, &mut vt)
        || vt != image::address(SPLINE_VTABLE).value()
    {
        c_api::splm_kind_c();
        sample(rows, local, key, |row| {
            row.append_text(" why=kind kind=").append_hex_u64(model_kind(vt));
        });
        return None;
    }
    let mut own = [0; 2];
    let deque = model.offset(SPLM_DEQUE);
    if !c_api::splm_deque(deque, &mut own[0])
        || !c_api::splm_deque(deque.offset(DEQUE_SPAN), &mut own[1])
        || own != [0, 0]
    {
        c_api::splm_shape_c();
        sample(rows, local, key, |row| {
            row.append_text(" why=route entries=").append_uint(own[0]).append_text("/").append_uint(own[1]);
        });
        return None;
    }
    Some(model)
}

/// Consume each model's contiguous entry and spline runs even when the model cannot be applied.
pub fn admit_splm(s: Tables, mine: Tables) -> c_int {
    let (mut entries, mut records) = (s.splme(), s.splmseg());
    let mut rows = 0;
    let source = "splm side=session id=";
    for r in s.splm() {
        let key = r.portable;
        let ne = entries.iter().take_while(|x| x.portable == key).count();
        let ng = records.iter().take_while(|x| x.portable == key).count();
        let (e, rest) = entries.split_at(ne);
        entries = rest;
        let (g, rest) = records.split_at(ng);
        records = rest;
        if r.flags & (SPLM_UNCARRIED | SPLM_REQUESTS) != 0 {
            let uncarried = r.flags & SPLM_UNCARRIED != 0;
            c_api::splm_other_c();
            sample(&mut rows, source, key, |row| {
                row.append_text(" why=")
                    .append_text(if uncarried { "uncarried" } else { "requests" })
                    .append_text(" requests=")
                    .append_uint(r.requests);
            });
            if uncarried {
                continue;
            }
        }
        let runtime = runtime_of(mine, key);
        let object = c_api::object(runtime);
        if object.is_null() {
            c_api::splm_missing_c();
            sample(&mut rows, source, key, |row| {
                row.append_text(" why=missing");
            });
            continue;
        }
        let Some(model) = spline_model(object, key, &mut rows) else {
            continue;
        };
        let Some(changed) = rebuild(model, r, e, g, &mut rows) else {
            sample(&mut rows, "splm side=joiner id=", key, |row| {
                row.append_text(" why=rebuild");
            });
            continue;
        };
        c_api::splm_applied_c();
        if changed {
            c_api::splm_fixed_c();
        }
        c_api::t1x_add(runtime, key);
    }
    1
}

/// Read an event source's queue without touching its runtime ID.
fn source_queue(node: Address) -> Option<(Address, u64, Address)> {
    let source = pointer(node.offset(EVQ_SOURCE))?;
    let queue = pointer(source.offset(event_source::QUEUE))?;
    let count = c_api::reader().read::<u64>(queue.offset(event_queue::COUNT))?;
    let first = c_api::reader().read::<usize>(queue.offset(event_queue::FIRST))?;
    Some((source, count, Address::new(first)))
}

/// Read just the event pointer and vtable. The class is zero for a vtable outside the image.
fn queued_class(node: Address) -> Option<u32> {
    let event = pointer(node.offset(event_queue_node::EVENT))?;
    let vt = c_api::reader().read::<usize>(event)?;
    let rva = model_kind(vt);
    Some(if rva < u64::from(x4::data::image::rva::END) { rva as u32 } else { 0 })
}

/// Unique removals in the order of first encounter across the joiner's queues.
struct Removals {
    /// The original C main-thread scratch for source addresses.
    sources: &'static mut [usize],
    /// Event type paired with each source.
    types: &'static mut [u32],
    /// Length shared by both lists.
    len: usize,
}

impl Removals {
    /// Collect eligible types, retaining a resource area's own KillCheck events.
    fn collect_queue(&mut self, source: Address, count: u64, mut event: Address) {
        for _ in 0..count.min(4096) {
            if event.is_null() || self.len == PAIRS {
                break;
            }
            let Some(class) = queued_class(event) else {
                break;
            };
            let id = c_api::evqt_type(class);
            if evqt_is_rebuilt(class)
                && id != 0
                && (class != EVQT_KILLCHECK || evqt_source_is_object(source))
                && !(0..self.len).any(|i| self.sources[i] == source.value() && self.types[i] == id)
            {
                self.sources[self.len] = source.value();
                self.types[self.len] = id;
                self.len += 1;
            }
            event = evq_next(event);
        }
    }

    /// Advance after every attempted source, including a failed queue read and the final iteration.
    fn collect(&mut self) {
        let Some(count) = c_api::reader().read::<u64>(c_api::evq_at(EVQ_COUNT)) else {
            return;
        };
        if count == 0 {
            return;
        }
        let Some(mut node) = pointer(c_api::evq_at(EVQ_LEFT)) else {
            return;
        };
        for _ in 0..count.min(200_000) {
            if node.is_null() || self.len == PAIRS {
                break;
            }
            if let Some((source, n, first)) = source_queue(node) {
                self.collect_queue(source, n, first);
            }
            node = evq_next(node);
        }
    }

    /// Defer all removals until iteration has finished.
    fn remove(&self) {
        for i in 0..self.len {
            c_api::evqt_remove_c(Address::new(self.sources[i]), self.types[i] as c_int, -1.0);
            c_api::evqt_removed_c();
        }
    }
}

/// A runtime-only record cannot refer to an object that has a portable key on the joiner.
fn event_object(mine: Tables, r: &EvqtRecord) -> Option<Address> {
    if r.flags & EVQT_UNMAPPED != 0 {
        return None;
    }
    let by_runtime = r.flags & EVQT_RUNTIME != 0;
    let runtime = if by_runtime { r.portable } else { runtime_of(mine, r.portable) };
    let object = c_api::object(runtime);
    if object.is_null() || (by_runtime && c_api::portable_key(r.portable) != 0) {
        return None;
    }
    Some(object)
}

/// Whether an object hangs under a ship, at most 16 parents up.
fn hangs_under(object: Address, ship: Address) -> bool {
    let mut up = object;
    for _ in 0..16 {
        if up.is_null() || up == ship {
            break;
        }
        up = pointer(up.offset(KEEP_LIVE_PARENT)).unwrap_or(Address::NULL);
    }
    object != ship && up == ship
}

/// The runtime ID of the turret a TurretDeactivatedEvent of this ship is about, if the joiner has it: the
/// PAYLOAD record of the event's time and place whose turret hangs under the ship (the turrets of two ships can
/// fold in at the same time and place).
fn event_turret(s: Tables, mine: Tables, r: &EvqtRecord, ship: Address) -> Option<u64> {
    let same = |p: &&EvqtRecord| {
        p.flags & EVQT_PAYLOAD != 0 && p.cls == r.cls && p.time == r.time && p.index == r.index
    };
    s.evqt().iter().filter(same).find_map(|p| {
        let turret = event_object(mine, p).filter(|&t| hangs_under(t, ship))?;
        c_api::reader().read::<u64>(turret.offset(8)).filter(|&runtime| runtime != 0)
    })
}

/// Remove rebuilt types, then post the session's events in original order with their exact time bits.
pub fn admit_evqt(s: Tables, mine: Tables) {
    let (sources, types) = c_api::evqt_buffers();
    let mut removals = Removals { sources, types, len: 0 };
    removals.collect();
    removals.remove();
    for r in s.evqt() {
        if r.flags & EVQT_PAYLOAD != 0 {
            continue;
        }
        if !evqt_is_rebuilt(r.cls) || r.event_type == 0 {
            c_api::evqt_other_c();
            continue;
        }
        let folded = r.cls == TURRET_OFF_EVENT;
        let named = event_object(mine, r).and_then(|object| {
            let turret = if folded { event_turret(s, mine, r, object)? } else { 0 };
            Some((object, turret))
        });
        let Some((object, turret)) = named else {
            c_api::evqt_missing_c();
            continue;
        };
        let event = c_api::flight_alloc(if folded { EVQT_TURRET_BYTES } else { EVQT_BYTES });
        if event.is_null() {
            c_api::evqt_alloc_c();
            continue;
        }
        event.store_plain([image::address(r.cls).value(), 0, 0]);
        if folded {
            event.offset(TURRET_OFF_TURRET).store_plain(turret);
        }
        c_api::evqt_post_c(object, event, f64::from_bits(r.time), 0);
        c_api::evqt_posted_c();
    }
}

/// Resolve a docking or undocking path only after checking the object, agent and both vtables.
fn path_behaviour(mine: Tables, key: u64, vtable: u32) -> Option<Address> {
    let object = c_api::object(runtime_of(mine, key));
    if object.is_null() {
        return None;
    }
    let agent = nav_agent(object);
    if agent.is_null() {
        return None;
    }
    let model = pointer(agent.offset(AGENT_MODEL))?;
    if pointer(model)? != image::address(STEER_VTABLE) {
        return None;
    }
    let active = pointer(model.offset(STEER_BEHAVIOURS))?;
    (pointer(active)? == image::address(vtable)).then_some(active)
}

/// Restore both path classes after steering and count their outcomes separately.
pub fn admit_undk(session: Tables, mine: Tables) {
    c_api::undk_unmapped.set(0);
    c_api::undk_missing.set(0);
    c_api::undk_equal.set(0);
    c_api::undk_written.set(0);
    c_api::dockp_unmapped.set(0);
    c_api::dockp_missing.set(0);
    c_api::dockp_equal.set(0);
    c_api::dockp_written.set(0);
    for i in 0..session.undk_count() {
        let record = session.undk(i);
        let dock = record.flags & UNDK_DOCK != 0;
        let (enabled, vtable) =
            if dock { (c_api::dockp_on.get(), DOCKP_VTABLE) } else { (c_api::undk_on.get(), UNDK_VTABLE) };
        if enabled == 0 {
            continue;
        }
        let outcome = path_behaviour(mine, record.portable, vtable).map(|at| undk_write(at, &record, mine));
        let counter = match (dock, outcome) {
            (true, None) => &c_api::dockp_missing,
            (true, Some(..0)) => &c_api::dockp_unmapped,
            (true, Some(0)) => &c_api::dockp_equal,
            (true, Some(_)) => &c_api::dockp_written,
            (false, None) => &c_api::undk_missing,
            (false, Some(..0)) => &c_api::undk_unmapped,
            (false, Some(0)) => &c_api::undk_equal,
            (false, Some(_)) => &c_api::undk_written,
        };
        add(counter);
    }
}
