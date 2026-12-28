//! Player-2 sensory parity hooks: asteroid mining nodes (F9), incoming missile warning beep (A6), and
//! cross-player station/cockpit audio isolation (#23). Dual-pinned across X4 9.00 (611726) and 634655.
use x4::Row;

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

/// sense=STANDING/REFUSED: the mask of the hooks that stand (255: all) and the refused attempts. Without this
/// word an X4 whose bytes were not known left player 2 without these sounds, and no log said so.
pub fn status(row: &mut Row<'_>) {
    let (standing, refused) = sites::standing();
    row.key("sense");
    row.append_uint(standing);
    row.append_text("/");
    row.append_u64(refused);
}

/// Reset per-session local cooldowns and diagnostic counters.
pub fn reset() {
    dispatch::reset();
}
