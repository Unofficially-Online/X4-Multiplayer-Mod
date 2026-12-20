//! Live `ai_run` step intercept bridging X4's `ExecState::Run` loop to AOT-lowered hot scripts.
//! Supports `X4MP_SCRIPT_VM=1` (verify against native outcome) and `=2` (active zero-dispatch execution).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row};

use super::aot_hot;
use super::bytecode::Op;
use super::value::{Blackboard, RegFile, Val};
use super::vm::{
    EffectBuf, EntitySnapshot, ScriptContext, ScriptEffectKind, ScriptReadView, ShardStats, SliceReadView,
    step_entity,
};

/// Fixed simulation tick rate (60 Hz) used to convert VM wait ticks to milliseconds.
pub const TICKS_PER_SECOND: u64 = 60;
/// Maximum deferred side effects captured per single `ai_run` step intercept.
pub const BRIDGE_EFFECT_CAP: usize = 32;

/// Outcome of intercepting one `ai_run` script execution step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VmOutcome {
    /// Script reached end of program or executed `<return/>` cleanly.
    Completed,
    /// Script yielded or hit `<wait>`: `(next_pc, wait_ms)`.
    Yielded(u16, u32),
    /// Uncompiled script, switch off, verify pass-through, or `FallbackNative` hit.
    FallbackNative,
}

/// Caller register, blackboard, and entity environment passed across the `ai_run` bridge.
#[derive(Clone, Copy, Debug)]
pub struct BridgeEnv {
    /// Runtime entity identifier running the script.
    pub entity_rid: u64,
    /// Current lockstep simulation tick.
    pub tick: u64,
    /// Per-entity register file mirrored across steps.
    pub regs: RegFile,
    /// Per-entity blackboard updated when active mode commits effects.
    pub blackboard: Blackboard,
    /// Most recent committed order `(order_tag, target_rid)`.
    pub last_order: (u32, u64),
    /// Deferred effects emitted by the most recent active step.
    pub last_effects: EffectBuf<BRIDGE_EFFECT_CAP>,
    /// Execution telemetry from the most recent active step.
    pub last_stats: ShardStats,
}

impl BridgeEnv {
    /// Construct a fresh bridge environment for `entity_rid` at `tick`.
    pub const fn new(entity_rid: u64, tick: u64) -> Self {
        Self {
            entity_rid,
            tick,
            regs: RegFile::new(),
            blackboard: Blackboard::new(),
            last_order: (0, 0),
            last_effects: EffectBuf::new(),
            last_stats: ShardStats {
                entities_run: 0,
                instructions: 0,
                effects: 0,
                fallbacks: 0,
                budget_yields: 0,
            },
        }
    }

    /// Construct a `ScriptContext` initialized from this environment at bytecode `pc`.
    fn to_context(self, pc: u16) -> ScriptContext {
        ScriptContext {
            entity_rid: self.entity_rid,
            program_id: 0,
            pc,
            wake_tick: 0,
            native_fallback: false,
            last_order: self.last_order,
            regs: self.regs,
            blackboard: self.blackboard,
        }
    }
}

/// Empty `ScriptReadView` used when no frozen world snapshot is supplied to `try_step_script`.
pub struct EmptyReadView;

impl ScriptReadView for EmptyReadView {
    /// Always returns `None` for entities when no world snapshot is attached.
    fn entity_snapshot(&self, _rid: u64) -> Option<EntitySnapshot> {
        None
    }
}

/// Snapshot of `live_bridge` verify and active execution counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BridgeSnapshot {
    /// Verify-mode (`=1`) step comparisons checked (`svm_v_checked`).
    pub v_checked: u64,
    /// Verify-mode (`=1`) step outcome diffs against native X4 (`svm_v_diffs`).
    pub v_diffs: u64,
    /// Active-mode (`=2`) steps attempted on compiled hot scripts.
    pub active_steps: u64,
    /// Active-mode (`=2`) steps returning `VmOutcome::Completed`.
    pub active_completed: u64,
    /// Active-mode (`=2`) steps returning `VmOutcome::Yielded`.
    pub active_yielded: u64,
    /// Active-mode (`=2`) steps falling back to native X4.
    pub active_fallbacks: u64,
    /// Steps passed directly to native X4 (mode `0` or uncompiled script).
    pub pass_throughs: u64,
}

