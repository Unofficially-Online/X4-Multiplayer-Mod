//! Whether there is a way for a person near a player, and how a lift stands, as X4's scripts see it. The script that moves the
//! people (`persons`) asks X4 both. X4 says of a room nobody is near that everybody finds a way there, and near a player it
//! looks at the plan of the floor and at the person: another answer on each PC. A lift opens and shuts where its place is
//! worked out, and stands still on the other PCs.
//! So the owner of the place answers for all. Each PC asks in the same step, the owner's asks X4 and tells what is new. Until
//! that is there a way is what it is where nobody is near: there is one for everybody who need not be able to walk it. For
//! without a way the script puts the person at the end at once, in a player's sight. If there is none after all, the script
//! ends a walk that does not begin or stands still by itself, seconds later, and the owner's no is there for the next one
//! (READING). A lift stands elsewhere until the owner has answered, and the script asks again. One that was asked for is
//! looked at again for `REMEMBERED` steps, for it goes on by itself.
//! The words of a script that X4 answers from what is laid out near a player go the same way (`near_words`).
//! So does who is on the way to a place: the script that lends out a lift asks for the first of them, and as long as somebody
//! is on the way it sends nobody else in. X4 ties a person to the place only where the walk is worked out. All PCs hear of the
//! one the owner's X4 names first, and until that is told of nobody (READING: then a second one may be sent in some steps
//! behind the first; the first hears it a second time and is on the way already).
//! And so does the place at a ship's hull where somebody welds (`welds`).
//! Where nobody is near for all PCs (`attention`) there is no need to ask anybody.
//! IN A SECTOR NOBODY OWNS each PC's X4 has all that is near a player. But a ship that came out of an owned one brings its rooms
//! as they stand on each PC: a part of a room moves on one and stands still on the other (READING). MEASURED in near99-meet: a
//! ship with people aboard crossed at step 2,204, their bodies in other motions on each PC, and at 2,207 the script of the people
//! found a room that can not be walked in now on PC 2 alone; which room, no row said. So a word is answered by one PC for all there,
//! too, that of the lowest slot somebody plays in (`speaks`). The other three questions are answered by each X4 as before;
//! `sown_wp_free` (so many times, for scripts all PCs run) and `_free_sum` (made of the answers) are the same on every PC as long
//! as that is right.
//! PEOPLE WHO GO ON BY ONE PC'S WORD (`underway`) are what makes them unlike there: each PC has them, their walk and the lift they
//! wait for otherwise until that way has ended. MEASURED in docks12-land2: seven people of a station went on so when its sector
//! opened; at 1,337 a script that plans a way wrote 822 values on PC 1 and 927 on PC 2, by 1,340 the scripts had asked X4 seven
//! times here and ten times there, one of the seven had been put somewhere on PC 2 alone, and at 1,338 the worlds had parted.
//! INFERENCE from the scripts' places and those counts: "is there a way" was the question. So the three questions are answered by
//! the PC whose word they go on by, as an owner's: whether there is a way for one of them, and for a place or a lift in the ship or
//! station one of them is in. `sown_wp_held` (so many times, for scripts all PCs run) is the same on every PC; `sown_wp_held_own`
//! (this PC's X4 says otherwise) is each PC's own: above 0 on one, the worlds would have parted there.
//! X4 says no, too, where somebody is near and it has no plan of the floor. MEASURED in test-pad-0512: one was missing on PC 2 alone
//! from 2,360 on (`sown_fs_bare`), and at 3,613 the scripts had asked three times here and five times there. `sown_wp_bare`: so
//! many times a script all PCs run asked where nobody owns the sector and this PC had none. It must be the same on every PC.
//! `sown_wp_asked` and `_sum` are the same on every PC; the first above 0 says that this stands. By the rule `far` both are 0.
//! WHOEVER STANDS BESIDE ONE OF THEM walks by the same floor, and its plan is each PC's own as long as one of them is under way
//! (`floors`). MEASURED (builtmad569-0595w15): player 1's ship crossed in 7,269 with a crew on its way, and its floors were asked for
//! anew in 7,381. PC 1 had those of five interiors from 7,540 to 7,568, PC 2 from 7,617 to 7,639. In 7,560 a script asked about one
//! of the crew who went by no PC's word any more. It sent them off on PC 1 and looked for places on the way on PC 2, and the worlds
//! parted in 7,562. INFERENCE from the script: PC 1's X4 found a way and PC 2's none. READING: they went by no PC's word because a
//! script had put them somewhere (`persons::moved`). `sown_qw_asked`: so many times a script every PC runs asked whether there is a
//! way for such a one: the same on every PC. `_own_sum`, a number of what this PC's X4 answers, in order: unlike on two PCs says that
//! their floors are. At a parting `DESYNC_PEOPLE_ASK` names them (kind 2, `question` 1).
//! So about them, too, the PC answers by whose word the others go on. Until it has, there is a way, as for those, and a script that
//! sends them off then has them go on by the same word (`underway::along`). Where they stand every PC knows, but not that it is told
//! of: the question is who, from what and where to. `_otherwise`: so many times a script heard another answer than this PC's X4 gives:
//! each PC's own, above 0 says that the worlds would have parted. `X4MP_WAYS_BESIDE=0`: each X4 answers, for the red twin of a test;
//! the same on every PC.
//! Not covered: somebody in a ship whose plans are each PC's own (`plans_apart`) when nobody aboard goes on by one PC's word.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, control_position_names, control_post, entity, vector};
use x4::{Address, Cell, Row, gate, image, lockstep, net, registry};

