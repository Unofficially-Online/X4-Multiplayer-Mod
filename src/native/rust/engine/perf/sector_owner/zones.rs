//! The zones of a sector another PC works out. X4 makes zones for ships, and once a minute it takes away one that is empty
//! and that nobody holds. Here the sector stands still between two turns: a zone was empty here and went, while on its
//! owner's PC the next ship flew into it. The owner tells a zone to be made only when it is new, so nobody told this one
//! again, and the ship had no zone here: it stayed in its old one, at a place meant for another (MEASURED, the first game
//! with hand-overs: 8 ships in 4 of 22 turns).
//! So a zone its owner has stays here until his turn says that it is gone. Then X4's own check takes it at once, whoever
//! holds it here: else one zone more would be here when the sector is everybody's again.
//! He has a zone that was there when he got the sector, and one he told. One X4 made here since goes as X4 decides.
//! X4's pathing pass goes on over a sector that has its turn, and makes a zone when a ship needs one. So the owner has some
//! nobody was told of (MEASURED in s71-busy, 45 sectors handed over). Since `paused` the last two are rare:
//! - made between the step it got the sector and its first reading: 25 ships told in one were nowhere on the other PC. What
//!   is made since that step is new to the others, whatever the first reading says (`known_to_all`);
//! - made between the reading of its last turn and the step it takes that in: 5 times it stayed behind there alone, empty,
//!   and cost a turn more, or parted the PCs. It goes in that step (`end_untold`);
//! - made between that step and the hand-over, or while the sector stands behind it: MEASURED in s82-pairs, 46 steps lay
//!   between the two, the owner had one zone more, and the PCs parted. So the owner looks again in those steps. A zone
//!   something is in stays: the look at the sector finds it and has all of it told (`equal`).
//!
//! X4 plans the next check of a zone from the last one. The others made a zone some steps after its owner, so its minute ran
//! otherwise on each PC, for good: in a sector that is everybody's again it went in another step on each (READING). So in the
//! step a sector is handed over every PC plans the checks of all its zones anew, at times made of their keys (`handed`).
//! A ship works its flight parameters out again every 8 to 10 s, also planned from the last time, and with the same end: the
//! owner's last turn tells when each is due, but one that comes on his PC between the reading of that turn and the step it
//! is taken in has its next one there alone (READING: about one ship in four). So the ships' are planned anew with them.
//! What drifts (a crate, a wreck, a mine, a suit) has such a time, too: X4 works out when it leaves its zone, looks then and
//! makes it a new one where none is. It works that out when it sets the thing's place, on its owner's PC in another step than
//! on those that take his turn in, so the time is another one, and a zone made in another step has another key, and four
//! numbers all PCs share are taken in it (READING). So in the hand-over's step X4 looks at all that drifts on every PC, and
//! works the next time out from the same place, speed and moment (`drifting`). It takes the old time back only when it works
//! out a new one, and there is none for a thing that has come to rest or flies by itself again. MEASURED in s88-save-hand: such
//! an old time stood for one ship on its owner's PC alone when the sector was handed over. So in that step the old times go
//! first, on every PC, whatever becomes of the thing. One without a key keeps its own: only this PC may have it.
//! A LOAD ON A ROPE WAITS UNTIL THE SECTOR OPENS (`waits`). No turn tells its place, so in the step of the hand-over it can lie
//! elsewhere on each PC, and a look then may hang it into another zone on each (READING; the red game: `adrift`). Its old time goes
//! like all others, the looks at a sector that flies tell its place, and in the step it opens X4 looks at it, too.
//! `sown_zo_loads` counts those that waited, the same on every PC where the same is towed.
//! And until then it hangs where its owner told, and X4 gives it no other zone here (`hangs_as_told`). A turn hangs a wreck
//! into its owner's zone, at the place it has here, and some steps later writes the place it has there. X4 looks at every
//! change of zone at once: for the place it has here that zone was the wrong one, so in the next step it hung the wreck back,
//! and then its owner's numbers, which count from the other zone, were written there. MEASURED live in s85-busy, step by
//! step, at seven things. In s84-save2 20 of 7,100 things that drift hung so at one moment, wrecks and crates, up to 118 km
//! from where their owner had them. No sum of places saw it, for the numbers were equal; and in t84-third the saves of both
//! PCs, all sectors home, had 17 wrecks in other zones: a zone reaches 50 km, so the look at a hand-over finds nothing wrong.
//! `sown_zo_as_told` counts what X4 did not get.
//! X4 lets no zone go while traffic made for a script is in it, and a script of the owner's ends that on its PC alone. Such a
//! zone stays here behind its owner's (READING; 2 of the 45): `sown_zo_traffic` counts them, `sown_zo_busy` names the last.
//! A ROCK FIELD'S ZONES. Another thread of X4 makes them, for each cell of a field near a player. When the players meet, each PC
//! makes them in the owned sector, with numbers of its own: the owner's get names, the others' none (`local::has_no_name`).
//! Those the owner had not told yet went as untold when he handed the sector over, and the others kept theirs. MEASURED
//! (near99-meet, near00-meet): 31 and 32 zones; 40 steps later, when X4 let the owner's go, that thread made them again there,
//! in a sector that was everybody's by then, with as many numbers all PCs count together, and out of step they were. So:
//! - the owner keeps them while the sector stands or flies behind the hand-over (`rocks`): the look finds them, and one turn
//!   more tells them. Where it opens without a look, or still has some untold then, they go as before;
//! - what has no name goes on every PC, in the same step as the owner's untold ones (`end_strays`), and with it what was made
//!   for something new and its owner has no longer (`put_down::is_left`): at the last turns, and at the hand-over and the
//!   opening. The cell takes the one that was told, or on all PCs in one step a new one. Until then both lie in one place, and
//!   X4 takes the first in its sector's list, where what has no name stands last (`kids`).
//! ONE SOMEBODY IS IN STAYS AS THE SECTOR OPENS, AND GETS ONE NAME ON EVERY PC THEN. MEASURED (row 571, r60on-dayA-0595w13-1): player
//! 1 jumped into player 2's sector, which flew behind its hand-over, and in that step, 19,657, the thread made 48 such zones
//! around that player on both PCs, behind the list of the first look. The sector was equal at once and opened in 19,696, 47 of them
//! went on both, and in the last one was player 1's ship: a zone with its owner's name on PC 2 and with none on PC 1, and the game
//! parted in that step. In the hour of 0595w10 the same came at the same jump, 40 zones, and nobody was in one. So each that
//! stays gets the name of its place, made of the step, the sector and where it lies (`gets_name`, as `put_down` names what is
//! new), and its owner gives up the one that PC had for it. It also holds for who flies into one in the last steps before the
//! opening, which one look more would not see. `sown_zo_field_left`: field zones that stayed so, `sown_zo_field_named` those that
//! got a name, `_sum` a number of these names: all the same on every PC, and the last two say that this stands.
//! `X4MP_FIELD_ZONE_NAMES=0`: none gets one, for the red game; the same on every PC.
//! ONE WITHOUT A RECORD. A turn is made of what is written down of each object, and nothing is of a zone that has no movement of
//! its own. MEASURED (hl07-loop): two of them went on their owner's PC, he told nobody, no proof and no answer of the others
//! named them, all three looks did, and the sector opened with them on one PC. So a turn's reading gives each such zone a
//! number (`own_snap_bare_hash`, session/own_snap/turn.h). `sown_zo_bare_gone` and `sown_zo_bare_made` count what was told so.
//! WHAT A SCRIPT FINDS. A search every PC makes leaves out what only its own PC has (`looks::leaves_out`), so also each zone made
//! since the sector has an owner. One from before, or from the save, its owner lets go when the ships have left it, and the
//! others keep it until his next turn. MEASURED (a recorded game, 0533, step 23,660, the turn came in 23,865): a faction asked for
//! a factory and looked for the zones of an owned sector, 11 on PC 1 and 10 on its owner's PC, and drew another one on each. It
//! built nothing that time; when it does, it puts the station round the zone it drew. X4's own scripts nearly always ask for
//! a `normalzone`, this one does not. So while a sector has an owner a zone X4 made for ships is in no such search (`passes`),
//! on any PC; one a station stands in since is no such zone to X4. `sown_zo_found` and `_found_sum`, the zones of owned sectors
//! found all the same, are equal on every PC, and the first above 0 says that this stands; `sown_zo_passing`, those left out,
//! is each PC's own.
//! Not covered: three PCs and an opening without a look: who comes in from elsewhere makes them two seconds before the others.
//! ONE X4 IS TAKING AWAY WHEN ITS SECTOR IS READ. X4 takes a zone off its sector in the check that lets it go, and ends it two
//! seconds later (READING, 0x839de0). So it was not in the reading, and not told as gone either, for a turn names only what its
//! owner has nowhere: what else is missing is in another sector by then. The next turn did not know of it any more. MEASURED
//! (gate50-a4, 3,783): the zone 53d3c stayed on the other PC alone behind the hand-over. No zone ever comes into another
//! sector, so one without a sector is told as gone (`is_let_go`). `sown_zo_let_go` counts these, each PC's own.
//! TOLD AS GONE WHILE SOMETHING WAS STILL IN IT. Such a zone is only marked here, and goes when it is empty. The mark had the time
//! of a zone X4 is taking away, so for 15 s this PC said of it that X4 had let it go: the look left it out, the owner's next turns
//! and `lone` did nothing, and X4's own check was put off (`hangs`). MEASURED (docks33-three): zone a2359 was told as gone at 3,889
//! with one ship in it, that flew out by 3,932, two more turns said that it is gone, and at 4,184 the sector opened with it on
//! PCs 1 and 2 and not on 3; at 4,291 a ship flew into it there, and into another zone on PC 3. So a mark has a time that is over
//! (`since`), and only X4's letting it go has the time of now: by a turn, by `lone`, or by its own check (`lets_go`).
//! `sown_zo_later`: zones that were marked so and went later, each PC's own.
//! ROOM FOR ALL THAT WERE TOLD. MEASURED (loop3-0562-newborn, three PCs, 152 sectors): there was room for 512, it was full from
//! 3,980 on (4,220 on PC 3), and by the end 289, 360 and 334 zones had lost their place (`sown_zo_forgotten`). X4 takes such a zone
//! away here within a minute, though its owner has it: eleven times a turn named ships or ways in one of seven zones that were gone
//! here alone, and nothing of where these ships flew was taken in (`route_unmapped`, `nav_unmapped`). That the lost places are why
//! those seven went is READING. `sown_zo_told_most`: the most places taken at one time, each PC's own; above 512 says that the
//! wider room was needed. The list of those told as gone lets go of what X4 has ended when it is full (`mark`), so that one only
//! marked keeps its mark: `sown_zo_marks_over` counts marks that had to make room, goal 0.
//! HOW A SHIP FLIES IS WORKED OUT once in some 8 to 10 s, by an event a ship has as long as X4's controller for flying steers it:
//! X4 begins one with the controller and takes it away with it (READING, 0xea8cf0, 0xea9230). On a PC that does not work the ship
//! out it can be missing all the same, and the renewal at an opening passed over a ship that had none. MEASURED (ms-late-0582,
//! two players, parted in 7,746): b2bbc was put in 7,495 and its sector opened in 7,521; both times PC 1 alone renewed it
//! (worked out of `sown_zo_ships_sum`), the PCs had it alike until 7,682, and at the next look it flew 160 m/s here and 198 there.
//! So who is steered by such a controller gets one on every PC, and who is not loses one that was left over (`Again::ship`).
//! `sown_zo_ships` counts those steered so, the same on every PC but for two kinds. Small ships X4 made on one PC alone for its
//! own player's view are in it there, until they go. And a ship that is otherwise at a hand-over counts as it was then: the looks
//! that find it, and the put, come behind it. MEASURED (loop3k-places-0595v-touch0, three PCs, worked back from `_ships_sum`): of
//! 17 apart 16 were small civil ships of PC 1's alone, made 45 to 530 steps before, and one, 84d31, was found by the first look
//! and put. `sown_zo_ships_given`: who had none, `sown_zo_ships_off`: what was left over, each PC's own; the first above 0 on one
//! PC alone is the fault that came and was met. `X4MP_ENGINES_OF_ALL=0`: as before.
//! ONE A SCRIPT LISTENS TO FOR ITS END stays while its sector has an owner (`is_awaited`). A faction's reconnaissance waits for
//! the end of the place it is to look at, and that may be a zone X4 made for ships. Its owner's X4 let it go at once, the
//! others had it until his next turn, and X4 takes a zone off its sector before it ends it, so the event was nobody's and each
//! PC's scripts heard it by themselves. MEASURED (count94-busy-w, both logs and rings): the zone 2129b ended on its owner's PC in
//! 127,579 and on the other with the turn of 129,362. In the step of its end the goal was given up on that PC alone, with four
//! scouts that waited for a yard and six numbers all PCs share. In a sector that is everybody's X4 lets it go in one step on
//! every PC, and all hear of it (`empties`). `sown_zo_awaited` counts the looks at which an empty one stayed for this,
//! `_awaited_last` names the last: each PC's own; above 0 this has done something. `X4MP_ZONES_AWAITED=0`: as before; the same
//! on every PC.
//! `sown_zo_heard` counts the ends of zones that mission scripts heard, by whatever way, and `_sum` is made of the steps and the
//! zones: the same on every PC, or such an end was one PC's alone.
//! Not covered: a script that begins to listen in the two seconds between X4's letting go and the end; one that listens to a
//! group the zone is in; and one that keeps the zone in a variable and asks later whether it exists, without listening: its
//! owner's PC says no and the others yes until the next turn, and no counter sees that (share-roads; no such script is known).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::event_source::function::POST_EVENT;
use x4::data::{
    class_id, component, kill_check_event, linear_acceleration_controller, linear_deceleration_controller,
    linear_velocity_controller, memory, positional, script_event_handler, script_event_record,
    update_engine_parameters_event, update_zone_event, zone, zone_traffic_container,
};
use x4::{Address, Cell, Row, gate, image, lockstep, net, registry};

