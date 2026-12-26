//! What Move RNG keeps. Everything is written on the simulation (UI) thread, apart from the counters and rings
//! (Interlocked, any thread). The thread-locals character_play reads stay C's (c_shared.h, reached by imports).
use x4::{AtomicI32, AtomicI64, CText, Cell, OwnTable, ThreadLocal};

use super::c_api::{AnswerOverride, LengthAnswer, MoveFn, NowOverride};
use super::types::{
    CHARS, CLOCK_ROWS, CharacterBody, ClockRow, ENTRIES, Entry, KINDS, MOVE_ROWS, MoveRow, PENDING, Pending,
    SITES,
};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The keyed Move.
    pub moves: Moves,
    /// The body clock.
    pub clock: Clock,
}

/// The keyed Move of NPC, SignalLeak and Player.
#[repr(C)]
pub struct Moves {
    /// The Move ring, allocated by the rows' arming.
    pub ring: Cell<Option<OwnTable<MoveRow, MOVE_ROWS>>>,
    /// Rows written so far (the next row's index).
    pub row_cursor: AtomicI64,
    /// 1 while rows are written.
    pub rows_on: AtomicI32,
    /// 1 while our entries are in the vtables.
    pub installed: Cell<i32>,
    /// 1 once a stop gave every entry back.
    pub restored: Cell<i32>,
    /// Which vtable entries hold our wrapper.
    pub swapped: Cell<[u8; SITES]>,
    /// 1 while armed: the Moves run keyed.
    pub active: AtomicI32,
    /// Moves per kind.
    pub calls: [AtomicI64; KINDS],
    /// Moves that drew, per kind.
    pub drew: [AtomicI64; KINDS],
    /// Their draws, per kind.
    pub draws: [AtomicI64; KINDS],
    /// Moves of an object without any key (keyed by their ordinal in the tick).
    pub unkeyed: AtomicI64,
    /// Moves on another thread than the simulation's (left native).
    pub foreign: AtomicI64,
    /// Moves whose draws passed actor_all's cap.
    pub unknown: AtomicI64,
    /// Moves an exception left.
    pub failures: AtomicI64,
    /// The tick the ordinals count in (u64::MAX: none yet).
    pub tick: Cell<u64>,
    /// Unkeyed Moves so far in that tick, per kind.
    pub ordinal: Cell<[u32; KINDS]>,
    /// The last arming step, for the status row.
    pub stage: Cell<CText>,
    /// Tests only: X4's Move replaced.
    pub original_override: Cell<Option<MoveFn>>,
}

/// The body clock.
#[repr(C)]
pub struct Clock {
    /// The answer ring, allocated by the rows' arming.
    pub ring: Cell<Option<OwnTable<ClockRow, CLOCK_ROWS>>>,
    /// Rows written so far.
    pub cursor: AtomicI64,
    /// 1 while rows are written.
    pub rows_on: AtomicI32,
    /// 1 while our three answer entries are in the character vtable.
    pub installed: Cell<i32>,
    /// The notes.
    pub entries: Cell<[Entry; ENTRIES]>,
    /// 1 while the answers come from the simulation's time.
    pub clock_on: AtomicI32,
    /// 1 while plays without a note are observed.
    pub observe_on: AtomicI32,
    /// Plays told by character_play.
    pub plays: AtomicI64,
    /// Plays noted with a control.
    pub noted: AtomicI64,
    /// Answers given by the clock.
    pub answers: AtomicI64,
    /// Plays outside every Move.
    pub outside: AtomicI64,
    /// Characters two bodies asked about.
    pub ambiguous: AtomicI64,
    /// Notes taken from X4's answers.
    pub observed: AtomicI64,
    /// Observed notes set again from a later answer.
    pub refined: AtomicI64,
    /// Plays of bodies keyed by their runtime ID.
    pub runtime_plays: AtomicI64,
    /// Notes moved from a runtime key to the portable ID.
    pub rekeyed: AtomicI64,
    /// 1 from a join's admission until no brought note runs any more.
    pub carried_left: Cell<i32>,
    /// Brought notes taken to this PC's number of the clip.
    pub carried_taken: AtomicI64,
    /// The character -> body map.
    pub chars: Cell<[CharacterBody; CHARS]>,
    /// Plays waiting for their body.
    pub pending: Cell<[Pending; PENDING]>,
    /// Waiting plays taken by their body.
    pub pending_taken: AtomicI64,
    /// Waiting plays dropped (too old, or the list full).
    pub pending_expired: AtomicI64,
    /// Mode for animations at load, with 0 off, 1 observe and 2 apply.
    pub load_mode: AtomicI32,
    /// Simulation time of the first ask after boot.
    pub load_t0: Cell<f64>,
    /// Whether the first ask has fixed the time.
    pub load_t0_set: Cell<i32>,
    /// New observations matching the load rule.
    pub load_notes: AtomicI64,
    /// Observations replaced by the shared clock.
    pub load_applied: AtomicI64,
    /// Boot frame observations left to the game.
    pub load_boot: AtomicI64,
    /// Digest of the rounded motion durations.
    pub load_digest: Cell<u64>,
    /// Digest of the original start times in milliseconds.
    pub load_x4_digest: Cell<u64>,
    /// X4's answer for a motion's whole length; none when it is not the function we know.
    pub length_x4: Cell<Option<LengthAnswer>>,
    /// Notes of the load that took it.
    pub length_taken: AtomicI64,
    /// Of them, those a picture of this PC had moved before.
    pub length_moved: AtomicI64,
    /// Tests only: the simulation's time.
    pub now_override: Cell<Option<NowOverride>>,
    /// Tests only: X4's remaining / elapsed answers.
    pub x4_override: Cell<Option<AnswerOverride>>,
}

