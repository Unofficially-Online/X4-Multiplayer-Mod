//! Zero-pause future-tick apply state machine for asynchronous sector Merkle resync.
//! Streams diffs while simulation keeps running at 60 Hz, then applies atomically at `apply_tick`.

use core::cmp::Ordering;

/// Maximum number of async micro-convergence rounds before failing closed to full resync.
pub const MAX_ROUNDS: u8 = 2;

/// Fallback reason: an unrepairable structural mismatch or batch overflow was encountered.
pub const REASON_UNREPAIRABLE: u8 = 1;
/// Fallback reason: Merkle roots still diverged after exhausting `MAX_ROUNDS`.
pub const REASON_MAX_ROUNDS: u8 = 2;
/// Fallback reason: invalid resync parameters (empty client mask, zero sectors, or zero chunks).
pub const REASON_INVALID_ARGS: u8 = 3;
/// Fallback reason: simulation advanced past `apply_tick` without applying the scheduled batch.
pub const REASON_MISSED_APPLY_TICK: u8 = 4;

/// State of one zero-pause async sector Merkle resync session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionState {
    /// No divergence active; simulation runs normally.
    Idle,
    /// Diff chunks are streaming asynchronously while simulation runs uninterrupted at 60 Hz.
    Streaming {
        /// Active convergence round (`1..=MAX_ROUNDS`).
        round: u8,
        /// Simulation tick on which the sector mismatch was detected.
        detected_tick: u64,
        /// Number of diverging sectors included in this round's diff.
        sector_count: u16,
        /// Total async diff chunks scheduled for this round.
        chunks_total: u16,
        /// Bitmask of client slots that have ACKed all chunks for this round.
        chunks_acked_mask: u32,
    },
    /// All required clients ACKed; every peer applies the buffered diff atomically at `apply_tick`.
    Scheduled {
        /// Active convergence round (`1..=MAX_ROUNDS`).
        round: u8,
        /// Future simulation tick at which the diff batch is applied in place.
        apply_tick: u64,
    },
    /// Post-apply Merkle roots matched bit-for-bit across all peers.
    Converged {
        /// Number of async rounds required to achieve convergence (`1..=MAX_ROUNDS`).
        rounds_used: u8,
        /// Simulation tick on which the converging diff was applied.
        applied_tick: u64,
    },
    /// Fail-closed fallback requesting a full resync.
    NeedsFullResync {
        /// Machine-readable fallback reason code (`REASON_*`).
        reason: u8,
    },
}

/// Per-tick action returned by `ResyncSession::step_at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyAction {
    /// No resync action this tick; simulation continues running at 60 Hz with zero pause.
    None,
    /// Apply the buffered diff batch atomically on this tick.
    ApplyNow,
    /// Abort async repair and fall back to full resync (fail-closed).
    FallbackFullResync,
}

/// State machine coordinating zero-pause async diff streaming and future-tick atomic apply.
#[derive(Clone, Copy, Debug)]
pub struct ResyncSession {
    /// Current protocol state.
    state: SessionState,
    /// Bitmask of required client slots that must ACK before scheduling `apply_tick`.
    required_client_mask: u32,
    /// Sector count carried into the current or next micro-convergence round.
    last_sector_count: u16,
    /// Chunk count carried into the current or next micro-convergence round.
    last_chunks_total: u16,
    /// Number of simulation pause/wait steps incurred (always 0 during async streaming).
    wait_steps: u64,
    /// Number of uninterrupted simulation steps executed while streaming or awaiting `apply_tick`.
    streamed_steps: u64,
}

impl ResyncSession {
    /// Create a new resync session in the `Idle` state.
    pub const fn new() -> Self {
        Self {
            state: SessionState::Idle,
            required_client_mask: 0,
            last_sector_count: 0,
            last_chunks_total: 0,
            wait_steps: 0,
            streamed_steps: 0,
        }
    }

    /// Reset the session back to `Idle` and clear transient masks and step counters.
    pub fn reset(&mut self) {
        self.state = SessionState::Idle;
        self.required_client_mask = 0;
        self.last_sector_count = 0;
        self.last_chunks_total = 0;
        self.wait_steps = 0;
        self.streamed_steps = 0;
    }

    /// Return the current session state.
    pub const fn state(&self) -> SessionState {
        self.state
    }

    /// Return the bitmask of clients required to ACK the active round.
    pub const fn required_client_mask(&self) -> u32 {
        self.required_client_mask
    }

    /// Return `Some(apply_tick)` when in `Scheduled`, otherwise `None`.
    pub const fn apply_tick(&self) -> Option<u64> {
        match self.state {
            SessionState::Scheduled { apply_tick, .. } => Some(apply_tick),
            _ => None,
        }
    }

    /// Return the number of simulation pause steps incurred (always 0 for zero-pause async repair).
    pub const fn wait_steps(&self) -> u64 {
        self.wait_steps
    }

