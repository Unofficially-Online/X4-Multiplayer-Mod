//! HULL AND SHIELDS OF ALL THAT IS NO SHIP, IN A SECTOR THAT FLIES WHILE ALL PCs LOOK WHETHER IT IS EQUAL (`equal`, `flies`): the
//! modules, turrets and shield generators of its stations, satellites, rocks.
//! The last turn tells the hull and the shields of everything there is. A sector a player is in goes on between that turn and its
//! opening, and on each PC the shots of these steps hit for themselves. The looks compared the ships with all that is in them, the
//! guns of the stations (`forts`) and what drifts (`adrift`); of everything else they saw only that it is there. So a module could
//! come out of such a hand-over with less hull on one PC than on the other, and nobody saw it.
//! MEASURED in the sums of 49 games (SECTOR_OWNER_SUMS, part `health`): at the opening of 4fa79, where two fleets fight at a
//! station, the sum of the hulls and shields was otherwise in gate32-df (7,464), gate33-df (1,864), gate34-df (1,802) and
//! gate36-dfw (1,892), and still 40 steps later, while all ships that were named were alike. In gate36-dfw a script that adds up
//! the hulls near its target (order.fight.attack.object) wrote another number on one PC, 6 and 82 steps behind the opening. That
//! it was hits on such things is an INFERENCE.
//! WHAT IS DONE. In a look at a sector that flies all of its things that are in no ship and not whole have one number together,
//! like a ship. Where it is otherwise the owner tells how much each of them has left, with the ships of the round (`again`), and
//! in the step those are put every PC, his too, gives them that; and one he did not tell is whole. A hull is set as X4 sets one
//! (`SET_HULL`), for a turret stops where it has too little and goes on where it has enough again. Shields are written, as a turn
//! does.
//! IT DOES NOT HOLD A SECTOR FOR EVER: behind `ROUNDS` rounds the looks go on without them, as without the guns. In a sector that
//! stands nobody hits anything between the turn and the opening: nothing is done there.
//! NOT COVERED: what was shot to pieces on one PC alone, and what has shields of another kind there: that is counted (`odd`) and
//! left as it is. And who hit it last (`own_snap/hits_of.h`).
//!
//! `sown_wu_told`: sectors whose things were told and set, `sown_wu_things`: how many were told, `sown_wu_sum`: which, when, and
//! what they had then: the same on every PC, and above 0 they say that this stands. `sown_wu_looks`: numbers made of a sector, and
//! `sown_wu_left`: looks without them behind those rounds: the same, too; no fault by itself, one only where `health` is unlike in
//! the row of that opening (`sums`, a test's). Each PC's own: `sown_wu_taken`: things that had
//! more or less here, `sown_wu_whole`: those of them the owner had whole, `sown_wu_last`: the key of the last one; `sown_wu_odd`:
//! see above, goal 0; `sown_wu_failed`: sectors with more than have room or whose piece is none, must be 0; and `sown_wu_us`, the
//! longest time one took.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::shield_group::proposed as shield_group;
use x4::data::{class_id, component, destructible, shield_modifiers, thread_state};
use x4::{Address, Cell, Row, gate, lockstep, os, registry, tls};

use super::berths::function;
use super::events::count;
use super::travel::MET;
use super::{again, forts, hangs, hurt, leave, local, pieces, strewn};
use crate::determinism::physics::shield_state;

/// X4 sets how much hull a thing has: the thing, the hull. It says what it has then: no more than there is at most and no less
/// than the least it may have. Whoever listens for a thing that stops or goes on with its work hears of it.
type SetHullFn = extern "C" fn(Address, f64) -> f64;
/// See `SetHullFn`,
const SET_HULL: u32 = 0x51_d0d0;
/// with the SHA-256 of its first 16 bytes, the same on 9.00 and in GOG's 634655; `trade::sites` looks at them.
pub(super) const CALLED: [(u32, &CStr); 1] =
    [(SET_HULL, c"2e52715e4f144f15571e8fc949b80dbf473957e1bcdc7188e8089de01e91b08f")];

/// Words of a thing, and the bytes they are.
const WORDS: usize = 5;
const BYTES: usize = WORDS * size_of::<u64>();
/// A thing that is not whole: its key, how much hull it has, and of its shields how much is left, since when, and how much there
/// is at most. All but the key are the bits of X4's numbers; full shields have their most and no time, and where there are none
/// all three are 0.
pub(super) type Wound = [u64; WORDS];

