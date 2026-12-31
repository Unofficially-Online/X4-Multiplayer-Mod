//! ONE SHIP OF A SECTOR THAT GOES ON is put once more: every PC works the sector out, its ships fly and fight and trade, and
//! one of them was found otherwise on some PC (`mend`). In the record's step every PC makes the ship what the judge wrote
//! (`pieces::put_staying`), and all aboard begin anew here, in the same step. It is a crossing (`leave::let_cross`) without
//! the move: nobody hears of an arrival, and the ship stays where it is.
//! For a sector that stands still it is `leave::stays`: there nobody begins before the sector opens.
//! In this order, on every PC alike:
//! - The scripts of the pilots and of all at a post aboard end. What they had come to may be another thing on each PC, so
//!   each PC takes what that costs from its own numbers, nobody outside hears of it, and nothing is cleaned up by them that
//!   others have a share in.
//! - The orders are made anew as the judge wrote them, and what the old ones raised is forgotten (`leave::orders_anew`).
//! - The ship waits for no dock and was promised none, and nobody waits for one of its own (`books::leaves`). A GUEST THAT
//!   WAS PROMISED A DOCK THERE HEARS THAT IT IS GONE, as when X4 takes it back, and asks again: its scripts run on.
//! - Who hit whom, places kept, wants, radars, tows, claims and wrecks being cut, the time X4 works out how it flies, and
//!   what it waits for in its flight begin anew, for the ship and for all in its docks, as when a sector opens.
//! - All aboard begin, with what the judge's people kept in mind.
//! A SHIP WITH A PLAYER ABOARD IS LEFT ALONE: who flies it is no script, and that player's PC is right about it. The judge
//! must not name one; `sown_on_player` counts each that was. Not so before a player's own place opens for all (`flies`):
//! there that player's PC is the one that tells, their own ship like the others, and every PC puts it, theirs too.
//! Not covered: a station, whose people begin when a sector opens and else never; deals the scripts had under way that no
//! order of the ship knows of; whoever else keeps something in mind about what the ship was.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state};
use x4::{Address, Cell, Row, gate, lockstep, registry, tls};

use super::events::count;
use super::travel::{self, MET};
use super::{
    after, attention, banks, bodied, books, carried, hushed, jumps, kept, leave, local, orders, owner_now,
    pieces, pilot, props, radars, spaces, standing, stock, takers, trade, waits, wings, zones,
};

/// The random word's domain, "X4LRESUM".
const DOMAIN: u64 = 0x5834_4c52_4553_554d;

/// Ships that were put so,
static PUT: AtomicU64 = AtomicU64::new(0);
/// who began aboard,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// and one number of both, in their order. The same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Not touched, for a player is aboard. The same on every PC, and the goal is 0.
static PLAYERS: AtomicU64 = AtomicU64::new(0);
/// People whose scripts ended: each PC's own number.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Somebody aboard could not begin, or the ship has more in its docks than there is room for. More than 0: it may part.
static LOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&PUT, &BEGUN, &SUM, &PLAYERS, &ENDED, &LOST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The live `ship` lies in a sector every PC works out, which goes on.
pub(super) fn goes_on(ship: Address) -> bool {
    owner_now(local::sector_key(ship.value())) == 0
}

/// Every PC in the record's step, before anything is done to `ship`: a player is aboard, so nothing is. `by`: who told it,
/// when their own word about their own ship counts.
pub(super) fn is_a_players(ship: Address, by: Option<u32>) -> bool {
    let is_one = is_anothers(jumps::aboard(ship), by);
    PLAYERS.fetch_add(is_one.into(), Relaxed);
    is_one
}

/// A ship with the players `aboard` (bit slot - 1) is not set as `by` told it: somebody is in it, and they are not.
pub(super) fn is_anothers(aboard: u32, by: Option<u32>) -> bool {
    let is_theirs = by.is_some_and(|slot| aboard >> (slot - 1) & 1 == 1);
    aboard != 0 && !is_theirs
}

