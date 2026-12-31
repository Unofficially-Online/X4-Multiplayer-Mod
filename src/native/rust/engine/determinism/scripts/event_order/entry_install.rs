//! Install before boot and restore on stop. The gate and tests see the same words and flags.
use x4::{gate, patch};

use super::c_api as state;
use super::x4_needs::{DELIVERY, NATIVE_WORD, continuation, pins, redirect, site};

/// Exchange the full word, restoring page protection and flushing the same eight bytes.
pub fn swap(expected: u64, value: u64) -> bool {
    patch::swap_code(site(), expected, value)
}

/// Restore only while the call belongs to us. This leaves the armed flag unchanged.
pub fn restore() {
    if state::installed.get() != 0 {
        state::restored.set(i32::from(swap(state::patched_word.get(), state::original_word.get())));
        if state::restored.get() != 0 {
            state::installed.set(0);
        }
    }
}

/// Verify that the gate is ready and that the dispatch is reachable from this build's return site.
fn displacement() -> Option<i32> {
    if !gate::active()
        || gate::boot_mode() == 0
        || gate::boot_phase() != 0
        || gate::tick() != 0
        || !gate::on_frame_thread()
        || state::identity_installed() == 0
        || DELIVERY.code().is_none()
        || !pins()
        || !DELIVERY.ready()
    {
        return None;
    }
    let stub = DELIVERY.code()?.address();
    i32::try_from((stub.value() as isize).wrapping_sub(continuation().value() as isize)).ok()
}

/// Save and redirect the native word. Publish armed only after installation succeeds.
pub fn arm() -> bool {
    if state::armed() != 0 {
        return gate::active() && state::installed.get() != 0;
    }
    let Some(distance) = displacement() else {
        return false;
    };
    state::original_word.set(site().load_plain());
    if state::original_word.get() != NATIVE_WORD {
        return false;
    }
    state::patched_word.set(state::original_word.get());
    redirect(state::patch_address(), distance);
    if !swap(state::original_word.get(), state::patched_word.get()) {
        return false;
    }
    state::installed.set(1);
    state::read_switch();
    state::publish_armed();
    true
}
