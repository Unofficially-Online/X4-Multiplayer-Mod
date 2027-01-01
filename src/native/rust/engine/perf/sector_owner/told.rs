//! What a script sees of a ship in a sector one PC works out for all: where it is and how it flies. That PC lets it fly as
//! its orders say. On the others it gets no orders, but it does not stand still either: X4's pathing pass goes over every
//! ship, so it flies on along its last way. A script from outside, a mission's or that of a ship elsewhere, would see
//! another world there on each PC, and do something else. So every PC keeps what was told last of each ship, and X4 gets
//! that when such a script asks.
//!
//! It is told four times, always the same on every PC: when the sector gets an owner, for then the world is; when a ship
//! comes into it, as X4 was asked to put it there (where X4 finds room is another place on each PC); when X4 makes or
//! finishes one there on every PC (`made`); and with each record of the owner's about the sector, which has it of every
//! ship that flies otherwise than told. The owner goes by its own record too. A ship no record speaks of has not moved.
//!
//! What its pilot is about goes the same way (`duties`), and the dock it was promised (`promised`); that of a player's ship
//! goes by itself besides, in the step it is promised, and so does the ship when it lands or starts (`landed`).
//!
//! WHAT LIES IN THE DOCKS OF A SHIP THAT COMES INTO A SECTOR comes along, with all that was told of it (`takes_along`).
//! Else nothing would be told of these ships until the owner's next record, half a minute: a script would see them as they
//! are, and one that has started from its carrier meanwhile did so on the owner's PC alone. READING; `sown_tv_along`
//! counts them.
//!
//! X4 works out every place a script asks for link by link, a ship's own in `Positional::GetLocalTransform`, and its speed
//! from `Positional::GetLocalVelocity`. Both take two things from the ship: what it hangs on, and its movement controller.
//! So they get a stand-in with what was told for both, and X4's own arithmetic does the rest: the same numbers as on the
//! other PCs, to the last bit.
//! X4 gives a ship its controller when it first flies. One a yard has just finished may have none yet: for X4 it lies in
//! the middle of what it hangs on then, at rest, and so it is told. Nothing was told of such a ship before: its owner let
//! it fly off while it stayed in its dock elsewhere, and the scripts of all PCs asked where it was (MEASURED in seven games:
//! `sown_hg_sum` never parted before the count of the untold ships had risen, q66-first and s65-fly in the same row, step
//! 1,220).
//!
//! A LASER TOWER THAT HAS JUST BEEN MADE lies in its ship's store on the PC that shows the bay's picture, and in the bay on
//! the others (`laid_out`). Each PC told its own scripts what it had: MEASURED in near32-shots, step 6,977, where
//! `sown_tv_made_sum` parted and `sown_tv_bare` was one more on that PC alone. So everybody is told that it rests in the middle
//! of its ship, as of a drone, until its owner's next record. `sown_tv_rises` counts them, alike on every PC. Not covered: the
//! drone that calls for help, which comes up the same way, but for its name.
//!
//! WHAT IS LEFT OF A SHIP IS SEEN WHERE IT WAS TOLD LAST. X4 says of a wreck that it is no ship (READING), so scripts saw a
//! dead ship as each PC had it. MEASURED in q88-first: a faction's patrol compares the nearest enemy it noted before with
//! the others, and in four steps from 2,917 to 5,093 that one was another way off on each PC and had not been taken for a
//! ship here. The owner's next record of the sector says how a wreck drifts, by a formula that goes for every PC, and names
//! it (`ENDS`): from then on everybody sees it as it is, one on a tug's rope as a ship, where it is told (`on_ropes`). `sown_tv_dead` counts
//! such looks and `sown_tv_ended` the wrecks named, both equal on every PC. Not covered: when a wreck was attacked last
//! (`struck`), and a record that names one while its end is still on its way to another PC (`sown_tv_new`).
//!
//! The ship a player flies is told every other step, by itself (`flown`).
//!
//! `sown_tv_sum` is made of every look of the scripts that run on every PC, but for those of a search, which has its own sum
//! of what it finds (`searched`): equal on all PCs, or this does not do what it says. In no order: a search by the true owner
//! asks in the order of a list of X4's own, and the script gets what it finds sorted. MEASURED in hl07-loop, step 4,168: the
//! same 46 ships, each with the same flight, two of them at the end on one PC alone, and the sum was another one from there on.
//! `sown_tv_begun`, of how the ships flew when their sectors got an owner, tells whether the world was the same then.
//! `X4MP_SECTOR_TOLD=0` lets scripts see the ship as it is and counts all the same: the sums must part then.
//! A signal is heard at once, in the middle of the script that gives it. When a leader outside calls its wingmen in an owned
//! sector, their scripts run on the owner's PC within the leader's. They were taken for scripts of every PC there: they saw
//! the sector as it was told last, and were counted. MEASURED in s89-save: six escorts' looks on PC 2 alone in each of the
//! steps 1,987 and 2,482 (`sown_tv_sum`, `sown_lf_asked` 54|60); that a signal was the cause is READING. Now they see what
//! is here (`comes_home`), and `sown_tv_at_home`, each PC's own, counts them.
//! And X4 looks at more than the script asked for: when a hit lands on something of the player's, it goes for its combat
//! music over every contact of the player's radar, but only while this PC does not play that music yet. MEASURED in
//! near92-first: a fighter's hits on a laser tower of player 1's were the same on both PCs, and PC 2 alone looked, 40 times
//! in each of the steps 734 to 862; `sown_tv_sum` parted, the game did not by that. That is this PC's own (`for_ears`), and
//! `sown_tv_beside` counts it.
//! When a mission script lays a signal leak on a station (`BESIDES`), X4 asks where this PC's own player is, eight times each, and
//! that is such a look on the one PC whose player is in an owned sector. MEASURED (0549f, both logs): near49f-66 in 938 and
//! docks49-own1-ways in 1,296, each time 24 looks more on PC 1 and no other question unlike, and from there on the sum said nothing
//! any more. All looks of these two scripts go to `sown_tv_beside`, on every PC; what they see stays as it was.
//! SO DO THOSE OF THE SCRIPTS THAT PUT PEOPLE INTO ROOMS (`ROOMS`). MEASURED (board57b-ways, 0557b, every question of 5,420
//! steps of both PCs): in 819 the infrastructure office's looked twice at player 1's ship on PC 1 and not at all on PC 2, in
//! 2,743 the brig's and the crew's quarters' twice each on PC 1 and five times each on PC 2, while all their own questions
//! had the same answers on both. That X4 asks there where this PC's own player is, is READING of the likeness alone.
//! AND THOSE OF THE COURSE ON A PLAYER'S MAP (`COURSE`), which each PC has for its own player and asks once a second how far they
//! still have to go. MEASURED (s4-0557b-03-far3, three players): from 4,641 on, when player 2's autopilot went on, the sum was
//! unlike in 184 rows, and in those alone that script had asked otherwise on one PC (`sown_lk_courses`); in the 137 others
//! both were alike.
//! WHAT THAT COSTS: the scripts of rooms and of the course are set apart by their file, not by their whole name. Should one of
//! them ever see a ship fly otherwise on one PC and do something else for it, `sown_tv_sum` stays alike, and a test's log has no
//! line of that look either (found by share-audit, 29 Dec). What they ask themselves is counted and named as before.
//! SO DO THOSE OF OUR OWN WATCH OVER A TEST'S BATTLE (X4LAN_UiReplay.HostileWatch, tools/dev/native_gate_ui_replay.xml), which a
//! player's game does not have: it asks how far a raider is off only when what that one's pilot does has changed since the last
//! second, and in an owned sector the pilot of a copy does nothing of his own. MEASURED (s2-0552h-07-battle3, 0552h, three
//! players): 16,581, 8,454 and 5,569 lines of it, and the sum unlike from 1,040 on, the first steps of the battle, to the end. That
//! these were the looks is INFERENCE.
//! Not covered: a place X4 has worked out for the picture and keeps (`Component::GetWorldTransform`), which some of a
//! script's questions take, and whatever else a script asks for (counted by `looks` and `news`). A ship that
//! hangs on something else since is asked along the new way (`sown_tv_moved`), but for what `hangs` answers, and one that is
//! still being built, or that this PC alone has made, is seen as it is (`sown_tv_new`).
use core::ffi::CStr;
use core::ops::Range;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, navigation_controller, player, positional, thread_state};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, Answer, CodePage, Entry, Site, StubBytes, UnwindOp};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, net, os, registry, tls};

use super::events::count;
use super::lasts::Lasts;
use super::spent::First;
use super::values::Reader;
use super::{
    Decides, asks, attention, budgets, built, decides, duties, errands, flown, fronts, hauls, hurt, jams,
    kids, laid_out, landed, launched, leave, local, looks, might, newborn, on_ropes, pieces, pilot, promised,
    props, roads, searched, spaces, spent, stock, struck, supplied, takers, tows, worn, zones,
};
use crate::determinism::scripts::md::script_rng::{self, Running};

/// The switch: only 0 is off.
const SWITCH: &CStr = c"X4MP_SECTOR_TOLD";
/// Ships of sectors with an owner kept at most.
pub(super) const SHIPS: usize = 1 << 16;
/// So many places are looked at for one.
const PROBES: usize = 32;
/// Ships of one sector in one record, at most; the others wait for the next one.
const READ_MAX: usize = 1 << 14;
/// Stand-ins in use at one time, at most: X4 asks for the next link while it works out one.
const NESTED: usize = 32;
/// The line of answers that says how the ships fly the scripts of every PC looked at: no property has this number.
const FLIES: u32 = 0x4000;
/// In a record in the place of a pilot's duty: this was a ship, and from now on everybody sees it as it is.
const ENDS: u32 = u32::MAX;
/// The same for a thing that is no ship and hangs on a tug's rope (`on_ropes`).
const ROPED: u32 = ENDS - 1;
/// `component::CREATION_MODE` of a wreck.
const WRECK: u32 = 1;
/// The random word's domain of `SUM`, "X4LTOLDV".
const DOMAIN: u64 = 0x5834_4c54_4f4c_4456;

/// How a ship flies, and what its pilot is about.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub(super) struct Flight {
    /// Where it is on what it hangs on: its place, then the turned rows.
    pub(super) pose: [f32; 16],
    /// Its speed, then how it turns.
    pub(super) speed: [f32; 8],
    /// The runtime ID of what it hangs on.
    pub(super) parent: u64,
    /// What its pilot is about (`duties`), 0: nothing.
    pub(super) duty: u32,
    /// The dock it was promised (`promised`), 0: none: its runtime ID, in a record its portable key.
    pub(super) dock: u64,
}

impl Flight {
    /// Nothing is told.
    const NONE: Self = Self { pose: [0.0; 16], speed: [0.0; 8], parent: 0, duty: 0, dock: 0 };
    /// In the middle of something and not turned.
    pub(super) const MIDDLE: [f32; 16] = {
        let mut pose = [0.0; 16];
        [pose[4], pose[9], pose[14]] = [1.0; 3];
        pose
    };