use super::ahead::now;
use super::events::count;
use super::held::Under;
use super::plan::NAMED_MAX;
use super::{
    Decides, PLAN, books, built, craft, crossed, decides, empties, equal, events, hangs, leave, local, lone,
    open_zones, pilot, put_down, share, told, tows, travel, turns, whereto,
};
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;
use crate::determinism::creation::world_created;
use crate::determinism::scripts::engine_event::ships_check;

/// So many zones an owner told to be made and still has are remembered: see the head. Only X4's check of a zone and a turn that
/// tells one look through them.
const MOST: usize = 4096;
/// So many that are gone there.
const MOST_GONE: usize = 512;
/// X4 ends a zone two seconds after its check, more when time runs faster. It must not check it twice.
const ENDS: f64 = 15.0;
/// In a key: the object was made in this session,
const IS_MADE: u64 = 1 << 63;
/// and from this bit on stands in which step,
const STEP: u32 = 40;
/// in so many bits.
const STEPS: u64 = 0x7f_ffff;
/// The bytes of one object's sums (session/own_snap/own_snap.h, `own_snap_ix`): its key, and two numbers.
const SUMS: usize = 24;

/// Zones of rock fields that are remembered: X4 makes some thirty at once where a player comes in.
const ROCKS: usize = 256;
/// What drifts is looked at in the order of the keys; so many of them in one sector, at most.
const DRIFTING: usize = 1024;
/// An object's function for the time it leaves its zone (`DriftFn`), in the table of its functions;
const LEAVES: usize = 551 * 8;
/// its movement's that says whether it moves (`MovesFn`).
const MOVES: usize = 0xf0;

