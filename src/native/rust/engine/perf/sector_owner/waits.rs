//! A ship that waits at the edge of a sector with an owner until its crossing is done. X4 sets a flag in the ship's Agent
//! when it asks for the crossing, sets a count to 0 and counts the ship's updates from then on. Without the owners the
//! crossing comes with the next step. Above ten updates X4 calls the ship stuck: it tells the ship that its target is
//! invalid, throws its path away, and the pilot looks for another way.
//! A crossing the owner keeps back takes longer than that, for its record goes round all PCs first (`leave`); and a PC
//! that only follows drops the crossing and waits for the owner's. So while X4's event is kept back or dropped the count
//! stays at the 0 X4 began with, after every step, on that PC alone. The record then carries a 0, and every PC goes on from
//! it. A ship whose event X4 never asked for is counted as ever, and so is one only its owner has: it stays in its sector.
//! When a sector is everybody's again the ships that wait in it begin to count anew, on every PC in the same step: which of
//! them waited for a record each PC knows for itself alone.
//! A ship asks for another zone of its own sector in the same way. In a sector that stands still nobody changes the zone:
//! which one a ship is in is its owner's to say, with the turn. X4 does not deliver such an event there, on its owner's PC,
//! and on the others from the step on in which its people's scripts have ended until it is handed over; and the ask is
//! taken back after the step, as X4 does it for one it cancels (0xe982b0, the flag alone); the ship asks anew in its next
//! update. MEASURED in m69q-host, 32 sectors handed over: where the last turn had to put ships back into their zone on the
//! PC that did not work the sector out, 19 of 20 were otherwise one step after the hand-over, proved the same or not;
//! where it had to move none, 11 of 12 had the same zones, ways and flights.
//! An ask outlives the turn that puts its ship into the owner's zone: X4 makes the event of it some steps later, and by
//! then the turn has told that the ship asks for nothing. So the event itself says that a flight asked (`is_ask`), not the
//! flag in the Agent. MEASURED in s70-busy and m70q-host: X4 threw such ships back 2 to 12 steps after the turn, and just
//! they were otherwise behind a hand-over whose proof was the same.
//! Not covered: an ask the owner's turn has told, whose event only the owner had, and the way into a highway and out of
//! it, a kind of zone: X4 forgets the gate (+0xf08) when the ship asks, so it asks only once. Where somebody elsewhere flies after
//! the ship its owner tells that way as a crossing (`chased`).
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::agent::proposed::TRANSITION_UPDATES;
use x4::data::navigation_agent;
use x4::{Address, Cell, Row, registry};

use super::leave::WAITING_MAX;
use super::{delays, laid_out, local, wings};
use crate::determinism::navigation::path_parallel::fast_cheap::{AGENT_FIELD_6A0, AGENT_FLAG_F7A};

/// The ships that wait, by this PC's runtime IDs, and the step each began to in, when this PC works out the sector it is in; on
/// the frame thread.
static SHIPS: [Cell<(u64, Option<u32>)>; WAITING_MAX] = [const { Cell::new((0, None)) }; WAITING_MAX];
/// How many.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// Ships that began to wait in the session,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// the most at one time,
static MOST: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for: X4 counts on for them.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Counts set back to 0.
static SET_BACK: AtomicU64 = AtomicU64::new(0);
/// Steps a ship waited with another space behind the one it goes into: that list (+0x680 of its Agent) is in no record.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// So many of those: for a resync all sectors stand, and a ship asks anew in each of its updates.
const ZONES_MAX: usize = 4096;
/// The ships whose ask for another zone is taken back after this step, by this PC's runtime IDs, on the frame thread.
static ZONES: [Cell<u64>; ZONES_MAX] = [const { Cell::new(0) }; ZONES_MAX];
/// How many.
static ZONES_COUNT: AtomicUsize = AtomicUsize::new(0);
/// Asks for another zone that were not delivered in the session,
static STAYED: AtomicU64 = AtomicU64::new(0);
/// those of them that were older than the last turn: the ship had asked for nothing since,
static OLD: AtomicU64 = AtomicU64::new(0);
/// those there was no room for: X4 delivered them,
static STAYED_FULL: AtomicU64 = AtomicU64::new(0);
/// and those that were under way in a sector when it was handed over.
static OPENED: AtomicU64 = AtomicU64::new(0);
/// The two banks of what an Agent asks for: the runtime ID of the space, which X4 makes its event of in the next step.
const ASKS: usize = 2;
/// Bytes of one.
const ASK: usize = 0x10;
/// In X4's event: the ship's flight asked for it. Of all that make one only those of its flight set this (0xe8f250, 0xea2c40,
/// 0xea35e0); a script's order and X4's own look at what floats do not.
const IS_ASK: usize = 0x30;

