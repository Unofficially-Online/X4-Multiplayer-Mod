//! WHAT A PLAYER'S SHIP COMPUTER DOES BEGINS ANEW ON EVERY PC WHEN THEIR SECTOR BECOMES EVERYBODY'S. X4 has three scripts for
//! the player's own ship, and the computer runs them, a person who hangs on the player and sits at no post: its autopilot, a
//! landing by the docking computer, and every take-off. In a sector with an owner they run on its owner's PC alone, as all
//! scripts do (`hold`). The other PCs have a copy that began with the same key press and never ran a line. The hand-over
//! ends the scripts of everybody at a post and has them begin anew (`travel`), and knew nothing of these.
//! MEASURED (docks11-guest1, 0511, both logs): a player asked to take off in step 1,951, while their sector was being handed
//! over. X4 said yes, and 1,700 steps later, behind the opening, the ship lay in its dock still, without the menu, for X4
//! believed that it was taking off: a script that begins while its sector is shut loses its first wake for good. In open space
//! and in a sector of one's own the same takes some 120 to 210 steps.
//! READING, no game has shown it: behind an opening the autopilot went on on one PC alone, and the ship flew two ways at its
//! next order. And when it came to its end in a sector with an owner, X4 cleared the player's word that it flies on that PC
//! alone; the others still took the ship for one on its autopilot at the next meeting.
//!
//! So whoever works the sector out tells what the computer does, whenever that changes (`records::COMPUTER`): the script,
//! where the autopilot goes, whether X4 takes the ship for one on its autopilot, and the throttle. When it ended there by
//! itself, it ends on the others in the record's step (`follow`).
//! In the step in which the sector is that PC's no longer, before X4 runs any script, every PC ends what it has of it and
//! begins what was told last (`settle`). Nobody waits for a record then: all have the same in the same step. X4's own last
//! lines of these scripts are not run: only one PC's copy has anything to clean up, and one of them lets the ship out of its
//! dock at once. What they would give back is given back everywhere by then: the books of the docks (`books`), the places in
//! the zones (`spaces`).
//! X4's STOP OF THE AUTOPILOT IS A CLICK, TOO, and our own must not be taken for one. MEASURED (near20-fly and -fly-shot, 0520):
//! player 2's autopilot ended by itself on PC 2; in the record's step PC 1 called the stop for them, and the capture of clicks
//! took it for one of player 1: nothing was done, and all were sent player 1's own stop. PC 1 had player 2 on an autopilot to
//! the next gate, where X4 chose another flight model for the ship than on PC 2, and there the worlds parted. For the records
//! are done while X4's UI is open. So the capture is told that this is none (`no_click`).
//! What was told just before that step and is done behind it is done by all as well, unless the computer has begun or
//! ended something since: then every PC has done so.
//! A press of the autopilot behind the last look of whoever worked the place out was told by nobody. Every PC did it in the same
//! step, so there the computer goes on with what it does here (`goes_on`). READING, no game has shown it: without this a player
//! who switched it on or off in the very last step before their sector was everybody's had to do so once more.
//! A press is newer than a record of a look before it, too. MEASURED (gate31-ep, 0531): player 2 switched their autopilot off and
//! six steps later on again, in a sector that PC 2 worked out. The record that it was off comes some six steps late: five times
//! PC 1 did it right behind the second press and switched the autopilot off there, and the mission scripts heard of an
//! autopilot on PC 2 alone. So a record has the step of its look in it, and does nothing where a press came behind that. Whoever
//! works the place out tells what the computer does behind each press, also when that is no news to them.
//!
//! `sown_co_done` (records) and `sown_co_sum`, made of them, `sown_co_begun` (scripts begun anew), `sown_co_over` (nothing was
//! to begin) and `sown_co_late` (a record done behind that step) are the same on every PC; `_begun` above 0 says that this
//! stands; so are `sown_co_pressed`, those settled by such a press, and `sown_co_older`, records older than a press. Each PC's
//! own: `sown_co_told`, and `sown_co_ended`, where another PC's computer came to its end. Goal 0: `_strange`, a script that is none of the three, which ends, and `_short`, one
//! that could not begin here. `sown_co_off`: autopilots this PC stopped, its own number; `sown_co_stays`: those that were on
//! still behind it, the goal is 0. `sown_co_words` and `_us`: how often X4 was asked for a player's words, and the time of it.
//! Later than in X4: a take-off or an autopilot asked for while the sector is handed over begins when it opens.
//! Not covered: a save made while sectors have owners has the copy that never ran, so whoever goes on from it asks once more;
//! what a player does to the throttle in the few steps between the end of their autopilot and its record; what they begin or
//! end in the few steps before a record done late, if another PC works the sector out by then: the record wins, on every PC, but over a
//! press of the autopilot; a take-off or a landing asked for behind that last look, which is to be asked for once more.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{ai_director, ai_script_context, component, player, player_controller, player_input, value};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, mem, os};

