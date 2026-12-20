//! Presentation context and pipeline handoff (`X4MP_PRES_CONTEXT`, Phases 1c and 5):
//! isolates Client 2..N presentation reads via per-client monotonic snapshot rings and coordinates
//! double-buffered handoff between `MoveWorker` (`slot 3`) and the dedicated Presentation Thread.
//! Switch `X4MP_PRES_CONTEXT`: 0 off (default), 1 verify, 2 active. Fails closed if any site is unmapped.
pub(crate) mod handoff;
pub(crate) mod ring;
pub(crate) mod sites;
pub(crate) mod slot;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

use self::handoff::Handoff;
use self::ring::{ClientRingTable, ClientSnapshot, InterpolatedSample};
pub(crate) use self::slot::{
    GLOBAL_COEFFICIENTS, GLOBAL_ENV_ZONE, GLOBAL_FIELD_COUNT, GLOBAL_INPUT_FLIGHT_CONTROL,
    GLOBAL_INPUT_FULL_STOP, GLOBAL_INPUT_ROTATION, GLOBAL_TRIGGERS, MAX_PRES_THREADS, PresActive, PresFields,
    PresSlot, PresSlotTable, PresSnapshot,
};

/// Environment switch key (`0` off default, `1` verify, `2` active).
const SWITCH_KEY: &CStr = c"X4MP_PRES_CONTEXT";
/// Marker before the environment switch or site map has been evaluated.
const UNREAD: u32 = u32::MAX;

/// Parsed switch mode (`0`, `1`, `2`, or `UNREAD`).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Cached result of `sites::all_sites_mapped()` (`0` unmapped, `1` mapped, or `UNREAD`).
static SITES_OK: AtomicU32 = AtomicU32::new(UNREAD);
/// Verify-mode shadow comparisons executed against canonical `pilot_present` swapped values.
static VERIFY_CHECKED: AtomicU64 = AtomicU64::new(0);
/// Verify-mode disagreements between canonical player bytes and `PresContext`.
static VERIFY_DIFFS: AtomicU64 = AtomicU64::new(0);
/// Per-client monotonic 3-slot snapshot rings (Client 1 and Clients 2..N isolated).
static RINGS: ClientRingTable = ClientRingTable::new();
/// Lock-free handoff state machine between `MoveWorker` and Presentation Thread.
static HANDOFF: Handoff = Handoff::new();
/// Lock-free thread-ID keyed TLS table holding active per-thread `PresSnapshot` bindings.
static PRES_SLOTS: PresSlotTable = PresSlotTable::new();

/// Parse a single-digit environment switch (`0..=2`), defaulting to `0` when unset or invalid.
fn parse_mode(len: u32, first: u8) -> u32 {
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= 2 { u32::from(digit) } else { 0 }
}

/// Read the raw `X4MP_PRES_CONTEXT` switch once from the environment (`0` default).
pub(crate) fn mode_raw() -> u32 {
    let current = MODE.load(Acquire);
    if current != UNREAD {
        return current;
    }
    let mut text = [0u8; 4];
    let len = crate::switches::setting(SWITCH_KEY, &mut text);
    let parsed = parse_mode(len, text[0]);
    MODE.store(parsed, Release);
    parsed
}

/// Check once whether every `cs1` hot `.text` site is mapped on the running X4 build.
pub(crate) fn sites_mapped() -> bool {
    let cached = SITES_OK.load(Acquire);
    if cached != UNREAD {
        return cached != 0;
    }
    let ok = sites::all_sites_mapped();
    SITES_OK.store(u32::from(ok), Release);
    ok
}

/// Effective mode (`0` off, `1` verify, `2` active), failing closed to `0` if any site is unmapped.
pub(crate) fn mode() -> u32 {
    let raw = mode_raw();
    if raw == 0 || !sites_mapped() { 0 } else { raw }
}

/// Return `true` when active presentation offload/isolation (`mode == 2`) is armed.
pub(crate) fn active() -> bool {
    mode() == 2
}

/// Return `true` when verify mode (`mode == 1`) is armed.
pub(crate) fn verify() -> bool {
    mode() == 1
}

/// Capture an immutable per-client snapshot at `slot 3` end outside every `pslot_enter` scope.
pub(crate) fn capture_snapshot(snapshot: ClientSnapshot) -> bool {
    RINGS.capture(snapshot)
}

/// Sample an isolated client ring at `present_time` with monotonic timestamp enforcement.
pub(crate) fn sample_client(slot_id: u32, present_time: f64) -> Option<InterpolatedSample> {
    RINGS.sample_for(slot_id, present_time)
}