/// Another session begins.
pub(super) fn forget() {
    COUNT.store(0, Relaxed);
    ZONES_COUNT.store(0, Relaxed);
    for count in [&BEGUN, &MOST, &FULL, &SET_BACK, &NEXT, &STAYED, &OLD, &STAYED_FULL, &OPENED] {
        count.store(0, Relaxed);
    }
}

/// The crossing X4 asks for the ship `ship`, a runtime ID, in the step `tick` is kept back, or dropped where another PC works
/// its sector out (not `own`): there the ship only looks as if it stood at the border.
pub(super) fn begins(ship: u64, tick: u64, own: bool) {
    let since = own.then_some(tick as u32);
    if let Some(kept) = SHIPS[..COUNT.load(Relaxed)].iter().find(|kept| kept.get().0 == ship) {
        kept.set((ship, kept.get().1.or(since)));
        return;
    }
    let count = COUNT.load(Relaxed);
    let Some(free) = SHIPS.get(count) else {
        FULL.fetch_add(1, Relaxed);
        return;
    };
    free.set((ship, since));
    COUNT.store(count + 1, Relaxed);
    BEGUN.fetch_add(1, Relaxed);
    MOST.fetch_max(count as u64 + 1, Relaxed);
}

/// `ship` waits.
#[cfg(test)]
pub(super) fn has(ship: u64) -> bool {
    SHIPS[..COUNT.load(Relaxed)].iter().any(|kept| kept.get().0 == ship)
}

/// The record of the crossing of `ship`, whose portable key is `key`, is done on every PC in the step `tick`, whatever became
/// of it. How long the ship stood there is counted where it is this PC's `own`, from its own first ask: another PC's copy flies
/// on between two turns and may stand at the border long before the ship comes to it (MEASURED in q89-first: for 1,877 steps).
pub(super) fn ends(ship: u64, key: u64, tick: u64, own: bool) {
    let kept = SHIPS[..COUNT.load(Relaxed)].iter().map(Cell::get).find(|kept| kept.0 == ship);
    if let Some(since) = kept.filter(|_| own).and_then(|(_, since)| since) {
        delays::BORDERS.add((tick as u32).wrapping_sub(since), || key);
    }
    retain(|kept| kept != ship);
}

/// The ship `ship`, a runtime ID, lives on although its death was told, and its crossing is kept nowhere any longer: it asks for
/// it anew. X4 does so only for one that waits for nothing, and `stand` keeps back what X4 has for a ship that is stuck. Only
/// the owner has such a one here, and its turn tells the others. True: there was one.
pub(super) fn asks_anew(ship: u64) -> bool {
    let is_kept = is_own(ship);
    if is_kept {
        retain(|kept| kept != ship);
        // In a sector that was opened in this step `anew` has seen to it, on every PC alike.
        let agent = wings::agent_of(ship).filter(|&agent| wings::side_of(agent) != 0);
        agent.into_iter().for_each(asks_no_more);
    }
    is_kept
}

/// `ship` waits in a sector this PC works out.
pub(super) fn is_own(ship: u64) -> bool {
    SHIPS[..COUNT.load(Relaxed)].iter().any(|kept| kept.get().0 == ship && kept.get().1.is_some())
}

/// A ship's flight asked for the change of zone `event`. Any other, such as a mission script's order, is X4's on every PC.
pub(super) fn is_ask(event: Address) -> bool {
    event.offset(IS_ASK).read::<u8>().unwrap_or(0) != 0
}

/// The ship `ship` asks for nothing: the event X4 is about to deliver to it is of an ask from before the last turn.
pub(super) fn is_old(ship: u64) -> bool {
    wings::agent_of(ship).is_some_and(|agent| !asks(agent))
}

/// X4 is about to deliver to the ship `ship` its change into another zone of its sector, which stands still. True: X4 must
/// not deliver it.
pub(super) fn stays(ship: u64) -> bool {
    let count = ZONES_COUNT.load(Relaxed);
    let Some(free) = ZONES.get(count) else {
        STAYED_FULL.fetch_add(1, Relaxed);
        return false;
    };
    free.set(ship);
    ZONES_COUNT.store(count + 1, Relaxed);
    STAYED.fetch_add(1, Relaxed);
    OLD.fetch_add(u64::from(is_old(ship)), Relaxed);
    true
}