use super::berths::function;
use super::comes_out::{self, Press};
use super::events::count;
use super::records::{self, Numbers};
use super::{
    asks, hushed, launched, leave, less, local, may_decide, owner_now, pilot, rests, scans, trade, travel,
    turns, values,
};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::missions::mission_owners;
use crate::players::slots::pilot_slots;

/// X4's scripts for the ship a player flies, from 1; 0: none.
pub(super) const SCRIPTS: [&[u8]; 3] = [b"move.autopilot", b"move.undock", b"order.dock"];
/// The number of the first.
const AUTOPILOT: u8 = 1;
/// Another script than those.
const STRANGE: u8 = 0xff;
/// What the autopilot is given: where it goes, the place there, whether that is the way shown to the player, and whether it may
/// go where they have not been.
const NAMES: [&[u8]; 4] = [b"$target", b"$targetpos", b"$isguidance", b"$useunknown"];

/// (the player, a place for the answer): the player's computer; null: none.
type ComputerFn = extern "C" fn(Address, *mut Address) -> Address;
/// (the computer, the ship, where to, the place there, the way shown, unknown space): ends its scripts and begins this one.
type FlyFn = extern "C" fn(Address, Address, Address, *const Place, u8, u8) -> u64;
/// (the director, a script): it is over, without its last lines.
type RemoveFn = extern "C" fn(Address, Address);
/// (the ship): X4 takes it for one on its autopilot.
type OnFn = extern "C" fn(Address);
/// (the player, end its script, also without one, say so, only ask): it is none any longer.
type OffFn = extern "C" fn(Address, u8, u8, u8, u8) -> u64;

/// See `FlyFn`: what X4's own start of the autopilot calls (0x72bf20).
const FLY: u32 = 0x10b_c1c0;
/// See `RemoveFn`: what X4's end of a person's scripts calls for each, the last called first (0x106fd90).
const REMOVE: u32 = 0x106_f710;
/// See `OnFn`: X4 does it when a landing begins (0x731560).
const ON: u32 = 0xd9_c920;
/// The first two with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655. The third has an address in them that
/// is another in each build, and is checked whole where its bar is ours (players/slots/pilot_death).
const CALLED: [(u32, &CStr); 2] = [
    (FLY, c"8f57b7777e0f84c538be31ca2a30f7de49e9175ce87062afc814946a64c9cbef"),
    (REMOVE, c"75862074f004d21bedc0287a7d7e9097074e9088c48d3c6fdb0fac3988d36779"),
];
/// In a script: it is being ended.
const IS_ENDING: usize = 0x199;
/// Scripts of one computer that call each other, at most.
const CALLS: usize = 32;

/// The number of no script, also of none (`runs`).
const NONE_RUNS: u64 = u64::MAX;
/// Steps from one look at the player's word to the next while the same script runs.
const EACH: u64 = 16;
/// Records that must have room left for others.
const SPARE: usize = 256;
/// The part of a step's random words (`travel::draw`).
const STREAM: u64 = 6;
/// The random word's domain of `SUM`, "X4LCOMPU".
const DOMAIN: u64 = 0x5834_4c43_4f4d_5055;

/// What C does for this file (session/own_snap/sums.h).
#[derive(Clone, Copy)]
#[repr(C)]
struct Doors {
    /// 1: from now on no call is taken for a click of this PC's player; 0: as always. What it was.
    no_click: extern "C" fn(i32) -> i32,
}

