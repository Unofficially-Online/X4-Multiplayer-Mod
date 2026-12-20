//! Compact GGPO-style speculative execution and O(1) rollback ring (Section 6 #6).
//! Tracks saved pre-step bank indices and predicted input frames up to `MAX_DEPTH`, failing closed on overflow.

use super::predictor::InputFrame;

/// Default maximum speculative lookahead depth (4 ticks = ~66.7 ms at 60 Hz).
pub(crate) const MAX_DEPTH: usize = 4;

/// Action returned when a confirmed remote input frame is reconciled against the speculative ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RollbackAction {
    /// Confirmed input matched the predicted frame bit-for-bit; confirmed frontier advanced with no rollback.
    ConfirmedNoop,
    /// Prediction diverged; restore `bank_idx` saved at `tick` in O(1) and replay from `replay_from_tick`.
    RollbackTo {
        /// Last confirmed simulation tick whose bank state is restored.
        tick: u64,
        /// Saved bank index captured immediately before `replay_from_tick` was stepped.
        bank_idx: usize,
        /// First tick that must be re-stepped using the confirmed input.
        replay_from_tick: u64,
    },
    /// Confirmed tick is outside the active speculative window (stale, ahead, or out of order).
    OutOfWindow,
}

/// Snapshot of speculative ring counters and frontier state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SpecStats {
    /// Latest confirmed simulation tick.
    pub(crate) confirmed_tick: u64,
    /// Latest speculatively stepped simulation tick.
    pub(crate) spec_tick: u64,
    /// Current number of unconfirmed speculative steps in flight.
    pub(crate) depth: usize,
    /// Total speculative steps accepted.
    pub(crate) spec_steps: u64,
    /// Total speculative steps confirmed without rollback.
    pub(crate) spec_hits: u64,
    /// Total mispredictions that triggered O(1) bank rollback.
    pub(crate) spec_rollbacks: u64,
    /// High-water mark of in-flight speculative depth.
    pub(crate) spec_max_depth: usize,
}

/// One in-flight speculative step slot stored in `SpecRing`.
#[derive(Clone, Copy)]
struct SpecEntry {
    /// Tick immediately preceding `predicted.tick` (restored on rollback).
    pre_tick: u64,
    /// Saved bank index holding `pre_tick`'s state for O(1) restoration.
    pre_bank_idx: usize,
    /// Predicted input frame used to step `predicted.tick`.
    predicted: InputFrame,
}

impl SpecEntry {
    /// Empty zero-initialized speculative slot sentinel.
    const EMPTY: Self = Self { pre_tick: 0, pre_bank_idx: 0, predicted: InputFrame::EMPTY };
}

/// Fixed-capacity speculative rollback state machine tracking in-flight ticks and bank indices.
#[derive(Clone, Copy)]
pub(crate) struct SpecRing<const MAX_DEPTH: usize> {
    /// Latest confirmed simulation tick.
    pub(crate) confirmed_tick: u64,
    /// Latest speculatively stepped simulation tick (`>= confirmed_tick`).
    pub(crate) spec_tick: u64,
    /// Number of unconfirmed speculative steps currently queued (`0..=MAX_DEPTH`).
    pub(crate) depth: usize,
    /// Circular queue index of the oldest unconfirmed speculative entry.
    head: usize,
    /// Whether at least one step or explicit tick anchor has initialized the ring.
    anchored: bool,
    /// Circular buffer of in-flight speculative step entries.
    entries: [SpecEntry; MAX_DEPTH],
    /// Cumulative speculative steps begun.
    pub(crate) spec_steps: u64,
    /// Cumulative speculative steps confirmed without rollback.
    pub(crate) spec_hits: u64,
    /// Cumulative rollbacks triggered by misprediction.
    pub(crate) spec_rollbacks: u64,
    /// Maximum speculative depth reached so far.
    pub(crate) spec_max_depth: usize,
}

impl<const MAX_DEPTH: usize> SpecRing<MAX_DEPTH> {
    /// Create an empty speculative ring anchored at tick 0.
    pub(crate) const fn new() -> Self {
        Self {
            confirmed_tick: 0,
            spec_tick: 0,
            depth: 0,
            head: 0,
            anchored: false,
            entries: [SpecEntry::EMPTY; MAX_DEPTH],
            spec_steps: 0,
            spec_hits: 0,
            spec_rollbacks: 0,
            spec_max_depth: 0,
        }
    }

    /// Create an empty speculative ring explicitly anchored at `confirmed_tick`.
    pub(crate) const fn with_confirmed_tick(confirmed_tick: u64) -> Self {
        Self {
            confirmed_tick,
            spec_tick: confirmed_tick,
            depth: 0,
            head: 0,
            anchored: true,
            entries: [SpecEntry::EMPTY; MAX_DEPTH],
            spec_steps: 0,
            spec_hits: 0,
            spec_rollbacks: 0,
            spec_max_depth: 0,
        }
    }