/// Atomic telemetry counters for one `LiveBridge` instance.
pub struct BridgeStats {
    /// Verify-mode step comparisons run (`svm_v_checked`).
    v_checked: AtomicU64,
    /// Verify-mode mismatches against native X4 (`svm_v_diffs`).
    v_diffs: AtomicU64,
    /// Active-mode steps executed (`svm_active_steps`).
    active_steps: AtomicU64,
    /// Active-mode completions (`svm_active_completed`).
    active_completed: AtomicU64,
    /// Active-mode yields/waits (`svm_active_yielded`).
    active_yielded: AtomicU64,
    /// Active-mode fallbacks (`svm_active_fallbacks`).
    active_fallbacks: AtomicU64,
    /// Pass-through steps (mode off or unknown hash).
    pass_throughs: AtomicU64,
}

impl BridgeStats {
    /// Create zeroed bridge counters at compile time.
    pub const fn new() -> Self {
        Self {
            v_checked: AtomicU64::new(0),
            v_diffs: AtomicU64::new(0),
            active_steps: AtomicU64::new(0),
            active_completed: AtomicU64::new(0),
            active_yielded: AtomicU64::new(0),
            active_fallbacks: AtomicU64::new(0),
            pass_throughs: AtomicU64::new(0),
        }
    }

    /// Capture an atomic snapshot of all bridge counters.
    pub fn snapshot(&self) -> BridgeSnapshot {
        BridgeSnapshot {
            v_checked: self.v_checked.load(Relaxed),
            v_diffs: self.v_diffs.load(Relaxed),
            active_steps: self.active_steps.load(Relaxed),
            active_completed: self.active_completed.load(Relaxed),
            active_yielded: self.active_yielded.load(Relaxed),
            active_fallbacks: self.active_fallbacks.load(Relaxed),
            pass_throughs: self.pass_throughs.load(Relaxed),
        }
    }

    /// Record one verify-mode comparison, incrementing `v_checked` and `v_diffs` on mismatch.
    fn record_verify(&self, matched: bool) {
        self.v_checked.fetch_add(1, Relaxed);
        if !matched {
            self.v_diffs.fetch_add(1, Relaxed);
        }
    }
}

impl Default for BridgeStats {
    /// Default zeroed bridge counters.
    fn default() -> Self {
        Self::new()
    }
}

/// Convert a lockstep tick delay at 60 Hz into milliseconds (rounded to nearest ms, min 1 when `ticks > 0`).
pub const fn ticks_to_wait_ms(ticks: u64) -> u32 {
    if ticks == 0 {
        return 0;
    }
    let ms = (ticks.saturating_mul(1000).saturating_add(TICKS_PER_SECOND / 2)) / TICKS_PER_SECOND;
    if ms == 0 {
        1
    } else if ms > u32::MAX as u64 {
        u32::MAX
    } else {
        ms as u32
    }
}

/// Classify a completed AOT step into `VmOutcome` from `ctx`, `ops`, `effects`, and `stats`.
fn classify_outcome(
    tick: u64,
    ctx: &ScriptContext,
    ops: &[Op],
    effects: &EffectBuf<BRIDGE_EFFECT_CAP>,
    stats: &ShardStats,
) -> VmOutcome {
    if ctx.native_fallback {
        return VmOutcome::FallbackNative;
    }
    for eff in effects.as_slice() {
        if let ScriptEffectKind::ScheduleWake { wake_tick } = eff.kind {
            let delay = wake_tick.saturating_sub(tick);
            return VmOutcome::Yielded(ctx.pc, ticks_to_wait_ms(delay));
        }
    }
    if stats.budget_yields != 0 {
        return VmOutcome::Yielded(ctx.pc, 0);
    }
    if (ctx.pc as usize) >= ops.len() {
        return VmOutcome::Completed;
    }
    if ctx.pc > 0 && matches!(ops.get((ctx.pc - 1) as usize), Some(Op::Yield)) {
        return VmOutcome::Completed;
    }
    VmOutcome::Yielded(ctx.pc, 0)
}