    /// All its numbers, as they are.
    fn words(&self) -> impl Iterator<Item = u32> + '_ {
        self.pose.iter().chain(&self.speed).map(|own| own.to_bits())
    }
}

/// What a record says of a ship: the portable keys of it and of what it hangs on, how it flies, and its pilot's duty.
const TOLD_BYTES: usize = 2 * size_of::<u64>() + 25 * size_of::<u32>();
/// In that duty: the key of the dock it was promised comes behind it. Few ships have one, so the others need no room for it.
const HAS_DOCK: u32 = 1 << 31;

/// Write that of `ships` into `room`, their count first; its bytes, None: no room.
pub(super) fn pack(room: &mut [u8], ships: impl Iterator<Item = ([u64; 2], Flight)>) -> Option<usize> {
    let (count, mut rest) = room.split_first_chunk_mut()?;
    let mut told = 0u32;
    let mut bytes = count.len();
    for (keys, flight) in ships {
        let has_dock = flight.dock != 0 && flight.duty < ROPED;
        let (own, behind) = rest.split_at_mut_checked(TOLD_BYTES)?;
        let (to_keys, to_words) = own.split_at_mut(size_of_val(&keys));
        for (to, own) in to_keys.chunks_exact_mut(size_of::<u64>()).zip(keys) {
            to.copy_from_slice(&own.to_le_bytes());
        }
        let duty = match flight.duty {
            own @ (ENDS | ROPED) => own,
            duty if has_dock => duty | HAS_DOCK,
            duty => duty & !HAS_DOCK, // else the ships behind it would be read from the wrong place
        };
        for (to, own) in to_words.chunks_exact_mut(size_of::<u32>()).zip(flight.words().chain([duty])) {
            to.copy_from_slice(&own.to_le_bytes());
        }
        rest = behind;
        bytes += TOLD_BYTES;
        if has_dock {
            let (dock, behind) = rest.split_first_chunk_mut()?;
            *dock = flight.dock.to_le_bytes();
            rest = behind;
            bytes += size_of::<u64>();
        }
        told += 1;
    }
    *count = told.to_le_bytes();
    Some(bytes)
}

/// What `pack` wrote at the beginning of `bytes`, without the count, and what comes behind it; None: it is cut short.
pub(super) fn split(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut from = Reader(bytes);
    let count = from.word()?;
    let ships = from.0;
    for _ in 0..count {
        next_ship(&mut from)?;
    }
    ships.split_at_checked(ships.len() - from.0.len())
}

/// The next ship of a record: the keys, and how it flies but for what it hangs on. Its dock is a key still.
fn next_ship(from: &mut Reader<'_>) -> Option<([u64; 2], Flight)> {
    let keys = [from.long()?, from.long()?];
    let mut flight = Flight::NONE;
    for to in flight.pose.iter_mut().chain(&mut flight.speed) {
        *to = f32::from_bits(from.word()?);
    }
    flight.duty = from.word()?;
    if flight.duty < ROPED && flight.duty & HAS_DOCK != 0 {
        flight.duty ^= HAS_DOCK;
        flight.dock = from.long()?;
    }
    Some((keys, flight))
}

/// What a record says of a sector, one after the other: of the ships (`split`), of the modules (`worn`), of what was
/// attacked (`struck`), of some ships' orders (`errands`), of what is not whole (`hurt`), of how many trades ships have (`hauls`)
/// and of what weapons do (`might`).
pub(super) type Parts<'a> = [&'a [u8]; 7];

/// A sector's part of a record, and what comes behind it.
pub(super) fn parts(bytes: &[u8]) -> Option<(Parts<'_>, &[u8])> {
    let (ships, rest) = split(bytes)?;
    let (modules, rest) = worn::split(rest)?;
    let (attacked, rest) = struck::split(rest)?;
    let (orders, rest) = errands::split(rest)?;
    let (left, rest) = hurt::split(rest)?;
    let (trades, rest) = hauls::split(rest)?;
    let (weapons, rest) = might::split(rest)?;
    Some(([ships, modules, attacked, orders, left, trades, weapons], rest))
}

/// The ships in what `split` found (`next_ship`).
pub(super) fn unpack(told: &[u8]) -> impl Iterator<Item = ([u64; 2], Flight)> + '_ {
    let mut from = Reader(told);
    core::iter::from_fn(move || next_ship(&mut from))
}

/// One ship.
struct Ship {
    /// Its runtime ID; 0: the place is free.
    runtime: Cell<u64>,
    /// How it flies for everybody.
    told: Cell<Flight>,
}

/// The ships of the sectors with an owner.
pub(super) struct Ships<const N: usize> {
    /// By the runtime ID, in the first free one of some places.
    all: [Ship; N],
    /// The sector each was told with; 0: nothing is told of it.
    sectors: [Cell<u64>; N],
    /// The runtime ID of what each hangs on for everybody; 0: nothing is told of it.
    hangs: [Cell<u64>; N],
    /// By the runtime ID of what they hang on: the first of the places whose ships do, and one more; 0: none.
    firsts: [Cell<usize>; N],
    /// The next such place behind each, in the same way.
    nexts: [Cell<usize>; N],
    /// Who goes through all ships again and again (`part`) has no use for the one that has this place now.
    passed: [Cell<bool>; N],
}

impl<const N: usize> Ships<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            all: [const { Ship { runtime: Cell::new(0), told: Cell::new(Flight::NONE) } }; N],
            sectors: [const { Cell::new(0) }; N],
            hangs: [const { Cell::new(0) }; N],
            firsts: [const { Cell::new(0) }; N],
            nexts: [const { Cell::new(0) }; N],
            passed: [const { Cell::new(false) }; N],
        }
    }

    /// The places the ship `runtime` can have; 0 has none.
    fn places(&self, runtime: u64) -> impl Iterator<Item = usize> + use<N> {
        let first = lockstep::mix(runtime) as usize;
        (0..PROBES).filter(move |_| runtime != 0).map(move |i| first.wrapping_add(i) % N)
    }

    /// The ships of the sector `sector`.
    fn all_in(&self, sector: u64) -> impl Iterator<Item = u64> + '_ {
        let own =
            self.sectors.iter().zip(&self.all).filter(move |(own, _)| sector != 0 && own.get() == sector);
        own.map(|(_, ship)| ship.runtime.get())
    }

    /// The place it has.
    fn place(&self, runtime: u64) -> Option<usize> {
        self.places(runtime).find(|&at| self.all[at].runtime.get() == runtime)
    }

    /// From now on it is in the sector `sector` and flies so for everybody. False: there is no room for it; `is_gone`: the
    /// ship with this runtime ID needs none any longer.
    pub(super) fn tell(
        &self,
        runtime: u64,
        sector: u64,
        flight: Flight,
        is_gone: impl Fn(u64) -> bool,
    ) -> bool {
        let is_free = |&at: &usize| self.sectors[at].get() == 0;
        let is_left = |&at: &usize| is_gone(self.all[at].runtime.get());
        let own = self.place(runtime).or_else(|| self.places(runtime).find(is_free));
        let Some(at) = own.or_else(|| self.places(runtime).find(is_left)) else {
            return false;
        };
        if self.all[at].runtime.get() != runtime {
            self.passed[at].set(false);
        }
        self.all[at].runtime.set(runtime);
        self.all[at].told.set(flight);
        self.sectors[at].set(sector);
        self.hang(at, flight.parent);
        true
    }

    /// The places and the runtime IDs of the ships in sectors that `is_own` says yes to: the part `at` of `parts`. One that was
    /// passed over (`passes`) is among them only in one `round` out of so many, each in another one.
    pub(super) fn part(
        &self,
        [at, parts]: [u64; 2],
        [round, rounds]: [u64; 2],
        is_own: impl Fn(u64) -> bool,
    ) -> impl Iterator<Item = (usize, u64)> {
        let from = |at: u64| N * at as usize / parts as usize;
        let is_due = move |at: usize| !self.passed[at].get() || (at as u64 + round).is_multiple_of(rounds);
        let is_met = move |&at: &usize| {
            let sector = self.sectors[at].get();
            sector != 0 && is_due(at) && is_own(sector)
        };
        (from(at)..from(at + 1)).filter(is_met).map(move |at| (at, self.all[at].runtime.get()))
    }

    /// Whether the ship that has the place `at` now `is_passed` over by who goes through all of them.
    pub(super) fn passes(&self, at: usize, is_passed: bool) {
        self.passed[at].set(is_passed);
    }

    /// Where the list begins that has the ships which hang on `parent`.
    fn first(&self, parent: u64) -> &Cell<usize> {
        &self.firsts[lockstep::mix(parent) as usize % N]
    }

    /// The ship with the place `at` hangs on `parent` from now on; 0: nothing is told of it.
    fn hang(&self, at: usize, parent: u64) {
        let before = self.hangs[at].get();
        if before == parent {
            return;
        }
        self.hangs[at].set(parent);
        if before != 0 {
            let mut link = self.first(before);
            while let Some(other) = link.get().checked_sub(1) {
                if other == at {
                    link.set(self.nexts[at].get());
                    break;
                }
                link = &self.nexts[other];
            }
        }
        if parent != 0 {
            let first = self.first(parent);
            self.nexts[at].set(first.get());
            first.set(at + 1);
        }
    }

    /// The places of the ships that hang on `parent` for everybody. One may be dropped while they are gone through.
    fn on(&self, parent: u64) -> impl Iterator<Item = usize> + '_ {
        let place = |link: &Cell<usize>| link.get().checked_sub(1);
        let all = core::iter::successors(place(self.first(parent)), move |&at| place(&self.nexts[at]));
        all.filter(move |&at| parent != 0 && self.hangs[at].get() == parent)
    }

    /// The runtime IDs of the ships that hang on `parent` for everybody, of the sector `sector`.
    pub(super) fn all_on(&self, parent: u64, sector: u64) -> impl Iterator<Item = u64> + '_ {
        let all = self.on(parent).filter(move |&at| self.sectors[at].get() == sector);
        all.map(move |at| self.all[at].runtime.get())
    }

    /// How the ship `runtime`, which is in the sector `sector`, flies for everybody; None: that was not told with it.
    pub(super) fn of(&self, runtime: u64, sector: u64) -> Option<Flight> {
        let at = self.place(runtime)?;
        (sector != 0 && self.sectors[at].get() == sector).then(|| self.all[at].told.get())
    }

    /// Something is told of the ship `runtime`, in whichever sector.
    pub(super) fn has(&self, runtime: u64) -> bool {
        self.place(runtime).is_some_and(|at| self.sectors[at].get() != 0)
    }

    /// The runtime IDs of the ships of the sector `sector` that the dock `dock` is promised to for everybody.
    pub(super) fn promised_to(&self, dock: u64, sector: u64) -> impl Iterator<Item = u64> + '_ {
        let there = self.sectors.iter().zip(&self.all).filter(move |(own, _)| own.get() == sector);
        let all = there.filter(move |(_, ship)| dock != 0 && ship.told.get().dock == dock);
        all.map(|(_, ship)| ship.runtime.get())
    }

    /// Some ship hangs on `parent` for everybody. One that `is_gone` does not, and nothing is told of it any longer.
    pub(super) fn hung_on(&self, parent: u64, is_gone: impl Fn(u64) -> bool) -> bool {
        self.on(parent).any(|at| {
            let gone = is_gone(self.all[at].runtime.get());
            if gone {
                self.drop_at(at);
            }
            !gone
        })
    }

    /// Nothing is told of the ship with the place `at` any longer.
    fn drop_at(&self, at: usize) {
        self.sectors[at].set(0);
        self.hang(at, 0);
    }

    /// The ship `runtime` is in no sector with an owner any longer.
    pub(super) fn left(&self, runtime: u64) {
        if let Some(at) = self.place(runtime) {
            self.drop_at(at);
        }
    }

    /// Nothing of the sector `sector` is told any longer.
    pub(super) fn forget(&self, sector: u64) {
        (0..N).filter(|&at| self.sectors[at].get() == sector).for_each(|at| self.drop_at(at));
    }

    /// No ship is here.
    fn clear(&self) {
        self.all.iter().for_each(|own| own.runtime.set(0));
        (0..N).for_each(|at| self.drop_at(at));
    }
}

