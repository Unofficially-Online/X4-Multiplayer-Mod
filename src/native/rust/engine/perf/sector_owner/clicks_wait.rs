//! A click waits for what it names. What a player does in a menu is carried out on every PC in the same step
//! (presentation/ui/replay). By the rule `near` that player's place is worked out by one PC, and the others have what is in it
//! as it was told last: a store, a person or a free dock can be otherwise there, and the click would do something else on
//! each PC. So such a click is laid aside on every PC. The player's own PC finds what it names, tells those things as they are
//! now (`quick`), and says with one record how many pieces it has told, and what the click names in other PCs' places, and whose
//! these are: they tell a piece for each. One who has not got the thing any more says so, for everybody waits for that word.
//! When all of it is there every PC carries the click out, before the world moves again.
//! What comes of it is the same everywhere and needs no telling.
//! The clicks of one player keep their order: what comes behind one that waits, waits too (ui_replay/wait.h keeps them).
//! Which click waits, and until when, is the same on every PC: it hangs on the place's owner and on records alone.
//! While the ship its player is in is on its way to be put anew on every PC, no click is told (`ship_goes`), nor from the step on
//! in which it is the next to be written for that (`again::is_ours_next`): it waits for those told, so they have to end. Such a
//! click is late, by `NEXT_MOST` steps in a row at most, and none is lost: C keeps them in their order. `sown_cw_next` counts the
//! steps, `_kept` the clicks and `_kept_max` how long one of them was not told: each PC's own, of its own player.
//! Not here yet: the orders for many ships at once, whose names go beside the click; what a key finds by the eye (v3-hud's
//! page `N8`).
//! Not covered: the owner's PC goes on between the piece it tells and the click's step. What somebody else takes there in that
//! time, a crate or the last of a store, is gone there and still here on the others, until it is told of again.
//! `X4MP_SECTOR_CLICKS=1`, the host's, for a test: the clicks of every player wait, by the rule `far` too.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep, net, registry};

use super::events::count;
use super::near::Rule;
use super::quick::{self, KEYS};
use super::records::{self, Numbers};
use super::{Decides, PLAN, again, decides, leave, local, owner_now, turns};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::presentation::ui::replay::ui_replay::refs_encode;

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_CLICKS";
/// Clicks that wait at once, of all players: C keeps 32 of each (wait.h).
const WAITS: usize = 256;
/// Names of things in other PCs' places in the record, at most; the rest as for `KEYS`.
const OTHERS: usize = records::NUMBERS - FIRST;
/// In the record: the number of the click, how many pieces of `quick` its own PC tells, then `OTHERS`.
const FIRST: usize = 2;
/// Bits of that second number for how many: above them stands for each of `OTHERS` the slot it was the place of.
const MANY: u32 = 8;
/// Bytes of a reference in a click.
const REF: usize = 12;
/// So many steps a click waits at most: its player may have left. Then it is carried out with what is there.
const LONGEST: u64 = 180;
/// So many steps in a row the clicks of a player wait for the turn of the ship they are in, at most; then those that wait are
/// told, and it has its turn once more. MEASURED (test-meets-0510, 645 clicks): one was over after 24 steps as a mean, 53 at most
/// before the first had to wait for such a ship on its way.
const NEXT_MOST: u64 = 60;
/// Players a click's number has room for.
const SLOTS: u64 = 16;
const _: () = assert!(PLAYERS_MAX < SLOTS as usize);

/// A click that waits.
#[derive(Clone, Copy)]
struct Wait {
    /// Its number: the step it was to be carried out in, and its player; 0: this place is free.
    number: u64,
    /// On its player's PC: what it names, as this PC knows it (0: no more),
    named: [u64; KEYS],
    /// and its record is told.
    is_said: bool,
    /// So many pieces of `quick` are to come, once its record is here.
    due: Option<u32>,
    /// So many have come.
    came: u32,
}

impl Wait {
    /// None.
    const NONE: Self = Self { number: 0, named: [0; KEYS], is_said: false, due: None, came: 0 };

    /// It may be carried out in step `tick`.
    const fn is_ready(&self, tick: u64) -> bool {
        self.is_too_long(tick) || matches!(self.due, Some(due) if self.came >= due)
    }

    /// Nobody waits for it any longer.
    const fn is_too_long(&self, tick: u64) -> bool {
        tick > self.number / SLOTS + LONGEST
    }
}

