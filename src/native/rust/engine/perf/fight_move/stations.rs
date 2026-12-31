//! The stations of the walk on cores too (X4MP_FIGHT_MOVE_STATIONS=1 beside X4MP_FIGHT_MOVE; unset: off). A station and
//! all that hangs on it (modules, docks, the ships in them) is one item of the batch, as a ship is, on the station's
//! own random word. A station a player is on or docked at stays in the walk (`batch::list`), and so does one a player
//! is near: X4 asks for the attention of its parts in each Move, and a change makes rooms and people.
//!
//! What is on a station runs X4's own code on the helper but for what touches others. Listed (`later`) for after the
//! batch: a dock with a ship that is not in it (it decides over ships and queues of others and turns its arm to where
//! that ship is, an item of its own), a ship leaving its dock (our dock speed limit, which only the frame thread
//! gives), a detector and a trigger (a new shape for the body), and the attention a module near a player asks for.
//! A dock's order for a new walk mesh waits its turn (`sites`).
//! X4MP_FIGHT_MOVE=3 is the comparison of the threads (odd players without helpers), as for the ships;
//! X4MP_AB_OF=fight_stations leaves the stations out by turns, on all clients in the same steps.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::{
    build_module, build_storage, checkpoint, component, connection, detector, dock_area, docking_bay,
    influence_object, station, trigger_object, walkable_module,
};
use x4::{Address, Row, image, mem, os, patch};

use super::batch::{self, Both, What};
use super::later::{self, Kind, later};
use super::owned;
use crate::determinism::physics::body_pose::dock_leaving;
use crate::perf::walk_root::Move;
use crate::perf::{ab, switches};

/// X4's Component::SetAttention(this, level).
type SetAttention = extern "C" fn(Opaque, i32);

/// The switch.
const KEY: &core::ffi::CStr = c"X4MP_FIGHT_MOVE_STATIONS";
/// U::Container::Move, the Move of a station and of its building storage.
const CONTAINER_MOVE: u32 = 0x41a430;
/// U::DockingBay::Move.
const BAY_MOVE: u32 = 0x5343b0;
/// U::WalkableModule::Move, inherited by dock areas and build modules: SetAttention(1) when the parent's attention is
/// above `NEAR`, then U::Destructible::Move.
const MODULE_MOVE: u32 = 0x80e400;
/// U::Destructible::Move.
const DESTRUCTIBLE_MOVE: u32 = 0x516910;
/// U::Detector::Move.
const DETECTOR_MOVE: u32 = 0x52a810;
/// U::TriggerObject::Move, inherited by checkpoints and influence objects.
const TRIGGER_MOVE: u32 = 0x64fad0;
/// SHA-256 of the first 16 bytes of the five in the tables (the same in 9.00 and 634655).
const DIGESTS: [(u32, &core::ffi::CStr); 5] = [
    (CONTAINER_MOVE, c"c55da0ac0c5feba7a6e164f3b961eb53490fb11403a58cb1a0dbdde2f8d41500"),
    (BAY_MOVE, c"48217e4108ad9bbe1947ee4fe70107bdb6215312ef8cb540189b48899abe5341"),
    (MODULE_MOVE, c"91dcd4cc6cbf624e7764754fb28a9dda96d371a99be692b97be276cb32cb8f20"),
    (DETECTOR_MOVE, c"283cf82c18ae49c67c29ee33eeae4237b5eb784dd06f7cc992aa9676b82f466e"),
    (TRIGGER_MOVE, c"ef526c81d682bbf2336db43a86f6561d9e03631f454d4e106f69fc20ad593edc"),
];
/// A dock's state: its ship is on the way.
const AWAITS: u32 = 6;
/// A dock's connection to its ship: the eighth bucket (a `std::list`: sentinel, size) of its connections.
const SHIP_BUCKET: usize = 7;
/// Between two buckets.
const BUCKET: usize = 0x18;
/// A dock with more ships than this waits.
const SHIPS: u32 = 8;
/// A station whose attention is above this asks for that of its parts in each Move, a module for its own when its
/// parent's is.
const NEAR: i32 = 8;

