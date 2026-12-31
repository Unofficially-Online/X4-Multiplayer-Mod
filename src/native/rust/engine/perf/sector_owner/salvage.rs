//! A ship that collects wrecks asks X4 for some at a place of a sector. X4 looks for those that are there. When there are
//! none, it makes one out of what the region has, and a zone for it. A script of an owned sector may ask so for a sector
//! that every PC works out: the wreck was made on its owner's PC alone then (MEASURED, s73-new, step 1,037: a zone too
//! many there, for less than 64 steps. MEASURED, hl91-ways, step 1,332: every PC made a zone beside that one in the same
//! step, with two shared numbers more on the owner's PC, and out of step they were).
//! So X4 makes none there for such a script, ever. It hears that there are none, as it does in X4 where a player looks on,
//! and its wish is told (`records`). In the record's step every PC has X4 make the wreck. X4's script idles a while (17 to
//! 71 seconds) and looks again; then it finds that wreck, or gets it from here (`Wishes::looks`). A ship has one wish at a
//! time. What cannot be told is none, too (`sown_sv_none` counts every such answer): a ship only this PC knows, a place
//! measured from something else than the sector.
//! What X4 makes out of a region stays there only while somebody holds it: where a player is, it takes away in the next step
//! what is too far off to be seen and held by nobody. In X4 the order to collect it holds it at once; here that order comes
//! up to a minute later (READING, v3-scripts). So every PC holds the wreck in the record's step, and lets go of it in the same
//! later step (`HELD`), whoever has it by then. X4 counts who holds something, so what scripts do meanwhile does not matter.
//! When somebody joins all are let go before the save is made: whoever joins has no list of them.
//! With `X4MP_SECTOR_WAITS=1`, the host's, the script sleeps instead, half a second at a time. When it wakes it does the same
//! action once more, and gets that wreck, or none if X4 has nothing to make one of. To X4 it sleeps as in one of its own
//! `wait`s: such a one is named as what it waits for, and the next action is the one that asked. SUCH A SCRIPT WAITS LONGER
//! THAN ONE STEP, here and where a scout has shot a lock box open (`doings`). What a game's scripts do later than in X4 is
//! the owner of this mod's to allow, and one step is what is allowed. So nobody sleeps without that switch, and the scout
//! looks at once for what fell out.
//! X4's order to collect wrecks around a place asks when its ship is in that sector. In a sector another PC works out X4
//! makes the wreck as ever, on that PC alone. No turn makes it on the others: the record of `region_things` does.
//! Not covered: a script every PC runs that asks for wrecks in an owned sector hears that there are none (`safe`), until its
//! ship has come there. And a player whose ship
//! hears that there are none reads so at its order, until it has looked again. A wreck that is held while the game is saved
//! may stay held in that save.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{ai_script_context, component, exec_state, mining, scripts, wait_action};
use x4::{Address, Cell, Row, float, gate, image, net, registry};

use super::ahead::now;
use super::commands::{Runs, runs};
use super::events::count;
use super::gives::key_at;
use super::records::{self, Numbers};
use super::trade::{self, deal};
use super::values::Fresh;
use super::wishes::Asks;
use super::{Decides, built, decides, leave, local, offered, safe};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::md::script_rng;

/// X4 makes a rock or a wreck out of what a region has: the sector, where the answer goes, the place, what that is
/// measured from, three marks of what is to be done with it, a number X4 does not read, the ware. The answer is null when
/// there is nothing to make it of.
pub(super) type MakeFn =
    extern "C" fn(Address, Address, Address, Address, u8, u8, u8, u64, Address) -> Address;
/// X4 counts one more who holds what it made out of a region, or one less.
type HoldFn = extern "C" fn(Address, u8) -> u64;
/// A script wakes at a time: its context, what for, the game time.
type WakeFn = extern "C" fn(Address, u32, f64);

