//! Octrees (determinism/navigation/nav_octree/own.h): the shape of a station or a big ship, which X4 works out on a thread of
//! its own when a ship is to find its way there. The PCs agree on them by a running number, which holds only while all ask
//! for the same. In a sector with an owner only its owner asks, so there it is that PC's own.
//!
//! THE OTHERS GET THEM TOO (told.h): the owner tells each one as soon as it is built (`records::OCTREES`), and in that
//! record's step every PC gives it a number and builds its own, from the parts of the same object. MEASURED in eight logs: 7
//! or 8 octrees a game, 6 to 13 seconds all together, the longest 6.0. X4 builds them beside the game.
//! A SECTOR WAITS FOR THEM before it is handed over (`are_there`, asked by `travel` before it begins): until then it is its
//! owner's as before, and its ships move. All have them in the same step, for the reports go with the input. Otherwise a
//! station would have none for some seconds when two players meet there, and nobody docks and no small traffic flies.
//! It waits `PATIENCE` steps at most, `HURRIED` when a player is in there or waits to come in; what is not there then all build
//! behind the opening. For somebody who joins and for a resync it does not wait.
//! One that a PC lacks all the same is built before that PC says that it has the same as the others, the owner too (`are_same`,
//! asked by `equal`): its object came there only behind the record, or it has changed since all had it. It shows when it is
//! there, without a number: one PC alone may never ask for a number, for that shifts all later ones. Where a sector opens and
//! not all have said so all throw away what was told for it, and get a number each in that step (`opens`).
//! A STATION CHANGES WHILE THE PCS SAY THIS, for a module dies in a sector that flies: all lose the octree in one step. One
//! that has said it already builds none any more before the sector opens, and one that has not builds it first. So each says
//! what is in the ones it has, too (`mark`): where that is otherwise somewhere the sector opens as if nobody had proved
//! them. Where all had said it, all lack it alike.
//! WHAT ALL HAD BEFORE A SECTOR HAD AN OWNER stays on every PC (own.h). Only what its owner told later was looked at when the
//! sector opened: so each PC says what it has of every station there (`mark`) and waits for those all have asked for
//! (`are_same`), and where they do not have the same all throw them away (`opens`). What a station near a player has none of
//! all ask for in one step, `SETTLES` steps later: X4 asks as soon as a station comes into the physics, and that is not the
//! same step on every PC.
//! A STATION HAS OTHER PARTS THAN ITS OCTREE, for X4 made a room in it. When X4 asks for the octree again its parts are held
//! against the ones it was worked out from (shapes.h), and that was not on every PC. The owner's looks in the step of the room,
//! and X4 shows a new part to a look only one step later (READING), so it found nothing new; the others look when the sector has
//! settled, for there the station came into the physics again. MEASURED (test-asks-0514, step 2,065, 90 steps behind the
//! opening): one PC alone gave two numbers for the station with new rooms, and the same in test-pad-0514 and test-scenes-0514.
//! From then on every octree showed at other steps on each PC, and with it the small traffic of a zone went on, whose police
//! ships one PC made alone. So in that one step all look at all stations there, whoever was asked (`Doors::look`).
//! AND EACH THAT IS LOOKED AT GETS A NUMBER ON EVERY PC (`EVEN`, shapes.h), for one PC's copy can be of other parts than the
//! others', and then it alone finds new ones. MEASURED: r60on-dayCr-0595w22-1, 8,813: one number more on PC 2, two octrees of a
//! station 20 steps apart behind it, and in 9,089 three police ships on PC 2 alone; row 546. `sown_ox_even` counts these
//! numbers and is the same on every PC; `sown_ox_even_idle` those for which this PC worked nothing out: where that one is unlike,
//! the case came. `X4MP_MAPS_EVEN=0`: only who finds other parts gives a number, for the red twin of a test.
//! WHILE A SECTOR FLIES (`flies`) it has its owner still, and all PCs fly its ships: a look there finds what all have agreed
//! on, and no PC's own, which is there when that PC's thread is through (own.h). Behind the opening all ask, as for any other.
//! AND WHILE IT IS LOOKED AT (`equal`) its owner looks at no station's parts alone (`RESTS`, shapes.h): what it says of its
//! octrees (`mark`) holds until the sector opens. MEASURED (jumps54-far-b, 8,410): a player jumped to a station in another PC's
//! sector, its owner renewed that station's octrees behind his word, and the sector opened as proved with two of them hidden
//! on his PC alone. `sown_ox_rested`, each PC's own: stations' octrees that waited so, wanted above 0 on some PC. The mark of
//! that fault is `sown_ox_opened_sum` unlike.
//! WHAT A SECTOR THAT IS LOOKED AT LACKS IS WORKED OUT FIRST (`hurry`, turns.h). X4's thread has an order of its own, in which the
//! octrees with flag 1 come last, and with many PCs' sectors it is never through. MEASURED (loop3-0557x-asks): three sectors
//! stood 1,200 steps with not one ship unlike, for octrees asked for up to 3,000 steps before, and opened without a proof.
//! `sown_ox_first`, each PC's own: requests taken out of X4's order for such a sector, wanted above 0 on some PC;
//! `sown_ox_oldest`: those taken because this PC's reports stood on them (agreed.h), and `sown_ox_short`: its reports that could
//! not tell of every number, wanted few: what they leave out shows on no PC, built or not. The mark of that fault is `sown_eq_loud`
//! above 0 with `sown_ox_held` growing in each step while `sown_fp_unlike` is 0.
//! WHAT TO READ: `sown_ox_told`, `_sum`, `_stale`, `_opened`, `_opened_sum`, `_anew`, `_changed`, `_asked` and `_asked_sum`
//! (stations' octrees all asked for a moment after their sector opened) are the same on every PC, and `_looked`, those all
//! looked at then: wanted above 0; `_lost` and `_full` are 0. Each PC's own: `_held` steps in which it waited for its own
//! before it said that it has the same, `_wait_max` steps a sector waited, `_late` sectors that went without, `_inside` steps a
//! player stood in one that was another's still because of this, and `_inside_from` the first of these, `_stayed` objects that
//! kept their octrees when they left the physics: wanted above 0 on a PC that has lost a sector with a station, for then this
//! part stands; an owner's own PC counts there, too, when its player flies away from a station within the sector, so above 0 on
//! both is no fault. `_unseen`, each PC's own, too: looks in a sector that flies that did not get to see this PC's own one,
//! wanted above 0 on some PC; `_lacked` is 0: looks there that found none though the others have one. SHIPS keep theirs like
//! stations, but what they have is not compared, thrown away or asked for here: `requested=` and `assigned=` unlike while all
//! `sown_ox_` are alike is a big ship near a meeting, not a station. In the NAV_OCTREE row
//! `told=all:kept:absent:missing:unlike:late`, `absent` is the same on every PC, or one of them lacks an object the others
//! have: that is red, and the first thing to look at. `unlike` is no fault by itself: a station can change while the record is
//! on its way, and two owners can tell ships of one model.
//! `sown_ox_left`, each PC's own: requests that were given up while they waited in X4's queue, and that its thread dropped
//! (own.h): above 0 on some PC where sectors opened without a proof, or this part never ran. `sown_ox_no_record` is 0 on every
//! PC: octrees worked out though nobody had a record of them. Such a one shows on that PC alone, and every later number stands
//! for another station there.
//! Only where owners change by the rule `near`: elsewhere the sector loading's own end of the agreement does it.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component};
use x4::{Address, Cell, Row, gate, lockstep, net, registry};

