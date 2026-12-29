//! Who falls asleep, and whether a sleeper should have been woken: asked in the key stage, on any thread of the pass,
//! each task's own ship only.
//!
//! A ship may sleep when nothing the pass does with it between its turns would write anything, in either bank and in
//! any later step before its turn: the cheap update (`pipe_far::quiet`), X4's event sync, the count of its path points,
//! the refresh of its controller. The one thing that comes by time alone is the end of its first way point: a ship
//! whose way point ends soon stays awake.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{navigation_agent, pathing_state};
use x4::mem::prefetch;
use x4::{Address, Row, gate};

use super::{ASLEEP, AWAKE, BATCHES, DUE, ON, PASS, Pass, TABLES, VERIFY, carry, place};
use crate::determinism::navigation::path_parallel::fast_cheap::{
    AGENT_CONTEXT_ID, AGENT_FORMATION_PARENT, ContextCache, FBANK_FLAG_5A_OFF, FastCheapCtx,
    STATE_CONTEXT_ID_OFF, STATE_PAIR_C29_OFF, STATE_STATUS_OFF, STATE_TARGET_FLAG_OFF, STATE_VALID_OFF,
};
use crate::determinism::navigation::path_parallel::{MapView, ids_table};
use crate::determinism::navigation::path_pass::{count_of, count_offset};
use crate::perf::pipe_far::REASONS;
use crate::perf::pipe_far::memo::{self, Place};
use crate::perf::pipe_far::quiet::{WHY_FORGOTTEN, WHY_PLACE, asked};

/// The controller's refresh would do more than store its stamp, or the controller is not an ordinary one.
const WHY_STAMP: usize = REASONS;
/// X4's event sync would post, or copy the engine's set power.
const WHY_SYNC: usize = REASONS + 1;
/// The bank read is not as a cheap visit leaves one.
const WHY_BANK: usize = REASONS + 2;
/// A bank's count of path points is not the ship's.
const WHY_COUNT: usize = REASONS + 3;
/// The first way point ends before the ship's next turn.
const WHY_ENDS: usize = REASONS + 4;
/// It waits for an object, whose end X4 tells the Agent without an order (0xe955b0).
const WHY_WAITS: usize = REASONS + 5;
/// How many reasons there are.
const WHYS: usize = REASONS + 6;

/// The game time that is surely over before twelve steps are, with room for a faster game.
const SOON: f64 = 2.0;
/// X4's "no time".
const NO_TIME: f64 = -0.9999;
/// A way point's end.
const WAYPOINT_ENDS: usize = 0x80;
/// The time of the engine's set power: the ship's own copy, and in a bank (from the Agent, `bank * 0x1a0` further).
const POWER_TIME: usize = 0x4b8;
/// In the bank.
const BANK_POWER_TIME: usize = 0x178;
/// The object the ship waits for, and the event sync's flag that there is one.
const WAITS_FOR: usize = 0xf50;
/// The flag.
const WAITS: usize = 0xf58;
/// The missed wakes kept by name.
const KEPT: usize = 12;

/// Sleepers asked.
static CHECKED: AtomicU64 = AtomicU64::new(0);
/// Sleepers whose visit would have changed something, by reason: while no ship came or went; in a step with another
/// list; found at their turn (value 2, a sample).
static MISSED: [[AtomicU64; WHYS]; 3] = [const { [const { AtomicU64::new(0) }; WHYS] }; 3];
/// Sleepers without a word of their place (`Place::Forgotten`): awake, but not missed. There should be none.
static UNSURE: AtomicU64 = AtomicU64::new(0);
/// Visits of far ships out of their turn that kept the ship awake, by reason.
static AWAKE_WHY: [AtomicU64; WHYS] = [const { AtomicU64::new(0) }; WHYS];
/// The first ones: how many were kept, and step, key, reason of each.
static FIRST_N: AtomicU32 = AtomicU32::new(0);
/// They.
static FIRST: [[AtomicU64; 3]; KEPT] = [const { [const { AtomicU64::new(0) }; 3] }; KEPT];

