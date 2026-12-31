//! WHO LEAVES A SHIP BY POD LEAVES IT IN THE SAME POD ON EVERY PC. The script that lets a crew give up a ship runs on every PC, and
//! hears of the shot in the same step everywhere (`bails`). It only asks X4 to let them out; X4 does it a moment later, by an event
//! of the ship, on every PC again and with the same dice (`event_rng`). So each PC makes the pods itself. In a sector with an owner
//! such an event is the sector's work: what X4 makes in it has a number of the PC's own list, and its name from the zone it lies in
//! (`local::named_by`). But between two turns the ship is in another zone at its owner than elsewhere, and then the same pod had two
//! names. MEASURED (s5-0562-14-docks3, 6,290): one pod, made in one step on three PCs, was 801892b974cd8abd in the zone 65f56 on
//! two of them and 80189288edd25737 in the zone 66549 at the owner. He told his, both others said that they had none like it
//! (`sown_ns_lacked` 2), and theirs was in no turn and stayed to the end. In four other games the one pod there had one name on every PC
//! (that the ship hung in the same zone everywhere is INFERENCE).
//! So a pod or a suit is named by the ship it leaves, whose name is the same everywhere, wherever that is; its number stays the
//! PC's own. A sector that nobody owns, and what has a number all PCs share, goes as before.
//! ITS NAME CODE, "ABC-123", IS MADE OF THE SAME: of the step, the ship and which of its own it was. X4 takes one from the PC's own
//! part, as for all such work (`numbers`), so a player would read another one on each PC. MEASURED in the saves of that game: the
//! pods of PC 1 and PC 3, which had one name, had two codes.
//!
//! `sown_bl_out`: pods and suits let out so, and `sown_bl_sum`, made of the step, the ship and which of its own each was: THE SAME ON
//! EVERY PC. `sown_bl_named`: names given so, as many as `_out`. `sown_bl_zones`, EACH PC'S OWN: made of the zones these ships were
//! in. Unlike with `_sum` alike says that the case came and that this stands. `sown_bl_nameless`, goal 0: a ship without a name.
//! `sown_bl_codeless`, goal 0: things that had no name code to write over.
//! `sown_bl_last`: the last ones, `step:ship:zone`.
//! Not covered: a ship whose crew is another one at its owner, so that another number of pods leaves it: the one more has nothing
//! like it elsewhere, as before.
use core::ffi::CStr;
use core::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize};

use x4::data::{component, ship};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, gate, image, lockstep};

use super::events::count;
use super::lasts::Lasts;
use super::{hangs, launched, leave, local, numbers};
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;

/// X4 lets out of a ship what it has made for those who leave it: the ship, the list of these things, and who shot at it.
type OutFn = extern "C" fn(ship: Address, list: Address, by: usize);
const OUT: Function = Function::new(0x44_16d0, 0, c"", c"ship.lets_out");

/// The calls of that: for the crew, and for the pilot and who is with him.
static CALLS: [facts::Site; 2] = [
    facts::Site::new(0x44_251f, &[], None, OUT.rva, SiteKind::Call, 0),
    facts::Site::new(0x44_3279, &[], None, OUT.rva, SiteKind::Call, 0),
];

/// Things let out at most that have no name yet. A crew leaves by three at a time, and each is named at the end of its step.
pub(super) const ROOM: usize = 64;
/// Things one ship lets out in one call, at most: more than any crew has people. A list that says more is none.
const MOST: usize = 4096;
/// The random word's domain, "X4BAILED".
const DOMAIN: u64 = 0x5834_4241_494c_4544;

/// The last things let out: the runtime ID of each, and the key of the ship it left.
pub(super) struct Left {
    /// 0: none.
    things: [AtomicU64; ROOM],
    /// See `things`.
    ships: [AtomicU64; ROOM],
    /// How many there were.
    all: AtomicUsize,
}

impl Left {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self {
            things: [const { AtomicU64::new(0) }; ROOM],
            ships: [const { AtomicU64::new(0) }; ROOM],
            all: AtomicUsize::new(0),
        }
    }

    /// The thing with the runtime ID `thing` left the ship with the key `ship`.
    pub(super) fn add(&self, thing: u64, ship: u64) {
        let at = self.all.fetch_add(1, AcqRel) % ROOM;
        self.things[at].store(0, Release);
        self.ships[at].store(ship, Release);
        self.things[at].store(thing, Release);
    }

    /// The key of the ship that the thing with the runtime ID `thing` left.
    pub(super) fn ship_of(&self, thing: u64) -> Option<u64> {
        if thing == 0 || self.all.load(Acquire) == 0 {
            return None;
        }
        let at = self.things.iter().position(|own| own.load(Acquire) == thing)?;
        Some(self.ships[at].load(Acquire))
    }

    /// Another session begins.
    pub(super) fn clear(&self) {
        self.things.iter().chain(&self.ships).for_each(|own| own.store(0, Relaxed));
        self.all.store(0, Release);
    }
}