/// The switch: a script may wait longer than one step.
const SWITCH: &CStr = c"X4MP_SECTOR_WAITS";
/// Metres from one place a record can name to the next,
const GRID: f64 = 2.0;
/// and how many of them there are along each axis: a thousand kilometres to either side.
const PLACES: i64 = 1 << BITS;
/// The bits of one.
const BITS: u32 = 20;
/// Ships that are remembered, at most.
const SHIPS: usize = 32;
/// Actions of a script looked at, at most.
const ACTIONS: usize = 8_192;
/// What a script wakes for when its time has come.
const TIME: u32 = 2;
/// It sleeps so many seconds before it asks again.
const REST: f64 = 0.5;
/// The record comes within so many steps, or never.
pub(super) const PATIENCE: u64 = 600;
/// Who asked for a wreck takes it within so many steps, or not at all.
pub(super) const SOON: u64 = 120;
/// Who does not sleep looks again within so many steps, five minutes: until then the wreck made for it is kept for it.
pub(super) const KEPT: u64 = 6_000;
/// Where there was nothing to make one of, the same ship asks anew after so many steps, a minute.
pub(super) const REPOSE: u64 = 1_200;
/// Every PC holds a wreck for so many steps: until who wished for it can have it no longer, and what it told of it is done.
pub(super) const HELD: u64 = KEPT + PATIENCE;
/// Wrecks held at one time, at most.
const HOLDS: usize = 256;
/// In an action that waits: what it does when somebody comes near, null: nothing;
const NEARER: usize = 0x50;
/// and the type of how long it takes, 0: it has no end.
const LASTS: usize = wait_action::DURATION_EXPRESSION + 8;

/// See `SWITCH`.
static MAY_WAIT: AtomicBool = AtomicBool::new(false);
/// What the ships of this PC's sectors asked for.
static ASKS: Asks = Asks::new();
/// They.
static WISHES: Wishes<SHIPS> = Wishes::new();
/// The wrecks every PC holds.
static HOLD: Holds<HOLDS> = Holds::new();
/// Times a script of an owned sector heard that there are none in another one.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Times a script slept until its wreck was there.
static SLEPT: AtomicU64 = AtomicU64::new(0);
/// Wrecks given to who asked for them.
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// Wrecks every PC took hold of,
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// and let go of. Both the same on every PC.
static LET_GO: AtomicU64 = AtomicU64::new(0);
/// Every wish, with what came of it: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// What is known of a wish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    /// Its record is on its way.
    NotYet,
    /// This wreck was made, by its runtime ID.
    Wreck(u64),
    /// There is nothing to make one of.
    Nothing,
}

/// What a script that asks is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    /// The wish is new: every PC hears of it.
    Tell,
    /// It is on its way.
    Wait,
    /// This wreck.
    Wreck(u64),
    /// There is none.
    Nothing,
    /// It cannot sleep for this wish, or there is no room for it.
    Alone,
}

/// A ship that asked for a wreck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Wish {
    /// Its key; 0: a free place.
    ship: u64,
    /// The sector, the place and the ware.
    what: [u64; 3],
    /// What came of it.
    came: Came,
    /// The step it asked in, or got its answer in.
    since: u64,
}

impl Wish {
    /// A free place.
    const NONE: Self = Self { ship: 0, what: [0; 3], came: Came::NotYet, since: 0 };
}

/// The ships that asked, on the PC that runs their scripts.
pub(super) struct Wishes<const N: usize>([Cell<Wish>; N]);

