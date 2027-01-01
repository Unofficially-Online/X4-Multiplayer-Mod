//! A DOOR THAT OPENS FOR WHOEVER STANDS AT IT moves no longer when every PC has the bodies posed (`poses`).
//! X4 looks in each step who stands at each such door near a player. It keeps in that player's list whether the door opens, is
//! open, shuts or is shut, and begins the next motion only from the second or the fourth (0x73a0f0). The motion comes behind what
//! the door plays just then, and who waits for its end hears of it at the time that was reckoned at its beginning (0x73a9e0,
//! 0x1169a90, 0x116dc00; READING).
//! While a sector has an owner its people stand elsewhere on each PC, and so does such a door in a ship there. Behind the opening
//! the people stand alike, and X4 decides in the next step that the door is to shut. MEASURED (cur27-0558-mass, kit 0558, both
//! logs): in a small dock of player 1's battleship the door stood open on player 2's PC alone, from 2,247 on. The sector opened
//! by 2,367. In 2,371 the two leaves of that door, which are parts of the ship's body, were the only parts unlike of all bodies
//! posed, still in the very place of the open door, and in 2,395 they were alike. cur27-0555f-check and -peek had the same two.
//! No game was seen to part by it, but whoever flies in there meanwhile strikes them on one PC alone.
//! So in the first step in which bodies are posed behind an opening (`Do::Looks`) such a motion that has begun is over: the door
//! is where the motion ends, goes on to what comes behind it, and who waited hears of it, as X4 does it at the end. Then X4 looks
//! who stands there (its own function, for the list of each player).
//! WHAT THAT LOOK BEGINS IS OVER, TOO, in each of the next `AFTER` steps (`Do::Puts`). For X4 only sends an event there (0x73a9e0
//! gives 0x99a3f0 a 0 as its fourth word), the motion begins when that has its turn, in the next step (0x1169dd0, 0x116a1f0),
//! and one that is to come behind that motion a step later still (READING, found by share-audit). It is the same number of steps
//! on every PC, whoever waits there: else a door that a player has just opened would slide on one PC and jump on the other. All
//! this is done to every such door of the things in question, on every PC, so one that opens for the same person everywhere just
//! then jumps, too. Whatever has such a door in or on it has its bodies posed in each of these steps, and they are in the numbers
//! of `poses` in the last one alone: before that a part stands elsewhere on one PC, rightly.
//! FROM THEN ON THE DOORS SLIDE. The people stand alike and so do the doors, so X4 begins each motion in the same step on every PC.
//! What a standing door plays is put into the row of `loops` in these steps, for a motion waits for its end (`loops::stills`).
//! Until kit 0566 such motions were over at once in each of these steps, up to eight behind an opening, before a player's eyes.
//! MEASURED in X4's component files: such a door moves 0.27 to 2 seconds, most of them 0.5 to 1, and what a standing one plays
//! has one picture at most. AS BEFORE, over in each of these steps, are those of a thing whose people are not everybody's: its
//! sector has an owner, or somebody aboard goes on by one PC's word.
//! In the last of the steps the doors of a ship are to stand: whoever makes a floor plan waits for that (below). If one still
//! slides, the ship is posed once more 25 steps later (`Do::Waits`), and once it was put off like that for `poses::PATIENCE` steps
//! its doors are at the end of their motions at once.
//! `sown_dw_looked`: things X4 looked at so, but those that are in no number (below); `_slides`: things with a door that slid on
//! in one of these steps; `_later`: how often a ship was put off: the same on every PC. Each PC's own: `sown_dw_put`, motions
//! that were over in the steps behind X4's look,
//! above 0 on one PC alone says that this was needed; `sown_dw_snaps`, motions that were over at once in a ship or station with a
//! player in it: so often a door may still have jumped before somebody's eyes.
//! X4 tells the end of a motion only to the list of the player it holds as its own (READING, share-roads). In another player's
//! list a door that began to open or to shut would do so for good, and X4 would begin no motion of it there again. So a door
//! nobody waits for any more has arrived, in every list, with what X4 writes there at such an end.
//! `sown_dw_seen`: such doors, each time they were looked at, and `sown_dw_sum`, a number of which they are and whether
//! each is open or opens: both the same on every PC, and so is `sown_dw_state`, a number of what each does in the last of these
//! steps, behind all this. Two kinds of doors are in none of them, for who stands at them is each PC's own by design: those in a
//! sector that still has an owner (bodies are posed there, too, while it flies), and those with somebody in the same ship or
//! station who is under way by one PC's word (`underway::is_by`). `sown_dw_aside`: how many those were, each PC's own, for so is
//! who has them in a list. MEASURED (canopy444-0592, both logs): in 2,725 PC 2 alone had the doors of 26 bays of a shipyard in
//! a player's list, all shut, in a sector with an owner. Up to kit 0592 `_seen` and `_looked` counted these, too.
//! MEASURED (doors140-0562, kit 0562, both logs): with them both numbers were unlike from 2,240 on. A bay's door was open on PC 2
//! alone in 2,233 to 2,259, before the sector opened in 2,419, and two doors of a room did something else on each PC in 2,420 to
//! 2,447, for one of the crew walked there on PC 1 alone. All 462 looks behind that were alike. Until kit 0564 the doors of a bay
//! were in the numbers all the same, though the crew walk there, too.
//! WHO WANTS THESE DOORS ALIKE behind the last of them, as a floor plan does that is made with a door in it, has the ship posed
//! then (`poses::begins`) and waits for that (`poses::waits`). MEASURED (rooms63-cross, kit 0563, share-join): player 1's
//! battleship had jumped, and PC 2 read the plan of its small dock in the fifth step behind that and PC 1 in the second. The two
//! plans were unlike, READING: a door was on its way. From 9,086 on somebody walked there otherwise, and the game parted.
//! `sown_dw_over`: motions that were over here, and `sown_dw_arrived`: doors that had arrived and did not
//! know it; each PC's own; unlike says that this was needed. `sown_dw_left` must stay 0: a list was longer than anybody expects,
//! or somebody could not be sent away. `sown_dw_paths` is to be 0: motions that were over here of a door that shuts a way: at an
//! end X4 has the paths there made anew, and here nobody does (or X4's mark of such doors was not found). `sown_dw_wishes` is to
//! be 0, too: doors that arrived here with something to do behind that and that X4's look at who stands there leaves out, as the
//! transporter has it (0x73b390, READING, share-roads): nobody would wish that of them again.
//! WHO WAITS FOR A MOTION THAT NOBODY BEGINS waits for good. X4 sends the event that begins one and puts whoever waits for it into
//! a list of what moves the part, and he leaves that only when the part comes into the state he waits for (0x73a9e0, 0x1169a90).
//! Where it stands so already, or can not come there from where it stands, nothing begins (0x1169cc0, 0x1169dd0; READING). Only
//! those who wait for a motion under way were sent off here. MEASURED (open-0568-far, row194-0567-pieces, hollow207-0568-pieces,
//! both logs): behind the let-go of the crew of player 1's battleship that ship was put off six times on his PC alone, though in
//! the last game's lines every door stood shut and nothing moved. So it was posed in six more steps there, and `sown_po_shapes`,
//! `sown_pb_places` and `sown_ie_sum` were unlike to the end. That such a one waited there is INFERENCE: `sown_dw_strays` says so.
//! And X4's next motion of that door would tell him of its end, too: one too many, so it would stand open too soon on that PC.
//! So whoever waits at a part that goes on to nothing, while no event that begins a motion is on its way to the thing, is thrown
//! away, as X4 does it, in every step that sees to the doors. `sown_dw_strays`, in `PERF_SINCE`: how many, each PC's own, above 0
//! says that this was needed; `sown_dw_stray`: the key of the last thing, and two digits of which of its parts.
//! A DOOR IN A THING ITS PLAYER IS NOT IN IS IN NO NUMBER EITHER (row 577). X4 has two ways into a player's list: a room or a module of
//! what that player is in, and a room with a locked door, in the moment somebody comes near it (0x76e6a0, 0x73b8e0), which then
//! stays as long as its thing is near (0x739a80; READING). The second hangs on when each PC had somebody near there. MEASURED
//! (yardmaimed-0595w14-2, both logs): two corridors of a destroyer, five doors, all shut, were in a list on player 2's PC in all 30
//! looks from 4,173 to 4,988, and never on player 1's. The sector had opened meanwhile, `_seen` was 10 and 20 from 5,000 on, and the
//! destroyer was posed in three steps more on one PC, so `sown_np_sum` and `sown_ie_sum` were unlike as well. Now such a door counts
//! in `_aside`, and the thing it is in counts in the numbers of its bodies in the step all PCs pose it in (`is_only_beside`).
//! Nothing else is done to it than before. In the log of a test a line `D`, the key and `.1` for each thing that is posed and has
//! rooms with a locked door: for each room two digits of how near X4 has somebody to what it is in, and two to the room itself.
//! In the log of a test a line `D` for each thing with such a door: what moves its parts, with two digits of when that began and
//! two of what it does now and next; and from 1000 on the doors in the lists, with what each does.
//! Not covered: a door that opens on every PC and is just on its way in the first step: it jumps to its end, once.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::activation_state_listener::proposed::function::ON_STATE;
use x4::data::class_id;
use x4::data::player::proposed::function::UPDATE_TRIGGERS;
use x4::data::sequence_control_unit::{global::VTABLE as UNIT_CLASS, slot::NEXT_STATE};
use x4::guard::{Filter, catch};
use x4::{Address, Cell, Row, image, lockstep};

