//! The join's event savers (session/join/join_world/events.h): JOBE (the job engine's schedule at T and the
//! job hold during the joiner's load imports), EVQ (the census of the events waiting in their sources), EVQT
//! (every waiting event as a record, with an NPC created event's NPC and an animation tick's listener as
//! PAYLOAD records beside it) and ANIT's listener list. Every X4 read goes through the join's reader. Kept C,
//! reached by import: the synthetic object, job switch and schedule pointers,
//! the class's type ID (tests replace it), the listener table reads (LSTN), the Path order walk (PORD) and
//! every counter (the JOIN status row reads them by name).
use x4::Address;
use x4::Row;
use x4::c::*;
use x4::image::{self, IMAGE_SPAN};

use super::c_api::{self, Tables};
use super::nav_capture::nav_key;
use super::objects_reset::BAYS_VT;
use super::records::*;
use super::x4_needs::LSTN_TABLE;

/// JOBE bits: the engine enabled (C's JOIN_JOBE_ENABLED) ...
pub const JOBE_ENABLED: u32 = 1;
/// ... running (JOIN_JOBE_RUNNING) ...
pub const JOBE_RUNNING: u32 = 2;
/// ... and the global job switch on (JOIN_JOBE_GATE).
pub const JOBE_GATE: u32 = 4;
/// U::JobEngine *, a 0x68-byte object (C's JOIN_JOBE_ENGINE).
pub const JOBE_ENGINE: u32 = 0x6cf_2300;
/// The job engine's vtable (C's JOIN_JOBE_VT).
pub const JOBE_VT: u32 = 0x2c4_9ae0;
/// The event source schedule's tree root (C's JOIN_EVQ_ROOT) ...
pub const EVQ_ROOT: u32 = 0x2f6_a9c8;
/// ... its leftmost node (C's JOIN_EVQ_LEFT) ...
pub const EVQ_LEFT: u32 = 0x2f6_a9e0;
/// ... and its count (C's JOIN_EVQ_COUNT).
pub const EVQ_COUNT: u32 = 0x2f6_a9e8;
/// The most EVQT records one capture writes (C's JOIN_EVQT_MAX).
pub const EVQT_MAX: u32 = 400_000;
/// U::KillCheckEvent (C's JOIN_EVQT_KILLCHECK).
pub const EVQT_KILLCHECK: u32 = 0x2a3_6518;
/// The classes the joiner rebuilds (C's join_evqt_rebuilt): UpdateEngineParametersEvent, UpdateBuildEvent,
/// UpdateTradeOffersEvent, KillCheckEvent (a load schedules its own of these), TurretDeactivatedEvent (in no save),
/// CooldownFinishedEvent (a load works it out from another heat).
const EVQT_REBUILT: [u32; 6] =
    [0x2ba_f650, 0x2ac_1710, 0x2ac_17b8, EVQT_KILLCHECK, TURRET_OFF_EVENT, 0x2b8_a4f0];
