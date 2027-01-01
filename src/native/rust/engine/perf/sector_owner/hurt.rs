//! How much hull and shield a thing has left, for the scripts that run on every PC. In a sector one PC works out for all it is
//! hit and mended on that PC alone, and on the others its hull is what the last turn brought, one to two minutes old. Every
//! mission "destroy this" asks for both at each hit, takes the difference for the damage and books it to the player or to
//! others (rml_destroy_entities, rml_destroy_components): who gets the reward would be another thing on each PC (READING; no
//! test game has had such a mission with its target in a far sector).
//!
//! So such a script gets what was told last, on the owner's PC too: the four answers X4 itself gives, hull and shield, each as
//! a number and as a share. They are told as when a thing was attacked (`struck`): when the sector gets an owner, for then the
//! world is the same everywhere, and with each record of the owner's about the sector, for everything whose answers are others
//! since. A thing nothing is told of is whole. What was told need not be waited for, so a condition that looks has it at once.
//! AN EVENT BRINGS ITS OWN (`events`): how what it names was at that moment, in front of its values. While it is handed over
//! the scripts get that, and when it came by itself, not with a turn, it stays so until more is told.
//! A shield that comes back does so for everybody with what is told next, not in between.
//!
//! `sown_lf_sum` is made of every such look, `sown_lf_told` counts what records and events told: equal on every PC, or this
//! does not do what it says. `sown_lf_otherwise`: looks whose answer X4 would have given otherwise on this PC.
//! `sown_lf_later`: changed things there was no room for in a record. They go with the next one, so that is late, not wrong.
//! `sown_lf_read_us` and `sown_lf_beside_us` are what the owner's questions to X4 took since the start, for records and for
//! events.
//! A SEARCH BY HULL OR SHIELD (`match_hull`, `match_shield`: a war's and two stories' missions, engineers, a ship that wants
//! repair) asks each thing it comes to in one function of X4's for each of the two (`on_fits`): there, too, the script gets what
//! was told. `sown_lf_searched` and `sown_lf_searched_sum`, made of these answers in no order, are equal on every PC.
//! WHAT A SHIP OR A MODULE GIVES BACK when a yard takes it apart is a fifth to a half of its wares, by the hull it has left. The
//! yard has them in one step on every PC, and its stock is to be the same everywhere (`stock`): so there, too, it goes by what was
//! told (`on_share`). `sown_lf_shares` and `sown_lf_shares_sum` are equal on every PC.
//! WHAT A THING IS WORTH, and what it costs to mend it (`value`, `repairprice`): X4 adds up the prices of a ship's or station's
//! parts, each by the share of its hull. MEASURED, words-0506-near: 19 of 3,792 ships and 11 of 688 stations were worth
//! something else on the two PCs, and a mission that sends a fleet pays by it (READING). X4 asks for that share at three places
//! (`on_worth`), and there a script from outside gets what was told, too; `sown_lf_worths` and `sown_lf_worths_sum`, in no
//! order, are equal on every PC, and `sown_lf_worths_otherwise` counts those X4 would have answered otherwise here.
//! Not covered: a script that sets a hull itself and asks for it before the owner's next record. How much there is at most
//! (`maxhull`) is each PC's own answer: it changes with a refit, which all are told.
use core::ffi::CStr;
use core::ops::Range;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::r#macro::function::GET_DESTRUCTIBLE_DEFAULTS;
use x4::data::property_path::proposed as property_path;
use x4::data::{class_id, component, destructible, script, value};
use x4::{Address, Cell, Row, gate, guard, lockstep, os, registry};

use super::events::{VALUES, count};
use super::searched::{FitsFn, is_everybodys};
use super::struck::{Kept, Told};
use super::trade::sites::{self, Site};
use super::values::{Fresh, Reader, Writer};
use super::wanted::x4s as function;
use super::{Decides, answers, decides, leave, local, told};
use crate::perf::step_breakdown::{qpc_freq, qpc_to_us};

