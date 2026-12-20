//! Runtime dispatch for deterministic OOS wake staggering, `Sector::Move` stride, and 9-slot spike logging.
//! Zero formatting or file I/O runs on normal ticks; spike lines emit only when `sim_us >= threshold_us`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{ai_script_context, component, sector};
use x4::hook::Code;
use x4::{Address, Component, Row, gate, net, os};

use super::sites::{
    self, Eco4Fn, IDX_BODY_PASS, IDX_CLUSTER_MOVE, IDX_CONV_MOVE, IDX_DUE_EVENTS, IDX_ECO1, IDX_ECO2,
    IDX_ECO3, IDX_ECO4, IDX_PHYS_STEP, IDX_RELEASE_LIST, IDX_SECTOR_MOVE, IDX_WAKE_TREE_INSERT, NullaryFn,
    PhysStepFn, UnaryPtrFn, WakeInsertFn,
};

/// Default fixed 60 Hz step duration fallback when `MOVIE_CAPTURE_FRAME_TIME` is unreadable.
const DEFAULT_STEP_DT_S: f64 = 1.0 / 60.0;
/// Maximum parent hops walked when locating an entity's enclosing sector.
const MAX_SECTOR_HOPS: usize = 16;
/// High-attention threshold matching `U::Sector::Move` (`>= 5` is in-sector / high attention).
const HIGH_ATTENTION_MIN: i32 = 5;
/// Environment variable overriding the spike log file path (default `x4mp_spikes.log`).
const SPIKE_FILE_KEY: &CStr = c"X4MP_SPIKE_FILE";
/// Default spike log filename when `X4MP_SPIKE_FILE` is unset.
const DEFAULT_SPIKE_FILE: &[u8] = b"x4mp_spikes.log";

/// Number of directly timed `outside_us` simulation slots (`s1_ev`..`s8_conv`; `s9_other` is residual).
pub(super) const TIMED_SLOTS: usize = 8;
/// Slot 1 (`s1_ev`): `EventSystem::ProcessDueEvents`.
pub(super) const SLOT_EV: usize = 0;
/// Slot 2 (`s2_cl`): `U::Cluster::Move` (includes `Sector::Move` + `Zone::Move`).
pub(super) const SLOT_CL: usize = 1;
/// Slot 3 (`s3_rel`): `ReleaseList`.
pub(super) const SLOT_REL: usize = 2;
/// Slot 4 (`s4_md_ai`): `MDScheduler::Update + AIDirector::Move` (derived at `BodyPass` entry).
pub(super) const SLOT_MD_AI: usize = 3;
/// Slot 5 (`s5_eco`): `PeriodicEco1..4`.
pub(super) const SLOT_ECO: usize = 4;
/// Slot 6 (`s6_body`): `BodyPass`.
pub(super) const SLOT_BODY: usize = 5;
/// Slot 7 (`s7_phys`): `PhysicsScene::Step`.
pub(super) const SLOT_PHYS: usize = 6;
/// Slot 8 (`s8_conv`): `ConversationManager::Move`.
pub(super) const SLOT_CONV: usize = 7;

/// Per-step nanosecond accumulators for slots `s1_ev..s8_conv`.
static SLOT_NS: [AtomicU64; TIMED_SLOTS] = [const { AtomicU64::new(0) }; TIMED_SLOTS];
/// Timestamp (`ns`) captured at the first `s1_ev` call of the active simulation step.
static STEP_START_NS: AtomicU64 = AtomicU64::new(0);
/// Timestamp (`ns`) captured at `s3_rel` exit to derive `s4_md_ai` on `s6_body` entry.
static REL_END_NS: AtomicU64 = AtomicU64::new(0);
/// Last tick ID handed to `on_step` so each boundary attributes the completed step accurately.
static PREV_TICK: AtomicU64 = AtomicU64::new(0);
/// Cumulative spike ticks logged (`sim_us >= threshold_us`).
static SPIKE_COUNT: AtomicU64 = AtomicU64::new(0);
/// Maximum observed `sim_us` among logged spike ticks.
static SPIKE_MAX_US: AtomicU64 = AtomicU64::new(0);
/// Most recent spike tick number (`0` when none observed).
static SPIKE_LAST_TICK: AtomicU64 = AtomicU64::new(0);
/// Most recent spike tick total `sim_us`.
static SPIKE_LAST_US: AtomicU64 = AtomicU64::new(0);
/// Cumulative wall-clock nanoseconds spent inside OOS (`attention < 5`) `U::Sector::Move` calls (telemetry only).
static OOS_SECTOR_NS: AtomicU64 = AtomicU64::new(0);
/// Cumulative OOS (`attention < 5`) `U::Sector::Move` calls executed (telemetry only).
static OOS_SECTOR_CALLS: AtomicU64 = AtomicU64::new(0);