use super::attention::{self, are_together, chain, here, parent_of, runtime_of};
use super::events::count;
use super::fences::{self, BEGINS, END, FIRST, NEXT, NOW, OVER, UNIT};
use super::poses::{self, Waiting};
use super::{Decides, asks, books, decides, leave, local, loops, pilot, underway};
use crate::players::on_foot::pilot_foot_doors::door_locks;

/// A unit goes on to what comes next: the unit, not 0: whatever it does now, not 0: from its beginning and from now on. 0: nothing
/// comes next.
type GoesOnFn = extern "C" fn(Address, u8, u8) -> u8;

/// X4's look at who stands at the doors in the list of one player.
type LooksFn = extern "C" fn(Address);

/// Where a thing has what moves its parts: from here to there, one behind the other.
const MOVERS: usize = 0x208;
/// Bytes of one,
const MOVER: usize = 0x90;
/// and a byte of it whose lowest bit says that it is made.
const IS_MADE: usize = 0x88;
/// Who waits: for which part, as the thing's kind has it.
const PART: usize = 0x20;
/// Such a part: the number of what moves it (u16),
const PART_MOVER: usize = 0xe2;
/// and a word of which one bit says that something does.
const PART_WORD: usize = 0xe8;
const HAS_MOVER: u32 = 1 << 9;
/// Where it is in X4's files,
pub(super) const PART_PLACE: usize = 0x170;
/// and the marks of that: a list in order, in place if there is room for no more than four,
const MARKS: usize = 0x100;
/// for how many there is room,
const MARKS_ROOM: usize = 0x10;
/// and how many there are.
const MARKS_COUNT: usize = 0x18;
/// X4's instruction, at the end of such a motion, that reads its number of the mark of what shuts a way (0x395cd48): our tables of
/// the other builds do not have that place.
const READS_MARK: u32 = 0x116_dd2f;
/// Its first bytes: eax is what stands so many bytes behind the instruction;
const READS: [u8; 2] = [0x8b, 0x05];
/// and its length.
const READS_SIZE: usize = 6;
/// In a player's list: what this door does. 1: it opens, 2: it is open, 3: it shuts, 4: it is shut.
const DOES: usize = 0x10;
/// What it is to do behind that, 0: nothing;
const THEN: usize = 0x14;
/// how many of its parts still move;
const MOVES: usize = 0x18;
/// whether X4 leaves it out when it looks who stands there, a byte;
const LEFT_OUT: usize = 0x1c;
/// and two times, `NEVER` when it stands.
const TIMES: [usize; 2] = [0x58, 0x60];
const NEVER: f64 = -1.0;
/// See `DOES`.
const OPENS: u32 = 1;
/// See `DOES`.
const SHUTS: u32 = 3;
/// So many steps behind X4's look what it began is over at once: a sector's bodies are posed until then in any case.
const AFTER: u64 = poses::TURNS - 1;
/// Things that have a door in or on them X4 looked at a moment ago, at most.
const AROUND_MOST: usize = 1 << 9;
/// Things with such doors that one step looks at, at most,
const THINGS: usize = 1 << 12;
/// those who wait at one thing,
const WAITERS: u64 = 256;
/// and parts of one thing in a line of the log.
const IN_LINE: usize = 16;
/// What the number is made of, "X4LDOORW".
const DOMAIN: u64 = 0x5834_4c44_4f4f_5257;
/// The line's letter,
const LETTER: u8 = b'D';
/// and what stands above a door's number in it.
const DOOR: u64 = 0x1000;

