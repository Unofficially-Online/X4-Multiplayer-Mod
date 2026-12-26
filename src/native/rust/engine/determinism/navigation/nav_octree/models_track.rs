//! X4 keeps one octree for all objects of a model (its first macro) and flag; only a station has one of its own.
//! Its builder thread works that octree out from the object it takes first, the lowest runtime ID waiting at that
//! moment. Two PCs do not share that moment, and two ships of one model carry other engines, turrets and shields: the
//! model's octree was another one on each PC, for the rest of the session. Here a model's octree is worked out from
//! the parts of one object, the same on every PC: of the objects captured at the join that captures the model's first
//! request, the one with the lowest (class, portable key), whichever object the thread takes. The parts are a copy, so
//! what becomes of that object later changes nothing. Everything here is under the octree lock.
use x4::crt::CBlock;
use x4::data::{component, r#macro};
use x4::{Address, Cell, Row, lockstep};

use super::types::{CAPTURED, EMPTY, KEY_NONE, NOCT_FRESH, PENDING, Part, Snapshot};
use super::{builds_track, c_api as c, join_extras};

/// Models with an octree, two flags each: X4 has some three hundred things big enough.
const ROOM: usize = 4096;
/// Macros between an object's and the first of its model, at most.
const DEPTH: usize = 16;

/// What is known of a model beside its parts.
#[derive(Clone, Copy)]
struct Origin {
    /// The class of the object its parts are from.
    class: u32,
    /// That object's portable key.
    portable: u64,
    /// That object's runtime ID and the flag.
    key: u64,
    /// The octree's content; 0 while it is not worked out here.
    content: u64,
    /// Its cells.
    cells: u64,
}

impl Origin {
    /// No model.
    const NONE: Self = Self { class: 0, portable: 0, key: 0, content: 0, cells: 0 };
}

/// The models' parts. A key is the first macro's address and, in its lowest bit, the flag.
static MODELS: Cell<[Snapshot; ROOM]> = Cell::new([Snapshot::CLEAR; ROOM]);
/// Beside `MODELS`.
static ORIGINS: Cell<[Origin; ROOM]> = Cell::new([Origin::NONE; ROOM]);
/// Models there are.
static COUNT: Cell<usize> = Cell::new(0);
/// The first macros of the objects the join is capturing, in the order of the queue; 0: not captured.
static ROOTS: Cell<[u64; NOCT_FRESH]> = Cell::new([0; NOCT_FRESH]);
/// The tick after the last join whose captures are all in.
static SETTLED: Cell<u64> = Cell::new(0);
/// The request whose octree is being worked out, and its model: X4 asked for the model's octree and there was none.
/// X4 builds under one lock, so there is one at a time; a station's request never comes here.
static BUILDING: Cell<[u64; 2]> = Cell::new([0; 2]);
/// Octrees worked out from a model's parts.
static USED: Cell<u64> = Cell::new(0);
/// Of these, the ones X4's thread had taken another object for.
static OTHER: Cell<u64> = Cell::new(0);
/// Octrees of a model worked out from the parts of the object the thread took: no portable object asked for the model.
static OWN: Cell<u64> = Cell::new(0);
/// A number made of every octree the session showed: its object, its flag, its content.
static SHOWN: Cell<u64> = Cell::new(0);

/// The first macro of an object's model.
pub fn root(object: Address) -> Option<u64> {
    let mut at = c::count(object.offset(component::MACRO))?;
    for _ in 0..DEPTH {
        if at == 0 {
            return None;
        }
        let next = c::count(Address::new(at as usize).offset(r#macro::proposed::BASE.offset))?;
        if next == 0 {
            return Some(at);
        }
        at = next;
    }
    None
}

/// The model of `key`, if it is known.
fn find(key: u64) -> Option<usize> {
    (0..COUNT.get()).find(|&index| MODELS.at(index).key == key)
}

/// Note the model of the object captured for place `at` of the join's queue.
pub fn note(at: usize, object: Address) {
    ROOTS.set_at(at, root(object).unwrap_or(0));
}

/// Place `at` of the join's queue captured nothing.
pub fn skip(at: usize) {
    ROOTS.set_at(at, 0);
}

/// A join begins to capture at `tick`: until `settle` an object captured now waits for its model's choice, also in the
/// second and later rounds of a joiner's first join, which stay at one tick.
pub fn open(tick: u64) {
    SETTLED.set(SETTLED.get().min(tick));
}

/// Every object of this join is captured: each model without parts takes those of its lowest object.
pub fn settle(count: usize, tick: u64, key_at: impl Fn(usize) -> u64) {
    let known = COUNT.get();
    let count = if builds_track::old_way() { 0 } else { count };
    for at in 0..count {
        let key = key_at(at);
        let root = ROOTS.at(at);
        if root == 0 || super::snapshots_track::find(key).is_none_or(|slot| slot.get().state != CAPTURED) {
            continue;
        }
        let model = root | key & 1;
        let place = find(model);
        if place.is_some_and(|index| index < known) || join_extras::noted(key) {
            continue; // the session's octree is not from a joiner's own request
        }
        let mut class = KEY_NONE;
        let portable = c::world_key(key >> 1, &mut class);
        if class == KEY_NONE {
            continue;
        }
        let origin = Origin { class, portable, key, ..Origin::NONE };
        let index = match place {
            Some(index) => {
                let first = ORIGINS.at(index);
                if (first.class, first.portable) <= (class, portable) {
                    continue;
                }
                index
            }
            None if COUNT.get() < ROOM => {
                COUNT.bump();
                COUNT.get() - 1
            }
            None => {
                c::fail(c"models_full");
                return;
            }
        };
        MODELS.set_at(index, Snapshot { key: model, tick, state: PENDING, ..Snapshot::CLEAR });
        ORIGINS.set_at(index, origin);
    }
    for index in known..COUNT.get() {
        if !keep(index) {
            c::fail(c"model_memory");
            return;
        }
    }
    SETTLED.set(tick.wrapping_add(1));
}

/// Copy the parts of the model's object.
fn keep(index: usize) -> bool {
    let Some(slot) = super::snapshots_track::find(ORIGINS.at(index).key) else {
        return false;
    };
    let from = slot.get();
    let model = MODELS.at(index);
    let mut parts = Address::NULL;
    if from.count != 0 {
        let Some(block) = CBlock::<Part>::allocate(from.count as usize) else {
            return false;
        };
        let bytes = x4::mem::own_slice(from.parts.as_c(), from.count as usize * size_of::<Part>());
        x4::mem::own_copy(block.as_ptr().cast(), bytes);
        parts = Address::new(block.as_ptr() as usize);
    }
    MODELS
        .set_at(index, Snapshot { parts, count: from.count, bounds: from.bounds, state: CAPTURED, ..model });
    true
}

/// X4 found no octree for the model `root` and works it out now, for the request `key`.
pub fn begin(key: u64, root: u64) {
    BUILDING.set([key, root]);
}

/// The model whose octree the request `key` is worked out for; None: a station's own, or no such request.
fn building(key: u64) -> Option<u64> {
    let [request, root] = BUILDING.get();
    (request == key && root != 0).then_some(root | key & 1)
}

/// Whose parts an octree is worked out from.
pub enum Source {
    /// The model's.
    Model(Snapshot),
    /// Not known before the join's captures are all in.
    Wait,
    /// The object's own.
    Own,
}

/// The parts for the request `key`, whose own capture is `own`.
pub fn source(key: u64, own: Option<Snapshot>) -> Source {
    let Some(model) = building(key) else {
        return Source::Own;
    };
    if let Some(index) = find(model) {
        return Source::Model(MODELS.at(index));
    }
    match own {
        Some(item) if item.state == CAPTURED && item.tick >= SETTLED.get() => Source::Wait,
        _ => Source::Own,
    }
}

/// Count an octree whose parts were put in for the request `key`.
pub fn used(key: u64) {
    if let Some(model) = building(key) {
        match find(model) {
            Some(index) => {
                USED.bump();
                if ORIGINS.at(index).key != key {
                    OTHER.bump();
                }
            }
            None => OWN.bump(),
        }
    }
}

/// The request `key` gave an octree with this content.
pub fn made(key: u64, content: u64, cells: u64) {
    if let Some(index) = building(key).and_then(find) {
        ORIGINS.set_at(index, Origin { content, cells, ..ORIGINS.at(index) });
    }
}

/// X4 had the octree of the model `root` already: its content and cells, if it was worked out here.
pub fn known(key: u64, root: u64) -> Option<(u64, u64)> {
    let origin = ORIGINS.at(find(root | key & 1)?);
    (origin.content != 0).then_some((origin.content, origin.cells))
}

/// An octree is shown: the same objects with the same contents in the same order on every PC.
pub fn shown(portable: u64, flag: u64, content: u64) {
    let sum = [portable, flag, content].iter().fold(SHOWN.get(), |sum, word| lockstep::mix(sum ^ word));
    SHOWN.set(sum);
}

/// The class and portable key of the object the model's octree is from, if it is known.
pub fn origin(model: u64) -> Option<(u32, u64)> {
    find(model).map(|index| ORIGINS.at(index)).map(|origin| (origin.class, origin.portable))
}

/// The models known now, the last one first: one may be forgotten on the way.
pub fn each_from_last(mut body: impl FnMut(u64)) {
    for index in (0..COUNT.get()).rev() {
        body(MODELS.at(index).key);
    }
}

/// The model's octree is gone: its next one is worked out from whoever asks first then.
pub fn forget(model: u64) {
    let Some(index) = find(model) else {
        return;
    };
    if let Some(block) = CBlock::<Part>::from_c(MODELS.at(index).parts.as_c().cast()) {
        block.free();
    }
    let last = COUNT.get() - 1;
    COUNT.set(last);
    MODELS.set_at(index, MODELS.at(last));
    ORIGINS.set_at(index, ORIGINS.at(last));
    MODELS.set_at(last, Snapshot { state: EMPTY, ..Snapshot::CLEAR });
    ORIGINS.set_at(last, Origin::NONE);
}

/// Forget every model (arming).
pub fn clear() {
    for index in 0..COUNT.get() {
        if let Some(block) = CBlock::<Part>::from_c(MODELS.at(index).parts.as_c().cast()) {
            block.free();
        }
        MODELS.set_at(index, Snapshot { state: EMPTY, ..Snapshot::CLEAR });
        ORIGINS.set_at(index, Origin::NONE);
    }
    COUNT.set(0);
    SETTLED.set(0);
    BUILDING.set([0; 2]);
    USED.set(0);
    OTHER.set(0);
    OWN.set(0);
    SHOWN.set(0);
}

/// `models=there/worked out from a model's parts/of these for another object/from an object's own`, and `trees=`, equal
/// on every PC at the same step.
pub fn write(row: &mut Row<'_>) {
    if !row.fits() {
        return;
    }
    let mark = row.mark();
    if builds_track::old_way() {
        row.uint("old_way", 1);
    } else if COUNT.get() == 0 {
        return;
    }
    if let Some(delay) = builds_track::delay_used().filter(|&delay| delay != 0) {
        row.uint("test_delay", delay);
    }
    row.key("models");
    row.append_u64(COUNT.get() as u64);
    for value in [USED.get(), OTHER.get(), OWN.get()] {
        row.append_text("/");
        row.append_u64(value);
    }
    row.hex64("trees", SHOWN.get());
    row.keep_whole(mark, 0);
}