/// Apply effects from an active AOT step directly back onto `env_regs`.
fn commit_to_env(ctx: &ScriptContext, effects: &EffectBuf<BRIDGE_EFFECT_CAP>, env_regs: &mut BridgeEnv) {
    env_regs.regs = ctx.regs;
    for eff in effects.as_slice() {
        match eff.kind {
            ScriptEffectKind::WriteBlackboard { key, value } => {
                let _ = env_regs.blackboard.set(key, value);
            }
            ScriptEffectKind::IssueOrder { order_tag, target_rid } => {
                env_regs.last_order = (order_tag, target_rid);
            }
            ScriptEffectKind::SignalEntity { .. }
            | ScriptEffectKind::ScheduleWake { .. }
            | ScriptEffectKind::HandBackNative { .. } => {}
        }
    }
}

/// Stateful `ai_run` step bridge holding verify/active telemetry counters.
pub struct LiveBridge {
    /// Atomic verify and active step counters.
    pub stats: BridgeStats,
}

impl LiveBridge {
    /// Construct a new `LiveBridge` at compile time.
    pub const fn new() -> Self {
        Self { stats: BridgeStats::new() }
    }

    /// Execute one hot AOT kernel on a shadow `ScriptContext` and return its classified `VmOutcome`.
    fn run_kernel(
        script_hash: u32,
        pc: u16,
        env_regs: &BridgeEnv,
        view: &impl ScriptReadView,
    ) -> Option<(VmOutcome, ScriptContext, EffectBuf<BRIDGE_EFFECT_CAP>, ShardStats)> {
        let entry = aot_hot::lookup_hot_script(script_hash)?;
        let mut ctx = env_regs.to_context(pc);
        let mut effects = EffectBuf::<BRIDGE_EFFECT_CAP>::new();
        let mut stats = ShardStats::default();
        if !aot_hot::step_hot_aot(script_hash, env_regs.tick, &mut ctx, view, &mut effects, &mut stats) {
            return None;
        }
        let outcome = classify_outcome(env_regs.tick, &ctx, entry.program.ops, &effects, &stats);
        Some((outcome, ctx, effects, stats))
    }

    /// Step or verify a script under explicit `mode` (`0` off, `1` verify, `2` active).
    pub fn try_step_script_with_mode(
        &self,
        mode: u32,
        script_hash: u32,
        pc: u16,
        env_regs: &mut BridgeEnv,
        view: &impl ScriptReadView,
        native_outcome: Option<VmOutcome>,
    ) -> VmOutcome {
        if mode == 0 {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return VmOutcome::FallbackNative;
        }
        if mode == 2 && self.stats.v_diffs.load(Relaxed) != 0 {
            self.stats.active_fallbacks.fetch_add(1, Relaxed);
            return VmOutcome::FallbackNative;
        }
        let Some((outcome, ctx, effects, stats)) = Self::run_kernel(script_hash, pc, env_regs, view) else {
            self.stats.pass_throughs.fetch_add(1, Relaxed);
            return VmOutcome::FallbackNative;
        };

        match mode {
            1 => {
                if let Some(expected) = native_outcome {
                    self.stats.record_verify(outcome == expected);
                } else {
                    self.stats.v_checked.fetch_add(1, Relaxed);
                }
                // Verify mode never alters native execution; X4 runs authoritatively.
                VmOutcome::FallbackNative
            }
            2 => {
                self.stats.active_steps.fetch_add(1, Relaxed);
                env_regs.last_effects = effects;
                env_regs.last_stats = stats;
                match outcome {
                    VmOutcome::Completed => {
                        commit_to_env(&ctx, &effects, env_regs);
                        self.stats.active_completed.fetch_add(1, Relaxed);
                    }
                    VmOutcome::Yielded(_, _) => {
                        commit_to_env(&ctx, &effects, env_regs);
                        self.stats.active_yielded.fetch_add(1, Relaxed);
                    }
                    VmOutcome::FallbackNative => {
                        self.stats.active_fallbacks.fetch_add(1, Relaxed);
                    }
                }
                outcome
            }
            _ => {
                self.stats.pass_throughs.fetch_add(1, Relaxed);
                VmOutcome::FallbackNative
            }
        }
    }

    /// Compare AOT outcome against X4's observed `native_outcome` in verify mode; returns `true` on match.
    pub fn verify_native_outcome(
        &self,
        script_hash: u32,
        pc: u16,
        env_regs: &BridgeEnv,
        view: &impl ScriptReadView,
        native_outcome: VmOutcome,
    ) -> bool {
        let Some((outcome, _, _, _)) = Self::run_kernel(script_hash, pc, env_regs, view) else {
            return true;
        };
        let matched = outcome == native_outcome;
        self.stats.record_verify(matched);
        matched
    }
}

