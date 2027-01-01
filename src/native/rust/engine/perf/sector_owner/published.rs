//! WHAT EVERYTHING IN A SECTOR HOLDS IS PUBLISHED ANEW WHEN IT OPENS (row 463 of sharing, the second half of row 162).
//! X4's thread for the radars finds ships by the lists X4 publishes of what a thing holds, never the live ones (`first_looks`).
//! READING (0x3d7010, 0x3d6e50, 0x3d4a80): a ship that docks makes the list of its dock old and asks for its own to be published,
//! and for that of what it left; nobody asks for the dock's. That comes about only where X4 publishes the whole zone all the time,
//! as near a player. Elsewhere the ship is in no list X4 goes by, and what it has asked for itself waits as long, for X4 goes down
//! the same lists to it. So the one PC that worked a sector out alone may have a ship there that no radar finds, while the others,
//! who had it from the owner, list it.
//! MEASURED (names415-0592, three PCs, all logs): of 11,233 radars behind openings three did not look on one PC alone, each time
//! a docked ship its dock's published list did not have there: in the sector a69, opened in 1,856, in 384, 4,828, and in 452,
//! 8,254. Every other radar there heard of one contact less, and scripts of all PCs got other lists from then on (`sown_rw_still`,
//! `sown_rw_news_sum`, `sown_io_sum`).
//!
//! So in the step a sector opens every PC asks X4 for the lists of all in it, once, in X4's own way: the order it gives for what a
//! ship has left, for the sector. X4 carries it out in the frames of the next two steps, for each of the two sets it keeps, and
//! copies only what is old. The radars look later than that, for they begin anew with the opening (`radars`).
//!
//! A SHIP THAT CROSSES THE BORDER OF A SECTOR WITH AN OWNER brings along what is docked in it, and X4's order at the crossing (0x3d6e50)
//! is not for lists: a fighter in no list of its carrier on one PC would stay unseen there (found by share-audit, READING). So
//! every PC asks for the lists of all in that ship as well, in the step it crosses.
//!
//! In `PERF_NOW`. The same on every PC: `sown_li_asked`, openings it was asked for in, above 0 says that this stands, and
//! `sown_li_crossed`, crossings. Each PC's own: `sown_li_lacked`, ships that were in no list then, above 0 says that this
//! was needed; `sown_li_last` names them, `step:ship:what it hangs on`. Must stay 0: `sown_li_lacks`, those of them that
//! are in none `WITHIN` steps later either, and `sown_li_unasked`, openings and crossings X4 was not asked in.
//! `X4MP_SECTOR_PUBLISHED=0` asks for nothing and counts all the same.
//! Not covered: a ship that docks behind the opening. There X4 publishes by who is near, and that is the same on every PC.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, image, net, registry};

use super::events::count;
use super::lasts::Lasts;
use super::{attention, leave, local, pilot};

/// `0`: nothing is asked for.
const SWITCH: &CStr = c"X4MP_SECTOR_PUBLISHED";
/// X4's own: asks for something of a thing and of all in it to be published: the thing, the kind, what, how deep, how often.
type AskFn = extern "C" fn(Address, u32, Address, u32, f64);
/// The kind that X4 forgets when both sets have it,
const ONCE: u32 = 7;
/// lists of what a thing holds, and nothing else,
const HOLDS: u32 = 2;
/// down to the last thing,
const ALL_THE_WAY: u32 = 0x79;
/// and at once: X4 adds a half to this with each set.
const AT_ONCE: f64 = -1.0;
/// So many steps later a ship has to be listed.
pub(super) const WITHIN: u64 = 6;
/// Ships that wait for that, at most. One without room is only counted.
const ROOM: usize = 64;

/// A ship in no list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Lacking {
    /// By its runtime ID,
    pub(super) ship: u64,
    /// what it hung on, by address,
    pub(super) on: usize,
    /// and the step its sector opened in.
    pub(super) since: u64,
}

/// Those of the last openings.
pub(super) struct Waits<const N: usize> {
    all: [Cell<Lacking>; N],
    used: AtomicUsize,
}

impl<const N: usize> Waits<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            all: [const { Cell::new(Lacking { ship: 0, on: 0, since: 0 }) }; N],
            used: AtomicUsize::new(0),
        }
    }

    /// One more, where there is room.
    pub(super) fn add(&self, one: Lacking) {
        let used = self.used.load(Relaxed);
        if let Some(to) = self.all.get(used) {
            to.set(one);
            self.used.store(used + 1, Relaxed);
        }
    }

    /// Those that have waited long enough in step `tick` go; how many of them `lack` still.
    pub(super) fn over(&self, tick: u64, lack: impl Fn(Lacking) -> bool) -> u64 {
        let (mut left, mut still) = (0, 0);
        for one in self.all[..self.used.load(Relaxed)].iter().map(Cell::get) {
            if tick < one.since + WITHIN {
                self.all[left].set(one);
                left += 1;
            } else {
                still += u64::from(lack(one));
            }
        }
        self.used.store(left, Relaxed);
        still
    }

    /// Another session begins.
    fn clear(&self) {
        self.used.store(0, Relaxed);
    }
}

