//! What SETA keeps. The boundary's state is the main thread's (seta_step, MoveWorker joined); the frame hook on the
//! UI thread notes interruptions in the atomics; arming and the stop on the frame thread; the rows from any thread.
use x4::{AtomicI32, AtomicI64, CText, Cell};

use super::c_api::{CancelTest, ChargedTest, ConditionsTest, StallTest, StopTest};
use super::types::{Cause, Rule};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Tests: in place of X4's conditions.
    pub conditions_test: Cell<Option<ConditionsTest>>,
    /// Tests: in place of X4's cancel.
    pub cancel_test: Cell<Option<CancelTest>>,
    /// Tests: in place of ending a player's activity.
    pub stop_test: Cell<Option<StopTest>>,
    /// Tests: in place of X4's 'activitycharged'.
    pub charged_test: Cell<Option<ChargedTest>>,
    /// Tests: in place of the relay's stall mark.
    pub stall_test: Cell<Option<StallTest>>,
    /// The simulation's: slot 1 told md/modes.xml that SETA runs at full speed (UI thread).
    pub charged: Cell<i32>,
    /// 1 once the stop gave X4's bytes back.
    pub restored: Cell<i32>,
    /// The first failure's reason ("off", "armed", "-" or why).
    pub why: Cell<CText>,
    /// Failures, any thread (a nonzero count stops the gate at the next check).
    pub failures: AtomicI64,
    /// The boundary: the speed of this step, the speed last written, the ramp and its counters.
    pub boundary: Boundary,
    /// Bit k-1: slot k interrupted in the last frame (UI thread ORs, the boundary exchanges it to 0).
    pub cancel_mask: AtomicI32,
    /// The last interruption's slot.
    pub last_slot: AtomicI32,
    /// The last interruption's reason (X4's conditions' number).
    pub last_reason: AtomicI32,
    /// The last interruption's tick.
    pub last_tick: AtomicI64,
    /// The session's rule (set at arming).
    pub rule: Cell<Rule>,
    /// Slots present that never vote (bit k-1): a parked host, a server slot; set at arming.
    pub skip: Cell<u32>,
    /// Decided at the boundary: every SETA activity ends in this step's frame.
    pub clear: Cell<i32>,
    /// The last cancel's cause.
    pub cause: Cell<Cause>,
    /// The last cancel's slots (bit k-1).
    pub cause_mask: Cell<u32>,
    /// The last cancel's tick.
    pub cause_tick: Cell<u64>,
    /// Cancels so far.
    pub clears: Cell<u64>,
    /// Tests: sector loading, 1 on, 0 off; -1 as the session has it.
    pub loading_test: Cell<i32>,
    /// Sector loading on, bit k-1: slot k's vote is on; from the records, the same on every PC.
    pub book: Cell<u32>,
    /// Sector loading on, bit k-1: another PC's player told its vote off, an activity left here ends.
    pub book_off: Cell<u32>,
    /// Sector loading on, bit k-1: slot k's SETA activity ends at the next replay, on every PC.
    pub told_ends: AtomicI32,
    /// Sector loading on: what this PC reads about its own player (UI thread).
    pub own: Own,
    /// Counters of X4's calls into the stubs and of the refusals (any thread, Interlocked in C).
    pub calls: Calls,
}

/// The boundary's state (main thread, the MoveWorker joined) and its counters.
#[repr(C)]
pub struct Boundary {
    /// The speed of this step.
    pub speed: Cell<f64>,
    /// The speed last written into X4's word.
    pub written: Cell<f64>,
    /// The ramp's start speed.
    pub ramp_from: Cell<f64>,
    /// The ramp's target speed.
    pub ramp_to: Cell<f64>,
    /// The tick before the ramp's first step.
    pub ramp_start_tick: Cell<u64>,
    /// The ramp's length in ticks, 0 none.
    pub ramp_ticks: Cell<u64>,
    /// SETA runs by the rule.
    pub engaged: Cell<i32>,
    /// The boundary saw the present players once.
    pub present_seen: Cell<i32>,
    /// The present slots of the last step (bit k-1).
    pub present_mask: Cell<u32>,
    /// The slots asking in the last step.
    pub request_mask: Cell<u32>,
    /// The requests held after a cancel until their activity was off.
    pub veto: Cell<u32>,
    /// Steps decided.
    pub steps: Cell<u64>,
    /// Steps at another speed than 1.
    pub fast_steps: Cell<u64>,
    /// Ramps up started.
    pub engages: Cell<u64>,
    /// Ramps down started.
    pub drops: Cell<u64>,
    /// Speeds set back to 1 at once.
    pub forced: Cell<u64>,
    /// Ramps started.
    pub ramps: Cell<u64>,
    /// Game seconds the session ran at another speed than 1.
    pub game_fast_seconds: Cell<f64>,
}