impl Default for LiveBridge {
    /// Default zeroed `LiveBridge`.
    fn default() -> Self {
        Self::new()
    }
}

/// Process-wide `ai_run` step bridge bound to `X4MP_SCRIPT_VM`.
static GLOBAL_BRIDGE: LiveBridge = LiveBridge::new();

/// Intercept an `ai_run` step using the active `X4MP_SCRIPT_VM` mode and an empty read view.
pub fn try_step_script(script_hash: u32, pc: u16, env_regs: &mut BridgeEnv) -> VmOutcome {
    try_step_script_with_view(script_hash, pc, env_regs, &EmptyReadView)
}

/// Intercept an `ai_run` step using `X4MP_SCRIPT_VM` and a frozen `ScriptReadView`.
pub fn try_step_script_with_view(
    script_hash: u32,
    pc: u16,
    env_regs: &mut BridgeEnv,
    view: &impl ScriptReadView,
) -> VmOutcome {
    let m = super::mode();
    let outcome = GLOBAL_BRIDGE.try_step_script_with_mode(m, script_hash, pc, env_regs, view, None);
    if m == 2 && outcome != VmOutcome::FallbackNative {
        super::record_run(&env_regs.last_stats);
    }
    outcome
}

/// Verify an observed native `ai_run` outcome against the AOT kernel, recording diffs globally.
pub fn verify_native_outcome(
    script_hash: u32,
    pc: u16,
    env_regs: &BridgeEnv,
    view: &impl ScriptReadView,
    native_outcome: VmOutcome,
) -> bool {
    let matched = GLOBAL_BRIDGE.verify_native_outcome(script_hash, pc, env_regs, view, native_outcome);
    if !matched {
        super::record_mismatch();
    }
    matched
}

/// Snapshot process-wide live bridge counters.
pub fn snapshot() -> BridgeSnapshot {
    GLOBAL_BRIDGE.stats.snapshot()
}

/// Sentinel tick indicating no live ScriptVM step has executed yet.
const NO_TICK: u64 = u64::MAX;
/// Number of hot AOT AI script kernels stepped per tick (`aot_hot::HOT_SCRIPTS.len()`).
const LIVE_HOT_COUNT: usize = 4;

/// 16-byte aligned static `.bss` runtime state for live step-boundary ScriptVM execution.
#[repr(C, align(16))]
struct LiveStepState {
    /// Most recent simulation tick stepped (`NO_TICK` before first step or after restore).
    last_tick: Cell<u64>,
    /// Persistent per-kernel bridge environments kept in `.bss` (zero stack copies).
    envs: Cell<[BridgeEnv; LIVE_HOT_COUNT]>,
    /// Per-kernel program counters carried across steps.
    pcs: Cell<[u16; LIVE_HOT_COUNT]>,
    /// Frozen deterministic entity snapshots visible to hot script queries.
    entities: Cell<[EntitySnapshot; LIVE_HOT_COUNT]>,
}

impl LiveStepState {
    /// Const-initialize zeroed live-step ScriptVM state in `.bss`.
    const fn new() -> Self {
        Self {
            last_tick: Cell::new(NO_TICK),
            envs: Cell::new([
                BridgeEnv::new(0x7000, 0),
                BridgeEnv::new(0x7001, 0),
                BridgeEnv::new(0x7002, 0),
                BridgeEnv::new(0x7003, 0),
            ]),
            pcs: Cell::new([0; LIVE_HOT_COUNT]),
            entities: Cell::new(
                [EntitySnapshot { rid: 0, sector_id: 1, pos: [0.0; 3], hull: 100.0, shield: 100.0 };
                    LIVE_HOT_COUNT],
            ),
        }
    }
}

/// Static `.bss` live-step state backing `script_vm::on_step`.
static LIVE_STEP: LiveStepState = LiveStepState::new();

/// Reset live ScriptVM step state at gate stop or test teardown.
pub fn reset_step_state() {
    LIVE_STEP.last_tick.set(NO_TICK);
    LIVE_STEP.pcs.set([0; LIVE_HOT_COUNT]);
    LIVE_STEP.envs.with_mut(|envs| {
        for (i, env) in envs.iter_mut().enumerate() {
            *env = BridgeEnv::new(0x7000 + i as u64, 0);
        }
    });
}

