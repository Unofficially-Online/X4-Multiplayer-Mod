//! RunPass's barrier wait re-pointed: our page with the wait's pointer slot, the 8-byte word swapped
//! interlocked, the gate's original-byte view, the pins, the arming, the checks and the restore (C:
//! ppar_page_near, ppar_swap8, ppar_overlaps, ppar_unpatch_copy, ppar_pins, ppar_owned, ppar_check,
//! ppar_restore, ppar_prepare, ppar_install, ppar_arm, ppar_keyed_arm).
use x4::data::{navigation_agent, pathing_manager};
use x4::patch::{OwnPage, disp_fits, swap_code};
use x4::{Address, Ordering, gate, image, pin_ok, thread};

use super::c_api;
use super::state::{STATE, stage_set};
use super::tables_make::{fail_at, tables};
use super::types::{
    ALTS, MAX_HELPERS, ORDER_REVERSE, ORDER_SIZE, PAGE_SIZE, PERIOD_MAX, TOKENS, WAIT_CALL_BYTES,
    WAIT_CALL_OPCODE, WAIT_IAT, WAIT_WORD, wait_site,
};
use crate::determinism::flight::spline_phase::beside;
use crate::determinism::navigation::path_transforms::places_kept;

/// The wait's word's bytes.
const WORD_BYTES: usize = 8;
/// Where the call's rel32 lies in the word.
const REL32_AT: usize = 2;

/// A page of ours that the wait's call reaches (C's strict rel32 test of its end), or None.
pub fn page_near() -> Option<OwnPage<PAGE_SIZE>> {
    OwnPage::<PAGE_SIZE>::near(&pathing_manager::proposed::site::RUN_PASS_BARRIER_WAIT_CALL, |page| {
        disp_fits(WAIT_WORD, WAIT_CALL_BYTES as u32, page.as_c())
    })
}

/// The 8 bytes at the 9.00 RVA `site` swapped from `expected` to `value` interlocked (VirtualProtect around
/// it, the instruction cache flushed); true when the word held `expected`.
pub fn swap8(site: u32, expected: u64, value: u64) -> bool {
    swap_code::<u64>(image::address(site), expected, value)
}

/// `bytes` bytes at `source` cover part of the wait's word while it holds ours.
pub fn overlaps(source: usize, bytes: usize) -> bool {
    if !STATE.wait_installed.is_set() || image::base().is_null() || source == 0 || bytes == 0 {
        return false;
    }
    let at = wait_site().value();
    source < at + WORD_BYTES && source.wrapping_add(bytes) > at
}

/// In the `bytes` bytes of `copy` (read from `source`), the part of the word that holds ours reads as X4's
/// original; `copy` is not touched when the view does not cover `source`.
pub fn unpatch_copy<'a>(source: usize, bytes: usize, copy: impl FnOnce() -> &'a mut [u8]) {
    if !overlaps(source, bytes) {
        return;
    }
    let at = wait_site().value();
    let end = source.wrapping_add(bytes);
    let lo = source.saturating_sub(at);
    let hi = if at + WORD_BYTES > end { end - at } else { WORD_BYTES };
    let here = at + lo - source;
    let ours = STATE.wait_patched.get().to_le_bytes();
    let original = STATE.wait_original.get().to_le_bytes();
    let copy = copy();
    let part = &mut copy[here..here + hi - lo];
    if *part == ours[lo..hi] {
        part.copy_from_slice(&original[lo..hi]);
    }
}

/// The five pins: the barrier wait, UpdateBatch to its agent call, from that call's return to the budget
/// block, its tail (barrier, readers), the formation reads.
pub fn pins() -> bool {
    pin_ok(&pathing_manager::proposed::pin::RUN_PASS_BARRIER_WAIT_WINDOW)
        && pin_ok(&pathing_manager::proposed::pin::UPDATE_BATCH_BEFORE_AGENT_CALL)
        && pin_ok(&pathing_manager::proposed::pin::UPDATE_BATCH_AGENT_RETURN_WINDOW)
        && pin_ok(&pathing_manager::proposed::pin::UPDATE_BATCH_TAIL_WINDOW)
        && pin_ok(&navigation_agent::proposed::pin::TRAVEL_BLOCK)
}

