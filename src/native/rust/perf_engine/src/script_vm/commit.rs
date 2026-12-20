//! Canonical effect barrier commit: collects shard `EffectBuf`s, sorts in place by `(entity_rid, local_seq)`
//! via iterative heap sort (`no_std`, zero allocation), and commits effects in deterministic ID order.
use x4::lockstep;

use super::value::Val;
use super::vm::{EffectBuf, ScriptContext, ScriptEffect, ScriptEffectKind};

/// Sift root `start` down inside `slice[..end]` to restore the max-heap invariant on `sort_key()`.
fn sift_down(slice: &mut [ScriptEffect], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if slice[left].sort_key() > slice[largest].sort_key() {
            largest = left;
        }
        let right = left + 1;
        if right < end && slice[right].sort_key() > slice[largest].sort_key() {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Sort `effects` in place in ascending `(entity_rid, local_seq)` order using iterative heap sort.
pub fn sort_effects(effects: &mut [ScriptEffect]) {
    let len = effects.len();
    if len < 2 {
        return;
    }
    let mut start = len / 2;
    while start > 0 {
        start -= 1;
        sift_down(effects, start, len);
    }
    let mut end = len;
    while end > 1 {
        end -= 1;
        effects.swap(0, end);
        sift_down(effects, 0, end);
    }
}

/// Collect effects from every shard slice in any order and sort them canonically into `out`.
pub fn collect_and_sort<const CAP: usize>(shards: &[&[ScriptEffect]], out: &mut EffectBuf<CAP>) -> usize {
    out.clear();
    for shard in shards {
        for &effect in *shard {
            out.push(effect);
        }
    }
    sort_effects(out.as_mut_slice());
    out.len()
}

/// Recorded AI order committed at the step barrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommittedOrder {
    /// Entity receiving the order.
    pub entity_rid: u64,
    /// Order tag identifier.
    pub order_tag: u32,
    /// Target entity runtime ID (0 if untargeted).
    pub target_rid: u64,
}

impl CommittedOrder {
    /// Placeholder empty order for fixed-array initialization.
    pub const EMPTY: Self = Self { entity_rid: 0, order_tag: 0, target_rid: 0 };
}

/// Recorded inter-entity signal committed at the step barrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommittedSignal {
    /// Emitting entity runtime ID.
    pub sender_rid: u64,
    /// Recipient entity runtime ID.
    pub target_rid: u64,
    /// Signal identifier.
    pub signal_id: u32,
    /// Signal payload.
    pub payload: Val,
}

impl CommittedSignal {
    /// Placeholder empty signal for fixed-array initialization.
    pub const EMPTY: Self = Self { sender_rid: 0, target_rid: 0, signal_id: 0, payload: Val::Null };
}

/// Recorded fallback hand-back to X4's native VM at the serial tail of the pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeHandback {
    /// Entity runtime ID handed back.
    pub entity_rid: u64,
    /// Program index that fell back.
    pub program_id: u16,
    /// Bytecode PC of the `FallbackNative` instruction.
    pub pc: u16,
    /// Reason code.
    pub reason: u16,
}

impl NativeHandback {
    /// Placeholder empty hand-back for fixed-array initialization.
    pub const EMPTY: Self = Self { entity_rid: 0, program_id: 0, pc: 0, reason: 0 };
}

/// Counts of effects committed at one step barrier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommitSummary {
    /// Blackboard writes applied.
    pub blackboard_writes: u64,
    /// Orders committed.
    pub orders: u64,
    /// Signals delivered.
    pub signals: u64,
    /// Wake ticks scheduled.
    pub wakes: u64,
    /// Entities handed back to X4's native VM.
    pub fallbacks: u64,
}

/// Sink receiving canonically ordered effects at the step barrier.
pub trait EffectSink {
    /// Apply a blackboard write to `entity_rid`.
    fn write_blackboard(&mut self, entity_rid: u64, key: u32, value: Val);
    /// Apply an order to `entity_rid`.
    fn issue_order(&mut self, entity_rid: u64, order_tag: u32, target_rid: u64);
    /// Deliver a signal from `sender_rid` to `target_rid`.
    fn deliver_signal(&mut self, sender_rid: u64, target_rid: u64, signal_id: u32, payload: Val);
    /// Schedule `entity_rid` to wake on `wake_tick`.
    fn schedule_wake(&mut self, entity_rid: u64, wake_tick: u64);
    /// Queue `entity_rid` for X4's native script VM at the serial tail.
    fn hand_back_native(&mut self, entity_rid: u64, program_id: u16, pc: u16, reason: u16);
}