/// See `Doors`; None: nothing is captured.
static DOORS: Cell<Option<Doors>> = Cell::new(None);

/// A place as X4 reads it.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place(pub(super) [u32; 4]);

/// What a computer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Does {
    /// The script, by its number.
    pub(super) script: u8,
    /// X4 takes the ship for one on its autopilot.
    pub(super) is_on: bool,
    /// The last two of `NAMES`.
    pub(super) ways: [bool; 2],
    /// Where the autopilot goes, by its key; 0: nowhere, or only this PC has it.
    pub(super) target: u64,
    /// The first four words of `$targetpos`.
    pub(super) at: [u32; 4],
    /// The throttle, its bits.
    pub(super) throttle: u32,
}

impl Does {
    /// Nothing.
    pub(super) const NOTHING: Self =
        Self { script: 0, is_on: false, ways: [false; 2], target: 0, at: [0; 4], throttle: 0 };

    /// The record of it, for the player in `slot`; `looked`: the step in which it was so.
    pub(super) fn numbers(&self, slot: u32, looked: u64) -> Numbers {
        let marks = [self.is_on, self.ways[0], self.ways[1]];
        let marks = marks.into_iter().rev().fold(0, |all, mark| all << 1 | u64::from(mark));
        let pair = |one: u32, other: u32| u64::from(one) | u64::from(other) << 32;
        let [x, y, z, w] = self.at;
        let what =
            u64::from(slot) | u64::from(self.script) << 8 | marks << 16 | u64::from(self.throttle) << 32;
        [what, self.target, pair(x, y), pair(z, w), looked, 0, 0, 0]
    }

    /// The slot, the step of the look and what is told of it in `numbers`.
    pub(super) fn of(numbers: &Numbers) -> (u32, u64, Self) {
        let &[what, target, xy, zw, looked, ..] = numbers;
        let mark = |at: u32| what >> (16 + at) & 1 == 1;
        let does = Self {
            script: (what >> 8) as u8,
            is_on: mark(0),
            ways: [mark(1), mark(2)],
            target,
            at: [xy as u32, (xy >> 32) as u32, zw as u32, (zw >> 32) as u32],
            throttle: (what >> 32) as u32,
        };
        ((what & 0xff) as u32, looked, does)
    }

    /// Something else than `last`; the throttle alone, which every PC has from the player's own keys, is nothing else.
    pub(super) fn is_news(&self, last: Option<Self>) -> bool {
        last.is_none_or(|last| Self { throttle: last.throttle, ..*self } != last)
    }
}

/// What the record of a PC means, `owner` being whoever works the place of that computer out now, 0: everybody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Told {
    /// It works it out itself.
    ByOwner,
    /// It did when it told this: what all have begun since is not that.
    Late,
    /// So, too, but the computer has begun or ended something since, on every PC.
    Old,
}

impl Told {
    /// See `Told`: `teller` told it; `begun`: the script all PCs began when it was that PC's no longer, `runs`: the one that
    /// runs.
    pub(super) fn when(teller: u32, owner: u32, begun: u64, runs: u64) -> Self {
        match owner {
            owner if owner == teller => Self::ByOwner,
            0 if begun != runs => Self::Old,
            _ => Self::Late,
        }
    }
}

/// What is known of the computer of one player.
struct Known {
    /// Whoever worked its place out in the last step; 0: everybody. The same on every PC.
    owner: Cell<u32>,
    /// What was told last, the same on every PC.
    does: Cell<Option<Does>>,
    /// The script that ran behind the last `settle`, by its number here; 0: none.
    begun: Cell<u64>,
    /// What this PC has told last, while its place is this PC's.
    last: Cell<Option<Does>>,
    /// The script that ran at the last look, by its number here, and whether X4 took the ship for one on its autopilot.
    seen: Cell<(u64, bool)>,
    /// This PC's sector with it was shut (`turns::is_closed`).
    was_shut: Cell<bool>,
    /// The player's last press of the autopilot at the last look; the same on every PC.
    press: Cell<Option<Press>>,
}