/// X4's numbers for `hull`, `hullpercentage`, `shield` and `shieldpercentage`,
pub(super) const ASKED: [u32; 4] = [0x1f4, 0x1f7, 0x49c, 0x49f];
/// and for how much there is at most, `maxhull` and `maxshield`.
const MOST: [u32; 2] = [0x371, 0x37b];
/// The types of X4's answers: a long fraction and, for a share, a short one (its writers of a value, 0xccd880 and 0xccd790).
const KINDS: [u32; 4] = [7, 4, 7, 4];
/// X4 takes less than this for nothing (0xf0a40).
const NOTHING: f64 = 1e-7;
/// The share of a whole thing.
const ALL_OF_IT: f32 = 100.0;
/// X4's filters for the shares of hull and shield.
const FILTERS: [Site; 2] = [Site::Hull, Site::Shield];
/// In such a filter: the share it compares with,
const LIMIT: usize = 0x40;
/// and on which side of it the thing's is to be: 1 above, -1 below, 0 neither.
const SIDE: usize = 0x44;
/// X4 takes two shares less than this apart for the same (0x514b10).
const SAME: f32 = 0.0001;
/// Things that are not whole, of all sectors with an owner, kept at most.
const THINGS: usize = 1 << 15;
/// Those of one sector in one record, at most; the others wait for the next one.
const READ_MAX: usize = 1 << 12;
/// What a record says of one: its portable key and the four answers.
pub(super) const TOLD_BYTES: usize = size_of::<u64>() + 2 * (size_of::<f64>() + size_of::<f32>());

/// X4's read of a property: the object, the property and the path it stands in, which says where the answer goes.
type ReadFn = extern "C" fn(usize, Address, Address) -> u8;

/// How much hull so many parts have left, of all they can have: the vector of them, whether those count that build something, a
/// number nobody reads, where all of it goes, null: nowhere.
pub(super) type ShareFn = extern "C" fn(Address, u8, usize, Address) -> f32;
/// What a macro says of a thing with a hull.
type DefaultsFn = extern "C" fn(Address) -> Address;
/// See `ShareFn`. X4 asks for it where a slot begins to take something apart.
pub(super) const SHARE: u32 = 0x51_cf50;
/// Which share of its hull a thing has left, 0 for what nothing can hurt.
pub(super) type HullFn = extern "C" fn(Address) -> f32;
/// See `HullFn`: X4 asks for it where it works out what a ship, a station or a part of one is worth.
pub(super) const HULL: u32 = 0x0f_0a40;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655; `trade::sites` looks at them.
pub(super) const CALLED: [(u32, &CStr); 3] = [
    (HULL, c"a33f8df744528ee676b10d3be741201db188214ff542055229bdb6a3b658f34b"),
    (SHARE, c"7b3ea66aea6df18f4fa2299fd77d655cebd66b7c51c37113f7a30737f554c816"),
    (GET_DESTRUCTIBLE_DEFAULTS.rva, c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730"),
];
/// In what the macro says: how much hull there is at most,
const MOST_HULL: usize = 0x398;
/// a byte, not 0: it does not count here;
const LEFT_OUT: usize = 0x3b8;
/// and the share of its hull from which on it works (U::Destructible::IsFunctional, 0x51e8b0).
const WORKS_FROM: usize = 0x38c;

/// See `share_of`.
const GRAINS: f64 = 1024.0;

/// How much a thing has left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Left {
    /// Its hull and its shield,
    pub(super) much: [f64; 2],
    /// and the share of all of it that is.
    pub(super) share: [f32; 2],
}

impl Told for Left {
    const NONE: Self = Self { much: [-1.0; 2], share: [-1.0; 2] };
}

impl Left {
    /// All of what there is at most: the same answers as X4's own for a thing nobody has touched.
    pub(super) fn all(most: [f64; 2]) -> Self {
        Self { much: most, share: most.map(|most| if most.abs() < NOTHING { 0.0 } else { ALL_OF_IT }) }
    }

    /// X4's answer to the question `at` of `ASKED`, as it lays out a value.
    pub(super) fn answer(&self, at: usize) -> [u64; 2] {
        let which = at / 2;
        let held = if at.is_multiple_of(2) {
            self.much[which].to_bits()
        } else {
            u64::from(self.share[which].to_bits())
        };
        [u64::from(KINDS[at]), held]
    }