/// What stands behind the key and a dot in the line for rooms with a locked door,
const LOCKED_LINE: u8 = 1;
/// and where a room has how many such groups of doors it has (0x76e6a0).
const LOCKED: usize = 0x2f8;
/// X4's class of rooms.
const ROOM: i32 = 0x54;

/// The things of this step.
static ALL: [Cell<Address>; THINGS] = [const { Cell::new(Address::NULL) }; THINGS];
/// What has a door in or on it that X4 looked at a moment ago.
static AROUND: Around = Around::new();
/// The same of doors no player is at whose list has them: one PC alone may have those.
static BESIDE: Around = Around::new();
/// Doors that were looked at,
static SEEN: AtomicU64 = AtomicU64::new(0);
/// which, and whether they stood open,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and what they do at last.
static STATE: AtomicU64 = AtomicU64::new(0);
/// Doors that had arrived and did not know it here.
static ARRIVED: AtomicU64 = AtomicU64::new(0);
/// Those of them that had something to do yet and nobody to wish it again.
static WISHES: AtomicU64 = AtomicU64::new(0);
/// Motions that were over here, of doors that shut a way.
static PATHS: AtomicU64 = AtomicU64::new(0);
/// Motions that were over here.
static OVER_HERE: AtomicU64 = AtomicU64::new(0);
/// Doors that are in no number, each time they were looked at: this PC's own.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// See the head.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Things X4 looked at anew whose doors are in the numbers,
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// and motions that were over in the steps behind that.
static PUT: AtomicU64 = AtomicU64::new(0);
/// Things with a door that slid on.
static SLIDES: AtomicU64 = AtomicU64::new(0);
/// How often a ship was put off for that.
static LATER: AtomicU64 = AtomicU64::new(0);
/// Motions that were over at once with a player in the same ship or station.
static SNAPS: AtomicU64 = AtomicU64::new(0);
/// Those who waited for a motion nobody begins,
static STRAYS: AtomicU64 = AtomicU64::new(0);
/// and where the last one did.
static STRAY: AtomicU64 = AtomicU64::new(0);