use super::events::count;
use super::plan::NAMED_MAX;
use super::records::{self, Numbers};
use super::travel::MET;
use super::values::Reader;
use super::{
    Decides, PLAN, attention, decides, equal, flies, hangs, is_near, leave, local, owner_now, pieces, props,
    travel,
};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::determinism::creation::runtime_ids::routes_resolve;

/// Steps a sector waits at most: some 20 to 30 seconds,
const PATIENCE: u64 = 600;
/// and when a player waits for it.
const HURRIED: u64 = 100;
/// This PC looks for new ones every so many steps.
const EVERY: u64 = 10;
/// Told in one record, at most.
pub(super) const EACH: usize = 16;
/// Looked at, at most.
const OWNS: usize = 256;
/// Worked out before all others, at most (turns.h `NOCT_FIRSTS`).
const FIRSTS: usize = 64;
/// The record goes over the line in a few steps; behind so many it is told again.
const GONE: u64 = 1_200;

/// One of them, as C has it (told.h `noct_told`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Told {
    /// The runtime ID of its object; 0: it is not here.
    pub(super) object: u64,
    /// That of the object the parts of its model are from; 0: it has parts of its own.
    pub(super) origin: u64,
    /// What is in it, as one number; 0: all work it out anew.
    pub(super) content: u64,
    /// The object's key,
    pub(super) portable: u64,
    /// and class,
    pub(super) class: u32,
    /// and which of X4's two it is (bit 0), and whether the model's first object is not here (bit 1).
    pub(super) flag: u32,
}

/// Bytes of one in a record.
const BYTES: usize = 5 * size_of::<u64>();

/// C's part (told.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// The request keys of this PC's own ones, at most so many; how many.
    own: extern "C" fn(*mut u64, u32) -> u32,
    /// What is to be told of one: 1; 0: nothing; 2: it is not built yet.
    about: extern "C" fn(u64, *mut Told) -> i32,
    /// Every PC: these get a number at the next join, and are built where they are not there.
    tell: extern "C" fn(*const Told, u32),
    /// How many numbers were given, up to which all are shown, how many objects kept theirs without physics, the looks
    /// in a sector that flies for this PC's own and for what it alone lacks, the requests dropped in X4's queue, the
    /// octrees that came without a record, the owner's of stations that waited while their sector was looked at, and the
    /// requests taken out of X4's order: for a sector that waits, and because this PC's reports stood on them; those of its
    /// reports that could not tell of every number; and the numbers given in the looks of all, and those of them for which this
    /// PC worked nothing out.
    numbers: extern "C" fn(*mut u64),
    /// Has this PC one that was told, for everybody? 1: yes, or its object is not here; 0: no. Then with `BUILD` it is built and
    /// shows when it is there, and with `ASK`, on the owner's PC, it is asked for as if somebody there needed it.
    has: extern "C" fn(*const Told, i32) -> i32,
    /// What is in the one this PC has of a told one: `Told::content`, or of one it built since without a number what came out.
    content: extern "C" fn(*const Told) -> u64,
    /// What this PC has of a station's own, by its runtime ID and flag: `NONE` that is everybody's; 1: it is there, and what is in
    /// it; 2: all wait for it; below `NONE`: nobody can ask for it.
    stands: extern "C" fn(u64, u32, *mut Told) -> i32,
    /// The request keys of everybody's that are not there yet, at most so many; how many.
    waits: extern "C" fn(*mut u64, u32) -> u32,
    /// Every PC in the same step: a station's own is asked for, whatever this PC has of it, and gets a number.
    ask: extern "C" fn(u64, u32),
    /// Every PC in the same step: what this PC has of a station's own goes.
    drop: extern "C" fn(u64, u32),
    /// Every PC in the same step: the station's parts are held against those its own was worked out from, at the next join.
    /// 0: there is none.
    look: extern "C" fn(u64, u32) -> i32,
    /// The request keys X4's thread takes before all others from now on, in this order; how many.
    first: extern "C" fn(*const u64, u32),
}

