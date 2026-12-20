//! Fixed-shard deterministic script VM worker executor (`run_script_shard`).
//! Reads a frozen world snapshot and emits ordered side effects into a shard-local `EffectBuf`.
use core::ops::Range;

use x4::{lockstep, math};

use super::bytecode::{Op, ProgramRef};
use super::value::{Blackboard, RegFile, Val};

/// Deterministic per-entity instruction budget per tick to guard against infinite loops.
pub const MAX_STEPS_PER_TICK: u32 = 256;

/// Frozen per-entity snapshot visible to script workers during a tick (`Bank[N-1]`).
#[derive(Clone, Copy, Debug)]
pub struct EntitySnapshot {
    /// Runtime entity identifier.
    pub rid: u64,
    /// Sector identifier containing the entity.
    pub sector_id: u32,
    /// Local sector position `(x, y, z)` in meters.
    pub pos: [f64; 3],
    /// Current hull hit points.
    pub hull: f64,
    /// Current shield hit points.
    pub shield: f64,
}

/// Read-only world snapshot queried by script workers (never mutated during shard execution).
pub trait ScriptReadView {
    /// Look up one entity's frozen snapshot by runtime ID.
    fn entity_snapshot(&self, rid: u64) -> Option<EntitySnapshot>;

    /// Euclidean distance between two entities in the same sector (`None` if missing or cross-sector).
    fn distance(&self, a_rid: u64, b_rid: u64) -> Option<f64> {
        let a = self.entity_snapshot(a_rid)?;
        let b = self.entity_snapshot(b_rid)?;
        if a.sector_id != b.sector_id {
            return None;
        }
        let dx = a.pos[0] - b.pos[0];
        let dy = a.pos[1] - b.pos[1];
        let dz = a.pos[2] - b.pos[2];
        Some(math::sqrt(dx * dx + dy * dy + dz * dz))
    }

    /// Find the nearest other entity in the requester's sector within `max_range` meters (tie-break by ascending `rid`).
    fn find_nearest_ship(&self, requester_rid: u64, max_range: f64, mask: u32) -> Option<u64> {
        let _ = (requester_rid, max_range, mask);
        None
    }

    /// Find the best matching trade offer RID for `(ware_id, is_buy, min_amount)` in the frozen snapshot.
    fn find_best_trade_offer(&self, ware_id: u16, is_buy: u8, min_amount: u32) -> Option<u64> {
        let _ = (ware_id, is_buy, min_amount);
        None
    }
}

/// Simple slice-backed `ScriptReadView` over a frozen snapshot table.
pub struct SliceReadView<'a> {
    /// Frozen entity snapshots.
    entities: &'a [EntitySnapshot],
}

impl<'a> SliceReadView<'a> {
    /// Wrap a slice of frozen snapshots.
    pub const fn new(entities: &'a [EntitySnapshot]) -> Self {
        Self { entities }
    }
}

impl ScriptReadView for SliceReadView<'_> {
    /// Linear lookup by `rid` over the frozen snapshot slice.
    fn entity_snapshot(&self, rid: u64) -> Option<EntitySnapshot> {
        self.entities.iter().copied().find(|e| e.rid == rid)
    }

    /// Scan frozen snapshots in the requester's sector for the nearest other entity within `max_range`.
    fn find_nearest_ship(&self, requester_rid: u64, max_range: f64, _mask: u32) -> Option<u64> {
        if !max_range.is_finite() || max_range < 0.0 {
            return None;
        }
        let origin = self.entity_snapshot(requester_rid)?;
        let max_sq = max_range * max_range;
        let mut best_rid: Option<u64> = None;
        let mut best_sq = f64::INFINITY;
        for e in self.entities {
            if e.rid == requester_rid || e.sector_id != origin.sector_id {
                continue;
            }
            let dx = e.pos[0] - origin.pos[0];
            let dy = e.pos[1] - origin.pos[1];
            let dz = e.pos[2] - origin.pos[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= max_sq {
                let better = match best_rid {
                    None => true,
                    Some(cur_rid) => d2 < best_sq || (d2 == best_sq && e.rid < cur_rid),
                };
                if better {
                    best_sq = d2;
                    best_rid = Some(e.rid);
                }
            }
        }
        best_rid
    }
}

/// Per-entity script VM state owned exclusively by one shard during execution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptContext {
    /// Runtime ID of the entity running this script.
    pub entity_rid: u64,
    /// Index of the lowered program in the pass's program table.
    pub program_id: u16,
    /// Next instruction program counter.
    pub pc: u16,
    /// Earliest simulation tick on which this script may resume.
    pub wake_tick: u64,
    /// True once handed back to X4's native VM.
    pub native_fallback: bool,
    /// Last committed order `(order_tag, target_rid)` for verification/inspection.
    pub last_order: (u32, u64),
    /// Per-entity register file.
    pub regs: RegFile,
    /// Per-entity blackboard (frozen during shard execution; updated at barrier commit).
    pub blackboard: Blackboard,
}