/// X4 looks whether an object has left its zone, puts it into the one it is in now, and works out when to look next: (the
/// object, the event's source, which is the object).
type DriftFn = extern "C" fn(Address, Address);
/// Whether what this movement moves is on its way: (the movement).
type MovesFn = extern "C" fn(Address) -> u8;
/// X4's check of a zone: (zone, the event's source, which is the zone).
type CheckFn = extern "C" fn(Address, Address);

/// X4 puts an event into the queue of its source: (source, event, when it is due, at once if it is due now).
type PostFn = extern "C" fn(Address, Address, f64, u8);
/// X4's memory: how much, three numbers that say nothing here, how it lies.
type AllocateFn = extern "C" fn(usize, usize, usize, usize, u32) -> Address;

/// What X4 does with an object again and again, each time planned from the last.
pub(super) struct Again {
    /// X4's kind of the event for it, and
    kind: i32,
    /// where its functions are.
    functions: u32,
    /// The first one after a hand-over comes after so many seconds, at the earliest and at the latest.
    pub(super) first: (f64, f64),
    /// Those planned anew at a hand-over,
    count: AtomicU64,
    /// and one number made of them all: both the same on every PC, or an object is apart.
    sum: AtomicU64,
}

/// X4's kind of the event for a look whether something may go: a zone, or a piece of a rock.
pub(super) const CHECK: i32 = 0xec;
/// A zone: X4 looks whether it may go.
pub(super) static CHECKS: Again = Again::new(CHECK, kill_check_event::global::VTABLE.rva, (1.0, 60.0));
/// 0: only a ship that has such an event gets it anew.
const OF_ALL_SWITCH: &CStr = c"X4MP_ENGINES_OF_ALL";
static OF_ALL: AtomicBool = AtomicBool::new(true);
/// Ships that had no such event though X4's controller for flying steers them, and events left over of ships it does not steer.
static ODD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// A ship that `had` such an event, and is `steered` by X4's controller for flying or not: it gets one; it is odd, by its place in
/// `ODD`.
pub(super) const fn then(had: bool, steered: bool) -> (bool, Option<usize>) {
    match (had, steered) {
        (false, true) => (true, Some(0)),
        (true, false) => (false, Some(1)),
        (_, steered) => (steered, None),
    }
}

/// A ship: X4 works out how it flies.
pub(super) static REFRESHES: Again = Again::new(
    update_engine_parameters_event::proposed::TYPE as i32,
    update_engine_parameters_event::global::VTABLE.rva,
    (1.0, 10.0),
);
/// The three formulas X4 moves by what nobody steers: at one speed, slower and slower, or faster and faster.
const FORMULAS: [u32; 3] = [
    linear_velocity_controller::global::VTABLE.rva,
    linear_deceleration_controller::global::VTABLE.rva,
    linear_acceleration_controller::global::VTABLE.rva,
];
/// `component::CREATION_MODE` of a wreck.
const WRECK: u32 = 1;
/// Such an event has so many words: its functions, and nothing.
const WORDS: usize = 3;

/// The last zones of some kind by their runtime IDs, each with a time.
pub(super) struct Last<const N: usize> {
    /// In any order; 0: none.
    all: [Cell<(u64, f64)>; N],
    /// How many had to make room.
    count: AtomicUsize,
}

impl<const N: usize> Last<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0.0)) }; N], count: AtomicUsize::new(0) }
    }

    /// The zone `runtime`, at the time `time`. False: another one had to make room, one after the other in turn.
    pub(super) fn add(&self, runtime: u64, time: f64) -> bool {
        let place = |of: u64| self.all.iter().find(|own| own.get().0 == of);
        let free = place(runtime).or_else(|| place(0));
        free.unwrap_or_else(|| &self.all[self.count.fetch_add(1, Relaxed) % N]).set((runtime, time));
        free.is_some()
    }

    /// The zone `runtime` no longer.
    pub(super) fn remove(&self, runtime: u64) {
        self.keep(|own| own != runtime);
    }

    /// The time `runtime` came with.
    pub(super) fn time_of(&self, runtime: u64) -> Option<f64> {
        self.all.iter().map(Cell::get).find(|own| own.0 == runtime && runtime != 0).map(|own| own.1)
    }

    /// How many places are taken.
    pub(super) fn taken(&self) -> usize {
        self.all.iter().filter(|own| own.get().0 != 0).count()
    }

    /// There is no place left.
    fn is_full(&self) -> bool {
        self.all.iter().all(|own| own.get().0 != 0)
    }

    /// Only those `stays` says yes to.
    pub(super) fn keep(&self, stays: impl Fn(u64) -> bool) {
        for own in self.all.iter().filter(|own| !stays(own.get().0)) {
            own.set((0, 0.0));
        }
    }
}

/// The runtime IDs of zones that came last, on any thread.
pub(super) struct Lately<const N: usize> {
    /// 0: none.
    all: [AtomicU64; N],
    /// Where the next one goes.
    next: AtomicUsize,
}

impl<const N: usize> Lately<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { AtomicU64::new(0) }; N], next: AtomicUsize::new(0) }
    }

    /// The zone `runtime` came, if it was not there; the oldest one makes room.
    pub(super) fn add(&self, runtime: u64) {
        if !self.has(runtime) {
            self.all[self.next.fetch_add(1, Relaxed) % N].store(runtime, Relaxed);
        }
    }

    /// It is among them.
    pub(super) fn has(&self, runtime: u64) -> bool {
        runtime != 0 && self.all.iter().any(|own| own.load(Relaxed) == runtime)
    }

    /// Forget them all.
    pub(super) fn clear(&self) {
        self.all.iter().for_each(|own| own.store(0, Relaxed));
    }
}

