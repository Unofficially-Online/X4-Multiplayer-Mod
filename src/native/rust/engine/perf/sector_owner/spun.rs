//! HOW FAR A ROCK OF A FIELD HAS TURNED, the same on every PC.
//! X4 keeps a rock nobody is near as a record in a cell of its field: how it lay when the cell was filled, how it turns, and
//! since when. The picture and the rock X4 makes of it go by the time since then (0xee5770, READING), and each PC fills a cell
//! when its own player comes near. X4 rolls the same rocks on every PC, so all but that moment was alike.
//! MEASURED (shot49-on, kit 0549, both logs): sector 4fa79 was open since 1,543, and in 7,492 X4 made the rock ffffff82765037ef
//! of one step, one name and one place on both PCs. It turned about the same axis as fast, and stood 152.74 degrees further on
//! one of them, the same in 7,530, 7,560 and 7,590. One step behind it what the miner 51f2f was to do was otherwise on each PC,
//! which had been alike until then, it flew otherwise in that very step, and the step check ended the game at 7,495. That it was
//! on its way to this rock is INFERENCE. The first look at a rock that a joiner had made for himself found the same: turned by
//! 72.000 s.
//! WHAT IS DONE. Every rock turns since one moment that all PCs know without a word: the last whole `WINDOW` of the game's time.
//! When X4 has filled a cell, its new records get that moment (`fills`, on X4's region thread, under the cell's lock), so the
//! picture goes by it, too. A cell that was filled in the window before says the older one: the rock gets this window's when X4
//! makes it (`evens`), and is seen to jump then, once in nine hours at most (`sown_tw_late`).
//! A ROCK THAT GOES BACK. X4 lets one that it has made come to rest within 4 s, and writes down how it lies when nobody is near
//! any more. Another PC never made it, and there it goes on turning. So each PC keeps what the record said (`keeps`), and writes
//! that again when the rock goes back (`returns`), but for the place of one that was moved. It goes on turning then, far from
//! everybody. A rock that others were told of (`region_things`) goes back as X4 says: they have no such record of it.
//! NOT COVERED: a rock that one PC had made before the sector opened and another makes only behind it: it came to rest at another
//! moment (`adrift` puts those alike that both have). One that drifts as well: from an earlier moment it would lie far away, so
//! X4's moment stays (`sown_tw_drift`). And what the records of a save that was joined say is not touched: that one is alike.
//!
//! In `PERF_NEWEST`. The same on every PC: `sown_tw_made`, rocks made in sectors all PCs work out, and `sown_tw_sum`, how they
//! lay, turned and since when. Each PC's own: `sown_tw_filled`, records that got the moment; `sown_tw_late`; `sown_tw_back`,
//! rocks that went back as their record had said, above 0 on one PC alone says that this was needed; `sown_tw_moved`, those among
//! them that lie elsewhere now; `sown_tw_forgot`, rocks whose record was given up for another one's, goal 0; `sown_tw_drift`.
//! A rock that was shot or mined to its end gives its place free when another one needs it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::region_record::proposed::PLACED_TIME;
use x4::{Address, Cell, Row, gate, lockstep};

use super::events::count;

/// The game's time that all rocks turn since goes on by so much at once, in seconds. X4 has the time since then in a small number,
/// which is exact to 2 ms at the end of it; the longer it is, the rarer a rock jumps.
const WINDOW: f64 = 32_768.0;
/// Words of a record up to the moment: where it lies (4), its axes (12), how it drifts (4) and turns (4).
const WORDS: usize = 24;
/// Where the axes begin,
const AXES: usize = 4;
/// how it drifts,
const DRIFTS: usize = 16;
/// and how it turns.
const TURNS: usize = 20;
/// A rock that lies this far from where its record had it, in metres on one axis, was moved.
const MOVED: f32 = 1.0;
/// Rocks whose records are kept,
const ROOM: usize = 1 << 11;
/// and places where one can stand.
const TRIES: usize = 8;
/// The sum's domain, "X4LSPUNR".
const DOMAIN: u64 = 0x5834_4c53_5055_4e52;

/// What the record of the rock with a name said.
#[derive(Clone, Copy)]
struct Kept {
    /// The name; 0: none.
    name: u64,
    /// See `WORDS`.
    words: [u32; WORDS],
}

impl Kept {
    /// None.
    const NONE: Self = Self { name: 0, words: [0; WORDS] };
}

/// The rocks this PC has made, and what their records said.
static KEPT: [Cell<Kept>; ROOM] = [const { Cell::new(Kept::NONE) }; ROOM];
/// See the module's head for all of these.
static MADE: AtomicU64 = AtomicU64::new(0);
/// See `MADE`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `MADE`.
static FILLED: AtomicU64 = AtomicU64::new(0);
/// See `MADE`.
static LATE: AtomicU64 = AtomicU64::new(0);
/// See `MADE`.
static BACK: AtomicU64 = AtomicU64::new(0);
/// See `MADE`.
static WERE_MOVED: AtomicU64 = AtomicU64::new(0);
/// See `MADE`.
static FORGOT: AtomicU64 = AtomicU64::new(0);
/// See `MADE`.
static DRIFTING: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.iter().for_each(|own| own.set(Kept::NONE));
    [&MADE, &SUM, &FILLED, &LATE, &BACK, &WERE_MOVED, &FORGOT, &DRIFTING]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// The moment every rock turns since, when the game's time is `now`.