/// 0 off, 1 on; the switch not read yet.
static MODE: AtomicU32 = AtomicU32::new(u32::MAX);
/// Our words stand in the entries.
static ARMED: AtomicBool = AtomicBool::new(false);
/// They could not be put there.
static FAILED: AtomicBool = AtomicBool::new(false);
/// This step's walk lists stations.
static ON: AtomicBool = AtomicBool::new(false);
/// Stations run in batches.
static RUN: Both = Both::new();
/// Their time, all threads added up (one walk of `later::TIMED_EVERY`, times that number).
static TIME: AtomicU64 = AtomicU64::new(0);
/// The longest of the timed ones: a batch takes at least that long.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Docks listed for after the batch.
static BAYS: Both = Both::new();
/// Ships in docks listed for after the batch.
static LEAVING: Both = Both::new();
/// Stations a player is near: they stayed in the walk.
static CLOSE: Both = Both::new();

/// The switch, from the environment on first use.
fn mode() -> u32 {
    let now = MODE.load(Relaxed);
    if now != u32::MAX {
        return now;
    }
    let mut text = [0u8; 4];
    let n = switches::setting(KEY, &mut text) as usize;
    let mode = super::digit(text.get(..n).unwrap_or(&[]), b'0', b'1', 0);
    MODE.store(mode, Relaxed);
    mode
}

/// Asked for (the row's fields are written, `sites` takes the mesh request).
pub(super) fn requested() -> bool {
    mode() != 0
}

/// Asked for and not in: this client's walk differs from the others'.
pub(super) fn refused() -> bool {
    requested() && FAILED.load(Relaxed)
}

/// The Move entry of a class.
fn entry(vtable: x4::facts::Global) -> Address {
    image::address(vtable.rva).offset(component::slot::MOVE.offset())
}

/// The entries: X4's word and ours.
fn entries() -> [(Address, Address, Address); 10] {
    let hook = |hook: extern "C" fn(Opaque)| Address::new(hook as *const () as usize);
    let (container, module) = (image::address(CONTAINER_MOVE), image::address(MODULE_MOVE));
    let trigger = image::address(TRIGGER_MOVE);
    [
        (entry(station::global::VTABLE), container, hook(station_move)),
        (entry(build_storage::global::VTABLE), container, hook(station_move)),
        (entry(docking_bay::global::VTABLE), image::address(BAY_MOVE), hook(bay_move)),
        (entry(walkable_module::global::VTABLE), module, hook(module_move)),
        (entry(dock_area::global::VTABLE), module, hook(module_move)),
        (entry(build_module::global::VTABLE), module, hook(module_move)),
        (entry(detector::global::VTABLE), image::address(DETECTOR_MOVE), hook(detector_move)),
        (entry(trigger_object::global::VTABLE), trigger, hook(trigger_move)),
        (entry(checkpoint::global::VTABLE), trigger, hook(trigger_move)),
        (entry(influence_object::global::VTABLE), trigger, hook(trigger_move)),
    ]
}

/// X4's Move at `rva`.
fn x4_move(rva: u32) -> Move {
    image::address(rva).as_c_fn::<Move>().expect("a Move of X4")
}

/// Frame thread, between two steps, the ships' part armed: put our words in once, then say whether this step's walk
/// lists stations.
pub(super) fn step_begin(ships: bool) {
    if mode() == 0 {
        return;
    }
    if ships && !ARMED.load(Relaxed) && !FAILED.load(Relaxed) {
        let known = DIGESTS.iter().all(|&(rva, digest)| {
            image::mapped(rva)
                && image::address(rva).read::<[u8; 16]>().is_some_and(|bytes| mem::hash_ok(&bytes, digest))
        });
        let mut done = 0;
        if known {
            done = entries().iter().take_while(|(at, old, new)| patch::swap_entry(*at, *old, *new)).count();
        }
        let armed = done == entries().len();
        if !armed {
            for (at, old, new) in entries().iter().take(done) {
                patch::swap_entry(*at, *new, *old);
            }
        }
        ARMED.store(armed, Release);
        FAILED.store(!armed, Release);
    }
    ON.store(ships && ARMED.load(Relaxed) && ab::on(ab::Change::FightStations), Release);
}

/// The gate's stop: X4's words back.
pub(super) fn restore() -> bool {
    ON.store(false, Release);
    !ARMED.swap(false, Relaxed)
        || entries().iter().fold(true, |ok, (at, old, new)| patch::swap_entry(*at, *new, *old) && ok)
}

