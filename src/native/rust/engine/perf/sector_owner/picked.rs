//! What a ship has in its holds when it picks something up, for the scripts that run on every PC. In a sector one PC works out
//! for all a miner fills its holds on that PC alone, and on the others they are what the last turn brought. X4's mission to
//! watch over a faction's miners asks at each piece they pick up whether that was enough, and sends all of them home when the
//! last one has it (READING): it would go on at another piece, and in another step, on each PC.
//!
//! So the event brings its own (`events`): the wares the ship had at that moment, how much of each, and how much more of it
//! would have gone in, as X4 answers a script there. While the event is handed over the scripts get that, on the owner's PC
//! too, where the ship has picked up more since. A ware it did not have then is one there is nothing of.
//!
//! `sown_pu_told` counts such events and `sown_pu_asked` the questions, `sown_pu_sum` is made of all that was told and
//! answered: equal on every PC, or this does not do what it says. `sown_pu_otherwise`: answers X4 would have given
//! otherwise on this PC. `sown_pu_full`: ships with more wares than an event has room for, of which nothing is told; must
//! be 0.
//! Not covered: how much more goes in of a ware the ship had none of (`sown_pu_untold`), the holds as a whole and as a list,
//! and every other event: there a script gets what this PC has.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::property_path::proposed as property_path;
use x4::data::{class_id, component, value};
use x4::{Address, Cell, Row, gate, guard, lockstep, registry};

use super::events::count;
use super::trade::{deal, holds};
use super::values::{Reader, Writer};
use super::{Decides, decides, hurt, leave, local};

/// X4's event of an object that picked something up, `event_object_picked_up_object`: that object first.
pub(super) const PICKED_UP: u32 = 0x532;
/// X4's number for `cargo`,
pub(super) const CARGO: u32 = 0xb0;
/// and for what a script asks of a ware in it: `count` and `free`.
const OF_WARE: [u32; 2] = [0xf4, 0x18e];
/// X4's number for the class of what has holds.
const CONTAINER: i32 = class_id::proposed::CONTAINER as i32;
/// Wares of one ship that are told at most: who mines has one or two.
pub(super) const WARES: usize = 16;

/// A ware's key, how much of it a ship has and how much more goes in.
type Ware = (u64, [u32; 2]);

/// What a ship has in its holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Holds {
    /// The ship: its portable key as it is told, its runtime ID here. 0: nothing is told.
    pub(super) ship: u64,
    /// Its wares, and behind them zeros.
    pub(super) wares: [Ware; WARES],
}

impl Holds {
    /// Nothing is told.
    pub(super) const NONE: Self = Self { ship: 0, wares: [(0, [0; 2]); WARES] };

    /// Its words, as they are told.
    pub(super) fn put(&self, mut word: impl FnMut(u32)) {
        let mut long = |own: u64| [own as u32, (own >> 32) as u32].into_iter().for_each(&mut word);
        long(self.ship);
        if self.ship == 0 {
            return;
        }
        let wares = self.wares.iter().take_while(|ware| ware.0 != 0);
        long(wares.clone().count() as u64);
        for &(key, [many, free]) in wares {
            long(key);
            long(u64::from(free) << 32 | u64::from(many));
        }
    }

    /// From its words; None: they are cut short.
    pub(super) fn read(from: &mut Reader<'_>) -> Option<Self> {
        let mut own = Self { ship: from.long()?, ..Self::NONE };
        if own.ship == 0 {
            return Some(own);
        }
        let many = usize::try_from(from.long()?).ok()?;
        for ware in own.wares.get_mut(..many)? {
            *ware = (from.long()?, [from.word()?, from.word()?]);
        }
        Some(own)
    }

    /// The answer to the question `which` of `OF_WARE` about the ware `key`. None: nobody knows how much more would go in of
    /// what it did not have.
    pub(super) fn answer(&self, key: u64, which: usize) -> Option<u32> {
        match self.wares.iter().find(|ware| ware.0 == key) {
            Some(ware) => Some(ware.1[which]),
            None => (which == 0).then_some(0),
        }
    }
}

/// What the ship of the event that is handed over now had in its holds then.
static THEN: Cell<Holds> = Cell::new(Holds::NONE);

/// Events that told of a ship's holds: the same on every PC, as are
static TOLD: AtomicU64 = AtomicU64::new(0);
/// the questions that got an answer from that,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// one number made of both in order,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and the questions about a ware nothing was told of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Answers X4 would have given otherwise on this PC.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Ships with more wares than an event has room for.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    THEN.set(Holds::NONE);
    [&TOLD, &ASKED, &SUM, &UNTOLD, &OTHERWISE, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// `own` goes into the number.
fn sum(own: [u64; 4]) {
    let [what, key, many, free] = own;
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), what, key, many, free), Relaxed);
}

/// X4's own answer to a script that asks the live `ship` for `cargo.{ware}` and there for `property`, both values as X4 lays
/// them out; what it answers is another.
pub(super) fn x4s(ship: Address, ware: [u64; 2], property: [u64; 2]) -> Option<[u64; 2]> {
    hurt::answered_along(ship, CARGO, &[ware, property])
}

