//! HOW FAR A PLAYER HAS THE THROTTLE OPEN IS THE SAME ON EVERY PC. The keys and the axis are: every PC does them in the same step.
//! But a press of a key changes what the throttle was, and there is one moment in which X4 works that out from the ship itself: when
//! its player takes the helm from the autopilot, the throttle becomes the ship's speed along its nose by its top speed (READING,
//! 0xd84c20 sets the mark, 0xd95180 does it with the next update). In a sector with an owner the others have a copy of the ship, and it
//! got another throttle there, for good. Nobody saw it, for the copy is put right by its owner every few steps. `computers` tells the
//! throttle too, but as it was in the step of the press, one update too early.
//! MEASURED (gate45-f2, 0545f, both logs, row 68): player 2 took the helm in 2,300, in a sector of PC 2. From then on the throttle was
//! 1.0000 on PC 2 and 0.0000 on PC 1. In 3,801 the ship went through a gate, all told words alike; behind it PC 1's ship slowed down,
//! PC 2's flew on, and the worlds parted in 3,802. In gate45-a2, flown by hand from the start, it was alike in 401 of 401 rows. Why
//! PC 1 got just 0 is an inference: its copy had no speed, or no top speed, in that update.
//!
//! So the PC of a player who flies by hand in a sector with an owner tells the throttle: when it changed, and every `AGAIN` steps. It goes
//! with the ship at a crossing and at an opening as well (`level`).
//! NEVER AGAINST THE PLAYER'S HAND. What is told is some steps old, and in between a key may have changed it, on every PC. So each
//! PC notes in which step each throttle changed last here, and takes only what was read in that step or later: then nothing came in
//! between. What was read before says nothing any more, and the next one comes some steps later. On the player's own PC what is told
//! is what is there, and nothing is ever put.
//! How far the ship has followed (X4 opens it bit by bit) is put when it had come to its end where it was read; until then it goes
//! there by itself on every PC.
//!
//! In `PERF_NEWEST`: `sown_tt_done`, such records, and `sown_tt_sum`, made of them; `sown_tt_with`, ships that crossed or were put
//! with it, and `sown_tt_stands`, made of the throttles as they stand behind that: the same on every PC, or a ship flies two ways from
//! there. Each PC's own: `sown_tt_told`; `sown_tt_else`, throttles that were another one here and were put right by a record (above 0:
//! the fault of row 68 was there, and this stands), `sown_tt_put`, the same behind a crossing or an opening, and `sown_tt_later`, those
//! that came too late to say anything.
//! Not covered: who takes the helm less than a record's way before a gate and uses the throttle at once.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, lockstep};

use super::events::count;
use super::records::{self, Numbers};
use super::{computers, level, local, owner_now};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::slots::pilot_slots::{self, Throttle};

/// Steps after which the same is told once more,
const AGAIN: u64 = 30;
/// and those that lie between two of them at least.
const EVERY: u64 = 4;
/// So much room stays for other records.
const SPARE: usize = 64;
/// X4 takes two throttles that are nearer than this for one.
const NEAR: f32 = 0.0001;
/// The random word's domain of `SUM`, "X4THROTL".
const DOMAIN: u64 = 0x5834_5448_524f_544c;
/// Nothing is told: the player does not fly by hand, or this is not their PC.
pub(super) const NOTHING: [u64; 2] = [0; 2];

/// What this PC knows of a player's throttle.
struct Known {
    /// How it was in the last step, without how far the ship has followed;
    last: Cell<Option<(u32, bool)>>,
    /// and the step in which it became so.
    since: Cell<u64>,
}

/// Player 1's and so on.
static ALL: [Known; PLAYERS_MAX] =
    [const { Known { last: Cell::new(None), since: Cell::new(0) } }; PLAYERS_MAX];
/// What this PC told last, whether the ship had followed, and in which step.
static LAST: Cell<Option<((u32, bool), bool, u64)>> = Cell::new(None);

static TOLD: AtomicU64 = AtomicU64::new(0);
static DONE: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static WITH: AtomicU64 = AtomicU64::new(0);
static STANDS: AtomicU64 = AtomicU64::new(0);
static ELSE: AtomicU64 = AtomicU64::new(0);
static PUT: AtomicU64 = AtomicU64::new(0);
static LATER: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&TOLD, &DONE, &SUM, &WITH, &STANDS, &ELSE, &PUT, &LATER];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    ALL.iter().for_each(|own| own.last.set(None));
    LAST.set(None);
}

/// A throttle without how far the ship has followed.
fn hand_of(own: Throttle) -> (u32, bool) {
    (own.wanted.to_bits(), own.stops)
}

/// The ship has followed it.
fn has_followed(own: Throttle) -> bool {
    (own.wanted - own.followed).abs() < NEAR
}

/// `own`, read behind step `tick`, as it is told.
pub(super) fn told_as(own: Throttle, tick: u64) -> [u64; 2] {
    let two = u64::from(own.wanted.to_bits()) | u64::from(own.followed.to_bits()) << 32;
    [tick << 1 | u64::from(own.stops), two]
}

/// The way back: the throttle, and the step it was read behind. None: nothing was told.
pub(super) fn read_of([when, two]: [u64; 2]) -> Option<(Throttle, u64)> {
    let own = Throttle {
        wanted: f32::from_bits(two as u32),
        followed: f32::from_bits((two >> 32) as u32),
        stops: when & 1 != 0,
    };
    (when != 0 && own.wanted.is_finite() && own.followed.is_finite()).then_some((own, when >> 1))
}