impl<const N: usize> Wishes<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(Wish::NONE) }; N])
    }

    /// The ship `ship` asks for `what` in step `tick`. One that comes back from its sleep and asks for another place in that
    /// sector has one that is thrown by dice, or flies with it: it is the same wish. For another sector or ware it is not,
    /// and as it may do so each time, and sleep for ever, it does not sleep for that one.
    pub(super) fn asks(&self, ship: u64, what: [u64; 3], tick: u64) -> Answer {
        let is_old = |own: Wish| own.ship == 0 || tick > own.since + PATIENCE;
        let kept = self.0.iter().find(|at| at.get().ship == ship);
        let Some(at) = kept.or_else(|| self.0.iter().find(|at| is_old(at.get()))) else {
            return Answer::Alone;
        };
        let own = at.get();
        let is_soon = tick <= own.since + SOON;
        let is_same = [own.what[0], own.what[2]] == [what[0], what[2]];
        if own.ship == ship && !is_same && (is_soon || own.came == Came::NotYet && !is_old(own)) {
            at.set(Wish::NONE);
            return Answer::Alone;
        }
        if own.ship == ship && is_same {
            match own.came {
                Came::NotYet if !is_old(own) => return Answer::Wait,
                Came::NotYet => {
                    at.set(Wish::NONE);
                    return Answer::Alone;
                }
                Came::Wreck(wreck) if is_soon => {
                    at.set(Wish::NONE);
                    return Answer::Wreck(wreck);
                }
                Came::Nothing if is_soon => {
                    at.set(Wish::NONE);
                    return Answer::Nothing;
                }
                _ => {}
            }
        }
        at.set(Wish { ship, what, came: Came::NotYet, since: tick });
        Answer::Tell
    }

    /// The same for a script that does not sleep. `Tell` and `Wait`: it hears that there are none, and looks again when it
    /// does so in X4. Until then its wreck is kept for it, as long as that `is_there`. While a wish is on its way the ship
    /// has no other one.
    pub(super) fn looks(
        &self,
        ship: u64,
        what: [u64; 3],
        tick: u64,
        is_there: impl Fn(u64) -> bool,
    ) -> Answer {
        let is_old = |own: Wish| match own.came {
            _ if own.ship == 0 => true,
            Came::NotYet => tick > own.since + PATIENCE,
            Came::Nothing => tick > own.since + REPOSE,
            Came::Wreck(wreck) => tick > own.since + KEPT || !is_there(wreck),
        };
        let kept = self.0.iter().find(|at| at.get().ship == ship);
        let Some(at) = kept.or_else(|| self.0.iter().find(|at| is_old(at.get()))) else {
            return Answer::Alone;
        };
        let own = at.get();
        let is_same = [own.what[0], own.what[2]] == [what[0], what[2]];
        match own.came {
            _ if is_old(own) => {}
            Came::NotYet => return Answer::Wait,
            Came::Nothing if is_same => return Answer::Nothing,
            Came::Wreck(wreck) if is_same => {
                at.set(Wish::NONE);
                return Answer::Wreck(wreck);
            }
            _ => {}
        }
        at.set(Wish { ship, what, came: Came::NotYet, since: tick });
        Answer::Tell
    }

    /// The record of `ship` for `what` is done in step `tick`: this wreck was made, 0: none.
    pub(super) fn came(&self, ship: u64, what: [u64; 3], wreck: u64, tick: u64) {
        let is_it = |own: Wish| own.ship == ship && own.what == what && own.came == Came::NotYet;
        if let Some(at) = self.0.iter().find(|at| ship != 0 && is_it(at.get())) {
            let came = if wreck == 0 { Came::Nothing } else { Came::Wreck(wreck) };
            at.set(Wish { came, since: tick, ..at.get() });
        }
    }

    /// `ship` asks for nothing any longer.
    fn forget(&self, ship: u64) {
        self.0.iter().filter(|at| at.get().ship == ship).for_each(|at| at.set(Wish::NONE));
    }

    /// Nobody asked.
    fn clear(&self) {
        self.0.iter().for_each(|at| at.set(Wish::NONE));
    }
}

/// The wrecks every PC holds, by runtime ID, each with the step it was made in; 0: a free place. The same on every PC.
pub(super) struct Holds<const N: usize>([Cell<(u64, u64)>; N]);