/// Snapshot of one completed simulation step's 9-slot timing breakdown in microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpikeBreakdown {
    /// Completed lockstep tick number.
    pub(super) tick: u64,
    /// Total frame-thread step time in microseconds.
    pub(super) sim_us: u64,
    /// Slot 1 (`EventSystem::ProcessDueEvents`) microseconds.
    pub(super) s1_ev: u64,
    /// Slot 2 (`U::Cluster::Move`) microseconds.
    pub(super) s2_cl: u64,
    /// Slot 3 (`ReleaseList`) microseconds.
    pub(super) s3_rel: u64,
    /// Slot 4 (`MDScheduler::Update + AIDirector::Move`) microseconds.
    pub(super) s4_md_ai: u64,
    /// Slot 5 (`PeriodicEco1..4`) microseconds.
    pub(super) s5_eco: u64,
    /// Slot 6 (`BodyPass`) microseconds.
    pub(super) s6_body: u64,
    /// Slot 7 (`PhysicsScene::Step`) microseconds.
    pub(super) s7_phys: u64,
    /// Slot 8 (`ConversationManager::Move`) microseconds.
    pub(super) s8_conv: u64,
    /// Slot 9 residual (`WaitAndSwapBuffers + BuildCache + PublishViews + JobEngine + UI`) microseconds.
    pub(super) s9_other: u64,
}

impl SpikeBreakdown {
    /// Build a 9-slot microsecond breakdown from raw nanosecond slot totals and `sim_us`.
    pub(super) const fn from_ns(tick: u64, sim_us: u64, slot_ns: [u64; TIMED_SLOTS]) -> Self {
        let s1_ev = slot_ns[SLOT_EV] / 1_000;
        let s2_cl = slot_ns[SLOT_CL] / 1_000;
        let s3_rel = slot_ns[SLOT_REL] / 1_000;
        let s4_md_ai = slot_ns[SLOT_MD_AI] / 1_000;
        let s5_eco = slot_ns[SLOT_ECO] / 1_000;
        let s6_body = slot_ns[SLOT_BODY] / 1_000;
        let s7_phys = slot_ns[SLOT_PHYS] / 1_000;
        let s8_conv = slot_ns[SLOT_CONV] / 1_000;
        let sum = s1_ev
            .saturating_add(s2_cl)
            .saturating_add(s3_rel)
            .saturating_add(s4_md_ai)
            .saturating_add(s5_eco)
            .saturating_add(s6_body)
            .saturating_add(s7_phys)
            .saturating_add(s8_conv);
        Self {
            tick,
            sim_us,
            s1_ev,
            s2_cl,
            s3_rel,
            s4_md_ai,
            s5_eco,
            s6_body,
            s7_phys,
            s8_conv,
            s9_other: sim_us.saturating_sub(sum),
        }
    }

