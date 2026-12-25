//! The record's scene key, applied on every client in its slot's replay: X4's cutscene key handler runs; a stop
//! never takes another slot's scene (their abortable byte is masked around the call).
use core::sync::atomic::Ordering::SeqCst;

use x4::Address;
use x4::data::{cutscene, cutscene_manager, input_action};

use super::c_api;
use super::scenes_find::{listed, manager};
use super::state::STATE;
use super::types::{SCENES, is_client_key};

/// The record's id, applied in its slot's replay; pilot_stock's scope slot is 0 in the canonical one, slot 1's (C:
/// mfs_key_apply).
pub fn apply(id: i32) {
    let scope = c_api::scope_slot();
    let slot = if scope != 0 { scope } else { 1 };
    let mut masked = [Address::NULL; SCENES];
    let the_manager = manager();
    let mut n = 0;
    let is_client = is_client_key(id);
    if is_client {
        if !c_api::has_client_key_handler() {
            return;
        }
    } else if !c_api::has_key_handler() {
        return;
    }
    // A stop takes the first abortable scene: not another slot's. A live stream's shot (X4's cinematic mode) is never
    // masked: a client that joined during the stream does not know who started it, and what a stop ends is every
    // client's alike.
    if i64::from(id) == i64::from(input_action::proposed::STOP_CUTSCENE)
        || i64::from(id) == i64::from(input_action::proposed::MAP)
    {
        for e in &STATE.scenes {
            let scene_cutscene = e.cutscene.get();
            if e.used.get() == 0
                || e.owner.get() == 0
                || e.owner.get() == slot
                || !listed(the_manager, cutscene_manager::CUTSCENES, scene_cutscene, e.id.get())
                || scene_cutscene
                    .offset(cutscene::CINEMATIC)
                    .read::<u8>()
                    .is_none_or(|cinematic| cinematic != 0)
                || scene_cutscene
                    .offset(cutscene::ABORTABLE)
                    .read::<u8>()
                    .is_none_or(|abortable| abortable == 0)
            {
                continue;
            }
            scene_cutscene.offset(cutscene::ABORTABLE).store_plain::<u8>(0);
            masked[n] = scene_cutscene;
            n += 1;
        }
    }
    let foreign = slot != c_api::own_slot();
    STATE.key_foreign_now.set(i32::from(foreign));
    if is_client {
        c_api::client_key(id);
    } else {
        c_api::key(id);
    }
    STATE.key_foreign_now.set(0);
    for scene_cutscene in &masked[..n] {
        scene_cutscene.offset(cutscene::ABORTABLE).store_plain::<u8>(1);
    }
    STATE.key_applied.fetch_add(1, SeqCst);
    if foreign {
        STATE.key_foreign.fetch_add(1, SeqCst);
    }
    if n != 0 {
        STATE.key_masked.fetch_add(n as i64, SeqCst);
    }
}