/// Things that are not whole in one sector, at most.
const MOST: usize = 1 << 13;
/// What the piece of a sector begins with, "SOWOUN01": a ship's begins with its key.
const MAGIC: u64 = 0x3130_4e55_4f57_4f53;
/// That, and the key of the sector.
const HEAD: usize = 2 * size_of::<u64>();
/// The name of a sector's things in a look and in its record is its key turned over like a station's (`forts`), and otherwise
/// here.
const MARK: u64 = 1 << 56;
/// X4 takes less hull than this for none (0xf0a40).
const NOTHING: f64 = 1e-7;

/// The things of the sector that is read now, on the frame thread.
static THOSE: [Cell<Wound>; MOST] = [const { Cell::new([0; WORDS]) }; MOST];

/// See the head.
static TOLD: AtomicU64 = AtomicU64::new(0);
static THINGS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static LOOKS: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);
static TAKEN: AtomicU64 = AtomicU64::new(0);
static WHOLE: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static ODD: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
static US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&TOLD, &THINGS, &SUM, &LOOKS, &LEFT, &TAKEN, &WHOLE, &LAST, &ODD, &FAILED, &US];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Look number `round` of a hand-over is about these, too. Counts those that are not.
pub(super) fn are_in(round: u32) -> bool {
    let is_so = round <= forts::ROUNDS;
    LEFT.fetch_add((!is_so).into(), Relaxed);
    is_so
}

/// What the things of the sector with this key go by.
pub(super) const fn name_of(key: u64) -> u64 {
    forts::name_of(key) ^ MARK
}

/// The key of the sector whose things go by `name`; None: it is the key or the name of something else.
pub(super) fn key_of(name: u64) -> Option<u64> {
    let is_sector = |own: Address| {
        own.component().and_then(|own| own.is_class(component::CLASS_SECTOR as i32)) == Some(true)
    };
    // It turns over as it was turned.
    Some(name_of(name)).filter(|&key| leave::here(name).is_none() && leave::here(key).is_some_and(is_sector))
}

/// How much a live thing has left, as X4 has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Has {
    /// Its hull,
    pub(super) hull: f64,
    /// how much that is at most, 0: it has none;
    pub(super) most: f64,
    /// what a `Wound` says of its shields,
    pub(super) shields: [u64; 3],
    /// how much is left of them when they are full, 0: it has none,
    pub(super) full: f64,
    /// and whether they are; so are none.
    pub(super) are_full: bool,
}

impl Has {
    /// What is told of it under this `key`; None: it is whole.
    pub(super) fn wound(&self, key: u64) -> Option<Wound> {
        let is_whole = self.are_full && (self.most < NOTHING || self.hull == self.most);
        (!is_whole).then(|| wound(key, self.hull, self.shields))
    }

    /// What it has when it is whole.
    pub(super) fn whole(&self, key: u64) -> Wound {
        let hull = if self.most < NOTHING { self.hull } else { self.most };
        wound(key, hull, [self.full.to_bits(), 0, self.shields[2]])
    }

    /// It can become as `told`: it has as much of shields at most, and neither has nothing left alone.
    pub(super) fn can_be(&self, told: &Wound) -> bool {
        let is_gone = |hull: f64| hull < NOTHING;
        self.shields[2] == told[4] && is_gone(self.hull) == is_gone(f64::from_bits(told[1]))
    }
}

/// The words of a thing.
const fn wound(key: u64, hull: f64, [left, since, most]: [u64; 3]) -> Wound {
    [key, hull.to_bits(), left, since, most]
}

/// What has the shields of the live thing `own`; null: nothing.
fn shields_of(own: Address) -> Address {
    own.offset(destructible::SHIELD_GROUP).load_plain()
}

/// How much is in the shields of `group` when they are full; 0: there are none. What `shield_state` finds full has that much.
fn fullest(group: Address) -> f64 {
    if group.is_null() {
        return 0.0;
    }
    let more = group.offset(shield_group::MODIFIERS).load_plain::<Address>();
    let factor = if more.is_null() {
        1.0
    } else {
        more.offset(shield_modifiers::proposed::FACTORS).load_plain::<f32>()
    };
    f64::from(factor) * group.offset(shield_group::MAXIMUM).load_plain::<f64>()
}

