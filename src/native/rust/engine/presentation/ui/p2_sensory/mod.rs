//! Player-2 sensory parity hooks: asteroid mining nodes (F9), incoming missile warning beep (A6), and
//! cross-player station/cockpit audio isolation (#23); a gate's sound once a passage (`gate_sound`).
//! Dual-pinned across X4 9.00 (611726) and 634655.
use x4::Row;

mod dispatch;
pub(crate) mod gate_sound;
mod scan_far;
mod sites;

use crate::players::camera::pilot_walk_camera::own_shake;

/// Install all verified dual-pinned P2 sensory hooks (fail-closed if any pin mismatches).
pub fn install() -> bool {
    own_shake::arm();
    sites::install()
}

/// Restore every patched site back to X4's original bytes.
pub fn restore() -> bool {
    let is_call_back = own_shake::restore();
    sites::restore() && is_call_back
}

/// sense=STANDING/REFUSED: the mask of the hooks that stand (1023: all) and the refused attempts. Without this
/// word an X4 whose bytes were not known left player 2 without these sounds, and no log said so.
pub fn status(row: &mut Row<'_>) {
    let (standing, refused) = sites::standing();
    row.key("sense");
    row.append_uint(standing);
    row.append_text("/");
    row.append_u64(refused);
    scan_far::status(row);
    gate_sound::status(row);
}

/// Reset per-session local cooldowns and diagnostic counters.
pub fn reset() {
    own_shake::reset();
    dispatch::reset();
    scan_far::reset();
    gate_sound::reset();
}