    /// Format a single compact `NATIVE_GATE SPIKE ...` line into `buf`, returning bytes written.
    pub(super) fn format_line(&self, buf: &mut [u8]) -> usize {
        let mut row = Row::begin(buf);
        row.word("NATIVE_GATE");
        row.word("SPIKE");
        row.u64("tick", self.tick);
        row.u64("sim_us", self.sim_us);
        row.u64("s1_ev", self.s1_ev);
        row.u64("s2_cl", self.s2_cl);
        row.u64("s3_rel", self.s3_rel);
        row.u64("s4_md_ai", self.s4_md_ai);
        row.u64("s5_eco", self.s5_eco);
        row.u64("s6_body", self.s6_body);
        row.u64("s7_phys", self.s7_phys);
        row.u64("s8_conv", self.s8_conv);
        row.u64("s9_other", self.s9_other);
        row.append_text("\n");
        let len = row.finish();
        len.min(buf.len().saturating_sub(1))
    }
}

/// Sanitize the gate's canonical step duration in seconds (fallback `1.0 / 60.0` only when `<= 0` or non-finite).
#[inline]
pub(super) fn sanitize_step_dt(raw: f64) -> f64 {
    if raw.is_finite() && raw > 0.0 { raw } else { DEFAULT_STEP_DT_S }
}

/// Read the gate's canonical dynamic-rate / SETA step duration (`gate_step_dt()`, fallback `1.0 / 60.0`).
#[inline]
fn read_step_dt_s() -> f64 {
    sanitize_step_dt(crate::core::gate::c_api::gate_step_dt_c())
}

/// Resolve a client-local `Component::RUNTIME_ID` to its cross-client portable key (`0` = `KEY_NONE`, fail closed).
#[inline]
fn portable_key(runtime_id: u64) -> u64 {
    if runtime_id == 0 {
        return 0;
    }
    let mut klass: x4::c::c_uint = 0;
    let key = crate::determinism::attention::view_points::c_api::world_identity_key(runtime_id, &mut klass);
    if key == 0 || klass == crate::determinism::attention::view_points::c_api::world_key_none() {
        0
    } else {
        key
    }
}

/// Walk `entity`'s parent chain up to `MAX_SECTOR_HOPS` to find its enclosing sector runtime ID (`0` if none).
fn entity_sector_rid(entity_ptr: usize) -> u64 {
    let mut link = Component::from_ptr(entity_ptr as *const u8);
    for _ in 0..MAX_SECTOR_HOPS {
        let Some(candidate) = link else { break };
        match candidate.is_class(sector::CLASS_ID) {
            Some(true) => {
                return Address::of(candidate)
                    .offset(component::RUNTIME_ID.offset)
                    .read::<u64>()
                    .unwrap_or(0);
            }
            Some(false) => link = candidate.parent(),
            None => break,
        }
    }
    0
}

/// Detour for `WakeTreeInsert` (`0x10c85d0`): staggers OOS AI timed wakes using portable keys (fail closed on `0`).
extern "C" fn wake_insert_hook(tree: usize, out_iter: usize, wake_time_ptr: usize, ctx_ptr: usize) -> usize {
    if gate::active()
        && gate::boot_phase() == 3
        && gate::on_frame_thread()
        && wake_time_ptr != 0
        && ctx_ptr != 0
    {
        let wake_addr = Address::new(wake_time_ptr);
        let ctx_addr = Address::new(ctx_ptr);
        if let (Some(orig_wake), Some(entity_ptr)) =
            (wake_addr.read::<f64>(), ctx_addr.offset(ai_script_context::ENTITY).read::<usize>())
            && entity_ptr != 0
        {
            let entity = Address::new(entity_ptr);
            if let (Some(attention), Some(entity_rid)) = (
                entity.offset(component::ATTENTION.offset).read::<i32>(),
                entity.offset(component::RUNTIME_ID.offset).read::<u64>(),
            ) && attention < HIGH_ATTENTION_MIN
            {
                let entity_key = portable_key(entity_rid);
                let sector_key = portable_key(entity_sector_rid(entity_ptr));
                if entity_key != 0 && sector_key != 0 {
                    let next_wake = x4::perf_hooks::oos_stagger_wake(
                        orig_wake,
                        read_step_dt_s(),
                        sector_key,
                        entity_key,
                        attention,
                    );
                    if next_wake.to_bits() != orig_wake.to_bits() {
                        wake_addr.store_plain::<f64>(next_wake);
                        let ctx_wake_addr = ctx_addr.offset(ai_script_context::WAKE_TIME);
                        if ctx_wake_addr.read::<f64>().is_some_and(|w| w.to_bits() == orig_wake.to_bits()) {
                            ctx_wake_addr.store_plain::<f64>(next_wake);
                        }
                    }
                }
            }
        }
    }
    sites::original_wake_insert()(tree, out_iter, wake_time_ptr, ctx_ptr)
}