impl ScriptContext {
    /// Create a fresh script context at `pc = 0` ready on tick 0.
    pub const fn new(entity_rid: u64, program_id: u16) -> Self {
        Self {
            entity_rid,
            program_id,
            pc: 0,
            wake_tick: 0,
            native_fallback: false,
            last_order: (0, 0),
            regs: RegFile::new(),
            blackboard: Blackboard::new(),
        }
    }

    /// Canonical 64-bit digest of this context's observable state.
    pub fn digest(&self) -> u64 {
        let mut h = lockstep::mix(self.entity_rid);
        h = lockstep::mix(h ^ (u64::from(self.program_id) << 16 | u64::from(self.pc)));
        h = lockstep::mix(h ^ self.wake_tick);
        h = lockstep::mix(h ^ u64::from(self.native_fallback));
        h = lockstep::mix(h ^ u64::from(self.last_order.0));
        h = lockstep::mix(h ^ self.last_order.1);
        lockstep::mix(h ^ self.blackboard.digest())
    }
}

/// Side effect kind emitted by a worker shard and applied at the ordered barrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptEffectKind {
    /// Update the emitting entity's blackboard key.
    WriteBlackboard {
        /// Blackboard key ID.
        key: u32,
        /// New value.
        value: Val,
    },
    /// Issue an AI order for the emitting entity.
    IssueOrder {
        /// Order tag identifier.
        order_tag: u32,
        /// Target runtime ID (0 when untargeted).
        target_rid: u64,
    },
    /// Deliver an asynchronous script signal to `target_rid`.
    SignalEntity {
        /// Recipient runtime ID.
        target_rid: u64,
        /// Signal identifier.
        signal_id: u32,
        /// Signal payload value.
        payload: Val,
    },
    /// Schedule the emitting entity to resume on `wake_tick`.
    ScheduleWake {
        /// Tick at which execution resumes.
        wake_tick: u64,
    },
    /// Hand the emitting entity back to X4's native VM at the serial tail of the pass.
    HandBackNative {
        /// Program index that triggered fallback.
        program_id: u16,
        /// Program counter where fallback occurred.
        pc: u16,
        /// Reason code.
        reason: u16,
    },
}

/// Tagged side effect ordered canonically by `(entity_rid, local_seq)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptEffect {
    /// Emitting entity runtime ID.
    pub entity_rid: u64,
    /// Monotonic sequence number within this entity's tick execution.
    pub local_seq: u32,
    /// Effect payload.
    pub kind: ScriptEffectKind,
}

impl ScriptEffect {
    /// Placeholder empty effect for fixed-array initialization.
    pub const EMPTY: Self =
        Self { entity_rid: 0, local_seq: 0, kind: ScriptEffectKind::ScheduleWake { wake_tick: 0 } };

    /// Ordering key `(entity_rid, local_seq)` used by canonical commit sorting.
    pub const fn sort_key(&self) -> (u64, u32) {
        (self.entity_rid, self.local_seq)
    }

    /// Canonical 64-bit digest of this effect.
    pub const fn digest(&self) -> u64 {
        let h = lockstep::mix(self.entity_rid ^ ((self.local_seq as u64) << 32));
        match self.kind {
            ScriptEffectKind::WriteBlackboard { key, value } => {
                lockstep::mix(lockstep::mix(h ^ 1) ^ (key as u64) ^ value.digest())
            }
            ScriptEffectKind::IssueOrder { order_tag, target_rid } => {
                lockstep::mix(lockstep::mix(h ^ 2) ^ (order_tag as u64) ^ target_rid)
            }
            ScriptEffectKind::SignalEntity { target_rid, signal_id, payload } => {
                let a = lockstep::mix(h ^ 3 ^ target_rid);
                lockstep::mix(a ^ (signal_id as u64) ^ payload.digest())
            }
            ScriptEffectKind::ScheduleWake { wake_tick } => lockstep::mix(lockstep::mix(h ^ 4) ^ wake_tick),
            ScriptEffectKind::HandBackNative { program_id, pc, reason } => {
                let packed = (program_id as u64) | ((pc as u64) << 16) | ((reason as u64) << 32);
                lockstep::mix(lockstep::mix(h ^ 5) ^ packed)
            }
        }
    }
}

