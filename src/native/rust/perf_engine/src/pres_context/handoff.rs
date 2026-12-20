//! Lock-free double-buffered presentation handoff between `MoveWorker` (`slot 3`) and the
//! dedicated Presentation Thread (`GameRender` slot 10, `UI Move` slot 6, and extra frames).
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release, SeqCst},
};

use x4::{os, thread};

/// Sentinel indicating no bank is currently published or being read by the presentation thread.
pub(crate) const NONE: u32 = u32::MAX;

/// Lease acquired by the Presentation Thread while reading a published bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PresentLease {
    /// Bank index pinned for the duration of this render/UI frame.
    pub bank: u32,
    /// Simulation step tick represented by `bank`.
    pub tick: u64,
    /// `true` when this frame re-presents the same tick as the prior frame (extra frame).
    pub extra_frame: bool,
}

/// Snapshot of handoff state and diagnostic counters for status rows and tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HandoffStats {
    /// Latest bank published by `MoveWorker`, or `NONE`.
    pub published_bank: u32,
    /// Latest simulation tick published by `MoveWorker`.
    pub published_tick: u64,
    /// Bank currently pinned by the Presentation Thread, or `NONE`.
    pub pres_reading_bank: u32,
    /// Whether a presentation frame is currently active.
    pub in_flight: bool,
    /// Cumulative nanoseconds `MoveWorker` waited for the next write bank to clear.
    pub wait_ns: u64,
    /// Total banks published by `MoveWorker`.
    pub published_count: u64,
    /// Total frames completed by the Presentation Thread.
    pub presented_count: u64,
    /// Total `UI Move` frames executed on the Presentation Thread.
    pub ui_frames: u64,
    /// Published steps overwritten by a newer step before presentation observed them.
    pub dropped_stale: u64,
}

/// Lock-free handoff state machine coordinating `MoveWorker` and the Presentation Thread.
pub(crate) struct Handoff {
    /// Latest bank published at `slot 3` end (`0`, `1`, or `NONE`).
    published_bank: AtomicU32,
    /// Simulation tick corresponding to `published_bank`.
    published_tick: AtomicU64,
    /// Bank currently being read by the Presentation Thread (`NONE` when idle).
    pres_reading_bank: AtomicU32,
    /// `true` between `begin_present` and `end_present`.
    in_flight: AtomicBool,
    /// Last step tick acquired by the Presentation Thread (distinguishes stale drops from active frames).
    last_acquired_tick: AtomicU64,
    /// Last step tick completed by the Presentation Thread (tracks extra frames).
    last_presented_tick: AtomicU64,
    /// Cumulative nanoseconds `MoveWorker` waited for `pres_reading_bank` to release `next_write_bank`.
    wait_ns: AtomicU64,
    /// Total publications made by `MoveWorker`.
    published_count: AtomicU64,
    /// Total presentations completed by the Presentation Thread.
    presented_count: AtomicU64,
    /// Total UI Move frames run on the Presentation Thread.
    ui_frames: AtomicU64,
    /// Count of published ticks superseded before being presented.
    dropped_stale: AtomicU64,
}

impl Handoff {
    /// Construct an idle handoff state machine at compile time.
    pub(crate) const fn new() -> Self {
        Self {
            published_bank: AtomicU32::new(NONE),
            published_tick: AtomicU64::new(0),
            pres_reading_bank: AtomicU32::new(NONE),
            in_flight: AtomicBool::new(false),
            last_acquired_tick: AtomicU64::new(0),
            last_presented_tick: AtomicU64::new(0),
            wait_ns: AtomicU64::new(0),
            published_count: AtomicU64::new(0),
            presented_count: AtomicU64::new(0),
            ui_frames: AtomicU64::new(0),
            dropped_stale: AtomicU64::new(0),
        }
    }

    /// Reset handoff state and clear published bank pointers (between sessions or on restore).
    pub(crate) fn reset(&self) {
        self.published_bank.store(NONE, Release);
        self.published_tick.store(0, Release);
        self.pres_reading_bank.store(NONE, Release);
        self.in_flight.store(false, Release);
        self.last_acquired_tick.store(0, Release);
        self.last_presented_tick.store(0, Release);
        self.wait_ns.store(0, Relaxed);
        self.published_count.store(0, Relaxed);
        self.presented_count.store(0, Relaxed);
        self.ui_frames.store(0, Relaxed);
        self.dropped_stale.store(0, Relaxed);
    }

