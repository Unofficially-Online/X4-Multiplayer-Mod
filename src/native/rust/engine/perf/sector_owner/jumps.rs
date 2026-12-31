//! A player who is moved into a sector that has an owner waits for it, in the ship they are in and where that is.
//! X4 moves a ship to another sector by an event: the one of a gate, and the one of a script that puts somebody elsewhere.
//! Between two turns the other PCs have a sector otherwise than its owner, so a player in it parts the PCs at once.
//! MEASURED in s73-busy and s76-busy: two steps behind a script's warp the ships round the player were others on each PC,
//! the first one docked here and in front of the station there.
//! So every PC keeps that event, in the same step. The player counts as being there from then on, as by a click's teleport
//! (`arrivals`), and the owner hands the sector over before all else (`awaited`). In the first step in which nobody owns
//! it, or in which it flies on every PC (`flies::lets_in`), every PC delivers the event, made anew.
//! Not covered: a script that puts a player into a room far away without a ship. They stand in that sector until it goes
//! on, and `awaited` counts how long.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state};
use x4::{Address, Cell, Row, gate, lockstep, registry, tls};

use super::events::count;
use super::leave::{self, Leaving};
use super::{PLAN, arrivals, flies, local, near, owner_now, pieces, stepped, travel};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// So many steps one waits at most, half a minute: then the sector is not handed over at all, and the player goes there as
/// before.
const PATIENCE: u64 = 600;
/// The random word's domain, "X4LJUMPS".
const DOMAIN: u64 = 0x5834_4c4a_554d_5053;

/// A ship with a player that waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Jump {
    /// What X4 asked for,
    pub(super) crossing: Leaving,
    /// the key of the sector it goes to,
    pub(super) sector: u64,
    /// the step it was asked for in, 0: there is none,
    pub(super) since: u64,
    /// and the players aboard, bit slot - 1.
    pub(super) slots: u32,
}

impl Jump {
    /// None.
    pub(super) const NONE: Self = Self { crossing: Leaving::NOTHING, sector: 0, since: 0, slots: 0 };
}

/// Those that wait: the same on every PC.
static JUMPS: [Cell<Jump>; PLAYERS_MAX] = [const { Cell::new(Jump::NONE) }; PLAYERS_MAX];
/// Those that went when nobody owned the sector, the same on every PC,
static WENT: AtomicU64 = AtomicU64::new(0);
/// those that did not wait any longer,
static LATE: AtomicU64 = AtomicU64::new(0);
/// and those whose ship or target was gone.
static GONE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    JUMPS.iter().for_each(|own| own.set(Jump::NONE));
}

/// The slots of the players in `ship` or in a ship that is docked there, bit slot - 1. The same on every PC.
pub(super) fn aboard(ship: Address) -> u32 {
    let runtime = |own: Address| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let count = pieces::under(ship, &travel::MET).unwrap_or(0);
    let is_in =
        |own: Address| own == ship || travel::MET[..count].iter().any(|kept| kept.get() == runtime(own));
    let slots =
        (1..=PLAYERS_MAX as u32).filter(|&slot| view_points::player_ship_addr(slot).is_some_and(is_in));
    slots.fold(0, |all, slot| all | 1 << (slot - 1))
}

/// A player is in `ship` itself, at the controls or not. The same on every PC.
pub(super) fn is_their_ship(ship: Address) -> bool {
    (1..=PLAYERS_MAX as u32).any(|slot| view_points::player_ship_addr(slot) == Some(ship))
}

/// One of the players `slots` (bit slot - 1) must not be in the sector `sector` yet: a PC works it out for all, by the rule
/// `near` another one than theirs. The same on every PC.
pub(super) fn is_anothers(sector: u64, slots: u32) -> bool {
    slots_of(slots).any(|slot| near::is_anothers(PLAN.rule(), owner_now(sector), slot))
}

/// The players `slots` may not come into the sector `sector` now (`is_anothers`), and it does not let them in. The same on every PC.
/// Once it lets them in it does so until it opens, so what is told by then (`borders`) may be done some steps later.
pub(super) fn is_shut_for(sector: u64, slots: u32) -> bool {
    is_anothers(sector, slots) && !flies::lets_in(sector)
}