    /// Its words, as they are told.
    fn words(&self) -> [u32; 6] {
        let [hull, shield] = self.much.map(f64::to_bits);
        let [hull_share, shield_share] = self.share.map(f32::to_bits);
        [hull as u32, (hull >> 32) as u32, hull_share, shield as u32, (shield >> 32) as u32, shield_share]
    }

    /// From its words.
    fn read(from: &mut Reader<'_>) -> Option<Self> {
        let mut one = || Some((f64::from_bits(from.long()?), f32::from_bits(from.word()?)));
        let ((hull, hull_share), (shield, shield_share)) = (one()?, one()?);
        Some(Self { much: [hull, shield], share: [hull_share, shield_share] })
    }
}

/// The things of the sectors with an owner that are not whole, for everybody.
static KEPT: Kept<Left, THINGS> = Kept::new();
/// What the owner has read of a sector for its next record: the runtime IDs of those that changed since,
static READ: [Cell<(u64, Left)>; READ_MAX] = [const { Cell::new((0, Left::NONE)) }; READ_MAX];
/// and how many.
pub(super) static READ_COUNT: AtomicUsize = AtomicUsize::new(0);
/// The things of the event that is handed over now, by their runtime IDs (0: no more), as they were then.
static THEN: Cell<[(u64, Left); VALUES]> = Cell::new([(0, Left::NONE); VALUES]);
/// X4 answers us.
static ASKING: AtomicBool = AtomicBool::new(false);

/// Looks of scripts all PCs run: the same on every PC,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Looks that got another answer than X4's own here: without this they would have gone by that.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Things a search of such a script asked for their hull or shield: the same on every PC,
static SEARCHED: AtomicU64 = AtomicU64::new(0);
/// and one number made of them and the answers, in no order.
static SEARCHED_SUM: AtomicU64 = AtomicU64::new(0);
/// Those X4 would have answered otherwise here.
static SEARCHED_OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Times a slot asked how much is left of what it takes apart, in a sector with an owner: the same on every PC,
static SHARES: AtomicU64 = AtomicU64::new(0);
/// and one number made of the answers in order.
static SHARES_SUM: AtomicU64 = AtomicU64::new(0);
/// Hulls X4 asked for to say what something is worth, for a script all PCs run: the same on every PC,
static WORTHS: AtomicU64 = AtomicU64::new(0);
/// and one number made of them and the answers, in no order.
static WORTHS_SUM: AtomicU64 = AtomicU64::new(0);
/// Those X4 would have answered otherwise here.
static WORTHS_OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Things that records and events told of: the same on every PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Things a record of the owner's could not name,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// things a record named that are not in its sector here,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// those nobody will know of, for want of room,
static FULL: AtomicU64 = AtomicU64::new(0);
/// and those that wait for the next record.
static LATER: AtomicU64 = AtomicU64::new(0);
/// How long the owner has read for records, in the ticks of the clock,
static READ_TICKS: AtomicU64 = AtomicU64::new(0);
/// and for events.
static BESIDE_TICKS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    READ_COUNT.store(0, Relaxed);
    THEN.set([(0, Left::NONE); VALUES]);
    ASKING.store(false, Relaxed);
    [&ALL, &SUM, &SEARCHED, &SEARCHED_SUM, &SHARES, &SHARES_SUM, &WORTHS, &WORTHS_SUM, &TOLD]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// What X4 reads now is for us: it is no look of a script's.
pub(super) fn asking() -> bool {
    ASKING.load(Relaxed)
}

/// Everybody gets the same answer to a question with X4's number `number`.
pub(super) fn covers(number: u32) -> bool {
    ASKED.contains(&number)
}

/// The runtime ID of the object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The thing `runtime` is not there any longer.
fn is_gone(runtime: u64) -> bool {
    registry::find(runtime).is_none()
}

/// The live object at `object` has a hull.
fn is_thing(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(class_id::proposed::DESTRUCTIBLE as i32)) == Some(true)
}