/// U::NPCCreatedEvent (C's JOIN_NPC_CREATED_EVENT) ...
pub const NPC_CREATED_EVENT: u32 = 0x2ba_a930;
/// ... and its NPC's runtime ID (C's JOIN_NPC_CREATED_NPC).
pub const NPC_CREATED_NPC: usize = 0x18;
/// U::TurretDeactivatedEvent (C's JOIN_TURRET_OFF_EVENT), posted to a ship for the moment one of its turrets
/// will have folded in ...
pub const TURRET_OFF_EVENT: u32 = 0x2ba_69f8;
/// ... and the turret's runtime ID (C's JOIN_TURRET_OFF_TURRET).
pub const TURRET_OFF_TURRET: usize = 0x18;
/// U::AnimationTickedEvent (C's JOIN_ANIT_EVENT).
pub const ANIT_EVENT: u32 = 0x2c8_0470;
/// The listener type of an animation tick (C's JOIN_ANIT_TYPE).
pub const ANIT_TYPE: u32 = 19;
/// An animation tick's bytes (C's JOIN_ANIT_SIZE).
pub const ANIT_SIZE: u32 = 0x48;
/// The listener's flag byte (C's JOIN_ANIT_LISTENER_FLAG).
pub const ANIT_LISTENER_FLAG: usize = 0x20;
/// U::Animation::DockingBayFenceStateListener (C's JOIN_ANIT_FENCE_VT).
pub const ANIT_FENCE_VT: u32 = 0x2c7_a628;
/// U::Animation::CockpitStateListener (C's JOIN_ANIT_COCKPIT_VT).
pub const ANIT_COCKPIT_VT: u32 = 0x2c7_8290;
/// native_gate_join_fence_ticks: a PAYLOAD index bit marking a first tick whose event key is the sole fence
/// listener's (C's JOIN_ANIT_MATCHED_FENCE).
pub const ANIT_MATCHED_FENCE: u32 = 0x100;
/// The event key of an animation tick.
const ANIT_EVENT_KEY: usize = 0x18;
/// native_gate_join_storage_ticks: a bay's ship storage listener (C's JOIN_ANIT_STORE_VT) ...
pub const ANIT_STORE_VT: u32 = 0x2c7_dbe8;
/// ... and its retrieval listener (C's JOIN_ANIT_RETRIEVE_VT).
pub const ANIT_RETRIEVE_VT: u32 = 0x2c7_edd0;
/// The storage listeners' vtable slots checked on each build, by index: the destructor (store, retrieve), the
/// dispatch, the state key, the part name and the release (store, retrieve), as 9.00 RVAs.
const ANIT_STORAGE_SLOTS: [(usize, u32, u32); 5] = [
    (0, 0x116_da30, 0x7c_7c50),
    (332, 0x116_ebc0, 0x116_ebc0),
    (566, 0x116_e820, 0x116_e820),
    (567, 0x38_7f10, 0x38_7f10),
    (569, 0x116_e8e0, 0x116_e930),
];
/// A docking bay's state word.
const BAY_STATE: usize = 0x368;
/// The most sources one walk visits ...
const EVQ_SOURCES: u64 = 200_000;
/// ... and the most events of one source.
const EVQ_EVENTS: u64 = 4096;
/// The census's classes kept for its top text.
const CENSUS_TOP: usize = 12;
/// The listeners one source's ticks pair with.
const ANIT_HEARD: usize = 8;

/// C's `v >= image && X4R(v) < JOIN_FLIGHT_IMAGE ? X4R(v) : 0`: a vtable's 9.00 RVA, 0 outside the image.
pub fn class_of(vtable: usize) -> u32 {
    if vtable < image::base() as usize {
        return 0;
    }
    let rva = image::rva900_of(Address::new(vtable));
    if rva < IMAGE_SPAN as usize { rva as u32 } else { 0 }
}

/// The job hold (C's join_jobe_hold): the global job switch off (counted), and the engine's running flag off
/// (0x100 in the count): the main menu's engine would run its update without any Init.
pub fn jobe_hold() {
    let switch = c_api::jobe_switch();
    let engine = jobe_engine();
    if switch.load_plain::<u8>() != 0 {
        switch.store_plain::<u8>(0);
        c_api::jobe_held_add(1);
    }
    if !engine.is_null() && engine.offset(9).load_plain::<u8>() != 0 {
        engine.offset(9).store_plain::<u8>(0);
        c_api::jobe_held_add(0x100);
    }
}

/// The job engine when its vtable is the engine's (the tests' synthetic one first), else NULL (C's
/// join_jobe_engine).
pub fn jobe_engine() -> Address {
    let reader = c_api::reader();
    let mut engine = c_api::jobe_engine_test();
    if engine.is_null() {
        match reader.read::<usize>(image::address(JOBE_ENGINE)) {
            Some(e) => engine = Address::new(e),
            None => return Address::NULL,
        }
    }
    if engine.is_null() {
        return Address::NULL;
    }
    match reader.read::<usize>(engine) {
        Some(vt) if vt == image::address(JOBE_VT).value() => engine,
        _ => Address::NULL,
    }
}