/// Increment the verify-mode mismatch counter when a read site disagrees with `PresContext`.
pub(crate) fn record_verify_mismatch() {
    VERIFY_CHECKED.fetch_add(1, Relaxed);
    VERIFY_DIFFS.fetch_add(1, Relaxed);
}

/// Record one verify-mode shadow check (`matched == true` increments checked only; `false` also diffs).
pub(crate) fn record_verify_check(matched: bool) {
    VERIFY_CHECKED.fetch_add(1, Relaxed);
    if !matched {
        VERIFY_DIFFS.fetch_add(1, Relaxed);
    }
}

/// Shadow-compare all 12 census fields of `snapshot` against `canonical`, updating `pcx_v_*` counters.
pub(crate) fn verify_shadow_compare(snapshot: &PresSnapshot, canonical: &PresFields) -> u32 {
    let diffs = snapshot.diff_fields(canonical);
    VERIFY_CHECKED.fetch_add(1, Relaxed);
    if diffs != 0 {
        VERIFY_DIFFS.fetch_add(u64::from(diffs), Relaxed);
    }
    diffs
}

/// Return cumulative verify-mode checks performed (`pcx_v_checked`).
pub(crate) fn verify_checked() -> u64 {
    VERIFY_CHECKED.load(Relaxed)
}

/// Return cumulative verify-mode field disagreements recorded (`pcx_v_diffs`).
pub(crate) fn verify_diffs() -> u64 {
    VERIFY_DIFFS.load(Relaxed)
}

/// Access the global `MoveWorker` <-> Presentation Thread handoff state machine.
pub(crate) fn handoff() -> &'static Handoff {
    &HANDOFF
}

/// Capture an immutable `PresSnapshot` for `slot_id` from `(p1_fields, pk_fields)` without mutating `slot 1`.
pub(crate) fn capture_from_pair(
    slot_id: u32,
    tick: u64,
    p1_fields: &PresFields,
    pk_fields: &PresFields,
) -> PresSnapshot {
    PresSnapshot::capture_from_pair(slot_id, tick, p1_fields, pk_fields)
}

/// Bind an immutable `PresSnapshot` for `slot` on the calling thread without touching `slot 1` memory.
pub(crate) fn enter_pres_context(slot: u32, snapshot: PresSnapshot) -> bool {
    PRES_SLOTS.enter(slot, snapshot)
}

/// Clear and release the calling thread's active `PresContext` binding.
pub(crate) fn exit_pres_context() -> bool {
    PRES_SLOTS.exit()
}

/// Read the calling thread's active immutable `PresContext` binding, or `None` outside presentation scope.
pub(crate) fn current_pres_context() -> Option<PresActive> {
    PRES_SLOTS.current()
}

/// Fast O(1) lookup of a player-object census field by offset on the calling thread's active `PresContext`.
pub(crate) fn active_player_field(offset: u32) -> Option<u64> {
    PRES_SLOTS.active_player_field(offset)
}

/// Fast O(1) lookup of an image-global census field (`0..6`) on the calling thread's active `PresContext`.
pub(crate) fn active_global_field(global_idx: u8) -> Option<u64> {
    PRES_SLOTS.active_global_field(global_idx)
}

/// Reset presentation handoff, snapshot rings, TLS slots, and verify counters at gate stop.
pub(crate) fn restore() -> bool {
    HANDOFF.reset();
    RINGS.reset();
    PRES_SLOTS.reset();
    VERIFY_CHECKED.store(0, Relaxed);
    VERIFY_DIFFS.store(0, Relaxed);
    true
}

/// Append compact `pcx*` diagnostic fields (<= 110 bytes) when `X4MP_PRES_CONTEXT` is active.
pub(crate) fn fields(row: &mut Row<'_>) {
    let raw = MODE.load(Relaxed);
    if raw == UNREAD || raw == 0 {
        return;
    }
    let sites_ok = SITES_OK.load(Relaxed);
    let eff = if sites_ok == 1 { raw } else { 0 };
    let stats = HANDOFF.stats();
    row.u64("pcx", u64::from(eff));
    row.u64("pcx_pub", stats.published_count);
    row.u64("pcx_pre", stats.presented_count);
    row.u64("pcx_ui", stats.ui_frames);
    row.u64("pcx_drop", stats.dropped_stale);
    let checked = VERIFY_CHECKED.load(Relaxed);
    let diffs = VERIFY_DIFFS.load(Relaxed);
    if eff == 1 || checked != 0 || diffs != 0 {
        row.u64("pcx_v_checked", checked);
        row.u64("pcx_v_diffs", diffs);
    }
}