/// The wait's entry (C's `(void *)ppar_wait`: the shell's wrapper of the Rust wait).
fn wait_entry() -> Address {
    c_api::wait_entry()
}

/// Not installed, or the word holds ours and the page's slot the wait's entry.
pub fn owned() -> bool {
    if !STATE.installed.is_set() {
        return true;
    }
    if STATE.wait_installed.is_set() && wait_site().load_plain::<u64>() != STATE.wait_patched.get() {
        return false;
    }
    if let Some(page) = STATE.page.get()
        && page.word::<0>().address() != wait_entry()
    {
        return false;
    }
    true
}

/// The gate's tick check: false (stop 242) on a failure or a changed site (path_pass's too).
pub fn check() -> bool {
    if !STATE.installed.is_set() {
        return true;
    }
    if STATE.counters.failures.compare_exchange(0, 0, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return false;
    }
    if !owned() {
        fail_at(c"site_changed");
        return false;
    }
    if c_api::ppass_owned() == 0 {
        fail_at(c"pass_site");
        return false;
    }
    if !super::posts_keep::owned() || !crate::perf::pipe_path::owned() {
        fail_at(c"post_site"); // X4MP_PIPE_PATH's jump in pathing's post helper
        return false;
    }
    if !crate::perf::traffic_early::owned() {
        fail_at(c"traffic_site"); // X4MP_TRAFFIC_EARLY's calls and its place before the job engine
        return false;
    }
    if !beside::owned() {
        fail_at(c"routes_site"); // X4MP_ROUTES_BESIDE's place before the job engine
        return false;
    }
    if !places_kept::owned() {
        fail_at(c"places_site"); // X4MP_PLACES_KEPT's call in AvoidanceCacheRefresh
        return false;
    }
    if let Some(station) = crate::perf::stations::refused() {
        fail_at(station);
        return false;
    }
    // The background stage (perf/background): a fault in a running generation, or its swap call changed.
    if !crate::perf::background::healthy() || !crate::perf::background::owned() {
        fail_at(c"background");
        return false;
    }
    true
}

/// At the stop: X4's wait back while the word holds ours.
pub fn restore() {
    if !STATE.installed.is_set() {
        return;
    }
    STATE.active.swap(0, Ordering::SeqCst);
    // The perf modules' own sites (the bank writer's pose guard) go back with the stage (also from a Rust gate's stop).
    let drained =
        crate::perf::pipe_path::restore() & crate::perf::background::restore() & crate::perf::restore();
    if STATE.wait_installed.is_set() && swap8(WAIT_WORD, STATE.wait_patched.get(), STATE.wait_original.get())
    {
        STATE.wait_installed.set(false);
    }
    STATE.restored.set(!STATE.wait_installed.is_set() && drained);
    if STATE.restored.is_set() {
        STATE.installed.set(false);
    }
}

/// The original word read and ours made (the page's slot holds the wait's entry); false: another build (or no
/// page: C would fault).
pub fn prepare(page: Option<OwnPage<PAGE_SIZE>>) -> bool {
    let original = wait_site().load_plain::<u64>();
    STATE.wait_original.set(original);
    let w = original.to_le_bytes();
    let rel = i32::from_le_bytes([w[REL32_AT], w[REL32_AT + 1], w[REL32_AT + 2], w[REL32_AT + 3]]);
    let call_end = wait_site().offset(WAIT_CALL_BYTES);
    let target = call_end.value().wrapping_add(rel as isize as usize);
    if w[..REL32_AT] != WAIT_CALL_OPCODE || target != image::address(WAIT_IAT).value() {
        stage_set(c"wait_site");
        return false;
    }
    let Some(page) = page else {
        return false;
    };
    page.word::<0>().store_address(wait_entry());
    let to_slot = (page.as_c() as isize).wrapping_sub(call_end.value() as isize) as i32;
    let mut patched = w;
    patched[REL32_AT..REL32_AT + 4].copy_from_slice(&to_slot.to_le_bytes());
    STATE.wait_patched.set(u64::from_le_bytes(patched));
    true
}