/// The engine's schedule into `r` (C's join_jobe_read): zeroed first; the fields as far as they read; false
/// when one does not, or the cursor is not shorter than the record's field.
pub fn jobe_read(engine: Address, r: &mut JobeRecord) -> bool {
    let reader = c_api::reader();
    *r = JobeRecord { last: 0, flags: 0, len: 0, cursor: [0; JOBE_CURSOR] };
    let mut b = [0u8; 2];
    let mut size = 0u64;
    let mut capacity = 0u64;
    if !reader.read_into(engine.offset(8), &mut b)
        || !read_u64_in_place(reader, engine.offset(0x10), &mut r.last)
        || !read_u64_in_place(reader, engine.offset(0x28), &mut size)
        || !read_u64_in_place(reader, engine.offset(0x30), &mut capacity)
    {
        return false;
    }
    let gate = c_api::jobe_switch().load_plain::<u8>() != 0;
    r.flags = (if b[0] != 0 { JOBE_ENABLED } else { 0 })
        | (if b[1] != 0 { JOBE_RUNNING } else { 0 })
        | (if gate { JOBE_GATE } else { 0 });
    if size >= JOBE_CURSOR as u64 {
        return false;
    }
    // a short text sits in the engine itself (capacity 15 at most), a longer one behind a pointer
    let text = if capacity > 15 {
        match reader.read::<usize>(engine.offset(0x18)) {
            Some(text) => Address::new(text),
            None => return false,
        }
    } else {
        engine.offset(0x18)
    };
    if size != 0 && !reader.read_into(text, slice_mut(r.cursor.as_mut_ptr().cast::<u8>(), size as usize)) {
        return false;
    }
    r.len = size as u32;
    true
}

/// C's `join_read(at, &field, 8)` into a field: what was read stays even when the read fails part way.
fn read_u64_in_place(reader: Reader, at: Address, field: &mut u64) -> bool {
    reader.read_into(at, slice_mut((field as *mut u64).cast::<u8>(), 8))
}

/// JOBE (C's join_capture_jobe): the engine's schedule as t's one record; an unreadable engine counted as a
/// GRAV fault, as C's.
pub fn capture_jobe(t: Tables) {
    let engine = jobe_engine();
    if engine.is_null() {
        return;
    }
    let mut r = JobeRecord { last: 0, flags: 0, len: 0, cursor: [0; JOBE_CURSOR] };
    if !jobe_read(engine, &mut r) {
        c_api::count_grav_fault();
        return;
    }
    t.set_jobe(&r);
}

/// The next node of X4's red-black trees in order (C's join_evq_next): the right child's leftmost, else the
/// first parent reached from a left child (64 steps up at most); NULL at the end or on a failed read.
pub fn evq_next(node: Address) -> Address {
    let reader = c_api::reader();
    let Some(right) = reader.read::<usize>(node.offset(0x10)) else {
        return Address::NULL;
    };
    if right != 0 {
        let mut n = Address::new(right);
        while let Some(left) = reader.read::<usize>(n.offset(8))
            && left != 0
        {
            n = Address::new(left);
        }
        return n;
    }
    let mut node = node;
    for _ in 0..64 {
        let parent = match reader.read::<usize>(node) {
            Some(p) if p != 0 => Address::new(p),
            _ => return Address::NULL,
        };
        let Some(parent_right) = reader.read::<usize>(parent.offset(0x10)) else {
            return Address::NULL;
        };
        if parent_right != node.value() {
            return parent;
        }
        node = parent;
    }
    Address::NULL
}

/// The census's counts (C's join_evq_census out parameters).
pub struct Census<'a> {
    /// Sources with events.
    pub sources: &'a mut u32,
    /// Their events.
    pub events: &'a mut u32,
    /// Events due by now + 0.04.
    pub due: &'a mut u32,
    /// Unreadable sources or events.
    pub fault: &'a mut u32,
}

/// One class of the census's top list: its RVA, events, earliest and latest time.
#[derive(Clone, Copy)]
struct TopClass {
    /// The class: its vtable's 9.00 RVA (0 outside the image).
    rva: u32,
    /// Its events.
    count: u32,
    /// The earliest time.
    low: f64,
    /// The latest time.
    high: f64,
}

