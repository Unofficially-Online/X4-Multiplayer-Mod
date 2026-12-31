//! A player's own ship at a border, by the rule `near`. By `far` whatever is near a player is everybody's, so no ship with a
//! player in it ever leaves a sector with an owner. By `near` the place around a player is their own PC's, so every one does.
//! - Between two sectors of their own PC it goes as a trader does (`leave::follow`): with a record, as it is. The ship stands
//!   at the gate until that is done, some ten steps.
//! - Into a sector that is everybody's, for another player is near it, it is told whole, with its holds and its crew. But
//!   nobody begins the work of its pilot anew: who flies it is no script (`is_flown`). A computer at the controls is one.
//!   Its orders and what that pilot keeps in mind are told all the same, for he takes the ship when the player gets up.
//! - Into one another PC works out it does not go yet: in there every other PC has its last turn only. The ship's PC keeps
//!   the crossing and says so (`records::BORDER`). From then on the player counts as being there, on every PC, as
//!   by a jump out of a sector that is everybody's (`jumps`), and its owner hands that sector over before all else
//!   (`awaited`). As soon as it flies on every PC (`flies::lets_in`), or is nobody's, the ship is told and goes: told whole, it is
//!   the same everywhere, and the looks before the opening leave a player's ship out. MEASURED in test-meets-0512, where it
//!   waited for the opening: 825 to 1,017 steps at the gate, some 600 of them behind the hand-over. It is told while the sector is
//!   still on its way there, and goes in the step it lets it in (`meanwhile`).
//! - Into one that is nobody's already, from far away, it goes when its player's view counts there on every PC
//!   (`near::goes_unseen`), and says and waits the same way: the next look has that view.
//! Not covered: a player who leaves with no ship, by X4's teleport (`arrivals`); how long the ship stands at the gate on that
//! player's screen: X4 shows it so.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, ship};
use x4::{Address, Cell, Row, gate};

use super::events::count;
use super::leave::{self, Leaving};
use super::near::{self, Rule};
use super::records::{self, Numbers};
use super::{PLAN, arrivals, flies, jumps, local, meanwhile, pilot};
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::players::slots::pilot_fire;

/// X4's answer to who flies a ship: whoever sits at its controls, else its pilot. The ship, where the answer goes.
type PilotFn = extern "C" fn(Address, *mut Address) -> *mut Address;

/// After so many steps, half a minute, one says it again. It does not go: that would part the worlds for certain.
const PATIENCE: u64 = 600;

/// A ship of this PC that waits for a sector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wait {
    /// Its key, 0: there is none,
    pub(super) ship: u64,
    /// the sector's,
    pub(super) sector: u64,
    /// the step it was told in,
    pub(super) since: u64,
    /// and the players aboard while it is told ahead, bit slot - 1.
    pub(super) slots: u32,
}

impl Wait {
    /// None.
    pub(super) const NONE: Self = Self { ship: 0, sector: 0, since: 0, slots: 0 };

    /// It is of this ship and this sector.
    fn is_for(&self, [ship, sector]: [u64; 2]) -> bool {
        self.ship == ship && self.sector == sector
    }
}

/// Those of this PC.
static WAITS: [Cell<Wait>; PLAYERS_MAX] = [const { Cell::new(Wait::NONE) }; PLAYERS_MAX];
/// Ships with a player aboard that crossed so, told whole; the same on every PC,
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// and those that said they wait.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// How often one of this PC said it again, for the sector was not handed over: the player stands at the gate. The goal is 0,
static LATE: AtomicU64 = AtomicU64::new(0);
/// and those it could not say it of: it says it in a later step.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Ships that came into another PC's place all the same, for it got its owner while the crossing was on its way: the worlds
/// part. The same on every PC, and the goal is 0.
static INTO: AtomicU64 = AtomicU64::new(0);
/// Those of `CROSSED` that came into a sector another PC still owns, and that flies on every PC. The same on every PC.
static FLEW_IN: AtomicU64 = AtomicU64::new(0);
/// How often somebody asked who flies what is no ship (`has_player`): this PC's own number.
static NO_SHIP: AtomicU64 = AtomicU64::new(0);
/// What this PC told the crossing of and is no ship: a player's own person,
static PERSONS: AtomicU64 = AtomicU64::new(0);
/// and the step it told the last one in.
static PERSON_AT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    WAITS.iter().for_each(|own| own.set(Wait::NONE));
}