impl Known {
    /// Nothing.
    const fn new() -> Self {
        Self {
            owner: Cell::new(0),
            does: Cell::new(None),
            begun: Cell::new(0),
            last: Cell::new(None),
            seen: Cell::new((0, false)),
            was_shut: Cell::new(false),
            press: Cell::new(None),
        }
    }

    /// See `Known::new`.
    fn forget(&self) {
        self.owner.set(0);
        self.does.set(None);
        self.begun.set(0);
        self.press.set(None);
        self.rests();
    }

    /// What this PC noted while it was the owner says nothing any longer.
    fn rests(&self) {
        self.last.set(None);
        self.seen.set((0, false));
        self.was_shut.set(false);
    }
}

/// By the slots of the players, from 1.
static ALL: [Known; PLAYERS_MAX] = [const { Known::new() }; PLAYERS_MAX];

/// Records this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Records done,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and one number made of them.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Scripts begun anew,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// computers that had nothing to begin,
static OVER: AtomicU64 = AtomicU64::new(0);
/// and records done late (`Told::Late`).
static LATE: AtomicU64 = AtomicU64::new(0);
/// Those that went on with a press nobody had told.
static PRESSED: AtomicU64 = AtomicU64::new(0);
/// Records that did nothing, older than a press (`is_older`).
static OLDER: AtomicU64 = AtomicU64::new(0);
/// Computers of other PCs that came to an end there.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Scripts that are none of `SCRIPTS`.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Scripts that could not begin here, and computers whose player could not be asked.
static SHORT: AtomicU64 = AtomicU64::new(0);
/// Autopilots stopped here because they were off for whoever worked the place out,
static STOPPED: AtomicU64 = AtomicU64::new(0);
/// and those that were on still.
static STAYS: AtomicU64 = AtomicU64::new(0);
/// How often X4 was asked for a player's words (`words_of`),
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and the nanoseconds of it all.
static ASKED_NS: AtomicU64 = AtomicU64::new(0);
/// Of them those that were asked both ways for a test's log (`COMPARED`),
static BOTH: AtomicU64 = AtomicU64::new(0);
/// and where the two said another thing: must be none.
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// With a test's log every so manieth step asks both ways. The others do not, so that the log has the shorter way alone, too.
const COMPARED: u64 = 16;

/// Another session begins.
pub(super) fn forget() {
    ALL.iter().for_each(Known::forget);
    let own = [&TOLD, &DONE, &SUM, &BEGUN, &OVER, &LATE, &PRESSED, &OLDER];
    own.into_iter()
        .chain([&ENDED, &STRANGERS, &SHORT, &STOPPED, &STAYS, &ASKED, &ASKED_NS, &BOTH, &UNLIKE])
        .for_each(|own| own.store(0, Relaxed));
}

/// X4's functions are the known ones. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    image::mapped(ON)
        && CALLED.iter().all(|&(rva, digest)| {
            image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
        })
}

/// The computer of `player`; None: there is none.
pub(super) fn computer_of(player: Address) -> Option<Address> {
    let mut found = Address::NULL;
    player::proposed::function::FIND_SPEAKER.as_c_fn::<ComputerFn>()(player, &mut found);
    Some(found).filter(|own| !own.is_null())
}

/// The script `computer` began first, by its number here; 0: none.
fn runs(computer: Address) -> u64 {
    first(computer).map_or(0, |(_, own)| own.offset(ai_script_context::ID).load_plain::<u64>())
}

/// The script `computer` began first: its place on the call stack, and itself.
pub(super) fn first(computer: Address) -> Option<(Address, Address)> {
    let state = rests::stack(computer).last()?;
    rests::context(state).map(|own| (state, own))
}

/// `body` as X4 does it for the player in `slot`: their words stand where X4 looks for its own player's. Nothing X4 does in it
/// is a click.
fn as_player<R: Default>(slot: u32, body: impl FnOnce() -> R) -> Option<R> {
    let did = mission_owners::as_player(slot, || no_click(body));
    if did.is_none() {
        count(&SHORT);
    }
    did
}