/// The first readable source node and the walk's length (C's `join_read(join_evq_at(JOIN_EVQ_COUNT)) && count &&
/// join_read(join_evq_at(JOIN_EVQ_LEFT))`), None when there is none.
fn evq_first() -> Option<(u64, Address)> {
    let reader = c_api::reader();
    let count = reader.read::<u64>(c_api::evq_at(EVQ_COUNT))?;
    if count == 0 {
        return None;
    }
    reader.read::<usize>(c_api::evq_at(EVQ_LEFT)).map(|node| (count, Address::new(node)))
}

/// A source node's source and its event tree (+0x28 the source, its +0x20 the queue: +0x28 count, +0x20 first
/// event); None on a failed read or a NULL source or queue. `runtime` also reads the source's runtime ID first.
fn source_events(node: Address, runtime: Option<&mut u64>) -> Option<(Address, u64, Address)> {
    let reader = c_api::reader();
    let source = reader.read::<usize>(node.offset(0x28)).filter(|&s| s != 0)?;
    let source = Address::new(source);
    if let Some(runtime) = runtime {
        *runtime = reader.read::<u64>(source.offset(8))?;
    }
    let queue = reader.read::<usize>(source.offset(0x20)).filter(|&q| q != 0)?;
    let queue = Address::new(queue);
    let n = reader.read::<u64>(queue.offset(0x28))?;
    let first = reader.read::<usize>(queue.offset(0x20))?;
    Some((source, n, Address::new(first)))
}

/// An event node's event, the event's vtable and its time bits; None on a failed read or a NULL event.
fn event_at(node: Address) -> Option<(Address, usize, u64)> {
    let reader = c_api::reader();
    let event = reader.read::<usize>(node.offset(0x28)).filter(|&e| e != 0)?;
    let vtable = reader.read::<usize>(Address::new(event))?;
    let time = reader.read::<u64>(node.offset(0x20))?;
    Some((Address::new(event), vtable, time))
}

/// EVQ (C's join_evq_census): the events waiting in their sources at `now`, read only: sources, events, due by
/// now + 0.04, faults, and the first 12 classes as "rva*count@lo-hi" (times from now) into `top`.
pub fn evq_census(now: f64, out: Census<'_>, top: &mut Row<'_>) {
    *out.sources = 0;
    *out.events = 0;
    *out.due = 0;
    *out.fault = 0;
    let mut classes = [TopClass { rva: 0, count: 0, low: 0.0, high: 0.0 }; CENSUS_TOP];
    let Some((count, mut node)) = evq_first() else {
        top.finish();
        return;
    };
    let mut i = 0u64;
    while i < count && i < EVQ_SOURCES && !node.is_null() {
        if let Some((_, n, mut e)) = source_events(node, None) {
            *out.sources += 1;
            let mut k = 0u64;
            while k < n && k < EVQ_EVENTS && !e.is_null() {
                let Some((_, vtable, time)) = event_at(e) else {
                    *out.fault += 1;
                    break;
                };
                let t = f64::from_bits(time);
                *out.events += 1;
                if t <= now + 0.04 {
                    *out.due += 1;
                }
                census_note(&mut classes, class_of(vtable), t);
                k += 1;
                e = evq_next(e);
            }
        } else {
            *out.fault += 1;
        }
        i += 1;
        node = evq_next(node);
    }
    for (j, c) in classes.iter().enumerate() {
        if c.count == 0 || !top.has_room(48) {
            break;
        }
        top.append_text(if j != 0 { "," } else { "" })
            .append_hex(c.rva)
            .append_text("*")
            .append_uint(c.count)
            .append_text("@")
            .append_fixed(c.low - now, 3)
            .append_text("-")
            .append_fixed(c.high - now, 3);
    }
    top.finish();
}

