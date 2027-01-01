//! WHERE A MINED ROCK LAY. In a sector one PC works out for all, each PC has a rock where it came to lie there. One made out of
//! a region is laid where X4 finds room near the told place, and what drifts goes its own way until a turn puts it right. When a
//! miner has used a rock up, it ends by a record, in the same step on every PC, and all of them hear of it at once (`events`).
//! Four scripts of X4's wait for that: they take a place within the rock, and Kha'ak may come out there.
//! MEASURED: near07-long, step 12,372, the rock lay 142 m further on one PC than on the other, and in another place of its
//! space by 545 m; trade2-0507, step 8,467, by 23 m. No Kha'ak came either time. If some had, each PC would have made them in
//! another place.
//!
//! So the owner tells where the rock lies, and how it is turned, just before its end (`records::MINED`, numbers as `flown`
//! packs them; the second one says by how much its ore is multiplied, `broken_ore`), and a script of any PC that asks for the
//! rock's place, or how far it is from something, gets that, on the owner's PC too. The rock itself stays where it is: it is gone
//! in the same step.
//! Which ends these are is X4's word (0x516ae0): it has things fall out of what ends, and raises the event there, but not for the
//! reasons in `SILENT`. The first form of this had it the wrong way round and told the rocks that ended for the reason 1, which
//! nobody hears of. MEASURED on kit 0510: near10-long told 24 rocks, none in a step in which a script heard of one, and in step
//! 22,234 the scripts of the two PCs took two places; test-goon-0510 the same in step 19,597. `sown_mr_asked` was 0 in both.
//!
//! THE ROCK ITSELF goes first (`region_things::ends`). A PC whose player is elsewhere puts a rock back into its field, and what is
//! in one is each PC's own. MEASURED in sr11b-still (0511, four players): eight rocks were mined away. The four made later,
//! which their owner had told, were alike on all PCs. Of the four made in step 146 two PCs lacked the first, the third and the
//! fourth, and no two PCs had the same number of its ware in one. So in step 4,229 a script threw for Kha'ak on two PCs of four,
//! and the game parted.
//! Now each PC makes such a rock again in the step of its end, and all have the same in it. When it can not be told nobody
//! hears of its end, on no PC (`sown_ev_rocks_alone`).
//!
//! `sown_mr_told` counts these records and `sown_mr_sum` is made of them, `sown_mr_asked` counts the climbs of scripts that
//! began at such a rock: the same on every PC. `sown_mr_far`: the most centimetres a rock lay from there on this PC, each PC's own;
//! above 0 on one of them this was needed. `sown_mr_untold`: rocks with no place that could be told, goal 0.
//! Not covered: a rock whose end the owner tells some time ahead (`leave`): its place is each PC's own then. And a script that
//! asks for a rock's place before its end; none of X4's own does (READING: they have a rock from this event alone).
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::math::sqrt;
use x4::{Address, Cell, Row, gate, lockstep};

use super::attention::runtime_of;
use super::events::count;
use super::records::{self, Numbers};
use super::told::Flight;
use super::{answers, broken_ore, crystals, flown, laid_out, leave, looks, region_things, share, told};

/// X4's number of the class of rocks.
const ROCK: i32 = 4;
/// X4's reasons for an end in which nothing falls out of a thing: no script hears of such a rock.
const SILENT: [u32; 10] = [1, 3, 4, 0xc, 0xd, 0x10, 0x11, 0x12, 0x13, 0x14];
/// Rocks whose end was told last, at most: a script asks in the same step or the next one.
const LAST: usize = 1 << 5;
/// The random word's domain of `SUM`, "X4LMINED".
const DOMAIN: u64 = 0x5834_4c4d_494e_4544;

/// A rock that was mined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rock {
    /// Its key; 0: none.
    pub(super) key: u64,
    /// The key of the sector it lay in,
    pub(super) sector: u64,
    /// and where in there.
    pub(super) at: Flight,
}

impl Rock {
    /// None.
    const NONE: Self = Self {
        key: 0,
        sector: 0,
        at: Flight { pose: Flight::MIDDLE, speed: [0.0; 8], parent: 0, duty: 0, dock: 0 },
    };
}