/// Zones of rock fields this PC has made in a sector of its own.
static MADE: Lately<ROCKS> = Lately::new();
/// Times such a zone was not told yet and stayed for the look,
static STAY: AtomicU64 = AtomicU64::new(0);
/// and zones without a name that went with the untold ones: both each PC's own.
static STRAYS: AtomicU64 = AtomicU64::new(0);
/// Those there was no room for. More than 0: they stay on this PC, and it can part from the others.
static STRAYS_OVER: AtomicU64 = AtomicU64::new(0);
/// Loads on a rope X4 did not look at yet when their sector was handed over.
static LOADS: AtomicU64 = AtomicU64::new(0);
/// The step in which each sector of the plan got its owner; 0: it has had one since the plan's first step (`since`).
static SINCE: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// The zones owners told to be made,
static TOLD: Last<MOST> = Last::new();
/// and those that are gone there.
static GONE: Last<MOST_GONE> = Last::new();
/// The most places of `TOLD` taken at one time,
static TOLD_MOST: AtomicU64 = AtomicU64::new(0);
/// and zones in `GONE` that had to make room though they were still here: both each PC's own.
static MARKS_OVER: AtomicU64 = AtomicU64::new(0);
/// Times X4 looked whether a zone may go that stayed because its owner has it.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// Zones that went because their owner no longer has them,
static ENDED: AtomicU64 = AtomicU64::new(0);
/// those that something was still in here,
static FULL: AtomicU64 = AtomicU64::new(0);
/// and those only marked, for that or for traffic, that went later.
static LATER: AtomicU64 = AtomicU64::new(0);
/// Zones there was no place for any longer: X4 takes them away as if nobody had them.
static FORGOTTEN: AtomicU64 = AtomicU64::new(0);
/// Zones and ships planned anew at a hand-over that only this PC has.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// What drifted at a hand-over,
static DRIFTED: AtomicU64 = AtomicU64::new(0);
/// and one number made of it: both the same on every PC, or a thing is apart.
static DRIFTED_SUM: AtomicU64 = AtomicU64::new(0);
/// Those of them X4 worked out a time for at which they leave their zone,
static TIMED: AtomicU64 = AtomicU64::new(0);
/// and one number made of these: both the same on every PC, or it comes on one of them alone.
static TIMED_SUM: AtomicU64 = AtomicU64::new(0);
/// Old times that went at a hand-over, each PC's own.
static OLD_TIMES: AtomicU64 = AtomicU64::new(0);
/// Changes of zone X4 wanted for what drifts and did not get, for its owner tells where it hangs: this PC's own.
static AS_TOLD: AtomicU64 = AtomicU64::new(0);
/// The keys of what drifts in the sector handed over now, each with its runtime ID.
static DRIFT: [Cell<(u64, u64)>; DRIFTING] = [const { Cell::new((0, 0)) }; DRIFTING];
/// Objects made after their sector got its owner that its first reading found: new to the others.
static NEW: AtomicU64 = AtomicU64::new(0);
/// Zones that only the owner had after its last turn,
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// or when it handed the sector over: both go in that step,
static LATE: AtomicU64 = AtomicU64::new(0);
/// but for those that something is in, or traffic of a script.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// The most untold ones in one step, each PC's own: above 64 it says that the wider room was needed.
static UNTOLD_LONGEST: AtomicU64 = AtomicU64::new(0);
/// Times they filled the room there is. More than 0: some may have stayed on this PC, and it can part from the others.
static UNTOLD_OVER: AtomicU64 = AtomicU64::new(0);
/// Zones to go in which X4 has traffic, for which it keeps them,
static TRAFFIC: AtomicU64 = AtomicU64::new(0);
/// and the last one's key.
static BUSY: AtomicU64 = AtomicU64::new(0);

/// Zones of sectors with an owner that searches every PC makes found,
static FOUND: AtomicU64 = AtomicU64::new(0);
/// one number made of them,
static FOUND_SUM: AtomicU64 = AtomicU64::new(0);
/// and those X4 made for ships, which they do not get.
static PASSING: AtomicU64 = AtomicU64::new(0);

/// Zones without a record, which lie in the middle of their sector, that this PC told as gone,
static BARE_GONE: AtomicU64 = AtomicU64::new(0);
/// or to be made: see session/own_snap/turn.h, `own_snap_bare_hash`.
static BARE_MADE: AtomicU64 = AtomicU64::new(0);
/// The last one's key.
static BARE_LAST: AtomicU64 = AtomicU64::new(0);
/// Zones this PC told as gone in the two seconds X4 took to end them.
static LET_GO: AtomicU64 = AtomicU64::new(0);

/// Zones of other sectors that a ship's way needs (session/own_snap/brings_of.h), each PC's own: told to it, made here for
/// that, left out because their sector was being handed over, and not told, for a turn has room for 512 (OWN_SNAP_MAKE_MAX).
static BRINGS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Their names.
const BRINGS_FIELDS: [&str; 4] = ["sown_zb_named", "sown_zb_made", "sown_zb_left", "sown_zb_over"];

/// Zones of this PC's own sectors that were gone here and are made again, for a ship's way that comes from another PC leads
/// through them,
static BACK: AtomicU64 = AtomicU64::new(0);
/// ways of a crossing that were not taken in, for something they name is not here, and the same in a turn: each PC's own.
static WAYS_LOST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// How often a way named a zone X4 made in a sector this PC was handing over, and it was told, or left out, for it was made behind
/// the reading of the last turn (`ahead`).
static GIVEN: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// 0: a zone goes whoever listens to it.
const AWAITED_SWITCH: &CStr = c"X4MP_ZONES_AWAITED";
static IS_AWAITED: AtomicBool = AtomicBool::new(true);
/// The switch for the names of the field zones that stay as their sector opens: see the head.
const FIELD_SWITCH: &CStr = c"X4MP_FIELD_ZONE_NAMES";
/// It is on.
static IS_FIELD_NAMED: AtomicBool = AtomicBool::new(true);
/// Field zones that stayed, those of them that got a name, and one number of these names: see the head.
static FIELD: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Looks at which an empty zone stayed as a script listens for its end,
static AWAITED: AtomicU64 = AtomicU64::new(0);
/// and the key of the last one.
static AWAITED_LAST: AtomicU64 = AtomicU64::new(0);
/// Ends of zones that mission scripts heard, and one number made of the steps and the zones, in any order.
static HEARD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// X4's number of the event a script listens to for the end of a thing (its GetType, 0x9740b0). The one that ends the thing is
/// another (`leave::ENDS`), and no script listens to that (READING: 0xc50b30 gives this one for the scripts' word 0x4ac).
pub(super) const ENDED_EVENT: i32 = 0xed;

/// Whether the object with this key was there after step `step`.
pub(super) fn was_there(key: u64, step: u64) -> bool {
    key & IS_MADE == 0 || key >> STEP & STEPS <= step
}

/// Every PC in the same step: somebody works out `sector` from now on.
pub(super) fn begin(sector: u64) {
    if let Some(since) = PLAN.place_of(sector).and_then(|place| SINCE.get(place)) {
        since.store(gate::tick(), Relaxed);
    }
}

/// The last step after which `sector` was the same on every PC.
pub(super) fn since(sector: u64) -> u64 {
    let begun = PLAN.place_of(sector).map_or(0, |place| SINCE[place].load(Relaxed));
    begun.max(super::from() - 1)
}

/// The runtime ID of the object at `own`.
fn runtime_of(own: Address) -> u64 {
    own.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The key of the object at `own`, whichever list its number is from: one an owner told to be made has a number of this
/// PC's own, and still has it when its sector is everybody's again.
fn key_at(own: Address) -> Option<u64> {
    leave::key_by_all(runtime_of(own))
}

/// X4 takes away the zone at `own` already.
pub(super) fn goes(own: Address) -> bool {
    GONE.time_of(runtime_of(own)).zip(now()).is_some_and(|(since, now)| is_going(since, now))
}

/// A search of a script from outside found the live thing with the runtime ID `runtime`, which every PC had once. True: it is a
/// zone its owner may have let go since, and the script does not get it.
pub(super) fn is_passing(runtime: u64) -> bool {
    let is_zone = |own: &Address| own.component().and_then(|own| own.is_class(zone::CLASS_ID)) == Some(true);
    let Some(own) = registry::find(runtime).map(Address::of).filter(is_zone) else { return false };
    let who = decides(local::sector_key(own.value()));
    let is_left_out = passes(who, own.offset(zone::proposed::IS_TEMPORARY).load_plain::<u8>() != 0);
    if is_left_out {
        count(&PASSING);
    } else if who != Decides::Everyone && told::is_common() {
        count(&FOUND);
        FOUND_SUM.fetch_add(lockstep::seed(0, gate::tick(), key_at(own).unwrap_or(0), 0, 0, 0), Relaxed);
    }
    is_left_out
}

/// X4 made the zone at `own` for ships, and takes it away when it is empty; what is no zone is none.
pub(super) fn is_for_ships(own: Address) -> bool {
    own.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true)
        && own.offset(zone::proposed::IS_TEMPORARY).load_plain::<u8>() != 0
}

/// Whether a zone comes and goes with the ships on one PC alone: `who` works its sector out, X4 made it for ships (`for_ships`).
pub(super) fn passes(who: Decides, for_ships: bool) -> bool {
    for_ships && who != Decides::Everyone
}