/// What X4 itself answers a script that asks for the property `number` of the live `object`; None: it has none.
fn x4s(object: Address, number: u32) -> Option<u64> {
    answered(object, number).map(|own| own[1])
}

/// The same with the type of the value in front, for a property whose answer is a plain number.
pub(super) fn answered(object: Address, number: u32) -> Option<[u64; 2]> {
    answered_along(object, number, &[])
}

/// The same for what a script asks of the property `number`, one after the other: `further`, values as X4 lays them out.
pub(super) fn answered_along(object: Address, number: u32, further: &[[u64; 2]]) -> Option<[u64; 2]> {
    let mut property = [u64::from(value::proposed::TYPE_PROPERTY), u64::from(number)];
    let mut answer = Fresh::new();
    let mut way = [0u64; property_path::BYTES as usize / size_of::<u64>()];
    way[0] = further.as_ptr() as u64;
    way[property_path::MANY / size_of::<u64>()] = further.len() as u64;
    let at = answer.at();
    way[property_path::ANSWER / size_of::<u64>()] = at.value() as u64;
    let [property, way] = [&raw mut property as usize, &raw mut way as usize].map(Address::new);
    as_it_is(object.value(), property, way).then(|| {
        let kind = at.load_plain::<u32>();
        [u64::from(kind), at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>()]
    })
}

/// X4 itself answers the question of a script that stands at `property` and `way`, from what is here. False: the live thing at
/// `object` has no such thing.
pub(super) fn as_it_is(object: usize, property: Address, way: Address) -> bool {
    ASKING.store(true, Relaxed);
    guard::finally(
        || script::proposed::function::COMPONENT_EVALUATOR.as_c_fn::<ReadFn>()(object, property, way) != 0,
        || ASKING.store(false, Relaxed),
    )
}

/// How much the live `object` has left on this PC; None: it has no hull.
fn here(object: Address) -> Option<Left> {
    let [hull, hull_share, shield, shield_share] = ASKED.map(|number| x4s(object, number));
    Some(Left {
        much: [hull?, shield.unwrap_or(0)].map(f64::from_bits),
        share: [hull_share?, shield_share.unwrap_or(0)].map(|share| f32::from_bits(share as u32)),
    })
}

/// How much the live `object` has when it is whole, for X4 does not count the hull of what nothing can hurt: that has none.
fn whole(object: Address) -> Option<Left> {
    let [hull, shield] = MOST.map(|number| x4s(object, number));
    let counts = !can_not_be_hurt(object);
    Some(Left::all([if counts { f64::from_bits(hull?) } else { 0.0 }, f64::from_bits(shield.unwrap_or(0))]))
}

/// It has a hull, but X4 says it has none.
fn can_not_be_hurt(object: Address) -> bool {
    object.offset(destructible::HULL).load_plain::<f64>() > 0.0
        && x4s(object, ASKED[0]).is_some_and(|hull| f64::from_bits(hull) == 0.0)
}

/// Every PC: the thing `runtime` in the sector `sector` has so much left for everybody.
fn keep(runtime: u64, sector: u64, left: Left) {
    if !KEPT.tell((runtime, sector, left), is_gone) {
        count(&FULL);
    }
}

/// A script that every PC runs (`is_common`), or that of a ship outside, asks for the property `number` of the object at
/// `object`. X4's value it gets for that; None: X4's own answer is right.
pub(super) fn answer(object: usize, number: u32, is_common: bool) -> Option<[u64; 2]> {
    let at = ASKED.iter().position(|&own| own == number)?;
    let own = Address::new(object);
    if own.is_null() {
        return None;
    }
    let (runtime, left) = for_all(own)?;
    let answer = left.answer(at);
    if is_common {
        let key = leave::key_by_all(runtime).unwrap_or(0);
        SUM.store(
            lockstep::seed(SUM.load(Relaxed), gate::tick(), key, answer[1], u64::from(number), 0),
            Relaxed,
        );
        count(&ALL);
    }
    if x4s(own, number) != Some(answer[1]) {
        count(&OTHERWISE);
    }
    Some(answer)
}

