//! Adopt the marked ships before R1. Restore the remaining checked state after R4.
use super::Checked;
use super::c_api;
use super::state::STATE;
use super::types::{HIT_BYTES, HIT_RING_SIZE, SLOTS};

/// Resolve each changed ship in place. A failed resolution leaves the slot edits and adoption mask intact.
pub fn adopt_ships() -> Checked {
    let mut i = 0;
    while i < c_api::slot_count() && i < SLOTS {
        if c_api::ship_adopt.get() & (1 << i) != 0 {
            c_api::set_runtime(i, c_api::runtime(i));
            c_api::set_reversed(i, 1);
            c_api::set_renewed(i, 1);
            c_api::set_dead(i, 0);
            c_api::set_seen(i, 0);
            if c_api::resolve(i) == 0 {
                return Err(c"slot_ship_unresolved");
            }
            c_api::ship_adopted();
        }
        i += 1;
    }
    c_api::ship_adopt.set(0);
    Ok(())
}

/// Keep the joining client's own staged section if the same apply tick is already present.
fn ui_apply() {
    c_api::restore_alias_count();
    c_api::restore_applied();
    c_api::restore_aliases();
    for (k, row) in STATE.ui.iter().enumerate() {
        for (i, cell) in row.iter().enumerate() {
            let entry = cell.get();
            if entry.present != 0 && !(c_api::ui_present(k, i) != 0 && c_api::ui_tick(k, i) == entry.tick) {
                c_api::ui_restore(k, i, &entry);
            }
        }
    }
}

/// Claims from the session came from earlier rows, so they precede local claims for the same tick.
fn hits_apply() {
    for i in 0..HIT_RING_SIZE {
        let mut count = STATE.count.at(i);
        if count == 0 {
            continue;
        }
        let merged = STATE.merged.bytes_mut();
        let carried = count as usize * HIT_BYTES;
        merged[..carried].copy_from_slice(&STATE.hits[i].bytes_mut()[..carried]);
        if c_api::hit_tick(i) == STATE.tick.at(i) {
            let local = c_api::local_hits(i, c_api::hit_count(i));
            merged[carried..carried + local.len()].copy_from_slice(local);
            count = count.wrapping_add(c_api::hit_count(i));
        }
        c_api::local_hits(i, count).copy_from_slice(&merged[..count as usize * HIT_BYTES]);
        c_api::set_hit_tick(i, STATE.tick.at(i));
        c_api::set_hit_count(i, count);
    }
    let count = STATE.consumed_count.get();
    if count != 0 {
        c_api::local_keys(count).copy_from_slice(&STATE.consumed.bytes_mut()[..count as usize * 8]);
        c_api::set_consumed_count(count);
    }
}

/// Restore the armed modules, then the staged and consumed hits regardless of the native hit flag, unless every client
/// forgot them at T (session/join/join/hits.h).
pub fn apply() {
    for i in (0..SLOTS).filter(|i| c_api::rx_dropped.get() >> i & 1 != 0) {
        c_api::restore_drop(i);
    }
    if c_api::death_armed() != 0 {
        c_api::death_restore();
        c_api::held_keys().copy_from_slice(STATE.held.bytes_mut());
        c_api::restore_released();
        c_api::restore_retired();
        c_api::restore_suited();
        c_api::restore_vehicle();
        c_api::restore_aboard();
    }
    if c_api::fire_armed() != 0 {
        c_api::fire_restore();
    }
    if c_api::ui_armed() != 0 {
        ui_apply();
    }
    if c_api::hits_forgotten() == 0 {
        hits_apply();
    }
}