/// Every PC in the record's step: the live `ship` with the key `key` is what the judge wrote by now, in a sector that goes on.
/// `orders` and `posts` are the judge's, as in `leave::let_cross`.
pub(super) fn go(ship: Address, key: u64, orders: orders::Written<'_>, posts: &[u8]) {
    let block = tls::x4_block();
    if block.is_null() {
        return count(&LOST);
    }
    let word = block.offset(thread_state::RNG_STATE);
    let draw = |stream: u64, object: u64| {
        word.store_plain::<u64>(lockstep::seed(DOMAIN, gate::tick(), object, stream, 0, 0));
    };
    let pilots = pilot::Pilots::of(ship, leave::key_with_drones);
    LOST.fetch_add(pilots.more.into(), Relaxed);
    let told = hushed::last_told();
    let people = || travel::aboard(posts).filter_map(|told| told.person());
    for (object, person) in pilots.all().chain(people()) {
        draw(1, object);
        ends(person);
    }
    draw(2, key);
    if !books::leaves(ship, key) {
        count(&LOST);
    }
    leave::orders_anew(ship, &pilots, told, orders, draw);
    anew(ship);
    let mut begun = 0;
    for (object, pilot) in pilots.each() {
        draw(3, object);
        pilot::start(pilot);
        begun += 1;
    }
    for told in travel::aboard(posts) {
        let begins = told.person().is_some_and(|(object, person)| {
            draw(5, object);
            told.begin_now(person)
        });
        begun += u64::from(begins);
        LOST.fetch_add((!begins).into(), Relaxed);
    }
    // Last, so that nothing waits any more, whoever began.
    draw(6, key);
    let runtime_of = |own: Address| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let ships = || pilots.each().filter_map(|(key, _)| leave::here(key)).chain([ship]);
    carried::crossed(true, |id| ships().any(|own| runtime_of(own) == id));
    after::crossed(key);
    count(&PUT);
    BEGUN.fetch_add(begun, Relaxed);
    SUM.store(sum(SUM.load(Relaxed), key, gate::tick(), begun), Relaxed);
}

/// The scripts of `person` end. What that does hangs on what they had come to on this PC: its numbers are this PC's own, and
/// for everybody outside it is as at another PC's sector: nothing of it is heard, told or done to them.
fn ends(person: Address) {
    count(&ENDED);
    local::by_some(|| leave::as_owner(false, || trade::ending(person, false, || pilot::stop(person))));
}

/// Every PC in the same step, when all scripts aboard have ended: what `ship` and all in its docks keep of the time before,
/// and no turn tells, begins anew, as when a sector opens (`travel`).
fn anew(ship: Address) {
    radars::crosses(ship);
    let Some(count) = pieces::under(ship, &MET) else {
        return count(&LOST);
    };
    let all: &[Cell<u64>] = &MET[..count];
    attention::looks_anew(all);
    bodied::begins(attention::runtime_of(ship)); // behind that
    props::looks_anew(ship);
    for runtime in all.iter().map(Cell::get) {
        let Some(own) = registry::find(runtime).map(Address::of) else { continue };
        standing::settle(own);
        spaces::settle(own);
        if !pilot::is_ship(own) {
            continue;
        }
        stock::settle(own);
        zones::flies_anew(own);
        if let Some(agent) = wings::agent_of(runtime) {
            waits::anew(local::sector_key(own.value()), agent);
            kept::anew(agent);
        }
        takers::anew(own);
    }
    if let Some(sector) = local::sector_of(ship.value()) {
        banks::handed(sector, all);
    }
}

/// `before` with one ship more, that was put in step `tick`; `begun`: so many began aboard.
pub(super) const fn sum(before: u64, ship: u64, tick: u64, begun: u64) -> u64 {
    lockstep::mix(lockstep::mix(lockstep::mix(before ^ ship) ^ tick) ^ begun)
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_on_put", PUT.load(Relaxed));
    row.u64("sown_on_begun", BEGUN.load(Relaxed));
    row.hex64("sown_on_sum", SUM.load(Relaxed));
    row.u64("sown_on_player", PLAYERS.load(Relaxed));
    row.u64("sown_on_ended", ENDED.load(Relaxed));
    row.u64("sown_on_lost", LOST.load(Relaxed));
}
