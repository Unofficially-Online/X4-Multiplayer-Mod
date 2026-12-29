//! Which ships' cheap update would change nothing, asked in the key stage on any thread of the pass (each task's own
//! fields only), and what the end of the walk does with the answer.
//!
//! A cheap update of a far ship (`fast_cheap`, X4's 0xe8f250) writes the state bank of this step: the position, the
//! speeds and the context copied from the bank read, two status words, the arrival pair cleared once both are set;
//! then the formation bank: empty for a ship alone, else the ship's place. `asked` compares each of them with what the
//! bank holds, after the very guards that let the fast path run. A due ship is not concerned: its turn is decided at
//! the walk's end, and only a cheap one is left out.
use x4::data::{formation, navigation_agent};
use x4::mem::prefetch;
use x4::{Address, Cell, Ordering::Relaxed};

use super::memo::{self, Place};
use super::{COUNTERS, ON, REASONS, pass_mode};
use crate::determinism::navigation::path_parallel::fast_cheap::{
    AGENT_FLAG_F7A, AGENT_PENDING_EVENTS, ContextCache, FAST_CHEAP_GUARDS, FBANK_EVENTS_5B_OFF,
    FBANK_FLAG_5A_OFF, FastCheapCtx, STATE_CONTEXT_ID_OFF, STATE_PAIR_C29_OFF, STATE_STATUS_OFF,
    STATE_TARGET_FLAG_OFF, STATE_VALID_OFF, cheap_guards,
};

/// The most ships one pass lays out (path_parallel's MAX_TASKS).
const SHIPS: usize = 131_072;
/// The most batches of one pass (path_parallel's MAX_BATCHES).
const BATCHES: usize = 64;
/// The state bank differs from what the copy would write (the step after a full update).
const WHY_STATE: usize = FAST_CHEAP_GUARDS;
/// Both arrival flags are set: the update clears them.
const WHY_ARRIVED: usize = FAST_CHEAP_GUARDS + 1;
/// A formation event waits, or the last one is still in the bank.
const WHY_EVENT: usize = FAST_CHEAP_GUARDS + 2;
/// The ship's place in the formation bank is not the known one.
pub(crate) const WHY_PLACE: usize = FAST_CHEAP_GUARDS + 3;
/// The ship's place moves with the time.
const WHY_MOVING: usize = FAST_CHEAP_GUARDS + 4;
/// The ship's place was forgotten for another ship's (`memo`): nothing says that it changed.
pub(crate) const WHY_FORGOTTEN: usize = FAST_CHEAP_GUARDS + 5;
const _: () = assert!(WHY_FORGOTTEN + 1 == REASONS);

/// 1: the task's cheap update would change nothing (the key stage's answer, each task's own byte).
static STILL: Cell<[u8; SHIPS]> = Cell::new([0; SHIPS]);
/// The tasks left out of this pass (pathing thread only).
static LEFT: Cell<[u64; SHIPS / 64]> = Cell::new([0; SHIPS / 64]);

/// The key stage's question, one a thread and pass. The contexts it found alive serve all its chunks: Move, which may
/// free one, begins after the pass, and with X4MP_PIPE_PATH=2 after the layout is told, which is after the key stage.
pub(crate) struct Asker {
    /// The fast path's own view of the pass.
    fast: FastCheapCtx,
    /// Contexts known to live.
    contexts: ContextCache,
    /// The pass's game time.
    time: f64,
    /// `STILL`.
    still: Address,
    /// By batch: X4 may give its ships cheap updates.
    far: [bool; BATCHES],
    /// The ships asked.
    asked: u32,
    /// Why not, by reason.
    why: [u32; REASONS],
}

impl Asker {
    /// For one thread of the key stage; None while the pass runs without it.
    pub(crate) fn capture(time: f64, batches: impl Iterator<Item = bool>) -> Option<Self> {
        if pass_mode() == 0 {
            return None;
        }
        let mut far = [false; BATCHES];
        for (slot, may_be_cheap) in far.iter_mut().zip(batches) {
            *slot = may_be_cheap;
        }
        Some(Self {
            fast: FastCheapCtx::capture(),
            contexts: ContextCache::new(),
            time,
            still: Address::new(STILL.as_ptr() as usize),
            far,
            asked: 0,
            why: [0; REASONS],
        })
    }

    /// The ship's lines the question reads, asked for early (the key stage has asked for the object's and the
    /// formation's already).
    #[inline]
    pub(crate) fn lines(&self, agent: Address) {
        prefetch(agent.offset(navigation_agent::PATH_FIRST));
        prefetch(agent.offset(navigation_agent::PATH_PENDING));
        prefetch(agent.offset(AGENT_FLAG_F7A));
        for bank in [self.fast.read_state_off, self.fast.write_state_off] {
            for line in [0, 0x40, 0x80, 0xb8] {
                prefetch(agent.offset(bank + line));
            }
        }
        prefetch(agent.offset(self.fast.write_state_off + STATE_VALID_OFF));
        prefetch(agent.offset(self.fast.write_state_off + STATE_PAIR_C29_OFF));
        prefetch(agent.offset(self.fast.read_fbank_off + FBANK_EVENTS_5B_OFF));
        for line in [0, 0x30, FBANK_EVENTS_5B_OFF] {
            prefetch(agent.offset(self.fast.write_fbank_off + line));
        }
        memo::prefetch(agent);
    }

    /// The lines behind the ship's pointers: its first waypoint's end, its formation's shape.
    #[inline]
    pub(crate) fn second_lines(&self, agent: Address, formation: usize) {
        let waypoint = agent.offset(navigation_agent::PATH_FIRST).load_plain::<Address>();
        if !waypoint.is_null() {
            prefetch(waypoint.offset(0x80));
        }
        if formation != 0 {
            let shape = Address::new(formation).offset(formation::proposed::SHAPE).load_plain::<Address>();
            if !shape.is_null() {
                prefetch(shape);
            }
        }
    }