impl<const N: usize> Holds<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0)) }; N])
    }

    /// `wreck`, made in step `tick`, is held from now on. The one that has to go for it when there is no room: the oldest.
    pub(super) fn add(&self, wreck: u64, tick: u64) -> Option<u64> {
        let at = self.0.iter().min_by_key(|at| at.get().1)?; // a free place has step 0
        let (before, since) = at.get();
        at.set((wreck, tick));
        (since != 0).then_some(before)
    }

    /// In step `tick` those go that were held long enough, or all of them: each is handed to `goes`.
    pub(super) fn end(&self, tick: u64, are_all: bool, mut goes: impl FnMut(u64)) {
        let is_over = |&(_, since): &(u64, u64)| since != 0 && (are_all || tick >= since + HELD);
        for at in self.0.iter().filter(|at| is_over(&at.get())) {
            let (wreck, _) = at.get();
            at.set((0, 0));
            goes(wreck);
        }
    }

    /// Another world.
    fn clear(&self) {
        self.0.iter().for_each(|at| at.set((0, 0)));
    }
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    MAY_WAIT.store(text.get(..length) == Some(b"1"), Relaxed);
    ASKS.forget();
    WISHES.clear();
    HOLD.clear();
    SUM.store(0, Relaxed);
}

/// Changes lost here. More than 0: out of step.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// The place `place` of a sector and the marks, in one number. None: it is too far out.
pub(super) fn packed(place: [f32; 3], marks: [u8; 3]) -> Option<u64> {
    let mut all = 0;
    for metres in place {
        let at = float::to_i64_c(f64::from(metres) / GRID).wrapping_add(PLACES / 2);
        if !(0..PLACES).contains(&at) {
            return None;
        }
        all = all << BITS | at as u64;
    }
    Some(marks.into_iter().fold(all, |all, mark| all << 1 | u64::from(mark != 0)))
}

/// See `packed`.
pub(super) fn unpacked(all: u64) -> ([f32; 3], [u8; 3]) {
    let axis = |nth: u32| {
        let at = (all >> (3 + nth * BITS)) as i64 & (PLACES - 1);
        ((at - PLACES / 2) as f64 * GRID) as f32
    };
    ([axis(2), axis(1), axis(0)], [2, 1, 0].map(|nth| (all >> nth & 1) as u8))
}

/// X4's own function.
fn x4s() -> MakeFn {
    mining::proposed::function::FIND_REGION_OBJECT.as_c_fn::<MakeFn>()
}

/// A script found no wreck and no rock at a place, and X4 would make one.
pub(super) extern "C" fn on_make(
    sector: Address,
    to: Address,
    place: Address,
    space: Address,
    first: u8,
    second: u8,
    third: u8,
    unread: u64,
    ware: Address,
) -> Address {
    let all = || x4s()(sector, to, place, space, first, second, third, unread, ware);
    let from_outside = offered::answer(|| {
        all();
        to.load_plain::<Address>()
    });
    if let Some(wreck) = from_outside {
        to.store_plain::<Address>(wreck);
        return to;
    }
    let is_wish = safe::is_ours()
        && runs() == Runs::Here
        && decides(local::sector_key(sector.value())) == Decides::Everyone;
    if is_wish {
        let what = if space == sector { what(sector, place, [first, second, third], ware) } else { None };
        let wreck =
            what.and_then(|(ship, what)| if may_wait() { sleeps(ship, what) } else { looks(ship, what) });
        to.store_plain::<Address>(wreck.unwrap_or_else(|| {
            count(&NONE);
            Address::NULL
        }));
        return to;
    }
    all()
}

/// The key of the ship whose script runs now, and what it asks for. None: that cannot be told.
fn what(sector: Address, place: Address, marks: [u8; 3], ware: Address) -> Option<(u64, [u64; 3])> {
    let ship = trade::script().and_then(deal::ship_of).and_then(key_at)?;
    let place = packed(place.read::<[f32; 3]>()?, marks)?;
    let ware = if ware.is_null() { 0 } else { deal::ware_key(ware)? };
    Some((ship, [key_at(sector)?, place, ware]))
}

/// The wreck a script gets that does not sleep. None: it hears that there are none.
fn looks(ship: u64, what: [u64; 3]) -> Option<Address> {
    let is_there = |wreck: u64| registry::find(wreck).is_some();
    let answer = WISHES.looks(ship, what, gate::tick(), is_there);
    if answer == Answer::Tell && !is_told(ship, what) {
        WISHES.forget(ship);
    }
    let Answer::Wreck(wreck) = answer else { return None };
    registry::find(wreck).map(Address::of).inspect(|_| count(&GIVEN))
}