/// What the throttle becomes that is `here`, and has been wanted so since step `since`, when it was `told` as it was behind step `read`.
/// None: that says nothing any more.
pub(super) fn becomes(here: Throttle, since: u64, told: Throttle, read: u64) -> Option<Throttle> {
    let followed = if has_followed(told) { told.followed } else { here.followed };
    (since <= read).then_some(Throttle { followed, ..told })
}

/// Since which step the throttle `here` of `known` is wanted so, seen from step `tick`.
fn since(known: &Known, here: Throttle, tick: u64) -> u64 {
    if known.last.get() == Some(hand_of(here)) { known.since.get() } else { tick }
}

/// Every PC in every step, before X4 runs any script: which throttle changed. And what this PC has to say of its player's.
pub(super) fn step() {
    if !super::may_decide() {
        return;
    }
    let tick = gate::tick();
    for (slot, known) in (1..).zip(&ALL) {
        let Some(here) = pilot_slots::throttle_now(slot) else {
            known.last.set(None);
            continue;
        };
        known.since.set(since(known, here, tick));
        known.last.set(Some(hand_of(here)));
    }
    tell(tick);
}

/// The ship that this PC's own player flies, in a sector with an owner.
fn ship_of(slot: u32) -> Option<Address> {
    let ship = view_points::player_ship(slot).map(Address::of)?;
    (owner_now(local::sector_key(ship.value())) != 0).then_some(ship)
}

/// The throttle of the player in `slot`, when this is their PC and they fly `ship` by hand.
fn by_hand(slot: u32, ship: Address) -> Option<Throttle> {
    let is_so = slot == view_points::local_slot_now()
        && level::pilot_of(ship) == slot
        && level::hands_of(ship).is_some()
        && !computers::is_on(slot);
    pilot_slots::throttle_now(slot).filter(|_| is_so)
}

/// See `step`.
fn tell(tick: u64) {
    let slot = view_points::local_slot_now();
    let Some(ship) = ship_of(slot) else { return LAST.set(None) };
    let is_due = |own: Throttle| {
        LAST.get().is_none_or(|(hand, followed, when)| {
            let is_news = (hand, followed) != (hand_of(own), has_followed(own));
            tick >= when + if is_news { EVERY } else { AGAIN }
        })
    };
    if !pilot_slots::throttle_now(slot).is_some_and(is_due) || records::free() <= SPARE {
        return;
    }
    let Some(own) = by_hand(slot, ship) else { return LAST.set(None) };
    let [when, two] = told_as(own, tick);
    if records::tell(records::THROTTLE, &[slot.into(), when, two, 0, 0, 0, 0, 0]) {
        LAST.set(Some((hand_of(own), has_followed(own), tick)));
        count(&TOLD);
    }
}

/// The throttle of `player`, whose PC this is not, becomes what was told. Whether it was another one.
fn put(player: u32, told: Throttle, read: u64) -> bool {
    let known = (player as usize).checked_sub(1).and_then(|at| ALL.get(at));
    let Some((known, here)) = known.zip(pilot_slots::throttle_now(player)) else { return false };
    let since = since(known, here, gate::tick());
    let Some(own) = becomes(here, since, told, read) else {
        count(&LATER);
        return false;
    };
    if own == here {
        return false;
    }
    pilot_slots::put_throttle(player, own);
    // It is as it was on that player's PC since then, so what is told next counts as well.
    known.last.set(Some(hand_of(own)));
    known.since.set(since);
    true
}

/// Every PC in the same step: the throttle of the player in slot `teller`, as their PC told it.
pub(super) fn go(teller: u32, _: u8, numbers: &Numbers) {
    let &[slot, when, two, ..] = numbers;
    count(&DONE);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), slot, when, two, 0), Relaxed);
    let told = read_of([when, two]).filter(|_| slot == u64::from(teller));
    let Some((told, read)) = told.filter(|_| teller != view_points::local_slot_now()) else { return };
    if put(teller, told, read) {
        count(&ELSE);
    }
}

/// The throttle of `player`, who flies `ship`, for the piece of it.
pub(super) fn with_ship(player: u32, ship: Address) -> [u64; 2] {
    by_hand(player, ship).map_or(NOTHING, |own| told_as(own, gate::tick()))
}

/// Every PC in the step in which a ship of `player` crosses or is put once more: its piece says `told`.
pub(super) fn behind(player: u32, told: [u64; 2]) {
    let Some((own, read)) = read_of(told) else { return };
    if player != view_points::local_slot_now() && put(player, own, read) {
        count(&PUT);
    }
    count(&WITH);
    let [_, stands] = pilot_slots::throttle_now(player).map_or(NOTHING, |own| told_as(own, 0));
    STANDS.store(
        lockstep::seed(STANDS.load(Relaxed) ^ DOMAIN, gate::tick(), player.into(), stands, 0, 0),
        Relaxed,
    );
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_tt_done", DONE.load(Relaxed)).hex64("sown_tt_sum", SUM.load(Relaxed));
    row.u64("sown_tt_with", WITH.load(Relaxed)).hex64("sown_tt_stands", STANDS.load(Relaxed));
    row.u64("sown_tt_told", TOLD.load(Relaxed)).u64("sown_tt_else", ELSE.load(Relaxed));
    row.u64("sown_tt_put", PUT.load(Relaxed)).u64("sown_tt_later", LATER.load(Relaxed));
}