/// The runtime ID of the live `object`, and how much it has left for the scripts that every PC runs: as it was at the event one
/// hears now, or as it was told. None: it lies in a sector of everybody's, or has no hull.
fn for_all(object: Address) -> Option<(u64, Left)> {
    let (runtime, told) = told_of(object)?;
    Some((runtime, told.or_else(|| whole(object))?))
}

/// How much hull the live `object` has at most by its macro. For all but ships that is all X4 asks (0x352080, READING), but for what
/// nothing can hurt it says 0.
pub(super) fn most(object: Address) -> f64 {
    let own = object.offset(component::MACRO).load_plain::<Address>();
    function::<DefaultsFn>(GET_DESTRUCTIBLE_DEFAULTS.rva)(own).offset(MOST_HULL).load_plain()
}

/// The hull from which on the live `object`, no ship, works, as X4 works it out of its macro.
pub(super) fn works_from(object: Address) -> f64 {
    let own = object.offset(component::MACRO).load_plain::<Address>();
    let defaults = function::<DefaultsFn>(GET_DESTRUCTIBLE_DEFAULTS.rva)(own);
    let share = defaults.offset(WORKS_FROM).load_plain::<f32>();
    defaults.offset(MOST_HULL).load_plain::<f64>() * f64::from(share)
}

/// The hull the live part `object` of a sector with an owner has left for everybody, None: it has none, or X4 does not count
/// it, for nothing can hurt the part.
pub(super) fn hull_for_all(object: Address) -> Option<f64> {
    if can_not_be_hurt(object) {
        return None;
    }
    for_all(object).map(|(_, left)| left.much[0])
}

/// The same, but what was told alone: Some((_, None)) is a thing nothing was told of, which is whole.
fn told_of(object: Address) -> Option<(u64, Option<Left>)> {
    let sector = local::sector_key(object.value());
    if decides(sector) == Decides::Everyone || !is_thing(object) {
        return None;
    }
    let runtime = runtime_of(object);
    let then = THEN.get().into_iter().find(|then| then.0 == runtime).map(|then| then.1);
    Some((runtime, then.or_else(|| KEPT.told(runtime, sector))))
}

/// The share of its hull that a thing counts with for everybody: as it was `told`, else as when it is `whole`. X4's own answer
/// `x4s` is 0 for what nothing can hurt and for what has no hull, on every PC; but also for a part that was shot off since the
/// last record, on its owner's PC alone (found by share-audit, 26 Dec, READING). So `whole` is asked for a 0 only.
pub(super) fn counts_with(x4s: f32, told: Option<Left>, whole: impl FnOnce() -> Option<Left>) -> f32 {
    match told {
        Some(left) => left.share[0],
        None if x4s == 0.0 => whole().map_or(0.0, |left| left.share[0]),
        None => ALL_OF_IT,
    }
}

/// X4 works out what `thing` is worth, or what it costs to mend it: a ship, a station or one of their parts.
pub(super) extern "C" fn on_worth(thing: Address) -> f32 {
    let x4s = function::<HullFn>(HULL)(thing);
    let known = if !thing.is_null() && told::is_outside() { told_of(thing) } else { None };
    let Some((runtime, told)) = known else {
        return x4s;
    };
    let share = counts_with(x4s, told, || whole(thing));
    WORTHS_OTHERWISE.fetch_add((share.to_bits() != x4s.to_bits()).into(), Relaxed);
    if told::is_common() && !answers::asking() {
        let key = leave::key_by_all(runtime).unwrap_or(0);
        let word = u64::from(share.to_bits());
        WORTHS_SUM.fetch_add(lockstep::seed(0, gate::tick(), key, word, 0, 0), Relaxed);
        count(&WORTHS);
    }
    share
}

