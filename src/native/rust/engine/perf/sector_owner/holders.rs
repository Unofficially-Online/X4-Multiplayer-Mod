//! HOW MANY HOLD A ROCK OR A WRECK, the same on every PC when a sector opens (row 585).
//! X4 puts what it made out of a region back as soon as nobody holds it and nobody sees it, and counts who does in the thing
//! (READING: 0xedc540 asks 0x6e5610, and 0x6e54c0 counts). A script holds the rock it has set out for. In a sector with an owner
//! that is told (`doings`), and a rock another PC lacks is told with how many hold it by then (`region_things`). But such a rock
//! can be made while the word of one of them is on its way: then that one counts twice there. And what a script gives back while
//! we end it counts on no PC, which is each PC's own if the scripts there differ.
//! MEASURED (r60on-dayCr-0595w16-1, two players, the yard's sector, both saves of step 11,185): of 254 rocks there one alone was
//! unlike in all that X4 saves of it, ffffff81ff8a718c, held by two on PC 1, which had made it anew twice, and by one on PC 2, its
//! owner until 7,503. About 13,060 PC 2 alone put a rock back (`sown_ro_kept`). From then on all ships near it had one thing more
//! to fly round on PC 1, and in 14,144 three drones flew otherwise. That it was this rock is INFERENCE for that game; in
//! yardwork522-0595w4-yard2-green, whose lists are in the log, PC 1 alone had this very one from 13,494 on, for 1,300 steps.
//! No look saw it: of a rock it counts that it is there. Nor did the census, which has no row for what has its name by its place.
//!
//! So with each look at all of a sector its owner tells how many hold each thing out of a region there, when it is more than none.
//! In the step the sector opens every PC, the owner too, has these numbers, and none for what was not named. Pilots begin anew in
//! that step on every PC, and from there on each holds and lets go alike. It is told in the step of the look, so all of it is done
//! before the owner marks the look (`travel::may_open`), and no sector opens before that.
//! WHO CAN HOLD ONE (READING of all who call 0x6e54c0): a script, and a tug's rope. A player's menus reach nothing of it
//! (`ui_holds`). Both go alike on every PC behind an opening. And X4 never counts below none, so a number that is too low ends
//! nothing: the rock goes back sooner, on every PC in the same step.
//! A list that did not come whole, or that had no room, changes nothing, on every PC (`sown_hq_short`).
//!
//! In `PERF_NEXT`. The same on every PC: `sown_hq_told`, openings with such a list, above 0 this stands; `sown_hq_things`, things in
//! them; `sown_hq_sum`, made of all. Each PC's own: `sown_hq_set`, things that had another count here, above 0 on one PC THIS WAS
//! NEEDED; `sown_hq_set_last`, the last ones: step, key, the count before and now; `sown_hq_lacks`, things named that are not
//! here; `sown_hq_untold`, lists of this PC's own there was no room to tell. Goal 0: `sown_hq_short`, the same on every PC.
//! `X4MP_SAME_HOLDERS=0`, the host's: all is told and counted, and nothing set, for the red game.
//! Not covered: why the counts went apart; what has no key; and a hand-over by a resync, where all load one PC's world.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::lasts::Lasts;
use super::records::{self, NUMBERS, Numbers};
use super::{equal, leave, region_things, turns};

/// The switch.
const SWITCH: &CStr = c"X4MP_SAME_HOLDERS";
/// Things in one record.
pub(super) const NAMES: usize = NUMBERS - 2;
/// Records one list has at most. MEASURED: 70 things were held in the yard's sector, and 7 in the next.
const A_LIST: usize = 64;
/// Things one list has at most.
pub(super) const ROOM: usize = NAMES * A_LIST;
/// Room that stays for other records.
const SPARE: usize = 256;
/// Bits of a count in a record,
const BITS: u32 = 6;
/// and the most it can say.
pub(super) const MOST: u32 = (1 << BITS) - 1;
/// Where a record says how many things its list has, behind the counts,
const ALL_AT: u32 = BITS * NAMES as u32;
/// and where the step it is of.
const STEP_AT: u32 = 48;
/// The domain of `SUM`, "X4LSHOLD".
const DOMAIN: u64 = 0x5834_4c53_484f_4c44;