/// A player sits at the controls of `ship`, and by the rule a place with an owner may be around them: what its pilot has to do
/// is nobody's to begin anew. The same on every PC, for who sits where is. X4 knows it of player 1 only: the others stand at
/// the ship's post in their own turn alone, and a pilot may stand there between two turns (READING). Who walks about in a ship
/// its crew flies is none. What is no ship nobody flies: a player's own person goes from sector to sector as well.
pub(super) fn is_flown(ship: Address) -> bool {
    if PLAN.rule() != Some(Rule::Near) {
        return false;
    }
    (2..=PLAYERS_MAX as u32).any(|slot| pilot_fire::at_helm(slot, ship)) || has_player(ship)
}

/// `is_flown` of what this PC tells the crossing of, after step `tick`.
pub(super) fn is_flown_across(thing: Address, tick: u64) -> bool {
    if !pilot::is_ship(thing) {
        count(&PERSONS);
        PERSON_AT.store(tick, Relaxed);
    }
    is_flown(thing)
}

/// X4 says that a player flies `ship`. Only a ship's class has that answer: the table of any other ends before it, and what lies
/// behind it is no function. MEASURED in near07-meet and docks07-meet: the person of player 1 crossed, and X4 ended there.
pub(super) fn has_player(ship: Address) -> bool {
    if !pilot::is_ship(ship) {
        count(&NO_SHIP);
        return false;
    }
    let entry = ship
        .read::<Address>()
        .and_then(|table| table.offset(ship::slot::PILOT_VSLOT.offset()).read::<Address>());
    let Some(pilot_of) = entry.and_then(|own| own.as_c_fn::<PilotFn>()) else {
        return false;
    };
    let mut pilot = Address::NULL;
    pilot_of(ship, &raw mut pilot);
    !pilot.is_null() && pilot.component().is_some_and(|own| is_player(|class| own.is_class(class as i32)))
}

/// Whoever sits at the controls is a player, by what X4 answers when asked whether it `is` of a class: no person and no
/// computer. A Xenon ship's pilot is a computer. Taken for a player it was the one nobody began anew at a crossing, and it went
/// on with each PC's own script (MEASURED, near92-first: a miner that crossed at 880 flew on by itself on one PC at 892).
pub(super) fn is_player(is: impl Fn(u32) -> Option<bool>) -> bool {
    [class_id::proposed::NPC, class_id::proposed::COMPUTER].into_iter().all(|class| is(class) == Some(false))
}

/// The person at `person` is a computer: see `is_player`.
pub(super) fn is_computer(person: Address) -> bool {
    person.component().and_then(|own| own.is_class(class_id::proposed::COMPUTER as i32)) == Some(true)
}

/// What one that `waits` does after step `now`, when it is to go into the sector `sector` with its `ship`, which `is_anothers`
/// or not: what is kept of it, whether that is to be told, and whether it goes.
pub(super) fn next(waits: Wait, [ship, sector]: [u64; 2], is_anothers: bool, now: u64) -> (Wait, bool, bool) {
    let is_told = waits.is_for([ship, sector]);
    match is_anothers {
        false => (Wait::NONE, false, true),
        true if !is_told => (Wait { ship, sector, since: now, slots: 0 }, true, false),
        true if now > waits.since + PATIENCE => (Wait { since: now, ..waits }, true, false),
        true => (waits, false, false),
    }
}