/// X4's own sum: how much is left of all there is, for things with so much and so much at most. In whole numbers, `GRAINS` to a
/// point of hull, for the list may have the parts in another order on each PC, and fractions add up otherwise then.
pub(super) fn share_of(things: impl Iterator<Item = [f64; 2]>) -> f32 {
    let counted = |[left, most]: [f64; 2]| [if most.abs() < NOTHING { 0.0 } else { left }, most];
    let whole = |own: f64| (own * GRAINS) as u64;
    let [left, most] = things
        .map(|own| counted(own).map(whole))
        .fold([0_u64; 2], |all, own| [all[0].saturating_add(own[0]), all[1].saturating_add(own[1])]);
    if most == 0 { 0.0 } else { (left as f64 / most as f64) as f32 }
}

/// A slot begins to take `parts` apart: how much hull they have left says how many of their wares come back.
pub(super) extern "C" fn on_share(parts: Address, builds: u8, unread: usize, all: Address) -> f32 {
    let x4s = function::<ShareFn>(SHARE)(parts, builds, unread, all);
    if !super::requested() || builds != 0 || parts.is_null() {
        return x4s;
    }
    let [first, end] = parts.load_plain::<[usize; 2]>();
    let things = || (first..end).step_by(8).map(|at| Address::new(at).load_plain::<Address>());
    let mut own = things().filter(|&own| !own.is_null() && is_thing(own));
    if own.all(|own| for_all(own).is_none()) {
        return x4s; // everybody's sector
    }
    let hulls = things().filter(|&own| !own.is_null() && is_thing(own)).filter_map(|own| {
        let defaults = own.offset(component::MACRO).load_plain::<Address>();
        let defaults = function::<DefaultsFn>(GET_DESTRUCTIBLE_DEFAULTS.rva)(defaults);
        let left = for_all(own).map_or(0.0, |(_, left)| left.much[0]);
        (defaults.offset(LEFT_OUT).load_plain::<u8>() == 0)
            .then(|| [left, defaults.offset(MOST_HULL).load_plain::<f64>()])
    });
    let share = share_of(hulls);
    count(&SHARES);
    let word = u64::from(share.to_bits());
    SHARES_SUM.store(lockstep::seed(SHARES_SUM.load(Relaxed), gate::tick(), word, 0, 0, 0), Relaxed);
    share
}

/// The part of the `PERF_NEWER` row. All but the last are the same on every PC.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_lf_shares", SHARES.load(Relaxed));
    row.hex64("sown_lf_shares_sum", SHARES_SUM.load(Relaxed));
    row.u64("sown_lf_worths", WORTHS.load(Relaxed));
    row.hex64("sown_lf_worths_sum", WORTHS_SUM.load(Relaxed));
    row.u64("sown_lf_worths_otherwise", WORTHS_OTHERWISE.load(Relaxed));
}

/// X4's own test: `share` is on the `side` of `limit` the script wished for, or as good as the same.
pub(super) fn fits(share: f32, limit: f32, side: i32) -> bool {
    let apart = share - limit;
    apart.abs() < SAME || i32::from(apart > 0.0) - i32::from(apart < 0.0) == side
}

/// X4 asks for a search whether the object at `object` has so much of its hull (`WHICH` 0) or its shield (1) left as `filter`
/// wishes.
pub(super) extern "C" fn on_fits<const WHICH: usize>(filter: Address, object: usize) -> u8 {
    let x4s = || sites::original::<FitsFn>(FILTERS[WHICH])(filter, object);
    let known = if object != 0 && told::is_outside() { for_all(Address::new(object)) } else { None };
    let Some((runtime, left)) = known else {
        return x4s();
    };
    let limit = filter.offset(LIMIT).load_plain::<f32>();
    let answer = u8::from(fits(left.share[WHICH], limit, filter.offset(SIDE).load_plain::<i32>()));
    SEARCHED_OTHERWISE.fetch_add((answer != x4s()).into(), Relaxed);
    if told::is_common() && is_everybodys(Address::new(object)) {
        let key = leave::key_by_all(runtime).unwrap_or(0);
        let said = (WHICH as u64) << 1 | u64::from(answer);
        SEARCHED_SUM.fetch_add(lockstep::seed(0, gate::tick(), key, said, 0, 0), Relaxed);
        count(&SEARCHED);
    }
    answer
}

