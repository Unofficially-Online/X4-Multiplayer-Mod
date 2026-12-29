//! With the known GetOffset change an empty controller chain still applies the camera's local pose, and X4's own
//! GetOffset does with a chain of this slot's own shakes. Hold that pose at identity in the scope. A concurrent camera
//! update keeps its own row.
use x4::data::camera;
use x4::{Address, Ordering, patch};

use super::c_api;
use super::state::STATE;

/// A zero position and three unit rows, preserving the fourth word of every row bit for bit.
fn identity(mut rows: [u8; 64]) -> [u8; 64] {
    for (index, row) in rows.chunks_exact_mut(16).enumerate() {
        row[..12].fill(0);
        if index != 0 {
            row[(index - 1) * 4..index * 4].copy_from_slice(&1.0_f32.to_ne_bytes());
        }
    }
    rows
}

/// Exchange one aligned row if it still belongs to the caller.
fn swap(at: Address, index: usize, from: &[u8; 64], to: &[u8; 64]) -> bool {
    let start = index * 16;
    let old = from[start..start + 16].try_into().expect("pose row");
    let new = to[start..start + 16].try_into().expect("pose row");
    patch::cas_block(at.offset(start), old, new) == Some(old)
}

/// Install the hold only on the patched path, or with a chain of our own on the camera, and undo a partial
/// installation in reverse order.
pub fn enter(camera: Address, has_own_chain: bool) {
    STATE.hold_open.set(false);
    if c_api::patched_offset() != 0 {
        STATE.foreign.set(true);
    } else if !has_own_chain {
        return;
    }
    let at = camera.offset(camera::OFFSET);
    let mut saved = [0; 64];
    if !at.value().is_multiple_of(16) || !at.read_into(&mut saved) {
        return;
    }
    let put = identity(saved);
    for row in 0..4 {
        if !swap(at, row, &saved, &put) {
            for prior in (0..row).rev() {
                swap(at, prior, &put, &saved);
            }
            return;
        }
    }
    STATE.before.set(saved);
    STATE.identity.set(put);
    STATE.local.set(at);
    STATE.hold_open.set(true);
    STATE.holds.fetch_add(1, Ordering::SeqCst);
}

/// Attempt every row even if another writer already owns one.
pub fn leave() {
    if !STATE.hold_open.is_set() {
        return;
    }
    STATE.hold_open.set(false);
    let saved = STATE.before.get();
    let put = STATE.identity.get();
    let mut lost = false;
    for row in 0..4 {
        lost |= !swap(STATE.local.get(), row, &put, &saved);
    }
    if lost {
        STATE.hold_lost.fetch_add(1, Ordering::SeqCst);
    }
}

/// The local position and axes change without disturbing the remaining words.
#[test]
fn pose_keeps_fourth_words() {
    let rows = identity([0xa5; 64]);
    for (i, row) in rows.chunks_exact(16).enumerate() {
        assert_eq!(&row[12..], &[0xa5; 4]);
        for col in 0..3 {
            let value = if i == col + 1 { 1.0_f32 } else { 0.0 };
            assert_eq!(&row[col * 4..col * 4 + 4], &value.to_ne_bytes());
        }
    }
}