/// One event of class `rva` at `t` in the census's top list: its class's slot, or the first free one.
fn census_note(classes: &mut [TopClass; CENSUS_TOP], rva: u32, t: f64) {
    for c in classes.iter_mut() {
        if c.count != 0 && c.rva == rva {
            c.count += 1;
            if t < c.low {
                c.low = t;
            }
            if t > c.high {
                c.high = t;
            }
            return;
        }
        if c.count == 0 {
            *c = TopClass { rva, count: 1, low: t, high: t };
            return;
        }
    }
}

/// Whether an event source is an object: its runtime ID looks up to itself (C's join_evqt_source_is_object).
pub fn evqt_source_is_object(source: Address) -> bool {
    if source.is_null() {
        return false;
    }
    match c_api::reader().read::<u64>(source.offset(8)) {
        Some(runtime) if runtime != 0 => c_api::object(runtime) == source,
        _ => false,
    }
}

/// Whether the joiner rebuilds a class (C's join_evqt_is_rebuilt).
pub fn evqt_is_rebuilt(cls: u32) -> bool {
    EVQT_REBUILT.contains(&cls)
}

/// Where an event of a class holds the runtime ID that goes along as a PAYLOAD record (C's join_evqt_inner).
pub fn evqt_inner(cls: u32) -> Option<usize> {
    match cls {
        NPC_CREATED_EVENT => Some(NPC_CREATED_NPC),
        TURRET_OFF_EVENT => Some(TURRET_OFF_TURRET),
        _ => None,
    }
}

/// Whether a listener's class is a fence or cockpit state listener (C's join_anit_class).
pub fn anit_class(rva: u32) -> bool {
    rva == ANIT_FENCE_VT || rva == ANIT_COCKPIT_VT
}

/// A source's fence and cockpit listeners of type 19 in order, at most `out.len()` (C's join_anit_listeners):
/// the first LSTN entry of type 19 only; their count.
pub fn anit_listeners(source: Address, out: &mut [Address]) -> u32 {
    let reader = c_api::reader();
    let mut v = [0usize; 2];
    let mut lv = [0usize; 2];
    let mut n = 0usize;
    if source.is_null() || !c_api::lstn_table(source, &mut v) {
        return 0;
    }
    let mut p = v[0];
    while p < v[1] {
        let mut kind = 0u32;
        if !c_api::lstn_entry(p, &mut kind, &mut lv) || kind != ANIT_TYPE {
            p = p.wrapping_add(0x28);
            continue;
        }
        let mut q = lv[0];
        while q < lv[1] && n < out.len() {
            if let Some(l) = reader.read::<usize>(Address::new(q))
                && l != 0
                && let Some(vt) = reader.read::<usize>(Address::new(l))
                && vt >= image::base() as usize
            {
                let rva = image::rva900_of(Address::new(vt));
                if rva < IMAGE_SPAN as usize && anit_class(rva as u32) {
                    out[n] = Address::new(l);
                    n += 1;
                }
            }
            q = q.wrapping_add(8);
        }
        break;
    }
    n as u32
}

/// native_gate_join_fence_ticks: the first tick of a source whose event key is its sole fence listener's
/// (C's join_anit_first_fence). Every other tick keeps the old pairing.
pub fn anit_first_fence(event: Address, listener: Address, cls: u32, ticks: usize, heard: usize) -> bool {
    c_api::fence_ticks_on.get() != 0
        && ticks == 0
        && heard == 1
        && cls == ANIT_FENCE_VT
        && !event.is_null()
        && !listener.is_null()
        && c_api::reader()
            .read::<u64>(event.offset(ANIT_EVENT_KEY))
            .is_some_and(|key| key != 0 && c_api::anit_key_c(listener) == key)
}

// A storage animation and a fence can both wait on one bay, and the delivery checks the state key, not the
// listener's place in the list. The inspection keeps the whole type-19 list, unknown classes included, and reads the
// fields of the known listener layouts only.
/// native_gate_join_storage_ticks: a ship storage or retrieval listener class (C's join_anit_storage_class).
pub fn anit_storage_class(cls: u32) -> bool {
    cls == ANIT_STORE_VT || cls == ANIT_RETRIEVE_VT
}