/// What the live `ship` has in its holds now; `NONE`: too much, or nothing with a name.
fn read(key: u64, ship: Address) -> Holds {
    let mut own = Holds { ship: key, ..Holds::NONE };
    let mut places = own.wares.iter_mut();
    let is_whole = holds::wares_in(ship, |name, _| {
        let ware = [u64::from(value::SCRIPT_VALUE_TYPE_WARE), deal::ware_of(name)?.value() as u64];
        let of = |number: u32| {
            x4s(ship, ware, [u64::from(value::proposed::TYPE_PROPERTY), u64::from(number)])
                .map(|own| own[1] as u32)
        };
        let [many, free] = OF_WARE.map(of);
        *places.next()? = (name, [many?, free?]);
        Some(())
    });
    if is_whole.is_none() {
        count(&FULL);
        return Holds::NONE;
    }
    own
}

/// The owner, while the event `keyword` from its sector `sector` is raised for the thing `runtime`: what it has in its holds.
/// Nothing is written for any other event.
pub(super) fn beside(out: &mut Writer<'_>, sector: u64, keyword: u32, runtime: u64) {
    if keyword != PICKED_UP {
        return;
    }
    let ship = registry::find(runtime).map(Address::of).filter(|own| {
        let is_container = own.component().and_then(|own| own.is_class(CONTAINER)) == Some(true);
        is_container && local::sector_key(own.value()) == sector
    });
    let own = ship.zip(leave::key_told(runtime)).map_or(Holds::NONE, |(ship, key)| read(key, ship));
    own.put(|word| out.word(word));
}

/// What `beside` wrote for the event `keyword` at the beginning of `bytes`, and what comes behind it; None: it is cut short.
pub(super) fn split(keyword: u32, bytes: &[u8]) -> Option<(Holds, &[u8])> {
    if keyword != PICKED_UP {
        return Some((Holds::NONE, bytes));
    }
    let mut from = Reader(bytes);
    let own = Holds::read(&mut from)?;
    Some((own, from.0))
}

/// Every PC in the same step: an event is handed over by `work`, and `told` was so when it happened.
pub(super) fn as_then(told: Holds, work: impl FnOnce()) {
    if told.ship == 0 {
        return work();
    }
    count(&TOLD);
    for (key, [many, free]) in told.wares.into_iter().take_while(|ware| ware.0 != 0) {
        sum([told.ship, key, many.into(), free.into()]);
    }
    let before = THEN.get();
    THEN.set(Holds { ship: leave::runtime_of(told.ship), ..told });
    guard::finally(work, || THEN.set(before));
}

/// An event is handed over that told of a ship's holds.
pub(super) fn has_told() -> bool {
    THEN.get().ship != 0
}

/// What a script asks of a hold, further along its way: a ware, and `count` or `free` of that.
pub(super) struct Asked {
    /// The ware's key,
    pub(super) key: u64,
    /// its place in `OF_WARE`: 0 is `count`,
    pub(super) which: usize,
    /// and both as they stand on the way.
    pub(super) ware: [u64; 2],
    /// See above.
    pub(super) property: [u64; 2],
}

impl Asked {
    /// The question on `way` has its answer: the way is at its end.
    pub(super) fn is_answered(&self, way: Address) {
        let many = way.offset(property_path::MANY).load_plain::<usize>();
        way.offset(property_path::NEXT).store_plain(many);
    }
}

/// What is asked of a hold on `way`; None: something else.
pub(super) fn asked(way: Address) -> Option<Asked> {
    let [next, many] =
        [property_path::NEXT, property_path::MANY].map(|at| way.offset(at).load_plain::<usize>());
    if next.checked_add(2) != Some(many) {
        return None;
    }
    let at = way.load_plain::<Address>().offset(next * size_of::<[u64; 2]>());
    let [ware, property] = at.load_plain::<[[u64; 2]; 2]>();
    if [ware[0] as u32, property[0] as u32] != [value::SCRIPT_VALUE_TYPE_WARE, value::proposed::TYPE_PROPERTY]
    {
        return None;
    }
    let which = OF_WARE.iter().position(|&own| own == property[1] as u32)?;
    let key = deal::ware_key(Address::new(ware[1] as usize))?;
    Some(Asked { key, which, ware, property })
}

/// A script that every PC runs (`is_common`), or that of a ship outside, asks for the holds of the object at `object`, and
/// further along `way`. X4's value it gets for all of that, and the way is at its end; None: X4's own answer is right.
pub(super) fn answer(object: usize, way: Address, is_common: bool) -> Option<[u64; 2]> {
    let then = THEN.get();
    let ship = Address::new(object);
    if then.ship == 0
        || ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>() != then.ship
        || decides(local::sector_key(object)) == Decides::Everyone
    {
        return None;
    }
    let asked = asked(way)?;
    let Asked { key, which, ware, property } = asked;
    let Some(own) = then.answer(key, which) else {
        count(&UNTOLD);
        return None;
    };
    let [kind, held] = x4s(ship, ware, property)?;
    if is_common {
        count(&ASKED);
        sum([which as u64, key, own.into(), 0]);
    }
    if held as u32 != own {
        count(&OTHERWISE);
    }
    asked.is_answered(way);
    Some([kind, u64::from(own)])
}

/// The part of the `PERF_UNLIKE` row. All but the last two are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pu_told", TOLD.load(Relaxed));
    row.u64("sown_pu_asked", ASKED.load(Relaxed));
    row.hex64("sown_pu_sum", SUM.load(Relaxed));
    row.u64("sown_pu_untold", UNTOLD.load(Relaxed));
    row.u64("sown_pu_full", FULL.load(Relaxed));
    row.u64("sown_pu_otherwise", OTHERWISE.load(Relaxed));
}