/// A station's item, on whatever thread took it.
pub(super) fn run(this: Opaque) {
    RUN.add(1);
    if owned::sector() != 0 || !later::timed() {
        return x4_move(CONTAINER_MOVE)(this);
    }
    let start = os::now_ns();
    x4_move(CONTAINER_MOVE)(this);
    let spent = os::now_ns().saturating_sub(start);
    TIME.fetch_add(spent * later::TIMED_EVERY, Relaxed);
    LONGEST.fetch_max(spent, Relaxed);
}

/// The attention of `object`.
fn attention(object: usize) -> i32 {
    Address::new(object).offset(component::ATTENTION.offset).load_plain()
}

/// A station's or a building storage's Move: listed, or X4's.
extern "C" fn station_move(this: Opaque) {
    if ON.load(Acquire) && batch::collecting() && (owned::sector() == 0 || owned::stations()) {
        if attention(this.value()) > NEAR {
            CLOSE.add(1);
        } else if batch::collect(this, What::Station) {
            return;
        }
    }
    x4_move(CONTAINER_MOVE)(this);
}

/// A ship is connected to `dock` that does not hang on it: on its way in or out, an item of its own.
fn ship_outside(dock: Address) -> bool {
    let word = |at: Address| at.load_plain::<usize>();
    let buckets = word(dock.offset(component::CONNECTIONS));
    if buckets == 0 {
        return false;
    }
    let (first, end) = (word(Address::new(buckets)), word(Address::new(buckets).offset(8)));
    if end.wrapping_sub(first) / BUCKET <= SHIP_BUCKET {
        return false;
    }
    let bucket = Address::new(first).offset(SHIP_BUCKET * BUCKET);
    let sentinel = word(bucket);
    if sentinel == 0 || word(bucket.offset(8)) == 0 {
        return false;
    }
    let mut at = word(Address::new(sentinel));
    for _ in 0..SHIPS {
        if at == sentinel {
            return false;
        }
        let holder = word(Address::new(at).offset(connection::HOLDER));
        let ship = if holder == 0 { 0 } else { word(Address::new(holder).offset(connection::OWNER)) };
        if ship != 0 && word(Address::new(ship).offset(component::PARENT.offset)) != dock.value() {
            return true;
        }
        at = word(Address::new(at));
    }
    true
}

/// A dock's Move. In a station's item a dock whose ship is not in it waits for the end of the batch.
extern "C" fn bay_move(this: Opaque) {
    let dock = Address::new(this.value());
    if batch::is_open()
        && (dock.offset(docking_bay::STATE).load_plain::<u32>() == AWAITS || ship_outside(dock))
        && later(Kind::Bay, this.value(), 0)
    {
        BAYS.add(1);
        return;
    }
    x4_move(BAY_MOVE)(this);
}

/// A module's Move. In a station's item its question for its attention waits for the end of the batch.
extern "C" fn module_move(this: Opaque) {
    if batch::is_open() {
        let parent = Address::new(this.value()).offset(component::PARENT.offset).load_plain::<usize>();
        if parent == 0 || attention(parent) <= NEAR || later(Kind::Module, this.value(), 0) {
            return x4_move(DESTRUCTIBLE_MOVE)(this);
        }
    }
    x4_move(MODULE_MOVE)(this);
}

/// The question itself, after the batch: X4's SetAttention(1), as its Move asks it.
pub(super) fn module_attention(object: usize) {
    component::function::SET_ATTENTION.as_c_fn::<SetAttention>()(Opaque::of_value(object), 1);
}

/// A detector's Move. In a batch it waits for the end.
extern "C" fn detector_move(this: Opaque) {
    if !later(Kind::Detector, this.value(), 0) {
        x4_move(DETECTOR_MOVE)(this);
    }
}

/// A trigger's Move. In a batch it waits for the end, as a detector's.
extern "C" fn trigger_move(this: Opaque) {
    if !later(Kind::Detector, this.value(), 0) {
        x4_move(TRIGGER_MOVE)(this);
    }
}

