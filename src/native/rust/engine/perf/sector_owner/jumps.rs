//! A player who is moved into a sector that has an owner waits for it, in the ship they are in and where that is.
//! X4 moves a ship to another sector by an event: the one of a gate, and the one of a script that puts somebody elsewhere.
//! Between two turns the other PCs have a sector otherwise than its owner, so a player in it parts the PCs at once.
//! MEASURED in s73-busy and s76-busy: two steps behind a script's warp the ships round the player were others on each PC,
//! the first one docked here and in front of the station there.
//! So every PC keeps that event, in the same step. The player counts as being there from then on, as by a click's teleport
//! (`arrivals`), and the owner hands the sector over before all else (`awaited`). In the first step in which nobody owns
//! it, or in which it flies on every PC (`flies::lets_in`), every PC delivers the event, made anew.
//!
//! WHERE A SCRIPT PUTS THE SHIP IS SAID BY ONE PC. A flight goes through a gate into a zone of the map, the same on every PC. A script
//! names a sector and a place, and X4 takes the zone that lies there or makes one: in a sector with an owner another one on each
//! PC, with a name not all PCs know. Then nothing was kept here, and the ship went at once, on every PC into its own zone.
//! MEASURED (row 474, b): in tunnel466b-0594 the ship of player 1 was put in 5,641 from a sector that was everybody's into 941, which
//! PC 2 worked out: into a new zone on PC 1 and into one that lay there on PC 2. No look found the sector equal until the player had
//! left, 1,402 steps later. In tunnel466b-0595t it went into a rock field's zone on PC 1, which has no name: the looks say nothing
//! of those, the sector 948 opened with the ship in it, and the game parted in that step (6,419).
//! So what a script asks for (`waits::is_ask` says no) waits on every PC, whatever zone each has there. After the step the PC of the
//! player aboard, of several the lowest slot, sees to it that all PCs have its zone (`whereto`), and tells zone and place by a record.
//! In its step every PC has the same crossing, and it goes as any other. A second put while it waits counts from then on, with
//! its own word. `sown_ju_put`: such ships; `sown_ju_told`: words about them; goal 0: `sown_ju_silent`, those no word came for: the
//! ship stays where it is, on every PC. All three are the same on every PC.
//! WHO WAITS AT A GATE IS PUT THERE BY NO SCRIPT. The event of a gate, of a highway's end and of an anomaly says no more than that of a
//! script (READING, 0x9a9d00, 0xbf53c0), and X4 makes a new one in every step, for it reckons that the ship is gone in the next. So
//! each of them counted as a put with a word of its own: none was heeded, for the next put stood by then, and the ship did not go
//! when the sector let it in, but only when that was quite open. MEASURED (un-02993b-46-2, both logs): player 1 stood 415, 234 and
//! 489 steps at three gates, up to 22 s, and `sown_ju_put` rose by one in each of them; at five borders without that, 16 to 164.
//! Now a ship that is moved into the same zone in the step behind the last time passes something (`passes`): it waits as a flight
//! does, from its first step on. `sown_ju_gates`: such ships, the same on every PC; each of them is once in `sown_ju_put`, too.
//! `X4MP_GATE_WAITS=0`: as before, for the red twin of a test; the same on every PC.
//! X4 puts nobody into a zone it has let go, and says nothing. MEASURED (row 525, nat-0595w1-1): a ship went on both PCs in 13,633, and
//! came on one. The cure is in `open_zones`; `sown_ju_stays` counts the ships that were sent and did not come, and must be 0.
//! Not covered: a ship without a player that a script puts from everybody's sector into another PC's; its owner's word on it
//! comes with the next turn.
//! Not covered: a script that puts a player into a room far away without a ship. They stand in that sector until it goes
//! on, and `awaited` counts how long.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state};
use x4::{Address, Cell, Row, gate, lockstep, net, registry, tls};

use super::events::count;
use super::leave::{self, Leaving};
use super::values::Reader;
use super::whereto::{self, Goes};
use super::{PLAN, arrivals, flies, local, near, owner_now, pieces, stepped, travel, zones};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// 0: whoever waits at a gate counts as put there by a script.
const SWITCH: &CStr = c"X4MP_GATE_WAITS";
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
    /// the players aboard, bit slot - 1,
    pub(super) slots: u32,
    /// the step in which a script put it, until the word is here of where that is; 0: it is known,
    pub(super) asked: u32,
    /// and the last step in which X4 moved it without an ask of its flight.
    pub(super) moved: u32,
}