/// This session's.
static KEPT: Ships<SHIPS> = Ships::new();
/// What the owner has read of a sector for its next record: the runtime IDs of the ships that fly otherwise than told,
static READ: [Cell<(u64, Flight)>; READ_MAX] = [const { Cell::new((0, Flight::NONE)) }; READ_MAX];
/// how many,
static READ_COUNT: AtomicUsize = AtomicUsize::new(0);
/// and whether what is read now is for a record.
static IS_FOR_RECORD: AtomicBool = AtomicBool::new(false);
/// Another PC may decide otherwise than what this one works out: a script from outside runs. The two places in X4's code
/// ask for it on every thread, so it says yes only while such a script does.
static OUTSIDE: AtomicBool = AtomicBool::new(false);
/// The switch says so.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// The scope of that script, 0: none, and whether every PC runs it.
static SCOPE: Cell<(usize, bool)> = Cell::new((0, false));
/// The scope of a script of this PC's own sectors that began within such a one, 0: none, and what `SCOPE` was. X4 delivers
/// a signal at once: a leader outside calls its wingmen in an owned sector, and their scripts run in the middle of its own.
/// They are this PC's all the same, and see what is here.
static WITHIN: Cell<(usize, (usize, bool))> = Cell::new((0, (0, false)));

/// X4 looks for something that only a PC with somebody near, or without, has to do in the script at work (`unnoted`).
static UNNOTED: Cell<bool> = Cell::new(false);

/// Scripts of this PC's own sectors that ran within one that is not.
static AT_HOME: AtomicU64 = AtomicU64::new(0);
/// What X4 did for this PC's ears alone in the middle of a script every PC runs.
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// The ship X4 is to see as everybody has it while a thing comes out of it, and how it flies,
static LAYS: Cell<(usize, Flight)> = Cell::new((0, Flight::NONE));
/// and the thread that asks; 0: none does.
static LAYS_BY: AtomicU32 = AtomicU32::new(0);
/// Ships that were told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Looks that got what was told.
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// Of these, those at a ship that hangs on something else since.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Looks at a ship nothing was told of.
static NEW: AtomicU64 = AtomicU64::new(0);
/// Looks of scripts every PC runs at a wreck, which got where the ship was told last,
static DEAD: AtomicU64 = AtomicU64::new(0);
/// and wrecks a record named, seen as they are since: both the same on every PC.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Ships that came into a sector in the dock of another one: the same on every PC.
static ALONG: AtomicU64 = AtomicU64::new(0);
/// Ships made or finished on every PC, as they were then,
static MADE: AtomicU64 = AtomicU64::new(0);
/// a number made of how they were, in no order, the same on every PC,
static MADE_SUM: AtomicU64 = AtomicU64::new(0);
/// and those of them only this PC knows by name: nothing is told of them.
static UNMOVED: AtomicU64 = AtomicU64::new(0);
/// The last of `MADE`: the step, the ship, what it hangs on, and how it was told (`marks`; `sown_tv_last`).
static LAST: Lasts<4, 16> = Lasts::new();
/// Every PC: ships that are built, told by what their owner said they lie in (`lies_in`),
static PLACED: AtomicU64 = AtomicU64::new(0);
/// and a number made of them, in no order: the same on every PC.
static PLACED_SUM: AtomicU64 = AtomicU64::new(0);
/// Every PC: ships whose build is over and of which nobody said what they lie in: each PC tells its own scripts what it has
/// itself (`made`). The same on every PC; none is expected,
static UNPLACED: AtomicU64 = AtomicU64::new(0);
/// and the last of them.
static UNPLACED_SHIP: AtomicU64 = AtomicU64::new(0);
/// This PC's own: ships in building that do not say what they hang on, told by the dock that has them,
static BY_DOCK: AtomicU64 = AtomicU64::new(0);
/// and those no dock of their yard has.
static NO_DOCK: AtomicU64 = AtomicU64::new(0);
/// Every PC: ships told as they were without a movement controller.
static BARE: AtomicU64 = AtomicU64::new(0);
/// Every PC: laser towers that were to come up from a ship when they were made. The same on every PC.
static RISES: AtomicU64 = AtomicU64::new(0);
/// Ships a record of the owner's could not name: another PC would not know what they hang on.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Ships a record named that are not in its sector here,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// and those that hang on something this PC does not have: they are seen as they are here.
static NOTHING_THERE: AtomicU64 = AtomicU64::new(0);
/// Every PC: a number made of how each ship flew when its sector got an owner, in no order.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// Looks that asked for more than the told place, and got it as it is on this PC.
static AS_IS: AtomicU64 = AtomicU64::new(0);
/// Questions what a ship hangs on while that is gone here.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Ships there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Every PC: the looks of scripts all of them run, at ships of a sector with an owner,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and one number made of them, in no order.
static SUM: AtomicU64 = AtomicU64::new(0);

/// X4's two questions to a movement controller, `GetTransform` and `GetVelocity`: the controller, where the answer goes,
/// the game time, 1: put it there, 0: add it to what is there, and something the second passes on.
type AskFn = extern "C" fn(usize, usize, f64, u8, usize);
/// The first one's place in its table,
const PLACE: usize = 6;
/// and the second's.
const SPEED: usize = 7;
/// The places in a stand-in's table: all X4 can ask a controller for.
const QUESTIONS: usize = 71;

/// A movement controller that knows one flight.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Controller {
    /// Its table.
    table: usize,
    /// The ship's real one.
    real: usize,
    /// What it answers.
    flight: Flight,
}

/// Words of a ship up to its movement controller, and one more.
const WORDS: usize = positional::MOVEMENT_CONTROLLER / 8 + 2;

/// A ship as those two functions of X4 know it.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct StandIn {
    /// Up to its movement controller, in words.
    words: [usize; WORDS],
    /// It.
    controller: Controller,
}

/// The stand-ins, one after the other.
static STAND_INS: [Cell<StandIn>; NESTED] = [const {
    Cell::new(StandIn {
        words: [0; WORDS],
        controller: Controller { table: 0, real: 0, flight: Flight::NONE },
    })
}; NESTED];
/// The next one's number.
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// Their controllers' table.
static TABLE: [Cell<usize>; QUESTIONS] = [const { Cell::new(0) }; QUESTIONS];

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    READ_COUNT.store(0, Relaxed);
    BEGUN.store(0, Relaxed);
    OUTSIDE.store(false, Relaxed);
    SCOPE.set((0, false));
    WITHIN.set((0, (0, false)));
    AT_HOME.store(0, Relaxed);
    BESIDE.store(0, Relaxed);
    SUM.store(0, Relaxed);
    ALL.store(0, Relaxed);
    MADE_SUM.store(0, Relaxed);
    RISES.store(0, Relaxed);
    ALONG.store(0, Relaxed);
    DEAD.store(0, Relaxed);
    ENDED.store(0, Relaxed);
    LAST.clear();
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// Ask the movement controller `controller` the question `which`; the answer goes to `to`.
fn ask(controller: usize, which: usize, to: usize, put: u8, more: usize) {
    let block = tls::x4_block();
    if block.is_null() {
        return;
    }
    let now = block.offset(thread_state::GAME_TIME).load_plain::<f64>();
    let table = Address::new(controller).load_plain::<Address>();
    if let Some(ask) = table.offset(which * 8).load_plain::<Address>().as_c_fn::<AskFn>() {
        ask(controller, to, now, put, more);
    }
}

/// How the ship at `object` flies on this PC; None: it hangs on nothing.
pub(super) fn flight_of(object: Address) -> Option<Flight> {
    let controller = object.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    let parent = object.offset(component::PARENT.offset).load_plain::<Address>();
    if parent.is_null() {
        return None;
    }
    let parent = runtime_of(parent);
    if controller.is_null() {
        return Some(Flight { pose: Flight::MIDDLE, parent, ..Flight::NONE });
    }
    Some(moved_by(controller.value(), parent))
}

/// How something on `parent` (its runtime ID) flies now that the movement controller `controller` moves.
pub(super) fn moved_by(controller: usize, parent: u64) -> Flight {
    let mut flight = Flight { pose: Flight::MIDDLE, parent, ..Flight::NONE };
    ask(controller, PLACE, flight.pose.as_mut_ptr().expose_provenance(), 1, 0);
    ask(controller, SPEED, flight.speed.as_mut_ptr().expose_provenance(), 1, 0);
    flight
}

/// How a ship is told that has just been made: as it is `here`, or at rest in the middle of the one with the runtime ID
/// `from`, when it is to come up from that.
pub(super) fn begins(from: Option<u64>, here: impl FnOnce() -> Option<Flight>) -> Option<Flight> {
    from.map(|ship| docked(None, ship)).or_else(here)
}

/// The same with what its pilot is about, and the dock it was promised, on this PC.
fn manned(ship: Address) -> Option<Flight> {
    flight_of(ship).map(|flight| Flight { duty: duties::here(ship), dock: promised::here(ship), ..flight })
}

/// The runtime ID of what the ship at `ship` hangs on here; None: nothing.
fn parent_of(ship: Address) -> Option<u64> {
    let parent = ship.offset(component::PARENT.offset).load_plain::<Address>();
    (!parent.is_null()).then(|| runtime_of(parent))
}