/// How much the live thing `own` has left; None: X4 keeps its shields otherwise.
fn has(own: Address) -> Option<Has> {
    let (hull, most) = (own.offset(destructible::HULL).load_plain::<f64>(), hurt::most(own));
    let group = shields_of(own);
    if group.is_null() {
        return Some(Has { hull, most, shields: [0; 3], full: 0.0, are_full: true });
    }
    let (left, since) = shield_state::value_at(own, tls::block_load(thread_state::GAME_TIME)?)?;
    let full = fullest(group);
    let shields = [left.to_bits(), since.to_bits(), group.offset(shield_group::MAXIMUM).load_plain::<u64>()];
    Some(Has { hull, most, shields, full, are_full: full < NOTHING || since == 0.0 && left == full })
}

/// The live thing `own` was never hurt, or its shields came to their most again in a step in which X4 looked: nearly everything.
/// What `has` says of it would be whole, and costs more.
fn is_whole(own: Address) -> bool {
    let [hull, most] = [own.offset(destructible::HULL).load_plain::<f64>(), hurt::most(own)];
    let group = shields_of(own);
    let full = fullest(group);
    let are_full = || full < NOTHING || group.offset(shield_group::VALUE).load_plain::<f64>() == full;
    (most < NOTHING || hull == most) && are_full()
}

/// Each live thing of `sector` that can be hurt, is in no ship and is not whole goes to `visit`, with its key. None: too many are
/// there.
fn each(sector: Address, mut visit: impl FnMut(Address, Wound)) -> Option<()> {
    let count = pieces::under(sector, &MET)?;
    for runtime in MET[..count].iter().map(Cell::get) {
        let Some(own) = registry::find(runtime) else { continue };
        if own.is_class(class_id::proposed::DESTRUCTIBLE as i32) != Some(true) {
            continue;
        }
        let own = Address::of(own);
        if is_whole(own) {
            continue;
        }
        let Some(wound) = has(own).and_then(|has| has.wound(0)) else { continue };
        if strewn::is_shot_at(own) || hangs::ship_over(own).is_some() {
            continue; // each PC has the first ones near its own player, and what a ship has is in its number
        }
        if let Some(key) = leave::key_by_all(runtime) {
            visit(own, [key, wound[1], wound[2], wound[3], wound[4]]);
        }
    }
    Some(())
}

/// The things of `all` in the order of their keys.
pub(super) fn in_order(all: &mut [Wound]) -> &[Wound] {
    all.sort_unstable();
    all
}

/// The first `count` of `THOSE`.
fn room(count: usize) -> &'static mut [Wound] {
    slice_mut(THOSE.as_ptr().cast::<Wound>().cast_mut(), count)
}

/// Everything in the live `sector` that is in no ship and not whole. None: it has no room.
fn those(sector: Address) -> Option<&'static [Wound]> {
    let mut used = 0;
    each(sector, |_, own| {
        THOSE.get(used).into_iter().for_each(|to| to.set(own));
        used += 1;
    })?;
    (used <= MOST).then(|| in_order(room(used)))
}

/// One number of these, never 0.
pub(super) fn number_of(all: &[Wound]) -> u32 {
    let sum = all.iter().flatten().fold(all.len() as u64, |sum, &word| lockstep::mix(sum ^ word));
    (sum >> u32::BITS) as u32 | 1
}

/// `what` came of a sector since the count `from`: how long it took, and whether it was anything.
fn done<T>(from: i64, what: Option<T>) -> Option<T> {
    US.fetch_max(pieces::us_since(from), Relaxed);
    FAILED.fetch_add(what.is_none().into(), Relaxed);
    what
}

/// One number of the things of the sector with this runtime ID, and two bits of it as `equal` has them of a ship's hull, its first
/// part. None: it could not be read.
pub(super) fn number(runtime: u64) -> Option<(u32, u64)> {
    let from = os::performance_counter();
    count(&LOOKS);
    let all = registry::find(runtime).map(Address::of).and_then(those);
    done(from, all).map(number_of).map(|sum| (sum, u64::from(sum >> 1 & 3)))
}

/// Write down how much the things of the sector with this key have left; the bytes, None: it could not be done.
pub(super) fn write(room: &mut [u8], key: u64) -> Option<usize> {
    let from = os::performance_counter();
    done(from, leave::here(key).and_then(those).and_then(|all| lay(room, key, all)))
}

