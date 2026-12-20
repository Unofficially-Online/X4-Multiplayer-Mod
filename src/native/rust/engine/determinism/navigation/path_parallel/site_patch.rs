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
    ALTS, KEYED_MAX, MAX_HELPERS, ORDER_REVERSE, ORDER_SIZE, PAGE_SIZE, TOKENS, WAIT_CALL_BYTES,
    WAIT_CALL_OPCODE, WAIT_IAT, WAIT_WORD, wait_site,
};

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
    let drained = crate::perf::background::restore() & crate::perf::restore();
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

/// Default helper count passed by Lua (`native_gate_path_parallel = 7`), auto-sized to core count.
pub const DEFAULT_HELPERS: u32 = 7;
/// Maximum auto-sized helper count when the default `7` is requested.
pub const AUTO_HELPERS_MAX: u32 = 15;

/// Auto-size helper threads when the default `7` is requested: `clamp(logical_cores.saturating_sub(2), 7, 15)`.
/// Explicit non-default helper counts (including `0`) are preserved unchanged.
pub fn resolve_helpers(requested: u32, logical_cores: u32) -> u32 {
    if requested == DEFAULT_HELPERS {
        logical_cores.saturating_sub(2).clamp(DEFAULT_HELPERS, AUTO_HELPERS_MAX)
    } else {
        requested
    }
}

/// Map an affinity-pinned logical CPU count to an effective CPU count for `resolve_helpers`.
/// For `> 16` logical CPUs (2-way SMT across pinned NUMA dies, e.g. 24T = 12C), targets ~1 helper per
/// physical core (`pinned / 2`, so 24T -> 10 helpers); for `<= 16` pinned CPUs (e.g. 12C without SMT),
/// reserves 3 CPUs for UI/Map/Vulkan (`12 -> 9` helpers instead of bottoming out at `7`).
pub(crate) fn effective_pinned_cpus(pinned: u32) -> u32 {
    if pinned > 16 {
        (pinned / 2).max(12)
    } else {
        pinned.saturating_sub(1).max(DEFAULT_HELPERS + 2)
    }
}

/// Effective logical CPU count for helper auto-sizing: when the process is affinity-pinned
/// (e.g. `numactl --cpunodebind=0,2` on Threadripper WX), reserve physical-core headroom for UI/Map/Vulkan.
fn effective_helper_cpus() -> u32 {
    let total = thread::logical_processor_count();
    #[cfg(windows)]
    {
        if let Some((proc_mask, sys_mask)) = x4::os::process_affinity_mask(x4::os::current_process())
            && proc_mask != 0
            && proc_mask < sys_mask
        {
            return effective_pinned_cpus(proc_mask.count_ones());
        }
    }
    total
}

/// gate.path_parallel(H, order): the UI thread before the first admitted frame, after travel and path_budget;
/// an armed module answers whether `helpers` and `order` are the armed ones.
pub fn arm(helpers: u32, order: i32) -> bool {
    let helpers = resolve_helpers(helpers, effective_helper_cpus());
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
    install(helpers, order)
}

/// gate.path_keyed(P, N, every, count, P1, ..): after gate.path_parallel, before the first admitted frame;
/// the UI's reload after a load arms again and gets whether the values are the armed ones.
pub fn keyed_arm(period: u32, deal: u32, every: u32, alts: &[u32; ALTS], count: u32) -> bool {
    if period as usize > KEYED_MAX || count as usize > ALTS || (every != 0) != (count != 0) {
        return false;
    }
    let alts = &alts[..count as usize];
    if alts.iter().any(|&alt| alt as usize > KEYED_MAX) {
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
    use super::{AUTO_HELPERS_MAX, DEFAULT_HELPERS, MAX_HELPERS, resolve_helpers};

    /// Default helper request `7` scales with `logical_cores - 2` clamped to `[7, 15]`, while explicit counts stay verbatim.
    #[test]
    fn resolve_helpers_auto_sizes_default_and_preserves_explicit() {
        const { assert!(AUTO_HELPERS_MAX <= MAX_HELPERS) };
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 0), 7);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 4), 7);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 8), 7);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 9), 7);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 12), 10);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 16), 14);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 17), 15);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 24), 15);
        assert_eq!(resolve_helpers(DEFAULT_HELPERS, 64), 15);
        // Non-default explicit counts are never altered.
        assert_eq!(resolve_helpers(0, 24), 0);
        assert_eq!(resolve_helpers(3, 24), 3);
        assert_eq!(resolve_helpers(12, 24), 12);
        assert_eq!(resolve_helpers(20, 24), 20);
    }
}