/// Dispatch sorted `effects` into `sink` in exact deterministic slice order.
pub fn commit_effects(effects: &[ScriptEffect], sink: &mut impl EffectSink) -> CommitSummary {
    let mut summary = CommitSummary::default();
    for &effect in effects {
        match effect.kind {
            ScriptEffectKind::WriteBlackboard { key, value } => {
                sink.write_blackboard(effect.entity_rid, key, value);
                summary.blackboard_writes += 1;
            }
            ScriptEffectKind::IssueOrder { order_tag, target_rid } => {
                sink.issue_order(effect.entity_rid, order_tag, target_rid);
                summary.orders += 1;
            }
            ScriptEffectKind::SignalEntity { target_rid, signal_id, payload } => {
                sink.deliver_signal(effect.entity_rid, target_rid, signal_id, payload);
                summary.signals += 1;
            }
            ScriptEffectKind::ScheduleWake { wake_tick } => {
                sink.schedule_wake(effect.entity_rid, wake_tick);
                summary.wakes += 1;
            }
            ScriptEffectKind::HandBackNative { program_id, pc, reason } => {
                sink.hand_back_native(effect.entity_rid, program_id, pc, reason);
                summary.fallbacks += 1;
            }
        }
    }
    summary
}

/// Fixed-capacity barrier commit log capturing orders, signals, and native hand-backs.
#[derive(Clone, Copy, Debug)]
pub struct CommittedLog<const MAX_ORDERS: usize, const MAX_SIGNALS: usize, const MAX_FALLBACKS: usize> {
    /// Committed orders in canonical barrier order.
    orders: [CommittedOrder; MAX_ORDERS],
    /// Number of committed orders.
    order_len: usize,
    /// Committed signals in canonical barrier order.
    signals: [CommittedSignal; MAX_SIGNALS],
    /// Number of committed signals.
    signal_len: usize,
    /// Entities handed back to X4's native VM.
    fallbacks: [NativeHandback; MAX_FALLBACKS],
    /// Number of native hand-backs.
    fallback_len: usize,
}

impl<const MAX_ORDERS: usize, const MAX_SIGNALS: usize, const MAX_FALLBACKS: usize>
    CommittedLog<MAX_ORDERS, MAX_SIGNALS, MAX_FALLBACKS>
{
    /// Create an empty barrier commit log.
    pub const fn new() -> Self {
        Self {
            orders: [CommittedOrder::EMPTY; MAX_ORDERS],
            order_len: 0,
            signals: [CommittedSignal::EMPTY; MAX_SIGNALS],
            signal_len: 0,
            fallbacks: [NativeHandback::EMPTY; MAX_FALLBACKS],
            fallback_len: 0,
        }
    }

    /// Clear all recorded orders, signals, and hand-backs.
    pub fn clear(&mut self) {
        self.order_len = 0;
        self.signal_len = 0;
        self.fallback_len = 0;
    }

    /// Slice of committed orders.
    pub fn orders(&self) -> &[CommittedOrder] {
        &self.orders[..self.order_len]
    }

    /// Slice of committed signals.
    pub fn signals(&self) -> &[CommittedSignal] {
        &self.signals[..self.signal_len]
    }

    /// Slice of native VM hand-backs.
    pub fn fallbacks(&self) -> &[NativeHandback] {
        &self.fallbacks[..self.fallback_len]
    }

    /// Record one committed order if capacity allows.
    pub fn push_order(&mut self, order: CommittedOrder) {
        if self.order_len < MAX_ORDERS {
            self.orders[self.order_len] = order;
            self.order_len += 1;
        }
    }

    /// Record one committed signal if capacity allows.
    pub fn push_signal(&mut self, signal: CommittedSignal) {
        if self.signal_len < MAX_SIGNALS {
            self.signals[self.signal_len] = signal;
            self.signal_len += 1;
        }
    }

    /// Record one native hand-back if capacity allows.
    pub fn push_fallback(&mut self, handback: NativeHandback) {
        if self.fallback_len < MAX_FALLBACKS {
            self.fallbacks[self.fallback_len] = handback;
            self.fallback_len += 1;
        }
    }

    /// Canonical 64-bit digest over all committed orders, signals, and hand-backs.
    pub fn digest(&self) -> u64 {
        let mut h = lockstep::mix(self.order_len as u64);
        for o in self.orders() {
            h = lockstep::mix(h ^ o.entity_rid);
            h = lockstep::mix(h ^ u64::from(o.order_tag));
            h = lockstep::mix(h ^ o.target_rid);
        }
        h = lockstep::mix(h ^ (self.signal_len as u64).rotate_left(19));
        for s in self.signals() {
            h = lockstep::mix(h ^ s.sender_rid);
            h = lockstep::mix(h ^ s.target_rid);
            h = lockstep::mix(h ^ u64::from(s.signal_id));
            h = lockstep::mix(h ^ s.payload.digest());
        }
        h = lockstep::mix(h ^ (self.fallback_len as u64).rotate_left(37));
        for f in self.fallbacks() {
            let packed = u64::from(f.program_id) | (u64::from(f.pc) << 16) | (u64::from(f.reason) << 32);
            h = lockstep::mix(h ^ f.entity_rid ^ packed);
        }
        h
    }
}