/// Detour for `U::Sector::Move` (`0x784230`): skips off-stride OOS sectors using portable keys (fail closed on `0`).
extern "C" fn sector_move_hook(sector_ptr: usize) {
    let mut is_oos = false;
    if gate::active() && gate::boot_phase() == 3 && gate::on_frame_thread() && sector_ptr != 0 {
        let base = Address::new(sector_ptr);
        if let (Some(attention), Some(sector_rid)) = (
            base.offset(component::ATTENTION.offset).read::<i32>(),
            base.offset(component::RUNTIME_ID.offset).read::<u64>(),
        ) {
            is_oos = attention < HIGH_ATTENTION_MIN;
            let sector_key = portable_key(sector_rid);
            if sector_key != 0 && !x4::perf_hooks::oos_should_tick_sector(gate::tick(), sector_key, attention)
            {
                return;
            }
        }
    }
    if is_oos {
        let t0 = os::now_ns();
        sites::original_unary(IDX_SECTOR_MOVE)(sector_ptr);
        OOS_SECTOR_NS.fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
        OOS_SECTOR_CALLS.fetch_add(1, Relaxed);
    } else {
        sites::original_unary(IDX_SECTOR_MOVE)(sector_ptr);
    }
}

/// Detour for `EventSystem::ProcessDueEvents` (`s1_ev`): marks step start and accumulates `SLOT_EV`.
extern "C" fn due_events_hook() {
    if !gate::on_frame_thread() {
        sites::original_nullary(IDX_DUE_EVENTS)();
        return;
    }
    let t0 = os::now_ns();
    if STEP_START_NS.load(Relaxed) == 0 {
        STEP_START_NS.store(t0, Relaxed);
    }
    sites::original_nullary(IDX_DUE_EVENTS)();
    SLOT_NS[SLOT_EV].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `U::Cluster::Move` (`s2_cl`): accumulates cluster/sector/zone move duration.
extern "C" fn cluster_move_hook(cluster_ptr: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(IDX_CLUSTER_MOVE)(cluster_ptr);
        return;
    }
    let t0 = os::now_ns();
    sites::original_unary(IDX_CLUSTER_MOVE)(cluster_ptr);
    SLOT_NS[SLOT_CL].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `ReleaseList` (`s3_rel`): records exit timestamp so `s4_md_ai` is derived accurately.
extern "C" fn release_list_hook(list_ptr: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(IDX_RELEASE_LIST)(list_ptr);
        return;
    }
    let t0 = os::now_ns();
    sites::original_unary(IDX_RELEASE_LIST)(list_ptr);
    let t1 = os::now_ns();
    SLOT_NS[SLOT_REL].fetch_add(t1.saturating_sub(t0), Relaxed);
    REL_END_NS.store(t1, Relaxed);
}

/// Shared timing wrapper for unary periodic economy passes (`PeriodicEco1..3` -> `s5_eco`).
fn timed_eco_unary(site_idx: usize, arg: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(site_idx)(arg);
        return;
    }
    let t0 = os::now_ns();
    sites::original_unary(site_idx)(arg);
    SLOT_NS[SLOT_ECO].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `PeriodicEco1` (`0x7a3fe0` -> `s5_eco`).
extern "C" fn eco1_hook(arg: usize) {
    timed_eco_unary(IDX_ECO1, arg);
}

/// Detour for `PeriodicEco2` (`0x7a4750` -> `s5_eco`).
extern "C" fn eco2_hook(arg: usize) {
    timed_eco_unary(IDX_ECO2, arg);
}