/// See `Doors::stands`.
pub(super) const NONE: i32 = 0;
/// X4's level from which on a station is in the physics, and X4 asks for its octrees.
pub(super) const IN_PHYSICS: i32 = 7;
/// So many steps after its opening all ask for what is missing in a sector: by then every PC has the levels of the sector and
/// its zones as the others have. `ANEW` steps before X4 looks at its stations once more (`attention::looks_anew`), in the same
/// step on every PC: they alone are asked for, and a sector can have thousands of other things.
const SETTLES: u64 = 90;
const ANEW: u64 = 3;
/// The sectors opened a moment ago, and the step up to which they settle: the same on every PC. Written between two steps.
static SETTLING: [(AtomicU64, AtomicU64); NAMED_MAX] =
    [const { (AtomicU64::new(0), AtomicU64::new(0)) }; NAMED_MAX];
/// There is one: X4 looks for octrees many times in a step, and nearly always there is none.
static IS_SETTLING: AtomicBool = AtomicBool::new(false);
/// The switch of the numbers all give in their looks: on, if it does not say 0.
const EVEN: &CStr = c"X4MP_MAPS_EVEN";
/// See `EVEN`.
static IS_EVEN: AtomicBool = AtomicBool::new(true);
/// To `Doors::look`, beside the flag: a number on every PC.
const A_NUMBER: u32 = 2;

/// `FLIES` and `RESTS` of the sector at a place, or 0. Written between two steps.
static ON_THE_WAY: [AtomicI32; NAMED_MAX] = [const { AtomicI32::new(0) }; NAMED_MAX];
/// In an answer for C, with 1 or 3: all PCs fly the ships of the sector though it has an owner (`flies::is_shared`).
pub(super) const FLIES: i32 = 4;
/// The same: it is looked at (`equal`) or flies, and its owner renews no station's octree alone.
pub(super) const RESTS: i32 = 8;

/// See `Doors::has`: nothing more,
const LOOK: i32 = 0;
/// what is missing is built,
const BUILD: i32 = 1;
/// or the owner has it built, and tells it again.
const ASK: i32 = 2;

/// See `Doors`; None: X4 has its octrees as it does alone.
static DOORS: Cell<Option<Doors>> = Cell::new(None);
/// The step in which this PC told some that are on their way still; 0: none.
static SENT: AtomicU64 = AtomicU64::new(0);
/// The step in which they came back, until their numbers are known; 0: they are.
static HEARD: AtomicU64 = AtomicU64::new(0);
/// The numbers up to this one have to be shown before a sector of this PC goes.
static UP_TO: AtomicU64 = AtomicU64::new(0);
/// The step since which the sector at a place waits, the last one in which `travel` asked, and whether it has waited too long.
static WAITS: [(AtomicU64, AtomicU64, AtomicBool); NAMED_MAX] =
    [const { (AtomicU64::new(0), AtomicU64::new(0), AtomicBool::new(false)) }; NAMED_MAX];

/// Told for sectors that still have their owner: the sector's key, the object's, and the rest. The same on every PC.
static STANDING: [Cell<Option<(u64, u64, Told)>>; OWNS] = [const { Cell::new(None) }; OWNS];

/// Octrees told: the same on every PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// What was told: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Records about a sector that was another's by then: the same on every PC.
static STALE: AtomicU64 = AtomicU64::new(0);
/// Records that are none. More than 0: out of step.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Steps in which the record did not go: it is tried again.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Sectors that waited,
static WAITED: AtomicU64 = AtomicU64::new(0);
/// the most steps one of them did,
static WAIT_MAX: AtomicU64 = AtomicU64::new(0);
/// and those that went without.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Steps in which another player stood in one of them,
static INSIDE: AtomicU64 = AtomicU64::new(0);
/// and the first one; 0: none.
static INSIDE_FROM: AtomicU64 = AtomicU64::new(0);
/// Told ones of sectors that became everybody's: the same on every PC,
static OPENED: AtomicU64 = AtomicU64::new(0);
/// and which of them were there then. Not the same: a station has an octree here and none there.
static OPENED_SUM: AtomicU64 = AtomicU64::new(0);
/// Told ones there was no room for. Must stay 0.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Steps in which this PC did not say that it has the same as the others, for it lacked one.
static HELD: AtomicU64 = AtomicU64::new(0);
/// Told ones that all threw away, for their sector opened without a proof: the same on every PC.
static ANEWS: AtomicU64 = AtomicU64::new(0);
/// Sectors found equal in which a station had changed while the PCs said so: the same on every PC.
static CHANGED: AtomicU64 = AtomicU64::new(0);
/// Stations' octrees all asked for a moment after their sector opened, and a number made of them: the same on every PC.
static ASKED: AtomicU64 = AtomicU64::new(0);
static ASKED_SUM: AtomicU64 = AtomicU64::new(0);
/// Those all looked at then, for they have one: the same on every PC.
static LOOKED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [
        &SENT,
        &HEARD,
        &UP_TO,
        &TOLD,
        &SUM,
        &STALE,
        &LOST,
        &UNSENT,
        &WAITED,
        &WAIT_MAX,
        &LATE,
        &INSIDE,
        &INSIDE_FROM,
        &OPENED,
        &OPENED_SUM,
        &FULL,
        &HELD,
        &ANEWS,
        &CHANGED,
        &ASKED,
        &ASKED_SUM,
        &LOOKED,
    ];
    all.into_iter()
        .chain(WAITS.iter().flat_map(|(since, last, _)| [since, last]))
        .for_each(|own| own.store(0, Relaxed));
    WAITS.iter().for_each(|(.., is_late)| is_late.store(false, Relaxed));
    STANDING.iter().for_each(|own| own.set(None));
    SETTLING.iter().for_each(|(key, _)| key.store(0, Relaxed));
    IS_SETTLING.store(false, Relaxed);
    ON_THE_WAY.iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0; 4];
    let length = net::environment_variable(EVEN, &mut text);
    IS_EVEN.store(!(length == 1 && text[0] == b'0'), Relaxed);
}