/// Both storage classes select the same state, take any part name and release different bay fields: their slots
/// against the image at `base` (C's join_anit_storage_layout).
pub fn anit_storage_layout(cls: u32, base: Address) -> bool {
    if !anit_storage_class(cls) {
        return false;
    }
    let reader = c_api::reader();
    let vt = image::address(cls);
    ANIT_STORAGE_SLOTS.iter().all(|&(slot, store, retrieve)| {
        let want = image::address_in(base, if cls == ANIT_STORE_VT { store } else { retrieve });
        reader.read::<usize>(vt.offset(slot * 8)) == Some(want.value())
    })
}

/// One listener reference's portable key; the runtime ID kept for the ship (bit 1) and the storage (bit 2)
/// (C's join_anit_target).
fn anit_target(l: Address, off: usize, bit: u32, r: &mut AnitListener) -> u64 {
    let Some(id) = c_api::reader().read::<u64>(l.offset(off)) else {
        r.missing |= bit;
        return 0;
    };
    let key = nav_key(id);
    if id != 0 && key == 0 {
        r.missing |= bit;
    }
    if bit == 1 {
        r.ship_id = id;
    }
    if bit == 2 {
        r.storage_id = id;
    }
    key
}

/// A source's type-19 listeners in order (at most ANIT_LIMIT, else partial) and a bay's state (C's
/// join_anit_inspect).
pub fn anit_inspect(source: Address, list: &mut AnitList) {
    let reader = c_api::reader();
    *list = AnitList::default();
    let head = if source.is_null() {
        None
    } else {
        reader
            .read::<usize>(source)
            .and_then(|vt| Some((vt, reader.read::<usize>(source.offset(LSTN_TABLE))?)))
    };
    let Some((srcvt, table)) = head else {
        list.partial = 1;
        return;
    };
    if srcvt == image::address(BAYS_VT).value() {
        match reader.read::<u32>(source.offset(BAY_STATE)) {
            Some(state) => list.bay_state = state,
            None => list.partial = 1,
        }
    }
    if table == 0 {
        return;
    }
    let mut v = [0usize; 2];
    let mut lv = [0usize; 2];
    if !c_api::lstn_table(source, &mut v) {
        list.partial = 1;
        return;
    }
    let mut p = v[0];
    while p < v[1] {
        let mut kind = 0u32;
        if !c_api::lstn_entry(p, &mut kind, &mut lv) {
            list.partial = 1;
            return;
        }
        if kind != ANIT_TYPE {
            p = p.wrapping_add(0x28);
            continue;
        }
        let mut q = lv[0];
        while q < lv[1] {
            let listener = if (list.count as usize) < ANIT_LIMIT {
                reader.read::<usize>(Address::new(q)).filter(|&l| l != 0).map(Address::new)
            } else {
                None
            };
            let vt = listener.and_then(|l| reader.read::<usize>(l)).filter(|&vt| {
                vt >= image::base() as usize && image::rva900_of(Address::new(vt)) < IMAGE_SPAN as usize
            });
            let (Some(l), Some(vt)) = (listener, vt) else {
                list.partial = 1;
                return;
            };
            let r = &mut list.item[list.count as usize];
            list.count += 1;
            r.cls = image::rva900_of(Address::new(vt)) as u32;
            q = q.wrapping_add(8);
            if !anit_class(r.cls) && !anit_storage_layout(r.cls, Address::new(image::base() as usize)) {
                continue;
            }
            r.key = c_api::anit_key_c(l);
            if r.cls == ANIT_RETRIEVE_VT {
                r.bay = anit_target(l, 0x18, 4, r);
            } else {
                r.target = anit_target(l, 0x18, 1, r);
                if r.cls == ANIT_STORE_VT {
                    r.storage = anit_target(l, 0x20, 2, r);
                    r.bay = anit_target(l, 0x28, 4, r);
                }
            }
        }
        return;
    }
}