/// The same, or the PC that works its sector out has it no longer, and it is only marked here.
pub(super) fn is_no_more(own: Address) -> bool {
    goes(own) || (is_told_gone(own) && decides(local::sector_key(own.value())) == Decides::Elsewhere)
}

/// Its owner told that he has it no longer.
pub(super) fn is_told_gone(own: Address) -> bool {
    GONE.time_of(runtime_of(own)).is_some()
}

/// The time in `GONE` of a zone told as gone at `now`: X4 lets it go in this step (`is_free`), or it is only marked.
pub(super) fn since_of(now: f64, is_free: bool) -> f64 {
    if is_free { now } else { now - ENDS }
}

/// See `since_of`: X4 takes it away at `now`.
pub(super) fn is_going(since: f64, now: f64) -> bool {
    now < since + ENDS
}

/// Nothing is in the zone at `own`, and no traffic of a script: X4 lets it go when nobody holds it.
fn is_free(own: Address) -> bool {
    empties::is_empty(own) && !has_traffic(own)
}

/// X4 has let the zone at `own` go, and it is in its sector's list until X4 has done with that (READING). One this PC only
/// marked, for something was in it or traffic, stays as any other.
pub(super) fn is_taken(own: Address) -> bool {
    goes(own) && is_free(own)
}

/// X4 looks whether the zone at `own` may go, in `sector`, which another PC works out. True: that one still has it.
pub(super) fn stays(own: Address, sector: u64) -> bool {
    let is_his = is_his(own, sector);
    if is_his {
        count(&KEPT);
    } else {
        lets_go(own);
    }
    is_his
}

/// X4 looks whether the zone at `own` may go, which this PC works out. True: it is empty and stays, for a script listens for
/// its end.
pub(super) fn is_awaited(own: Address) -> bool {
    let is_awaited =
        IS_AWAITED.load(Relaxed) && is_free(own) && crossed::is_heard_by_scripts(own, ENDED_EVENT);
    if is_awaited {
        count(&AWAITED);
        AWAITED_LAST.store(key_at(own).unwrap_or(0), Relaxed);
    }
    is_awaited
}

/// The mission script `script` hears an event now, on every PC in the same step. The end of a zone is counted.
pub(super) fn heard(script: Address) {
    if script.offset(script_event_handler::EVENT_ID).read::<u32>()
        != Some(script_event_record::proposed::DESTROYED)
    {
        return;
    }
    let Some((runtime, own)) = events::about(script) else { return };
    if own.component().and_then(|own| own.is_class(zone::CLASS_ID)) != Some(true) {
        return;
    }
    let key = leave::key_by_all(runtime).unwrap_or(0);
    HEARD[0].fetch_add(1, Relaxed);
    HEARD[1].fetch_add(lockstep::seed(0, gate::tick(), key, 0, 0, 0), Relaxed);
}

/// Every PC, in the step a sector with the `objects` opens: a zone that is still in it is everybody's, whoever had marked it. One
/// X4 takes away keeps its mark.
pub(super) fn opens(objects: &[Cell<u64>]) {
    let here = |own: &u64| registry::find(*own).map(Address::of);
    let marked = objects.iter().map(Cell::get).filter(|own| GONE.time_of(*own).is_some());
    for own in marked.filter(|own| here(own).is_some_and(|own| !is_taken(own))) {
        GONE.remove(own);
    }
}

/// X4 looks at the zone at `own` in this moment. One that was only marked goes now, if it is free.
fn lets_go(own: Address) {
    let Some(now) = now().filter(|_| is_told_gone(own) && is_free(own)) else { return };
    let runtime = runtime_of(own);
    empties::let_go(runtime);
    mark(runtime, now);
    count(&LATER);
}

/// The PC that works `sector` out has the zone at `own`, as far as it was told here.
pub(super) fn is_his(own: Address, sector: u64) -> bool {
    let runtime = runtime_of(own);
    GONE.time_of(runtime).is_none()
        && key_at(own).is_some_and(|key| was_there(key, since(sector)) || TOLD.time_of(runtime).is_some())
}

/// The owner of a sector told the object with this runtime ID to be made, and it is here now. Only zones count: ships and
/// crates would take their places.
fn told(runtime: u64) {
    if !super::requested() {
        return;
    }
    if registry::find(runtime).and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) != Some(true) {
        return;
    }
    GONE.remove(runtime);
    if TOLD.is_full() {
        TOLD.keep(|own| registry::find(own).is_some()); // C took away those that were not empty
    }
    if !TOLD.add(runtime, 0.0) {
        count(&FORGOTTEN);
    }
    TOLD_MOST.fetch_max(TOLD.taken() as u64, Relaxed);
}

/// The zone `runtime` is in `GONE` with the time `time`. Those X4 has ended since make room first.
fn mark(runtime: u64, time: f64) {
    if GONE.is_full() {
        GONE.keep(|own| registry::find(own).is_some());
    }
    if !GONE.add(runtime, time) {
        count(&MARKS_OVER);
    }
}

/// The owner of a sector told that he has the zone with this runtime ID no longer, and here nothing is in it.
fn gone(runtime: u64) {
    if !super::requested() {
        return;
    }
    let Some((object, now)) = registry::find(runtime).zip(now()) else { return };
    let own = Address::of(object);
    if decides(local::sector_key(own.value())) != Decides::Elsewhere || goes(own) || open_zones::is_newer(own)
    {
        return;
    }
    if !empties::is_empty(own) {
        lone::turned(own);
    }
    end(own, now);
}

/// What this PC works out and has read of its sector no longer has the live thing with this runtime ID. True: it is a zone X4 is
/// taking away, so it is in no other sector, and is told as gone.
fn is_off(runtime: u64) -> bool {
    if !super::requested() {
        return false;
    }
    let is_off = registry::find(runtime).is_some_and(|own| {
        is_let_go(own.is_class(zone::CLASS_ID) == Some(true), hangs::parent_of(Address::of(own)))
    });
    if is_off {
        count(&LET_GO);
    }
    is_off
}

/// Whether X4 has let a live thing go that hangs on `up`: a zone (`is_zone`) that hangs on nothing.
pub(super) fn is_let_go(is_zone: bool, up: Address) -> bool {
    is_zone && up.is_null()
}

/// Nobody but this PC has the zone at `own` any longer.
fn end(own: Address, now: f64) {
    let runtime = runtime_of(own);
    let (is_free, was_marked) = (is_free(own), is_told_gone(own));
    empties::let_go(runtime);
    TOLD.remove(runtime);
    mark(runtime, since_of(now, is_free));
    if !is_free {
        // It goes when it is told once more, or at X4's next check, if it is free by then.
        if !empties::is_empty(own) {
            count(&FULL);
        } else {
            count(&TRAFFIC);
            BUSY.store(key_at(own).unwrap_or(runtime), Relaxed);
        }
        return;
    }
    count(&ENDED);
    if was_marked {
        count(&LATER);
    }
    zone::function::ON_EVENT.as_c_fn::<CheckFn>()(own, own);
}

/// X4 has traffic in the zone at `own` that a script asked for.
fn has_traffic(own: Address) -> bool {
    let all = own.offset(zone::proposed::TRAFFIC_CONTAINER).load_plain::<Address>();
    !all.is_null() && all.offset(zone_traffic_container::proposed::OBJECTS_COUNT).load_plain::<u64>() > 0
}

/// X4's thread for regions has made the zone `runtime` in a sector of this PC's: a rock field's.
pub(super) fn rocks(runtime: u64) {
    MADE.add(runtime);
}