    /// Task `i` of batch `batch`, ship `agent`: its answer into `STILL`. `dock`: it is about to dock. Asked after X4's
    /// event sync of the ship, which may still write its bank.
    #[inline]
    pub(crate) fn ask(&mut self, i: u32, batch: u16, agent: usize, dock: bool) {
        let mut still = 0u8;
        if self.far.get(usize::from(batch)).is_some_and(|&far| far) {
            self.asked += 1;
            match asked(&self.fast, &mut self.contexts, self.time, dock, agent, None) {
                Ok(()) => still = 1,
                Err(why) => self.why[why] += 1,
            }
        }
        self.still.offset(i as usize).store_plain::<u8>(still);
    }

    /// The thread's counts.
    pub(crate) fn done(&self) {
        COUNTERS.asked.fetch_add(u64::from(self.asked), Relaxed);
        for (sum, &n) in COUNTERS.why.iter().zip(&self.why) {
            if n != 0 {
                sum.fetch_add(i64::from(n), Relaxed);
            }
        }
    }
}

/// A plain load at `at` + `offset`.
#[inline(always)]
fn word(at: Address, offset: usize) -> u64 {
    at.offset(offset).load_plain::<u64>()
}

/// A cheap update of `agent` would write what is there: else why not. `kept`: the word of its formation place (0: none);
/// None: `memo` has it.
#[inline]
pub(crate) fn asked(
    fast: &FastCheapCtx,
    contexts: &mut ContextCache,
    time: f64,
    dock: bool,
    agent: usize,
    kept: Option<u64>,
) -> Result<(), usize> {
    let (in_formation, context) = cheap_guards(fast, contexts, time, || dock, agent)?;
    let agent = Address::new(agent);
    let read = agent.offset(fast.read_state_off);
    let write = agent.offset(fast.write_state_off);
    let mut differ = u64::from(write.offset(STATE_STATUS_OFF).load_plain::<u32>() ^ 3)
        | u64::from(write.offset(STATE_VALID_OFF).load_plain::<u32>() ^ 1);
    if word(read, STATE_TARGET_FLAG_OFF) == 0 {
        for offset in (0..0x60).step_by(8).chain((0x90..STATE_CONTEXT_ID_OFF).step_by(8)) {
            differ |= word(read, offset) ^ word(write, offset);
        }
        differ |= word(write, STATE_TARGET_FLAG_OFF) | (word(write, STATE_CONTEXT_ID_OFF) ^ context);
    }
    if differ != 0 {
        return Err(WHY_STATE);
    }
    let [arrived, notified] = write.offset(STATE_PAIR_C29_OFF).load_plain::<[u8; 2]>();
    if arrived != 0 && notified != 0 {
        return Err(WHY_ARRIVED);
    }
    let bank = agent.offset(fast.write_fbank_off);
    if agent.offset(AGENT_PENDING_EVENTS).load_plain::<u16>() != 0
        || bank.offset(FBANK_EVENTS_5B_OFF).load_plain::<u16>() != 0
    {
        return Err(WHY_EVENT);
    }
    if in_formation {
        let place = kept.map_or_else(|| memo::place(agent, bank), |kept| memo::against(agent, bank, kept));
        return match place {
            Place::Known => Ok(()),
            Place::Changed => Err(WHY_PLACE),
            Place::Forgotten => Err(WHY_FORGOTTEN),
            Place::Moving => Err(WHY_MOVING),
        };
    }
    if word(bank, 0) != 0 || bank.offset(FBANK_FLAG_5A_OFF).load_plain::<u8>() != 0 {
        return Err(WHY_PLACE);
    }
    Ok(())
}

/// The key stage said that task `i`'s cheap update changes nothing.
#[inline]
pub(crate) fn still(i: u32) -> bool {
    STILL.at(i as usize) != 0
}

/// The end of the walk (pathing thread): which cheap tasks are left out.
pub(crate) struct Leaver {
    /// The pass leaves ships out (verify and off: none).
    on: bool,
    /// The ships left out, or those verify compares.
    left: u32,
    /// The pass's mode.
    mode: u32,
}

impl Leaver {
    /// For a pass of `tasks` ships.
    pub(crate) fn begin(tasks: u32) -> Self {
        let mode = pass_mode();
        if mode != 0 {
            LEFT.with_mut(|left| left[..(tasks as usize).div_ceil(64)].fill(0));
        }
        Self { on: mode == ON, left: 0, mode }
    }

    /// Task `i` is left out: it is cheap this step and quiet.
    #[inline]
    pub(crate) fn leaves(&mut self, i: u32, cheap: bool) -> bool {
        if self.mode == 0 || !cheap || !still(i) {
            return false;
        }
        self.left += 1;
        if self.on {
            let word = i as usize / 64;
            LEFT.set_at(word, LEFT.at(word) | 1 << (i % 64));
        }
        self.on
    }

    /// The counts.
    pub(crate) fn done(&self) {
        if self.mode != 0 {
            COUNTERS.last_left.store(self.left, Relaxed);
            COUNTERS.left.fetch_add(u64::from(self.left), Relaxed);
        }
    }
}

/// Task `i` is left out of this pass (asked only while `pass_mode()` is `ON`).
#[inline]
pub(crate) fn left(i: u32) -> bool {
    LEFT.at(i as usize / 64) >> (i % 64) & 1 != 0
}

/// The pass runs `groups` groups.
pub(crate) fn runs(groups: u32) {
    COUNTERS.last_groups.store(groups, Relaxed);
}
