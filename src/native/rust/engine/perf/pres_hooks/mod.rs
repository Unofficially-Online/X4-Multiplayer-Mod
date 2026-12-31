//! Client-2 `PresContext` read-hooks (`X4MP_PRES_HOOKS=0|1|2`, default `2` active):
//! isolates Client `2..N` presentation helper reads via 20 verified function-entry hooks plus 16
//! mid-function `StubBytes::saving` hooks (98.62% of `cs1` hits + `fpc_get_pose` + active guidance +
//! docking guidance) paired with a published-bank-only `pilot_eye`/`pilot_walk_camera` view scope so
//! Client 2's `GameRender` offload runs cleanly off `MoveWorker` without mutating `slot 1`'s SIM state.
pub(crate) mod dispatch;
pub(crate) mod mid;
pub(crate) mod sites;
#[cfg(test)]
mod tests;
pub(crate) mod view_scope;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32,
    Ordering::{Acquire, Release},
};

use x4::Row;

pub use dispatch::PresBinding;

/// Environment switch key (`0` off, `1` verify, `2` active default).
const SWITCH_KEY: &CStr = c"X4MP_PRES_HOOKS";
/// Sentinel before `X4MP_PRES_HOOKS` has been read from the environment.
const UNREAD: u32 = u32::MAX;
/// Cached switch mode (`0`, `1`, `2`, or `UNREAD`).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// Parse `X4MP_PRES_HOOKS` (`0..=2`), defaulting to `2` (active on experimental) when unset; invalid values fail closed to `0`.
pub(super) fn parse_mode(len: u32, first: u8) -> u32 {
    if len == 0 {
        return 2;
    }
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= 2 { u32::from(digit) } else { 0 }
}

/// Read `X4MP_PRES_HOOKS` once from the environment (`2` default; `=0` disables, `=1` shadow-verify).
pub(crate) fn mode() -> u32 {
    let cached = MODE.load(Acquire);
    if cached != UNREAD {
        return cached;
    }
    let mut text = [0u8; 4];
    let len = super::switches::setting(SWITCH_KEY, &mut text);
    let parsed = parse_mode(len, text[0]);
    MODE.store(parsed, Release);
    parsed
}

/// Return the cached mode without probing the environment (`0` when unread).
pub(super) fn mode_now() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => 0,
        v => v,
    }
}

/// Return `true` when `X4MP_PRES_HOOKS` was explicitly enabled (`1` or `2`).
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Return total refused installation attempts across both entry and mid-function hook sets.
pub(crate) fn refused_total() -> u64 {
    sites::refused_count() + mid::refused_count()
}

/// Whether hooks refused `refused` times are tried again: never. A set that was refused once is not used any more
/// (`active_for_client2`), and each try stops every other thread of the game and writes X4's code to and fro. It was
/// asked for in every step: with owners of sectors (`X4MP_SECTOR_OWNER`) one of the 20 entries belonged to
/// `sector_owner::told` alone, and the try was made and refused in each. Now ours stands behind it (`prh_behind`).
pub(super) const fn is_tried(refused: u64) -> bool {
    refused == 0
}

/// Atomically install all 36 hooks (20 entry + 16 mid-function) when enabled; fails closed (all or none), once.
pub(crate) fn install() -> bool {
    if mode() == 0 {
        return true;
    }
    if sites::all_installed() && mid::all_installed() {
        return true;
    }
    if !is_tried(refused_total()) {
        return false;
    }
    if !sites::install() {
        return false;
    }
    if !mid::install() {
        let _ = sites::remove();
        return false;
    }
    true
}

/// Return `true` only when `X4MP_PRES_HOOKS=2`, all 36 hooks are installed, and `prh_refused == 0`.
pub(crate) fn active_for_client2() -> bool {
    mode() == 2 && sites::all_installed() && mid::all_installed() && refused_total() == 0
}

/// Capture an immutable Client-`slot` `PresBinding` on the frame thread without mutating `slot 1`.
pub(crate) fn capture_binding(slot: u32) -> Option<PresBinding> {
    dispatch::capture_binding(slot)
}

/// The binding of the calling thread, for the threads that draw a part of its picture (`pipe_walk`).
pub(crate) fn current() -> Option<PresBinding> {
    dispatch::current()
}

/// Bind `binding` on the calling presentation helper thread (Client `2..N` safe scope).
pub(crate) fn enter_helper(binding: PresBinding) -> bool {
    if mode_now() == 0 || !sites::all_installed() || !mid::all_installed() {
        return false;
    }
    dispatch::enter(binding)
}

/// Release the calling presentation helper thread's `PresBinding`.
pub(crate) fn exit_helper() -> bool {
    dispatch::exit()
}

/// Run `body` inside Client 2's TLS `PresBinding` plus published-bank `pilot_eye`/`pwcam` view scope.
pub(crate) fn with_helper_scope<R: Default>(
    binding: PresBinding,
    bank: u32,
    body: impl FnOnce() -> R,
) -> Option<R> {
    view_scope::with_helper_scope(binding, bank, body)
}

/// Restore all installed entry and mid-function hooks and clear all thread bindings at gate stop.
pub(crate) fn restore() -> bool {
    dispatch::reset();
    view_scope::reset();
    let mid_ok = mid::remove();
    let sites_ok = sites::remove();
    mid_ok && sites_ok
}

/// Append compact `prh_*` telemetry fields to the `BACKGROUND` status row when requested.
pub(crate) fn fields(row: &mut Row<'_>) {
    let m = mode_now();
    let refused = refused_total();
    if m == 0 && sites::installed_mask() == 0 && mid::installed_mask() == 0 && refused == 0 {
        return;
    }
    row.u64("prh_mode", u64::from(m));
    row.u64("prh_mask", u64::from(sites::installed_mask()));
    row.u64("prh_mid_mask", u64::from(mid::installed_mask()));
    row.u64("prh_refused", refused);
    row.u64("prh_behind", sites::behind());
    row.u64("prh_served", dispatch::served_total());
    let vscopes = view_scope::view_scopes_total();
    let vlost = view_scope::view_scope_lost_total();
    if vscopes != 0 || vlost != 0 {
        row.u64("prh_vscope", vscopes);
        row.u64("prh_vscope_lost", vlost);
    }
    let checked = dispatch::verify_checked();
    let diffs = dispatch::verify_diffs();
    if m == 1 || checked != 0 || diffs != 0 {
        row.u64("prh_v_checked", checked);
        row.u64("prh_v_diffs", diffs);
    }
}
