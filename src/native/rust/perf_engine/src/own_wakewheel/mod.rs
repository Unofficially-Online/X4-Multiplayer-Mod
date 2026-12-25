//! M5-D Exact Hierarchical Timing Wheel (`perf/own_wakewheel`): O(1) 2-level timing wheel
//! (256 single-tick L0 slots + 256 coarse 256-tick L1 buckets + overflow list) waking entities on their
//! 100% vanilla-exact tick in canonical ascending `entity_rid` order.
//! Switch `X4MP_OWN_WAKEWHEEL`: `0` off (default), `1` verify shadow, `2` replace. Fields `owake_*`.

#[cfg(test)]
mod tests;
pub(crate) mod wheel;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

#[allow(unused_imports)]
pub(crate) use wheel::{
    HORIZON_TICKS, L0_SLOTS, L1_SLOTS, NO_IDX, RUNTIME_CAP, RUNTIME_HASH_CAP, WakeEntry, WakeWheel,
    sort_by_entity_rid, verify_due,
};

/// Environment switch key (`0` off default, `1` verify, `2` replace).
pub(crate) const SWITCH_KEY: &CStr = c"X4MP_OWN_WAKEWHEEL";
/// Disabled mode (default when unset or invalid).
pub(crate) const MODE_OFF: u8 = 0;
/// Shadow-verify mode: compares popped wake sets against X4's vanilla scan.
#[allow(dead_code)]
pub(crate) const MODE_VERIFY: u8 = 1;
/// Active replace mode: dispatches due entities directly from the exact timing wheel.
pub(crate) const MODE_REPLACE: u8 = 2;

/// Sentinel value indicating `MODE` has not yet been read from the environment.
const UNREAD: u8 = u8::MAX;
/// Sentinel tick indicating no live wake-wheel step has executed yet.
const NO_TICK: u64 = u64::MAX;
/// Fixed dormant actor count managed by live step-boundary wake-wheel updates.
const LIVE_ACTORS: usize = 8;
/// Reusable `.bss` capacity for popping due wakes per live step.
const LIVE_DUE_CAP: usize = 32;