    /// Return the complementary bank index `MoveWorker` will overwrite on the next step.
    pub(crate) const fn next_write_bank(bank: u32) -> u32 {
        bank ^ 1
    }

    /// Return `true` when `bank` is not currently pinned by the Presentation Thread.
    pub(crate) fn can_write_bank(&self, bank: u32) -> bool {
        self.pres_reading_bank.load(Acquire) != bank
    }

    /// Publish `(bank, tick)` without blocking; returns `true` if `next_write_bank` is already free.
    pub(crate) fn publish_now(&self, bank: u32, tick: u64) -> bool {
        let prev_tick = self.published_tick.load(Relaxed);
        if prev_tick != 0 && prev_tick > self.last_acquired_tick.load(Acquire) {
            self.dropped_stale.fetch_add(1, Relaxed);
        }
        self.published_tick.store(tick, Release);
        self.published_bank.store(bank, SeqCst);
        self.published_count.fetch_add(1, Relaxed);
        let next_bank = Self::next_write_bank(bank);
        self.pres_reading_bank.load(SeqCst) != next_bank
    }

    /// Spin-yield until the Presentation Thread releases `bank`, recording elapsed wait nanoseconds.
    pub(crate) fn wait_write_bank(&self, bank: u32) {
        if self.pres_reading_bank.load(SeqCst) != bank {
            return;
        }
        let start = os::now_ns();
        let mut spins = 0u32;
        while self.pres_reading_bank.load(SeqCst) == bank {
            spins = spins.wrapping_add(1);
            if spins & 63 == 0 {
                thread::switch_to_thread();
            } else {
                thread::yield_processor();
            }
        }
        self.wait_ns.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    }

    /// Publish `(bank, tick)` and return with 0 wait unless Presentation is reading `next_write_bank`.
    pub(crate) fn publish(&self, bank: u32, tick: u64) {
        if !self.publish_now(bank, tick) {
            self.wait_write_bank(Self::next_write_bank(bank));
        }
    }

    /// Acquire the latest published bank on the Presentation Thread for step or extra frames.
    pub(crate) fn begin_present(&self) -> Option<PresentLease> {
        if self.in_flight.compare_exchange(false, true, Acquire, Relaxed).is_err() {
            return None;
        }
        loop {
            let bank = self.published_bank.load(Acquire);
            if bank == NONE {
                self.pres_reading_bank.store(NONE, Release);
                self.in_flight.store(false, Release);
                return None;
            }
            self.pres_reading_bank.store(bank, SeqCst);
            let verified_bank = self.published_bank.load(SeqCst);
            let tick = self.published_tick.load(Acquire);
            if verified_bank == bank {
                let extra_frame = tick != 0 && tick == self.last_presented_tick.load(Relaxed);
                self.last_acquired_tick.store(tick, Release);
                return Some(PresentLease { bank, tick, extra_frame });
            }
        }
    }

    /// Record a `UI Move` frame executed on the Presentation Thread.
    pub(crate) fn record_ui_frame(&self) {
        self.ui_frames.fetch_add(1, Relaxed);
    }

    /// Release the currently pinned bank on the Presentation Thread after render and UI complete.
    pub(crate) fn end_present(&self, lease: PresentLease) {
        self.last_presented_tick.store(lease.tick, Release);
        self.presented_count.fetch_add(1, Relaxed);
        self.pres_reading_bank.store(NONE, SeqCst);
        self.in_flight.store(false, Release);
    }

    /// Read a snapshot of the handoff state and counters for diagnostics.
    pub(crate) fn stats(&self) -> HandoffStats {
        HandoffStats {
            published_bank: self.published_bank.load(Acquire),
            published_tick: self.published_tick.load(Acquire),
            pres_reading_bank: self.pres_reading_bank.load(Acquire),
            in_flight: self.in_flight.load(Acquire),
            wait_ns: self.wait_ns.load(Relaxed),
            published_count: self.published_count.load(Relaxed),
            presented_count: self.presented_count.load(Relaxed),
            ui_frames: self.ui_frames.load(Relaxed),
            dropped_stale: self.dropped_stale.load(Relaxed),
        }
    }
}