/// One thread's view in the key stage.
pub(crate) struct Keeper {
    /// The pass.
    pass: Pass,
    /// The fast path's view of it.
    fast: FastCheapCtx,
    /// Contexts known to live.
    contexts: ContextCache,
    /// The pass's game time.
    time: f64,
    /// By batch: X4 may give its ships cheap updates.
    far: [bool; BATCHES],
    /// The last pass's task of a ship (a pass with another list only).
    last: Option<MapView>,
    /// This thread's `AWAKE_WHY`.
    awake: [u32; WHYS],
    /// The word of the asked ship's formation place, as its last cheap update left it (0: none).
    kept: u64,
}

impl Keeper {
    /// For one thread; None while the register is not in the pass. `far`: by batch.
    pub(crate) fn capture(time: f64, far: impl Iterator<Item = bool>) -> Option<Self> {
        let pass = PASS.get();
        if pass.mode == 0 {
            return None;
        }
        let mut by_batch = [false; BATCHES];
        for (slot, far) in by_batch.iter_mut().zip(far) {
            *slot = far;
        }
        Some(Self {
            pass,
            fast: FastCheapCtx::capture(),
            contexts: ContextCache::new(),
            time,
            far: by_batch,
            last: (pass.known && !pass.quick).then(MapView::capture),
            awake: [0; WHYS],
            kept: 0,
        })
    }

    /// The lines the questions read, asked for.
    #[inline]
    pub(crate) fn lines(&self, agent: Address) {
        if let Some(last) = &self.last {
            last.prefetch(agent.value());
        }
        if !self.pass.quick && self.pass.mode == ON {
            return; // most ships are not asked
        }
        prefetch(agent.offset(navigation_agent::PATH_FIRST));
        prefetch(agent.offset(navigation_agent::PATH_PENDING));
        prefetch(agent.offset(navigation_agent::FORMATION));
        for bank in [self.fast.read_state_off, self.fast.write_state_off] {
            for line in [0, 0x40, 0x90, STATE_VALID_OFF, STATE_PAIR_C29_OFF] {
                prefetch(agent.offset(bank + line));
            }
        }
        for line in [0, 0x30, FBANK_FLAG_5A_OFF] {
            prefetch(agent.offset(self.fast.write_fbank_off + line));
        }
    }

    /// A visit of the ship would write nothing, now and until `until` (a game time).
    fn still(&mut self, agent: usize, dock: bool, plain: bool, until: f64) -> Result<(), usize> {
        asked(&self.fast, &mut self.contexts, self.time, dock, agent, Some(self.kept))?;
        if !plain {
            return Err(WHY_STAMP);
        }
        let agent = Address::new(agent);
        let points = count_of(agent);
        let context = agent.offset(AGENT_CONTEXT_ID).load_plain::<u64>();
        let own_power = agent.offset(POWER_TIME).load_plain::<f64>();
        if agent.offset(WAITS_FOR).load_plain::<usize>() != 0 || agent.offset(WAITS).load_plain::<u8>() != 0 {
            return Err(WHY_WAITS);
        }
        for (b, bank) in [0, 1].map(|b| (b, agent.offset(state_bank(b)))) {
            let [arrived, notified] = bank.offset(STATE_PAIR_C29_OFF).load_plain::<[u8; 2]>();
            let time = bank.offset(pathing_state::APPROACHING_WAYPOINT_TIME).load_plain::<f64>();
            let power =
                agent.offset(b * pathing_state::BANK_SIZE as usize + BANK_POWER_TIME).load_plain::<f64>();
            let nothing_to_post = time <= NO_TIME && own_power >= power;
            if !nothing_to_post || (arrived != 0 && notified == 0) {
                return Err(WHY_SYNC);
            }
            if arrived != 0
                || bank.offset(STATE_STATUS_OFF).load_plain::<u32>() != 3
                || bank.offset(STATE_VALID_OFF).load_plain::<u32>() != 1
                || bank.offset(STATE_TARGET_FLAG_OFF).load_plain::<u64>() != 0
                || bank.offset(STATE_CONTEXT_ID_OFF).load_plain::<u64>() != context
                || agent.offset(navigation_agent::TRANSITIONS + b * 0x10).load_plain::<u64>() != 0
            {
                return Err(WHY_BANK);
            }
            if agent.offset(count_offset(b as u32)).load_plain::<u64>() != points {
                return Err(WHY_COUNT);
            }
        }
        let read = agent.offset(self.fast.read_fbank_off);
        let placed = if in_formation(agent) {
            match memo::against(agent, read, self.kept) {
                Place::Forgotten => return Err(WHY_FORGOTTEN),
                place => place == Place::Known,
            }
        } else {
            read.load_plain::<u64>() == 0 && read.offset(FBANK_FLAG_5A_OFF).load_plain::<u8>() == 0
        };
        if !placed {
            return Err(WHY_BANK);
        }
        let first = agent.offset(navigation_agent::PATH_FIRST);
        let (first, end) = (first.load_plain::<Address>(), first.offset(8).load_plain::<Address>());
        if first != end {
            let ends = first.offset(WAYPOINT_ENDS).load_plain::<f64>();
            let lasts = ends >= until;
            if ends > NO_TIME && !lasts {
                return Err(WHY_ENDS);
            }
        }
        Ok(())
    }