/// The live object is a station.
fn is_station(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(class_id::proposed::STATION as i32)) == Some(true)
}

/// Every PC, between two steps, when a sector begins to fly or opens, and behind each step: which ones fly or are looked at.
pub(super) fn look_who_flies() {
    for (place, own) in ON_THE_WAY.iter().enumerate() {
        own.store(if flies::is_shared(place) { FLIES | RESTS } else { 0 }, Relaxed);
    }
    for own in equal::standing().filter_map(|place| ON_THE_WAY.get(place)) {
        own.fetch_or(RESTS, Relaxed);
    }
}

/// Any thread: 1: this PC alone works out the place the live `object` is in, 3: another one does; 2: it is a station, and all do
/// since a moment ago; else 0. With 1 and 3 `FLIES`: all fly what is there, and `RESTS`: its owner waits with a station.
/// What hangs nowhere yet is this PC's own if its number is. What was made under an owner keeps such a number, on all PCs and
/// for good: in a place of everybody's it says nothing.
fn alone(object: Address) -> i32 {
    if !is_near() || object.is_null() {
        return 0;
    }
    match local::sector_key(object.value()) {
        0 => {
            let runtime = object.offset(component::RUNTIME_ID.offset).read::<u64>();
            (hangs::parent_of(object).is_null() && runtime.is_some_and(routes_resolve::is_own)).into()
        }
        key => {
            let on_the_way = || PLAN.place_of(key).map_or(0, |place| ON_THE_WAY[place].load(Relaxed));
            whose(decides(key), on_the_way, || settles(key) && is_station(object))
        }
    }
}

/// See `alone`: by `who` decides for the sector, what of `FLIES` and `RESTS` it is (`on_the_way`), and whether the object is a
/// station in one that was opened a moment ago (`is_new`).
pub(super) fn whose(who: Decides, on_the_way: impl FnOnce() -> i32, is_new: impl FnOnce() -> bool) -> i32 {
    match who {
        Decides::Here => 1 | on_the_way(),
        Decides::Elsewhere => 3 | on_the_way(),
        Decides::Everyone if is_new() => 2,
        Decides::Everyone => 0,
    }
}

/// Any thread: the same for the object with the runtime ID `runtime`.
fn asked_alone(runtime: u64) -> i32 {
    if !is_near() {
        return 0;
    }
    registry::find(runtime)
        .map_or_else(|| routes_resolve::is_own(runtime).into(), |found| alone(Address::of(found)))
}

/// Write one: its object's key, that of the first object of its model or 0, and the rest.
pub(super) fn write(room: &mut [u8], own: &Told, [key, origin]: [u64; 2]) -> Option<()> {
    let words = [key, origin, own.content, own.portable, u64::from(own.class) << 32 | u64::from(own.flag)];
    let room = room.get_mut(..BYTES)?;
    room.chunks_exact_mut(size_of::<u64>())
        .zip(words)
        .for_each(|(to, word)| to.copy_from_slice(&word.to_le_bytes()));
    Some(())
}

/// Read one, and its object's key; `here` gives the runtime ID an object with this key has on this PC, 0: none.
pub(super) fn read(from: &mut Reader<'_>, here: impl Fn(u64) -> u64) -> Option<(u64, Told)> {
    let [key, origin, content, portable, last] =
        [from.long()?, from.long()?, from.long()?, from.long()?, from.long()?];
    let first = if origin == 0 { 0 } else { here(origin) };
    let is_gone = origin != 0 && first == 0;
    let flag = last as u32 & 1 | u32::from(is_gone) << 1;
    Some((
        key,
        Told { object: here(key), origin: first, content, portable, class: (last >> 32) as u32, flag },
    ))
}

/// The runtime ID of the object with this key that lives on this PC; 0: none. A saved one keeps its number when it is dead.
fn living(key: u64) -> u64 {
    if leave::here(key).is_some() { leave::runtime_of(key) } else { 0 }
}