/// The asks `stays` kept from X4 are taken back. Not in `stays`: X4's pathing may be at the Agent then.
fn take_back() {
    let count = ZONES_COUNT.swap(0, Relaxed);
    ZONES[..count].iter().filter_map(|kept| wings::agent_of(kept.get())).for_each(asks_no_more);
}

/// `agent` waits for the space it has asked for.
fn asks(agent: Address) -> bool {
    agent.offset(AGENT_FLAG_F7A).load_plain::<u8>() != 0
}

/// `agent` waits for nothing.
fn asks_no_more(agent: Address) {
    agent.offset(AGENT_FLAG_F7A).store_plain::<u8>(0);
}

/// What `agent` has asked for in its last update, and X4 has made no event of yet, is taken back if it is a space `is_in`
/// says yes to; whether there was such an ask.
pub(super) fn take_back_asks(agent: Address, is_in: impl Fn(u64) -> bool) -> bool {
    let mut had = false;
    for bank in 0..ASKS {
        let at = agent.offset(navigation_agent::TRANSITIONS + bank * ASK);
        let space = at.load_plain::<u64>();
        if space != 0 && is_in(space) {
            at.store_plain::<u64>(0);
            had = true;
        }
    }
    if had {
        asks_no_more(agent);
    }
    had
}

/// After every step, on every PC: those that wait have not waited. One that is gone, waits no longer or is in a sector all
/// PCs work out is left to X4.
pub(super) fn stand() {
    take_back();
    retain(|ship| {
        let Some(agent) = wings::agent_of(ship).filter(|&agent| wings::side_of(agent) != 0) else {
            return false;
        };
        SET_BACK.fetch_add(u64::from(count_of(agent) > 0), Relaxed);
        let waits = begin_anew(agent);
        let behind = agent.offset(AGENT_FIELD_6A0).load_plain::<u64>();
        NEXT.fetch_add(u64::from(waits && behind != 0), Relaxed);
        waits
    });
}

/// Sector `key` is nobody's from now on: every PC counts from 0 for each ship that waits there, and no ship has asked for
/// another zone in it: which had, each PC knows for itself alone.
pub(super) fn opens(key: u64) {
    take_back();
    wings::each_in(key, |agent| anew(key, agent));
}

/// Every PC in the same step, when sector `key` is nobody's: `agent`, whose ship is there, counts from 0 if it waits, and has
/// asked for no other zone in it.
pub(super) fn anew(key: u64, agent: Address) {
    let is_in = |space: u64| {
        let space = registry::find(space).map(Address::of);
        space.is_some_and(|own| local::sector_key(own.value()) == key && !laid_out::is_highway(own))
    };
    let flies_on = |agent: Address| {
        let ship = agent.offset(navigation_agent::COMPONENT).read::<Address>().filter(|ship| !ship.is_null());
        ship.is_none_or(laid_out::is_nowhere)
    };
    if !flies_on(agent) && take_back_asks(agent, is_in) {
        OPENED.fetch_add(1, Relaxed);
    } else {
        begin_anew(agent);
    }
}

/// The updates X4 has counted for `agent`.
fn count_of(agent: Address) -> u32 {
    agent.offset(TRANSITION_UPDATES).load_plain::<u32>()
}

/// The count of `agent` is 0 if its ship waits; whether it does.
pub(super) fn begin_anew(agent: Address) -> bool {
    let waits = agent.offset(AGENT_FLAG_F7A).load_plain::<u8>() != 0;
    if waits {
        agent.offset(TRANSITION_UPDATES).store_plain::<u32>(0);
    }
    waits
}

/// Only the ships `stays` says yes to wait on, in their order.
fn retain(stays: impl Fn(u64) -> bool) {
    let mut count = 0;
    for kept in &SHIPS[..COUNT.load(Relaxed)] {
        let own = kept.get();
        if stays(own.0) {
            SHIPS[count].set(own);
            count += 1;
        }
    }
    COUNT.store(count, Relaxed);
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wt_begun", BEGUN.load(Relaxed));
    row.u64("sown_wt_most", MOST.load(Relaxed));
    row.u64("sown_wt_set_back", SET_BACK.load(Relaxed));
    row.u64("sown_wt_full", FULL.load(Relaxed));
    row.u64("sown_wt_next", NEXT.load(Relaxed));
    row.u64("sown_wt_stayed", STAYED.load(Relaxed));
    row.u64("sown_wt_old", OLD.load(Relaxed));
    row.u64("sown_wt_stayed_full", STAYED_FULL.load(Relaxed));
    row.u64("sown_wt_opened", OPENED.load(Relaxed));
}