    /// Task `i` of batch `batch`, ship `agent`, after its key, its sync and its stamp: awake or asleep from this pass
    /// on. `dock`: it is about to dock; `plain`: its controller's refresh would only store its stamp.
    #[inline]
    pub(crate) fn ask(&mut self, i: u32, batch: u16, agent: usize, dock: bool, plain: bool) {
        let [read, write] = self.pass.tables;
        let was = match &self.last {
            Some(last) => last.get(agent),
            None => (self.pass.quick && self.pass.known).then_some(i),
        };
        self.kept = carry(self.pass.tables, was, i);
        let (mut was, turn) = was.map_or((AWAKE, super::EVERY), |was| {
            let table = &TABLES[usize::from(read)];
            (place(&table.state, was).load_plain::<u8>(), place(&table.turn, was).load_plain::<u8>())
        });
        let mut next = AWAKE;
        if self.far.get(usize::from(batch)).is_some_and(|&far| far) {
            let due = turn == self.pass.turn;
            if was == ASLEEP && due {
                was = DUE;
            }
            if was == ASLEEP {
                next = self.sleeper(i, agent, dock, plain);
            } else if due {
                if was == DUE && (self.pass.mode == VERIFY || self.pass.sampled) {
                    let kind = if self.pass.mode == VERIFY { usize::from(!self.pass.same) } else { 2 };
                    let _ = self.slept(i, agent, dock, plain, kind);
                }
            } else {
                match self.still(agent, dock, plain, self.time + SOON) {
                    Ok(()) => next = ASLEEP,
                    Err(why) => self.awake[why] += 1,
                }
            }
        }
        let table = &TABLES[usize::from(write)];
        place(&table.state, i).store_plain::<u8>(next);
        if next == ASLEEP && self.kept != 0 && !in_formation(Address::new(agent)) {
            // asked just now (`still`): neither bank has a place any more, so another list does not concern it
            place(&table.word, i).store_plain::<u64>(0);
        }
    }

    /// The thread's counts.
    pub(crate) fn done(&self) {
        for (all, &mine) in AWAKE_WHY.iter().zip(&self.awake).filter(|(_, mine)| **mine != 0) {
            all.fetch_add(u64::from(mine), Relaxed);
        }
    }