/// Every PC in the same step: X4 is about to deliver `event`, which moves `ship`, with the runtime ID `runtime`, out of the
/// sector `from`, which is everybody's, into the space `target`. True: it waits, and X4 must not deliver it.
pub(super) fn waits(event: Address, ship: Address, runtime: u64, [from, target]: [u64; 2]) -> bool {
    let space = registry::find(target).map(Address::of);
    let sector = space.map_or(0, |space| local::sector_key(space.value()));
    if !PLAN.is_far() || sector == from {
        return false;
    }
    let is_kept = |jump: Jump| jump.since != 0 && Some(jump.crossing.ship()) == leave::key_of(runtime);
    if let Some(kept) = JUMPS.iter().find(|own| is_kept(own.get())) {
        let before = kept.get();
        let next = Leaving::of(event, runtime, target).filter(|_| is_shut_for(sector, before.slots));
        let after = again(before, next, sector);
        kept.set(after);
        for slot in slots_of(before.slots) {
            if after.since == 0 {
                arrivals::is_there(slot, gate::tick());
            } else if after.sector != before.sector {
                arrivals::waits_for(slot, sector, gate::tick());
            }
        }
        return after.since != 0;
    }
    if owner_now(sector) == 0 {
        return false;
    }
    let slots = aboard(ship);
    if !is_shut_for(sector, slots) {
        return false;
    }
    let free = JUMPS.iter().find(|own| own.get().since == 0);
    let Some((free, crossing)) = free.zip(Leaving::of(event, runtime, target)) else {
        return false;
    };
    let since = gate::tick();
    free.set(Jump { crossing, sector, since, slots });
    slots_of(slots).for_each(|slot| arrivals::waits_for(slot, sector, since));
    true
}

/// What waits of the jump `before` when X4 moves that ship once more, into the sector `sector`: X4 ends at the last target. A
/// flight asks for the same one again. `next`: what it asks for now; None: nobody owns that sector, and the ship goes there.
pub(super) fn again(before: Jump, next: Option<Leaving>, sector: u64) -> Jump {
    match next {
        None => Jump::NONE,
        Some(next) if next.target() == before.crossing.target() => before,
        Some(crossing) => Jump { crossing, sector, ..before },
    }
}

/// The slots of the bits `slots`.
pub(super) fn slots_of(slots: u32) -> impl Iterator<Item = u32> {
    (1..=u32::BITS).filter(move |&slot| slots >> (slot - 1) & 1 == 1)
}

/// Whether one that waits `since` goes after step `tick`: its sector `is_owned` still, or not.
pub(super) const fn goes(since: u64, is_owned: bool, tick: u64) -> bool {
    since != 0 && (!is_owned || tick > since + PATIENCE)
}

/// Every PC after step `tick`: who waited for a sector that is nobody's now goes there.
pub(super) fn go(tick: u64) {
    for own in &JUMPS {
        let jump = own.get();
        let is_owned = jump.since != 0 && is_shut_for(jump.sector, jump.slots);
        if !goes(jump.since, is_owned, tick) {
            continue;
        }
        own.set(Jump::NONE);
        travel::between_steps(|| {
            let block = tls::x4_block();
            let word = lockstep::seed(DOMAIN, tick, jump.crossing.ship(), 0, 0, 0);
            block.offset(thread_state::RNG_STATE).store_plain::<u64>(word);
            let time = block.offset(thread_state::GAME_TIME).load_plain::<f64>();
            stepped::each_word(jump.crossing.ship(), false);
            count(if !jump.crossing.arrives(time) {
                &GONE
            } else if is_owned {
                &LATE
            } else {
                &WENT
            });
            stepped::each_word(jump.crossing.ship(), true);
        });
        slots_of(jump.slots).for_each(|slot| arrivals::is_there(slot, tick));
    }
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ju_went", WENT.load(Relaxed));
    row.u64("sown_ju_late", LATE.load(Relaxed));
    row.u64("sown_ju_gone", GONE.load(Relaxed));
}