impl<const MAX_ORDERS: usize, const MAX_SIGNALS: usize, const MAX_FALLBACKS: usize> Default
    for CommittedLog<MAX_ORDERS, MAX_SIGNALS, MAX_FALLBACKS>
{
    /// Default empty commit log.
    fn default() -> Self {
        Self::new()
    }
}

/// Concrete sink applying sorted barrier effects to a slice of `ScriptContext`s and a `CommittedLog`.
struct ContextSink<'a, const MAX_ORDERS: usize, const MAX_SIGNALS: usize, const MAX_FALLBACKS: usize> {
    /// Script contexts updated at the barrier.
    contexts: &'a mut [ScriptContext],
    /// Output log of orders, signals, and native hand-backs.
    log: &'a mut CommittedLog<MAX_ORDERS, MAX_SIGNALS, MAX_FALLBACKS>,
}

impl<const MAX_ORDERS: usize, const MAX_SIGNALS: usize, const MAX_FALLBACKS: usize>
    ContextSink<'_, MAX_ORDERS, MAX_SIGNALS, MAX_FALLBACKS>
{
    /// Find a mutable context by runtime entity ID.
    fn find_ctx(&mut self, entity_rid: u64) -> Option<&mut ScriptContext> {
        self.contexts.iter_mut().find(|c| c.entity_rid == entity_rid)
    }
}

impl<const MAX_ORDERS: usize, const MAX_SIGNALS: usize, const MAX_FALLBACKS: usize> EffectSink
    for ContextSink<'_, MAX_ORDERS, MAX_SIGNALS, MAX_FALLBACKS>
{
    /// Commit blackboard write onto the entity's blackboard.
    fn write_blackboard(&mut self, entity_rid: u64, key: u32, value: Val) {
        if let Some(ctx) = self.find_ctx(entity_rid) {
            ctx.blackboard.set(key, value);
        }
    }

    /// Commit order onto the entity and append to the barrier log.
    fn issue_order(&mut self, entity_rid: u64, order_tag: u32, target_rid: u64) {
        if let Some(ctx) = self.find_ctx(entity_rid) {
            ctx.last_order = (order_tag, target_rid);
        }
        self.log.push_order(CommittedOrder { entity_rid, order_tag, target_rid });
    }

    /// Deliver signal into the barrier log.
    fn deliver_signal(&mut self, sender_rid: u64, target_rid: u64, signal_id: u32, payload: Val) {
        self.log.push_signal(CommittedSignal { sender_rid, target_rid, signal_id, payload });
    }

    /// Update the entity's scheduled wake tick.
    fn schedule_wake(&mut self, entity_rid: u64, wake_tick: u64) {
        if let Some(ctx) = self.find_ctx(entity_rid) {
            ctx.wake_tick = wake_tick;
        }
    }

    /// Mark the entity as handed back and append to the native fallback queue.
    fn hand_back_native(&mut self, entity_rid: u64, program_id: u16, pc: u16, reason: u16) {
        if let Some(ctx) = self.find_ctx(entity_rid) {
            ctx.native_fallback = true;
        }
        self.log.push_fallback(NativeHandback { entity_rid, program_id, pc, reason });
    }
}

/// Apply canonically sorted `effects` to `contexts` and record orders/signals/fallbacks into `log`.
pub fn apply_to_contexts<const MAX_ORDERS: usize, const MAX_SIGNALS: usize, const MAX_FALLBACKS: usize>(
    contexts: &mut [ScriptContext],
    effects: &[ScriptEffect],
    log: &mut CommittedLog<MAX_ORDERS, MAX_SIGNALS, MAX_FALLBACKS>,
) -> CommitSummary {
    let mut sink = ContextSink { contexts, log };
    commit_effects(effects, &mut sink)
}

/// Canonical 64-bit digest over a slice of script contexts.
pub fn contexts_digest(contexts: &[ScriptContext]) -> u64 {
    let mut h = lockstep::mix(contexts.len() as u64);
    for ctx in contexts {
        h = lockstep::mix(h ^ ctx.digest());
    }
    h
}