    /// A ship that slept until now and is laid out all the same: awake or asleep. In value 2 only a formation's ship
    /// is asked: another one that came or went may have changed its place. So is one that had a place when it was last
    /// updated: when one of two goes, X4 dissolves the formation (Formation::RemoveWingMan) without an order.
    fn sleeper(&mut self, i: u32, agent: usize, dock: bool, plain: bool) -> u8 {
        if self.pass.mode != VERIFY && self.kept == 0 && !in_formation(Address::new(agent)) {
            return if plain { ASLEEP } else { AWAKE };
        }
        if self.slept(i, agent, dock, plain, usize::from(!self.pass.same)) { ASLEEP } else { AWAKE }
    }

    /// Whether the sleeper of task `i` slept rightly; else it is counted (`kind`: `MISSED`'s) and the first are named.
    fn slept(&mut self, i: u32, agent: usize, dock: bool, plain: bool, kind: usize) -> bool {
        CHECKED.fetch_add(1, Relaxed);
        let Err(why) = self.still(agent, dock, plain, self.time) else { return true };
        if why == WHY_FORGOTTEN {
            UNSURE.fetch_add(1, Relaxed);
            return false;
        }
        // its turn is the very step of the loss: not late
        let kind = if why == WHY_PLACE && !self.pass.same { 1 } else { kind };
        MISSED[kind][why].fetch_add(1, Relaxed);
        // a formation's place after a loss is asked for, not missed
        if kind != 1 {
            let n = FIRST_N.fetch_add(1, Relaxed) as usize;
            if let Some([step, key, reason]) = FIRST.get(n) {
                step.store(gate::tick(), Relaxed);
                key.store(ids_table().offset(i as usize * 8).load_plain::<u64>(), Relaxed);
                reason.store(why as u64, Relaxed);
            }
        }
        false
    }
}

/// State bank `b` in an Agent.
const fn state_bank(b: usize) -> usize {
    navigation_agent::STATE_BANKS + b * pathing_state::BANK_SIZE as usize
}

/// The ship flies in a formation, or leads one.
#[inline]
fn in_formation(agent: Address) -> bool {
    agent.offset(navigation_agent::FORMATION).load_plain::<usize>() != 0
        || agent.offset(AGENT_FORMATION_PARENT).load_plain::<usize>() != 0
}