pub(super) fn since(now: f64) -> f64 {
    let whole = (now / WINDOW) as u64; // towards zero
    whole as f64 * WINDOW
}

/// The words of the record at `known`.
pub(super) fn words(known: Address) -> [u32; WORDS] {
    known.load_plain::<[u32; WORDS]>()
}

/// It drifts.
fn drifts(words: &[u32; WORDS]) -> bool {
    words[DRIFTS..DRIFTS + 3].iter().any(|&own| f32::from_bits(own) != 0.0)
}

/// The record at `known` says that its rock turns since `from`. False: it did, or the rock drifts.
fn is_put(known: Address, from: f64) -> bool {
    let moment = known.offset(PLACED_TIME);
    if moment.load_plain::<f64>() == from {
        return false;
    }
    if drifts(&words(known)) {
        count(&DRIFTING);
        return false;
    }
    moment.store_plain(from);
    true
}

/// X4 has filled a cell at the game's time `now`, on its region thread, and `records` are those the cell has. The caller has the
/// cell's lock. Those of another moment were there before.
pub(crate) fn fills(records: impl Iterator<Item = Address>, now: f64) {
    if !super::requested() {
        return;
    }
    let is_new = |known: &Address| known.offset(PLACED_TIME).load_plain::<f64>() == now;
    let mut records = records.peekable();
    if !records.peek().is_some_and(is_new) {
        return; // X4 hands a field all its new ones of a cell at once
    }
    let many = records.filter(is_new).filter(|&known| is_put(known, since(now))).count();
    FILLED.fetch_add(many as u64, Relaxed);
}

/// X4 is about to make a rock of `known`, at the game's time `now`: it turns since the moment all PCs know.
pub(super) fn evens(known: Address, now: f64) {
    if is_put(known, since(now)) {
        count(&LATE);
    }
}

/// X4 makes a rock of `known` in the sector with the key `sector`, which all PCs work out.
pub(super) fn counts(known: Address, sector: u64) {
    let long = |own: &[u32]| u64::from(own[0]) << 32 | u64::from(own[1]);
    let words = words(known);
    let lies = words[AXES..].chunks_exact(2).fold(sector, |sum, own| lockstep::mix(sum ^ long(own)));
    let moment = known.offset(PLACED_TIME).load_plain::<u64>();
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), lies, moment, 0, 0);
    SUM.store(sum, Relaxed);
    count(&MADE);
}

/// The places in `KEPT` for `name`.
fn places(name: u64) -> impl Iterator<Item = &'static Cell<Kept>> {
    let first = lockstep::mix(name) as usize;
    (0..TRIES).map(move |more| &KEPT[(first + more) % ROOM])
}

/// X4 has made the rock with the name `name` of a record that said `words`. `is_gone`: there is no rock of that name any longer.
pub(super) fn keeps(name: u64, words: [u32; WORDS], is_gone: impl Fn(u64) -> bool) {
    let of = |wanted: u64| places(name).find(|own| own.get().name == wanted);
    let left = || places(name).find(|own| is_gone(own.get().name));
    let to = of(name).or_else(|| of(0)).or_else(left).or_else(|| {
        count(&FORGOT); // the first of them
        places(name).next()
    });
    if let Some(own) = to.filter(|_| name != 0) {
        own.set(Kept { name, words });
    }
}

/// The rock with the name `name` has gone back into its cell, which says `known` of it, at the game's time `now`: it lies there as
/// if nobody had made it. One this PC had not made of a record, or that drifts, goes back as X4 says.
pub(super) fn returns(name: u64, known: Address, now: f64) {
    let Some(place) = places(name).find(|own| name != 0 && own.get().name == name) else { return };
    let Kept { words: mut before, .. } = place.get();
    place.set(Kept::NONE);
    if drifts(&before) {
        return;
    }
    let lies = words(known);
    let apart = |at: usize| (f32::from_bits(lies[at]) - f32::from_bits(before[at])).abs();
    if !(0..3).all(|at| apart(at) < MOVED) {
        before[..AXES].copy_from_slice(&lies[..AXES]);
        count(&WERE_MOVED);
    }
    known.store_plain(before);
    known.offset(PLACED_TIME).store_plain(since(now));
    count(&BACK);
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_tw_made", MADE.load(Relaxed));
    row.hex64("sown_tw_sum", SUM.load(Relaxed));
    row.u64("sown_tw_filled", FILLED.load(Relaxed));
    row.u64("sown_tw_late", LATE.load(Relaxed));
    row.u64("sown_tw_back", BACK.load(Relaxed));
    row.u64("sown_tw_moved", WERE_MOVED.load(Relaxed));
    row.u64("sown_tw_forgot", FORGOT.load(Relaxed));
    row.u64("sown_tw_drift", DRIFTING.load(Relaxed));
}

/// What C tells (determinism/attention/region_camera): X4 has just filled the cell of `entry`.
mod to_c {
    use x4::Address;

    use crate::determinism::attention::region_camera::filled;

    x4::c_api_function! { [] x4sown cell_filled(entry: Address) = filled(entry) }
}