/// A runtime ID's 1-based place in the session's IDS table (sorted by runtime ID at the capture) when it holds
/// this portable key, else 0 (C's join_anit_ref).
fn anit_ref(s: Tables, runtime: u64, portable: u64) -> u32 {
    if runtime == 0 || portable == 0 {
        return 0;
    }
    let n = s.id_count();
    let (mut lo, mut hi) = (0u32, n);
    while lo < hi {
        let m = lo + (hi - lo) / 2;
        if s.id(m).0 < runtime {
            lo = m + 1;
        } else {
            hi = m;
        }
    }
    if lo < n && s.id(lo) == (runtime, portable) { lo + 1 } else { 0 }
}

/// The bay states a storage (5) or retrieval (3, 4) listener waits in (C's join_anit_bay_state).
pub fn anit_bay_state(cls: u32, state: u32) -> bool {
    match cls {
        ANIT_STORE_VT => state == 5,
        ANIT_RETRIEVE_VT => state == 3 || state == 4,
        _ => false,
    }
}

// Storage listeners do not pair by ordinal with the fence and cockpit listeners. Carry at most one, on its own
// bay, with exactly one matching key; a second tick also needs a verified earlier fence at the admission. Its type
// and index are 1-based ship and storage places in the session's IDS table, both 0 for a retrieval; the admission
// maps their portable keys to its own runtime IDs.
/// native_gate_join_storage_ticks: the storage PAYLOAD beside a tick whose event key is a storage or retrieval
/// listener's (C's join_anit_storage_payload).
pub fn anit_storage_payload(
    s: Tables,
    tick: &EvqtRecord,
    key: u64,
    ordinal: usize,
    ls: &AnitList,
) -> Option<EvqtRecord> {
    if c_api::storage_ticks_on.get() == 0
        || s.flags() & FLAG_STORAGE_TICKS == 0
        || key == 0
        || tick.cls != ANIT_EVENT
        || tick.portable == 0
        || tick.flags != 0
        || ls.partial != 0
        || ordinal > 1
        || ls.count as usize != ordinal + 1
        || (ordinal != 0 && c_api::fence_ticks_on.get() == 0)
    {
        return None;
    }
    let mut found: Option<&AnitListener> = None;
    for l in &ls.item[..ls.count as usize] {
        if l.key == 0 || l.missing != 0 {
            return None;
        }
        if l.key == key {
            if found.is_some() || l.bay != tick.portable || !anit_bay_state(l.cls, ls.bay_state) {
                return None;
            }
            found = Some(l);
        } else if l.cls != ANIT_FENCE_VT || l.target != tick.portable {
            return None;
        }
    }
    let found = found?;
    let mut p = EvqtRecord { cls: found.cls, flags: EVQT_PAYLOAD, event_type: 0, index: 0, ..*tick };
    if found.cls == ANIT_STORE_VT {
        p.event_type = anit_ref(s, found.ship_id, found.target);
        p.index = anit_ref(s, found.storage_id, found.storage);
        if p.event_type == 0 || p.index == 0 || p.event_type == p.index {
            return None;
        }
    }
    Some(p)
}