/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
/// The same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
static THINGS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static SHORT: AtomicU64 = AtomicU64::new(0);
/// and each PC's own.
static SET: AtomicU64 = AtomicU64::new(0);
static SET_LAST: Lasts<4, 8> = Lasts::new();
static LACKS: AtomicU64 = AtomicU64::new(0);
static UNTOLD: AtomicU64 = AtomicU64::new(0);

/// The record number `part` of the list `all`, each a key and how many hold it, of the look in step `tick` at `sector`.
pub(super) fn packed(sector: u64, all: &[(u64, u32)], tick: u64, part: usize) -> Numbers {
    let mut numbers = [0; NUMBERS];
    numbers[0] = sector;
    let mut last = (all.len() as u64) << ALL_AT | tick << STEP_AT;
    for (at, &(key, held)) in all.iter().skip(part * NAMES).take(NAMES).enumerate() {
        numbers[1 + at] = key;
        last |= u64::from(held.min(MOST)) << (BITS * at as u32);
    }
    numbers[NUMBERS - 1] = last;
    numbers
}

/// How many records a list of so many things has: one in any case, for one with none says that nothing is held.
pub(super) const fn parts(things: usize) -> usize {
    let own = things.div_ceil(NAMES);
    if own == 0 { 1 } else { own }
}

/// What the owner of a sector told last of who holds what there.
pub(super) struct List<const N: usize> {
    /// The sector's key; 0: nobody's place.
    sector: Cell<u64>,
    /// What the list says of itself: how many things it has, and its step.
    head: Cell<u64>,
    /// So many of them came,
    came: Cell<usize>,
    /// each with its key and who holds it.
    things: [Cell<(u64, u32)>; N],
}

impl<const N: usize> List<N> {
    /// Nobody's.
    pub(super) const fn new() -> Self {
        Self {
            sector: Cell::new(0),
            head: Cell::new(0),
            came: Cell::new(0),
            things: [const { Cell::new((0, 0)) }; N],
        }
    }

    /// Nobody's any longer.
    fn clear(&self) {
        self.sector.set(0);
        self.head.set(0);
        self.came.set(0);
    }

    /// A record of it came. One of another look begins it anew.
    pub(super) fn hears(&self, numbers: &Numbers) {
        let (sector, last) = (numbers[0], numbers[NUMBERS - 1]);
        let head = last >> ALL_AT;
        if self.sector.get() != sector || self.head.get() != head {
            self.sector.set(sector);
            self.head.set(head);
            self.came.set(0);
        }
        for (at, &key) in numbers[1..=NAMES].iter().enumerate().filter(|&(_, &key)| key != 0) {
            let came = self.came.get();
            if let Some(to) = self.things.get(came) {
                to.set((key, (last >> (BITS * at as u32)) as u32 & MOST));
            }
            self.came.set(came + 1);
        }
    }

    /// Its things; None: not all of them came.
    pub(super) fn all(&self) -> Option<&[Cell<(u64, u32)>]> {
        let all = self.head.get() & ((1 << (STEP_AT - ALL_AT)) - 1);
        let is_whole = self.sector.get() != 0 && self.came.get() as u64 == all;
        self.things.get(..self.came.get()).filter(|_| is_whole)
    }
}

/// How many hold the thing with the key `key` by the list `all`; none, when it is not named.
pub(super) fn held_by(all: &[Cell<(u64, u32)>], key: u64) -> u32 {
    all.iter().map(Cell::get).find(|own| own.0 == key).map_or(0, |own| own.1)
}

/// The lists of the sectors that stand.
static LISTS: [List<ROOM>; equal::SIDE] = [const { List::new() }; equal::SIDE];