/// Armed state and the barrier wait re-pointed (prepare first).
fn install(helpers: u32, order: i32) -> bool {
    STATE.helpers.set(helpers);
    STATE.order.set(order);
    STATE.pass_open.set(false);
    STATE.count.set(0);
    STATE.counters.failures.store(0, Ordering::Relaxed);
    STATE.tokens.with_mut(|tokens| {
        for token in &mut tokens[..=TOKENS] {
            token.refs = 0;
            token.total = 0;
            token.next = 0;
            token.done = 0;
        }
    });
    STATE.installed.set(true);
    STATE.restored.set(false);
    STATE.active.swap(1, Ordering::SeqCst);
    if !swap8(WAIT_WORD, STATE.wait_original.get(), STATE.wait_patched.get()) {
        STATE.active.swap(0, Ordering::SeqCst);
        STATE.installed.set(false);
        stage_set(c"wait_cas");
        return false;
    }
    STATE.wait_installed.set(true);
    crate::perf::background::arm();
    crate::perf::pipe_path::arm(crate::perf::background::armed());
    crate::perf::traffic_early::arm();
    beside::arm();
    places_kept::arm();
    stage_set(c"armed");
    true
}

/// The gate allows arming now: a session, its frames not admitted, the boot as at a load, the UI thread.
fn state_allows() -> bool {
    gate::active()
        && gate::boot_mode() != 0
        && gate::boot_phase() == 0
        && gate::tick() == 0
        && gate::on_frame_thread()
}

/// The modules this one needs are armed: travel and path_budget, not travel_snapshot, a seeded agent module.
fn needs_met() -> bool {
    c_api::travel_installed() != 0
        && c_api::tsnap_installed() == 0
        && c_api::pbud_installed() != 0
        && (c_api::agent_installed() == 0 || c_api::agent_seeded() != 0)
}

/// Default helper count passed by Lua (`native_gate_path_parallel = 7`), auto-sized to physical/P-core count.
pub const DEFAULT_HELPERS: u32 = 7;
/// Maximum auto-sized helper count when the default `7` is requested (avoids SMT / cross-NUMA thrashing).
pub const AUTO_HELPERS_MAX: u32 = 10;
/// Cached topology-sized helper cap (`0` = unread) shared with `bank_writer` so 6C/6P CPUs never oversubscribe.
static CACHED_AUTO_HELPERS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Return the topology-sized helper ceiling for this CPU (`fast_cores - 1` clamped to `1..=AUTO_HELPERS_MAX`),
/// cached once per process so `bank_writer` and `path_parallel` share identical 6C/8C/hybrid P-core scaling.
#[inline]
pub(crate) fn auto_max_helpers() -> u32 {
    let cached = CACHED_AUTO_HELPERS.load(Ordering::Relaxed);
    if cached != 0 {
        return cached;
    }
    let h = resolve_helpers_for_topology(DEFAULT_HELPERS, detect_cpu_topology(), None);
    CACHED_AUTO_HELPERS.store(h, Ordering::Relaxed);
    h
}

/// Detected CPU core topology within this process's affinity mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuTopology {
    /// Logical processors available to the process.
    pub logical_cores: u32,
    /// Physical cores available to the process (`0` when unknown).
    pub physical_cores: u32,
    /// Fastest-class physical cores (P-cores on hybrid Intel CPUs; equals `physical_cores` on homogeneous CPUs).
    pub fast_cores: u32,
}

