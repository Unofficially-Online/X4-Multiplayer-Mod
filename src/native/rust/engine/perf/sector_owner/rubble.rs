//! What the census leaves out though it lies in no owner's sector: what is left of a broken rock once it is out of the world, and
//! what only the picture shows.
//! Where X4 breaks a large rock it makes eight smaller ones. Some time later they are out of the sector they lay in, but they
//! do not end: they have no parent any more, and the census of the world finds them for as long as the game goes on. Where
//! everybody works a sector out all PCs have the same ones. In an owner's sector the rock breaks on his PC alone, and nobody
//! is told. While the pieces lie there the census leaves them out with all else in that sector. Once they lie nowhere it did
//! not know any more whose they had been. MEASURED (test-goon-0506a, busy save): eight rocks made in step 24,095 on player
//! 1's PC alone, when one more had broken there than on the other PC, were not in the census of step 25,200, and were in that
//! of 28,800, without a parent. The step's check had been alike for 28,799 steps, and was unlike from there to the end, in
//! nothing but the census.
//! So in a game whose sectors have owners a rock that lies nowhere is left out of the census, on every PC. A ship without a
//! parent is not: all PCs have the same of those (MEASURED in the same game, in each census).
//! What hangs on such a rock goes with it. A rock that leaves the view goes into X4's store with its crystals, and each PC's
//! store is its own. MEASURED (sr11b-still, 0511, four players who do not fly): the census of step 3,600 was unlike in nothing
//! but four crystals, of which player 2's PC lacked one and player 3's three; the rocks they hung on were in no PC's census.
//! Not covered: the pieces while they still lie in a sector that everybody works out again. Then one PC has rocks a ship can
//! fly into. The hand-over sees that they are there on one PC alone (`equal`), and has no cure for it.
//! NOR A CRYSTAL OF THIS PC'S OWN on a rock that is there. A rock gets its crystal on each PC when it has a body there
//! (`strewn`), so on a PC whose player is near, and with a number of that PC's own. Where players meet, everybody works the
//! sector out and the census counts it; two who are far apart in it have the same rocks, and each the crystals near himself
//! alone (READING; no census has met one yet). So what hangs on a rock with a number of a PC's own is left out, on every PC.
//! One that came with the save has everybody's number, and counts.
//! AND NO EFFECT OF THE PICTURE (`EffectObject`: a flash, smoke, sparks). X4 ends it when its picture has ended, by what this PC's
//! camera sees, and nothing in the world asks for it. One made in the game has a number of each PC's own and is in no census; those
//! that came with the save have everybody's. MEASURED (near12-long and near20-long, kits 0512 and 0520, the busy save): the census of
//! step 21,600 was unlike in nothing but two effects of one ship, which were there on player 1's PC alone. The next two censuses
//! were alike, and so was all else to the end after 29,000 steps: a player would have read of a game that parted, and it had not.
//! A WRECK OUT OF A FIELD GOES THE ROCK'S WAY. X4 has one store for both (0xedfaf0 takes out what is a rock or a wreck, READING), so
//! one that nobody looks at lies there without a parent on every PC but its sector's owner's, whose player looks on. One made in the
//! game has a number of each PC's own, but a new world begins with some beside a player's ship, and those have everybody's. MEASURED
//! (starts35-st, kit 0535, a new world, two players far apart): the census of step 3,600 was unlike in nothing but 49 wrecks beside
//! player 1, there without a parent on player 2's PC alone, and so were the next two; a player read of a game that parted.
//! AND SO DOES ALL ELSE A FIELD MAKES: a lock box with its locks, a wreck that carries a container and is of X4's plain class of
//! objects. X4 lays whatever leaves its field into that store, of whatever class it is (0xedc9a0, READING). MEASURED
//! (s1-0550h-03-far3, kit 0550h, three players far apart): player 2 neared a gate, so the field round him was filled on the two other
//! PCs, too, though his PC alone worked the sector out; they made a lock box three times in 7,665 to 7,669, and each time the field
//! took it back. The census of step 10,800 was unlike in nothing but five things, 730,019 and 730,014: as many as the box and its
//! four locks. Nobody comes upon what lies there; a player read of a game that parted.
//! So it does not go by the class. What is asked is the thing at the top, the one all the others hang on, at any depth, and that has
//! no parent: it is out of a field when it is a rock or a wreck, when it has the name `strewn` gave it by its place, or when it lies
//! in X4's store. The last is for what the save brought, or X4's own fields of containers, with a number of the step. Anything else
//! without a parent counts as before, a ship and a plain object too.
//! `sown_rb_left`: how often such a rock was left out, or what hangs on one, and `sown_rb_hung`, such a crystal, `sown_rb_effects`,
//! such an effect, and (`PERF_NEWEST`) `sown_rb_wrecks`, such a wreck, and `sown_rb_boxes`, all else out of a field; each PC's own.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{asteroid, component, effect_object, recyclable};
use x4::{Address, Row, image};

use super::{events::count, leave, strewn};
use crate::determinism::creation::world_created;