use super::events::count;
use super::struck::Times;
use super::trade::sites::{self, Site};
use super::values::{self, Reader};
use super::{
    Decides, answers, attention, decides, leave, local, looks, near_words, news, persons, records, spots,
    told, underway,
};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::radar::target_asks::people;

/// X4's question for a way: who, the place it ends and in what, the same of where it begins (none: where the person is),
/// whether the person has to be able to walk, two more. Yes or no.
pub(super) type WayFn = extern "C" fn(Address, Address, Address, Address, Address, u8, usize, usize) -> u8;
/// X4's question whether something of an object has come to a state: the object, the state, a mark, the numbers of the names
/// of the group and of the part. Yes or no.
pub(super) type LiftFn = extern "C" fn(Address, Address, usize, Address, Address) -> u8;
/// X4 looks who is on the way to a place: what that belongs to, the list they go into, the place, a mark.
pub(super) type BoundFn = extern "C" fn(Address, Address, Address, usize) -> usize;
/// X4's growth of a full list: that, its end, what goes there.
type GrowFn = extern "C" fn(Address, Address, Address) -> usize;
/// X4's search for what one walks in around something: that, where the answer goes, which of two kinds.
type RootFn = extern "C" fn(Address, Address, u8) -> Address;

/// Answers the list has at most.
const ANSWERS_MAX: usize = 1 << 12;
/// Answers that wait to be told at most,
const WAITING: usize = 1 << 9;
/// words of one: its question, a number,
const WORDS: usize = 4;
/// and those that go in one step: behind the length, the kind, which half of it, the sector and their number.
const EACH: usize = (news::WORDS - 6) / WORDS;
/// Things the owner looks at again at most,
const LOOKED_AT: usize = 1 << 7;
/// every so many steps
const EVERY: u64 = 8;
/// and so many steps after a script has asked last.
const REMEMBERED: u64 = 2_000;
/// So many records stay free for all else.
const SPARE: usize = records::ROOM / 2;
/// Two places so near to each other, in metres, are one.
const GRAIN: f32 = 0.5;
/// Where X4's `BoundFn` for a module or a room stands (9.00),
pub(super) const OF_ROOM: u32 = 0x76_e4b0;
/// and for all else.
pub(super) const OF_OTHER: u32 = 0x44_c8f0;
/// The five kinds of questions.
const WAY: u64 = 1;
/// See `WAY`.
const LIFT: u64 = 2;
/// See `WAY`.
const WORD: u64 = 3;
/// See `WAY`.
const BOUND: u64 = 4;
/// See `WAY`.
pub(super) const WELD: u64 = 5;
/// X4's class number of what somebody can be in.
const PLACE: i32 = 0x4d;
/// Bytes of one of X4's names.
const NAME: usize = 32;