/// Those told last: the same on every PC.
static ROCKS: [Cell<Rock>; LAST] = [const { Cell::new(Rock::NONE) }; LAST];
/// How many there were in all.
static COUNT: AtomicUsize = AtomicUsize::new(0);

/// Such records,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// one number made of them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and climbs that began at what one said: all the same on every PC.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// The most centimetres between that place and the rock here.
static FAR: AtomicU64 = AtomicU64::new(0);
/// Rocks nobody could be told the place of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &SUM, &ASKED, &FAR, &UNTOLD].into_iter().for_each(|own| own.store(0, Relaxed));
    COUNT.store(0, Relaxed);
    ROCKS.iter().for_each(|own| own.set(Rock::NONE));
}

/// Scripts hear of a rock that ends for `reason`.
pub(super) fn is_heard(reason: u32) -> bool {
    !SILENT.contains(&reason)
}

/// The owner is about to tell the end of the live `victim` with the key `key`, for `reason`, in the sector with the key
/// `sector`: the rock goes first, and where it lies, when it is one and scripts hear of it. True: every PC has it then. None:
/// it is not for this to say.
pub(super) fn ends(victim: Address, key: u64, reason: u32, sector: u64) -> Option<bool> {
    if !is_heard(reason) || !laid_out::is(victim, ROCK) {
        return None;
    }
    let all_have = region_things::ends(victim);
    let flight = leave::here(sector).and_then(|space| flown::flight_in_space(victim, space));
    let numbers = flight
        .and_then(|at| flown::numbers_of([key, broken_ore::word_for(victim), sector], &at, gate::tick()));
    if !numbers.is_some_and(|numbers| records::tell(records::MINED, &numbers)) {
        count(&UNTOLD);
    }
    crystals::is_used(sector, key);
    all_have
}

/// Every PC in the same step, the owner too: the rock with that key ends soon, and lies there for all scripts.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let &[key, ore, sector, ..] = numbers;
    broken_ore::notes(key, ore);
    let rock = Rock { key, sector, at: flown::flight_in(numbers) };
    ROCKS[COUNT.fetch_add(1, Relaxed) % LAST].set(rock);
    count(&TOLD);
    let all = numbers.iter().fold(0, |all, &own| lockstep::mix(all ^ own));
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, all, 0, 0), Relaxed);
    let space = leave::here(sector);
    let own = leave::here(key).zip(space).and_then(|(own, space)| share::place_in(own, space));
    if let Some(own) = own {
        FAR.fetch_max(centimetres(own, &rock.at), Relaxed);
    }
}

/// Centimetres between `own` and where `at` says.
pub(super) fn centimetres(own: [f32; 3], at: &Flight) -> u64 {
    let [x, y, z, ..] = at.pose;
    (sqrt(share::distance(own, [x, y, z])) * 100.0) as u64
}

/// The last word of `rocks` about the one with the key `key`.
pub(super) fn of(rocks: impl DoubleEndedIterator<Item = Rock>, key: u64) -> Option<Rock> {
    rocks.rev().find(|rock| key != 0 && rock.key == key)
}

/// Where the climb of a script from outside begins that asks for the place of the live `own`, when that is such a rock: its
/// sector, and how it lies there.
pub(super) fn lies(own: Address) -> Option<(Address, Flight)> {
    let many = COUNT.load(Relaxed);
    if many == 0 || !laid_out::is(own, ROCK) {
        return None;
    }
    let key = leave::key_by_all(runtime_of(own))?;
    let rock = of((many.saturating_sub(LAST)..many).map(|at| ROCKS[at % LAST].get()), key)?;
    let sector = leave::here(rock.sector)?;
    if told::is_common() && !answers::asking() && !looks::is_checking() {
        count(&ASKED);
    }
    Some((sector, rock.at))
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_mr_told", TOLD.load(Relaxed));
    row.hex_u64("sown_mr_sum", SUM.load(Relaxed));
    row.u64("sown_mr_asked", ASKED.load(Relaxed));
    row.u64("sown_mr_far", FAR.load(Relaxed));
    row.u64("sown_mr_untold", UNTOLD.load(Relaxed));
}