/// See `Left`.
static LEFT: Left = Left::new();

/// See `sown_bl_out`,
static ALL: AtomicU64 = AtomicU64::new(0);
/// `sown_bl_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_bl_named`,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// `sown_bl_zones`,
static ZONES: AtomicU64 = AtomicU64::new(0);
/// `sown_bl_nameless`,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// `sown_bl_codeless`
static CODELESS: AtomicU64 = AtomicU64::new(0);
/// and `sown_bl_last`.
static LAST: Lasts<3, 4> = Lasts::new();

/// The things in X4's list at `list`: where the first is, and where the list ends.
pub(super) fn things_in(list: Address) -> impl Iterator<Item = Address> {
    let [first, end] = list.load_plain::<[usize; 2]>();
    let many = end.saturating_sub(first) / size_of::<Address>();
    let many = if first == 0 || many > MOST { 0 } else { many };
    (0..many)
        .map(move |i| Address::new(first).offset(i * size_of::<Address>()).load_plain::<Address>())
        .filter(|thing| !thing.is_null())
}

/// The ship's `nth` thing of the step `tick`, as one number.
pub(super) const fn one(tick: u64, ship: u64, nth: u64) -> u64 {
    lockstep::seed(DOMAIN, tick, ship, nth, 0, 0)
}

/// The live `thing` has the name code made of `word` from now on. False: it had none, and has none.
pub(super) fn coded(thing: Address, word: u64) -> bool {
    let has_one = launched::has_code(thing);
    if has_one {
        thing.offset(ship::proposed::OBJECT_CODE).store_plain(numbers::by_key(word));
    }
    has_one
}

/// X4 is about to let the things of `list` out of the live `ship`.
fn note(ship: Address, list: Address) {
    let is_work = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || !local::owned(ship.value()) {
        return;
    }
    let tick = gate::tick();
    let own = things_in(list).map(|thing| (thing, hangs::runtime_of(thing))).filter(|own| is_own(own.1));
    for (nth, (thing, runtime)) in own.enumerate() {
        let Some(key) = leave::key_by_all(hangs::runtime_of(ship)) else {
            count(&NAMELESS);
            return;
        };
        LEFT.add(runtime, key);
        count(&ALL);
        let word = one(tick, key, nth as u64);
        SUM.fetch_add(word, Relaxed);
        if !coded(thing, word) {
            count(&CODELESS);
        }
        let zone = ship.offset(component::PARENT.offset).load_plain::<Address>();
        let zone = if zone.is_null() { 0 } else { leave::key_by_all(hangs::runtime_of(zone)).unwrap_or(0) };
        ZONES.fetch_add(one(tick, zone, nth as u64), Relaxed);
        LAST.add([tick, key, zone]);
    }
}

/// See `OutFn`.
extern "C" fn out(ship: Address, list: Address, by: usize) {
    note(ship, list);
    OUT.as_c_fn::<OutFn>()(ship, list, by);
}

/// The key of the ship that names what X4 has just made with the runtime ID `runtime`, in the place of the zone it lies in. None:
/// nobody left a ship in it.
pub(crate) fn left(runtime: u64) -> Option<u64> {
    let ship = LEFT.ship_of(runtime)?;
    count(&NAMED);
    Some(ship)
}

/// The owner of the calls.
const NAME: &CStr = c"sector_owner_bailed";
/// X4's two calls, both ours or none,
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// and the way to `out`, kept for good.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// Both calls are ours.
const OURS: u32 = 1;
/// One could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// Both calls are ours, or none.
fn install() -> bool {
    if !image::mapped(OUT.rva) {
        return false;
    }
    let aim = |to: Option<Code>| {
        SITES.iter().zip(&CALLS).for_each(|(site, call)| site.aim_call(call, NAME, to));
    };
    aim(None);
    let reaches = |code: Code| SITES.iter().all(|site| site.reaches(code));
    let Some(stub) = STUB.get().or_else(|| Stub::near(&CALLS[0], Code::of(out as OutFn), reaches)) else {
        return false;
    };
    STUB.set(Some(stub));
    aim(Some(stub.code()));
    Set::all_or_none(&SITES).install()
}

/// At the start of a step, on the frame thread: the calls are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || Set::all_or_none(&SITES).restore()
}

/// A pod has its name from its ship's zone, which is another one on each PC, though the sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    LEFT.clear();
    [&ALL, &SUM, &NAMED, &ZONES, &NAMELESS, &CODELESS].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_bl_out", ALL.load(Relaxed)).hex_u64("sown_bl_sum", SUM.load(Relaxed));
    row.u64("sown_bl_named", NAMED.load(Relaxed)).hex_u64("sown_bl_zones", ZONES.load(Relaxed));
    row.u64("sown_bl_nameless", NAMELESS.load(Relaxed)).u64("sown_bl_codeless", CODELESS.load(Relaxed));
    LAST.field(row, "sown_bl_last");
}