/// Parse Windows `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` `RelationProcessorCore` records into
/// `(physical_cores, fast_cores)` for group 0, filtered to `affinity_mask` (when non-zero).
/// Falls back to SMT-width classification when `EfficiencyClass` is uniform across mixed SMT/non-SMT cores.
pub(crate) fn parse_core_topology(bytes: &[u8], affinity_mask: u64) -> (u32, u32) {
    const RELATION_CORE: u32 = 0;
    const AT_SIZE: usize = 4;
    const AT_EFFICIENCY: usize = 9;
    const AT_GROUP_MASK: usize = 32;
    const AT_GROUP: usize = 40;
    const MIN_RECORD: usize = 42;

    let mut physical = 0u32;
    let mut min_eff = u8::MAX;
    let mut max_eff = 0u8;
    let mut fast = 0u32;
    let mut smt_cores = 0u32;
    let mut single_cores = 0u32;
    let mut offset = 0usize;
    while offset + 8 <= bytes.len() {
        let rec = &bytes[offset..];
        let relation = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]);
        let size =
            u32::from_le_bytes([rec[AT_SIZE], rec[AT_SIZE + 1], rec[AT_SIZE + 2], rec[AT_SIZE + 3]]) as usize;
        if size < 8 || offset.saturating_add(size) > bytes.len() {
            break;
        }
        if relation == RELATION_CORE && size >= MIN_RECORD {
            let group = u16::from_le_bytes([rec[AT_GROUP], rec[AT_GROUP + 1]]);
            let mask = u64::from_le_bytes([
                rec[AT_GROUP_MASK],
                rec[AT_GROUP_MASK + 1],
                rec[AT_GROUP_MASK + 2],
                rec[AT_GROUP_MASK + 3],
                rec[AT_GROUP_MASK + 4],
                rec[AT_GROUP_MASK + 5],
                rec[AT_GROUP_MASK + 6],
                rec[AT_GROUP_MASK + 7],
            ]);
            if group == 0 && mask != 0 && (affinity_mask == 0 || (mask & affinity_mask) != 0) {
                let eff = rec[AT_EFFICIENCY];
                physical += 1;
                if mask.count_ones() >= 2 {
                    smt_cores += 1;
                } else {
                    single_cores += 1;
                }
                if physical == 1 {
                    min_eff = eff;
                    max_eff = eff;
                    fast = 1;
                } else {
                    min_eff = min_eff.min(eff);
                    if eff > max_eff {
                        max_eff = eff;
                        fast = 1;
                    } else if eff == max_eff {
                        fast += 1;
                    }
                }
            }
        }
        offset += size;
    }
    if physical >= 2 && min_eff == max_eff && smt_cores > 0 && single_cores > 0 {
        fast = smt_cores;
    }
    (physical, fast)
}

/// Parse an optional `X4MP_PATH_HELPERS` environment override (`0..=MAX_HELPERS`).
fn parse_helpers_env(raw: &[u8]) -> Option<u32> {
    if raw.is_empty() {
        return None;
    }
    let mut val = 0u32;
    for &b in raw {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(u32::from(b - b'0'))?;
    }
    (val <= MAX_HELPERS).then_some(val)
}

/// Read `X4MP_PATH_HELPERS` from the process environment (None when unset or invalid).
fn env_helpers_override() -> Option<u32> {
    let mut buf = [0u8; 8];
    let len = x4::net::environment_variable(c"X4MP_PATH_HELPERS", &mut buf) as usize;
    if len == 0 || len > buf.len() {
        return None;
    }
    parse_helpers_env(&buf[..len])
}