/// `words_of` by X4's words about its own player, which become this slot's for it. Behind the scripts that waits for the paths looked
/// for beside them (`hold::Cause::Scope`).
fn words_as_player(slot: u32) -> Option<(bool, u32)> {
    as_player(slot, || {
        (is_on_autopilot(), image::load_value::<u32>(&player_input::global::THROTTLE_SETPOINT))
    })
}

/// `words_of` where that slot's words are kept meanwhile, None: they are in X4's place just now, or nobody sits there.
fn words_kept(slot: u32) -> Option<(bool, u32)> {
    pilot_slots::pilot_words(slot).map(|(ship, throttle)| (ship != 0, throttle))
}

/// X4 takes the ship of the player in `slot` for one on its autopilot, and their throttle.
fn words_of(slot: u32) -> Option<(bool, u32)> {
    let from = os::now_ns();
    let shorter = || words_kept(slot).or_else(|| words_as_player(slot));
    let words = less::answer(less::Part::Words, shorter, || words_as_player(slot));
    if asks::wanted()
        && gate::tick().is_multiple_of(COMPARED)
        && let Some(kept) = words_kept(slot)
    {
        count(&BOTH);
        if Some(kept) != words_as_player(slot) {
            count(&UNLIKE);
        }
    }
    ASKED.fetch_add(1, Relaxed);
    ASKED_NS.fetch_add(os::now_ns().saturating_sub(from), Relaxed);
    words
}

/// The player in `slot` has their ship on its autopilot, as X4 sees it on this PC.
pub(super) fn is_on(slot: u32) -> bool {
    words_of(slot).is_some_and(|(is_on, _)| is_on)
}

/// Every PC, before the state of the ship of the player in `slot` goes in: X4 takes it for one on its autopilot as whoever worked
/// it out does (`is_on`). Only the word: what their computer does begins with `settle`, before the next scripts. Whether it was
/// otherwise here; None: that player could not be asked.
pub(super) fn takes_over(slot: u32, is_on: bool) -> Option<bool> {
    let player = Some(scans::player_in(slot)).filter(|own| !own.is_null())?;
    as_player(slot, || {
        let was = is_on_autopilot();
        let throttle = image::load_value::<u32>(&player_input::global::THROTTLE_SETPOINT);
        level(player, &Does { is_on, throttle, ..Does::NOTHING });
        was != is_on
    })
}

/// In a player's scope: X4 takes their ship for one on its autopilot.
pub(super) fn is_on_autopilot() -> bool {
    image::load_value::<u64>(&player::global::AUTOPILOT_SHIP_ID) != 0
}

/// What `computer` does, by its script alone.
fn script_of(computer: Address) -> Does {
    let Some((state, _)) = first(computer) else { return Does::NOTHING };
    let number = SCRIPTS.iter().position(|name| rests::is(state, name)).map_or(STRANGE, |at| at as u8 + 1);
    if number != AUTOPILOT {
        return Does { script: number, ..Does::NOTHING };
    }
    let [target, at, shown, unknown] = NAMES.map(|name| rests::variable(state, name));
    let is_so = |held: Option<(u32, u64)>| held.is_some_and(|(_, what)| what as u32 != 0);
    let named = target.filter(|&(kind, _)| kind == value::TYPE_COMPONENT);
    let place = at.filter(|&(kind, what)| kind == value::proposed::SCRIPT_VALUE_TAG_POSITION && what != 0);
    Does {
        script: number,
        ways: [is_so(shown), is_so(unknown)],
        target: named.and_then(|(_, runtime)| leave::key_told(runtime)).unwrap_or(0),
        at: place.map_or([0; 4], |(_, own)| values::place_in(Address::new(own as usize))),
        ..Does::NOTHING
    }
}

/// What `computer` of the player in `slot` does here.
fn look(slot: u32, computer: Address) -> Does {
    let (is_on, throttle) = words_of(slot).unwrap_or_default();
    Does { is_on, throttle, ..script_of(computer) }
}

/// One PC worked out the place of the player in `slot` when X4's scripts ran last. Where it is that PC's no longer, what their
/// computer does begins anew before the scripts of this step (`before_scripts`). The same on every PC in the same step.
pub(super) fn is_to_settle(slot: u32) -> bool {
    (slot as usize).checked_sub(1).and_then(|at| ALL.get(at)).is_some_and(|known| known.owner.get() != 0)
}