/// The own one with this request key: the key of its sector, which is this PC's, and of its object, and what to tell of it; None
/// as that: it is not built yet. None: nobody waits for it.
fn about(doors: &Doors, request: u64) -> Option<(u64, u64, Option<Told>)> {
    let object = registry::find(request >> 1).map(Address::of)?;
    let sector = local::sector_key(object.value());
    if decides(sector) != Decides::Here {
        return None;
    }
    let mut told = Told::default();
    let state = (doors.about)(request, &raw mut told);
    let key = if state == 0 { None } else { leave::key_told(request >> 1) }?;
    Some((sector, key, (state == 1).then_some(told)))
}

/// `what` with the request keys of this PC's own ones.
fn with_own<T>(doors: &Doors, what: impl FnOnce(&[u64]) -> T) -> T {
    let mut all = [0; OWNS];
    let count = (doors.own)(all.as_mut_ptr(), OWNS as u32) as usize;
    what(&all[..count.min(OWNS)])
}

/// See `Doors::numbers`.
const NUMBERS: usize = 13;

/// See `Doors::numbers`.
fn given_and_shown(doors: &Doors) -> [u64; NUMBERS] {
    let mut all = [0; NUMBERS];
    (doors.numbers)(all.as_mut_ptr());
    all
}

/// The stations in the sector `sector`, by their runtime IDs, each with both flags: the same list on every PC in the same step.
fn stations(sector: u64) -> impl Iterator<Item = (u64, u32)> {
    let count = leave::here(sector).and_then(|sector| pieces::under(sector, &MET)).unwrap_or(0);
    let is = |own: &u64| registry::find(*own).is_some_and(|found| is_station(Address::of(found)));
    MET[..count].iter().map(Cell::get).filter(is).flat_map(|own| [(own, 0), (own, 1)])
}

/// The stations in the sector `sector`: they stand in front in `MET` then.
fn only_stations(sector: u64) -> &'static [Cell<u64>] {
    let mut used = 0;
    for (station, _) in stations(sector).filter(|&(_, flag)| flag == 0) {
        MET[used].set(station); // never behind the one it was read from
        used += 1;
    }
    &MET[..used]
}

/// Every step `tick`, when its records are done: what this PC has built in its sectors is told, one sector in a record.
pub(super) fn go(tick: u64) {
    let Some(doors) = DOORS.get().filter(|_| is_near()) else { return };
    let nobodys =
        || STANDING.iter().filter_map(Cell::get).map(|(sector, ..)| sector).find(|&key| owner_now(key) == 0);
    while let Some(sector) = nobodys() {
        told_opens(&doors, sector, false); // nobody else plays, or somebody joins: it is everybody's without an opening
    }
    if is_settling() {
        settled(&doors, tick);
    }
    let heard = HEARD.load(Relaxed);
    if heard != 0 && tick > heard + 1 {
        UP_TO.store(given_and_shown(&doors)[0], Relaxed); // the join of that step gave them their numbers
        HEARD.store(0, Relaxed);
    }
    count_inside(tick);
    let sent = SENT.load(Relaxed);
    if !tick.is_multiple_of(EVERY) || travel::is_closed() || sent != 0 && tick < sent + GONE {
        return;
    }
    // A station that has changed since: it is built again now, not only when somebody comes near.
    let mine = STANDING.iter().filter_map(Cell::get).filter(|&(sector, ..)| decides(sector) == Decides::Here);
    for (_, key, told) in mine {
        let own = Told { object: living(key), ..told };
        if (doors.has)(&own, LOOK) == 0 {
            (doors.has)(&own, ASK);
        }
    }
    let mut room = [0; EACH * BYTES];
    let (sector, many) = with_own(&doors, |all| {
        let built = all.iter().filter_map(|&own| about(&doors, own));
        let mut built = built.filter_map(|(sector, key, told)| Some((sector, key, told?))).peekable();
        let first = built.peek().map_or(0, |&(sector, ..)| sector);
        let of_first = built.filter(|&(sector, ..)| sector == first);
        let written = of_first.zip(room.chunks_exact_mut(BYTES)).filter_map(|((_, key, mut told), to)| {
            // Nobody else has the model's first object, or it is gone: all work it out anew, this PC too.
            let origin = if told.origin == 0 { Some(0) } else { leave::key_told(told.origin) };
            if origin.is_none() {
                told.content = 0;
            }
            write(to, &told, [key, origin.unwrap_or(0)])
        });
        (first, written.count())
    });
    if many == 0 {
        return;
    }
    let bytes = &room[..many * BYTES];
    let sent = pieces::post(records::OCTREES, tick, [sector, 0], |to| {
        to.get_mut(..bytes.len())?.copy_from_slice(bytes);
        Some(bytes.len())
    });
    match sent {
        Some(_) => SENT.store(tick, Relaxed),
        None => count(&UNSENT),
    }
}

/// Every PC in the same step: the slot `slot` told what it has built in its sector.
pub(super) fn record(slot: u32, _: u8, numbers: &Numbers) {
    let is_mine = slot == view_points::local_slot_now();
    if is_mine {
        SENT.store(0, Relaxed);
    }
    if owner_now(numbers[pieces::KEY]) != slot {
        count(&STALE); // everybody's by now: who needs it has asked
        return;
    }
    let mut all = [Told::default(); EACH];
    let Some((doors, bytes)) = DOORS.get().zip(pieces::fetch(slot, numbers)) else {
        count(&LOST);
        return;
    };
    let many = bytes.len() / BYTES;
    let mut from = Reader(bytes);
    for to in all.iter_mut().take(many) {
        let Some((key, own)) = read(&mut from, living) else {
            count(&LOST);
            return;
        };
        let words = [own.portable, own.content, u64::from(own.class) << 32 | u64::from(own.flag & 1)];
        words.iter().for_each(|&word| SUM.store(lockstep::mix(SUM.load(Relaxed) ^ word), Relaxed));
        *to = own;
        stands(numbers[pieces::KEY], key, own);
    }
    TOLD.fetch_add(many as u64, Relaxed);
    (doors.tell)(all.as_ptr(), many.min(EACH) as u32);
    if is_mine {
        HEARD.store(gate::tick(), Relaxed);
    }
}