/// All that wait, on the frame thread.
static ALL: [Cell<Wait>; WAITS] = [const { Cell::new(Wait::NONE) }; WAITS];
/// Every player's clicks wait.
static FOR_ALL: AtomicBool = AtomicBool::new(false);
/// Clicks that waited,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// those carried out,
static DONE: AtomicU64 = AtomicU64::new(0);
/// those of them that had waited too long, and those that found no place among `ALL`: both should be none.
static LONG: AtomicU64 = AtomicU64::new(0);
/// See `LONG`.
static FULL: AtomicU64 = AtomicU64::new(0);
/// A sum over the numbers and the steps of those carried out: this and the four above are the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Steps they waited, together and at most.
static STEPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Things this PC's player's clicks named: in its own places, in others', and those that had no room.
static NAMED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Pieces told for clicks in which something is missing: the same on every PC.
static PARTLY: AtomicU64 = AtomicU64::new(0);
/// Steps in which a click was not told for the sake of its player's ship (`ship_goes`), on this PC,
static HELD: AtomicU64 = AtomicU64::new(0);
/// and those in which it was the ship's turn to be written,
static NEXT: AtomicU64 = AtomicU64::new(0);
/// so many of them in a row up to now,
static NEXT_RUN: AtomicU64 = AtomicU64::new(0);
/// and the last of them.
static NEXT_LAST: AtomicU64 = AtomicU64::new(0);
/// Clicks that were told later for it, and the most steps one was not: this PC's own.
static KEPT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    FOR_ALL.store(text.get(..length) == Some(b"1"), Relaxed);
    ALL.iter().for_each(|wait| wait.set(Wait::NONE));
    [&SUM, &NEXT_RUN, &NEXT_LAST].iter().for_each(|own| own.store(0, Relaxed));
}

/// The clicks of the player in `slot` wait now: another PC than all of them works out the place that player is in.
fn waits(slot: u32) -> bool {
    if !PLAN.is_far() {
        return false;
    }
    let mut seats = [(0, 0); PLAYERS_MAX];
    let mut seats = view_points::player_sectors(&mut seats).iter();
    let is_played = |key| PLAN.rule() == Some(Rule::Near) && turns::is_played(key) && owner_now(key) != 0;
    FOR_ALL.load(Relaxed) || seats.any(|&(own, key)| own == slot && is_played(key))
}

/// Some click waits: a save waits until none does, so that who joins needs none of them. The same on every PC.
pub(super) fn is_any() -> bool {
    ALL.iter().any(|at| at.get().number != 0)
}

/// The place of the click with this number.
fn place_of(number: u64) -> Option<(&'static Cell<Wait>, Wait)> {
    ALL.iter().map(|at| (at, at.get())).find(|(_, wait)| number != 0 && wait.number == number)
}

/// The click `bytes` of the player in `slot` waits from step `tick` on: its number; 0: there is no room.
fn begin(slot: u32, tick: u64, bytes: &[u8]) -> u64 {
    let number = tick * SLOTS + u64::from(slot);
    let Some(free) = ALL.iter().find(|at| at.get().number == 0) else {
        count(&FULL);
        return 0;
    };
    let mut named = [0; KEYS];
    if slot == view_points::local_slot_now() {
        let is_one = |reference: &[u8; REF]| {
            let (runtime, check) = refs_encode::get_ref(reference);
            (runtime != 0 && check > refs_encode::NAMELESS && registry::find(runtime).is_some())
                .then_some(runtime)
                .filter(|&runtime| refs_encode::check_of(runtime) == check)
        };
        let ship = view_points::player_ship(slot).map(|ship| runtime_of(Address::of(ship)));
        let left = names(&mut named, ship.into_iter().chain(references(bytes).filter_map(is_one)));
        NAMED[2].fetch_add(left, Relaxed);
    }
    free.set(Wait { number, named, ..Wait::NONE });
    count(&BEGUN);
    number
}

/// The runtime ID of the object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// Every twelve bytes in `bytes` that may be a reference: where one stands hangs on the kind of the click.
pub(super) fn references(bytes: &[u8]) -> impl Iterator<Item = &[u8; REF]> {
    bytes.windows(REF).filter_map(|window| window.try_into().ok())
}