/// Every PC in every step, before X4 runs any script: whose place each player's computer is in now. In the step in which it is
/// that PC's no longer all begin what it told last. Whoever works the place out tells what the computer does.
pub(super) fn before_scripts() {
    if !may_decide() {
        return;
    }
    let own_slot = view_points::local_slot_now();
    for (slot, known) in (1..).zip(&ALL) {
        let player = scans::player_in(slot);
        if player.is_null() {
            known.forget();
            continue;
        }
        let sector = local::sector_key(player.value());
        let owner = owner_now(sector);
        let before = known.owner.get();
        known.owner.set(owner);
        let press = comes_out::last_press(slot);
        let is_pressed = press != known.press.get();
        known.press.set(press);
        if before == 0 && owner == 0 {
            continue;
        }
        let Some(computer) = computer_of(player) else { continue };
        if before != owner {
            known.rests();
            let told = known.does.get().filter(|_| before != 0);
            if let Some(does) = goes_on(told, is_pressed, || look(slot, computer)) {
                note(settle(slot, known, player, computer, &does));
                if is_pressed {
                    known.begun.set(NONE_RUNS); // a record that is still on its way is older than the press (`Told::Old`)
                }
            }
            if owner != 0 {
                // All have the same now. Whoever has it from now on tells it all the same.
                known.does.set(Some(look(slot, computer)));
            }
        }
        if owner != 0 && owner == own_slot {
            if is_pressed {
                known.last.set(None); // the records before it do nothing (`is_older`), so this is told in any case
            }
            watch(slot, known, player, computer, sector);
        }
    }
}

/// What a computer goes on with where its place is no longer that of the PC which `told` something last: that, or what it does
/// `here` when its player pressed the autopilot (`is_pressed`) since that PC looked last. The same on every PC.
pub(super) fn goes_on(told: Option<Does>, is_pressed: bool, here: impl FnOnce() -> Does) -> Option<Does> {
    told.map(|told| {
        if !is_pressed {
            return told;
        }
        count(&PRESSED);
        here()
    })
}

/// A look at a computer in step `looked` is older than its player's last press of the autopilot. In a step the presses are done
/// first, then the records, and the look comes behind both: one in the step of the press has seen it.
pub(super) fn is_older(looked: u64, press: Option<Press>) -> bool {
    press.is_some_and(|(tick, _)| tick > looked)
}

/// The PC that works out the place of `computer`, the sector `sector`: tell what it does, if that is news.
fn watch(slot: u32, known: &Known, player: Address, computer: Address, sector: u64) {
    // A hand-over that was called off: what the script waited for while the sector was shut is lost (`hold`).
    let is_shut = turns::is_closed(sector);
    if known.was_shut.get() && !is_shut {
        let does = look(slot, computer);
        local::by_some(|| _ = settle(slot, known, player, computer, &does));
    }
    known.was_shut.set(is_shut);
    let runs = runs(computer);
    let (last, was_on) = known.seen.get();
    let does = if last != runs || known.last.get().is_none() || gate::tick().is_multiple_of(EACH) {
        look(slot, computer)
    } else {
        let throttle = known.last.get().map_or(0, |last| last.throttle);
        Does { is_on: was_on, throttle, ..script_of(computer) }
    };
    known.seen.set((runs, does.is_on));
    if does.is_news(known.last.get())
        && records::free() > SPARE
        && records::tell(records::COMPUTER, &does.numbers(slot, gate::tick()))
    {
        known.last.set(Some(does));
        count(&TOLD);
    }
}