/// This PC, the owner of `sector`, has taken its own last turn in, or hands the sector over (`late`); `alone` gives the zones
/// it told to nobody. A rock field's stay when all PCs look at the sector behind this (`is_looked_at`).
pub(super) fn end_untold(sector: u64, late: bool, is_looked_at: bool, alone: Under) {
    let mut all = [0u64; GO_MOST];
    let many = usize::try_from(alone(sector, all.as_mut_ptr(), all.len())).unwrap_or(0).min(GO_MOST);
    let Some(now) = now().filter(|_| super::requested()) else { return };
    UNTOLD_LONGEST.fetch_max(many as u64, Relaxed);
    if is_full(many) {
        count(&UNTOLD_OVER);
    }
    let all = all[..many].iter().filter_map(|&runtime| registry::find(runtime));
    // Another PC's record may have told one since the last turn was read: every PC has it.
    let goes_now =
        |&own: &Address| !goes(own) && !put_down::is_new(runtime_of(own)) && !open_zones::stays(own);
    for own in all.map(Address::of).filter(goes_now) {
        if is_looked_at && MADE.has(runtime_of(own)) {
            count(&STAY);
            continue;
        }
        count(if late { &LATE } else { &UNTOLD });
        if is_free(own) {
            end(own, now);
        } else {
            count(&LEFT);
            if late && MADE.has(runtime_of(own)) {
                gets_name(own, sector);
            }
        }
    }
}

/// Every PC, in the step the sector with the key `sector` opens: the zone at `own` of a rock field stays, for somebody is in it,
/// and it gets the name of its place. One its owner alone had for it goes.
fn gets_name(own: Address, sector: u64) {
    let [left, named, sum] = &FIELD;
    count(left);
    let place = leave::here(sector).and_then(|space| share::place_in(own, space));
    let Some(place) = place.filter(|_| IS_FIELD_NAMED.load(Relaxed)) else { return };
    let (runtime, name) = (runtime_of(own), put_down::name_at(gate::tick(), sector, place));
    world_created::lets_go(runtime);
    if world_created::adopt(runtime, name) {
        count(named);
        sum.fetch_add(lockstep::mix(name), Relaxed);
    }
}

/// Every PC, in the step of a record: one PC alone has the zone at `own` (`lone`). It goes, as one its owner has no longer.
/// False: something is in it, or traffic of a script.
pub(super) fn end_alone(own: Address) -> bool {
    let Some(now) = now().filter(|_| super::requested()) else { return false };
    if is_taken(own) {
        return true; // X4 must not look at it twice
    }
    let is_free = is_free(own);
    if is_free {
        end(own, now);
    }
    is_free
}

/// Zones that go in one step of a hand-over, at most: the owner's untold ones, and those without a name on every PC. One number
/// for both, for in a rock field they are the same zones, and where one PC has room for fewer, that PC keeps some. MEASURED
/// (lone65a-red): X4 made 68 where a player came in, their owner had room for 64, and the sector opened with four more there. A
/// player in a field has 31 or 32, or 91 (s4-0557b-22-far), and eight players can be around one. A turn tells as many
/// (OWN_SNAP_MAKE_MAX).
pub(super) const GO_MOST: usize = 512;

/// `many` zones to go fill the room there is, so there may be more of them.
pub(super) fn is_full(many: usize) -> bool {
    many >= GO_MOST
}

/// Every PC, in the step the owner of `sector` ends his untold zones in: those that go by no name go, too. Each PC made them for
/// itself while the sector had an owner, so they have a number of its own; one that every PC made together has another number.
/// So do those made for something new that he has not told (`put_down::is_left`). `opens`: in this step the sector is everybody's.
pub(super) fn end_strays(sector: u64, opens: bool) {
    let is_left = |own: Address| key_at(own).is_none() || put_down::is_left(own, sector);
    let found = leave::here(sector).zip(now()).filter(|_| super::requested());
    let Some((space, now)) = found else { return };
    let is_zone =
        |own: Address| own.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true);
    let is_stray = |&own: &Address| is_zone(own) && is_own(runtime_of(own)) && !goes(own) && is_left(own);
    let mut all = [0u64; GO_MOST];
    let mut many = 0;
    for own in built::children(space).filter(is_stray) {
        match all.get_mut(many) {
            Some(place) => {
                *place = runtime_of(own);
                many += 1;
            }
            None => count(&STRAYS_OVER),
        }
    }
    for own in all[..many].iter().filter_map(|&runtime| registry::find(runtime)).map(Address::of) {
        count(&STRAYS);
        if is_free(own) {
            end(own, now);
        } else {
            count(&LEFT);
            if opens && key_at(own).is_none() && whereto::is_of_a_field(runtime_of(own)) {
                gets_name(own, sector);
            }
        }
    }
}

/// The owner of `sector` has read it for the first time: `sums`, sorted by key, of all that is in it. What was made since the
/// step it got the sector in, or in that step, leaves them, for the others may not have it. How many bytes stay.
pub(super) fn known_to_all(sector: u64, sums: &mut [u8]) -> usize {
    let bytes = keep_old(sums, since(sector));
    NEW.fetch_add(((sums.len() - bytes) / SUMS) as u64, Relaxed);
    bytes
}

/// Of the `sums` only those of what was there before step `step` stay, in their order, at the front: so many bytes.
pub(super) fn keep_old(sums: &mut [u8], step: u64) -> usize {
    let mut kept = 0;
    for at in (0..sums.len() / SUMS).map(|i| i * SUMS) {
        let key = sums[at..].first_chunk::<8>().map_or(0, |own| u64::from_le_bytes(*own));
        if was_there(key, step.saturating_sub(1)) {
            sums.copy_within(at..at + SUMS, kept);
            kept += SUMS;
        }
    }
    kept
}

impl Again {
    /// See the fields.
    const fn new(kind: i32, functions: u32, first: (f64, f64)) -> Self {
        Self { kind, functions, first, count: AtomicU64::new(0), sum: AtomicU64::new(0) }
    }

    /// So many seconds after a hand-over it is done with the object `key`: with two of them never at one time.
    pub(super) fn first_of(&self, key: u64) -> f64 {
        let (from, to) = self.first;
        let part = (lockstep::mix(key) >> 32) as f64 / (1u64 << 32) as f64;
        from + part * (to - from)
    }

    /// It is done with the object at `own` next at that time after `now`. One without such an event gets none. `is_everybodys`:
    /// it is one of the numbers.
    fn anew(&self, own: Address, now: f64, is_everybodys: bool) {
        if self.is_off(own) {
            self.begin(own, now, is_everybodys);
        }
    }

    /// The same for the live `ship`: one X4's controller for flying steers gets such an event whether it had one or not, and any
    /// other has none.
    fn ship(&self, ship: Address, now: f64, is_everybodys: bool) {
        let had = self.is_off(ship);
        if !OF_ALL.load(Relaxed) {
            if had {
                self.begin(ship, now, is_everybodys);
            }
            return;
        }
        let (begins, odd) = then(had, ships_check::controller_bound(ship));
        if let Some(odd) = odd {
            count(&ODD[odd]);
        }
        if begins {
            self.begin(ship, now, is_everybodys);
        }
    }

    /// The object at `own` has no such event any more. True: it had one.
    fn is_off(&self, own: Address) -> bool {
        let before = books::events_of(own);
        books::cancel(own, &[self.kind]);
        books::events_of(own) != before
    }

    /// The object at `own`, which has none, gets one; see `anew`.
    fn begin(&self, own: Address, now: f64, is_everybodys: bool) {
        let key = key_at(own);
        match key {
            _ if !is_everybodys => {}
            Some(key) => {
                count(&self.count);
                self.sum.fetch_add(built::more(0, key, gate::tick(), 0), Relaxed);
            }
            None => count(&ALONE),
        }
        self.plan(own, now + self.first_of(key.unwrap_or(0)));
    }