/// The runtime ID of the object at `object`.
pub(super) fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The owner begins to read a sector; `for_record`: a record tells the others what it finds.
pub(super) fn begin_read(for_record: bool) {
    READ_COUNT.store(0, Relaxed);
    IS_FOR_RECORD.store(for_record, Relaxed);
    worn::begin_read();
    struck::begin_read();
    errands::begin_read();
    hurt::begin_read();
    hauls::begin_read();
    might::begin_read();
}

/// The owner of the sector `sector`, right after a step: it has read the object at `object` for the others.
fn read(sector: u64, object: usize) {
    let own = Address::new(object);
    let is_wanted = object != 0 && IS_FOR_RECORD.load(Relaxed) && decides(sector) == Decides::Here;
    if !is_wanted {
        return;
    }
    struck::read(sector, own);
    hurt::read(sector, own);
    might::read(sector, own);
    let runtime = runtime_of(own);
    if !pilot::is_ship(own) {
        let told = KEPT.of(runtime, sector);
        if on_ropes::is_load(own) {
            // What everybody was told of it, but when this PC alone knows that it is on a rope.
            let is_news = |flight: &Flight| told != Some(*flight) || on_ropes::is_waiting(runtime);
            if let Some(flight) = flight_of(own).filter(is_news) {
                note_read(runtime, Flight { duty: ROPED, ..flight });
            }
        } else if let Some(flight) = told.filter(|_| is_left(own)).and_then(|_| flight_of(own)) {
            note_read(runtime, Flight { duty: ENDS, ..flight });
        }
        supplied::read(sector, own);
        return worn::read(sector, own);
    }
    supplied::read(sector, own);
    errands::read(sector, own, runtime);
    hauls::read(sector, own, runtime);
    if let Some(flight) = manned(own).filter(|&flight| KEPT.of(runtime, sector) != Some(flight)) {
        note_read(runtime, flight);
    }
}

/// The owner's next record says `flight` of the ship with this runtime ID.
fn note_read(runtime: u64, flight: Flight) {
    let at = READ_COUNT.load(Relaxed);
    let Some(place) = READ.get(at) else {
        return count(&FULL);
    };
    place.set((runtime, flight));
    READ_COUNT.store(at + 1, Relaxed);
}

/// How many things are read so far: ships, modules, what was attacked, orders, what is not whole, trades, what weapons do.
fn counts() -> [&'static AtomicUsize; 7] {
    let [orders, trades, weapons] = [&errands::READ_COUNT, &hauls::READ_COUNT, &might::READ_COUNT];
    [&READ_COUNT, &worn::READ_COUNT, &struck::READ_COUNT, orders, &hurt::READ_COUNT, trades, weapons]
}

/// The owner: how the ships of the sector that is read fly, how worn its modules are, what was attacked, what some ships are
/// ordered to do, what is not whole, how many trades ships have and what weapons do, into `room` for its record. Its bytes,
/// None: no room.
pub(super) fn write(room: &mut [u8]) -> Option<usize> {
    write_some(counts().map(|count| 0..count.swap(0, Relaxed)), room)
}

/// The owner: `read` reads a few things for a record of their own, while a sector may be half read for its turn, and leaves so
/// many bytes in `room`. Behind them goes what is told of these things, as `write` has it. All the bytes, None: no room.
pub(super) fn beside(room: &mut [u8], read: impl FnOnce(&mut [u8]) -> Option<usize>) -> Option<usize> {
    let before = counts().map(|count| count.load(Relaxed));
    let was_for_record = IS_FOR_RECORD.swap(true, Relaxed);
    let bytes = read(room);
    IS_FOR_RECORD.store(was_for_record, Relaxed);
    let after = counts();
    let own = core::array::from_fn(|at| before[at]..after[at].swap(before[at], Relaxed));
    let bytes = bytes?;
    Some(bytes + write_some(own, room.get_mut(bytes..)?)?)
}

/// See `write`: of what is read those in these places.
fn write_some(read: [Range<usize>; 7], room: &mut [u8]) -> Option<usize> {
    let [ships, modules, attacked, orders, left, trades, weapons] = read;
    let read = READ.get(ships)?.iter().map(Cell::get);
    let named = read.filter_map(|(runtime, flight)| {
        let keys = leave::key_told(runtime).zip(leave::key_told(flight.parent));
        if keys.is_none() {
            count(&NAMELESS);
        }
        // A dock the others do not have is none for them, nor for the owner's own scripts from outside.
        let dock = Some(flight.dock).filter(|&dock| dock != 0).and_then(leave::key_told).unwrap_or(0);
        keys.map(|(ship, parent)| ([ship, parent], Flight { dock, ..flight }))
    });
    let ships = pack(room, named)?;
    let bytes = ships + worn::write(modules, room.get_mut(ships..)?)?;
    let bytes = bytes + struck::write(attacked, room.get_mut(bytes..)?)?;
    let bytes = bytes + errands::write(orders, room.get_mut(bytes..)?)?;
    let bytes = bytes + hurt::write(left, room.get_mut(bytes..)?)?;
    let bytes = bytes + hauls::write(trades, room.get_mut(bytes..)?)?;
    Some(bytes + might::write(weapons, room.get_mut(bytes..)?)?)
}

/// The object with this runtime ID is not there any longer.
fn is_gone(runtime: u64) -> bool {
    registry::find(runtime).is_none()
}

/// Every PC: the ship `runtime`, in the sector `sector` with an owner, flies so for all scripts from outside.
fn keep(runtime: u64, sector: u64, flight: Flight) {
    let is_told = KEPT.tell(runtime, sector, flight, is_gone);
    count(if is_told { &TOLD } else { &FULL });
    promised::watch(runtime, sector);
}

/// Every PC in the same step: the thing at `own`, which is no ship and hangs on a tug's rope in the sector `sector` with an owner,
/// flies so for all scripts from outside from now on.
fn keep_load(own: Address, sector: u64, flight: Flight) {
    let (runtime, flight) = (runtime_of(own), Flight { duty: 0, dock: 0, ..flight });
    if !KEPT.tell(runtime, sector, flight, is_gone) {
        return count(&FULL);
    }
    on_ropes::is_told(own, mark(leave::key_by_all(runtime).unwrap_or(0), &flight));
}

/// This PC alone has the thing `runtime` in the sector `sector` with an owner on a rope, and nobody was told of it: for the scripts of
/// every PC it stays as `flight` says (`on_ropes`). False: something is told, or there is no room.
pub(super) fn waits(runtime: u64, sector: u64, flight: Flight) -> bool {
    KEPT.of(runtime, sector).is_none() && KEPT.tell(runtime, sector, flight, is_gone)
}

/// The sector the ship `runtime` was told with, and the runtime ID of the dock it was promised for everybody, 0: none. None:
/// nothing is told of it.
pub(super) fn dock_of(runtime: u64) -> Option<(u64, u64)> {
    let at = KEPT.place(runtime)?;
    let sector = KEPT.sectors[at].get();
    (sector != 0).then(|| (sector, KEPT.all[at].told.get().dock))
}

/// Every PC in the same step: the ship at `ship`, in the sector `sector` with an owner, was promised the dock with the runtime
/// ID `dock`, 0: none. False: nothing is told of it there.
pub(super) fn promises(ship: Address, sector: u64, dock: u64) -> bool {
    let runtime = runtime_of(ship);
    let told = KEPT.of(runtime, sector);
    if let Some(told) = told {
        keep(runtime, sector, Flight { dock, ..told });
    }
    told.is_some()
}

/// The runtime IDs in `many` places of the table of all ships that are told, from the place `from` on.
pub(super) fn some(from: usize, many: usize) -> impl Iterator<Item = u64> {
    let all = (0..many).map(move |at| from.wrapping_add(at) % SHIPS);
    all.filter(|&at| KEPT.sectors[at].get() != 0).map(|at| KEPT.all[at].runtime.get())
}

/// See `some`: of those in the sectors `is_one` says to.
pub(super) fn some_in(from: usize, many: usize, is_one: impl Fn(u64) -> bool) -> impl Iterator<Item = u64> {
    let all = (0..many).map(move |at| from.wrapping_add(at) % SHIPS);
    let is_there = move |sector: u64| sector != 0 && is_one(sector);
    all.filter(move |&at| is_there(KEPT.sectors[at].get())).map(|at| KEPT.all[at].runtime.get())
}

/// The live ship `ship` of this PC's sector hangs on what the others were told: they know that it is docked there.
pub(super) fn hangs_as_told(ship: Address) -> bool {
    let parent = ship.offset(component::PARENT.offset).load_plain::<Address>();
    let told = KEPT.of(runtime_of(ship), local::sector_key(ship.value()));
    !parent.is_null() && told.is_some_and(|told| told.parent == runtime_of(parent))
}

/// Every PC, the owner too: its record of the sector `sector` is done here, and says `told` of the ships, `modules` of the
/// modules, `attacked` of what was attacked, `orders` of some ships' orders, `left` of what is not whole, `trades` of how
/// many ships have and `weapons` of what those do (`parts`). A ship that has left the sector since was told anew when it did.
pub(super) fn tell(sector: u64, [told, modules, attacked, orders, left, trades, weapons]: Parts<'_>) {
    if decides(sector) == Decides::Everyone {
        return;
    }
    worn::tell(sector, modules);
    struck::tell(sector, attacked);
    errands::tell(sector, orders);
    hurt::tell(sector, left);
    hauls::tell(sector, trades);
    might::tell(sector, weapons);
    for ([ship, parent], flight) in unpack(told) {
        let own = leave::here(ship).filter(|own| local::sector_key(own.value()) == sector);
        let Some(own) = own else {
            count(&ELSEWHERE);
            continue;
        };
        let parent = leave::runtime_of(parent);
        if parent == 0 || is_gone(parent) {
            count(&NOTHING_THERE);
        }
        let runtime = runtime_of(own);
        if flight.duty == ENDS {
            KEPT.left(runtime);
            on_ropes::is_free(own, sector);
            count(&ENDED);
            continue;
        }
        if flight.duty == ROPED {
            keep_load(own, sector, Flight { parent, ..flight });
            continue;
        }
        let (duty, dock) = (flight.duty, leave::runtime_of(flight.dock));
        // How a ship flies that a player flies was told since (`flown`), but not what its pilot is about; the dock of a
        // player's ship was told by itself (`promised`), and so was that it landed or started (`landed`).
        let before = KEPT.of(runtime, sector);
        let dock = before.filter(|_| promised::is_newer(ship, sector)).map_or(dock, |told| told.dock);
        let is_older = |told: &Flight| landed::is_older(ship, sector, told.parent, parent);
        let newer = before.filter(|told| flown::is_newer(ship, sector) || is_older(told));
        keep(runtime, sector, Flight { duty, dock, ..newer.unwrap_or(Flight { parent, ..flight }) });
    }
}