/// What a script gets now that may sleep: a wreck, or null, because there is none or because it sleeps first. None: it
/// cannot sleep.
fn sleeps(ship: u64, what: [u64; 3]) -> Option<Address> {
    let answer = WISHES.asks(ship, what, gate::tick());
    if let Answer::Wreck(wreck) = answer {
        let wreck = registry::find(wreck).map(Address::of);
        return wreck.inspect(|_| count(&GIVEN));
    }
    if answer == Answer::Nothing {
        return Some(Address::NULL);
    }
    let bed = Bed::find().filter(|_| answer != Answer::Alone);
    let sleeps = bed.filter(|_| answer == Answer::Wait || is_told(ship, what));
    if let Some(bed) = sleeps {
        bed.sleep();
        count(&SLEPT);
        return Some(Address::NULL);
    }
    WISHES.forget(ship);
    None
}

/// The wish is on its way. Not so while an earlier one of this ship for that sector is: this one is not told then.
fn is_told(ship: u64, [sector, place, ware]: [u64; 3]) -> bool {
    let before = ASKS.told.load(Relaxed);
    ASKS.ask(records::SALVAGE, Some([ship, sector, place, ware]));
    ASKS.told.load(Relaxed) != before
}

/// A script may wait longer than one step.
pub(super) fn may_wait() -> bool {
    MAY_WAIT.load(Relaxed)
}

/// The script that runs now, as it sleeps until its next look.
pub(super) struct Bed {
    /// Its context,
    context: Address,
    /// what it has done and does next,
    state: Address,
    /// the action it does now,
    own: u64,
    /// one of its own that waits for some time and for nothing else,
    wait: u64,
    /// and the game time.
    now: f64,
}

impl Bed {
    /// None: it cannot sleep, or may not (`may_wait`).
    pub(super) fn find() -> Option<Self> {
        if !may_wait() {
            return None;
        }
        let context = script_rng::open_ai_contexts().next().map(Address::new)?;
        let state = context.offset(ai_script_context::CALL_FRAME).read::<Address>()?;
        let runs = image::address(scripts::global::CURRENT_EXEC_STATE.rva).read::<Address>()?;
        if state.is_null() || state != runs {
            return None;
        }
        let own = state.offset(exec_state::PROGRAM_COUNTER).read::<u64>()?.checked_sub(1)?;
        let program = state.offset(exec_state::PROGRAM).read::<Address>()?;
        let [first, end] = program.read::<[usize; 2]>()?;
        let mut actions = (first..end).step_by(size_of::<usize>()).take(ACTIONS);
        let wait = actions.position(|at| Address::new(at).read::<Address>().is_some_and(is_wait))?;
        Some(Self { context, state, own, wait: wait as u64, now: now()? })
    }

    /// The script goes on in a moment, with the action it does now. X4's loop stops behind it.
    pub(super) fn sleep(self) {
        self.lie(self.own, REST);
    }

    /// The script goes on after so many `seconds`, with what stands behind the action it does now.
    pub(super) fn rest(self, seconds: f64) {
        self.lie(self.own + 1, seconds);
    }

    /// See `sleep` and `rest`: it goes on with its action `next`.
    fn lie(&self, next: u64, seconds: f64) {
        ai_script_context::proposed::function::SET_TIMED_WAKE_10668B0.as_c_fn::<WakeFn>()(
            self.context,
            TIME,
            self.now + seconds,
        );
        self.state.offset(exec_state::PROGRAM_COUNTER).store_plain::<u64>(next);
        self.state.offset(exec_state::BLOCKING_ACTION_INDEX).store_plain::<u64>(self.wait);
        self.state.offset(exec_state::AI_EXEC_STATE_ACTION_START_TIME).store_plain::<f64>(self.now);
        self.state.offset(exec_state::FLAGS).store_plain::<u8>(1);
    }
}

/// `action` waits for some time, for no event, and does nothing when somebody comes near.
fn is_wait(action: Address) -> bool {
    let is_none = |at: usize| action.offset(at).read::<u64>() == Some(0);
    !action.is_null()
        && action.read::<Address>() == Some(image::address(wait_action::global::VTABLE.rva))
        && is_none(wait_action::LISTENERS)
        && is_none(NEARER)
        && action.offset(LASTS).read::<u32>().is_some_and(|kind| kind != 0)
}