/// `told`, of the object with the key `key`, stands for the sector `sector` until that is everybody's.
fn stands(sector: u64, key: u64, told: Told) {
    let same = |own: &Cell<Option<(u64, u64, Told)>>| {
        own.get().is_some_and(|(.., own)| {
            (own.portable, own.class, own.flag & 1) == (told.portable, told.class, told.flag & 1)
        })
    };
    let free = || STANDING.iter().find(|own| own.get().is_none());
    match STANDING.iter().find(|own| same(own)).or_else(free) {
        Some(own) => own.set(Some((sector, key, told))),
        None => count(&FULL),
    }
}

/// Those told for the sector `sector`, as they are on this PC now.
fn told_for(sector: u64) -> impl Iterator<Item = Told> {
    let all = STANDING.iter().filter_map(Cell::get).filter(move |&(own, ..)| own == sector);
    all.map(|(_, key, told)| Told { object: living(key), ..told })
}

/// Every PC, the owner too, while the sector `sector` stands before it is everybody's: what was told and is not here is built.
/// Its object may have come here only behind the record, or has changed since all had it. How many are missing.
pub(super) fn builds(sector: u64) -> usize {
    let Some(doors) = DOORS.get() else { return 0 };
    told_for(sector).filter(|told| (doors.has)(told, BUILD) == 0).count() // all of them: each is asked for
}

/// `what` with everybody's octrees that are asked for and not there yet: the key of the sector each is in, and its request key.
fn with_awaited<T>(doors: &Doors, what: impl FnOnce(&[(u64, u64)]) -> T) -> T {
    let mut keys = [0; OWNS];
    let count = (doors.waits)(keys.as_mut_ptr(), OWNS as u32) as usize;
    let place = |&own: &u64| {
        registry::find(own >> 1).map(|found| (local::sector_key(Address::of(found).value()), own))
    };
    let mut all = [(0, 0); OWNS];
    let there = keys[..count.min(OWNS)].iter().filter_map(place);
    let count = all.iter_mut().zip(there).map(|(to, own)| *to = own).count();
    what(&all[..count])
}

/// Everybody's octree of something in the sector `sector` is asked for and not there yet.
fn is_awaited(sector: u64) -> bool {
    let Some(doors) = DOORS.get().filter(|_| is_near()) else { return false };
    with_awaited(&doors, |all| all.iter().any(|&(own, _)| own == sector))
}

/// Of `lacked`, each with its sector, those in the sectors `waiting`, sector by sector in that order; how many.
pub(super) fn in_turn(lacked: &[(u64, u64)], waiting: &[u64], to: &mut [u64]) -> usize {
    let own = waiting.iter().flat_map(|sector| lacked.iter().filter(move |(own, _)| own == sector));
    to.iter_mut().zip(own).map(|(to, &(_, key))| *to = key).count()
}

/// Every PC in each step in which a sector stands: X4's thread works out next what those `waiting` lack, by their keys, in this
/// order. What it has done or taken already it passes over. The last ones stay named when none
/// waits any more: behind an opening without a proof all ask for the same once more.
pub(super) fn hurry(waiting: &[u64]) {
    let Some(doors) = DOORS.get().filter(|_| is_near() && !waiting.is_empty()) else { return };
    let mut lacked = [(0, 0); OWNS];
    let told = STANDING.iter().filter_map(Cell::get).filter(|(sector, ..)| waiting.contains(sector));
    let told = told.map(|(sector, key, told)| (sector, living(key) << 1 | u64::from(told.flag & 1)));
    let count = with_awaited(&doors, |all| {
        lacked.iter_mut().zip(told.chain(all.iter().copied())).map(|(to, own)| *to = own).count()
    });
    let mut first = [0; FIRSTS];
    let count = in_turn(&lacked[..count], waiting, &mut first);
    (doors.first)(first.as_ptr(), count as u32);
}

/// This PC has what was told for the sector `sector`, which is to be everybody's, and all have what they asked for there. As
/// long as it has not it says nothing, and `equal` waits for it as for any other PC that says nothing; behind that the sector
/// opens without a proof (`opens`).
pub(super) fn are_same(sector: u64) -> bool {
    let is_same = builds(sector) == 0 && !is_awaited(sector);
    if !is_same {
        count(&HELD);
    }
    is_same
}

/// What is in the octrees this PC has for the sector `sector`, those told and those of all stations there, as one number, never
/// 0: it goes with what it says of the ships there, when `are_same`.
pub(super) fn mark(sector: u64) -> u64 {
    let Some(doors) = DOORS.get().filter(|_| is_near()) else { return 1 };
    let word = |told: &Told, content: u64| {
        lockstep::mix(lockstep::mix(told.portable ^ u64::from(told.flag & 1) << 1) ^ content)
    };
    let told = told_for(sector).map(|told| word(&told, (doors.content)(&told)));
    let of_stations = stations(sector).map(|(station, flag)| {
        let mut own = Told::default();
        let stands = (doors.stands)(station, flag, &raw mut own);
        word(&own, lockstep::mix(own.content ^ u64::from(stands.cast_unsigned())))
    });
    told.chain(of_stations).fold(1, u64::wrapping_add).max(1)
}