// Each record: the source's portable key (else its runtime ID, else UNMAPPED), class, type ID, place and time;
// an NPC created event's NPC and an animation tick's listener (a source's k-th tick with its k-th fence or cockpit
// listener) as PAYLOAD records beside it. A table that cannot grow ends the capture unsorted, as C's.
/// EVQT (C's join_capture_evqt): PORD's count, then every waiting event of every source as a record, sorted by
/// C's qsort.
pub fn capture_evqt(t: Tables) {
    let reader = c_api::reader();
    let mut cap = 0u32;
    let mut observed = AnitList::default();
    c_api::pord_capture();
    let Some((count, mut node)) = evq_first() else {
        return;
    };
    let mut i = 0u64;
    while i < count && i < EVQ_SOURCES && !node.is_null() {
        let mut runtime = 0u64;
        if let Some((source, n, mut e)) = source_events(node, Some(&mut runtime)) {
            let key = if runtime != 0 { c_api::portable_key(runtime) } else { 0 };
            let mut ticks = 0usize;
            let mut heard = [Address::NULL; ANIT_HEARD];
            let mut nheard = None;
            let mut k = 0u32;
            while u64::from(k) < n && u64::from(k) < EVQ_EVENTS && !e.is_null() {
                let Some((event, vtable, time)) = event_at(e) else {
                    c_api::count_evq_fault();
                    break;
                };
                let cls = class_of(vtable);
                let r = EvqtRecord {
                    portable: if key != 0 { key } else { runtime },
                    cls,
                    event_type: c_api::evqt_type(cls),
                    index: k,
                    flags: if key != 0 {
                        0
                    } else if runtime != 0 {
                        EVQT_RUNTIME
                    } else {
                        EVQT_UNMAPPED
                    },
                    time,
                };
                if !push_evqt(t, &mut cap, &r) {
                    return;
                }
                if let Some(inner) = evqt_inner(r.cls)
                    && let Some(named) = reader.read::<u64>(event.offset(inner))
                    && named != 0
                {
                    let named_key = c_api::portable_key(named);
                    let p = EvqtRecord {
                        portable: if named_key != 0 { named_key } else { named },
                        flags: EVQT_PAYLOAD | if named_key != 0 { 0 } else { EVQT_RUNTIME },
                        ..r
                    };
                    if !push_evqt(t, &mut cap, &p) {
                        return;
                    }
                }
                if r.cls == ANIT_EVENT && r.flags & EVQT_UNMAPPED == 0 {
                    // native_gate_join_storage_ticks: a storage or retrieval listener keyed to this tick
                    if c_api::storage_ticks_on.get() != 0 {
                        if nheard.is_none() {
                            anit_inspect(source, &mut observed);
                        }
                        let state = reader.read::<u64>(event.offset(ANIT_EVENT_KEY)).unwrap_or(0);
                        if let Some(p) = anit_storage_payload(t, &r, state, ticks, &observed)
                            && !push_evqt(t, &mut cap, &p)
                        {
                            return;
                        }
                    }
                    let heard_n = *nheard.get_or_insert_with(|| anit_listeners(source, &mut heard) as usize);
                    if ticks < heard_n
                        && let Some(lvt) = reader.read::<usize>(heard[ticks])
                        && let Some(flag) = reader.read::<u8>(heard[ticks].offset(ANIT_LISTENER_FLAG))
                    {
                        let cls = image::rva900_of(Address::new(lvt)) as u32;
                        let matched = anit_first_fence(event, heard[ticks], cls, ticks, heard_n);
                        let p = EvqtRecord {
                            cls,
                            event_type: ANIT_TYPE,
                            index: u32::from(flag) | if matched { ANIT_MATCHED_FENCE } else { 0 },
                            flags: r.flags | EVQT_PAYLOAD,
                            ..r
                        };
                        if !push_evqt(t, &mut cap, &p) {
                            return;
                        }
                    }
                    ticks += 1;
                }
                k += 1;
                e = evq_next(e);
            }
        } else {
            c_api::count_evq_fault();
        }
        i += 1;
        node = evq_next(node);
    }
    if t.evqt_count() > 1 {
        t.sort_evqt();
    }
}

/// One EVQT record pushed under EVQT_MAX; a full or failed table counted as an EVQ fault (false).
fn push_evqt(t: Tables, cap: &mut u32, r: &EvqtRecord) -> bool {
    if t.evqt_count() >= EVQT_MAX || !t.push_evqt(cap, r) {
        c_api::count_evq_fault();
        return false;
    }
    true
}

/// Prefer the test switch, otherwise use the build's global job switch.
pub fn jobe_switch() -> Address {
    let switch = c_api::jobe_switch_test_c();
    if switch.is_null() { image::address(x4::data::job_engine::global::JOBS_ENABLED.rva) } else { switch }
}

/// Only the synthetic schedule uses an offset relative to the 9.00 root.
pub fn evq_at(rva: u32) -> Address {
    let head = c_api::evq_head_test_c();
    if head.is_null() { image::address(rva) } else { head.offset(rva.wrapping_sub(EVQ_ROOT) as usize) }
}