    /// Clear all in-flight speculative entries and anchor the ring at `confirmed_tick`.
    pub(crate) fn reset(&mut self, confirmed_tick: u64) {
        self.confirmed_tick = confirmed_tick;
        self.spec_tick = confirmed_tick;
        self.depth = 0;
        self.head = 0;
        self.anchored = true;
        self.entries = [SpecEntry::EMPTY; MAX_DEPTH];
    }

    /// Record a new speculative step saving `bank_idx` before stepping `predicted_input`.
    /// Fails closed (returns `false`) when `depth >= MAX_DEPTH` or the tick is non-sequential.
    pub(crate) fn begin_speculative_step(&mut self, bank_idx: usize, predicted_input: InputFrame) -> bool {
        if MAX_DEPTH == 0 || self.depth >= MAX_DEPTH {
            return false;
        }
        if !self.anchored && self.depth == 0 {
            if predicted_input.tick == 0 {
                return false;
            }
            let base = predicted_input.tick - 1;
            self.confirmed_tick = base;
            self.spec_tick = base;
            self.anchored = true;
        } else if predicted_input.tick != self.spec_tick.wrapping_add(1) {
            return false;
        }

        let tail = (self.head + self.depth) % MAX_DEPTH;
        self.entries[tail] =
            SpecEntry { pre_tick: self.spec_tick, pre_bank_idx: bank_idx, predicted: predicted_input };
        self.spec_tick = predicted_input.tick;
        self.depth += 1;
        self.spec_steps = self.spec_steps.wrapping_add(1);
        if self.depth > self.spec_max_depth {
            self.spec_max_depth = self.depth;
        }
        true
    }

    /// Reconcile the oldest in-flight speculative tick against `confirmed_input`.
    /// Advances `confirmed_tick` on bit-exact match, or discards speculative steps and returns `RollbackTo`.
    pub(crate) fn confirm_or_rollback(&mut self, confirmed_input: InputFrame) -> RollbackAction {
        if MAX_DEPTH == 0 || self.depth == 0 {
            return RollbackAction::OutOfWindow;
        }
        let front = self.entries[self.head];
        if confirmed_input.tick != front.predicted.tick {
            return RollbackAction::OutOfWindow;
        }

        if front.predicted.matches(&confirmed_input) {
            self.confirmed_tick = confirmed_input.tick;
            self.entries[self.head] = SpecEntry::EMPTY;
            self.head = (self.head + 1) % MAX_DEPTH;
            self.depth -= 1;
            self.spec_hits = self.spec_hits.wrapping_add(1);
            RollbackAction::ConfirmedNoop
        } else {
            self.spec_tick = front.pre_tick;
            self.depth = 0;
            self.head = 0;
            self.entries = [SpecEntry::EMPTY; MAX_DEPTH];
            self.spec_rollbacks = self.spec_rollbacks.wrapping_add(1);
            RollbackAction::RollbackTo {
                tick: front.pre_tick,
                bank_idx: front.pre_bank_idx,
                replay_from_tick: front.predicted.tick,
            }
        }
    }

    /// Peek at the oldest unconfirmed `(saved_bank_idx, predicted_input)` entry, if any.
    #[inline]
    pub(crate) fn peek_front(&self) -> Option<(usize, InputFrame)> {
        if self.depth == 0 || MAX_DEPTH == 0 {
            None
        } else {
            let front = self.entries[self.head];
            Some((front.pre_bank_idx, front.predicted))
        }
    }

    /// Latest confirmed simulation tick.
    #[inline]
    pub(crate) const fn confirmed_tick(&self) -> u64 {
        self.confirmed_tick
    }

    /// Latest speculatively stepped simulation tick.
    #[inline]
    pub(crate) const fn spec_tick(&self) -> u64 {
        self.spec_tick
    }

    /// Current number of unconfirmed speculative steps in flight.
    #[inline]
    pub(crate) const fn depth(&self) -> usize {
        self.depth
    }

    /// Cumulative speculative steps begun.
    #[inline]
    pub(crate) const fn spec_steps(&self) -> u64 {
        self.spec_steps
    }

    /// Cumulative speculative steps confirmed without rollback.
    #[inline]
    pub(crate) const fn spec_hits(&self) -> u64 {
        self.spec_hits
    }

    /// Cumulative rollbacks triggered by misprediction.
    #[inline]
    pub(crate) const fn spec_rollbacks(&self) -> u64 {
        self.spec_rollbacks
    }

    /// High-water mark of speculative lookahead depth reached.
    #[inline]
    pub(crate) const fn spec_max_depth(&self) -> usize {
        self.spec_max_depth
    }

    /// Return a copyable snapshot of all ring frontiers and counters.
    #[inline]
    pub(crate) const fn stats(&self) -> SpecStats {
        SpecStats {
            confirmed_tick: self.confirmed_tick,
            spec_tick: self.spec_tick,
            depth: self.depth,
            spec_steps: self.spec_steps,
            spec_hits: self.spec_hits,
            spec_rollbacks: self.spec_rollbacks,
            spec_max_depth: self.spec_max_depth,
        }
    }
}