/// The ship hooks' question for a ship reached inside an item: true when it leaves its dock and moves after the batch.
#[inline]
pub(crate) fn leaving(ship: Opaque) -> bool {
    if !ON.load(Relaxed) || !batch::participating() || !dock_leaving(ship.value()) {
        return false;
    }
    let listed = later(Kind::Ship, ship.value(), 0);
    LEAVING.add(listed.into());
    listed
}

/// Fields fm_st_*.
pub(super) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    row.u64("fm_st_in", u64::from(ARMED.load(Relaxed)));
    row.u64("fm_st_failed", u64::from(FAILED.load(Relaxed)));
    row.u64("fm_st_n", RUN.common());
    row.u64("fm_st_ns", TIME.load(Relaxed));
    row.u64("fm_st_long_ns", LONGEST.load(Relaxed));
    row.u64("fm_st_near", CLOSE.common());
    row.u64("fm_st_bays", BAYS.common());
    row.u64("fm_st_leaving", LEAVING.common());
}

/// Fields sown_oh_st_*.
pub(super) fn own_fields(row: &mut Row<'_>) {
    row.u64("sown_oh_st_n", RUN.own());
    row.u64("sown_oh_st_near", CLOSE.own());
    row.u64("sown_oh_st_bays", BAYS.own());
    row.u64("sown_oh_st_leaving", LEAVING.own());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset: off, nothing asked for, nothing refused, no field in the row; no step lists a station.
    #[test]
    fn unset_is_off() {
        assert!(!requested() && !refused());
        step_begin(true);
        assert!(!ON.load(Acquire) && !ARMED.load(Acquire));
        let mut room = [0u8; 256];
        let mut row = Row::begin(&mut room);
        fields(&mut row);
        assert_eq!(row.len(), 0);
        assert!(!leaving(Opaque::of_value(0)) && restore());
    }

    /// Every entry is another one, and each class goes to the hook of its own Move.
    #[test]
    fn the_entries_are_ten_classes() {
        let at = [
            station::global::VTABLE,
            build_storage::global::VTABLE,
            docking_bay::global::VTABLE,
            walkable_module::global::VTABLE,
            dock_area::global::VTABLE,
            build_module::global::VTABLE,
            detector::global::VTABLE,
            trigger_object::global::VTABLE,
            checkpoint::global::VTABLE,
            influence_object::global::VTABLE,
        ]
        .map(|vtable| vtable.rva);
        for (i, a) in at.iter().enumerate() {
            assert!(at[i + 1..].iter().all(|b| a != b));
        }
        assert_eq!(component::slot::MOVE.offset(), 674 * 8);
    }

    /// A dock with no ship, with its ship inside, with one that hangs elsewhere, and with a list that never ends.
    #[test]
    fn a_ship_outside_its_dock() {
        const PARENT: usize = component::PARENT.offset / 8;
        const WORDS: usize = PARENT + 1;
        let address = |words: &[usize]| words.as_ptr() as usize;
        let ask = |parent: Option<usize>, turns: bool| {
            let mut dock = [0usize; component::CONNECTIONS / 8 + 1];
            let (mut ship, mut holder, mut node, mut sentinel) =
                ([0usize; WORDS], [0usize; 8], [0usize; 8], [0usize; 2]);
            let mut buckets = [0usize; (SHIP_BUCKET + 1) * BUCKET / 8];
            ship[PARENT] = parent.unwrap_or_else(|| address(&dock));
            holder[connection::OWNER / 8] = address(&ship);
            node[connection::HOLDER / 8] = address(&holder);
            node[0] = if turns { address(&node) } else { address(&sentinel) };
            sentinel[0] = address(&node);
            buckets[SHIP_BUCKET * BUCKET / 8] = address(&sentinel);
            buckets[SHIP_BUCKET * BUCKET / 8 + 1] = 1;
            let ends = [address(&buckets), address(&buckets) + size_of_val(&buckets)];
            let none = ship_outside(Address::new(address(&dock)));
            dock[component::CONNECTIONS / 8] = address(&ends);
            let short = [ends[0], ends[1] - BUCKET];
            let full = core::hint::black_box(ship_outside(Address::new(address(&dock))));
            dock[component::CONNECTIONS / 8] = address(&short);
            assert!(!none && !ship_outside(Address::new(address(&dock))));
            full
        };
        assert!(!ask(None, false) && ask(Some(0), false) && ask(Some(8), false) && ask(None, true));
    }
}