/// Auto-size helper threads from detected CPU topology when the default `7` is requested:
/// - Explicit non-default Lua counts (including `0`) are preserved unchanged.
/// - `X4MP_PATH_HELPERS` overrides the default `7` when set to a valid count (`0..=MAX_HELPERS`).
/// - Otherwise targets `fast_cores - 1` (reserving 1 core for the pathing thread itself), capped at
///   `AUTO_HELPERS_MAX` (`10`), preventing SMT contention on 8-core CPUs (`14 -> 7`) and E-core stragglers
///   on hybrid Intel CPUs (e.g. 6P+4E `14 -> 5`, 8P+16E `15 -> 7`).
pub fn resolve_helpers_for_topology(requested: u32, topo: CpuTopology, env_override: Option<u32>) -> u32 {
    if requested != DEFAULT_HELPERS {
        return requested;
    }
    if let Some(h) = env_override {
        return h.min(MAX_HELPERS);
    }
    let cores = if topo.fast_cores != 0 {
        topo.fast_cores
    } else if topo.physical_cores != 0 {
        topo.physical_cores
    } else if topo.logical_cores > 8 {
        // Fallback when physical core count is unavailable: assume 2-way SMT on >8-thread machines.
        topo.logical_cores / 2
    } else {
        topo.logical_cores
    };
    if cores == 0 { DEFAULT_HELPERS } else { cores.saturating_sub(1).clamp(1, AUTO_HELPERS_MAX) }
}

/// Auto-size helper threads from a logical CPU count alone (legacy fallback helper for unit tests).
#[cfg(test)]
pub fn resolve_helpers(requested: u32, logical_cores: u32) -> u32 {
    resolve_helpers_for_topology(
        requested,
        CpuTopology { logical_cores, physical_cores: 0, fast_cores: 0 },
        None,
    )
}

/// Detect physical and fast (P-core) counts within the process affinity mask (shared with `perf::helpers`).
pub(crate) fn detected_topology() -> CpuTopology {
    detect_cpu_topology()
}

/// Detect physical and fast (P-core) counts within this process's affinity mask.
fn detect_cpu_topology() -> CpuTopology {
    let total_logical = thread::logical_processor_count();
    #[cfg(windows)]
    {
        const RELATION_CORE: u32 = 0;
        const MAX_BYTES: u32 = 1 << 20;

        let (proc_mask, logical_cores) = match x4::os::process_affinity_mask(x4::os::current_process()) {
            Some((pm, sm)) if pm != 0 && pm < sm => (pm as u64, pm.count_ones()),
            Some((pm, _)) if pm != 0 => (pm as u64, total_logical),
            _ => (0u64, total_logical),
        };
        let mut size = 0u32;
        x4::os::logical_processor_information(RELATION_CORE, None, &mut size);
        if size > 0 && size <= MAX_BYTES {
            let mut stack_buf = [0u8; 4096];
            if (size as usize) <= stack_buf.len() {
                let mut len = size;
                if x4::os::logical_processor_information(RELATION_CORE, Some(&mut stack_buf), &mut len) {
                    let written = (len as usize).min(stack_buf.len());
                    let (physical_cores, fast_cores) = parse_core_topology(&stack_buf[..written], proc_mask);
                    if physical_cores != 0 {
                        return CpuTopology { logical_cores, physical_cores, fast_cores };
                    }
                }
            } else if let Some(block) = x4::os::heap_alloc(size as usize) {
                let buf_len = size as usize;
                let mut len = size;
                let slice = x4::c::slice_mut(block.as_c(), buf_len);
                slice.fill(0);
                let ok = x4::os::logical_processor_information(RELATION_CORE, Some(slice), &mut len);
                let parsed = if ok {
                    let written = (len as usize).min(buf_len);
                    parse_core_topology(&slice[..written], proc_mask)
                } else {
                    (0, 0)
                };
                x4::os::heap_free(block);
                if parsed.0 != 0 {
                    return CpuTopology { logical_cores, physical_cores: parsed.0, fast_cores: parsed.1 };
                }
            }
        }
        CpuTopology { logical_cores, physical_cores: 0, fast_cores: 0 }
    }
    #[cfg(not(windows))]
    {
        CpuTopology { logical_cores: total_logical, physical_cores: 0, fast_cores: 0 }
    }
}