/// The piece of the sector `key` with the things `all`; its bytes, None: too little room.
pub(super) fn lay(room: &mut [u8], key: u64, all: &[Wound]) -> Option<usize> {
    let bytes = HEAD + size_of_val(all);
    let words = [MAGIC, key].into_iter().chain(all.iter().flatten().copied());
    for (to, word) in room.get_mut(..bytes)?.chunks_exact_mut(size_of::<u64>()).zip(words) {
        to.copy_from_slice(&word.to_le_bytes());
    }
    Some(bytes)
}

/// The key of a piece `lay` made, and its things; None: it is another one.
pub(super) fn read(piece: &[u8]) -> Option<(u64, impl Iterator<Item = Wound>)> {
    let word = |from: &[u8]| from.first_chunk().map_or(0, |own| u64::from_le_bytes(*own));
    let (head, rest) = piece.split_at_checked(HEAD)?;
    let is_one = word(head) == MAGIC && rest.len().is_multiple_of(BYTES);
    let thing = move |own: &[u8]| core::array::from_fn(|at| word(&own[at * size_of::<u64>()..]));
    is_one.then(|| (word(&head[size_of::<u64>()..]), rest.chunks_exact(BYTES).map(thing)))
}

/// The piece is one of these.
pub(super) fn is_piece(piece: &[u8]) -> bool {
    read(piece).is_some()
}

/// The live thing `own` has so much left as `told` from now on. Whether it had more or less.
fn set(own: Address, told: &Wound) -> bool {
    let Some(has) = has(own).filter(|has| has.can_be(told)) else {
        count(&ODD);
        return false;
    };
    let hull = f64::from_bits(told[1]);
    let is_hulls = has.hull.to_bits() != told[1];
    if is_hulls {
        local::by_some(|| function::<SetHullFn>(SET_HULL)(own, hull));
        own.offset(destructible::HULL).store_plain(hull); // X4 leaves less than `NOTHING` as it is
    }
    let is_shields = has.shields[..2] != told[2..4];
    if is_shields {
        let group = shields_of(own);
        group.offset(shield_group::VALUE).store_plain(told[2]);
        group.offset(shield_group::CHANGED_TIME).store_plain(told[3]);
    }
    let is_so = is_hulls || is_shields;
    if is_so {
        count(&TAKEN);
        LAST.store(told[0], Relaxed);
    }
    is_so
}

/// Every PC, its owner's too, in the step the ships of its round are put, behind them: the things of the sector have so much left
/// as `piece` says, and all others are whole. What all have then, in one number, as `pieces::put_staying` says it; None: the
/// sector is not here, or it could not be done.
pub(super) fn put(piece: &[u8]) -> Option<[u64; 2]> {
    let from = os::performance_counter();
    let is_set = read(piece).and_then(|(key, all)| {
        let sector = leave::here(key)?;
        let mut used = 0;
        for own in all {
            THOSE.get(used)?.set(own);
            used += 1;
        }
        let told = in_order(room(used));
        each(sector, |own, here| {
            if told.binary_search_by_key(&here[0], |own| own[0]).is_err()
                && let Some(has) = has(own)
            {
                WHOLE.fetch_add(set(own, &has.whole(here[0])).into(), Relaxed);
            }
        })?;
        for own in told {
            match leave::here(own[0]) {
                Some(thing) => _ = set(thing, own),
                None => count(&ODD),
            }
        }
        THINGS.fetch_add(told.len() as u64, Relaxed);
        Some((key, number_of(those(sector)?)))
    });
    let (key, number) = done(from, is_set)?;
    count(&TOLD);
    SUM.store(again::sum(SUM.load(Relaxed), key, gate::tick(), number.into()), Relaxed);
    Some([lockstep::mix(number.into()), 0])
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_wu_told", TOLD.load(Relaxed)).u64("sown_wu_things", THINGS.load(Relaxed));
    row.hex64("sown_wu_sum", SUM.load(Relaxed)).u64("sown_wu_looks", LOOKS.load(Relaxed));
    row.u64("sown_wu_left", LEFT.load(Relaxed)).u64("sown_wu_taken", TAKEN.load(Relaxed));
    row.u64("sown_wu_whole", WHOLE.load(Relaxed)).hex64("sown_wu_last", LAST.load(Relaxed));
    row.u64("sown_wu_odd", ODD.load(Relaxed)).u64("sown_wu_failed", FAILED.load(Relaxed));
    row.u64("sown_wu_us", US.load(Relaxed));
}