/// Every PC in the same step: the ship at `ship`, in the sector `sector` with an owner, flies so from now on; its pilot is
/// about what was told last, and its dock is that one.
pub(super) fn flies(ship: Address, sector: u64, flight: Flight) {
    let runtime = runtime_of(ship);
    let (duty, dock) = KEPT.of(runtime, sector).map_or((0, 0), |told| (told.duty, told.dock));
    keep(runtime, sector, Flight { duty, dock, ..flight });
}

/// A ship with a pilot of the sector `sector`, for a test: its runtime ID.
pub(super) fn some_ship(sector: u64) -> Option<u64> {
    let has_pilot = |runtime: &u64| ship_of(*runtime).and_then(pilot::of).is_some();
    KEPT.all_in(sector).find(has_pilot)
}

/// Another one for each `time`.
pub(super) fn a_ship(sector: u64, time: usize) -> Option<u64> {
    let has_pilot = |runtime: &u64| ship_of(*runtime).and_then(pilot::of).is_some();
    let all = || KEPT.all_in(sector).filter(has_pilot);
    all().nth(time % all().count().max(1))
}

/// The ships told of in the sectors with an owner that `is_own` says yes to (`Ships::part`).
pub(super) fn part_of(
    part: [u64; 2],
    round: [u64; 2],
    is_own: impl Fn(u64) -> bool,
) -> impl Iterator<Item = (usize, u64)> {
    KEPT.part(part, round, is_own)
}

/// See `Ships::passes`.
pub(super) fn passes(at: usize, is_passed: bool) {
    KEPT.passes(at, is_passed);
}

/// Every PC in the same step: the ship at `ship` goes into the space at `space`, and X4 is asked to put it at `place` there,
/// None: in its middle. Until its owner tells more it rests there for all, and its pilot is about what it was in the old
/// sector. The dock it was promised it gives back at a border (`books::leaves`).
pub(super) fn enters(ship: Address, space: Address, place: Option<[f32; 16]>) {
    let (runtime, sector) = (runtime_of(ship), local::sector_key(space.value()));
    let before = local::sector_key(ship.value());
    if !pilot::is_ship(ship) {
        attention::enters(ship, before, sector);
        return load_enters(ship, space, sector);
    }
    fronts::enters(ship);
    struck::enters(ship, before, sector);
    hurt::enters(ship, before, sector);
    might::enters(ship, before, sector);
    attention::enters(ship, before, sector);
    jams::enters(ship, before, sector);
    props::enters(ship, before, sector);
    errands::enters(ship, runtime, [before, sector]);
    hauls::enters(ship, runtime, [before, sector]);
    takes_along(ship, [before, sector]);
    if decides(sector) == Decides::Everyone {
        return KEPT.left(runtime);
    }
    let duty = match decides(before) {
        Decides::Everyone => duties::here(ship),
        // Its pilot runs on one PC there, and has been stopped here on all.
        _ => KEPT.of(runtime, before).map_or(0, |flight| flight.duty),
    };
    let stays = KEPT.of(runtime, before).filter(|_| before == sector);
    let dock = stays.map_or(0, |flight| flight.dock);
    let pose = place.unwrap_or(Flight::MIDDLE);
    keep(runtime, sector, Flight { pose, parent: runtime_of(space), duty, dock, ..Flight::NONE });
}

/// See `enters`: what is no ship comes into the sector `sector`. What hangs on a rope comes behind its tug, which every PC has just put
/// where it was told: so the load is told to rest there, too, until its owner tells more.
fn load_enters(load: Address, space: Address, sector: u64) {
    let runtime = runtime_of(load);
    KEPT.left(runtime);
    on_ropes::goes(runtime);
    if decides(sector) == Decides::Everyone || !on_ropes::is_load(load) {
        return;
    }
    let tug = tows::towed_by(load).and_then(|tug| KEPT.of(tug, sector));
    let rests = || Flight { pose: Flight::MIDDLE, parent: runtime_of(space), ..Flight::NONE };
    keep_load(load, sector, tug.unwrap_or_else(rests));
}

/// How a ship that hangs on `parent` in the dock of one that crosses is told behind the border; `told`: how it was told
/// before. One that was told elsewhere has docked since: it lies in the middle of its dock.
pub(super) fn docked(told: Option<Flight>, parent: u64) -> Flight {
    let (duty, dock) = told.map_or((0, 0), |told| (told.duty, told.dock));
    told.filter(|told| told.parent == parent).unwrap_or(Flight {
        pose: Flight::MIDDLE,
        parent,
        duty,
        dock,
        ..Flight::NONE
    })
}

/// See `enters`: the ships in the docks of `ship` go with it from the sector `before` into the sector `sector`. Which they
/// are, and what they hang on, is the same on every PC: everybody's sector is, and out of an owned one the ship is what its
/// owner wrote by now (`pieces::go`).
fn takes_along(ship: Address, [before, sector]: [u64; 2]) {
    if before == sector {
        return;
    }
    let found = pieces::under(ship, &FOUND).unwrap_or(0);
    if decides(before) != Decides::Everyone {
        kids::crosses(ship, before, &FOUND[..found]);
    }
    for own in FOUND[..found].iter().filter_map(|own| ship_of(own.get())).filter(|&own| own != ship) {
        let runtime = runtime_of(own);
        struck::enters(own, before, sector);
        hurt::enters(own, before, sector);
        might::enters(own, before, sector);
        errands::enters(own, runtime, [before, sector]);
        hauls::enters(own, runtime, [before, sector]);
        let flight = match decides(before) {
            Decides::Everyone => manned(own),
            _ => parent_of(own).map(|parent| docked(KEPT.of(runtime, before), parent)),
        };
        match flight.filter(|_| decides(sector) != Decides::Everyone) {
            Some(flight) => {
                keep(runtime, sector, flight);
                count(&ALONG);
            }
            None => KEPT.left(runtime),
        }
    }
}

/// Every PC in the same step: X4 has just made or finished the objects with these runtime IDs. A ship among them that lies
/// in a sector with an owner is told as it is now, before its owner's scripts let it go: the owner's first record of the
/// sector can be a thousand steps away (MEASURED, s61-fly, steps 1,274 to 2,032: a ship that was in building when the
/// sector got its owner stood in its dock on one PC and had flown off on the other, and a faction's script asked how far
/// it was).
pub(crate) fn made(objects: impl Iterator<Item = u64>) {
    if !super::requested() {
        return;
    }
    for runtime in objects {
        let Some(own) = registry::find(runtime).map(Address::of).filter(|&own| pilot::is_ship(own)) else {
            continue;
        };
        let sector = local::sector_key(own.value());
        // A drone only this PC has comes to all in the step of its own record.
        let who = decides(sector);
        if launched::is_new(runtime) || who == Decides::Everyone {
            continue;
        }
        if who == Decides::Here {
            newborn::made(runtime);
        }
        hauls::made(runtime, sector, Some(own));
        might::made(own, sector);
        if KEPT.of(runtime, sector).is_some() {
            continue;
        }
        let from = laid_out::tower_from(own, runtime);
        let Some((key, flight)) = leave::key_by_all(runtime).zip(begins(from, || flight_of(own))) else {
            count(&UNMOVED);
            continue;
        };
        // A small ship of the mass traffic beside its player is made on one PC alone (`craft`): it is in no number that is the
        // same on every PC.
        let is_everywhere = !leave::only_here(runtime);
        if is_everywhere {
            keep(runtime, sector, flight);
        } else if !KEPT.tell(runtime, sector, flight, is_gone) {
            count(&FULL);
        }
        RISES.fetch_add(u64::from(from.is_some()), Relaxed);
        // Whether a tower has a controller yet goes by where it lies here.
        let is_bare = from.is_none() && note_bare(own);
        if is_everywhere {
            count(&MADE);
            MADE_SUM.fetch_add(mark(key, &flight), Relaxed);
        }
        LAST.add([gate::tick(), key, leave::key_by_all(flight.parent).unwrap_or(0), marks(&flight, is_bare)]);
    }
}

/// Every PC in the same step: the ship with the runtime ID `runtime` hangs on the object with the key `parent`, as its owner
/// said, or as every PC has just done it. A ship that is built is in no record of its sector, and the owner's scripts move
/// it all the same: from the dock it is made in to the module's own store, so that another can be begun there (MEASURED,
/// s73-busy, step 2,642: two ships that were finished lay in the store on one PC and in the dock on the other, and each
/// PC told its scripts so). Where it lies in there nobody asks: in the middle.
pub(super) fn lies_in(runtime: u64, parent: u64) {
    lies_at(runtime, parent, Flight::MIDDLE);
}

/// Every PC in the same step: the ship with the runtime ID `runtime` goes free from a dock of `dies`, into the zone with the
/// key `zone`, for `dies` is killed now (`aboard`). Its dock is gone then, and until its owner's next record a script would
/// see it as it is on each PC (`sown_tv_as_is`): so it stands where `dies` was told to be, and in the middle of the zone
/// when that is a station, or was told in another one.
pub(super) fn goes_free(runtime: u64, zone: u64, dies: Address) {
    let told = KEPT.of(runtime_of(dies), local::sector_key(dies.value()));
    let there = told.filter(|told| leave::key_by_all(told.parent) == Some(zone));
    lies_at(runtime, zone, there.map_or(Flight::MIDDLE, |told| told.pose));
}

/// The runtime IDs of the ships that hang on the ship at `ship` itself for everybody, in no dock of it: they are to come up from it
/// (`begins`). One may be told otherwise while they are gone through.
pub(super) fn all_on(ship: Address) -> impl Iterator<Item = u64> {
    KEPT.all_on(runtime_of(ship), local::sector_key(ship.value()))
}

/// See `lies_in`; it is at `pose` there, at rest.
fn lies_at(runtime: u64, parent: u64, pose: [f32; 16]) {
    let is_ship = ship_of(runtime).is_some();
    let Some(holder) = leave::here(parent).filter(|_| is_ship && super::requested()) else {
        return;
    };
    let sector = local::sector_key(holder.value());
    if decides(sector) == Decides::Everyone {
        return;
    }
    let (parent, before) = (runtime_of(holder), KEPT.of(runtime, sector));
    if before.is_some_and(|told| told.parent == parent) {
        return;
    }
    let (duty, dock) = before.map_or((0, 0), |told| (told.duty, told.dock));
    let flight = Flight { pose, parent, duty, dock, ..Flight::NONE };
    keep(runtime, sector, flight);
    count(&PLACED);
    PLACED_SUM.fetch_add(
        lockstep::mix(gate::tick()) ^ mark(leave::key_by_all(runtime).unwrap_or(0), &flight),
        Relaxed,
    );
}