impl Jump {
    /// None.
    pub(super) const NONE: Self =
        Self { crossing: Leaving::NOTHING, sector: 0, since: 0, slots: 0, asked: 0, moved: 0 };

    /// It waits for the word of where the script put the ship `ship` in step `asked`.
    pub(super) fn is_for(&self, asked: u32, ship: u64) -> bool {
        self.asked != 0 && self.asked == asked && self.crossing.ship() == ship
    }

    /// X4 moves it into the zone with the key `target` in step `tick`, as in the step before: it is at a gate or at the end of a
    /// highway. A script puts a ship once.
    pub(super) fn passes(&self, target: Option<u64>, tick: u64) -> bool {
        self.moved != 0 && tick <= u64::from(self.moved) + 1 && target == Some(self.crossing.target())
    }
}

/// Those that wait: the same on every PC.
static JUMPS: [Cell<Jump>; PLAYERS_MAX] = [const { Cell::new(Jump::NONE) }; PLAYERS_MAX];
/// Of each of these the last `Jump::asked` this PC has told a word for.
static SAID: [Cell<u32>; PLAYERS_MAX] = [const { Cell::new(0) }; PLAYERS_MAX];
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// Those that were at a gate.
static GATES: AtomicU64 = AtomicU64::new(0);
/// Ships a script put into a sector another PC works out,
static PUT: AtomicU64 = AtomicU64::new(0);
/// words about where that is,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and those no word came for: all the same on every PC.
static SILENT: AtomicU64 = AtomicU64::new(0);
/// Those that went when nobody owned the sector, the same on every PC,
static WENT: AtomicU64 = AtomicU64::new(0);
/// those that did not wait any longer,
static LATE: AtomicU64 = AtomicU64::new(0);
/// those whose ship or target was gone,
static GONE: AtomicU64 = AtomicU64::new(0);
/// and those X4 left where they were.
static STAYS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    JUMPS.iter().for_each(|own| own.set(Jump::NONE));
    SAID.iter().for_each(|own| own.set(0));
    [&PUT, &TOLD, &SILENT, &STAYS, &GATES].into_iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 4];
    IS_ON.store(net::environment_variable(SWITCH, &mut text) == 0 || text[0] != b'0', Relaxed);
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
    let kept = JUMPS.iter().find(|own| is_kept(own.get()));
    if !super::waits::is_ask(event) {
        let is_passing = |own: &&Cell<Jump>| own.get().passes(leave::key_of(target), gate::tick());
        return match kept.filter(|own| IS_ON.load(Relaxed) && is_passing(own)) {
            Some(own) => waits_on(own, sector),
            None => is_put(event, ship, [runtime, target], sector, kept),
        };
    }
    if let Some(kept) = kept {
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
    free.set(Jump { crossing, sector, since, slots, asked: 0, moved: 0 });
    slots_of(slots).for_each(|slot| arrivals::waits_for(slot, sector, since));
    true
}

/// See `waits`: the ship that waits in `kept` is still at the gate that leads into the sector `sector`.
fn waits_on(kept: &Cell<Jump>, sector: u64) -> bool {
    let (own, tick) = (kept.get(), gate::tick());
    GATES.fetch_add((own.asked != 0).into(), Relaxed);
    let must_wait = is_shut_for(sector, own.slots);
    if must_wait {
        kept.set(Jump { asked: 0, moved: tick as u32, ..own });
    } else {
        kept.set(Jump::NONE);
        slots_of(own.slots).for_each(|slot| arrivals::is_there(slot, tick));
    }
    must_wait
}

/// See `waits`: a script puts the ship into the sector `sector`; `target` is this PC's zone there. `kept`: it waits already.
fn is_put(
    event: Address,
    ship: Address,
    [runtime, target]: [u64; 2],
    sector: u64,
    kept: Option<&Cell<Jump>>,
) -> bool {
    let before = kept.map(Cell::get);
    let slots = before.map_or_else(|| aboard(ship), |own| own.slots);
    let tick = gate::tick();
    let place = kept.or_else(|| JUMPS.iter().find(|own| own.get().since == 0));
    let must_wait = is_anothers(sector, slots);
    let Some((own, key)) = place.zip(leave::key_of(runtime)).filter(|_| must_wait) else {
        if let Some(kept) = kept {
            kept.set(Jump::NONE);
            slots_of(slots).for_each(|slot| arrivals::is_there(slot, tick));
        }
        return false;
    };
    // Every PC reads its own, though one tells: whoever that is may leave the game before.
    let is_zone = || registry::find(target).map(Address::of).is_some_and(zones::is_for_ships);
    let crossing = Leaving::of(event, runtime, target)
        .or_else(|| is_zone().then(|| Leaving::into_unnamed(event, runtime, target)).flatten())
        .unwrap_or_else(|| Leaving::staying(key, 0));
    let since = before.map_or(tick, |own| own.since);
    own.set(Jump { crossing, sector, since, slots, asked: tick as u32, moved: tick as u32 });
    count(&PUT);
    slots_of(slots).for_each(|slot| arrivals::waits_for(slot, sector, tick));
    true
}