/// The owner begins to read a sector.
pub(super) fn begin_read() {
    READ_COUNT.store(0, Relaxed);
}

/// What `work` gives; what it takes is added to `spent`.
fn timed<T>(spent: &AtomicU64, work: impl FnOnce() -> T) -> T {
    let from = os::performance_counter();
    let own = work();
    spent.fetch_add(os::performance_counter().wrapping_sub(from) as u64, Relaxed);
    own
}

/// The owner of the sector `sector`, right after a step: it has read the live `object` for a record.
pub(super) fn read(sector: u64, object: Address) {
    if !is_thing(object) {
        return;
    }
    let Some((runtime, left)) = timed(&READ_TICKS, || news_of(sector, object)) else { return };
    let at = READ_COUNT.load(Relaxed);
    let Some(place) = READ.get(at) else {
        return count(&LATER);
    };
    place.set((runtime, left));
    READ_COUNT.store(at + 1, Relaxed);
}

/// What the others do not know of the live `object` in this PC's sector `sector`; None: they know it.
fn news_of(sector: u64, object: Address) -> Option<(u64, Left)> {
    let runtime = runtime_of(object);
    let told = KEPT.told(runtime, sector);
    if told.is_none() && is_whole(object) {
        return None;
    }
    let left = here(object)?;
    (told.or_else(|| whole(object)) != Some(left)).then_some((runtime, left))
}

/// Nothing is missing of the live `object`, as of most things.
fn is_whole(object: Address) -> bool {
    let is_all = |number| x4s(object, number).map(|share| f32::from_bits(share as u32)) == Some(ALL_OF_IT);
    let has_no_shield = || x4s(object, MOST[1]).is_none_or(|most| f64::from_bits(most).abs() < NOTHING);
    is_all(ASKED[1]) && (is_all(ASKED[3]) || has_no_shield())
}

/// The owner: of what is read of a sector the things in these places, into `room` for its record. Its bytes, None: no room.
pub(super) fn write(read: Range<usize>, room: &mut [u8]) -> Option<usize> {
    let read = READ.get(read)?.iter().map(Cell::get);
    let named = read.filter_map(|(runtime, left)| {
        let key = leave::key_told(runtime);
        if key.is_none() {
            count(&NAMELESS);
        }
        key.map(|key| (key, left))
    });
    pack(room, named)
}

/// Write `things`, each its key and what it has left, into `room`, their count first; the bytes, None: no room.
pub(super) fn pack(room: &mut [u8], things: impl Iterator<Item = (u64, Left)>) -> Option<usize> {
    let (number, rest) = room.split_first_chunk_mut()?;
    let mut places = rest.chunks_exact_mut(TOLD_BYTES);
    let mut told = 0u32;
    for (key, left) in things {
        let (to_key, to_left) = places.next()?.split_at_mut(size_of_val(&key));
        to_key.copy_from_slice(&key.to_le_bytes());
        for (to, word) in to_left.chunks_exact_mut(size_of::<u32>()).zip(left.words()) {
            to.copy_from_slice(&word.to_le_bytes());
        }
        told += 1;
    }
    *number = told.to_le_bytes();
    Some(number.len() + told as usize * TOLD_BYTES)
}

/// What `pack` or `beside` wrote at the beginning of `bytes`, without the count, and what comes behind it; None: it is cut
/// short.
pub(super) fn split(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut from = Reader(bytes);
    let count = from.word()? as usize;
    Some((from.bytes(count.checked_mul(TOLD_BYTES)?)?, from.0))
}

/// Those in what `split` found: the key of each and what it has left.
pub(super) fn unpack(told: &[u8]) -> impl Iterator<Item = (u64, Left)> + '_ {
    told.chunks_exact(TOLD_BYTES).filter_map(|own| {
        let mut from = Reader(own);
        Some((from.long()?, Left::read(&mut from)?))
    })
}

/// Every PC, the owner too: its record of the sector `sector`, which has an owner, is done here and says `told` (`split`).
pub(super) fn tell(sector: u64, told: &[u8]) {
    for (key, left) in unpack(told) {
        count(&TOLD);
        match leave::here(key).filter(|own| local::sector_key(own.value()) == sector) {
            Some(own) => keep(runtime_of(own), sector, left),
            None => count(&MISSING),
        }
    }
}