    /// Return the number of uninterrupted simulation steps run while streaming or awaiting apply.
    pub const fn streamed_steps(&self) -> u64 {
        self.streamed_steps
    }

    /// Return true when the session is in `Idle`.
    pub const fn is_idle(&self) -> bool {
        matches!(self.state, SessionState::Idle)
    }

    /// Return true when the session has converged bit-for-bit.
    pub const fn is_converged(&self) -> bool {
        matches!(self.state, SessionState::Converged { .. })
    }

    /// Return true when the session has failed closed to full resync.
    pub const fn needs_full_resync(&self) -> bool {
        matches!(self.state, SessionState::NeedsFullResync { .. })
    }

    /// Begin or refresh async diff streaming on sector mismatch; fails closed if unrepairable.
    pub fn on_sector_mismatch(
        &mut self,
        tick: u64,
        client_mask: u32,
        sector_count: u16,
        chunks_total: u16,
        has_unrepairable: bool,
    ) -> SessionState {
        if matches!(self.state, SessionState::NeedsFullResync { .. }) {
            return self.state;
        }
        if has_unrepairable {
            self.state = SessionState::NeedsFullResync { reason: REASON_UNREPAIRABLE };
            return self.state;
        }
        if client_mask == 0 || sector_count == 0 || chunks_total == 0 {
            self.state = SessionState::NeedsFullResync { reason: REASON_INVALID_ARGS };
            return self.state;
        }
        let next_round = match self.state {
            SessionState::Idle | SessionState::Converged { .. } => 1,
            SessionState::Streaming { round, .. } => round,
            SessionState::Scheduled { .. } | SessionState::NeedsFullResync { .. } => {
                return self.state;
            }
        };
        if next_round > MAX_ROUNDS {
            self.state = SessionState::NeedsFullResync { reason: REASON_MAX_ROUNDS };
            return self.state;
        }
        self.required_client_mask = client_mask;
        self.last_sector_count = sector_count;
        self.last_chunks_total = chunks_total;
        self.state = SessionState::Streaming {
            round: next_round,
            detected_tick: tick,
            sector_count,
            chunks_total,
            chunks_acked_mask: 0,
        };
        self.state
    }

    /// Record a client's ACK of all diff chunks; schedules `current_tick + lead_steps` once complete.
    pub fn on_client_ack(&mut self, client_slot: u8, current_tick: u64, lead_steps: u64) -> SessionState {
        if client_slot >= 32 {
            return self.state;
        }
        if let SessionState::Streaming {
            round,
            detected_tick,
            sector_count,
            chunks_total,
            chunks_acked_mask,
        } = self.state
        {
            let bit = 1u32 << u32::from(client_slot);
            let new_mask = chunks_acked_mask | bit;
            if self.required_client_mask != 0
                && (new_mask & self.required_client_mask) == self.required_client_mask
            {
                self.state =
                    SessionState::Scheduled { round, apply_tick: current_tick.saturating_add(lead_steps) };
            } else {
                self.state = SessionState::Streaming {
                    round,
                    detected_tick,
                    sector_count,
                    chunks_total,
                    chunks_acked_mask: new_mask,
                };
            }
        }
        self.state
    }

    /// Advance the session at `tick`; returns `ApplyNow` on `apply_tick` and transitions post-apply.
    pub fn step_at(&mut self, tick: u64, post_apply_root_equal: bool) -> ApplyAction {
        match self.state {
            SessionState::Idle | SessionState::Converged { .. } => ApplyAction::None,
            SessionState::Streaming { .. } => {
                self.streamed_steps = self.streamed_steps.wrapping_add(1);
                ApplyAction::None
            }
            SessionState::Scheduled { round, apply_tick } => match tick.cmp(&apply_tick) {
                Ordering::Less => {
                    self.streamed_steps = self.streamed_steps.wrapping_add(1);
                    ApplyAction::None
                }
                Ordering::Equal => {
                    if post_apply_root_equal {
                        self.state = SessionState::Converged { rounds_used: round, applied_tick: tick };
                    } else if round < MAX_ROUNDS {
                        self.state = SessionState::Streaming {
                            round: round + 1,
                            detected_tick: tick,
                            sector_count: self.last_sector_count,
                            chunks_total: self.last_chunks_total,
                            chunks_acked_mask: 0,
                        };
                    } else {
                        self.state = SessionState::NeedsFullResync { reason: REASON_MAX_ROUNDS };
                    }
                    ApplyAction::ApplyNow
                }
                Ordering::Greater => {
                    self.state = SessionState::NeedsFullResync { reason: REASON_MISSED_APPLY_TICK };
                    ApplyAction::FallbackFullResync
                }
            },
            SessionState::NeedsFullResync { .. } => ApplyAction::FallbackFullResync,
        }
    }
}

impl Default for ResyncSession {
    /// Construct an `Idle` `ResyncSession`.
    fn default() -> Self {
        Self::new()
    }
}