/// The part of the `PERF_NEAR` row.
pub(super) fn near_fields(row: &mut Row<'_>) {
    row.u64("sown_tv_along", ALONG.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_tv_rises", RISES.load(Relaxed));
}

/// The live ship with the runtime ID `runtime`; None: it is no ship, or not here.
pub(super) fn ship_of(runtime: u64) -> Option<Address> {
    registry::find(runtime).map(Address::of).filter(|&own| pilot::is_ship(own))
}

/// The object at `own` is what is left of a ship that was told, or a load on a rope that was: X4 says of it that it is no ship.
pub(super) fn is_left(own: Address) -> bool {
    let is_wreck = || own.offset(component::CREATION_MODE).load_plain::<u32>() == WRECK;
    (is_wreck() || on_ropes::has_others() && !pilot::is_ship(own)) && KEPT.has(runtime_of(own))
}

/// The object at `own` is a ship, or what is left of one that was told.
pub(super) fn is_or_was_ship(own: Address) -> bool {
    pilot::is_ship(own) || is_left(own)
}

/// The key of what the live `ship` lies in here, whose yard has the docks `docks`; 0: nothing, or only this PC has that.
pub(super) fn holder_of(ship: Address, docks: impl Iterator<Item = Address>) -> u64 {
    let parent = ship.offset(component::PARENT.offset).load_plain::<Address>();
    let holder = if parent.is_null() {
        let dock = dock_with(ship, docks);
        count(if dock.is_some() { &BY_DOCK } else { &NO_DOCK });
        dock
    } else {
        Some(parent)
    };
    holder.and_then(|own| leave::key_of(runtime_of(own))).unwrap_or(0)
}

/// The one of `docks` that has `ship` among what lies in it.
pub(super) fn dock_with(ship: Address, mut docks: impl Iterator<Item = Address>) -> Option<Address> {
    docks.find(|&dock| built::children(dock).any(|own| own == ship))
}

/// Every PC, in the step of the record after which a slot has done a stage for the object with the runtime ID `runtime`: if
/// that is a ship and it stands now, it lies in the object with the key `parent` for everybody, where its owner saw it
/// before. While it is in building it is seen as it is.
pub(super) fn is_built(runtime: u64, parent: u64) {
    let Some(ship) = ship_of(runtime).filter(|&own| built::stands(own)) else { return };
    lies_in(runtime, parent);
    let sector = local::sector_key(ship.value());
    if decides(sector) != Decides::Everyone && KEPT.of(runtime, sector).is_none() {
        count(&UNPLACED);
        UNPLACED_SHIP.store(leave::key_of(runtime).unwrap_or(0), Relaxed);
    }
    made([runtime].into_iter());
}

/// Every PC: from now on somebody decides for the sector `sector`, and it is the same everywhere now.
pub(super) fn begin(sector: u64) {
    KEPT.forget(sector);
    on_ropes::ends(sector);
    errands::forget_in(sector);
    worn::begins(sector);
    struck::begins(sector);
    hurt::begins(sector);
    hauls::begins(sector);
    might::begins(sector);
    budgets::begins(sector);
    jams::begins(sector);
    attention::begins(sector);
    supplied::begins(sector);
    if decides(sector) == Decides::Everyone {
        return;
    }
    let mut laps = spent::first_notes();
    zones::begin(sector);
    let found = leave::here(sector).and_then(|own| pieces::under(own, &FOUND)).unwrap_or(0);
    laps.lap(First::List);
    spaces::begin(sector, &FOUND[..found]);
    laps.lap(First::Spaces);
    let named = FOUND[..found].iter().filter_map(|own| Some((own.get(), leave::key_by_all(own.get())?)));
    for (runtime, key) in named {
        let Some(own) = registry::find(runtime).map(Address::of) else { continue };
        struck::begin(sector, own);
        hurt::begin(sector, own);
        might::begin(sector, key, own);
        budgets::begin(sector, own);
        jams::begin(sector, key, own);
        attention::begin(sector, own);
        if supplied::is_kept(own) {
            laps.apart(First::Stores, || supplied::begin(sector, key, own));
        }
        if !pilot::is_ship(own) {
            if worn::is_module(own) {
                laps.apart(First::Modules, || worn::begin(sector, key, own));
            }
            stock::settle(own);
            if let Some(flight) = Some(own).filter(|&own| on_ropes::is_load(own)).and_then(flight_of) {
                keep_load(own, sector, flight);
            }
            continue;
        }
        errands::begin(own, runtime, sector);
        hauls::begin(own, runtime, sector);
        takers::begin(own, key);
        let Some(flight) = manned(own) else { continue };
        keep(runtime, sector, flight);
        note_bare(own);
        BEGUN.fetch_add(mark(key, &flight), Relaxed);
    }
    laps.over(found);
}

/// The ship at `ship` is told. True: it has no movement controller.
fn note_bare(ship: Address) -> bool {
    let has_none = ship.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>().is_null();
    BARE.fetch_add(u64::from(has_none), Relaxed);
    has_none
}

/// One number made of how the ship `key` flies.
fn mark(key: u64, flight: &Flight) -> u64 {
    let parent = leave::key_by_all(flight.parent).unwrap_or(0);
    flight.words().fold(lockstep::mix(key) ^ parent, |all, own| lockstep::mix(all ^ u64::from(own)))
}

/// For a row of the log: a short mark each of the place, the speed and the duty of `flight`, three digits apiece, and 1 for a
/// ship without a movement controller. A sum says that two PCs were told otherwise; this says of what.
pub(super) fn marks(flight: &Flight, is_bare: bool) -> u64 {
    let short =
        |own: &[f32]| own.iter().fold(0, |all, own| lockstep::mix(all ^ u64::from(own.to_bits()))) & 0xfff;
    let duty = lockstep::mix(u64::from(flight.duty)) & 0xfff;
    short(&flight.pose) << 28 | short(&flight.speed) << 16 | duty << 4 | u64::from(is_bare)
}

/// The objects of the sector that begins, or of a ship that comes into one.
static FOUND: [Cell<u64>; 1 << 17] = [const { Cell::new(0) }; 1 << 17];

/// On the frame thread: X4 begins a script in the outermost scope `scope`; `context` is the script's of a ship or a station,
/// 0 for a mission's.
pub(super) fn script_begins(scope: usize, context: usize) {
    if STATE.load(Relaxed) != OURS {
        return;
    }
    let runs = if context == 0 { Decides::Everyone } else { decides(local::context_sector(context)) };
    if runs != Decides::Here {
        SCOPE.set((scope, runs == Decides::Everyone));
        OUTSIDE.store(true, Relaxed);
    } else {
        comes_home(scope);
    }
}

/// On the frame thread: X4 begins the script `context` of a ship or a station in the scope `scope`, within another one.
/// True: it is this PC's own, and the one around it is not.
pub(super) fn script_nests(scope: usize, context: usize) -> bool {
    OUTSIDE.load(Relaxed) && decides(local::context_sector(context)) == Decides::Here && comes_home(scope)
}

/// This PC's own script begins in the scope `scope`. True: within one that is not, until it ends.
pub(super) fn comes_home(scope: usize) -> bool {
    if !OUTSIDE.load(Relaxed) || WITHIN.get().0 != 0 {
        return false;
    }
    WITHIN.set((scope, SCOPE.get()));
    SCOPE.set((0, false));
    OUTSIDE.store(false, Relaxed);
    count(&AT_HOME);
    true
}

/// On the frame thread: the scope `scope` ends, as it always does, also when X4 throws in it.
pub(super) fn script_ends(scope: usize) {
    let (within, before) = WITHIN.get();
    if within != 0 && within == scope {
        WITHIN.set((0, (0, false)));
        SCOPE.set(before);
        OUTSIDE.store(true, Relaxed);
    } else if SCOPE.get().0 == scope {
        SCOPE.set((0, false));
        OUTSIDE.store(false, Relaxed);
    }
}

/// `run` is X4's own work that every PC does, no script's: it sees the ships as a script every PC runs does.
pub(super) fn for_every_pc<R: Default>(run: impl FnOnce() -> R) -> R {
    if STATE.load(Relaxed) != OURS {
        return run();
    }
    in_scope(true, run)
}

/// What everybody was told last of how the ship at `ship` flies, in the sector `sector` with an owner.
pub(super) fn known(ship: Address, sector: u64) -> Option<Flight> {
    KEPT.of(runtime_of(ship), sector).filter(|_| IS_ON.load(Relaxed))
}

/// Every PC in the same step: while `run` runs on this thread X4 sees that the ship at `ship` flies as `flight` says. No script
/// looks: nothing is counted.
pub(super) fn stands_in<R: Default>(ship: Address, flight: Flight, run: impl FnOnce() -> R) -> R {
    if STATE.load(Relaxed) != OURS {
        return run();
    }
    let before = (LAYS.get(), LAYS_BY.swap(os::thread_id(), Relaxed), OUTSIDE.swap(true, Relaxed));
    LAYS.set((ship.value(), flight));
    guard::finally(run, || {
        LAYS.set(before.0);
        LAYS_BY.store(before.1, Relaxed);
        OUTSIDE.store(before.2, Relaxed);
    })
}

/// `run` is for this PC alone: it sees the world as this PC has it, and nothing that is the same on every PC counts it.
pub(super) fn for_us<R: Default>(run: impl FnOnce() -> R) -> R {
    in_scope(false, run)
}

/// On the frame thread: X4 does `run` for this PC's own ears or picture, maybe in the middle of a script every PC runs. It is
/// no part of that.
pub(super) fn for_ears<R: Default>(run: impl FnOnce() -> R) -> R {
    no_part_of_it(&BESIDE, run)
}

/// On the frame thread: `run` is no part of the script that runs around it and that other PCs run too: `counter` has one more.
/// Without such a script it is as ever.
pub(super) fn no_part_of_it<R: Default>(counter: &AtomicU64, run: impl FnOnce() -> R) -> R {
    if !OUTSIDE.load(Relaxed) {
        return run();
    }
    count(counter);
    for_us(run)
}

/// `run` sees what the script at work sees, but how ships fly for it is in no number: X4 does not do this on every PC.
pub(super) fn unnoted<R: Default>(run: impl FnOnce() -> R) -> R {
    let was = UNNOTED.get();
    UNNOTED.set(true);
    guard::finally(run, || UNNOTED.set(was))
}

/// `run` is a script's work that every PC does (`is_common`), or this PC's own.
pub(super) fn in_scope<R: Default>(is_common: bool, run: impl FnOnce() -> R) -> R {
    scope(is_common, is_common, run)
}

/// `run` sees what a script every PC runs is given, and is counted as none.
pub(super) fn as_given<R: Default>(run: impl FnOnce() -> R) -> R {
    scope(false, true, run)
}

/// While `run` runs: it is the work of every PC (`is_common`), and of a script from outside (`is_outside`).
fn scope<R: Default>(is_common: bool, is_outside: bool, run: impl FnOnce() -> R) -> R {
    let before = (SCOPE.get(), OUTSIDE.load(Relaxed));
    SCOPE.set((0, is_common));
    OUTSIDE.store(is_outside, Relaxed);
    guard::finally(run, || {
        SCOPE.set(before.0);
        OUTSIDE.store(before.1, Relaxed);
    })
}

/// A script runs that another PC runs too, on the frame thread.
pub(super) fn is_outside() -> bool {
    OUTSIDE.load(Relaxed) && gate::on_frame_thread()
}

/// See `is_outside`: every PC runs it.
pub(super) fn is_common() -> bool {
    SCOPE.get().1
}

/// A script from outside runs, and X4 asks for the place or the speed of the object at `object`. The one it takes them from.
extern "C" fn seen(object: usize) -> usize {
    let by = LAYS_BY.load(Relaxed);
    if by != 0 && by == os::thread_id() && LAYS.get().0 == object {
        return stand_in(Address::new(object), LAYS.get().1).unwrap_or(object);
    }
    if object == 0 || !gate::on_frame_thread() || !OUTSIDE.load(Relaxed) || !super::may_decide() {
        return object;
    }
    let own = Address::new(object);
    let sector = local::sector_key(object);
    if decides(sector) == Decides::Everyone || !is_or_was_ship(own) {
        return object;
    }
    let is_kept = IS_ON.load(Relaxed);
    let told = if is_kept { KEPT.of(runtime_of(own), sector) } else { None };
    // What this PC alone has on a rope is no told thing for the others: nothing is noted of it.
    if let Some(flight) = told.and_then(|_| on_ropes::without_rope(runtime_of(own))) {
        return stand_in(own, flight).unwrap_or(object);
    }
    if SCOPE.get().1 && !UNNOTED.get() && !searched::is_walking() {
        // What X4 is about to read, on every PC.
        if let Some(flight) = told.or_else(|| flight_of(own)) {
            if is_beside() { count(&BESIDE) } else { note(own, &flight) }
        }
        if told.is_some() && is_left(own) {
            count(&DEAD);
        }
    }
    match told {
        Some(flight) => stand_in(own, flight).unwrap_or(object),
        None => {
            if is_kept {
                count(&NEW);
            }
            object
        }
    }
}

/// A test's two that look for crystals on the rocks (tools/dev/native_gate_bot_op_crystal.xml). Those are each PC's own, so what
/// these find is, too, and is counted nowhere (`finds_its_own`). MEASURED (row132-0557x-red): 16 were there on both PCs, and the
/// look found none, for no script of all PCs gets what one has alone.
const CRYSTALS: [&[u8]; 2] = [b"X4LAN_BotCrystal.Mark", b"X4LAN_BotCrystal.Look"];

/// The mission scripts whose looks are each PC's own: X4's two that lay a signal leak on a station, a test's watch over its
/// battle, and `CRYSTALS`.
const BESIDES: [&[u8]; 5] = [
    b"Signal_Leaks.PlaceMissionLeakOnSurface",
    b"Signal_Leaks.PlaceDataLeakOnSurface",
    b"X4LAN_UiReplay.HostileWatch",
    CRYSTALS[0],
    CRYSTALS[1],
];

/// The file of X4's mission scripts that put people into a station's or a ship's rooms: X4 asks more in them than they do
/// themselves, on each PC another number of times.
const ROOMS: &[u8] = b"NPC_Instantiation.";
/// The file of those for the course on a player's map (`looks::is_of_a_course`).
const COURSE: &[u8] = b"Guidance.";

/// `name`, filled up with zeros, is one of `names`.
fn is_one_of(names: &[&[u8]], name: &[u8]) -> bool {
    let is = |own: &&[u8]| name.strip_prefix(*own).is_some_and(|rest| rest.iter().all(|&letter| letter == 0));
    names.iter().any(is)
}

/// The mission script with this name, filled up with zeros, is one of `BESIDES`, of `ROOMS` or of `COURSE`.
pub(super) fn looks_beside(name: &[u8]) -> bool {
    is_one_of(&BESIDES, name) || name.starts_with(ROOMS) || name.starts_with(COURSE)
}

/// The same of `CRYSTALS`.
pub(super) fn finds_beside(name: &[u8]) -> bool {
    is_one_of(&CRYSTALS, name)
}

/// The mission script that runs has a name `is` says yes to.
fn runs(is: fn(&[u8]) -> bool) -> bool {
    let Some(Running::Mission(cue)) = script_rng::running() else { return false };
    is(&looks::name_of(Address::new(cue)))
}

/// One of `BESIDES`, of `ROOMS` or of `COURSE` runs.
fn is_beside() -> bool {
    runs(looks_beside)
}

/// One of `CRYSTALS` runs: it finds what this PC has.
pub(super) fn finds_its_own() -> bool {
    runs(finds_beside)
}

/// A script every PC runs has seen that the ship at `ship` flies so.
fn note(ship: Address, flight: &Flight) {
    let key = leave::key_by_all(runtime_of(ship)).unwrap_or(0);
    let how = mark(key, flight);
    SUM.fetch_add(lockstep::seed(DOMAIN, gate::tick(), key, how, 0, 0), Relaxed);
    if asks::wanted() {
        asks::answered(0, ship.value(), FLIES, how);
        looks::flight_seen(ship.value(), FLIES);
    }
    count(&ALL);
}

/// A stand-in for the ship at `ship` that flies so. None: what it hung on is gone, and it is seen as it is.
fn stand_in(ship: Address, flight: Flight) -> Option<usize> {
    let real = ship.offset(positional::MOVEMENT_CONTROLLER).load_plain::<usize>();
    let hung = leave::key_by_all(flight.parent).and_then(leave::here);
    let Some(parent) = hung else {
        count(&AS_IS);
        return None;
    };
    let hangs = ship.offset(component::PARENT.offset).load_plain::<Address>();
    // The climb goes on by a stand-in of that highway: the ship's place on it is to count from the same frame.
    let parent = if roads::is_as_told(hangs) { hangs } else { parent };
    if hangs != parent {
        count(&MOVED);
    }
    count(&LOOKS);
    Some(dress(parent.value(), real, flight))
}

/// What the ship at `ship`, in the sector `sector` with an owner, hangs on for everybody; None: nothing is told. If that is
/// gone here it is the sector: what it hangs on here is something else on each PC.
pub(super) fn hung_on(ship: Address, sector: u64) -> Option<Address> {
    let own = parent_told(ship, sector)?;
    if own.is_none() {
        count(&GONE);
    }
    own.or_else(|| local::sector_of(ship.value()))
}

/// What the ship at `ship`, in the sector `sector` with an owner, was told to hang on; Some(None): that is gone here.
pub(super) fn parent_told(ship: Address, sector: u64) -> Option<Option<Address>> {
    let flight = KEPT.of(runtime_of(ship), sector).filter(|_| IS_ON.load(Relaxed))?;
    Some(leave::key_by_all(flight.parent).and_then(leave::here))
}

/// What the pilot of the ship at `ship`, in the sector `sector` with an owner, is about for everybody: nothing (0) when
/// nothing is told of the ship. None: scripts see what is here.
pub(super) fn duty(ship: Address, sector: u64) -> Option<u32> {
    if !IS_ON.load(Relaxed) {
        return None;
    }
    let told = KEPT.of(runtime_of(ship), sector);
    if told.is_none() {
        duties::untold();
    }
    Some(told.map_or(0, |flight| flight.duty))
}

/// The runtime ID of the dock the ship at `ship`, in the sector `sector` with an owner, was promised for everybody; 0: none.
/// None: nothing is told of the ship.
pub(super) fn dock(ship: Address, sector: u64) -> Option<u64> {
    KEPT.of(runtime_of(ship), sector).filter(|_| IS_ON.load(Relaxed)).map(|flight| flight.dock)
}

/// The runtime ID of what the ship at `ship`, in the sector `sector` with an owner, was told to hang on, whether that is here
/// or not; None: nothing is told.
pub(super) fn parent_id(ship: Address, sector: u64) -> Option<u64> {
    KEPT.of(runtime_of(ship), sector).filter(|_| IS_ON.load(Relaxed)).map(|flight| flight.parent)
}

/// The live ships of the sector `sector` with an owner that hang on the object at `parent` for everybody.
pub(super) fn ships_on(parent: Address, sector: u64) -> impl Iterator<Item = Address> {
    let parent = if IS_ON.load(Relaxed) { runtime_of(parent) } else { 0 };
    KEPT.all_on(parent, sector).filter_map(registry::find).map(Address::of)
}

/// The live ships of the sector `sector` with an owner that the dock at `dock` is promised to for everybody.
pub(super) fn promised_to(dock: Address, sector: u64) -> impl Iterator<Item = Address> {
    KEPT.promised_to(runtime_of(dock), sector).filter_map(registry::find).map(Address::of)
}

/// Scripts see what was told.
pub(super) fn is_on() -> bool {
    IS_ON.load(Relaxed)
}

/// See `GONE`.
pub(super) fn gone() -> u64 {
    GONE.load(Relaxed)
}

/// Some ship of a sector with an owner hangs on the object with this runtime ID for everybody.
pub(super) fn is_hung_on(runtime: u64) -> bool {
    IS_ON.load(Relaxed) && KEPT.hung_on(runtime, is_gone)
}

/// The next stand-in is the ship at `ship`, but hangs on the object at `parent`.
pub(super) fn hang(ship: Address, parent: Address) -> usize {
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % NESTED];
    let mut own = place.get();
    own.words = ship.load_plain::<[usize; WORDS]>();
    own.words[component::PARENT.offset / 8] = parent.value();
    place.set(own);
    core::ptr::from_ref(place).expose_provenance()
}