/// The status row's fields: `v3_missed` while no ship came or went, `v3_asked` in a step with another list, `v3_late`
/// at the turn, `v3_awake` the visits that kept a ship awake; each by reason (the fast path's nine guards, `quiet`'s
/// six, then this file's). `v3_unsure`: sleepers without a word of their place.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("v3_checked", CHECKED.load(Relaxed));
    row.u64("v3_unsure", UNSURE.load(Relaxed));
    for (name, by) in
        ["v3_missed", "v3_asked", "v3_late", "v3_awake"].into_iter().zip(MISSED.iter().chain([&AWAKE_WHY]))
    {
        let sum: u64 = by.iter().map(|n| n.load(Relaxed)).sum();
        row.u64(name, sum);
        if sum == 0 {
            continue;
        }
        row.key_join(name, "_why");
        for (why, n) in by.iter().enumerate().filter(|(_, n)| n.load(Relaxed) != 0) {
            row.append_u64(why as u64).append_text(":").append_u64(n.load(Relaxed)).append_text(",");
        }
    }
    let n = (FIRST_N.load(Relaxed) as usize).min(KEPT);
    if n != 0 {
        row.key("v3_first");
        for [step, key, why] in &FIRST[..n] {
            row.append_u64(step.load(Relaxed)).append_text(":");
            row.append_hex_u64_digits(key.load(Relaxed), 16).append_text(":");
            row.append_u64(why.load(Relaxed)).append_text(",");
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::determinism::navigation::path_parallel::fast_cheap::{AGENT_PENDING_EVENTS, FastCheapOutcome};
    use crate::perf::pipe_far::tests::Ship;

    /// The pass's time in the made-up ship's updates.
    const TIME: f64 = 100.0;

    /// A thread's view of the pass that reads bank `read`.
    fn keeper(ship: &Ship, read: u32) -> Keeper {
        Keeper {
            pass: Pass::NONE,
            fast: ship.pass(read),
            contexts: ContextCache::new(),
            time: TIME,
            far: [true; BATCHES],
            last: None,
            awake: [0; WHYS],
            kept: 0,
        }
    }

    /// A ship whose two banks a few cheap updates made equal, with nothing for the event sync to post.
    fn settled() -> std::boxed::Box<Ship> {
        let ship = Ship::new();
        for bank in 0..2 {
            let state = ship.at(state_bank(bank));
            state.offset(pathing_state::APPROACHING_WAYPOINT_TIME).store_plain::<f64>(-1.0);
            state.offset(STATE_PAIR_C29_OFF).store_plain::<u16>(0);
            ship.at(count_offset(bank as u32)).store_plain::<u64>(0);
        }
        for read in [0, 1, 0, 1] {
            assert_eq!(ship.update(&ship.pass(read)), FastCheapOutcome::HitSolo);
        }
        ship
    }

    /// Every byte of both banks, the events and the sync's words: after any one of them changed the ship stays awake, or
    /// the visits of the steps until its turn, whichever bank they read, leave it as it is.
    #[test]
    fn a_ship_that_may_sleep_is_not_changed_by_its_visits() {
        let ship = settled();
        let agent = ship.at(0).value();
        let still = |read| keeper(&ship, read).still(agent, false, true, TIME + SOON);
        assert_eq!((still(0), still(1)), (Ok(()), Ok(())));
        assert_eq!(keeper(&ship, 0).still(agent, false, false, TIME), Err(WHY_STAMP));
        let whole = ship.at(0).load_plain::<[u8; 0xf90]>();
        let banks = state_bank(0)..state_bank(2);
        let places = navigation_agent::FORMATION_BANKS..navigation_agent::FORMATION_BANKS + 0xc0;
        let events = AGENT_PENDING_EVENTS..AGENT_PENDING_EVENTS + 2;
        let mut asleep = 0;
        for offset in banks.chain(places).chain(events).chain(0xf34..0xf38) {
            for read in 0..2 {
                ship.at(offset).store_plain::<u8>(whole[offset] ^ 1);
                if still(read).is_ok() {
                    asleep += 1;
                    let before = ship.at(0).load_plain::<[u8; 0xf90]>();
                    for step in 0..3 {
                        assert_eq!(ship.update(&ship.pass((read + step) % 2)), FastCheapOutcome::HitSolo);
                    }
                    assert!(ship.at(0).load_plain::<[u8; 0xf90]>() == before, "byte {offset:#x} was missed");
                }
                ship.at(0).store_plain::<[u8; 0xf90]>(whole);
            }
        }
        assert!(asleep > 0);
    }

    /// What X4's event sync would act on keeps the ship awake: a way point near, an arrival, a newer power, an object
    /// it waits for.
    #[test]
    fn what_the_event_sync_acts_on_keeps_a_ship_awake() {
        let ship = settled();
        let agent = ship.at(0).value();
        let still = || keeper(&ship, 0).still(agent, false, true, TIME);
        for bank in 0..2 {
            let time = ship.at(state_bank(bank) + pathing_state::APPROACHING_WAYPOINT_TIME);
            time.store_plain::<f64>(3.0);
            assert_eq!(still(), Err(WHY_SYNC));
            time.store_plain::<f64>(-1.0);
            let arrived = ship.at(state_bank(bank) + STATE_PAIR_C29_OFF);
            arrived.store_plain::<u8>(1);
            assert_eq!(still(), Err(WHY_SYNC));
            arrived.store_plain::<u8>(0);
            let power = ship.at(bank * pathing_state::BANK_SIZE as usize + BANK_POWER_TIME);
            power.store_plain::<f64>(1.0);
            assert_eq!(still(), Err(WHY_SYNC));
            power.store_plain::<f64>(0.0);
            let points = ship.at(count_offset(bank as u32));
            points.store_plain::<u64>(1);
            assert_eq!(still(), Err(WHY_COUNT));
            points.store_plain::<u64>(0);
        }
        for waits in [WAITS_FOR, WAITS] {
            ship.at(waits).store_plain::<u8>(1);
            assert_eq!(still(), Err(WHY_WAITS));
            ship.at(waits).store_plain::<u8>(0);
        }
        assert_eq!(still(), Ok(()));
    }

    /// The other ship of its formation is gone, and with it the formation: the sleeper that had a place in it is awake in
    /// that step. One that never had a place is not asked.
    #[test]
    fn who_had_a_place_wakes_when_the_formation_is_gone() {
        let ship = settled();
        let agent = ship.at(0).value();
        let mut keeper = keeper(&ship, 0);
        keeper.pass.mode = ON; // and another list
        for (kept, next) in [(0, ASLEEP), (7, ASLEEP)] {
            keeper.kept = kept;
            assert_eq!(keeper.sleeper(0, agent, false, true), next);
        }
        for bank in 0..2 {
            ship.at(navigation_agent::FORMATION_BANKS + bank * 0x60).store_plain::<u64>(0x1234); // its leader
        }
        let asked = || MISSED[1][WHY_PLACE].load(Relaxed);
        let before = asked();
        assert_eq!((keeper.sleeper(0, agent, false, true), asked()), (AWAKE, before + 1));
        assert!(!keeper.slept(0, agent, false, true, 2)); // at its turn, in the same step
        assert_eq!(asked(), before + 2);
        keeper.kept = 0;
        assert_eq!(keeper.sleeper(0, agent, false, true), ASLEEP);
    }

    /// A ship whose formation is gone loses the word of its place as soon as it may sleep, and not before.
    #[test]
    fn a_place_that_is_gone_is_forgotten() {
        let ship = settled();
        let agent = ship.at(0).value();
        let i = super::super::SHIPS as u32 - 12; // nobody else's
        let table = &TABLES[1];
        let mut keeper = keeper(&ship, 0);
        keeper.pass = Pass { mode: ON, quick: true, known: true, tables: [1, 1], ..Pass::NONE };
        let leader = |of: u64| {
            for bank in 0..2 {
                ship.at(navigation_agent::FORMATION_BANKS + bank * 0x60).store_plain::<u64>(of);
            }
        };
        for (of, state, word) in [(0x1234, AWAKE, 7), (0, ASLEEP, 0)] {
            leader(of);
            table.state.set_at(i as usize, AWAKE);
            table.turn.set_at(i as usize, super::super::EVERY);
            table.word.set_at(i as usize, 7);
            keeper.ask(i, 0, agent, false, true);
            assert_eq!(
                (table.state.at(i as usize), table.word.at(i as usize)),
                (state, word),
                "leader {of:#x}"
            );
        }
    }

    /// A way point that ends before the ship's next turn keeps it awake; one far off, or without an end, does not.
    #[test]
    fn a_way_point_that_ends_soon_keeps_a_ship_awake() {
        let ship = settled();
        let point = [0u64; 0x90 / 8];
        let at = Address::new(point.as_ptr() as usize);
        ship.at(navigation_agent::PATH_FIRST).store_plain::<usize>(at.value());
        ship.at(navigation_agent::PATH_FIRST + 8).store_plain::<usize>(at.value() + 0x90);
        for bank in 0..2 {
            ship.at(count_offset(bank)).store_plain::<u64>(1);
        }
        let agent = ship.at(0).value();
        let still = || keeper(&ship, 0).still(agent, false, true, TIME + SOON);
        for (ends, may) in [(-1.0, true), (TIME + 1.0, false), (TIME + SOON, true), (TIME + 60.0, true)] {
            Address::new(point.as_ptr() as usize).offset(WAYPOINT_ENDS).store_plain::<f64>(ends);
            assert_eq!(still().is_ok(), may, "ends {ends}");
        }
    }
}