/// Shard-local fixed-capacity command buffer (`no_std`, zero allocation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectBuf<const CAP: usize> {
    /// Inline effect storage.
    items: [ScriptEffect; CAP],
    /// Number of buffered effects.
    len: usize,
    /// Count of effects dropped due to buffer saturation.
    dropped: u32,
}

impl<const CAP: usize> EffectBuf<CAP> {
    /// Create an empty effect buffer.
    pub const fn new() -> Self {
        Self { items: [ScriptEffect::EMPTY; CAP], len: 0, dropped: 0 }
    }

    /// Reset length and drop counter for a new pass.
    pub fn clear(&mut self) {
        self.len = 0;
        self.dropped = 0;
    }

    /// Append one effect; increments `dropped` and returns false when full.
    pub fn push(&mut self, effect: ScriptEffect) -> bool {
        if self.len >= CAP {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        self.items[self.len] = effect;
        self.len += 1;
        true
    }

    /// Number of buffered effects.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// True when no effects are buffered.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Number of effects dropped due to capacity overflow.
    pub const fn dropped(&self) -> u32 {
        self.dropped
    }

    /// Immutable slice of buffered effects.
    pub fn as_slice(&self) -> &[ScriptEffect] {
        &self.items[..self.len]
    }

    /// Mutable slice of buffered effects (used by in-place canonical sorting).
    pub fn as_mut_slice(&mut self) -> &mut [ScriptEffect] {
        &mut self.items[..self.len]
    }
}

impl<const CAP: usize> Default for EffectBuf<CAP> {
    /// Default empty effect buffer.
    fn default() -> Self {
        Self::new()
    }
}

/// Execution telemetry returned by one `run_script_shard` invocation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShardStats {
    /// Entities stepped in this shard.
    pub entities_run: u64,
    /// Total bytecode instructions executed.
    pub instructions: u64,
    /// Total side effects emitted.
    pub effects: u64,
    /// Entities handed back to X4's native VM.
    pub fallbacks: u64,
    /// Entities stopped early by `MAX_STEPS_PER_TICK`.
    pub budget_yields: u64,
}

/// Per-entity deterministic RNG draw keyed solely on `(tick, entity_rid, pc, salt)`.
pub const fn script_rng(tick: u64, entity_rid: u64, pc: u16, salt: u32) -> u64 {
    let a = lockstep::mix(tick ^ 0x7363_7269_7074_564d);
    let b = lockstep::mix(a ^ entity_rid);
    lockstep::mix(b ^ (((pc as u64) << 32) | (salt as u64)))
}

/// Emit one effect for `ctx` with monotonically increasing `local_seq`.
fn emit<const CAP: usize>(
    out: &mut EffectBuf<CAP>,
    entity_rid: u64,
    local_seq: &mut u32,
    stats: &mut ShardStats,
    kind: ScriptEffectKind,
) {
    let seq = *local_seq;
    *local_seq = local_seq.wrapping_add(1);
    if out.push(ScriptEffect { entity_rid, local_seq: seq, kind }) {
        stats.effects += 1;
    }
}