/// Every PC in the same step: what the computer of a player does, as the PC in slot `teller` told it.
pub(super) fn go(teller: u32, _: u8, numbers: &Numbers) {
    let (slot, looked, does) = Does::of(numbers);
    count(&DONE);
    let sum = lockstep::seed(
        SUM.load(Relaxed) ^ DOMAIN,
        gate::tick(),
        numbers[0],
        numbers[1],
        numbers[2],
        numbers[3],
    );
    SUM.store(sum, Relaxed);
    if is_older(looked, comes_out::last_press(slot)) {
        return count(&OLDER);
    }
    let Some(known) = (slot as usize).checked_sub(1).and_then(|at| ALL.get(at)) else { return };
    let player = scans::player_in(slot);
    let Some(computer) = Some(player).filter(|own| !own.is_null()).and_then(computer_of) else { return };
    match Told::when(teller, known.owner.get(), known.begun.get(), runs(computer)) {
        Told::ByOwner => {
            known.does.set(Some(does));
            if teller != view_points::local_slot_now() {
                follow(slot, player, computer, &does);
            }
        }
        Told::Late => {
            count(&LATE);
            known.does.set(Some(does));
            note(settle(slot, known, player, computer, &does));
        }
        Told::Old => {}
    }
}

/// Another PC than the one that works it out: when `computer` has come to an end there, its copy ends, and X4 takes the ship
/// for one on its autopilot no longer. A player who ended it with a key has done so here in the same step.
fn follow(slot: u32, player: Address, computer: Address, does: &Does) {
    let has_copy = does.script == 0 && runs(computer) != 0;
    if does.is_on && !has_copy {
        return;
    }
    let ended = as_player(slot, || {
        let was_on = !does.is_on && is_on_autopilot();
        if has_copy {
            local::by_some(|| hushed::ending(|| trade::ending(computer, false, || end(computer))));
        }
        if was_on {
            level(player, does);
        }
        was_on || has_copy
    });
    ENDED.fetch_add(ended.unwrap_or(false).into(), Relaxed);
}

/// `computer` of `player` ends what it does here and begins what `does` says. Whether it began something; None: that player
/// could not be asked.
fn settle(slot: u32, known: &Known, player: Address, computer: Address, does: &Does) -> Option<bool> {
    let mut has_begun = None;
    let as_is = leave::is_as_is(); // in a record's step the records behind this one are done as before
    travel::between_steps(|| {
        travel::draw(STREAM, u64::from(slot));
        has_begun = as_player(slot, || {
            local::by_some(|| hushed::ending(|| trade::ending(computer, false, || end(computer))));
            begin(player, computer, does)
        });
    });
    leave::as_is(as_is);
    known.begun.set(runs(computer));
    has_begun
}

/// Every PC has done `settle` in the same step: count it.
fn note(has_begun: Option<bool>) {
    match has_begun {
        Some(true) => count(&BEGUN),
        Some(false) => count(&OVER),
        None => {}
    }
}

/// `computer` of `player` begins what `does` says, in that player's scope. False: nothing.
fn begin(player: Address, computer: Address, does: &Does) -> bool {
    let is_off = Does { is_on: false, ..*does };
    let Some(name) = usize::from(does.script).checked_sub(1).and_then(|at| SCRIPTS.get(at)) else {
        STRANGERS.fetch_add((does.script == STRANGE).into(), Relaxed);
        level(player, &is_off);
        return false;
    };
    if does.script != AUTOPILOT {
        level(player, does);
        let begins = pilot::start_named(computer, name);
        SHORT.fetch_add((!begins).into(), Relaxed);
        return begins;
    }
    let ends = ship_of(player).zip(leave::here(does.target)).filter(|(ship, target)| ship != target);
    let Some((ship, target)) = ends.filter(|_| does.is_on) else {
        // Its player has it no longer, or it goes where nobody else can.
        SHORT.fetch_add(does.is_on.into(), Relaxed);
        level(player, &is_off);
        return false;
    };
    level(player, does);
    let [is_shown, is_unknown] = does.ways.map(u8::from);
    let begins = function::<FlyFn>(FLY)(computer, ship, target, &Place(does.at), is_shown, is_unknown) != 0;
    SHORT.fetch_add((!begins).into(), Relaxed);
    begins
}

/// The ship `player` is in.
fn ship_of(player: Address) -> Option<Address> {
    let parent = |of: &Address| {
        Some(of.offset(component::PARENT.offset).load_plain::<Address>()).filter(|own| !own.is_null())
    };
    core::iter::successors(parent(&player), parent).take(CALLS).find(|&own| pilot::is_ship(own))
}

