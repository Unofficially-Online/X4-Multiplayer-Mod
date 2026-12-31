//! WHAT SHIPS' SCRIPTS ARE TOLD OF THE THINGS OF A SECTOR IN THE FIRST STEPS BEHIND ITS OPENING, for the log of a test
//! (check=true) with X4MP_FIRST_ANSWERS=1 (unset: 0), a measurement: nothing is done about it.
//! MEASURED (shipped81-watch, kit 0581, both logs) why: a sector opened in 5,976. In 6,010 and 6,011 some 219 pilots of a fight
//! chose whom to attack, from the same lists in the same order, and 15 of them chose another one on the other PC: those 15 ships
//! parted from 6,012 on. So something a pilot weighs of a target was otherwise, and no log said what: `answers` looks at things
//! in sectors with an owner only.
//! `u0`, `u1`, `u2`, `u3`, each with a dot and one of sixteen: the things of that step by key, each with the last 16 bits of a number
//! made of who asked what of it and what each was told, in no order. `uf` with a dot and one of sixteen: the same by kind of
//! property (X4's number), over all things. The first step in which a thing is otherwise says of what, and the kinds that are
//! otherwise there say what; where only the askers differ, their own numbers before it do so, too. The number of a whole line hangs
//! on the order of the questions as well: names are to be compared, not lines.
//! MEASURED (first93-0583, kit 0583) why not a line for each thing with each kind, as it was: behind the opening of a fight the log
//! lost 10,654 lines in one step and 68,000 in the game, on both PCs; the same scene without those lines (shipped81-watch) lost none.
//! A thing and its number take 22 bytes, so 1,024 of them are three of the eight rows the log takes a step.
//! A question with another thing behind it (`this.ship.cansee.{target}`, `target.relationto.{ship}`) stands with that one as well,
//! its kind with `ABOUT`: row 80 parted by such an answer, and the asker's line alone does not say about whom it was.
//! X4 answers the whole rest of a path at each part of it (READING, 0xd12df0 and 0xd13330): in `this.zone.adjacentzones.indexof.{goal}`
//! `zone` and `adjacentzones` have both the place of the goal in the list. So a kind can be otherwise by what stands behind it.
//! MEASURED (first93-0585r-b, 5,817 and 5,821): `zone` of five pilots of a fight and `adjacentzones` of the zones they were in were
//! otherwise on the two PCs, nothing else was. READING: that is this path in move.generic. It asks whether the goal is in the list at
//! all, and calls the ship's escorts back when it is not: the order alone does no harm, a zone more on one PC does. No line said which.
//! So each question for neighbours has lines of its own, by the ship that asks: `u4` with the last 16 bits of the key of the zone it
//! asked about, `u5` with a number made of the neighbours in no order, `u6` with one made of them in X4's order; and `u7` has each
//! neighbour by key with how often it was named. All alike but `u6`: the order alone.
//! X4 works each answer out twice then (`answers`), and that takes time: only a test with the switch does it.
//! `sown_fa_told`: answers looked at; `sown_fa_over`: those that had no room, must be 0, or no line can be compared.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::data::property_path::proposed as property_path;
use x4::{Address, Cell, Row, lockstep};

use super::events::count;
use super::{answers, asks, first_steps, learned, leave};
use crate::perf::switches;

/// The letter of a thing's line.
const LETTER: u8 = b'u';
/// The lines of the things: four groups of `asks::in_parts`, by key, for a line of it names 64 things at most.
const GROUPS: u64 = 4;
/// The group of the kinds.
const OF_KINDS: u64 = 0xf;
/// The groups of the questions for a zone's neighbours: the zone, what is in the list, its order, and the neighbours themselves.
const OF_NEAR: [u64; 4] = [4, 5, 6, 7];
/// X4's number of the property `adjacentzones`.
const ADJACENT_ZONES: u32 = 0x14;
/// Ships that ask for neighbours in a step, and neighbours named in it, there is room for.
const NEAR: usize = 256;
/// Things there is room for in a step. MEASURED (first93-0583): a step of a fight asks of more than 1,024.
const THINGS: usize = 4096;
/// Kinds of property there is room for in a step. X4 has 1,391, each once more with `ABOUT`. MEASURED: 205 in all of
/// that game, 225 in first80-0583.
const KINDS: usize = 512;
/// Above the number of a property: it was asked of another thing, about this one. The highest number the facts name is 0x478.
const ABOUT: u32 = 1 << 15;
/// The switch has not been read.
const UNREAD: u32 = 2;

/// Numbers by name, in this step: what was told of each thing, or of each kind.
pub(super) struct Told<const N: usize> {
    /// The names; 0: nobody's place.
    names: [Cell<u64>; N],
    /// The number of each.
    sums: [Cell<u64>; N],
}

impl<const N: usize> Told<N> {
    /// Nothing.
    pub(super) const fn new() -> Self {
        Self { names: [const { Cell::new(0) }; N], sums: [const { Cell::new(0) }; N] }
    }

    /// The number of `name`, which has a place from now on. None: there is no room for it.
    fn sum_of(&self, name: u64) -> Option<&Cell<u64>> {
        let from = lockstep::mix(name) as usize % N;
        let at = (0..N).map(|i| (from + i) % N).find(|&at| [0, name].contains(&self.names[at].get()))?;
        self.names[at].set(name);
        Some(&self.sums[at])
    }

    /// `one` more was told of `name`. False: there is no room for it.
    pub(super) fn add(&self, name: u64, one: u64) -> bool {
        self.sum_of(name).map(|sum| sum.set(sum.get().wrapping_add(one))).is_some()
    }

    /// `name` has the number `one` now. False: there is no room for it.
    pub(super) fn put(&self, name: u64, one: u64) -> bool {
        self.sum_of(name).map(|sum| sum.set(one)).is_some()
    }