/// Execute one entity's script context for up to `MAX_STEPS_PER_TICK` instructions.
pub(crate) fn step_entity<const CAP: usize>(
    tick: u64,
    ctx: &mut ScriptContext,
    programs: &[ProgramRef<'_>],
    view: &impl ScriptReadView,
    out: &mut EffectBuf<CAP>,
    stats: &mut ShardStats,
) {
    if ctx.native_fallback || tick < ctx.wake_tick {
        return;
    }
    let Some(&prog) = programs.get(ctx.program_id as usize) else {
        ctx.native_fallback = true;
        let mut seq = 0;
        emit(
            out,
            ctx.entity_rid,
            &mut seq,
            stats,
            ScriptEffectKind::HandBackNative { program_id: ctx.program_id, pc: ctx.pc, reason: u16::MAX },
        );
        stats.fallbacks += 1;
        return;
    };
    stats.entities_run += 1;
    let mut local_seq = 0u32;
    let mut steps = 0u32;
    while (ctx.pc as usize) < prog.ops.len() {
        if steps >= MAX_STEPS_PER_TICK {
            stats.budget_yields += 1;
            break;
        }
        let pc = ctx.pc;
        let op = prog.ops[pc as usize];
        ctx.pc = pc.saturating_add(1);
        steps += 1;
        stats.instructions += 1;
        match op {
            Op::LoadConst { dst, imm } => ctx.regs.set(dst, prog.const_at(imm)),
            Op::LoadBlackboard { dst, key } => ctx.regs.set(dst, ctx.blackboard.get(key)),
            Op::StoreBlackboard { key, src } => {
                let value = ctx.regs.get(src);
                emit(
                    out,
                    ctx.entity_rid,
                    &mut local_seq,
                    stats,
                    ScriptEffectKind::WriteBlackboard { key, value },
                );
            }
            Op::Add { dst, lhs, rhs } => ctx.regs.set(dst, ctx.regs.get(lhs).eval_add(ctx.regs.get(rhs))),
            Op::Sub { dst, lhs, rhs } => ctx.regs.set(dst, ctx.regs.get(lhs).eval_sub(ctx.regs.get(rhs))),
            Op::Mul { dst, lhs, rhs } => ctx.regs.set(dst, ctx.regs.get(lhs).eval_mul(ctx.regs.get(rhs))),
            Op::CmpLt { dst, lhs, rhs } => ctx.regs.set(dst, ctx.regs.get(lhs).cmp_lt(ctx.regs.get(rhs))),
            Op::CmpEq { dst, lhs, rhs } => ctx.regs.set(dst, ctx.regs.get(lhs).cmp_eq(ctx.regs.get(rhs))),
            Op::Jump { target } => ctx.pc = target,
            Op::JumpIfFalse { cond, target } => {
                if !ctx.regs.get(cond).is_truthy() {
                    ctx.pc = target;
                }
            }
            Op::QueryDistance { dst, other_reg } => {
                let value = ctx
                    .regs
                    .get(other_reg)
                    .as_entity()
                    .and_then(|other| view.distance(ctx.entity_rid, other))
                    .map_or(Val::Null, Val::Float);
                ctx.regs.set(dst, value);
            }
            Op::FindShip { dst, range_reg, mask } => {
                let max_range = ctx.regs.get(range_reg).as_f64().unwrap_or(0.0);
                let value =
                    view.find_nearest_ship(ctx.entity_rid, max_range, mask).map_or(Val::Null, Val::EntityRid);
                ctx.regs.set(dst, value);
            }
            Op::FindTradeOffer { dst, ware_id, is_buy, min_amount_reg } => {
                let min_amount = ctx.regs.get(min_amount_reg).as_i64().unwrap_or(1).max(0) as u32;
                let value =
                    view.find_best_trade_offer(ware_id, is_buy, min_amount).map_or(Val::Null, Val::EntityRid);
                ctx.regs.set(dst, value);
            }
            Op::SetOrder { order_reg, target_reg } => {
                if let Some(order_tag) = ctx.regs.get(order_reg).as_order() {
                    let target_rid = ctx.regs.get(target_reg).as_entity().unwrap_or(0);
                    emit(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::IssueOrder { order_tag, target_rid },
                    );
                }
            }
            Op::SignalObject { target_reg, signal_id, payload_reg } => {
                if let Some(target_rid) = ctx.regs.get(target_reg).as_entity() {
                    let payload = ctx.regs.get(payload_reg);
                    emit(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::SignalEntity { target_rid, signal_id, payload },
                    );
                }
            }
            Op::WaitTicks { ticks_reg } => {
                let delay = ctx.regs.get(ticks_reg).as_i64().unwrap_or(1).max(1) as u64;
                let wake_tick = tick.saturating_add(delay);
                emit(
                    out,
                    ctx.entity_rid,
                    &mut local_seq,
                    stats,
                    ScriptEffectKind::ScheduleWake { wake_tick },
                );
                break;
            }
            Op::DrawRng { dst, salt } => {
                let draw = (script_rng(tick, ctx.entity_rid, pc, salt) & i64::MAX as u64) as i64;
                ctx.regs.set(dst, Val::Int(draw));
            }
            Op::FallbackNative { reason } => {
                ctx.native_fallback = true;
                ctx.pc = pc;
                emit(
                    out,
                    ctx.entity_rid,
                    &mut local_seq,
                    stats,
                    ScriptEffectKind::HandBackNative { program_id: ctx.program_id, pc, reason },
                );
                stats.fallbacks += 1;
                break;
            }
            Op::Yield => break,
        }
    }
}

/// Execute entity script contexts in `range`, writing deferred side effects to `out`.
pub fn run_script_shard<const CAP: usize>(
    tick: u64,
    contexts: &mut [ScriptContext],
    range: Range<usize>,
    programs: &[ProgramRef<'_>],
    view: &impl ScriptReadView,
    out: &mut EffectBuf<CAP>,
) -> ShardStats {
    let start = range.start.min(contexts.len());
    let end = range.end.min(contexts.len());
    let mut stats = ShardStats::default();
    if start >= end {
        return stats;
    }
    for ctx in &mut contexts[start..end] {
        step_entity(tick, ctx, programs, view, out, &mut stats);
    }
    stats
}
