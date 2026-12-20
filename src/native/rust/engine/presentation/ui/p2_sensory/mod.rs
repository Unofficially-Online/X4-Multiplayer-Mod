//! Player-2 sensory parity hooks: asteroid mining nodes (F9), incoming missile warning beep (A6), and
//! cross-player station/cockpit audio isolation (#23). Dual-pinned across X4 9.00 (611726) and 634655.
mod dispatch;
mod sites;

/// Install all verified dual-pinned P2 sensory hooks (fail-closed if any pin mismatches).
pub fn install() -> bool {
    sites::install()
}

/// Restore every patched site back to X4's original bytes.
pub fn restore() -> bool {
    sites::restore()
}

/// Reset per-session local cooldowns and diagnostic counters.
pub fn reset() {
    dispatch::reset();
}