/// See `Waits`.
static WAITS: Waits<ROOM> = Waits::new();
/// See `sown_li_asked`,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// `sown_li_crossed`,
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// `sown_li_lacked`,
static LACKED: AtomicU64 = AtomicU64::new(0);
/// `sown_li_last`,
static LAST: Lasts<3, 6> = Lasts::new();
/// `sown_li_lacks`
static LACKS: AtomicU64 = AtomicU64::new(0);
/// and `sown_li_unasked`.
static UNASKED: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &CROSSED, &LACKED, &LACKS, &UNASKED].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    WAITS.clear();
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// Whether the vector of things at `list` has `one`; so many bytes from one to the next: `stride`.
pub(super) fn has(list: Address, one: Address, stride: usize) -> bool {
    let [from, to] = list.load_plain::<[usize; 2]>();
    (from..to).step_by(stride).any(|at| Address::new(at).load_plain::<Address>() == one)
}

/// The set of lists the radars' thread reads now, as bytes from the first.
pub(super) fn set_read() -> usize {
    let index = image::read_global::<u32>(&component::global::VIEW_CACHE_INDEX).unwrap_or(0);
    (index & 1) as usize * component::VIEW_CACHE_STRIDE
}

/// What the live `own` hangs on has it in its list of the set at `set`. False: it hangs on nothing.
pub(super) fn is_listed(own: Address, set: usize) -> bool {
    let list = |up: Address| up.offset(component::proposed::VIEW_CHILDREN + set);
    attention::parent_of(own).is_some_and(|up| has(list(up), own, size_of::<Address>()))
}

/// Every PC, in the step the sector at `sector` opens: X4 is to publish what each thing in it holds. `objects` are in it.
pub(super) fn opens(sector: Address, objects: &[Cell<u64>]) {
    asks(sector, objects, &ASKED);
}

/// Every PC, in the step `ship` crosses the border of a sector with an owner: the same for what is in it, the `objects`.
pub(super) fn crosses(ship: Address, objects: &[Cell<u64>]) {
    asks(ship, objects, &CROSSED);
}

/// X4 is to publish what each thing in `whole` holds, all of which are among the `objects`; `why` counts it.
fn asks(whole: Address, objects: &[Cell<u64>], why: &AtomicU64) {
    let (tick, set) = (gate::tick(), set_read());
    let things = objects.iter().map(|own| (own.get(), registry::find(own.get()).map(Address::of)));
    for (ship, own) in things.filter_map(|(runtime, own)| Some((runtime, own?))) {
        // What `whole` itself hangs on is not asked for.
        let is_out = own != whole && pilot::is_ship(own) && !is_listed(own, set);
        let Some(on) = attention::parent_of(own).filter(|_| is_out) else { continue };
        count(&LACKED);
        let key = |runtime: u64| leave::key_with_drones(runtime).unwrap_or(0);
        LAST.add([tick, key(ship), key(attention::runtime_of(on))]);
        WAITS.add(Lacking { ship, on: on.value(), since: tick });
    }
    if !IS_ON.load(Relaxed) {
        return;
    }
    let ask = &component::function::ADD_CACHE_SPECIFICATION;
    if !image::mapped(ask.rva) {
        count(&UNASKED);
        return;
    }
    let what = Address::new(core::ptr::from_ref(&HOLDS).expose_provenance());
    ask.as_c_fn::<AskFn>()(whole, ONCE, what, ALL_THE_WAY, AT_ONCE);
    count(why);
}

/// Every PC after every step: whether those that were in no list are in one by now. One that hangs on something else since, or
/// in a sector that has an owner again, says nothing.
pub(super) fn look() {
    let still = WAITS.over(gate::tick(), |one| {
        registry::find(one.ship).map(Address::of).is_some_and(|own| {
            let is_there = attention::parent_of(own).is_some_and(|up| up.value() == one.on);
            is_there && !local::owned(own.value()) && !is_listed(own, set_read())
        })
    });
    LACKS.fetch_add(still, Relaxed);
}

/// The part of the `PERF_NOW` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_li_asked", ASKED.load(Relaxed)).u64("sown_li_crossed", CROSSED.load(Relaxed));
    row.u64("sown_li_lacked", LACKED.load(Relaxed));
    LAST.field(row, "sown_li_last");
    row.u64("sown_li_lacks", LACKS.load(Relaxed)).u64("sown_li_unasked", UNASKED.load(Relaxed));
}
