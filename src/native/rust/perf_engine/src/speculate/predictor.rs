//! Remote-player input predictor for GGPO-style speculative stepping (Section 6 #6).
//! Holds each remote slot's last confirmed input digest and checks incoming confirmed frames bit-for-bit.

/// Canonical digest of one simulation tick's player inputs across active slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InputFrame {
    /// Simulation tick this input frame applies to.
    pub(crate) tick: u64,
    /// Bitmask of participating player slots represented in `hash`.
    pub(crate) slot_mask: u16,
    /// Deterministic 64-bit digest of all slot inputs for `tick`.
    pub(crate) hash: u64,
}

impl InputFrame {
    /// Empty zero-initialized input frame sentinel.
    pub(crate) const EMPTY: Self = Self { tick: 0, slot_mask: 0, hash: 0 };

    /// Construct an `InputFrame` for `tick`, `slot_mask`, and `hash`.
    #[inline]
    pub(crate) const fn new(tick: u64, slot_mask: u16, hash: u64) -> Self {
        Self { tick, slot_mask, hash }
    }

    /// Return `true` when `self` and `other` agree bit-for-bit on tick, slots, and input digest.
    #[inline]
    pub(crate) const fn matches(&self, other: &Self) -> bool {
        self.tick == other.tick && self.slot_mask == other.slot_mask && self.hash == other.hash
    }
}

/// Last-input hold predictor across up to `SLOTS` remote player slots.
#[derive(Clone, Copy)]
pub(crate) struct InputPredictor<const SLOTS: usize> {
    /// Last confirmed input hash per remote player slot.
    slot_hash: [u64; SLOTS],
    /// Whether each slot has received at least one confirmed input.
    slot_seen: [bool; SLOTS],
    /// Last confirmed combined frame for multi-slot reconciliation.
    last_frame: InputFrame,
    /// Whether any combined frame has been confirmed yet.
    has_frame: bool,
    /// Total reconciliation checks executed.
    predictions: u64,
    /// Reconciliation checks where predicted input matched confirmed input bit-for-bit.
    hits: u64,
    /// Reconciliation checks where confirmed input diverged from prediction.
    mispredicts: u64,
}

impl<const SLOTS: usize> InputPredictor<SLOTS> {
    /// Create a fresh predictor with all remote slots unseeded and zero counters.
    pub(crate) const fn new() -> Self {
        Self {
            slot_hash: [0; SLOTS],
            slot_seen: [false; SLOTS],
            last_frame: InputFrame::EMPTY,
            has_frame: false,
            predictions: 0,
            hits: 0,
            mispredicts: 0,
        }
    }

    /// Clear all held slot inputs and prediction counters.
    pub(crate) fn reset(&mut self) {
        self.slot_hash = [0; SLOTS];
        self.slot_seen = [false; SLOTS];
        self.last_frame = InputFrame::EMPTY;
        self.has_frame = false;
        self.predictions = 0;
        self.hits = 0;
        self.mispredicts = 0;
    }

    /// Seed `slot`'s baseline confirmed input digest before speculation begins.
    pub(crate) fn record_slot(&mut self, slot: usize, hash: u64) {
        if slot < SLOTS {
            self.slot_hash[slot] = hash;
            self.slot_seen[slot] = true;
            if slot < 16 {
                self.last_frame = InputFrame::new(self.last_frame.tick, 1u16 << slot, hash);
                self.has_frame = true;
            }
        }
    }

    /// Seed a multi-slot baseline confirmed frame before speculation begins.
    pub(crate) fn seed_frame(&mut self, frame: InputFrame) {
        self.last_frame = frame;
        self.has_frame = true;
        if frame.slot_mask.count_ones() == 1 {
            let slot = frame.slot_mask.trailing_zeros() as usize;
            if slot < SLOTS {
                self.slot_hash[slot] = frame.hash;
                self.slot_seen[slot] = true;
            }
        }
    }

    /// Predict `slot`'s input for `tick` by holding its last confirmed digest.
    #[inline]
    pub(crate) fn predict(&self, slot: usize, tick: u64) -> InputFrame {
        if slot < SLOTS && slot < 16 {
            InputFrame { tick, slot_mask: 1u16 << slot, hash: self.slot_hash[slot] }
        } else {
            InputFrame { tick, slot_mask: 0, hash: 0 }
        }
    }

    /// Predict the combined multi-slot input frame for `tick` by holding the last confirmed frame.
    #[inline]
    pub(crate) const fn predict_next(&self, tick: u64) -> InputFrame {
        InputFrame { tick, slot_mask: self.last_frame.slot_mask, hash: self.last_frame.hash }
    }

    /// Compare `confirmed` against the held prediction and update the held state.
    /// Returns `true` on a bit-exact match (zero rollback) and `false` on mispredict.
    pub(crate) fn reconcile(&mut self, confirmed: InputFrame) -> bool {
        let matched = if confirmed.slot_mask.count_ones() == 1 {
            let slot = confirmed.slot_mask.trailing_zeros() as usize;
            if slot < SLOTS {
                let hit = self.slot_seen[slot] && self.slot_hash[slot] == confirmed.hash;
                self.slot_hash[slot] = confirmed.hash;
                self.slot_seen[slot] = true;
                self.last_frame = confirmed;
                self.has_frame = true;
                hit
            } else {
                false
            }
        } else {
            let hit = self.has_frame
                && self.last_frame.slot_mask == confirmed.slot_mask
                && self.last_frame.hash == confirmed.hash;
            self.last_frame = confirmed;
            self.has_frame = true;
            hit
        };

        self.predictions = self.predictions.wrapping_add(1);
        if matched {
            self.hits = self.hits.wrapping_add(1);
        } else {
            self.mispredicts = self.mispredicts.wrapping_add(1);
        }
        matched
    }

    /// Total reconciliation checks recorded.
    #[inline]
    pub(crate) const fn predictions(&self) -> u64 {
        self.predictions
    }

    /// Total bit-exact prediction hits recorded.
    #[inline]
    pub(crate) const fn hits(&self) -> u64 {
        self.hits
    }

    /// Total mispredictions recorded.
    #[inline]
    pub(crate) const fn mispredicts(&self) -> u64 {
        self.mispredicts
    }
}