/// Which of the steps in which bodies are posed it is for a thing. The same on every PC.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Turn {
    /// The first, with more to come;
    pub(super) is_first: bool,
    /// the last body has its turn;
    pub(super) is_last: bool,
    /// and none has one in a step to come.
    pub(super) is_over: bool,
}

/// What is done to the doors of a thing in such a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Do {
    /// Their motions are over, and X4 looks who stands there.
    Looks,
    /// What that began is over.
    Puts,
    /// Their motions are over.
    Ends,
    /// X4 moves them.
    Slides,
    /// The same, and the ship they are in is posed once more if one of them does not stand yet.
    Waits,
}

/// See the head: X4 looked at them a moment ago (`is_after`), who stands at the doors is the same on every PC (`is_alike`), and they
/// are in a ship (`is_in_ship`).
pub(super) const fn what(turn: Turn, is_after: bool, is_alike: bool, is_in_ship: bool) -> Do {
    match turn {
        Turn { is_first: true, .. } => Do::Looks,
        _ if is_after => Do::Puts,
        _ if !is_alike => Do::Ends,
        Turn { is_over: true, .. } if is_in_ship => Do::Waits,
        _ => Do::Slides,
    }
}

/// A door that does `does` is open or opens.
pub(super) fn is_open(does: u32) -> bool {
    matches!(does, 1 | 2)
}

/// What a door does that has come to where it went.
pub(super) fn arrived(does: u32) -> u32 {
    if matches!(does, OPENS | SHUTS) { does + 1 } else { does }
}

/// `door` in a player's list does `does` from now on, and nothing behind it.
pub(super) fn arrives(door: Address, does: u32) {
    [(DOES, does), (THEN, 0), (MOVES, 0)].map(|(at, word)| door.offset(at).store_plain::<u32>(word));
    TIMES.map(|at| door.offset(at).store_plain::<f64>(NEVER));
}

/// `door` in a player's list is to do something behind its motion, and X4 does not look at who stands there.
pub(super) fn has_wish(door: Address) -> bool {
    door.offset(THEN).load_plain::<u32>() != 0 && door.offset(LEFT_OUT).load_plain::<u8>() != 0
}

/// Whether `waiter` waits for the end of such a motion: what its class does then is X4's function at `ends`.
pub(super) fn waits(waiter: Address, ends: Address) -> bool {
    waiter.load_plain::<Address>().offset(OVER.offset()).load_plain::<Address>() == ends
}

/// The `at`th of what moves the parts of `thing`, and its unit, one of the class at `class`. None: there is no such one.
pub(super) fn mover(thing: Address, at: usize, class: Address) -> Option<[Address; 2]> {
    let all = Some(thing.offset(MOVERS).load_plain::<Address>()).filter(|all| !all.is_null())?;
    let [first, end] = [0, size_of::<usize>()].map(|word| all.offset(word).load_plain::<usize>());
    if at >= end.saturating_sub(first) / MOVER {
        return None;
    }
    let its = Address::new(first + at * MOVER);
    if its.offset(IS_MADE).load_plain::<u8>() & 1 == 0 {
        return None;
    }
    let unit = its.offset(UNIT).load_plain::<Address>();
    (!unit.is_null() && unit.load_plain::<Address>() == class).then_some([its, unit])
}

/// Which of what moves the parts of its thing `waiter` waits for; None: nothing moves that part.
pub(super) fn waited_for(waiter: Address) -> Option<usize> {
    Some(waiter.offset(PART).load_plain::<Address>()).filter(|part| !part.is_null()).and_then(moved_by)
}