/// What all said of it (`mark`; 0: that slot said nothing) is the same.
pub(super) fn said_alike(marks: &[u64]) -> bool {
    let mut said = marks.iter().filter(|&&own| own != 0);
    said.next().is_none_or(|first| said.all(|own| own == first))
}

/// Every PC in the same step, when a sector opens: `said_alike`, and counted.
pub(super) fn are_alike(marks: &[u64]) -> bool {
    let is_alike = said_alike(marks);
    if !is_alike {
        count(&CHANGED);
    }
    is_alike
}

/// Every PC in the same step: the sector `sector` is everybody's from now on. `is_proved`: every PC has said that it has the
/// same (`are_same`). Else one may have an octree and another one not, and who asks first would ask on some PCs alone: so all
/// throw them away. For what the owner told they get a number in this step, for the rest of the stations' a moment later.
pub(super) fn opens(sector: u64, is_proved: bool) {
    let Some(doors) = DOORS.get().filter(|_| is_near()) else { return };
    if !is_proved {
        let is_told =
            |own: &(u64, u32)| told_for(sector).any(|told| (told.object, told.flag & 1) == (own.0, own.1));
        stations(sector).filter(|own| !is_told(own)).for_each(|(station, flag)| (doors.drop)(station, flag));
    }
    told_opens(&doors, sector, is_proved);
    if settle(&SETTLING, sector, gate::tick() + SETTLES) {
        IS_SETTLING.store(true, Relaxed);
    } else {
        count(&FULL);
        ask_all(&doors, sector);
    }
}

/// The sector `sector` settles until the step `until`. False: there is no room for one more.
pub(super) fn settle(all: &[(AtomicU64, AtomicU64)], sector: u64, until: u64) -> bool {
    let is = |key: u64| all.iter().find(|(own, _)| own.load(Relaxed) == key);
    let Some((key, step)) = is(sector).or_else(|| is(0)) else { return false };
    step.store(until, Relaxed);
    key.store(sector, Relaxed);
    true
}

/// Any thread: the sector `sector` was opened a moment ago. X4 asks for a station's octrees when the station comes into the
/// physics: where the owner was near already it does not, and on the other PCs it does. So for now nobody's counts.
pub(super) fn settles(sector: u64) -> bool {
    is_settling() && sector != 0 && SETTLING.iter().any(|(key, _)| key.load(Relaxed) == sector)
}

/// Some sector was opened a moment ago: nobody who joins gets the game as it is now. The same on every PC.
pub(super) fn is_settling() -> bool {
    IS_SETTLING.load(Relaxed)
}

/// Every step `tick`: a sector that has settled is asked for, and one that has an owner again is left alone.
fn settled(doors: &Doors, tick: u64) {
    for (key, until) in &SETTLING {
        let (sector, until) = (key.load(Relaxed), until.load(Relaxed));
        if sector == 0 {
            continue;
        }
        let is_everybodys = decides(sector) == Decides::Everyone;
        if is_everybodys && tick + ANEW == until {
            attention::looks_anew(only_stations(sector));
        }
        if !is_everybodys || tick >= until {
            key.store(0, Relaxed); // first: from here on what is asked for there is everybody's
            if is_everybodys {
                ask_all(doors, sector);
            }
            props::settles(sector);
        }
    }
    IS_SETTLING.store(SETTLING.iter().any(|(key, _)| key.load(Relaxed) != 0), Relaxed);
}

/// Every PC in the same step: all ask for the octrees of the stations in the sector `sector` that somebody is near to and that
/// have none for everybody, and look at the parts of those that have one.
fn ask_all(doors: &Doors, sector: u64) {
    let even = if IS_EVEN.load(Relaxed) { A_NUMBER } else { 0 };
    for (station, flag) in stations(sector) {
        let mut own = Told::default();
        let stands = (doors.stands)(station, flag, &raw mut own);
        let level = registry::find(station).map_or(0, |found| attention::here(Address::of(found)));
        if is_asked(stands, level) {
            count(&ASKED);
            let word = own.portable ^ u64::from(flag) << 1;
            ASKED_SUM.store(lockstep::mix(ASKED_SUM.load(Relaxed) ^ word), Relaxed);
            (doors.ask)(station, flag);
        } else if stands > NONE && (doors.look)(station, flag | even) != 0 {
            count(&LOOKED);
        }
    }
}

/// `stands`: what this PC has of a station's octree (`Doors::stands`), `level`: how near somebody is to it: both are the same
/// on every PC.
pub(super) const fn is_asked(stands: i32, level: i32) -> bool {
    stands == NONE && level >= IN_PHYSICS
}

/// The part of `opens` for those the owner told.
fn told_opens(doors: &Doors, sector: u64, is_proved: bool) {
    for told in told_for(sector) {
        let has = is_proved && told.object != 0 && (doors.has)(&told, LOOK) != 0;
        let word = told.portable ^ u64::from(told.flag & 1) << 1 ^ u64::from(has);
        OPENED_SUM.store(lockstep::mix(OPENED_SUM.load(Relaxed) ^ word), Relaxed);
        count(&OPENED);
        if !is_proved {
            count(&ANEWS);
            (doors.tell)(&told, 1);
        }
    }
    STANDING
        .iter()
        .filter(|own| own.get().is_some_and(|(own, ..)| own == sector))
        .for_each(|own| own.set(None));
}