/// Clamp auto-sized helper count to `isolated_sim_workers` when `X4MP_CORE_ISOLATION` reserves a
/// dedicated Presentation core so helpers run 1-per-P-core with zero oversubscription or E-core spillover.
pub(crate) fn clamp_helpers_to_sim_lane(
    requested: u32,
    resolved: u32,
    env_override: Option<u32>,
    isolated_sim_workers: u32,
) -> u32 {
    if requested != DEFAULT_HELPERS || env_override.is_some() || isolated_sim_workers == 0 {
        return resolved;
    }
    resolved.min(isolated_sim_workers).clamp(1, AUTO_HELPERS_MAX)
}

/// gate.path_parallel(H, order): the UI thread before the first admitted frame, after travel and path_budget;
/// an armed module answers whether `helpers` and `order` are the armed ones.
pub fn arm(helpers: u32, order: i32) -> bool {
    let env_override = env_helpers_override();
    let helpers = if helpers == DEFAULT_HELPERS
        && env_override.is_none()
        && crate::perf::helpers::budget_configured()
    {
        crate::perf::helpers::budget().sim_fork_cap.min(AUTO_HELPERS_MAX)
    } else {
        let resolved = resolve_helpers_for_topology(helpers, detect_cpu_topology(), env_override);
        clamp_helpers_to_sim_lane(helpers, resolved, env_override, x4::perf_hooks::sim_worker_core_count())
    };
    if STATE.installed.is_set() {
        return gate::active() && helpers == STATE.helpers.get() && order == STATE.order.get();
    }
    if helpers > MAX_HELPERS || !(ORDER_SIZE..=ORDER_REVERSE).contains(&order) {
        stage_set(c"value");
        return false;
    }
    if !state_allows() {
        stage_set(c"state");
        return false;
    }
    if !needs_met() {
        stage_set(c"needs");
        return false;
    }
    if !tables() {
        stage_set(c"tables");
        return false;
    }
    if !pins() {
        stage_set(c"pins");
        return false;
    }
    if STATE.page.get().is_none() {
        STATE.page.set(page_near());
    }
    let Some(page) = STATE.page.get() else {
        stage_set(c"page");
        return false;
    };
    if !prepare(Some(page)) {
        return false;
    }
    if let Some(station) = crate::perf::stations::unprepared() {
        stage_set(station);
        return false;
    }
    crate::perf::stations::begins();
    install(helpers, order)
}

/// gate.path_keyed(P, N, every, count, P1, ..): after gate.path_parallel, before the first admitted frame;
/// the UI's reload after a load arms again and gets whether the values are the armed ones.
pub fn keyed_arm(period: u32, deal: u32, every: u32, alts: &[u32; ALTS], count: u32) -> bool {
    if period as usize > PERIOD_MAX || count as usize > ALTS || (every != 0) != (count != 0) {
        return false;
    }
    let alts = &alts[..count as usize];
    if alts.iter().any(|&alt| alt as usize > PERIOD_MAX) {
        return false;
    }
    if STATE.keyed_set.is_set() && STATE.installed.is_set() {
        return gate::active()
            && period == STATE.keyed.get()
            && deal == STATE.deal_every.get()
            && every == STATE.alt_every.get()
            && count == STATE.alts.get()
            && *alts == STATE.alt.get()[..alts.len()];
    }
    if !STATE.installed.is_set()
        || !gate::active()
        || gate::boot_mode() == 0
        || gate::boot_phase() != 0
        || gate::tick() != 0
    {
        return false;
    }
    STATE.keyed.set(period);
    STATE.deal_every.set(deal);
    STATE.alt_every.set(every);
    STATE.alt.with_mut(|alt| alt[..alts.len()].copy_from_slice(alts));
    STATE.alts.set(count);
    STATE.keyed_set.set(true);
    true
}

#[cfg(test)]
mod tests {
    use super::{
        AUTO_HELPERS_MAX, CpuTopology, DEFAULT_HELPERS, MAX_HELPERS, clamp_helpers_to_sim_lane,
        parse_core_topology, parse_helpers_env, resolve_helpers, resolve_helpers_for_topology,
    };