    /// Each name with its number, and nothing is left.
    pub(super) fn take(&self, mut to: impl FnMut(u64, u64)) {
        for (own, sum) in self.names.iter().zip(&self.sums) {
            let [name, sum] = [own, sum].map(|cell| {
                let was = cell.get();
                cell.set(0);
                was
            });
            if name != 0 {
                to(name, sum);
            }
        }
    }
}

/// What the answer `answer` to `asker` adds to its thing, and what to its kind `kind` of the thing with `key`.
pub(super) fn parts(key: u64, kind: u32, asker: u64, answer: u64) -> [u64; 2] {
    let one = lockstep::mix(lockstep::mix(asker) ^ answer);
    [u64::from(kind), key].map(|other| lockstep::mix(one ^ other))
}

/// A list of neighbours as two numbers: of what is in it, in no order, and of it as it stands.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct List {
    /// In no order.
    pub(super) set: u64,
    /// As it stands.
    pub(super) order: u64,
}

impl List {
    /// The next one of it has this `key`.
    pub(super) fn next(self, key: u64) -> Self {
        let one = lockstep::mix(!key);
        Self { set: self.set.wrapping_add(one), order: lockstep::mix(self.order ^ one) }
    }
}

/// This step's, by thing
static BY_THING: Told<THINGS> = Told::new();
/// and by kind, each with one added.
static BY_KIND: Told<KINDS> = Told::new();
/// This step's questions for a zone's neighbours, as `OF_NEAR`.
static BY_ASKER: [Told<NEAR>; 4] = [const { Told::new() }; 4];
/// The switch.
static SWITCH: AtomicU32 = AtomicU32::new(UNREAD);
/// See `sown_fa_told`
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// and `sown_fa_over`.
static OVER: AtomicU64 = AtomicU64::new(0);

/// Asked for.
fn on() -> bool {
    let known = SWITCH.load(Relaxed);
    if known != UNREAD {
        return known == 1;
    }
    let mut text = [0u8; 4];
    let asked = switches::setting(c"X4MP_FIRST_ANSWERS", &mut text) == 1 && text[0] == b'1';
    SWITCH.store(asked.into(), Relaxed);
    asked
}

/// The runtime ID of the thing a script on its way along `way` asks about: the word behind the property it reads now. None: that is
/// no object, or none stands there.
fn about(way: Address) -> Option<u64> {
    if way.is_null() {
        return None;
    }
    let [next, many] =
        [property_path::NEXT, property_path::MANY].map(|at| way.offset(at).load_plain::<usize>());
    let words = Some(way.load_plain::<Address>()).filter(|own| next < many && !own.is_null())?;
    Some(learned::object_in(words.offset(next * size_of::<[u64; 2]>()))).filter(|&own| own != 0)
}

/// The script of the ship `entity`, which every PC runs, is about to read the property `number` of `object` in `sector`, which is
/// everybody's. `read`, `property`, `way`: as in `answers::note`.
pub(super) fn note(
    entity: usize,
    sector: u64,
    [object, read]: [usize; 2],
    number: u32,
    [property, way]: [Address; 2],
) {
    if !on() || !asks::wanted() || !first_steps::is_followed(sector) {
        return;
    }
    let runtime = Address::new(object).offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let (asker, another) = (asks::script_of(entity), about(way));
    let answer = answers::of(read, property, way);
    let add = |runtime: u64, kind: u32| {
        let key = leave::key_by_all(runtime).unwrap_or(runtime);
        let [thing, of_kind] = parts(key, kind, asker, answer);
        BY_THING.add(key, thing) && BY_KIND.add(u64::from(kind) + 1, of_kind)
    };
    let zone = || leave::key_by_all(runtime).unwrap_or(runtime);
    let is_near = number == ADJACENT_ZONES && asker != 0;
    count(&LOOKED);
    if !(add(runtime, number)
        && another.is_none_or(|own| add(own, number | ABOUT))
        && (!is_near || near(asker, zone(), read, property)))
    {
        count(&OVER);
    }
}

/// The ship with the key `asker` asks for the neighbours of the zone with the key `zone`, which is `read`. False: there was no room.
fn near(asker: u64, zone: u64, read: usize, property: Address) -> bool {
    let [zones, sets, orders, neighbours] = &BY_ASKER;
    let (mut list, mut has_room) = (List::default(), true);
    let is_list = answers::listed(read, property, |key| {
        list = list.next(key);
        has_room &= neighbours.add(key.max(1), 1);
    });
    let list = if is_list { list } else { List { set: 1, order: 1 } };
    has_room && zones.put(asker, zone) && sets.put(asker, list.set) && orders.put(asker, list.order)
}

/// Every PC after a step: the lines of it.
pub(super) fn go() {
    if on() {
        BY_THING.take(|key, sum| asks::in_parts(LETTER, lockstep::mix(!key) % GROUPS, key, sum));
        BY_KIND.take(|kind, sum| asks::in_parts(LETTER, OF_KINDS, kind - 1, sum));
        for (of, group) in BY_ASKER.iter().zip(OF_NEAR) {
            of.take(|key, sum| asks::in_parts(LETTER, group, key, sum));
        }
    }
}

/// Another session begins.
pub(super) fn forget() {
    BY_THING.take(|_, _| ());
    BY_KIND.take(|_, _| ());
    BY_ASKER.iter().for_each(|of| of.take(|_, _| ()));
    [&LOOKED, &OVER].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// See the head. Without the switch the row is what it was.
pub(super) fn young_fields(row: &mut Row<'_>) {
    if on() {
        row.u64("sown_fa_told", LOOKED.load(Relaxed)).u64("sown_fa_over", OVER.load(Relaxed));
    }
}