/// See `sown_rb_left`.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// See `sown_rb_wrecks`.
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// See `sown_rb_boxes`.
static BOXES: AtomicU64 = AtomicU64::new(0);
/// See `sown_rb_hung`.
static HUNG: AtomicU64 = AtomicU64::new(0);
/// See `sown_rb_effects`.
static EFFECTS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LEFT.store(0, Relaxed);
    WRECKS.store(0, Relaxed);
    BOXES.store(0, Relaxed);
    HUNG.store(0, Relaxed);
    EFFECTS.store(0, Relaxed);
}

/// Where the parent of the object at `object` stands. 0: it has none.
fn parent_of(object: usize) -> Option<usize> {
    Address::new(object).offset(component::PARENT.offset).read::<usize>()
}

/// No object hangs deeper than this.
const DEEPEST: usize = 32;

/// What all hangs on that the object at `object` hangs on, and that has no parent itself; the object, where it has none.
fn top_of(object: usize) -> Option<usize> {
    let mut own = object;
    for _ in 0..DEEPEST {
        match parent_of(own)? {
            0 => return Some(own),
            above => own = above,
        }
    }
    None
}

/// What came out of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Strewn {
    Rock,
    Wreck,
    /// A lock box, or what else a field makes.
    Other,
}

impl Strewn {
    /// What the object at `object` hangs on, or is, when that came out of a field and lies nowhere. `kind_of` says which
    /// functions of X4's stand at a place, `key_of` the portable key of a runtime ID, 0: none, and `is_kept` whether a thing is
    /// in X4's store.
    pub(super) fn of(
        object: usize,
        kind_of: impl FnOnce(Address) -> u32,
        key_of: impl FnOnce(u64) -> u64,
        is_kept: impl FnOnce(Address) -> bool,
    ) -> Option<Self> {
        let top = Address::new(top_of(object)?);
        let kind = kind_of(top.read::<Address>()?);
        if kind == asteroid::global::VTABLE.rva {
            return Some(Self::Rock);
        }
        if kind == recyclable::global::VTABLE.rva {
            return Some(Self::Wreck);
        }
        let runtime = top.offset(component::RUNTIME_ID.offset).read::<u64>()?;
        (world_created::is_by_place(key_of(runtime)) || is_kept(top)).then_some(Self::Other)
    }

    /// See `of`, in X4.
    fn here(object: usize, key_of: impl FnOnce(u64) -> u64) -> Option<Self> {
        let kind_of = |functions| u32::try_from(image::rva900_of(functions)).unwrap_or(u32::MAX);
        Self::of(object, kind_of, key_of, strewn::is_kept)
    }

    /// One more is left out.
    fn counts(self) {
        count(match self {
            Self::Rock => &LEFT,
            Self::Wreck => &WRECKS,
            Self::Other => &BOXES,
        });
    }
}

/// Where the functions of a rock stand.
fn rocks() -> Address {
    image::address(asteroid::global::VTABLE.rva)
}

/// The object at `object` came out of a field and lies nowhere, or hangs on what does, or it is a crystal of this PC's own.
/// `is_in_a_sector`: it lies in one. `key_of` says the key of a runtime ID all PCs share, 0: none.
pub(super) fn lies_nowhere(object: usize, is_in_a_sector: bool, key_of: impl FnOnce(u64) -> u64) -> bool {
    if !is_in_a_sector && let Some(own) = Strewn::here(object, key_of) {
        // What gets no row for this is never asked about again: here is where it shows.
        own.counts();
        return true;
    }
    is_own_crystal(object, rocks, leave::only_here)
}

/// The object at `object` hangs on a rock and `is_own` says of its runtime ID that it is of this PC's own list.
pub(super) fn is_own_crystal(
    object: usize,
    rocks: impl FnOnce() -> Address,
    is_own: impl FnOnce(u64) -> bool,
) -> bool {
    let hangs = parent_of(object).filter(|&own| own != 0).and_then(|own| Address::new(own).read::<Address>());
    hangs == Some(rocks())
        && Address::new(object).offset(component::RUNTIME_ID.offset).read::<u64>().is_some_and(is_own)
}

/// Whoever has X4's functions `kind` is there for the picture alone.
pub(super) fn is_of_the_picture(kind: u32) -> bool {
    kind == effect_object::global::VTABLE.rva
}

/// The census leaves out the object at `object`, whose functions are `kind`. `is_in_a_sector`: it lies in one.
pub(super) fn is_left_out(object: usize, kind: u32, is_in_a_sector: bool) -> bool {
    if is_of_the_picture(kind) {
        count(&EFFECTS);
        return true;
    }
    let key_of = |runtime| leave::key_by_all(runtime).unwrap_or(0);
    if !is_in_a_sector && let Some(own) = Strewn::here(object, key_of) {
        own.counts();
        return true;
    }
    let is_own = is_own_crystal(object, rocks, leave::only_here);
    if is_own {
        count(&HUNG);
    }
    is_own
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rb_left", LEFT.load(Relaxed));
    row.u64("sown_rb_hung", HUNG.load(Relaxed));
    row.u64("sown_rb_effects", EFFECTS.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_rb_wrecks", WRECKS.load(Relaxed));
    row.u64("sown_rb_boxes", BOXES.load(Relaxed));
}