/// The next stand-in is the live `object`, but hangs on the one at `parent` and lies there as `flight` says.
pub(super) fn lies(object: Address, parent: Address, flight: Flight) -> usize {
    let real = object.offset(positional::MOVEMENT_CONTROLLER).load_plain::<usize>();
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % NESTED];
    let at = core::ptr::from_ref(place).expose_provenance();
    let mut own = place.get();
    own.controller = Controller { table: core::ptr::from_ref(&TABLE).expose_provenance(), real, flight };
    own.words = object.load_plain::<[usize; WORDS]>();
    own.words[component::PARENT.offset / 8] = parent.value();
    own.words[positional::MOVEMENT_CONTROLLER / 8] = at + core::mem::offset_of!(StandIn, controller);
    place.set(own);
    at
}

/// The next stand-in is the live `object`, but has the ties at `ties` (`takers`).
pub(super) fn tied(object: Address, ties: usize) -> usize {
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % NESTED];
    let mut own = place.get();
    own.words = object.load_plain::<[usize; WORDS]>();
    own.words[component::CONNECTIONS / 8] = ties;
    place.set(own);
    core::ptr::from_ref(place).expose_provenance()
}

/// The next stand-in is the ship at `ship`, but nothing moves it: it flies in no formation.
pub(super) fn single(ship: Address) -> usize {
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % NESTED];
    let mut own = place.get();
    own.words = ship.load_plain::<[usize; WORDS]>();
    own.words[positional::MOVEMENT_CONTROLLER / 8] = 0;
    place.set(own);
    core::ptr::from_ref(place).expose_provenance()
}