/// The owner, while an event from its sector `sector` is raised: how the things with these runtime IDs (0: it is none) are
/// now, their count first. Of a thing they know all about, too: a record that is on its way may say something older.
pub(super) fn beside(out: &mut Writer<'_>, sector: u64, things: [u64; VALUES]) {
    let own_of = |at: usize| {
        let runtime = things[at];
        let is_first = runtime != 0 && !things[..at].contains(&runtime);
        let own = Some(runtime).filter(|_| is_first).and_then(registry::find).map(Address::of)?;
        let is_there = is_thing(own) && local::sector_key(own.value()) == sector;
        let left = is_there.then(|| here(own))??;
        Some((leave::key_told(runtime)?, left))
    };
    let news: [Option<(u64, Left)>; VALUES] = timed(&BESIDE_TICKS, || core::array::from_fn(own_of));
    out.word(news.iter().flatten().count() as u32);
    for (key, left) in news.into_iter().flatten() {
        out.long(key);
        left.words().into_iter().for_each(|word| out.word(word));
    }
}

/// Every PC in the same step: an event is handed over by `work`, and the things of `told` (`split`) were so when it happened.
/// `stays`: that is the last that is told of them.
pub(super) fn as_then(told: &[u8], stays: bool, work: impl FnOnce()) {
    let mut then = [(0, Left::NONE); VALUES];
    for (to, (key, left)) in then.iter_mut().zip(unpack(told)) {
        count(&TOLD);
        let Some(own) = leave::here(key) else {
            count(&MISSING);
            continue;
        };
        *to = (runtime_of(own), left);
        let sector = local::sector_key(own.value());
        if stays && decides(sector) != Decides::Everyone {
            keep(to.0, sector, left);
        }
    }
    let before = THEN.get();
    THEN.set(then);
    guard::finally(work, || THEN.set(before));
}

/// Every PC: from now on somebody decides for the sector `sector`, or nobody; `begin` says what is in it.
pub(super) fn begins(sector: u64) {
    KEPT.forget(sector);
}

/// Every PC: the live `object` is in the sector `sector` that begins.
pub(super) fn begin(sector: u64, object: Address) {
    if is_thing(object)
        && let Some((runtime, left)) = news_of(sector, object)
    {
        keep(runtime, sector, left);
    }
}

/// Every PC in the same step: the ship at `ship` goes from the sector `before` into the sector `sector`.
pub(super) fn enters(ship: Address, before: u64, sector: u64) {
    let runtime = runtime_of(ship);
    let left = match decides(before) {
        Decides::Everyone => news_of(0, ship).map(|own| own.1),
        _ => KEPT.told(runtime, before),
    };
    KEPT.left(runtime);
    if decides(sector) != Decides::Everyone
        && let Some(left) = left
    {
        keep(runtime, sector, left);
    }
}

/// The part of the `PERF_UNLIKE` row. The first two are the same on every PC.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_lf_searched", SEARCHED.load(Relaxed));
    row.hex64("sown_lf_searched_sum", SEARCHED_SUM.load(Relaxed));
    row.u64("sown_lf_searched_otherwise", SEARCHED_OTHERWISE.load(Relaxed));
}

/// The part of the `PERF_NEAR` row. The first three are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_lf_asked", ALL.load(Relaxed));
    row.hex64("sown_lf_sum", SUM.load(Relaxed));
    for (name, value) in [
        ("sown_lf_told", &TOLD),
        ("sown_lf_otherwise", &OTHERWISE),
        ("sown_lf_nameless", &NAMELESS),
        ("sown_lf_missing", &MISSING),
        ("sown_lf_full", &FULL),
        ("sown_lf_later", &LATER),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    for (name, ticks) in [("sown_lf_read_us", &READ_TICKS), ("sown_lf_beside_us", &BESIDE_TICKS)] {
        row.u64(name, qpc_to_us(ticks.load(Relaxed), qpc_freq()));
    }
}