/// Which of what moves the parts of its thing moves the `part`; None: nothing does.
pub(super) fn moved_by(part: Address) -> Option<usize> {
    let has_one = part.offset(PART_WORD).load_plain::<u32>() & HAS_MOVER != 0;
    has_one.then(|| part.offset(PART_MOVER).load_plain::<u16>().into())
}

/// Somebody waits for a motion of `unit` that has not begun yet, and what he does at its end is X4's function at `ends`.
pub(super) fn is_awaited(unit: Address, ends: Address) -> bool {
    let [first, end] = [FIRST, END].map(|at| unit.offset(at).load_plain::<usize>());
    let all = (first..end).step_by(size_of::<usize>()).take(WAITERS as usize);
    all.map(|at| Address::new(at).load_plain::<Address>()).any(|own| !own.is_null() && waits(own, ends))
}

/// The number that X4's instruction at `code` reads; None: it is another one.
pub(super) fn mark_at(code: Address) -> Option<u32> {
    let its = code.read::<[u8; READS_SIZE]>().filter(|its| its.starts_with(&READS))?;
    let far = i32::from_le_bytes([its[2], its[3], its[4], its[5]]);
    Address::new((code.value() + READS_SIZE).wrapping_add_signed(far as isize)).read::<u32>()
}

/// Whether the part `waiter` waits for has the mark `mark` in X4's files. None: it is not known.
pub(super) fn has_mark(waiter: Address, mark: u32) -> Option<bool> {
    let known = |at: Address| Some(at.load_plain::<Address>()).filter(|own| !own.is_null());
    let marks = known(known(waiter.offset(PART))?.offset(PART_PLACE))?.offset(MARKS);
    let count = marks.offset(MARKS_COUNT).load_plain::<usize>();
    let first =
        if marks.offset(MARKS_ROOM).load_plain::<u64>() == fences::IN_PLACE { marks } else { known(marks)? };
    let mut all = (0..count.min(WAITERS as usize)).map(|at| first.offset(at * size_of::<u32>()));
    Some(all.any(|at| at.load_plain::<u32>() == mark))
}

/// The motions of `thing` that such a door has begun are over at `now`. How many.
fn settle(thing: Address, now: f64) -> u64 {
    let ends = image::address(ON_STATE.rva);
    let mut gone = 0;
    while let Some(waiter) = fences::hearers(thing).find(|&own| waits(own, ends)) {
        if gone == WAITERS || !fences::is_deaf(thing, waiter) {
            LEFT.fetch_add(1, Relaxed);
            break;
        }
        let mark = image::mapped(READS_MARK).then(|| mark_at(image::address(READS_MARK))).flatten();
        let shuts_a_way = mark.and_then(|mark| has_mark(waiter, mark)) != Some(false);
        PATHS.fetch_add(shuts_a_way.into(), Relaxed);
        let its = waited_for(waiter).and_then(|at| mover(thing, at, image::address(UNIT_CLASS.rva)));
        // Which door still moves is this PC's own: what X4 makes for it has numbers of this PC's own.
        local::by_some(|| {
            if let Some([its, unit]) = its {
                fences::is_over(its, now);
                books::of_class::<GoesOnFn>(unit, NEXT_STATE)(unit, 1, 1);
            }
            fences::ends(waiter);
        });
        gone += 1;
    }
    if gone != 0 {
        fences::hears_no_end(thing);
    }
    gone
}

/// Who waits at a part of `thing` for a motion that nobody begins goes: see the head.
fn strays(thing: Address) {
    if books::due(thing, fences::MOVES).is_some() {
        return;
    }
    let (ends, class) = (image::address(ON_STATE.rva), image::address(UNIT_CLASS.rva));
    for at in 0..WAITERS as usize {
        let Some([_, unit]) = mover(thing, at, class).filter(|its| goes_nowhere(its[1])) else { continue };
        let gone = fences::some_go(unit, |own| waits(own, ends), fences::goes);
        if gone != 0 {
            STRAYS.fetch_add(gone, Relaxed);
            let key = leave::key_by_all(runtime_of(thing)).unwrap_or(0);
            STRAY.store(key << 8 | at as u64, Relaxed);
        }
    }
}

/// What `unit` moves goes on to no other state by itself.
pub(super) fn goes_nowhere(unit: Address) -> bool {
    unit.offset(NEXT).load_plain::<Address>().is_null()
}

/// Two digits of when what moves a part (`its`) began, and two of what its unit does now and next.
pub(super) fn word([its, unit]: [Address; 2]) -> u16 {
    let began = lockstep::mix(its.offset(BEGINS).load_plain::<u64>());
    let does = [NOW, NEXT].into_iter().fold(DOMAIN, |all, at| {
        let state = unit.offset(at).load_plain::<Address>();
        lockstep::mix(all ^ if state.is_null() { 0 } else { state.load_plain::<u64>() })
    });
    ((began & 0xff) << 8 | does & 0xff) as u16
}