/// This PC, after step `now`: `crossing` may be told, or it waits for the sector it goes into. Told ahead (`meanwhile`) it goes in
/// later: `ahead_for` says so to its record, and it is kept until it has gone.
pub(super) fn may_go(crossing: &Leaving, now: u64) -> bool {
    if PLAN.rule() != Some(Rule::Near) || crossing.has_one_owner() {
        return true;
    }
    let Some((ship, space)) = leave::here(crossing.ship()).zip(leave::here(crossing.target())) else {
        return true; // X4 cancels the ship's order, in its record's step
    };
    let sector = local::any_sector_key(space.value());
    let slots = jumps::aboard(ship);
    let key = crossing.ship();
    let kept = WAITS.iter().find(|own| own.get().ship == key);
    let must_wait = jumps::slots_of(slots).any(|slot| waits_for(sector, slot));
    if kept.is_none() && !must_wait {
        return true;
    }
    // The line of a ship that is gone, or of none.
    let is_free = |own: &&Cell<Wait>| own.get().ship == 0 || leave::here(own.get().ship).is_none();
    let Some(kept) = kept.or_else(|| WAITS.iter().find(is_free)) else {
        count(&LOST);
        return !must_wait;
    };
    let before = kept.get();
    let is_ahead = must_wait && before.is_for([key, sector]) && meanwhile::may_be_told([key, sector], now);
    kept.set(Wait { slots: if is_ahead { slots } else { 0 }, ..before });
    if is_ahead {
        return true;
    }
    let (after, tells, goes) = next(before, [key, sector], must_wait, now);
    if tells && !records::tell(records::BORDER, &[key, sector, slots.into(), now, 0, 0, 0, 0]) {
        count(&LOST);
        return false; // nothing is kept of it, so the next step says it
    }
    if tells && before.since != 0 && before.sector == sector {
        count(&LATE);
    }
    kept.set(if goes { Wait::NONE } else { after });
    goes
}

/// What the record of the ship with the key `ship` says when it is told now: the sector it was told ahead for and who is aboard
/// (bit slot - 1), or 0 twice.
pub(super) fn ahead_for(ship: u64) -> [u64; 2] {
    let own = WAITS.iter().map(Cell::get).find(|own| own.ship == ship && own.slots != 0);
    own.map_or([0; 2], |own| [own.sector, own.slots.into()])
}

/// The player in `slot` may not come into the sector `sector` yet: another PC alone works it out, or that player's view does
/// not count there on every PC. The same on every PC.
pub(super) fn waits_for(sector: u64, slot: u32) -> bool {
    jumps::is_shut_for(sector, 1 << (slot - 1)) || near::goes_unseen(sector, slot)
}

/// Every PC in the record's step: the players aboard a ship of `slot` are about to come into a sector.
pub(super) fn go(by: u32, _: u8, numbers: &Numbers) {
    let [ship, sector, slots, since, ..] = *numbers;
    count(&ASKED);
    meanwhile::said(by, [ship, sector, since]);
    for slot in jumps::slots_of(slots as u32).filter(|&slot| waits_for(sector, slot)) {
        near::ship_waits(sector, slot);
        arrivals::waits_for(slot, sector, gate::tick());
    }
}

/// Every PC in the record's step: `ship` has crossed, told whole.
pub(super) fn crossed(ship: Address) {
    if PLAN.rule() != Some(Rule::Near) {
        return;
    }
    let slots = jumps::aboard(ship);
    let sector = local::any_sector_key(ship.value());
    let key = leave::key_of(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
    WAITS.iter().filter(|own| Some(own.get().ship) == key).for_each(|own| own.set(Wait::NONE));
    CROSSED.fetch_add((slots != 0).into(), Relaxed);
    INTO.fetch_add(jumps::is_shut_for(sector, slots).into(), Relaxed);
    FLEW_IN.fetch_add((jumps::is_anothers(sector, slots) && flies::is_so(sector)).into(), Relaxed);
    for slot in jumps::slots_of(slots) {
        near::has_come(sector, slot);
        arrivals::has_come(slot, gate::tick());
    }
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bo_crossed", CROSSED.load(Relaxed));
    row.u64("sown_bo_asked", ASKED.load(Relaxed));
    row.u64("sown_bo_late", LATE.load(Relaxed));
    row.u64("sown_bo_lost", LOST.load(Relaxed));
    row.u64("sown_bo_into", INTO.load(Relaxed));
    row.u64("sown_bo_no_ship", NO_SHIP.load(Relaxed));
    row.u64("sown_bo_persons", PERSONS.load(Relaxed));
    row.u64("sown_bo_person_at", PERSON_AT.load(Relaxed));
}

/// The part of the `PERF_HANDS` row: the first above 0 says that nobody waits at a gate for the opening any more.
pub(super) fn flew_fields(row: &mut Row<'_>) {
    row.u64("sown_bo_flew", FLEW_IN.load(Relaxed));
}