/// Every PC, in the record's step: there is a wreck now, for whoever asked for it.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    let mut wreck = 0;
    ASKS.go(slot, kind, numbers, |numbers| {
        wreck = make(numbers).unwrap_or(0);
        let sum = built::more(SUM.load(Relaxed), numbers[1], numbers[2], gate::tick());
        SUM.store(built::more(sum, 0, (wreck != 0).into(), 0), Relaxed);
        wreck != 0
    });
    if wreck != 0 {
        keeps(wreck);
    }
    let &[ship, sector, place, ware, ..] = numbers;
    if slot != view_points::local_slot_now() {
        return;
    }
    if decides(sector) == Decides::Everyone {
        WISHES.came(ship, [sector, place, ware], wreck, gate::tick());
    } else {
        WISHES.forget(ship); // not "there is none": it asks anew, and X4 answers as in any sector with an owner
    }
}

/// Every PC after step `tick`: the wrecks that were held long enough are let go of, and all of them while somebody joins.
pub(super) fn step(tick: u64, joins: bool) {
    HOLD.end(tick, joins, |wreck| holds(wreck, false));
}

/// Every PC in the same step: the thing with the runtime ID `wreck`, 0: this PC lacks it, is held for `HELD` steps.
pub(super) fn keeps(wreck: u64) {
    holds(wreck, true);
    if let Some(oldest) = HOLD.add(wreck, gate::tick()) {
        holds(oldest, false);
    }
}

/// X4 counts one more who holds the live `thing`, which it made out of a region, or one less.
pub(super) fn hold(thing: Address, is_held: bool) {
    component::proposed::function::HOLD_TEMPORARY.as_c_fn::<HoldFn>()(thing, is_held.into());
}

/// Every PC in the same step: this mod holds the wreck, or holds it no longer. One that is gone needs neither.
fn holds(wreck: u64, is_held: bool) {
    if let Some(wreck) = registry::find(wreck).map(Address::of) {
        hold(wreck, is_held);
    }
    count(if is_held { &TAKEN } else { &LET_GO });
}

/// See `go`: its runtime ID. None: there is nothing to make it of; or the sector has got an owner, on every PC, who has
/// his own.
fn make(&[_, sector, place, ware, ..]: &Numbers) -> Option<u64> {
    if decides(sector) != Decides::Everyone {
        return None;
    }
    let sector = leave::here(sector)?;
    let ware = if ware == 0 { Address::NULL } else { deal::ware_of(ware)? };
    let (place, [first, second, third]) = unpacked(place);
    let (place, mut to) = (Place::of(place), Fresh::new());
    x4s()(sector, to.at(), place.at(), sector, first, second, third, 0, ware);
    let wreck = to.at().load_plain::<Address>();
    (!wreck.is_null()).then(|| wreck.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// A place in a sector as X4 lays it out: where it is, and three axes that are the sector's.
#[repr(C, align(16))]
struct Place([[f32; 4]; 4]);

impl Place {
    /// The place `[x, y, z]`.
    fn of([x, y, z]: [f32; 3]) -> Self {
        Self([[x, y, z, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]])
    }

    /// Where it stands.
    fn at(&self) -> Address {
        Address::new(self.0.as_ptr() as usize)
    }
}

/// The part of the row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_sv_told", &ASKS.told),
        ("sown_sv_late", &ASKS.late),
        ("sown_sv_unsent", &ASKS.unsent),
        ("sown_sv_done", &ASKS.done),
        ("sown_sv_void", &ASKS.void),
        ("sown_sv_apart", &ASKS.apart),
        ("sown_sv_none", &NONE),
        ("sown_sv_slept", &SLEPT),
        ("sown_sv_given", &GIVEN),
        ("sown_sv_held", &TAKEN),
        ("sown_sv_let_go", &LET_GO),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_sv_sum", SUM.load(Relaxed));
}