/// The switch of the answers about those who stand beside one of them: on, if it does not say 0.
const BY_ONE_WORD: &CStr = c"X4MP_WAYS_BESIDE";
/// See `BY_ONE_WORD`.
static IS_BY_ONE_WORD: AtomicBool = AtomicBool::new(true);

/// What the owners answered: `YES`, `NO`, the number of a word, the bits of somebody's key, or nothing.
static ANSWERS: Times<ANSWERS_MAX> = Times::new();
/// See `ANSWERS`.
const YES: f64 = 1.0;
/// See `ANSWERS`.
const NO: f64 = 0.0;
/// This PC's answers that are to be told: the question, the sector, the answer,
static DUE: [Cell<(u64, u64, f64)>; WAITING] = [const { Cell::new((0, 0, NO)) }; WAITING];
/// and how many.
static DUE_COUNT: AtomicUsize = AtomicUsize::new(0);

/// What was asked of a thing.
#[derive(Clone, Copy)]
enum What {
    /// Whether a lift has come to a state: the state, the numbers of the names of group and part.
    Lift(u64, [u32; 2]),
    /// X4's number of a property.
    Word(u32),
}
/// A thing a script has asked for.
#[derive(Clone, Copy)]
struct Asked {
    /// The question; 0: the place is free.
    question: u64,
    /// Its sector
    sector: u64,
    /// and its runtime ID.
    runtime: u64,
    /// What was asked,
    what: What,
    /// and the step of the last time.
    tick: u64,
}
impl Asked {
    /// None.
    const FREE: Self = Self { question: 0, sector: 0, runtime: 0, what: What::Word(0), tick: 0 };
}
/// The things in this PC's sectors that scripts have asked for.
static ASKED_FOR: [Cell<Asked>; LOOKED_AT] = [const { Cell::new(Asked::FREE) }; LOOKED_AT];

/// Answers to scripts all PCs run: the same on every PC,
static ASKS: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those nobody had answered yet: the same on every PC.
static OPEN: AtomicU64 = AtomicU64::new(0);
/// What each PC's own X4 answered to such scripts in sectors nobody owns: the same on every PC,
static FREE: AtomicU64 = AtomicU64::new(0);
/// and one number made of it in order.
static FREE_SUM: AtomicU64 = AtomicU64::new(0);
/// Those by the word people go on by (`underway`): the same on every PC,
static HELD: AtomicU64 = AtomicU64::new(0);
/// and those of them this PC's X4 has otherwise.
static HELD_OWN: AtomicU64 = AtomicU64::new(0);
/// See the head.
static BARE: AtomicU64 = AtomicU64::new(0);
/// Questions for a way for somebody beside one of them: the same on every PC,
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// and one number made of what this PC's X4 answers, in order.
static BESIDE_SUM: AtomicU64 = AtomicU64::new(0);
/// Those this PC's X4 has otherwise than what was heard.
static BESIDE_OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Answers that were told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Those there was no room for: must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Steps after which some had to wait.
static WAITS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    ANSWERS.clear();
    DUE_COUNT.store(0, Relaxed);
    ASKED_FOR.iter().for_each(|own| own.set(Asked::FREE));
    let beside = [&BESIDE, &BESIDE_SUM, &BESIDE_OTHERWISE];
    [&ASKS, &SUM, &OPEN, &FREE, &FREE_SUM, &HELD, &HELD_OWN, &BARE]
        .iter()
        .chain(&beside)
        .for_each(|own| own.store(0, Relaxed));
    let mut text = [0; 4];
    let length = net::environment_variable(BY_ONE_WORD, &mut text);
    IS_BY_ONE_WORD.store(!(length == 1 && text[0] == b'0'), Relaxed);
}

/// Every PC in the same step: the sector `sector` gets an owner, or is nobody's again.
pub(super) fn ends(sector: u64) {
    ANSWERS.forget(sector);
    let mut left = 0;
    for from in 0..DUE_COUNT.load(Relaxed) {
        let own = DUE[from].get();
        if own.1 != sector {
            DUE[left].set(own);
            left += 1;
        }
    }
    DUE_COUNT.store(left, Relaxed);
    ASKED_FOR.iter().filter(|own| own.get().sector == sector).for_each(|own| own.set(Asked::FREE));
}

