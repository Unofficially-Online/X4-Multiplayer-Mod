//! Whom the things of a sector belong to, in one number, in the step it is handed over. Nothing else says it: whether a
//! sector is found equal goes by places, flights, hulls, holds, orders and people (session/own_snap/sums.h), and whoever owns
//! a thing is in none of them. MEASURED in t88-fly: a crate had fallen out of a ship on both PCs, and a script of the owner's
//! gave it to its faction there alone, some steps later (`reserved`): who knew the crate was unlike from then on.
//! `sown_wh_sum` is the same on every PC, or something belongs to somebody else on one of them; `sown_wh_things` says how many
//! things were asked for so far, `sown_wh_nobodys` how many of them had no owner. What was made while the sector had an owner,
//! as that thing was, has numbers of its own, `sown_wh_made` and `sown_wh_made_sum`: every PC should have all of it by now,
//! and where the first is unlike one PC alone has something, whoever owns it. The ships of the mass traffic, with all
//! aboard, end in this step and are in none of the numbers (`craft::ends_here`), nor are missiles (`missiles`). Nothing is
//! put right by all this: the owner of a thing is told with its making, and with every change of it.
//! ROCKS, WITH ALL THAT HANGS ON THEM, ARE IN NONE OF THESE, but in `sown_wh_rocks`, each PC's own: X4 makes them out of their
//! fields for whoever looks on, on that PC alone and when he comes. MEASURED (rocks147-0562, hand-over of 4fa79 by 6,500):
//! `sown_wh_things` 168 more on PC 1 and `sown_wh_made` 112 more on PC 2, `sown_wh_nobodys` 56 more on PC 1. In the
//! 100 steps before PC 2 had made 185 rocks and things on them anew, when player 2 came, under numbers of its own list, and PC 1
//! none; that the numbers parted by these alone is INFERENCE, and they say it themselves now. All five were unlike to the end of
//! such a game, and so said nothing of anything else. Who lacks a rock is found and told by the looks (`equal`, `singled`); whose a
//! rock is that somebody has to do with is told by `region_things`.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::{Address, Cell, Row, registry};

use super::{attention, built, craft, hangs, leave, missiles, region_things, values};
use crate::players::factions::faction_present;

/// Things asked for in sectors that were handed over: those that were there before, those made under an owner.
static THINGS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Those of both that belong to nobody.
static NOBODYS: AtomicU64 = AtomicU64::new(0);
/// All of either with whom they belong to, in whatever order.
static SUMS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Rocks and what hangs on them.
static ROCKS: AtomicU64 = AtomicU64::new(0);

/// What one hand-over counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Counts {
    /// See `THINGS`,
    pub(super) things: [u64; 2],
    /// `NOBODYS`,
    pub(super) nobodys: u64,
    /// `SUMS`
    pub(super) sums: [u64; 2],
    /// and `ROCKS`.
    pub(super) rocks: u64,
}

impl Counts {
    /// The thing with the key `key` in the sector `sector`, that is of no rock, belongs to `owner` (see `of`). `is_made`: it was made
    /// while the sector had an owner.
    pub(super) fn add(&mut self, [sector, key, owner]: [u64; 3], is_made: bool) {
        let sort = usize::from(is_made);
        self.things[sort] += 1;
        self.nobodys += u64::from(owner == 0);
        self.sums[sort] = self.sums[sort].wrapping_add(of(sector, key, owner));
    }
}

/// Another session begins.
pub(super) fn forget() {
    THINGS.iter().chain(&SUMS).chain([&NOBODYS, &ROCKS]).for_each(|own| own.store(0, Relaxed));
}

/// The number for the thing with the key `key` that belongs to the faction with the name `owner`, 0: to nobody, in the
/// sector `sector`.
pub(super) fn of(sector: u64, key: u64, owner: u64) -> u64 {
    built::more(sector, key, owner, 1)
}

/// Every PC in the same step: the sector with the key `sector` is handed over, and `met` are the runtime IDs of all in it.
pub(super) fn handed(sector: u64, met: &[Cell<u64>]) {
    let mut counts = Counts::default();
    for runtime in met.iter().map(Cell::get) {
        let thing = registry::find(runtime).map(Address::of);
        let Some((thing, key)) = thing.zip(leave::key_by_all(runtime)) else {
            continue;
        };
        if hangs::ship_over(thing).is_some_and(craft::ends_here) {
            continue;
        }
        if attention::whole_of(thing).is_some_and(missiles::is_one) {
            continue; // on one PC alone, and it is about to end there
        }
        if attention::chain(thing).any(region_things::is_rock) {
            counts.rocks += 1;
            continue;
        }
        let faction = faction_present::owner_of(Opaque::of_value(thing.value()));
        let owner = Some(faction).filter(|own| !own.is_null()).and_then(values::name_hash).unwrap_or(0);
        counts.add([sector, key, owner], leave::only_here(runtime));
    }
    for sort in 0..2 {
        THINGS[sort].fetch_add(counts.things[sort], Relaxed);
        SUMS[sort].fetch_add(counts.sums[sort], Relaxed);
    }
    NOBODYS.fetch_add(counts.nobodys, Relaxed);
    ROCKS.fetch_add(counts.rocks, Relaxed);
}

/// The part of the `PERF_FRESH` row: all but the rocks the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wh_things", THINGS[0].load(Relaxed));
    row.u64("sown_wh_made", THINGS[1].load(Relaxed));
    row.u64("sown_wh_nobodys", NOBODYS.load(Relaxed));
    row.hex64("sown_wh_sum", SUMS[0].load(Relaxed));
    row.hex64("sown_wh_made_sum", SUMS[1].load(Relaxed));
    row.u64("sown_wh_rocks", ROCKS.load(Relaxed));
}