/// Sector loading on: this PC's own player, judged here alone, and the counters (UI thread).
#[repr(C)]
pub struct Own {
    /// X4's answer in its last frame, 0 may run.
    pub reason: Cell<i32>,
    /// The reason the next record carries, 0 none.
    pub wanted: Cell<i32>,
    /// The tick whose record carried one, 0 none open.
    pub asked_tick: Cell<u64>,
    /// Interruptions this PC told.
    pub asks: Cell<u64>,
    /// Interruptions of every player noted here (the same on every PC).
    pub told: Cell<u64>,
    /// Told ones whose vote had ended meanwhile (the same on every PC).
    pub stale: Cell<u64>,
    /// Starts this PC did not send.
    pub kept: Cell<u64>,
    /// Votes ended at the replay (the same on every PC).
    pub ended: Cell<u64>,
    /// This PC's own vote was ended: its activity must be off before it counts again.
    pub held: Cell<i32>,
    /// What the next record says of this PC's own vote, 0 nothing.
    pub vote: Cell<i32>,
    /// The tick whose record said it, 0 none open.
    pub vote_asked_tick: Cell<u64>,
    /// Votes this PC told.
    pub votes: Cell<u64>,
}

/// Counters of the stubs' calls and the refusals (C's volatile LONG64, Interlocked).
#[repr(C)]
pub struct Calls {
    /// U::Player Move calls of the frame stub.
    pub frames: AtomicI64,
    /// X4's conditions asked for a voter (or a running SETA's non-voter).
    pub checks: AtomicI64,
    /// Interruptions noted.
    pub interrupts: AtomicI64,
    /// X4's own cancels (game over, the STOP key).
    pub x4_cancels: AtomicI64,
    /// The activity setter entering SETA.
    pub enters: AtomicI64,
    /// The activity setter leaving SETA.
    pub leaves: AtomicI64,
    /// Starts refused (the rule off, or X4's conditions).
    pub refused: AtomicI64,
    /// Faults in X4's conditions.
    pub conditions_faults: AtomicI64,
    /// MD's player.timewarp.available asks.
    pub md_asks: AtomicI64,
}

/// The one state.
pub static STATE: State = State {
    conditions_test: Cell::new(None),
    cancel_test: Cell::new(None),
    stop_test: Cell::new(None),
    charged_test: Cell::new(None),
    stall_test: Cell::new(None),
    charged: Cell::new(0),
    restored: Cell::new(0),
    why: Cell::new(CText::of(c"off")),
    failures: AtomicI64::new(0),
    boundary: Boundary {
        speed: Cell::new(1.0),
        written: Cell::new(1.0),
        ramp_from: Cell::new(1.0),
        ramp_to: Cell::new(1.0),
        ramp_start_tick: Cell::new(0),
        ramp_ticks: Cell::new(0),
        engaged: Cell::new(0),
        present_seen: Cell::new(0),
        present_mask: Cell::new(0),
        request_mask: Cell::new(0),
        veto: Cell::new(0),
        steps: Cell::new(0),
        fast_steps: Cell::new(0),
        engages: Cell::new(0),
        drops: Cell::new(0),
        forced: Cell::new(0),
        ramps: Cell::new(0),
        game_fast_seconds: Cell::new(0.0),
    },
    cancel_mask: AtomicI32::new(0),
    last_slot: AtomicI32::new(0),
    last_reason: AtomicI32::new(0),
    last_tick: AtomicI64::new(0),
    rule: Cell::new(Rule::ALL),
    skip: Cell::new(0),
    clear: Cell::new(0),
    cause: Cell::new(Cause::NONE),
    cause_mask: Cell::new(0),
    cause_tick: Cell::new(0),
    clears: Cell::new(0),
    loading_test: Cell::new(-1),
    book: Cell::new(0),
    book_off: Cell::new(0),
    told_ends: AtomicI32::new(0),
    own: Own {
        reason: Cell::new(0),
        wanted: Cell::new(0),
        asked_tick: Cell::new(0),
        asks: Cell::new(0),
        told: Cell::new(0),
        stale: Cell::new(0),
        kept: Cell::new(0),
        ended: Cell::new(0),
        held: Cell::new(0),
        vote: Cell::new(0),
        vote_asked_tick: Cell::new(0),
        votes: Cell::new(0),
    },
    calls: Calls {
        frames: AtomicI64::new(0),
        checks: AtomicI64::new(0),
        interrupts: AtomicI64::new(0),
        x4_cancels: AtomicI64::new(0),
        enters: AtomicI64::new(0),
        leaves: AtomicI64::new(0),
        refused: AtomicI64::new(0),
        conditions_faults: AtomicI64::new(0),
        md_asks: AtomicI64::new(0),
    },
};