/// The owner: this is the answer to `question` in the sector `sector` now. It is told when it is new.
fn due(question: u64, sector: u64, answer: f64) {
    let many = DUE_COUNT.load(Relaxed);
    if let Some(own) = DUE[..many].iter().find(|own| own.get().0 == question) {
        return own.set((question, sector, answer));
    }
    // By the bits, for a key may be a number X4's threads take for 0.
    if ANSWERS.told(question, sector).map(f64::to_bits) == Some(answer.to_bits()) {
        return;
    }
    match DUE.get(many) {
        Some(to) => {
            to.set((question, sector, answer));
            DUE_COUNT.store(many + 1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// What everybody hears: what the owner `told`, or `before` as long as it has told nothing.
pub(super) fn heard(told: Option<f64>, before: f64) -> f64 {
    told.unwrap_or(before)
}

/// The number for yes and no.
fn number(is_so: bool) -> f64 {
    if is_so { YES } else { NO }
}

/// The PC in the slot `own` answers for all in a sector of which this is `decided` there: the owner's, and in one nobody owns
/// that of the lowest slot somebody plays in, `first`.
pub(super) fn speaks(decided: Decides, first: u32, own: u32) -> bool {
    match decided {
        Decides::Here => true,
        Decides::Elsewhere => false,
        Decides::Everyone => first != 0 && first == own,
    }
}

/// See `speaks`: this PC does, in the sector `sector`, or for those that stands for (`underway`).
fn speaks_here(sector: u64) -> bool {
    speaks(underway::decides(sector), records::first_there(), view_points::local_slot_now())
}

/// This PC's X4 has given `answer` to `question` in a sector nobody owns, to a script every PC runs if it `is_common`.
fn free(question: impl FnOnce() -> u64, answer: impl FnOnce() -> u64, is_common: bool) {
    if is_common {
        count(&FREE);
        let sum = lockstep::seed(FREE_SUM.load(Relaxed), gate::tick(), question(), answer(), 0, 0);
        FREE_SUM.store(sum, Relaxed);
    }
}

/// The answer to `question` in the sector `sector`, for everybody, and `before` there is one; `is_common`: every PC asks. The
/// one that `speaks` asks `here`, this PC's X4, as well; for those `sector` stands for (`underway`) every PC does, to compare.
fn answer(question: u64, sector: u64, is_common: bool, before: f64, here: impl FnOnce() -> f64) -> f64 {
    let is_held = underway::teller(sector).is_some();
    let own = (is_common && (is_held || speaks_here(sector))).then(here);
    if let Some(own) = own.filter(|_| speaks_here(sector)) {
        due(question, sector, own);
    }
    let told = ANSWERS.told(question, sector);
    let answer = heard(told, before);
    // How often X4 looks at a condition is each PC's own.
    if is_common && !(is_held && looks::is_checking()) {
        HELD.fetch_add(is_held.into(), Relaxed);
        let is_otherwise = own.is_some_and(|own| own.to_bits() != answer.to_bits());
        HELD_OWN.fetch_add((is_held && is_otherwise).into(), Relaxed);
        OPEN.fetch_add(u64::from(told.is_none()), Relaxed);
        note(question, answer);
    }
    answer
}

/// What everybody hears to `question` in the sector `sector` with an owner, bits; `before`: until that has told something.
/// `is_common`: every PC asks. The owner gives its own answer to `says`.
pub(super) fn said(question: u64, sector: u64, is_common: bool, before: u64) -> u64 {
    let told = ANSWERS.told(question, sector);
    let answer = heard(told, f64::from_bits(before));
    if is_common {
        OPEN.fetch_add(u64::from(told.is_none()), Relaxed);
        note(question, answer);
    }
    answer.to_bits()
}

/// The owner's X4 answers `question` in the sector `sector` with these bits: that is told when it is new.
pub(super) fn says(question: u64, sector: u64, bits: u64) {
    due(question, sector, f64::from_bits(bits));
}

/// Every PC has asked `question` and heard this.
fn note(question: u64, answer: f64) {
    count(&ASKS);
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), question, answer.to_bits(), 0, 0), Relaxed);
    people::asked(people::WAY, question, 0, answer.to_bits(), 0);
}

/// The key of the live object at `object` that every PC has.
fn key_at(object: Address) -> u64 {
    leave::key_by_all(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()).unwrap_or(0)
}

/// One number made of a place: another one `GRAIN` away.
pub(super) fn grain(place: [f32; 3]) -> u64 {
    let nearest = |own: f32| (own / GRAIN + if own < 0.0 { -0.5 } else { 0.5 }) as i64;
    place.iter().fold(0, |all, &own| lockstep::mix(all ^ nearest(own) as u64))
}

/// The place at the front of X4's `pose`.
fn place_at(pose: Address) -> [f32; 3] {
    if pose.is_null() { [0.0; 3] } else { pose.load_plain::<[f32; 3]>() }
}

/// What one walks in: the first of the two `roots` of where the way ends that the beginning is in, in X4's order. `is_same`:
/// the way ends in what it begins in, and then X4 looks at the first alone.
pub(super) fn root(roots: [usize; 2], is_same: bool, is_in: impl Fn(usize) -> bool) -> Option<usize> {
    let [first, second] = roots;
    if first != 0 && is_in(first) {
        return Some(first);
    }
    (!is_same && second != 0 && second != first && is_in(second)).then_some(second)
}

/// What one walks in around the live thing at `place`, the one or the other of two kinds, or null.
fn walked_in(place: Address, which: u8) -> Address {
    let mut to = Address::NULL;
    let at = Address::new(core::ptr::from_mut(&mut to).expose_provenance());
    entity::proposed::function::WALKABLE_ROOM_75B5F0.as_c_fn::<RootFn>()(place, at, which);
    at.load_plain::<Address>()
}

/// What stands for the sector of those who go on by one PC's word in the ship or station (`around`) of somebody who does not, if
/// every PC asks about that one, in a place that `decides`. None: there is nobody. The same on every PC.
pub(super) fn beside(decides: Decides, is_common: bool, around: impl FnOnce() -> Option<u64>) -> Option<u64> {
    if is_common && decides == Decides::Everyone { around() } else { None }
}

/// This PC's X4 has found a way for `person` to something in `end_in` or not, who stands beside one of them.
fn by_this_floor(person: Address, end_in: Address, is_found: bool) {
    count(&BESIDE);
    let [who, to] = [person, end_in].map(|own| if own.is_null() { 0 } else { key_at(own) });
    let sum = lockstep::seed(BESIDE_SUM.load(Relaxed), gate::tick(), who, to, is_found.into(), 0);
    BESIDE_SUM.store(sum, Relaxed);
    people::asked(people::WAY, who, people::BY_THIS_FLOOR, is_found.into(), to);
}

/// X4 looks for a way, on any thread. A script every PC runs hears what the owner of the place says.
#[allow(clippy::too_many_arguments, reason = "X4's")]
pub(super) extern "C" fn on_way(
    person: Address,
    end: Address,
    end_in: Address,
    start: Address,
    start_in: Address,
    walks: u8,
    a: usize,
    b: usize,
) -> u8 {
    let here = || sites::original::<WayFn>(Site::Way)(person, end, end_in, start, start_in, walks, a, b);
    if !told::is_outside() || !attention::is_on() {
        return here();
    }
    let sector = underway::sector_of(person);
    let is_common = told::is_common();
    let by = beside(underway::decides(sector), is_common, || underway::around(person));
    let own = by.map(|_| here());
    if let Some(own) = own {
        by_this_floor(person, end_in, own != 0);
    }
    let here = || own.unwrap_or_else(here);
    let by = by.filter(|_| IS_BY_ONE_WORD.load(Relaxed));
    let sector = by.unwrap_or(sector);
    let is_held = underway::teller(sector).is_some();
    if underway::decides(sector) == Decides::Everyone || is_held && !is_common {
        let own = here();
        free(|| WAY ^ key_at(person), || u64::from(own != 0), is_common);
        if is_common && !end_in.is_null() {
            let place = walked_in(end_in, 1);
            BARE.fetch_add((!place.is_null() && near_words::is_bare(place)).into(), Relaxed);
        }
        return own;
    }
    let begins = begins(person, start, start_in, end_in, sector);
    let Some((from, place, is_known)) = begins.filter(|_| !end_in.is_null()) else {
        return 0; // X4 says so, too, on every PC
    };
    let around = |which: u8| walked_in(end_in, which).value();
    let is_in = |root: usize| attention::chain(from).any(|own| own.value() == root);
    let Some(root) = root([around(1), around(0)], from == end_in, is_in) else {
        return 0; // the same
    };
    let is_known = is_known || by.is_some();
    let who = if walks == 0 && by.is_none() { 0 } else { key_at(person) };
    let place = grain(place);
    let end = lockstep::mix(grain(place_at(end)) ^ key_at(end_in));
    let question = lockstep::seed(WAY, who, end, key_at(from), place, 0) | 1;
    if !is_known || !(is_held || attention::is_near(Address::new(root), sector)) {
        // Nobody is near, or nobody has told where the person is, for it has just come or is in a room nobody is told of:
        // whoever need not be able to walk finds a way, and nobody else can.
        if is_common {
            note(question, number(walks == 0));
        }
        return u8::from(walks == 0);
    }
    let heard = answer(question, sector, is_common, number(walks == 0), || number(here() != 0)) == YES;
    BESIDE_OTHERWISE.fetch_add(own.is_some_and(|own| (own != 0) != heard).into(), Relaxed);
    heard.into()
}

/// Where a way begins for everybody: in what, the place there, and whether that was told or named. None: in nothing X4 looks
/// at.
fn begins(
    person: Address,
    start: Address,
    start_in: Address,
    end_in: Address,
    sector: u64,
) -> Option<(Address, [f32; 3], bool)> {
    if !start.is_null() {
        let own = if start_in.is_null() { end_in } else { start_in };
        return (!own.is_null()).then(|| (own, place_at(start), true));
    }
    let is_place = |own: Address| own.component().and_then(|own| own.is_class(PLACE)) == Some(true);
    if let Some((own, place)) = persons::place_of(person, sector) {
        return is_place(own).then_some((own, place, true));
    }
    let own = person.offset(component::PARENT.offset).load_plain::<Address>();
    (!own.is_null() && is_place(own)).then_some((own, [0.0; 3], false))
}

/// One number made of the name with X4's number `number`, for these numbers are each PC's own; 0: X4 has none.
fn name(number: u32) -> u64 {
    let all = image::load_global(&control_post::global::POSITION_NAMES);
    if all.is_null() {
        return 0;
    }
    let [first, end] = all.offset(control_position_names::proposed::BEGIN).load_plain::<[usize; 2]>();
    let at = first + number as usize * NAME;
    if at >= end {
        return 0;
    }
    values::letters(Address::new(at), 0).map_or(0, |name| values::hash(name.bytes()))
}

/// Where the live thing at `object` is asked about, in the sector `sector`: there, when that has an owner, else with those who go on
/// by one PC's word in the same ship or station (`underway`), if every PC asks. None: each X4 answers.
fn asked_in(object: Address, sector: u64, is_common: bool) -> Option<u64> {
    if decides(sector) == Decides::Everyone {
        underway::around(object).filter(|_| is_common)
    } else {
        Some(sector)
    }
}

/// X4 looks whether a part of the object at `object` has come to a state. A script every PC runs, or a condition of one,
/// hears what the owner of the place says.
pub(super) extern "C" fn on_lift(
    object: Address,
    state: Address,
    mark: usize,
    group: Address,
    part: Address,
) -> u8 {
    let here = || sites::original::<LiftFn>(Site::Lift)(object, state, mark, group, part);
    if !gate::on_frame_thread() || !attention::is_on() || answers::asking() {
        return here();
    }
    let checks = looks::is_checking();
    let sector = local::sector_key(object.value());
    if !(checks || told::is_outside()) {
        return here();
    }
    let is_common = checks || told::is_common();
    let Some(sector) = asked_in(object, sector, is_common) else {
        let own = here();
        // How often X4 looks at a condition is each PC's own.
        free(|| LIFT ^ key_at(object), || u64::from(own != 0), is_common && !checks);
        return own;
    };
    let own = state.load_plain::<u64>();
    let names = [group.load_plain::<u32>(), part.load_plain::<u32>()];
    let question = lockstep::seed(LIFT, 0, key_at(object), own, name(names[0]), name(names[1])) | 1;
    if is_common && underway::decides(sector) == Decides::Here {
        let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        remember(Asked { question, sector, runtime, what: What::Lift(own, names), tick: gate::tick() });
    }
    (answer(question, sector, is_common, NO, || number(here() != 0)) == YES).into()
}

/// What a script hears that asks for the property with X4's number `word` of the live thing at `object` in the sector
/// `sector`; `here`: what this PC's X4 says, `before`: what everybody hears until the one that `speaks` has told it.
pub(super) fn word(object: Address, word: u32, sector: u64, is_common: bool, before: f64, here: f64) -> f64 {
    let question = lockstep::seed(WORD, word.into(), key_at(object), 0, 0, 0) | 1;
    if is_common && speaks_here(sector) {
        let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        remember(Asked { question, sector, runtime, what: What::Word(word), tick: gate::tick() });
    }
    answer(question, sector, is_common, before, || here)
}

/// `list`, X4's list of things, has `one` and nothing else, or nothing at all when that is null.
pub(super) fn only(list: Address, one: Address, grow: impl FnOnce(Address, Address, Address)) {
    let [first, _, room] = list.load_plain::<[usize; 3]>();
    let end = list.offset(vector::END);
    end.store_plain(first);
    if one.is_null() {
        return;
    }
    if first == room {
        let one = one.value();
        return grow(list, Address::new(first), Address::new(core::ptr::from_ref(&one).expose_provenance()));
    }
    Address::new(first).store_plain(one.value());
    end.store_plain(first + size_of::<usize>());
}

/// X4 looks who is on the way to `place` of the live thing at `object`, for a script; `AT`: where its function stands. A
/// script every PC runs hears of the one the owner names, or of nobody.
pub(super) extern "C" fn on_bound<const AT: u32>(
    object: Address,
    list: Address,
    place: Address,
    mark: usize,
) -> usize {
    let own =
        image::address(AT).as_c_fn::<BoundFn>().expect("ways: who is on the way")(object, list, place, mark);
    if !told::is_outside() || !attention::is_on() || looks::is_checking() {
        return own;
    }
    let sector = local::sector_key(object.value());
    let is_common = told::is_common() && !answers::asking();
    let Some(sector) = asked_in(object, sector, is_common) else {
        let [first, end] = list.load_plain::<[usize; 2]>();
        let named = || if first == end { 0 } else { key_at(Address::new(first).load_plain::<Address>()) };
        free(|| BOUND ^ key_at(object), named, is_common);
        return own;
    };
    let which = spots::Ties::of(object).number(place.value()).map_or(0, |number| u64::from(number) + 1);
    let question = lockstep::seed(BOUND, 0, key_at(object), which, 0, 0) | 1;
    let [first, end] = list.load_plain::<[usize; 2]>();
    let own_first = if first == end { Address::NULL } else { Address::new(first).load_plain::<Address>() };
    let here = if own_first.is_null() { 0 } else { key_at(own_first) }; // X4 lists nobody, too
    let named = answer(question, sector, is_common, NO, || f64::from_bits(here)).to_bits();
    near_words::note_bound(is_common && named != here);
    only(list, leave::here(named).unwrap_or(Address::NULL), |list, end, one| {
        vector::function::GROW_INSERT.as_c_fn::<GrowFn>()(list, end, one);
    });
    own
}

/// The owner looks at `own` again. The one that was asked for longest ago gives way when there is no room.
fn remember(own: Asked) {
    let place = ASKED_FOR.iter().find(|at| at.get().question == own.question);
    if let Some(place) = place.or_else(|| ASKED_FOR.iter().min_by_key(|at| at.get().tick)) {
        place.set(own);
    }
}

/// The one that `speaks`: how the things stand that scripts have asked for.
fn look_again() {
    let tick = gate::tick();
    if !tick.is_multiple_of(EVERY) {
        return;
    }
    for place in ASKED_FOR.iter().filter(|own| own.get().question != 0) {
        let own = place.get();
        let object = registry::find(own.runtime).map(Address::of);
        let is_there = |at: &Address| match underway::teller(own.sector) {
            Some(_) => asked_in(*at, local::sector_key(at.value()), true) == Some(own.sector),
            None => local::sector_key(at.value()) == own.sector,
        };
        let object = object.filter(is_there);
        let Some(object) = object.filter(|_| tick.wrapping_sub(own.tick) < REMEMBERED) else {
            place.set(Asked::FREE);
            continue;
        };
        let answer = match own.what {
            What::Lift(state, names) => {
                let at = |own: &u32| Address::new(core::ptr::from_ref(own).expose_provenance());
                let state = Address::new(core::ptr::from_ref(&state).expose_provenance());
                let look = sites::original::<LiftFn>(Site::Lift);
                Some(number(look(object, state, 0, at(&names[0]), at(&names[1])) != 0))
            }
            What::Word(word) => near_words::here(object, word),
        };
        if let Some(answer) = answer {
            due(own.question, own.sector, answer);
        }
    }
}

/// The owner, after a step: its new answers go now, those of one sector.
pub(super) fn say() {
    look_again();
    let all = DUE_COUNT.load(Relaxed);
    if all == 0 {
        return;
    }
    if records::free() < SPARE {
        return count(&WAITS);
    }
    let sector = DUE[0].get().1;
    let is_now = |own: &(u64, u64, f64)| own.1 == sector;
    let many = DUE[..all].iter().map(Cell::get).filter(is_now).take(EACH).count();
    let is_sent = news::send(|out| {
        out.word(persons::CODE);
        out.word(persons::ANSWERS);
        out.long(sector);
        out.word(many as u32);
        for (question, _, answer) in DUE[..all].iter().map(Cell::get).filter(is_now).take(EACH) {
            out.long(question);
            out.long(answer.to_bits());
        }
    });
    if !is_sent {
        return count(&WAITS);
    }
    let mut gone = 0;
    let mut left = 0;
    for from in 0..all {
        let own = DUE[from].get();
        if is_now(&own) && gone < many {
            gone += 1;
        } else {
            DUE[left].set(own);
            left += 1;
        }
    }
    DUE_COUNT.store(left, Relaxed);
}

/// Every PC in the same step: these answers of the one that `speaks` in the sector `sector` hold for everybody. Those of an
/// owner that come when it is nobody's again do no harm: words alone are asked for here then, and who speaks now tells a new
/// answer where that is another one.
pub(super) fn go(sector: u64, mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    for _ in 0..from.word()? {
        let (question, answer) = (from.long()?, f64::from_bits(from.long()?));
        // With no room the first of those it could be put for goes: it is asked for again.
        ANSWERS.tell((question, sector, answer), |_| true);
    }
    Some(&TOLD)
}

/// Its part of the `PERF_HANDS` row: the first is the same on every PC, and so must be the last.
pub(super) fn held_fields(row: &mut Row<'_>) {
    row.u64("sown_wp_held", HELD.load(Relaxed));
    row.u64("sown_wp_held_own", HELD_OWN.load(Relaxed));
    row.u64("sown_wp_bare", BARE.load(Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_qw_asked", BESIDE.load(Relaxed)).hex64("sown_qw_own_sum", BESIDE_SUM.load(Relaxed));
    row.u64("sown_qw_otherwise", BESIDE_OTHERWISE.load(Relaxed));
}

/// Its part of the `PERF_UNLIKE` row. All but the last two are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wp_asked", ASKS.load(Relaxed));
    row.hex64("sown_wp_sum", SUM.load(Relaxed));
    row.u64("sown_wp_free", FREE.load(Relaxed));
    row.hex64("sown_wp_free_sum", FREE_SUM.load(Relaxed));
    for (name, value) in
        [("sown_wp_open", &OPEN), ("sown_wp_told", &TOLD), ("sown_wp_full", &FULL), ("sown_wp_waits", &WAITS)]
    {
        row.u64(name, value.load(Relaxed));
    }
}