/// The one state.
pub static STATE: State = State {
    moves: Moves {
        ring: Cell::new(None),
        row_cursor: AtomicI64::new(0),
        rows_on: AtomicI32::new(0),
        installed: Cell::new(0),
        restored: Cell::new(0),
        swapped: Cell::new([0; SITES]),
        active: AtomicI32::new(0),
        calls: [const { AtomicI64::new(0) }; KINDS],
        drew: [const { AtomicI64::new(0) }; KINDS],
        draws: [const { AtomicI64::new(0) }; KINDS],
        unkeyed: AtomicI64::new(0),
        foreign: AtomicI64::new(0),
        unknown: AtomicI64::new(0),
        failures: AtomicI64::new(0),
        tick: Cell::new(u64::MAX),
        ordinal: Cell::new([0; KINDS]),
        stage: Cell::new(CText::of(c"idle")),
        original_override: Cell::new(None),
    },
    clock: Clock {
        ring: Cell::new(None),
        cursor: AtomicI64::new(0),
        rows_on: AtomicI32::new(0),
        installed: Cell::new(0),
        entries: Cell::new([Entry::ZERO; ENTRIES]),
        clock_on: AtomicI32::new(0),
        observe_on: AtomicI32::new(0),
        plays: AtomicI64::new(0),
        noted: AtomicI64::new(0),
        answers: AtomicI64::new(0),
        outside: AtomicI64::new(0),
        ambiguous: AtomicI64::new(0),
        observed: AtomicI64::new(0),
        refined: AtomicI64::new(0),
        runtime_plays: AtomicI64::new(0),
        rekeyed: AtomicI64::new(0),
        carried_left: Cell::new(0),
        carried_taken: AtomicI64::new(0),
        chars: Cell::new([CharacterBody::ZERO; CHARS]),
        pending: Cell::new([Pending::ZERO; PENDING]),
        pending_taken: AtomicI64::new(0),
        pending_expired: AtomicI64::new(0),
        load_mode: AtomicI32::new(0),
        load_t0: Cell::new(0.0),
        load_t0_set: Cell::new(0),
        load_notes: AtomicI64::new(0),
        load_applied: AtomicI64::new(0),
        load_boot: AtomicI64::new(0),
        load_digest: Cell::new(0),
        load_x4_digest: Cell::new(0),
        length_x4: Cell::new(None),
        length_taken: AtomicI64::new(0),
        length_moved: AtomicI64::new(0),
        now_override: Cell::new(None),
        x4_override: Cell::new(None),
    },
};

/// The ID a caller has for an object without a portable one (a Player's Move), this thread.
pub static FALLBACK: ThreadLocal<u64> = ThreadLocal::new(0);