/// Nobody waits any more for a door of `thing`, neither for a motion that goes on nor for one to begin.
fn is_quiet(thing: Address) -> bool {
    let (ends, class) = (image::address(ON_STATE.rva), image::address(UNIT_CLASS.rva));
    let awaited = |at: usize| mover(thing, at, class).is_some_and(|[_, unit]| is_awaited(unit, ends));
    !fences::hearers(thing).any(|own| waits(own, ends)) && !(0..WAITERS as usize).any(awaited)
}

/// `visit` is given each door in the lists of `players`: whose, its thing, and the door.
fn each_door(players: impl Iterator<Item = Address>, mut visit: impl FnMut(Address, Address, Address)) {
    for player in players {
        let all = catch(Filter::AccessViolation, || {
            door_locks::walk(player, |thing, door| visit(player, thing, door))
        });
        LEFT.fetch_add(u64::from(!matches!(all, Ok(Some(_)))), Relaxed);
    }
}

/// Who stands at the doors of `thing` is the same on every PC: its sector is everybody's, and nobody is under way in that ship or
/// station by one PC's word.
fn is_everybodys(thing: Address) -> bool {
    decides(local::sector_key(thing.value())) == Decides::Everyone && !underway::is_by(thing)
}

/// X4 has the doors of `thing` in the list of `player` for what that player is in, and not only for a locked one: it takes the first
/// object around them, and all in that.
fn is_by_place(player: Address, thing: Address) -> bool {
    let is_object =
        |own: &Address| own.component().and_then(|at| at.is_class(class_id::proposed::OBJECT as i32));
    let its = parent_of(player).and_then(|room| chain(room).find(|own| is_object(own) == Some(true)));
    its.is_some_and(|its| chain(thing).any(|own| own == its))
}

/// `thing` is in a place of everybody's, and none of `players` is in what it belongs to: see the head.
fn is_beside(thing: Address, mut players: impl Iterator<Item = Address>) -> bool {
    is_everybodys(thing) && !players.any(|own| is_by_place(own, thing))
}

/// The motions of `thing` are over at `now` (`settle`), and are counted in `of`, too.
fn ends(thing: Address, now: f64, of: &AtomicU64, mut players: impl Iterator<Item = Address>) {
    let gone = settle(thing, now);
    strays(thing);
    of.fetch_add(gone, Relaxed);
    if gone != 0 && players.any(|own| are_together(own, thing)) {
        SNAPS.fetch_add(gone, Relaxed);
    }
}

/// X4 looks who stands at the doors in the lists of `players`, as in each step, and begins what is to begin.
fn looks(players: impl Iterator<Item = Address>) {
    let has_list = |player: &Address| !player.offset(door_locks::MEMORY).load_plain::<Address>().is_null();
    // Which door begins to move is this PC's own: see `settle`.
    local::by_some(|| {
        players.filter(has_list).for_each(|player| UPDATE_TRIGGERS.as_c_fn::<LooksFn>()(player))
    });
}

/// What has a door in or on it that X4 looked at a moment ago: its runtime ID and the last step in which motions there are over at
/// once, how many of those there are, and which step it is.
pub(super) struct Around([Cell<Waiting>; AROUND_MOST], AtomicUsize, AtomicU64);

impl Around {
    /// Nothing yet.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0)) }; AROUND_MOST], AtomicUsize::new(0), AtomicU64::new(0))
    }

    /// There is something.
    fn is_any(&self) -> bool {
        self.1.load(Relaxed) != 0
    }

    /// The step `tick` begins here: whether there is still something to be seen to in it.
    pub(super) fn goes_on(&self, tick: u64) -> bool {
        self.2.store(tick, Relaxed);
        let mut left = 0;
        for at in 0..self.1.load(Relaxed) {
            let own = self.0[at].get();
            if own.1 >= tick {
                self.0[left].set(own);
                left += 1;
            }
        }
        self.1.store(left, Relaxed);
        left != 0
    }

    /// X4 looked in this step at doors that these `things` have in or on them.
    pub(super) fn sees_to(&self, things: impl Iterator<Item = u64>) {
        let last = self.2.load(Relaxed) + AFTER;
        things.for_each(|own| poses::add(&self.0, &self.1, (own, last)));
    }

    /// What has this runtime ID is among them.
    pub(super) fn has(&self, runtime: u64) -> bool {
        poses::is_among(&self.0, &self.1, runtime)
    }

    /// The same, and another step comes in which motions there are over at once.
    pub(super) fn has_later(&self, runtime: u64) -> bool {
        let tick = self.2.load(Relaxed);
        self.0[..self.1.load(Relaxed)].iter().any(|own| own.get().0 == runtime && own.get().1 > tick)
    }
}

