//! During the HUD scope, make the drawn pose visible to the scripts that place boxes and the lead marker.
use x4::Address;

use super::state::STATE;
use super::types::{HUD, SHIPS, Ship};
use super::{c_api, poses_compute, x4_needs};
use crate::perf::pipe_path::drawn;

/// Copy an aligned engine block only while its cached parent agrees with the prediction.
fn copy_block(ship: &Ship, bank: u32, mine: Address) -> Option<(Address, Address)> {
    let view = c_api::view(ship.object.get(), bank);
    if c_api::sample_pointer(view)? != ship.parent.get() {
        return None;
    }
    let slot = x4_needs::block_slot(view);
    let block = c_api::sample_pointer(slot)?;
    if block.is_null() || block.value() & 15 != 0 || c_api::sample_block(block, mine) == 0 {
        return None;
    }
    Some((slot, block))
}

/// Replace the three coordinates of each row, retaining the fourth word and all trailing data.
fn update_pose(ship: &Ship, offset: f64, mine: Address) -> bool {
    let mut pose = mine.load_plain::<[f32; 16]>();
    if !c_api::finite(&pose) {
        return false;
    }
    let steps = c_api::issued().wrapping_sub(ship.tick.get()) as f64 + offset;
    c_api::write_pose(&poses_compute::pose(ship, steps), &mut pose);
    for (i, row) in pose.chunks_exact(4).enumerate() {
        mine.offset(i * size_of::<[f32; 4]>()).store_plain([row[0], row[1], row[2]]);
    }
    true
}

/// Publish one block only if the live object and the engine pointer still match.
fn install(ship: &Ship, bank: u32, offset: f64) {
    let mine = c_api::block(STATE.hud_count.get() % HUD);
    if STATE.hud_count.get() >= HUD
        || ship.id.get() == 0
        || ship.tick.get().wrapping_add(1) < c_api::issued()
        || c_api::live(ship.id.get()) != ship.object.get()
    {
        return;
    }
    let Some((slot, engine)) = copy_block(ship, bank, mine) else {
        return;
    };
    if !update_pose(ship, offset, mine) {
        return;
    }
    if !drawn::put(slot, engine, mine) {
        return;
    }
    STATE.saved[STATE.hud_count.get()].slot.set(slot);
    STATE.saved[STATE.hud_count.get()].engine.set(engine);
    STATE.hud_count.bump();
    STATE.huds.bump();
}

/// The player's target gets first use of the limited set of blocks.
pub fn enter() {
    STATE.hud_count.set(0);
    if c_api::armed() == 0 || c_api::count() == 0 || c_api::slot() == 0 {
        return;
    }
    let mut bank = 2;
    if c_api::sample_bank(x4_needs::view_index(), &mut bank) == 0 || bank > 1 {
        return;
    }
    let target = c_api::target(c_api::slot());
    let offset = c_api::hud_offset();
    let first = if target.is_null() {
        None
    } else {
        (0..SHIPS).find(|&i| {
            let ship = c_api::ship(i);
            ship.id.get() != 0 && ship.object.get() == target
        })
    };
    if let Some(i) = first {
        install(c_api::ship(i), bank, offset);
    }
    for i in 0..SHIPS {
        if STATE.hud_count.get() >= HUD {
            break;
        }
        if Some(i) != first && c_api::ship(i).id.get() != 0 {
            install(c_api::ship(i), bank, offset);
        }
    }
}

/// Restore in reverse order, tolerating a lost view independently for each swap.
pub fn leave() {
    while STATE.hud_count.get() != 0 {
        STATE.hud_count.drop_one();
        let i = STATE.hud_count.get();
        let saved = &STATE.saved[i];
        drawn::take(saved.slot.get(), c_api::block(i), saved.engine.get());
    }
}