/// The next stand-in: it hangs on the object at `parent` and flies as `flight` says; `real` is the ship's controller.
pub(super) fn dress(parent: usize, real: usize, flight: Flight) -> usize {
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % NESTED];
    let at = core::ptr::from_ref(place).expose_provenance();
    let mut own = place.get();
    own.controller = Controller { table: core::ptr::from_ref(&TABLE).expose_provenance(), real, flight };
    own.words[component::PARENT.offset / 8] = parent;
    own.words[positional::MOVEMENT_CONTROLLER / 8] = at + core::mem::offset_of!(StandIn, controller);
    place.set(own);
    at
}

/// The table of the stand-ins' controllers.
pub(super) fn set_table() {
    for (i, place) in TABLE.iter().enumerate() {
        let code = match i {
            PLACE => Code::of(place_told as extern "C" fn(usize, usize, f64, u8, usize)),
            SPEED => Code::of(speed_told as extern "C" fn(usize, usize, f64, u8, usize)),
            _ => Code::of(not_asked as extern "C" fn(usize) -> usize),
        };
        place.set(code.address().value());
    }
}

/// The stand-in's answer where the ship is.
extern "C" fn place_told(own: usize, to: usize, _: f64, put: u8, more: usize) {
    let told =
        Address::new(own + core::mem::offset_of!(Controller, flight) + core::mem::offset_of!(Flight, pose));
    answer::<16>(own, told, to, put, PLACE, more);
}

/// The stand-in's answer how fast it flies.
extern "C" fn speed_told(own: usize, to: usize, _: f64, put: u8, more: usize) {
    let told =
        Address::new(own + core::mem::offset_of!(Controller, flight) + core::mem::offset_of!(Flight, speed));
    answer::<8>(own, told, to, put, SPEED, more);
}

/// Put the numbers at `told` to `to`; what is to be added to something is the real controller's to answer, and a ship without
/// one has nothing to add.
fn answer<const N: usize>(own: usize, told: Address, to: usize, put: u8, which: usize, more: usize) {
    if put != 0 {
        let told = told.load_plain::<[f32; N]>();
        Address::new(to).store_plain::<[f32; N]>(told);
        return;
    }
    count(&AS_IS);
    let real = Address::new(own + core::mem::offset_of!(Controller, real)).load_plain::<usize>();
    if real != 0 {
        ask(real, which, to, put, more);
    }
}

/// Any other question to a stand-in: X4's two functions ask none.
extern "C" fn not_asked(_: usize) -> usize {
    count(&AS_IS);
    0
}

/// `mov [rsp+8], rbx`: both functions of X4 begin with it.
const HEAD: [u8; 5] = [0x48, 0x89, 0x5c, 0x24, 0x08];
/// The two functions of X4.
static FACTS: [facts::Site; 2] = [
    facts::Site::new(positional::function::GET_LOCAL_TRANSFORM.rva, &HEAD, None, 0, SiteKind::Entry, 0),
    facts::Site::new(player::proposed::function::GET_SPEED.rva, &HEAD, None, 0, SiteKind::Entry, 0),
];
/// Which of them says a place.
const PLACE_AT: usize = 0;
/// Our places in them.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// The page of our stubs.
type Page = CodePage<4096>;
/// It, kept for good.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// Room for one stub, and where its second half begins.
const ROOM: usize = 512;
/// See `ROOM`.
pub(super) const ASIDE: usize = 32;
/// Where the first half goes on; the second one does so there, too, for it may be a thread that draws.
const ON: usize = 20;
/// `mov rcx, rax`: the object X4 reads is our answer.
const ANSWER_IS_OBJECT: [u8; 3] = [0x48, 0x8b, 0xc8];
/// Not tried yet.
const X4S: u32 = 0;
/// Both places are ours.
const OURS: u32 = 1;
/// At least one could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// Where each of the two functions goes on behind our stub: X4's own behind its first instruction, or the
/// picture's hook at the same place (`hands_on`), which begins like the function itself.
static GOES_ON: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// The first half of a stub, which every thread runs: as long as the byte at `outside` is 0 it goes on where the word at
/// `next` says, else the second half has its turn.
pub(super) fn head(outside: usize, next: usize) -> [u8; ASIDE] {
    let mut own = [0; ASIDE];
    own[..2].copy_from_slice(&[0x48, 0xb8]); // mov rax, outside
    own[2..10].copy_from_slice(&(outside as u64).to_le_bytes());
    own[10..13].copy_from_slice(&[0x80, 0x38, 0x00]); // cmp byte ptr [rax], 0
    own[13..15].copy_from_slice(&[0x75, (ASIDE - 15) as u8]); // jne to the second half
    own[15..20].copy_from_slice(&HEAD);
    own[ON..22].copy_from_slice(&[0x48, 0xb8]); // mov rax, next
    own[22..30].copy_from_slice(&(next as u64).to_le_bytes());
    own[30..].copy_from_slice(&[0xff, 0x20]); // jmp [rax]
    own
}

/// What X4 has at `rva`, where our jump stands now; None: none of ours is there.
pub(crate) fn stood(rva: u32) -> Option<[u8; HEAD.len()]> {
    (STATE.load(Relaxed) == OURS && FACTS.iter().any(|fact| fact.rva == rva)).then_some(HEAD)
}

/// The picture's hooks (`pres_hooks`) want X4's function for a place, too: two jumps can not stand at one place, and until
/// 27 December 2026 all of theirs were refused in every game with owners. So theirs stands behind ours: the
/// function goes on at `hook`; None: at X4's own again. False: our jump is not there. Every other thread stands.
pub(crate) fn hands_on(hook: Option<Address>) -> bool {
    let own = image::address(FACTS[PLACE_AT].rva).offset(HEAD.len());
    GOES_ON[PLACE_AT].store(hook.unwrap_or(own).value(), Relaxed);
    hook.is_none() || STATE.load(Relaxed) == OURS
}

/// The second half: our answer is the object X4 goes on with, at `resume`.
fn aside(resume: Address) -> Option<StubBytes<{ ROOM - ASIDE }>> {
    let mut tail = [0; ANSWER_IS_OBJECT.len() + HEAD.len()];
    let (answer, entry) = tail.split_at_mut(ANSWER_IS_OBJECT.len());
    answer.copy_from_slice(&ANSWER_IS_OBJECT);
    entry.copy_from_slice(&HEAD);
    let call = Code::of(seen as extern "C" fn(usize) -> usize);
    StubBytes::saving(&[], call, Answer::SavedRax, Entry::FunctionStart, &tail, resume)
}

/// The jumps from X4's code to the page: both reach it.
fn aim(page: Page) -> bool {
    SITES.iter().zip(&FACTS).enumerate().all(|(i, (site, fact))| {
        site.aim_entry(fact, c"sector_owner_told", page.address_at((i * ROOM) as u32));
        site.aimed()
    })
}

/// Our stubs on a page, X4 told how to unwind through them, and both places ours.
fn install() -> bool {
    set_table();
    let Some(page) = Page::near(&navigation_controller::function::GET_TRANSFORM, aim) else {
        return false;
    };
    PAGE.set(Some(page));
    let ready = FACTS.iter().enumerate().all(|(i, fact)| {
        let resume = image::address(fact.rva).offset(HEAD.len());
        let at = (i * ROOM) as u32;
        let Some(second) = page.address_at(at + ON as u32).and_then(aside) else { return false };
        GOES_ON[i].store(resume.value(), Relaxed);
        let [outside, next] = [
            core::ptr::from_ref(&OUTSIDE).expose_provenance(),
            core::ptr::from_ref(&GOES_ON[i]).expose_provenance(),
        ];
        let first = head(outside, next);
        let written =
            page.write(|writer| writer.copy(at, &first) && writer.copy(at + ASIDE as u32, second.bytes()));
        written
            && page.address_at(at + ASIDE as u32).is_some_and(|start| {
                patch::add_unwind(
                    Address::new(image::base() as usize),
                    [c"sector_owner_place", c"sector_owner_speed"][i],
                    start,
                    second.bytes().len() as u32,
                    0,
                    &UnwindOp::saving_stub(Entry::FunctionStart),
                )
            })
    });
    if !ready {
        return false;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let all = SITES.iter().all(Site::install);
    if !all {
        for site in SITES.iter().filter(|site| site.installed()) {
            site.restore();
        }
    }
    frozen.thaw();
    all
}

/// At the start of a step, on the frame thread: both places are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    OUTSIDE.store(false, Relaxed);
    if STATE.swap(X4S, Relaxed) != OURS {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let all = SITES.iter().fold(true, |ok, site| site.restore() && ok);
    frozen.thaw();
    all
}

/// Scripts see this PC's own world, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// What C tells (session/own_snap/turn.h).
mod to_c {
    x4::c_api_function! { [] x4sown told_read(sector: u64, object: usize) = super::read(sector, object) }
}

/// The part of `PERF_MORE`.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_tv_made", MADE.load(Relaxed));
    row.u64("sown_tv_unmoved", UNMOVED.load(Relaxed));
    row.u64("sown_tv_bare", BARE.load(Relaxed));
    row.hex_u64("sown_tv_made_sum", MADE_SUM.load(Relaxed));
    LAST.field(row, "sown_tv_last");
    row.u64("sown_tv_placed", PLACED.load(Relaxed));
    row.hex_u64("sown_tv_placed_sum", PLACED_SUM.load(Relaxed));
    row.u64("sown_tv_unplaced", UNPLACED.load(Relaxed));
    row.hex_u64("sown_tv_unplaced_ship", UNPLACED_SHIP.load(Relaxed));
    row.u64("sown_tv_by_dock", BY_DOCK.load(Relaxed));
    row.u64("sown_tv_no_dock", NO_DOCK.load(Relaxed));
    row.u64("sown_tv_beside", BESIDE.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_tv_dead", DEAD.load(Relaxed));
    row.u64("sown_tv_ended", ENDED.load(Relaxed));
    row.u64("sown_tv_at_home", AT_HOME.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_tv_state", STATE.load(Relaxed));
    for (name, value) in [
        ("sown_tv_told", &TOLD),
        ("sown_tv_looks", &LOOKS),
        ("sown_tv_moved", &MOVED),
        ("sown_tv_new", &NEW),
        ("sown_tv_as_is", &AS_IS),
        ("sown_tv_nameless", &NAMELESS),
        ("sown_tv_elsewhere", &ELSEWHERE),
        ("sown_tv_nothing", &NOTHING_THERE),
        ("sown_tv_full", &FULL),
        ("sown_tv_all", &ALL),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_tv_begun", BEGUN.load(Relaxed));
    row.hex_u64("sown_tv_sum", SUM.load(Relaxed));
}