/// Each of `all` once into `room`; how many had none.
pub(super) fn names(room: &mut [u64; KEYS], all: impl Iterator<Item = u64>) -> u64 {
    let mut left = 0;
    for own in all.filter(|&own| own != 0) {
        match room.iter_mut().find(|place| **place == 0 || **place == own) {
            Some(place) => *place = own,
            None => left += 1,
        }
    }
    left
}

/// The click with this number may be carried out in step `tick`; then it is no longer here.
fn take(number: u64, tick: u64) -> bool {
    let Some((at, wait)) = place_of(number).filter(|(_, wait)| wait.is_ready(tick)) else {
        return false;
    };
    at.set(Wait::NONE);
    let steps = tick.saturating_sub(number / SLOTS);
    count(&DONE);
    LONG.fetch_add(wait.is_too_long(tick).into(), Relaxed);
    STEPS[0].fetch_add(steps, Relaxed);
    STEPS[1].fetch_max(steps, Relaxed);
    SUM.store(lockstep::seed(SUM.load(Relaxed), number, steps, 0, 0, 0), Relaxed);
    true
}

/// The ship the player in `slot` is in is written down and will be put on every PC as it was then, holds and all (`again`),
/// or something else this PC told about it is still on its way. What a click bought in between would be paid for and gone,
/// on every PC alike, and no comparison would show it.
fn ship_goes(slot: u32) -> bool {
    let ship = view_points::player_ship(slot).map(|ship| runtime_of(Address::of(ship)));
    let told = ship.and_then(leave::key_told);
    told.is_some_and(|key| records::is_put_anew(key) || again::waits(key) || records::are_about(key))
}

/// The other way round, for who writes that ship down (`again::write`): a click of this PC's player is told and not carried
/// out yet.
pub(super) fn has_said() -> bool {
    ALL.iter().map(Cell::get).any(|wait| wait.number != 0 && wait.is_said)
}

/// What keeps a click from being told, if anything: the ship its player is in `goes` to be put anew, or it `is_next` to be
/// written for that, and clicks have waited `run` steps in a row for it.
pub(super) const fn kept_by(goes: bool, is_next: bool, run: u64) -> Option<Kept> {
    match (goes, is_next && run < NEXT_MOST) {
        (true, _) => Some(Kept::ShipGoes),
        (_, true) => Some(Kept::ShipIsNext),
        _ => None,
    }
}

/// See `kept_by`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    /// It is on its way.
    ShipGoes,
    /// It waits for the clicks that are told, and more of them would keep it here.
    ShipIsNext,
}

/// After a step, on the PC of a player whose clicks wait: what they name is told, and one record for each.
pub(super) fn say() {
    let run = NEXT_RUN.swap(0, Relaxed);
    if !is_any() {
        return;
    }
    let tick = gate::tick();
    match kept_by(ship_goes(view_points::local_slot_now()), again::is_ours_next(), run) {
        Some(Kept::ShipGoes) => return count(&HELD),
        Some(Kept::ShipIsNext) => {
            NEXT_RUN.store(run + 1, Relaxed);
            NEXT_LAST.store(tick, Relaxed);
            return count(&NEXT);
        }
        None => {}
    }
    for (at, wait) in ALL.iter().map(|at| (at, at.get())) {
        let is_own = wait.number % SLOTS == u64::from(view_points::local_slot_now());
        if wait.number == 0 || wait.is_said || !is_own {
            continue;
        }
        let mut numbers = Numbers::default();
        numbers[0] = wait.number;
        let (mut near, mut all_near, mut others) = ([0; KEYS], 0, 0);
        for runtime in wait.named.into_iter().take_while(|&runtime| runtime != 0) {
            let sector = registry::find(runtime).map_or(0, |own| local::sector_key(Address::of(own).value()));
            match decides(sector) {
                Decides::Here => {
                    count(&NAMED[0]);
                    near[all_near] = leave::key_told(runtime).unwrap_or(0);
                    all_near += 1;
                }
                Decides::Elsewhere => match leave::key_told(runtime).filter(|_| others < OTHERS) {
                    Some(key) => {
                        ask(&mut numbers, others, key, owner_now(sector));
                        others += 1;
                        count(&NAMED[1]);
                    }
                    None => count(&NAMED[2]),
                },
                Decides::Everyone => {}
            }
        }
        numbers[1] |= quick::tell(&near, wait.number);
        let is_said = records::tell(records::CLICK, &numbers);
        at.set(Wait { is_said, ..at.get() });
        let begun = wait.number / SLOTS;
        if is_said && begun <= NEXT_LAST.load(Relaxed) {
            count(&KEPT[0]);
            KEPT[1].fetch_max(tick.saturating_sub(begun), Relaxed);
        }
    }
}