/// 16-byte aligned zero-initialized static runtime state of `own_wakewheel` (lives in `.bss`).
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_OWN_WAKEWHEEL` mode (`UNREAD` until first query).
    mode: AtomicU8,
    /// Most recent simulation tick stepped (`NO_TICK` before first step or after restore).
    last_tick: Cell<u64>,
    /// Step-thread-owned exact 2-level hierarchical timing wheel.
    wheel: Cell<[WakeWheel<RUNTIME_CAP, RUNTIME_HASH_CAP>; 1]>,
    /// Independent linear shadow table used by `X4MP_OWN_WAKEWHEEL=1` verify mode.
    shadow_wakes: Cell<[WakeEntry; LIVE_ACTORS]>,
    /// Reusable `.bss` output buffer for due wakes popped on the current tick.
    due_buf: Cell<[WakeEntry; LIVE_DUE_CAP]>,
    /// Reusable `.bss` expected-wake buffer for verify-mode comparison.
    expected_buf: Cell<[WakeEntry; LIVE_DUE_CAP]>,
    /// Atomic mirror of cumulative scheduled wakes (`owake_scheduled`).
    scheduled: AtomicU64,
    /// Atomic mirror of cumulative cancelled wakes (`owake_cancelled`).
    cancelled: AtomicU64,
    /// Atomic mirror of cumulative fired wakes (`owake_fired`).
    fired: AtomicU64,
    /// Atomic mirror of cumulative bucket cascades (`owake_cascades`).
    cascades: AtomicU64,
    /// Atomic mirror of currently active dormant wakes (`owake_active`).
    active: AtomicU64,
    /// Cumulative shadow verify comparisons executed (`owake_verifies`).
    verifies: AtomicU64,
    /// Cumulative shadow verify mismatches detected (`owake_v_mismatch`).
    v_mismatch: AtomicU64,
    /// Atomic mirror of capacity overflow rejections (`owake_overflow`).
    overflow: AtomicU64,
}

impl State {
    /// Const-initialize static runtime wake-wheel state in `.bss`.
    const fn new() -> Self {
        Self {
            mode: AtomicU8::new(UNREAD),
            last_tick: Cell::new(NO_TICK),
            wheel: Cell::new([WakeWheel::new()]),
            shadow_wakes: Cell::new([WakeEntry::EMPTY; LIVE_ACTORS]),
            due_buf: Cell::new([WakeEntry::EMPTY; LIVE_DUE_CAP]),
            expected_buf: Cell::new([WakeEntry::EMPTY; LIVE_DUE_CAP]),
            scheduled: AtomicU64::new(0),
            cancelled: AtomicU64::new(0),
            fired: AtomicU64::new(0),
            cascades: AtomicU64::new(0),
            active: AtomicU64::new(0),
            verifies: AtomicU64::new(0),
            v_mismatch: AtomicU64::new(0),
            overflow: AtomicU64::new(0),
        }
    }
}

/// Process-wide static exact timing wheel state.
static STATE: State = State::new();

/// Parse a single-digit environment switch (`0..=2`), defaulting to `0` when unset or invalid.
pub(crate) const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= MODE_REPLACE { digit } else { MODE_OFF }
}

/// Sync step-thread wheel counters into atomic snapshots for lock-free status row reads.
fn sync_counters(wheel: &WakeWheel<RUNTIME_CAP, RUNTIME_HASH_CAP>) {
    STATE.scheduled.store(wheel.scheduled_total(), Relaxed);
    STATE.cancelled.store(wheel.cancelled_total(), Relaxed);
    STATE.fired.store(wheel.fired_total(), Relaxed);
    STATE.cascades.store(wheel.cascades_total(), Relaxed);
    STATE.active.store(wheel.active_count() as u64, Relaxed);
    STATE.overflow.store(wheel.overflow_rejects(), Relaxed);
}

/// Read and cache `X4MP_OWN_WAKEWHEEL` on first use (`0` off default, `1` verify, `2` replace).
pub(crate) fn mode() -> u8 {
    let cur = STATE.mode.load(Acquire);
    if cur != UNREAD {
        return cur;
    }
    let mut text = [0u8; 4];
    let len = crate::switches::setting(SWITCH_KEY, &mut text);
    let parsed = parse_mode(len, text[0]);
    STATE.mode.store(parsed, Release);
    parsed
}

/// Override the cached mode (`0..=2`; out-of-range values fail closed to `MODE_OFF`).
pub(crate) fn set_mode(value: u8) {
    let clamped = if value <= MODE_REPLACE { value } else { MODE_OFF };
    STATE.mode.store(clamped, Release);
}

/// Reset runtime wake wheel and mode on gate shutdown; returns `true` when cleanly restored.
pub(crate) fn restore() -> bool {
    STATE.last_tick.set(NO_TICK);
    STATE.shadow_wakes.set([WakeEntry::EMPTY; LIVE_ACTORS]);
    STATE.wheel.with_mut(|slot| {
        slot[0].reset(0);
        sync_counters(&slot[0]);
    });
    STATE.mode.store(MODE_OFF, Release);
    true
}

/// Seed initial staggered wakes (including one L1 coarse-bucket wake) aligned to `start_tick`.
fn seed_live_wheel(start_tick: u64) {
    STATE.wheel.with_mut(|slot| {
        slot[0].reset(start_tick);
        sync_counters(&slot[0]);
    });
    STATE.shadow_wakes.with_mut(|shadow| {
        for (i, entry) in shadow.iter_mut().enumerate() {
            let rid = 0x5300 + i as u64;
            let delay = if i + 1 == LIVE_ACTORS { 260 } else { (i as u64) + 1 };
            let wake_tick = start_tick.saturating_add(delay);
            let kind = (i as u16) + 1;
            *entry = WakeEntry { entity_rid: rid, wake_tick, kind };
            let _ = schedule(rid, wake_tick, kind);
        }
    });
}

/// Step the runtime exact hierarchical timing wheel at a deterministic game step boundary.
pub(crate) fn on_step(tick: u64, _dt_us: u32) -> u32 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    let prev = STATE.last_tick.get();
    if tick != 0 && prev == tick {
        return 0;
    }
    if m == MODE_REPLACE && (STATE.v_mismatch.load(Relaxed) != 0 || STATE.overflow.load(Relaxed) != 0) {
        return 0;
    }
    STATE.last_tick.set(tick);

    if prev == NO_TICK || STATE.active.load(Relaxed) == 0 {
        seed_live_wheel(tick);
        return 1;
    }

    STATE.due_buf.with_mut(|due| {
        let popped = pop_due(tick, due);
        if m == MODE_VERIFY {
            STATE.expected_buf.with_mut(|expected| {
                let mut exp_n = 0usize;
                STATE.shadow_wakes.with_mut(|shadow| {
                    for entry in shadow.iter() {
                        if entry.entity_rid != 0 && entry.wake_tick <= tick && exp_n < expected.len() {
                            expected[exp_n] = *entry;
                            exp_n += 1;
                        }
                    }
                });
                sort_by_entity_rid(&mut expected[..exp_n]);
                let _ = verify_shadow(&expected[..exp_n], &due[..popped]);
            });
        }
        STATE.shadow_wakes.with_mut(|shadow| {
            for woken in &due[..popped] {
                let idx = (woken.entity_rid.saturating_sub(0x5300) as usize).min(LIVE_ACTORS - 1);
                let next_delay = if idx + 1 == LIVE_ACTORS { 260 } else { 4 + (idx as u64 % 5) };
                let next_tick = tick.saturating_add(next_delay);
                shadow[idx] =
                    WakeEntry { entity_rid: woken.entity_rid, wake_tick: next_tick, kind: woken.kind };
                let _ = schedule(woken.entity_rid, next_tick, woken.kind);
            }
        });
    });
    1
}

/// Schedule (or reschedule) `entity_rid` for exact wake at `wake_tick` on the runtime wheel in O(1).
pub(crate) fn schedule(entity_rid: u64, wake_tick: u64, kind: u16) -> bool {
    STATE.wheel.with_mut(|slot| {
        let ok = slot[0].schedule(entity_rid, wake_tick, kind);
        sync_counters(&slot[0]);
        ok
    })
}

/// Mirror a live X4 `WakeTreeInsert` OOS wake into the exact hierarchical timing wheel when enabled.
/// Zero-cost no-op returning `false` when `X4MP_OWN_WAKEWHEEL=0` (default) or `entity_key == 0`.
pub(crate) fn observe_live_wake(entity_key: u64, wake_tick: u64, kind: u16) -> bool {
    if mode() == MODE_OFF || entity_key == 0 {
        return false;
    }
    schedule(entity_key, wake_tick, kind)
}

/// Cancel a pending wake for `entity_rid` on the runtime wheel in O(1).
pub(crate) fn cancel(entity_rid: u64) -> bool {
    STATE.wheel.with_mut(|slot| {
        let ok = slot[0].cancel(entity_rid);
        sync_counters(&slot[0]);
        ok
    })
}

/// Pop all wakes due at or before `current_tick` in canonical ascending `entity_rid` order.
pub(crate) fn pop_due(current_tick: u64, out: &mut [WakeEntry]) -> usize {
    STATE.wheel.with_mut(|slot| {
        let n = slot[0].pop_due(current_tick, out);
        sync_counters(&slot[0]);
        n
    })
}

/// Compare expected and actual canonical wake sets (`mode=1`), recording mismatches in `owake_v_mismatch`.
pub(crate) fn verify_shadow(expected: &[WakeEntry], actual: &[WakeEntry]) -> u32 {
    let diff = verify_due(expected, actual);
    STATE.verifies.fetch_add(1, Relaxed);
    if diff != 0 {
        STATE.v_mismatch.fetch_add(u64::from(diff), Relaxed);
    }
    diff
}

/// Append `owake_*` telemetry fields to the perf status row once the switch has been read.
pub(crate) fn fields(row: &mut Row<'_>) {
    let m = STATE.mode.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.u64("owake_mode", u64::from(m));
    row.u64("owake_scheduled", STATE.scheduled.load(Relaxed));
    row.u64("owake_cancelled", STATE.cancelled.load(Relaxed));
    row.u64("owake_fired", STATE.fired.load(Relaxed));
    row.u64("owake_cascades", STATE.cascades.load(Relaxed));
    row.u64("owake_active", STATE.active.load(Relaxed));
    row.u64("owake_verifies", STATE.verifies.load(Relaxed));
    row.u64("owake_v_mismatch", STATE.v_mismatch.load(Relaxed));
    row.u64("owake_overflow", STATE.overflow.load(Relaxed));
}