/// Detour for `PeriodicEco3` (`0x7a4ed0` -> `s5_eco`).
extern "C" fn eco3_hook(arg: usize) {
    timed_eco_unary(IDX_ECO3, arg);
}

/// Detour for `PeriodicEco4` (`0x7a56c0` -> `s5_eco`).
extern "C" fn eco4_hook(mgr: usize, flags: u32, flag: u8) {
    if !gate::on_frame_thread() {
        sites::original_eco4()(mgr, flags, flag);
        return;
    }
    let t0 = os::now_ns();
    sites::original_eco4()(mgr, flags, flag);
    SLOT_NS[SLOT_ECO].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `BodyPass` (`s6_body`): derives `s4_md_ai` since `ReleaseList` exit, then times `BodyPass`.
extern "C" fn body_pass_hook() {
    if !gate::on_frame_thread() {
        sites::original_nullary(IDX_BODY_PASS)();
        return;
    }
    let t0 = os::now_ns();
    let rel_end = REL_END_NS.swap(0, Relaxed);
    if rel_end != 0 && t0 > rel_end {
        let eco_ns = SLOT_NS[SLOT_ECO].load(Relaxed);
        let md_ai_ns = t0.saturating_sub(rel_end).saturating_sub(eco_ns);
        SLOT_NS[SLOT_MD_AI].fetch_add(md_ai_ns, Relaxed);
    }
    sites::original_nullary(IDX_BODY_PASS)();
    SLOT_NS[SLOT_BODY].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `PhysicsScene::Step` (`s7_phys`): preserves `xmm1` (`f64`) via LTCG stub.
extern "C" fn phys_step_hook(scene: usize, dt: f64) {
    if !gate::on_frame_thread() {
        sites::original_phys_step()(scene, dt);
        return;
    }
    let t0 = os::now_ns();
    sites::original_phys_step()(scene, dt);
    SLOT_NS[SLOT_PHYS].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `ConversationManager::Move` (`s8_conv`).
extern "C" fn conv_move_hook(mgr: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(IDX_CONV_MOVE)(mgr);
        return;
    }
    let t0 = os::now_ns();
    sites::original_unary(IDX_CONV_MOVE)(mgr);
    SLOT_NS[SLOT_CONV].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Append one formatted spike line to `X4MP_SPIKE_FILE` (default `x4mp_spikes.log`), ignoring I/O errors.
fn append_spike_line(line: &[u8]) {
    let mut env_buf = [0u8; 256];
    let n = net::environment_variable(SPIKE_FILE_KEY, &mut env_buf) as usize;
    let src = if n > 0 && n < env_buf.len() { &env_buf[..n] } else { DEFAULT_SPIKE_FILE };
    let mut wide = [0u16; 260];
    let copy_len = src.len().min(wide.len() - 1);
    for (dst, &byte) in wide.iter_mut().zip(src.iter()).take(copy_len) {
        *dst = u16::from(byte);
    }
    wide[copy_len] = 0;
    if let Some(mut file) = os::File::open_append(&wide[..=copy_len]) {
        let _ = file.write(line);
    }
}

/// Finalize the previous step's slot counters and record a spike if `sim_us >= threshold_us`.
pub(super) fn evaluate_step(
    completed_tick: u64,
    sim_us: u64,
    threshold_us: u64,
    slot_ns: [u64; TIMED_SLOTS],
    write_file: bool,
) -> Option<SpikeBreakdown> {
    if threshold_us == 0 || completed_tick == 0 || sim_us < threshold_us {
        return None;
    }
    let breakdown = SpikeBreakdown::from_ns(completed_tick, sim_us, slot_ns);
    SPIKE_COUNT.fetch_add(1, Relaxed);
    SPIKE_LAST_TICK.store(completed_tick, Relaxed);
    SPIKE_LAST_US.store(sim_us, Relaxed);
    let _ = SPIKE_MAX_US.fetch_max(sim_us, Relaxed);
    if write_file {
        let mut line = [0u8; 320];
        let len = breakdown.format_line(&mut line);
        if len > 0 {
            append_spike_line(&line[..len]);
        }
    }
    Some(breakdown)
}

/// Frame-thread step boundary: drains completed step timers and logs only when `sim_us >= threshold_us`.
pub(super) fn on_step(next_tick: u64, threshold_us: u64) {
    let prev_tick = PREV_TICK.swap(next_tick, Relaxed);
    let step_start = STEP_START_NS.swap(0, Relaxed);
    REL_END_NS.store(0, Relaxed);
    let mut slot_ns = [0u64; TIMED_SLOTS];
    for (dst, acc) in slot_ns.iter_mut().zip(SLOT_NS.iter()) {
        *dst = acc.swap(0, Relaxed);
    }
    if threshold_us == 0 || prev_tick == 0 || step_start == 0 {
        return;
    }
    let sim_us = os::now_ns().saturating_sub(step_start) / 1_000;
    let _ = evaluate_step(prev_tick, sim_us, threshold_us, slot_ns, true);
}

/// Return the typed wrapper entry `Code` for site `i` in `SPECS` order.
pub(super) fn wrapper(i: usize) -> Option<Code> {
    match i {
        IDX_WAKE_TREE_INSERT => Some(Code::of::<WakeInsertFn>(wake_insert_hook)),
        IDX_SECTOR_MOVE => Some(Code::of::<UnaryPtrFn>(sector_move_hook)),
        IDX_DUE_EVENTS => Some(Code::of::<NullaryFn>(due_events_hook)),
        IDX_CLUSTER_MOVE => Some(Code::of::<UnaryPtrFn>(cluster_move_hook)),
        IDX_RELEASE_LIST => Some(Code::of::<UnaryPtrFn>(release_list_hook)),
        IDX_ECO1 => Some(Code::of::<UnaryPtrFn>(eco1_hook)),
        IDX_ECO2 => Some(Code::of::<UnaryPtrFn>(eco2_hook)),
        IDX_ECO3 => Some(Code::of::<UnaryPtrFn>(eco3_hook)),
        IDX_ECO4 => Some(Code::of::<Eco4Fn>(eco4_hook)),
        IDX_BODY_PASS => Some(Code::of::<NullaryFn>(body_pass_hook)),
        IDX_PHYS_STEP => Some(Code::of::<PhysStepFn>(phys_step_hook)),
        IDX_CONV_MOVE => Some(Code::of::<UnaryPtrFn>(conv_move_hook)),
        _ => None,
    }
}

/// Reset all per-step timing accumulators and spike summary counters at gate stop.
pub(super) fn reset() {
    STEP_START_NS.store(0, Relaxed);
    REL_END_NS.store(0, Relaxed);
    PREV_TICK.store(0, Relaxed);
    for acc in &SLOT_NS {
        acc.store(0, Relaxed);
    }
    SPIKE_COUNT.store(0, Relaxed);
    SPIKE_MAX_US.store(0, Relaxed);
    SPIKE_LAST_TICK.store(0, Relaxed);
    SPIKE_LAST_US.store(0, Relaxed);
    OOS_SECTOR_NS.store(0, Relaxed);
    OOS_SECTOR_CALLS.store(0, Relaxed);
}

/// Return cumulative measured OOS `Sector::Move` time in microseconds (telemetry only).
pub(super) fn oos_sector_us() -> u64 {
    OOS_SECTOR_NS.load(Relaxed) / 1_000
}

/// Return cumulative executed OOS `Sector::Move` calls (telemetry only).
pub(super) fn oos_sector_calls() -> u64 {
    OOS_SECTOR_CALLS.load(Relaxed)
}

/// Return cumulative logged spike count.
pub(super) fn spike_count() -> u64 {
    SPIKE_COUNT.load(Relaxed)
}

/// Return peak logged spike `sim_us`.
pub(super) fn spike_max_us() -> u64 {
    SPIKE_MAX_US.load(Relaxed)
}

/// Return most recent logged spike `(tick, sim_us)`.
pub(super) fn spike_last() -> (u64, u64) {
    (SPIKE_LAST_TICK.load(Relaxed), SPIKE_LAST_US.load(Relaxed))
}