/// The thing with this key, number `at` of `OTHERS`, is one the PC in `slot` is to tell.
pub(super) fn ask(numbers: &mut Numbers, at: usize, key: u64, slot: u32) {
    numbers[FIRST + at] = key;
    numbers[1] |= u64::from(slot) << (MANY + at as u32 * SLOTS.trailing_zeros());
}

/// Every thing somebody is to tell, and who.
pub(super) fn asked(numbers: &Numbers) -> impl Iterator<Item = (u64, u32)> {
    let slots = numbers[1] >> MANY;
    let slot = move |at: usize| (slots >> (at as u32 * SLOTS.trailing_zeros()) & (SLOTS - 1)) as u32;
    numbers[FIRST..].iter().enumerate().filter(|&(_, &key)| key != 0).map(move |(at, &key)| (key, slot(at)))
}

/// Every PC in the same step: the player in `slot` has told what the click names. In whose places the others of these things
/// were tells them.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let Some((at, wait)) = place_of(numbers[0]).filter(|_| numbers[0] % SLOTS == u64::from(slot)) else {
        return;
    };
    let mut keys = [0; KEYS];
    for (key, _) in asked(numbers).filter(|&(_, own)| own == view_points::local_slot_now()) {
        keys[0] = key;
        if quick::tell(&keys, numbers[0]) == 0 {
            quick::tell_none(numbers[0]);
        }
    }
    at.set(Wait { due: Some(pieces_of(numbers)), ..wait });
}

/// So many pieces of `quick` a click with this record waits for.
pub(super) fn pieces_of(numbers: &Numbers) -> u32 {
    (numbers[1] & ((1 << MANY) - 1)) as u32 + asked(numbers).count() as u32
}

/// Every PC in the same step: a piece about some of what the click with this number names is taken in, and it `is_whole` if
/// nothing was left out.
pub(super) fn told(number: u64, is_whole: bool) {
    PARTLY.fetch_add((!is_whole).into(), Relaxed);
    if let Some((at, wait)) = place_of(number) {
        at.set(Wait { came: wait.came + 1, ..wait });
    }
}

/// What C asks (presentation/ui/replay/ui_replay/wait.h), at the head of each step.
mod to_c {
    use x4::c::slice;

    x4::c_api_function! { [] x4sown click_waits(slot: u32) -> i32 = i32::from(super::waits(slot)) }
    x4::c_api_function! { [] x4sown click_begin(slot: u32, tick: u64, bytes: *const u8, length: usize) -> u64 =
    super::begin(slot, tick, slice(bytes, length)) }
    x4::c_api_function! { [] x4sown click_take(number: u64, tick: u64) -> i32 = i32::from(super::take(number, tick)) }
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_cw_all", FOR_ALL.load(Relaxed).into());
    row.u64("sown_cw_begun", BEGUN.load(Relaxed));
    row.u64("sown_cw_done", DONE.load(Relaxed));
    row.u64("sown_cw_long", LONG.load(Relaxed));
    row.u64("sown_cw_full", FULL.load(Relaxed));
    row.hex64("sown_cw_sum", SUM.load(Relaxed));
    row.u64("sown_cw_steps", STEPS[0].load(Relaxed));
    row.u64("sown_cw_steps_max", STEPS[1].load(Relaxed));
    row.u64("sown_cw_near", NAMED[0].load(Relaxed));
    row.u64("sown_cw_far", NAMED[1].load(Relaxed));
    row.u64("sown_cw_left", NAMED[2].load(Relaxed));
    row.u64("sown_cw_ship", HELD.load(Relaxed));
    row.u64("sown_cw_next", NEXT.load(Relaxed));
    row.u64("sown_cw_kept", KEPT[0].load(Relaxed));
    row.u64("sown_cw_kept_max", KEPT[1].load(Relaxed));
    row.u64("sown_cw_partly", PARTLY.load(Relaxed));
}

/// Whether a click that has waited since `begun`, with `due` calls to come of which `came` have, may go in step `tick`.
#[cfg(test)]
pub(super) const fn may_go(begun: u64, due: Option<u32>, came: u32, tick: u64) -> bool {
    Wait { number: begun * SLOTS + 1, due, came, ..Wait::NONE }.is_ready(tick)
}