/// Another session begins.
pub(super) fn forget() {
    IS_OFF.store(turns::number(SWITCH) == Some(0), Relaxed);
    LISTS.iter().for_each(List::clear);
    SET_LAST.clear();
    [&TOLD, &THINGS, &SUM, &SHORT, &SET, &LACKS, &UNTOLD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The list of the sector with the key `sector`.
fn list_of(sector: u64) -> Option<&'static List<ROOM>> {
    LISTS.iter().find(|own| own.sector.get() == sector).filter(|_| sector != 0)
}

/// Every PC, in the step the sector with the key `sector` is handed over: what was told of it before is no more.
pub(super) fn begins(sector: u64) {
    list_of(sector).into_iter().for_each(List::clear);
}

/// The key of the live thing with the runtime ID `runtime`, and where X4 counts who holds it. None: it is out of no region, or
/// has no key.
fn held(runtime: u64) -> Option<(u64, Address)> {
    let source = region_things::source_of(Address::of(registry::find(runtime)?))?;
    leave::key_by_all(runtime).map(|key| (key, source.offset(region_things::HELD)))
}

/// The owner, behind the step a look at all of the sector with the key `sector` began in: who holds what of `objects`, all that
/// is in it.
pub(super) fn tells(sector: u64, objects: &[Cell<u64>]) {
    let (mut all, mut many) = ([(0, 0); ROOM], 0);
    for (key, at) in objects.iter().filter_map(|own| held(own.get())) {
        let own = at.load_plain::<u32>();
        if own == 0 {
            continue;
        }
        let Some(to) = all.get_mut(many) else { return count(&UNTOLD) };
        *to = (key, own);
        many += 1;
    }
    let parts = parts(many);
    if records::free() <= SPARE + parts {
        return count(&UNTOLD);
    }
    for part in 0..parts {
        let is_told = records::tell(records::HOLDERS, &packed(sector, &all[..many], gate::tick(), part));
        UNTOLD.fetch_add((!is_told).into(), Relaxed);
    }
}

/// Every PC in the same step: a part of such a list.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let free = || LISTS.iter().find(|own| own.sector.get() == 0);
    match list_of(numbers[0]).or_else(free) {
        Some(list) => list.hears(numbers),
        None => count(&SHORT),
    }
}

/// Every PC, in the step the sector with the key `sector` opens, with the runtime IDs of all that is in it.
pub(super) fn opens(sector: u64, objects: &[Cell<u64>]) {
    let Some(list) = list_of(sector) else { return };
    let Some(all) = list.all() else {
        list.clear();
        return count(&SHORT);
    };
    let (tick, is_on) = (gate::tick(), !IS_OFF.load(Relaxed));
    let mut named = 0;
    for (key, at) in objects.iter().filter_map(|own| held(own.get())) {
        let (had, now) = (at.load_plain::<u32>(), held_by(all, key));
        named += usize::from(now != 0);
        if had != now {
            count(&SET);
            SET_LAST.add([tick, key, had.into(), now.into()]);
            if is_on {
                at.store_plain(now);
            }
        }
    }
    LACKS.fetch_add(all.len().saturating_sub(named) as u64, Relaxed);
    count(&TOLD);
    THINGS.fetch_add(all.len() as u64, Relaxed);
    for (key, own) in all.iter().map(Cell::get) {
        SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, tick, sector, key, own.into(), 0), Relaxed);
    }
    list.clear();
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hq_told", TOLD.load(Relaxed)).u64("sown_hq_things", THINGS.load(Relaxed));
    row.hex_u64("sown_hq_sum", SUM.load(Relaxed)).u64("sown_hq_short", SHORT.load(Relaxed));
    row.u64("sown_hq_set", SET.load(Relaxed)).u64("sown_hq_lacks", LACKS.load(Relaxed));
    row.u64("sown_hq_untold", UNTOLD.load(Relaxed));
    SET_LAST.field(row, "sown_hq_set_last");
}