/// `run`, with `door` open for it: see `Doors::no_click`.
pub(super) fn past<R: Default>(door: impl Fn(i32) -> i32, run: impl FnOnce() -> R) -> R {
    let before = door(1);
    guard::finally(run, || _ = door(before))
}

/// What `run` calls of X4 is done here, and nobody's click: X4's stop of the autopilot, and the end of a travel drive that its
/// start may bring with it (0xd9c250).
fn no_click<R: Default>(run: impl FnOnce() -> R) -> R {
    match DOORS.get() {
        Some(doors) => past(|on| (doors.no_click)(on), run),
        None => run(),
    }
}

/// X4 takes the ship of `player` for one on its autopilot as `does` says, in that player's scope. Where that ends the throttle
/// is as its script has left it. Not every PC has something to do here.
fn level(player: Address, does: &Does) {
    if is_on_autopilot() == does.is_on {
        return;
    }
    if does.is_on {
        if let Some(ship) = ship_of(player) {
            local::by_some(|| function::<OnFn>(ON)(ship));
        }
        return;
    }
    let off = player::proposed::function::STOP_AUTOPILOT.as_c_fn::<OffFn>();
    // All heard it when it was so on the PC that worked it out. Now a mission script would hear it on some PCs alone, and X4
    // says so inside this call, past its queue (`theirs`): no script hears it.
    launched::quietly(Address::NULL, || _ = off(player, 0, 0, 0, 0));
    count(&STOPPED);
    STAYS.fetch_add(is_on_autopilot().into(), Relaxed);
    let throttle = f32::from_bits(does.throttle);
    if throttle.is_finite() {
        image::store_value(&player_input::global::THROTTLE_SETPOINT, throttle);
        if throttle.abs() >= 0.0001 {
            image::store_value(&player_controller::global::INPUT_FULL_STOP, 0u8);
        }
    }
}

/// The scripts of `computer` are over, without their last lines: X4's own way (0x106fd90) but for these.
fn end(computer: Address) {
    let director = image::load_global(&ai_director::global::INSTANCE);
    if director.is_null() {
        return;
    }
    let mut all = [Address::NULL; CALLS];
    let mut many = 0;
    for own in rests::stack(computer).filter_map(rests::context).take(CALLS) {
        all[many] = own;
        many += 1;
    }
    all[..many].iter().for_each(|own| own.offset(IS_ENDING).store_plain::<u8>(1));
    // The one that was called last goes first.
    all[..many].iter().for_each(|&own| function::<RemoveFn>(REMOVE)(director, own));
}

/// The part of the row of what players do (`player_fields`).
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_co_told", TOLD.load(Relaxed));
    row.u64("sown_co_done", DONE.load(Relaxed));
    row.hex_u64("sown_co_sum", SUM.load(Relaxed));
    row.u64("sown_co_begun", BEGUN.load(Relaxed));
    row.u64("sown_co_over", OVER.load(Relaxed));
    row.u64("sown_co_late", LATE.load(Relaxed));
    row.u64("sown_co_ended", ENDED.load(Relaxed));
    row.u64("sown_co_strange", STRANGERS.load(Relaxed));
    row.u64("sown_co_short", SHORT.load(Relaxed));
}

/// The part of the newest row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_co_off", STOPPED.load(Relaxed));
    row.u64("sown_co_stays", STAYS.load(Relaxed));
    row.u64("sown_co_pressed", PRESSED.load(Relaxed));
    row.u64("sown_co_older", OLDER.load(Relaxed));
    row.u64("sown_co_words", ASKED.load(Relaxed));
    row.u64("sown_co_words_us", ASKED_NS.load(Relaxed) / 1_000);
}

/// The part of the `PERF_SINCE` row: `sown_co_both`, a player's words asked both ways for a test's log, and `sown_co_unlike`, those that
/// were another thing where they are kept than as X4's player: must be none.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_co_both", BOTH.load(Relaxed)).u64("sown_co_unlike", UNLIKE.load(Relaxed));
}

/// For session/own_snap/sums.h.
mod to_c {
    x4::c_api_function! { [] x4sown computers_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}