/// Execute the canonical bytecode interpreter over `entry` as the independent verify-mode baseline.
fn reference_bytecode_outcome(
    entry: &aot_hot::HotScriptEntry,
    pc: u16,
    env: &BridgeEnv,
    view: &impl ScriptReadView,
) -> VmOutcome {
    let mut ctx = env.to_context(pc);
    let mut effects = EffectBuf::<BRIDGE_EFFECT_CAP>::new();
    let mut stats = ShardStats::default();
    let progs = [entry.program];
    step_entity(env.tick, &mut ctx, &progs, view, &mut effects, &mut stats);
    classify_outcome(env.tick, &ctx, entry.program.ops, &effects, &stats)
}

/// Step all 4 AOT hot kernels at a deterministic game step boundary (`0` when off/skipped).
pub fn on_step(tick: u64, dt_us: u32, mode: u32) -> u32 {
    if mode == 0 {
        return 0;
    }
    if tick != 0 && LIVE_STEP.last_tick.get() == tick {
        return 0;
    }
    if mode == 2 && GLOBAL_BRIDGE.stats.v_diffs.load(Relaxed) != 0 {
        return 0;
    }
    LIVE_STEP.last_tick.set(tick);

    let dt_s = if dt_us != 0 { f64::from(dt_us) * 1.0e-6 } else { 1.0 / 60.0 };
    let shift = ((tick % 60) as f64) * dt_s * 15.0;
    LIVE_STEP.entities.with_mut(|ents| {
        for (i, ent) in ents.iter_mut().enumerate() {
            *ent = EntitySnapshot {
                rid: 0x7000 + i as u64,
                sector_id: 1,
                pos: [(i as f64) * 120.0 + shift, 0.0, (i as f64) * 40.0],
                hull: 100.0,
                shield: 80.0,
            };
        }
    });

    LIVE_STEP.entities.with_mut(|ents| {
        let view = SliceReadView::new(ents);
        LIVE_STEP.envs.with_mut(|envs| {
            LIVE_STEP.pcs.with_mut(|pcs| {
                for (i, entry) in aot_hot::HOT_SCRIPTS.iter().enumerate() {
                    let env = &mut envs[i];
                    env.entity_rid = 0x7000 + i as u64;
                    env.tick = tick;
                    let pc = pcs[i];
                    if pc == 0 && entry.script_hash == aot_hot::HASH_ORDER_WAIT {
                        let _ = env.blackboard.set(aot_hot::ORDER_WAIT_BB_TIMEOUT, Val::Int(120));
                        let _ = env.blackboard.set(aot_hot::ORDER_WAIT_BB_ELAPSED, Val::Int(0));
                    }
                    let next_pc = if mode == 1 {
                        let expected = reference_bytecode_outcome(entry, pc, env, &view);
                        let before_diffs = GLOBAL_BRIDGE.stats.v_diffs.load(Relaxed);
                        let _ = GLOBAL_BRIDGE.try_step_script_with_mode(
                            1,
                            entry.script_hash,
                            pc,
                            env,
                            &view,
                            Some(expected),
                        );
                        if GLOBAL_BRIDGE.stats.v_diffs.load(Relaxed) > before_diffs {
                            super::record_mismatch();
                        }
                        match expected {
                            VmOutcome::Yielded(np, _) if (np as usize) < entry.program.ops.len() => np,
                            _ => 0,
                        }
                    } else {
                        let outcome = try_step_script_with_view(entry.script_hash, pc, env, &view);
                        match outcome {
                            VmOutcome::Yielded(np, _) if (np as usize) < entry.program.ops.len() => np,
                            _ => 0,
                        }
                    };
                    pcs[i] = next_pc;
                }
            });
        });
    });
    1
}

/// Append `svm_v_*` and `svm_active_*` bridge counters to the perf status row.
pub fn fields(row: &mut Row<'_>) {
    let snap = GLOBAL_BRIDGE.stats.snapshot();
    row.u64("svm_v_checked", snap.v_checked);
    row.u64("svm_v_diffs", snap.v_diffs);
    row.u64("svm_active_steps", snap.active_steps);
    row.u64("svm_active_completed", snap.active_completed);
    row.u64("svm_active_yielded", snap.active_yielded);
    row.u64("svm_active_fallbacks", snap.active_fallbacks);
}