    /// It is done with the object at `own` when it is `due`.
    fn plan(&self, own: Address, due: f64) {
        let allocate = memory::function::ALLOCATE.as_c_fn::<AllocateFn>();
        let event = allocate(WORDS * size_of::<u64>(), 0, 0, 0, memory::proposed::ALLOCATE_ALIGNMENT);
        if event.is_null() {
            return count(&ALONE);
        }
        (0..WORDS).for_each(|word| event.offset(word * size_of::<u64>()).store_plain(0u64));
        event.store_plain(image::address(self.functions));
        POST_EVENT.as_c_fn::<PostFn>()(own, event, due, 0);
    }
}

/// Every PC, in the step a sector with the `objects` is nobody's again: X4 looks at its zones, and works out how its ships
/// fly, at the same times from now on. A zone it does not look at has no such event, and one it takes away already neither.
/// `opens`: it is everybody's in this step, and all PCs have each load on a rope in one place.
pub(super) fn handed(objects: &[Cell<u64>], opens: bool) {
    let Some(now) = now() else { return };
    for own in objects.iter().filter_map(|own| registry::find(own.get())) {
        if own.is_class(zone::CLASS_ZONE as i32) == Some(true) {
            // One its owner let go in this very step (`end_untold`) has such an event still, on that PC alone.
            if !is_taken(Address::of(own)) {
                CHECKS.anew(Address::of(own), now, true);
            }
        } else if pilot::is_ship(Address::of(own)) {
            REFRESHES.ship(Address::of(own), now, !craft::ends_here(Address::of(own)));
        }
    }
    drifting(objects, opens);
}

/// X4 looks at the game time `due` whether the live `thing` may go, and at no other time.
pub(super) fn looks_at(thing: Address, due: f64) {
    books::cancel(thing, &[CHECK]);
    CHECKS.plan(thing, due);
}

/// What is `on_a_rope` is not looked at yet: its sector is handed over and not opened.
pub(super) const fn waits(on_a_rope: bool, opens: bool) -> bool {
    on_a_rope && !opens
}

/// Every PC in the same step: X4 works out how the live `ship` flies at the same time from now on.
pub(super) fn flies_anew(ship: Address) {
    if let Some(now) = now() {
        REFRESHES.ship(ship, now, true);
    }
}

/// X4 looks now at all that drifts among the `objects`, on every PC in this step, one after the other by their keys: which of
/// them gets the first new zone must be the same.
fn drifting(objects: &[Cell<u64>], opens: bool) {
    let is_due = |own: Address| {
        let is_later = waits(tows::is_on_a_rope(own), opens);
        LOADS.fetch_add(is_later.into(), Relaxed);
        !is_later
    };
    let things = objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    things.filter(|&own| is_thing(own) && key_at(own).is_some()).for_each(|own| {
        let before = books::events_of(own);
        books::cancel(own, &[update_zone_event::proposed::TYPE as i32]);
        OLD_TIMES.fetch_add(before.saturating_sub(books::events_of(own)), Relaxed);
    });
    let all = objects
        .iter()
        .map(Cell::get)
        .filter(|&own| registry::find(own).map(Address::of).is_some_and(|own| drifts(own) && is_due(own)));
    let mut count_of = 0;
    for own in all {
        let Some(key) = registry::find(own).and_then(|own| key_at(Address::of(own))) else {
            count(&ALONE);
            continue;
        };
        let Some(place) = DRIFT.get(count_of) else {
            return count(&FORGOTTEN); // none is looked at: which ones came first may differ
        };
        place.set((key, own));
        count_of += 1;
    }
    let all = slice_mut(DRIFT.as_ptr().cast::<(u64, u64)>().cast_mut(), count_of);
    all.sort_unstable();
    for &(key, own) in all.iter() {
        let Some(own) = registry::find(own).map(Address::of) else { continue };
        let sum = built::more(0, key, gate::tick(), 0);
        count(&DRIFTED);
        DRIFTED_SUM.fetch_add(sum, Relaxed);
        if let Some(look) = function_of(own, LEAVES).as_c_fn::<DriftFn>() {
            let before = books::events_of(own);
            look(own, own);
            if books::events_of(own) != before {
                count(&TIMED);
                TIMED_SUM.fetch_add(sum, Relaxed);
            }
        }
    }
}

/// X4 moves what is at `own` from zone to zone: a ship, a crate, a wreck, a person outside.
fn is_thing(own: Address) -> bool {
    own.component().and_then(|own| own.is_class(class_id::proposed::OBJECT as i32)) == Some(true)
}

/// The live object at `own` is one that is in a place, and its movement goes on without a pilot.
fn drifts(own: Address) -> bool {
    if !is_thing(own) {
        return false;
    }
    let movement = own.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    !movement.is_null()
        && function_of(movement, MOVES).as_c_fn::<MovesFn>().is_some_and(|moves| moves(movement) != 0)
}

/// X4 wants the live thing at `own` in another zone of its `sector`, for which this PC decides as `who` says. True: it does not
/// get it, for it drifts, and the owner tells in which zone it does, with where it began and how fast (own_snap/drifts_of.h).
/// The owner does not get it either while the sector stands still, for the zone has been told. X4 asks again some time later.
pub(super) fn hangs_as_told(own: Address, sector: u64, who: Decides) -> bool {
    let is_told = who == Decides::Elsewhere || who == Decides::Here && turns::is_still(sector);
    if !is_told || !drifts(own) || !by_formula(own) || key_at(own).is_none() {
        return false;
    }
    count(&AS_TOLD);
    true
}

/// What drifts at `own` does so by one of the three formulas an owner tells, and it is no ship that lives.
fn by_formula(own: Address) -> bool {
    let movement =
        own.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>().load_plain::<Address>();
    let is_ship = pilot::is_ship(own);
    FORMULAS.iter().any(|&own| image::address(own) == movement)
        && (!is_ship || own.offset(component::CREATION_MODE).load_plain::<u32>() == WRECK)
}

/// The function at `at` in the table of the live thing at `own`.
fn function_of(own: Address, at: usize) -> Address {
    own.load_plain::<Address>().offset(at).load_plain::<Address>()
}

/// Another session begins.
pub(super) fn forget() {
    let all = [&CHECKS, &REFRESHES].into_iter().flat_map(|own| [&own.count, &own.sum]);
    all.chain([&DRIFTED, &DRIFTED_SUM, &TIMED, &TIMED_SUM, &OLD_TIMES, &AS_TOLD, &LATER])
        .chain([&BARE_GONE, &BARE_MADE, &BARE_LAST, &LET_GO, &FOUND, &FOUND_SUM, &PASSING])
        .chain([&UNTOLD_LONGEST, &UNTOLD_OVER, &TOLD_MOST, &MARKS_OVER])
        .chain(&BRINGS)
        .chain(&WAYS_LOST)
        .chain(&GIVEN)
        .chain([&BACK, &LOADS, &AWAITED, &AWAITED_LAST])
        .chain(&HEARD)
        .chain(&FIELD)
        .for_each(|own| own.store(0, Relaxed));
    ODD.iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 4];
    let switches = [(&OF_ALL, OF_ALL_SWITCH), (&IS_AWAITED, AWAITED_SWITCH), (&IS_FIELD_NAMED, FIELD_SWITCH)];
    for (own, name) in switches {
        own.store(net::environment_variable(name, &mut text) == 0 || text[0] != b'0', Relaxed);
    }
    SINCE.iter().for_each(|since| since.store(0, Relaxed));
    MADE.clear();
    TOLD.keep(|_| false);
    GONE.keep(|_| false);
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_zo_kept", KEPT.load(Relaxed));
    row.u64("sown_zo_ended", ENDED.load(Relaxed));
    row.u64("sown_zo_full", FULL.load(Relaxed));
    row.u64("sown_zo_forgotten", FORGOTTEN.load(Relaxed));
    row.u64("sown_zo_anew", CHECKS.count.load(Relaxed));
    row.u64("sown_zo_ships", REFRESHES.count.load(Relaxed));
    row.u64("sown_zo_alone", ALONE.load(Relaxed));
    row.u64("sown_zo_new", NEW.load(Relaxed));
    row.u64("sown_zo_untold", UNTOLD.load(Relaxed));
    row.u64("sown_zo_late", LATE.load(Relaxed));
    row.u64("sown_zo_left", LEFT.load(Relaxed));
    row.u64("sown_zo_traffic", TRAFFIC.load(Relaxed));
    row.hex_u64("sown_zo_busy", BUSY.load(Relaxed));
    row.hex_u64("sown_zo_sum", CHECKS.sum.load(Relaxed));
    row.hex_u64("sown_zo_ships_sum", REFRESHES.sum.load(Relaxed));
    row.u64("sown_zo_drifts", DRIFTED.load(Relaxed));
    row.hex_u64("sown_zo_drifts_sum", DRIFTED_SUM.load(Relaxed));
    row.u64("sown_zo_as_told", AS_TOLD.load(Relaxed));
}