    /// Build a synthetic Windows `RelationProcessorCore` record (`48` bytes).
    fn core_record(mask: u64, efficiency: u8, group: u16) -> [u8; 48] {
        let mut rec = [0u8; 48];
        rec[0..4].copy_from_slice(&0u32.to_le_bytes()); // RelationProcessorCore
        rec[4..8].copy_from_slice(&48u32.to_le_bytes());
        rec[9] = efficiency;
        rec[30..32].copy_from_slice(&1u16.to_le_bytes()); // GroupCount = 1
        rec[32..40].copy_from_slice(&mask.to_le_bytes());
        rec[40..42].copy_from_slice(&group.to_le_bytes());
        rec
    }

    /// Logical-only fallback avoids SMT oversubscription and preserves explicit counts verbatim.
    #[test]
    fn resolve_helpers_auto_sizes_default_and_preserves_explicit() {
        const { assert!(AUTO_HELPERS_MAX <= MAX_HELPERS) };
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 0), 7);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 4), 3);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 8), 7);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 12), 5); // 6C/12T fallback -> 5 helpers
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 16), 7); // 8C/16T fallback -> 7 helpers (not 14!)
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 24), 10); // 12C/24T -> capped at 10
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 64), 10);
        // Non-default explicit counts are never altered.
        assert_eq!(resolve_helpers(0, 24), 0);
        assert_eq!(resolve_helpers(3, 24), 3);
        assert_eq!(resolve_helpers(12, 24), 12);
        assert_eq!(resolve_helpers(20, 24), 20);
    }

    /// Topology-aware helper sizing caps to physical/P-cores on 8C, hybrid P+E, and Threadripper CPUs.
    #[test]
    fn resolve_helpers_handles_homogeneous_hybrid_and_env_override() {
        // Ryzen 5 5600X (6C/12T): 5 helpers (+1 pathing = 6 physical cores; zero SMT contention).
        let r5 = CpuTopology { logical_cores: 12, physical_cores: 6, fast_cores: 6 };
        assert_eq!(resolve_helpers_for_topology(DEFAULT_HELPERS, r5, None), 5);

        // Ryzen 7 5800X3D / 9700X / i7-10700KF (8C/16T): 7 helpers (+1 pathing = 8 physical cores).
        let r7 = CpuTopology { logical_cores: 16, physical_cores: 8, fast_cores: 8 };
        assert_eq!(resolve_helpers_for_topology(DEFAULT_HELPERS, r7, None), 7);

        // Intel i7-13620H (6P+4E = 10C/16T): 5 helpers (+1 pathing = 6 P-cores; zero E-core stragglers!).
        let i7_hybrid = CpuTopology { logical_cores: 16, physical_cores: 10, fast_cores: 6 };
        assert_eq!(resolve_helpers_for_topology(DEFAULT_HELPERS, i7_hybrid, None), 5);

        // Intel i7-13700K / i9-12900KS (8P+8E = 16C/24T): 7 helpers (+1 pathing = 8 P-cores; zero E-core stragglers!).
        let i7_13700k = CpuTopology { logical_cores: 24, physical_cores: 16, fast_cores: 8 };
        assert_eq!(resolve_helpers_for_topology(DEFAULT_HELPERS, i7_13700k, None), 7);

        // Intel i9-14900K (8P+16E = 24C/32T): 7 helpers (+1 pathing = 8 P-cores).
        let i9_hybrid = CpuTopology { logical_cores: 32, physical_cores: 24, fast_cores: 8 };
        assert_eq!(resolve_helpers_for_topology(DEFAULT_HELPERS, i9_hybrid, None), 7);

        // Threadripper 2970WX (24C/48T unpinned, 12C/24T pinned): capped at 10 helpers.
        let tr_unpinned = CpuTopology { logical_cores: 48, physical_cores: 24, fast_cores: 24 };
        let tr_pinned = CpuTopology { logical_cores: 24, physical_cores: 12, fast_cores: 12 };
        assert_eq!(resolve_helpers_for_topology(DEFAULT_HELPERS, tr_unpinned, None), 10);
        assert_eq!(resolve_helpers_for_topology(DEFAULT_HELPERS, tr_pinned, None), 10);

        // Explicit env var override applies to DEFAULT_HELPERS, while explicit Lua values still win.
        assert_eq!(resolve_helpers_for_topology(DEFAULT_HELPERS, i7_hybrid, Some(8)), 8);
        assert_eq!(resolve_helpers_for_topology(DEFAULT_HELPERS, i7_hybrid, Some(0)), 0);
        assert_eq!(resolve_helpers_for_topology(12, i7_hybrid, Some(4)), 12);

        assert_eq!(parse_helpers_env(b"6"), Some(6));
        assert_eq!(parse_helpers_env(b"0"), Some(0));
        assert_eq!(parse_helpers_env(b"31"), Some(31));
        assert_eq!(parse_helpers_env(b"32"), None);
        assert_eq!(parse_helpers_env(b""), None);
        assert_eq!(parse_helpers_env(b"6x"), None);
    }

    /// `parse_core_topology` separates P-cores from E-cores and respects process affinity masks.
    #[test]
    fn parse_core_topology_detects_hybrid_and_affinity() {
        // 6P (2 threads each, eff=1, bits 0..12) + 4E (1 thread each, eff=0, bits 12..16).
        let mut buf = [0u8; 10 * 48];
        for p in 0..6usize {
            let mask = 0b11u64 << (p * 2);
            buf[p * 48..(p + 1) * 48].copy_from_slice(&core_record(mask, 1, 0));
        }
        for e in 0..4usize {
            let mask = 1u64 << (12 + e);
            buf[(6 + e) * 48..(7 + e) * 48].copy_from_slice(&core_record(mask, 0, 0));
        }
        // Unpinned: 10 physical cores, 6 fast P-cores.
        assert_eq!(parse_core_topology(&buf, 0), (10, 6));
        assert_eq!(parse_core_topology(&buf, 0xffff), (10, 6));
        // Affinity pinned to first 4 P-cores (bits 0..8): 4 physical, 4 fast.
        assert_eq!(parse_core_topology(&buf, 0x00ff), (4, 4));
        // Affinity pinned to 2 P-cores + 2 E-cores: 4 physical, 2 fast.
        assert_eq!(parse_core_topology(&buf, 0x300f), (4, 2));

        // Windows 10 / VBS uniform EfficiencyClass == 0 on i7-13620H (6P HT + 4E non-HT) falls back to SMT asymmetry.
        let mut win10_buf = [0u8; 10 * 48];
        for p in 0..6usize {
            let mask = 0b11u64 << (p * 2);
            win10_buf[p * 48..(p + 1) * 48].copy_from_slice(&core_record(mask, 0, 0));
        }
        for e in 0..4usize {
            let mask = 1u64 << (12 + e);
            win10_buf[(6 + e) * 48..(7 + e) * 48].copy_from_slice(&core_record(mask, 0, 0));
        }
        assert_eq!(parse_core_topology(&win10_buf, 0xffff), (10, 6));

        // Isolation-aware clamping: 6P+4E (4 sim P-cores) -> 4 helpers; 8C/8P (6 sim cores) -> 6 helpers.
        assert_eq!(clamp_helpers_to_sim_lane(DEFAULT_HELPERS, 5, None, 4), 4);
        assert_eq!(clamp_helpers_to_sim_lane(DEFAULT_HELPERS, 7, None, 6), 6);
        assert_eq!(clamp_helpers_to_sim_lane(DEFAULT_HELPERS, 7, None, 0), 7);
        assert_eq!(clamp_helpers_to_sim_lane(DEFAULT_HELPERS, 8, Some(8), 4), 8);
        assert_eq!(clamp_helpers_to_sim_lane(3, 3, None, 4), 3);
    }
}