/// Who tells where a ship goes that a script put, with the players `slots` aboard: the lowest of these slots that is among those
/// `there` (both bit slot - 1). None: all of them have left.
pub(super) fn teller(slots: u32, there: u32) -> Option<u32> {
    slots_of(slots & there).next()
}

/// This PC, after step `tick`: it tells the zone and the place of those its player is aboard of, once every PC has the zone.
fn say(tick: u64) {
    for (own, said) in JUMPS.iter().zip(&SAID) {
        let jump = own.get();
        let is_ours = teller(jump.slots, travel::there()) == Some(view_points::local_slot_now());
        if jump.asked == 0 || said.get() == jump.asked || !is_ours || jump.crossing.target() == 0 {
            continue;
        }
        let mut crossing = jump.crossing;
        if !crossing.has_name() {
            let Goes::Into(key) = whereto::where_to(crossing.target()) else { continue };
            crossing.gets_name(key);
        }
        if !whereto::is_there_for_all(&crossing, tick) {
            continue;
        }
        let is_told = travel::tell_put(jump.sector, tick, |room| {
            let (asked, rest) = room.split_first_chunk_mut::<4>()?;
            *asked = jump.asked.to_le_bytes();
            Some(asked.len() + crossing.write(rest)?)
        });
        if is_told {
            said.set(jump.asked);
        }
    }
}

/// Every PC in the record's step: where a ship goes that a script put. None: it can not be read.
pub(super) fn told(bytes: &[u8]) -> Option<()> {
    let mut from = Reader(bytes);
    let asked = from.word()?;
    let crossing = Leaving::read(&mut from)?;
    let own = JUMPS.iter().find(|own| own.get().is_for(asked, crossing.ship()));
    if let Some(own) = own {
        own.set(Jump { crossing, asked: 0, ..own.get() });
        count(&TOLD);
    }
    Some(())
}

/// What waits of the jump `before` when X4 moves that ship once more, into the sector `sector`: X4 ends at the last target. A
/// flight asks for the same one again. `next`: what it asks for now; None: nobody owns that sector, and the ship goes there.
pub(super) fn again(before: Jump, next: Option<Leaving>, sector: u64) -> Jump {
    match next {
        None => Jump::NONE,
        Some(next) if next.target() == before.crossing.target() => before,
        Some(crossing) => Jump { crossing, sector, asked: 0, ..before },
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
    say(tick);
    for own in &JUMPS {
        let jump = own.get();
        if jump.asked != 0 {
            if goes(jump.since, true, tick) {
                own.set(Jump::NONE);
                count(&SILENT);
                slots_of(jump.slots).for_each(|slot| arrivals::is_there(slot, tick));
            }
            continue;
        }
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
            let is_sent = jump.crossing.arrives(time);
            count(if !is_sent {
                &GONE
            } else if is_owned {
                &LATE
            } else {
                &WENT
            });
            let ship = leave::here(jump.crossing.ship());
            let is_there = ship.is_some_and(|ship| local::sector_key(ship.value()) == jump.sector);
            STAYS.fetch_add((is_sent && !is_there).into(), Relaxed);
            stepped::each_word(jump.crossing.ship(), true);
        });
        slots_of(jump.slots).for_each(|slot| arrivals::is_there(slot, tick));
    }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_ju_put", PUT.load(Relaxed));
    row.u64("sown_ju_told", TOLD.load(Relaxed));
    row.u64("sown_ju_silent", SILENT.load(Relaxed));
    row.u64("sown_ju_stays", STAYS.load(Relaxed));
    row.u64("sown_ju_gates", GATES.load(Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ju_went", WENT.load(Relaxed));
    row.u64("sown_ju_late", LATE.load(Relaxed));
    row.u64("sown_ju_gone", GONE.load(Relaxed));
}