/// The `PERF_UNLIKE` row: the first two are the same on every PC, the others are each one's own.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_zo_timed", TIMED.load(Relaxed));
    row.hex_u64("sown_zo_timed_sum", TIMED_SUM.load(Relaxed));
    row.u64("sown_zo_old_times", OLD_TIMES.load(Relaxed));
    row.u64("sown_zo_rocks", STAY.load(Relaxed));
    row.u64("sown_zo_strays", STRAYS.load(Relaxed));
    row.u64("sown_zo_strays_over", STRAYS_OVER.load(Relaxed));
}

/// This PC, their owner, tells of a zone without a record, `key`: it is gone, or is to be made.
pub(super) fn bare(key: u64, is_gone: bool) {
    count(if is_gone { &BARE_GONE } else { &BARE_MADE });
    BARE_LAST.store(key, Relaxed);
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_zo_later", LATER.load(Relaxed));
    row.u64("sown_zo_found", FOUND.load(Relaxed)).hex_u64("sown_zo_found_sum", FOUND_SUM.load(Relaxed));
    row.u64("sown_zo_passing", PASSING.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row: each PC's own.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_zo_untold_longest", UNTOLD_LONGEST.load(Relaxed));
    row.u64("sown_zo_untold_over", UNTOLD_OVER.load(Relaxed));
}

/// The part of the `PERF_NEWER` row: each PC's own.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_zo_bare_gone", BARE_GONE.load(Relaxed));
    row.u64("sown_zo_bare_made", BARE_MADE.load(Relaxed));
    row.hex_u64("sown_zo_bare_last", BARE_LAST.load(Relaxed));
    row.u64("sown_zo_let_go", LET_GO.load(Relaxed));
}

/// The part of the `PERF_FRESH` row: each PC's own.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_zo_told_most", TOLD_MOST.load(Relaxed)).u64("sown_zo_marks_over", MARKS_OVER.load(Relaxed));
    let [lost, late] = WAYS_LOST.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_zb_back", BACK.load(Relaxed)).u64("sown_zb_lost", lost).u64("sown_zb_late", late);
    let [told, behind] = GIVEN.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_zb_given", told).u64("sown_zb_behind", behind);
}

/// The part of the `PERF_SINCE` row: each PC's own but the last two, which are the same on every PC.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_zo_loads", LOADS.load(Relaxed));
    let [given, off] = ODD.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_zo_ships_given", given).u64("sown_zo_ships_off", off);
    row.u64("sown_zo_awaited", AWAITED.load(Relaxed));
    row.hex_u64("sown_zo_awaited_last", AWAITED_LAST.load(Relaxed));
    let [heard, sum] = HEARD.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_zo_heard", heard).hex_u64("sown_zo_heard_sum", sum);
}

/// The part of the `PERF_NEXT` row: the same on every PC.
pub(super) fn next_fields(row: &mut Row<'_>) {
    let [left, named, sum] = FIELD.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_zo_field_left", left).u64("sown_zo_field_named", named);
    row.hex_u64("sown_zo_field_named_sum", sum);
}

/// The part of the `PERF_HANDS` row.
pub(super) fn brings_fields(row: &mut Row<'_>) {
    for (name, own) in BRINGS_FIELDS.iter().zip(&BRINGS) {
        row.u64(name, own.load(Relaxed));
    }
}

/// So many zones more of each kind of `BRINGS`.
fn brings(more: [u32; 4]) {
    for (own, more) in BRINGS.iter().zip(more) {
        own.fetch_add(more.into(), Relaxed);
    }
}

/// So many ways more were not taken in, of a crossing or of a turn (`in_turn`).
fn ways_lost(many: u32, in_turn: bool) {
    WAYS_LOST[usize::from(in_turn)].fetch_add(many.into(), Relaxed);
}

/// Whether a zone made in the sector at `sector` may be told, or made here, ahead of that sector's own turn (`ahead`): the one with
/// the key `told`, or any that comes now.
fn goes_ahead(sector: usize, told: Option<u64>) -> i32 {
    let key = local::sector_key(sector);
    let place = PLAN.place_of(key);
    let stands = place.is_some_and(equal::is_standing);
    let left = place.filter(|&place| !stands && travel::leaves(place));
    let goes = ahead(decides(key), stands, left.and_then(turns::read_last), told);
    if told.is_some() && left.is_some() {
        count(&GIVEN[usize::from(goes == 0)]);
    }
    goes
}

/// 1: this PC works its sector out and tells it; 2: another PC does, and it is made here; 0: neither. An owner that hands the
/// sector over ends every zone its last turn did not tell, and nobody would find the one here: so none goes once the sector
/// `stands` behind its hand-over, and before that none that was made since the `last` turn is read, from that step on. What
/// stood before is in that turn, or in the one that is still to come (`last` is None), and only gets there sooner. One that is
/// to be made on its owner's PC, where it was gone, has no key `told`: it can only go with a turn to come.
pub(super) fn ahead(who: Decides, stands: bool, last: Option<u64>, told: Option<u64>) -> i32 {
    let is_in_a_turn = last.is_none_or(|step| told.is_some_and(|key| was_there(key, step.saturating_sub(1))));
    match who {
        Decides::Here if !stands && is_in_a_turn => 1,
        Decides::Elsewhere if !stands => 2,
        _ => 0,
    }
}

/// What C asks and tells of a turn it takes in (session/own_snap/turn.h, brings_of.h).
mod to_c {
    x4::c_api_function! { [] x4sown zone_told(runtime: u64) = super::told(runtime) }
    x4::c_api_function! { [] x4sown zone_gone(runtime: u64) = super::gone(runtime) }
    x4::c_api_function! { [] x4sown zone_ahead(sector: usize) -> i32 = super::goes_ahead(sector, None) }
    x4::c_api_function! { [] x4sown zone_tells(key: u64, sector: usize) -> i32 =
    super::goes_ahead(sector, Some(key)) }
    x4::c_api_function! { [] x4sown zone_back(many: u32) =
    { super::BACK.fetch_add(many.into(), super::Relaxed); } }
    x4::c_api_function! { [] x4sown ways_lost(many: u32, in_turn: i32) = super::ways_lost(many, in_turn != 0) }
    x4::c_api_function! { [] x4sown zone_brings(named: u32, made: u32, left: u32, over: u32) =
    super::brings([named, made, left, over]) }
    x4::c_api_function! { [] x4sown zone_bare(key: u64, is_gone: i32) = super::bare(key, is_gone != 0) }
    x4::c_api_function! { [] x4sown zone_off(runtime: u64) -> i32 = super::is_off(runtime).into() }
}