/// The step `tick` begins here: whether what X4 looked at a moment ago is still to be seen to in it.
pub(super) fn goes_on(tick: u64) -> bool {
    let [around, beside] = [&AROUND, &BESIDE].map(|own| own.goes_on(tick));
    around || beside
}

/// The live `own` has such a door in or on it: its bodies are posed in this step.
pub(super) fn has_after(own: Address) -> bool {
    [&AROUND, &BESIDE].into_iter().any(|all| all.is_any() && all.has(runtime_of(own)))
}

/// Of what `has_after` says yes to: only doors are meant that one PC alone may have in a list, so another PC may not pose it.
pub(super) fn is_only_beside(own: Address) -> bool {
    BESIDE.is_any() && is_of_one(&AROUND, &BESIDE, runtime_of(own))
}

/// What has this runtime ID is among those `beside`, and not among those `around`.
pub(super) fn is_of_one(around: &Around, beside: &Around, runtime: u64) -> bool {
    beside.has(runtime) && !around.has(runtime)
}

/// The same, and another step comes in which motions there are over at once: until then its parts may stand elsewhere on each PC.
pub(super) fn is_settling(own: Address) -> bool {
    AROUND.is_any() && AROUND.has_later(runtime_of(own))
}

/// Every PC, in the same step: the doors near one of `players`, of those in a thing `there`: None, it is not in question; which
/// step it is for it. See the head. `later`: the live ship is posed once more, false: it was put off for long enough.
pub(super) fn rest<P: Iterator<Item = Address>>(
    players: impl Fn() -> P,
    there: impl Fn(Address) -> Option<Turn>,
    later: impl Fn(Address) -> bool,
) {
    let used = AtomicUsize::new(0);
    let note = |player: Address, thing: Address, door: Address| {
        let is_there = there(thing).is_some();
        if !is_there && !has_after(thing) {
            return;
        }
        let key = leave::key_by_all(runtime_of(thing)).unwrap_or(0);
        let is_open = is_open(door.offset(DOES).load_plain::<u32>());
        if is_there && is_everybodys(thing) && is_by_place(player, thing) {
            count(&SEEN);
            SUM.fetch_add(lockstep::mix(lockstep::mix(DOMAIN ^ key) ^ u64::from(is_open)), Relaxed);
        } else if is_there {
            count(&ASIDE);
        }
        let at = used.load(Relaxed);
        if at != 0 && ALL[at - 1].get() == thing {
            return;
        }
        match ALL.get(at) {
            Some(to) => {
                to.set(thing);
                used.store(at + 1, Relaxed);
            }
            None => _ = LEFT.fetch_add(1, Relaxed),
        }
    };
    each_door(players(), note);
    let now = fences::now();
    let all = &ALL[..used.load(Relaxed)];
    let quiet = Cell::new((Address::NULL, false));
    let arrive = |is_done: bool| {
        quiet.set((Address::NULL, false));
        each_door(players(), |player, thing, door| {
            let turn = there(thing);
            if turn.is_none() && !has_after(thing) {
                return;
            }
            if quiet.get().0 != thing {
                quiet.set((thing, is_quiet(thing)));
            }
            let does = door.offset(DOES).load_plain::<u32>();
            let to = if quiet.get().1 { arrived(does) } else { does };
            if to != does {
                WISHES.fetch_add(has_wish(door).into(), Relaxed);
                arrives(door, to);
                count(&ARRIVED);
            }
            let counts = || is_everybodys(thing) && is_by_place(player, thing);
            if is_done && turn.is_some_and(|turn| turn.is_last) && counts() {
                let key = leave::key_by_all(runtime_of(thing)).unwrap_or(0);
                STATE.fetch_add(lockstep::mix(lockstep::mix(!DOMAIN ^ key) ^ u64::from(to)), Relaxed);
            }
        });
    };
    let ship_of = |thing: Address| chain(thing).filter(|&own| pilot::is_ship(own)).last();
    let its = |thing: Address| {
        let (turn, is_after) = (there(thing), has_after(thing));
        let is_asked = turn.is_some() || is_after;
        let what = |turn| what(turn, is_after, is_everybodys(thing), ship_of(thing).is_some());
        is_asked.then(|| what(turn.unwrap_or_default()))
    };
    for thing in all.iter().map(Cell::get) {
        let own = its(thing);
        if matches!(own, Some(Do::Slides | Do::Waits)) {
            strays(thing);
        }
        match own {
            Some(Do::Looks | Do::Ends) => ends(thing, now, &OVER_HERE, players()),
            Some(Do::Puts) => {
                ends(thing, now, &PUT, players());
                loops::stills(thing);
            }
            _ if is_quiet(thing) => {}
            Some(Do::Waits) if !ship_of(thing).is_some_and(&later) => {
                ends(thing, now, &OVER_HERE, players());
            }
            Some(own) if !is_beside(thing, players()) => {
                count(&SLIDES);
                LATER.fetch_add((own == Do::Waits).into(), Relaxed);
            }
            _ => {}
        }
    }
    let firsts = || all.iter().map(Cell::get).filter(|&thing| its(thing) == Some(Do::Looks));
    if firsts().next().is_some() {
        arrive(false); // X4 looks only at a door that has arrived
        looks(players());
        for thing in firsts() {
            let is_beside = is_beside(thing, players());
            LOOKED.fetch_add((!is_beside && is_everybodys(thing)).into(), Relaxed);
            let all = if is_beside { &BESIDE } else { &AROUND };
            all.sees_to(chain(thing).take_while(|&own| !attention::is_space(own)).map(runtime_of));
        }
    }
    arrive(true);
    if asks::wanted() {
        all.iter().map(Cell::get).for_each(|thing| name(thing, players()));
    }
}