/// So many `steps` it may wait: `is_hurried`: a player waits for it.
pub(super) const fn is_patient(steps: u64, is_hurried: bool) -> bool {
    steps <= if is_hurried { HURRIED } else { PATIENCE }
}

/// The owner in step `tick`, when somebody else comes near his sector `key` at `place`: all PCs have the octrees he has there,
/// or it has waited long enough. `is_hurried`: a player is in there or waits to come in.
pub(super) fn are_there(place: usize, key: u64, tick: u64, is_hurried: bool) -> bool {
    let Some(doors) = DOORS.get().filter(|_| is_near()) else { return true };
    let Some((since, last, is_late)) = WAITS.get(place) else { return true };
    let is_asked_first = tick > last.swap(tick, Relaxed) + 2 * travel::LOOK_EVERY;
    if is_asked_first {
        since.store(0, Relaxed);
        is_late.store(false, Relaxed);
    }
    if is_late.load(Relaxed) {
        return true; // said once: it goes as soon as its turn comes
    }
    let is_left = |&own: &u64| about(&doors, own).is_some_and(|(sector, ..)| sector == key);
    let is_open = [&SENT, &HEARD].iter().any(|step| step.load(Relaxed) != 0)
        || given_and_shown(&doors)[1] < UP_TO.load(Relaxed)
        || with_own(&doors, |all| all.iter().any(is_left));
    let began = since.load(Relaxed);
    let steps = if began == 0 { 0 } else { tick - began };
    WAIT_MAX.fetch_max(steps, Relaxed);
    if !is_open {
        since.store(0, Relaxed);
        return true;
    }
    if began == 0 {
        since.store(tick, Relaxed);
        count(&WAITED);
    }
    if !is_patient(steps, is_hurried) {
        is_late.store(true, Relaxed);
        count(&LATE);
        return true;
    }
    false
}

/// The owner in each step `tick`: a sector of his waits (`are_there`) and another player stands in it.
fn count_inside(tick: u64) {
    let own = view_points::local_slot_now();
    let mut seats = [(0, 0); PLAYERS_MAX];
    let waits = |key: u64| {
        let place = super::PLAN.place_of(key).and_then(|place| WAITS.get(place));
        place.is_some_and(|(since, last, is_late)| {
            let is_asked = tick <= last.load(Relaxed) + travel::LOOK_EVERY;
            is_asked && since.load(Relaxed) != 0 && !is_late.load(Relaxed)
        })
    };
    if view_points::player_sectors(&mut seats).iter().any(|&(slot, key)| slot != own && waits(key)) {
        count(&INSIDE);
        if INSIDE_FROM.load(Relaxed) == 0 {
            INSIDE_FROM.store(tick, Relaxed);
        }
    }
}

/// The part of the `PERF_NEWER` row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    for (name, counter) in [
        ("sown_ox_told", &TOLD),
        ("sown_ox_sum", &SUM),
        ("sown_ox_stale", &STALE),
        ("sown_ox_lost", &LOST),
        ("sown_ox_unsent", &UNSENT),
        ("sown_ox_waited", &WAITED),
        ("sown_ox_wait_max", &WAIT_MAX),
        ("sown_ox_late", &LATE),
        ("sown_ox_inside", &INSIDE),
        ("sown_ox_inside_from", &INSIDE_FROM),
        ("sown_ox_opened", &OPENED),
        ("sown_ox_opened_sum", &OPENED_SUM),
        ("sown_ox_full", &FULL),
        ("sown_ox_held", &HELD),
        ("sown_ox_anew", &ANEWS),
        ("sown_ox_changed", &CHANGED),
        ("sown_ox_asked", &ASKED),
        ("sown_ox_asked_sum", &ASKED_SUM),
    ] {
        row.u64(name, counter.load(Relaxed));
    }
    let [_, _, stayed, unseen, lacked, ..] =
        DOORS.get().map_or([0; NUMBERS], |doors| given_and_shown(&doors));
    row.u64("sown_ox_stayed", stayed);
    row.u64("sown_ox_unseen", unseen);
    row.u64("sown_ox_lacked", lacked);
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    let [_, _, _, _, _, left, unasked, ..] =
        DOORS.get().map_or([0; NUMBERS], |doors| given_and_shown(&doors));
    row.u64("sown_ox_left", left);
    row.u64("sown_ox_no_record", unasked);
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    let [_, _, _, _, _, _, _, rested, first, oldest, short, ..] =
        DOORS.get().map_or([0; NUMBERS], |doors| given_and_shown(&doors));
    row.u64("sown_ox_rested", rested);
    row.u64("sown_ox_first", first);
    row.u64("sown_ox_oldest", oldest);
    row.u64("sown_ox_short", short);
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    let [.., even, stays] = DOORS.get().map_or([0; NUMBERS], |doors| given_and_shown(&doors));
    row.u64("sown_ox_even", even);
    row.u64("sown_ox_even_idle", stays);
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_ox_looked", LOOKED.load(Relaxed));
}

mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown octree_alone(object: Address) -> i32 = super::alone(object) }
    x4::c_api_function! { [] x4sown octree_asked_alone(runtime: u64) -> i32 = super::asked_alone(runtime) }
    x4::c_api_function! { [] x4sown octrees_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}