/// The line of `thing` in the log of a test.
fn name(thing: Address, players: impl Iterator<Item = Address>) {
    let class = image::address(UNIT_CLASS.rva);
    asks::of_things(LETTER, leave::key_by_all(runtime_of(thing)).unwrap_or(0), |write| {
        let all = (0..IN_LINE).filter_map(|at| mover(thing, at, class).map(|its| (at as u64, word(its))));
        all.for_each(|(at, word)| write(at, word.into()));
        let mut number = DOOR;
        each_door(players, |_, own, door| {
            if own == thing && number < DOOR + IN_LINE as u64 {
                write(number, door.offset(DOES).load_plain::<u32>().into());
                number += 1;
            }
        });
    });
}

/// The lines of a test's log for the rooms with a locked door among `all`, what is in `thing`: how near X4 has somebody to the object
/// each is in, and to the room itself. See the head.
pub(super) fn name_locked(thing: Address, all: impl Iterator<Item = Address>) {
    let is = |own: Address, class: i32| own.component().and_then(|at| at.is_class(class)) == Some(true);
    let mut all = all.filter(|&own| is(own, ROOM) && own.offset(LOCKED).load_plain::<u64>() != 0).peekable();
    if all.peek().is_none() {
        return;
    }
    asks::of_part(LETTER, leave::key_by_all(runtime_of(thing)).unwrap_or(0), LOCKED_LINE, |write| {
        for room in all.take(IN_LINE) {
            let its = chain(room).find(|&own| is(own, class_id::proposed::OBJECT as i32)).map_or(0, here);
            write(leave::key_by_all(runtime_of(room)).unwrap_or(0), levels(its, here(room)));
        }
    });
}

/// Two digits for each of the two.
pub(super) fn levels(its: i32, room: i32) -> u64 {
    let [its, room] = [its, room].map(|own| own.clamp(0, 0xff) as u64);
    its << 8 | room
}

/// Another session begins.
pub(super) fn forget() {
    let all = [&SEEN, &SUM, &STATE, &ARRIVED, &WISHES, &PATHS, &OVER_HERE, &LEFT, &ASIDE];
    let more = [&LOOKED, &PUT, &SLIDES, &LATER, &SNAPS, &STRAYS, &STRAY];
    all.into_iter().chain(more).for_each(|own| own.store(0, Relaxed));
    [&AROUND, &BESIDE].into_iter().for_each(|own| own.1.store(0, Relaxed));
}

/// The part of the row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_dw_seen", SEEN.load(Relaxed)).hex_u64("sown_dw_sum", SUM.load(Relaxed));
    row.u64("sown_dw_over", OVER_HERE.load(Relaxed)).u64("sown_dw_left", LEFT.load(Relaxed));
    row.hex_u64("sown_dw_state", STATE.load(Relaxed)).u64("sown_dw_arrived", ARRIVED.load(Relaxed));
    row.u64("sown_dw_paths", PATHS.load(Relaxed)).u64("sown_dw_wishes", WISHES.load(Relaxed));
    row.u64("sown_dw_aside", ASIDE.load(Relaxed));
}

/// Its part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_dw_looked", LOOKED.load(Relaxed)).u64("sown_dw_put", PUT.load(Relaxed));
    row.u64("sown_dw_slides", SLIDES.load(Relaxed)).u64("sown_dw_later", LATER.load(Relaxed));
    row.u64("sown_dw_snaps", SNAPS.load(Relaxed)).u64("sown_dw_strays", STRAYS.load(Relaxed));
    row.hex_u64("sown_dw_stray", STRAY.load(Relaxed));
}
