//! The arming, the code check and the stop (C's spawn_rng_arm, spawn_rng_owned and spawn_rng_restore): Generate's
//! and the station, god and ResourceArea entry words swapped for jumps to their thunk slots before the load.
use x4::data::{mass_traffic, resource_area, ship_generator};
use x4::{Ordering, gate};

use super::c_api;
use super::scope_set;
use super::state::STATE;
use super::types::{
    CALL_REL32, GOD_PROD_ENTRY_RVA, GOD_PROD_THUNK_SLOT, GOD_STATION_ENTRY_RVA, GOD_STATION_THUNK_SLOT,
    JMP_REL32, KEY, MT_THUNK_SLOT, OBSERVE, RESAREA_THUNK_SLOT, STATION_ENTRY_RVA, STATION_LOADOUT_ENTRY_RVA,
    STATION_LOADOUT_THUNK_SLOT, STATION_THUNK_SLOT, THUNK_SLOT,
};

/// gate.spawn_rng(mode): true when armed; an armed module answers whether it runs in this mode. A loading-UI
/// reload that reruns the configuration with the same mode is accepted.
pub fn arm(mode: i32) -> bool {
    let mode = if mode == KEY { KEY } else { OBSERVE };
    if STATE.armed.get() != 0 {
        return gate::active() && STATE.installed.get() != 0 && STATE.mode.get() == mode;
    }
    if !gate::active()
        || gate::boot_mode() == 0
        || gate::boot_phase() != 0
        || gate::tick() != 0
        || !gate::on_frame_thread()
        || !c_api::thunk_present()
        || !c_api::pins()
        || !c_api::thunk_slot_ready()
    {
        return false;
    }
    let Some((orig, patched)) = patch_word_for(ship_generator::function::GENERATE.rva, THUNK_SLOT, 5) else {
        return false;
    };
    STATE.original_word.set(orig);
    STATE.patched_word.set(patched);
    STATE.mode.set(mode);
    if !c_api::swap(orig, patched) {
        return false;
    }
    STATE.installed.set(1);
    if c_api::station_pins()
        && c_api::thunk_slot_ready_at(STATION_THUNK_SLOT)
        && c_api::thunk_slot_ready_at(STATION_LOADOUT_THUNK_SLOT)
        && c_api::thunk_slot_ready_at(GOD_PROD_THUNK_SLOT)
        && c_api::thunk_slot_ready_at(GOD_STATION_THUNK_SLOT)
        && let Some((st_orig, st_patched)) = patch_word_for(STATION_ENTRY_RVA, STATION_THUNK_SLOT, 5)
        && let Some((lo_orig, lo_patched)) =
            patch_word_for(STATION_LOADOUT_ENTRY_RVA, STATION_LOADOUT_THUNK_SLOT, 7)
        && let Some((gp_orig, gp_patched)) = patch_word_for(GOD_PROD_ENTRY_RVA, GOD_PROD_THUNK_SLOT, 7)
        && let Some((gs_orig, gs_patched)) = patch_word_for(GOD_STATION_ENTRY_RVA, GOD_STATION_THUNK_SLOT, 7)
    {
        STATE.station_original_word.set(st_orig);
        STATE.station_patched_word.set(st_patched);
        STATE.station_loadout_original_word.set(lo_orig);
        STATE.station_loadout_patched_word.set(lo_patched);
        STATE.god_prod_original_word.set(gp_orig);
        STATE.god_prod_patched_word.set(gp_patched);
        STATE.god_station_original_word.set(gs_orig);
        STATE.god_station_patched_word.set(gs_patched);
        let entries = [
            (STATION_ENTRY_RVA, st_orig, st_patched),
            (STATION_LOADOUT_ENTRY_RVA, lo_orig, lo_patched),
            (GOD_PROD_ENTRY_RVA, gp_orig, gp_patched),
            (GOD_STATION_ENTRY_RVA, gs_orig, gs_patched),
        ];
        let mut done = 0usize;
        while done < entries.len() && c_api::swap_at(entries[done].0, entries[done].1, entries[done].2) {
            done += 1;
        }
        if done == entries.len() {
            STATE.station_installed.set(1);
        } else {
            while done > 0 {
                done -= 1;
                let _ = c_api::swap_at(entries[done].0, entries[done].2, entries[done].1);
            }
        }
    }
    let resarea_rva = resource_area::proposed::function::CONSTRUCT.rva;
    if c_api::resarea_pins()
        && c_api::thunk_slot_ready_at(RESAREA_THUNK_SLOT)
        && let Some((ra_orig, ra_patched)) = patch_word_for(resarea_rva, RESAREA_THUNK_SLOT, 5)
    {
        STATE.resarea_original_word.set(ra_orig);
        STATE.resarea_patched_word.set(ra_patched);
        if c_api::swap_at(resarea_rva, ra_orig, ra_patched) {
            STATE.resarea_installed.set(1);
        }
    }
    let mt_move_rva = mass_traffic::proposed::site::MAKE_REAL_CALL_MOVE_SITE.rva;
    let mt_direct_rva = mass_traffic::proposed::site::MAKE_REAL_CALL_DIRECT_SITE.rva;
    if c_api::mt_pins()
        && c_api::thunk_slot_ready_at(MT_THUNK_SLOT)
        && let Some((m_orig, m_patched)) = patch_call_word_for(mt_move_rva, MT_THUNK_SLOT)
        && let Some((d_orig, d_patched)) = patch_call_word_for(mt_direct_rva, MT_THUNK_SLOT)
    {
        STATE.mt_move_original_word.set(m_orig);
        STATE.mt_move_patched_word.set(m_patched);
        STATE.mt_direct_original_word.set(d_orig);
        STATE.mt_direct_patched_word.set(d_patched);
        scope_set::mt_ord_reset();
        if c_api::swap_at(mt_move_rva, m_orig, m_patched) {
            if c_api::swap_at(mt_direct_rva, d_orig, d_patched) {
                STATE.mt_installed.set(1);
            } else {
                let _ = c_api::swap_at(mt_move_rva, m_patched, m_orig);
            }
        }
    }
    STATE.armed.set(1);
    STATE.active.store(1, Ordering::SeqCst);
    true
}

/// Build the original and patched 8-byte entry words (`e9 rel32`, padded with `0xcc` up to `pad_to`) for `rva`.
fn patch_word_for(rva: u32, slot: u32, pad_to: usize) -> Option<(u64, u64)> {
    let at = x4::image::address(rva);
    let target = if slot == THUNK_SLOT { c_api::thunk_target() } else { c_api::thunk_target_at(slot) };
    let distance = (target.value() as i64).wrapping_sub(at.offset(5).value() as i64);
    let rel = i32::try_from(distance).ok()?;
    let original = at.load_plain::<u64>();
    let mut bytes = original.to_le_bytes();
    bytes[0] = JMP_REL32;
    bytes[1..5].copy_from_slice(&rel.to_le_bytes());
    for byte in bytes.iter_mut().take(pad_to.min(8)).skip(5) {
        *byte = 0xcc;
    }
    Some((original, u64::from_le_bytes(bytes)))
}

/// Build the original and patched 8-byte call-site words (`e8 rel32` to `thunk + slot`) for `rva`.
fn patch_call_word_for(rva: u32, slot: u32) -> Option<(u64, u64)> {
    let at = x4::image::address(rva);
    let target = c_api::thunk_jump_at(slot);
    let distance = (target.value() as i64).wrapping_sub(at.offset(5).value() as i64);
    let rel = i32::try_from(distance).ok()?;
    let original = at.load_plain::<u64>();
    let mut bytes = original.to_le_bytes();
    bytes[0] = CALL_REL32;
    bytes[1..5].copy_from_slice(&rel.to_le_bytes());
    Some((original, u64::from_le_bytes(bytes)))
}

/// Not installed, or every installed entry still holds our word (the gate's code check).
pub fn owned() -> bool {
    if STATE.installed.get() != 0
        && x4::image::address(ship_generator::function::GENERATE.rva).load_plain::<u64>()
            != STATE.patched_word.get()
    {
        return false;
    }
    if STATE.station_installed.get() != 0
        && (x4::image::address(STATION_ENTRY_RVA).load_plain::<u64>() != STATE.station_patched_word.get()
            || x4::image::address(STATION_LOADOUT_ENTRY_RVA).load_plain::<u64>()
                != STATE.station_loadout_patched_word.get()
            || x4::image::address(GOD_PROD_ENTRY_RVA).load_plain::<u64>()
                != STATE.god_prod_patched_word.get()
            || x4::image::address(GOD_STATION_ENTRY_RVA).load_plain::<u64>()
                != STATE.god_station_patched_word.get())
    {
        return false;
    }
    if STATE.resarea_installed.get() != 0
        && x4::image::address(resource_area::proposed::function::CONSTRUCT.rva).load_plain::<u64>()
            != STATE.resarea_patched_word.get()
    {
        return false;
    }
    if STATE.mt_installed.get() != 0
        && (x4::image::address(mass_traffic::proposed::site::MAKE_REAL_CALL_MOVE_SITE.rva)
            .load_plain::<u64>()
            != STATE.mt_move_patched_word.get()
            || x4::image::address(mass_traffic::proposed::site::MAKE_REAL_CALL_DIRECT_SITE.rva)
                .load_plain::<u64>()
                != STATE.mt_direct_patched_word.get())
    {
        return false;
    }
    true
}

/// At the stop: no new scopes, X4's entry words back.
pub fn restore() {
    if STATE.armed.get() == 0 {
        return;
    }
    STATE.active.store(0, Ordering::SeqCst);
    if STATE.station_installed.get() != 0 {
        let god_station_ok = c_api::swap_at(
            GOD_STATION_ENTRY_RVA,
            STATE.god_station_patched_word.get(),
            STATE.god_station_original_word.get(),
        );
        let god_prod_ok = c_api::swap_at(
            GOD_PROD_ENTRY_RVA,
            STATE.god_prod_patched_word.get(),
            STATE.god_prod_original_word.get(),
        );
        let loadout_ok = c_api::swap_at(
            STATION_LOADOUT_ENTRY_RVA,
            STATE.station_loadout_patched_word.get(),
            STATE.station_loadout_original_word.get(),
        );
        let station_ok = c_api::swap_at(
            STATION_ENTRY_RVA,
            STATE.station_patched_word.get(),
            STATE.station_original_word.get(),
        );
        if god_station_ok && god_prod_ok && loadout_ok && station_ok {
            STATE.station_installed.set(0);
        }
    }
    if STATE.resarea_installed.get() != 0
        && c_api::swap_at(
            resource_area::proposed::function::CONSTRUCT.rva,
            STATE.resarea_patched_word.get(),
            STATE.resarea_original_word.get(),
        )
    {
        STATE.resarea_installed.set(0);
    }
    if STATE.mt_installed.get() != 0 {
        let move_ok = c_api::swap_at(
            mass_traffic::proposed::site::MAKE_REAL_CALL_MOVE_SITE.rva,
            STATE.mt_move_patched_word.get(),
            STATE.mt_move_original_word.get(),
        );
        let direct_ok = c_api::swap_at(
            mass_traffic::proposed::site::MAKE_REAL_CALL_DIRECT_SITE.rva,
            STATE.mt_direct_patched_word.get(),
            STATE.mt_direct_original_word.get(),
        );
        if move_ok && direct_ok {
            STATE.mt_installed.set(0);
        }
    }
    if STATE.installed.get() != 0 && c_api::swap(STATE.patched_word.get(), STATE.original_word.get()) {
        STATE.installed.set(0);
    }
    STATE.restored.set(i32::from(
        STATE.installed.get() == 0
            && STATE.station_installed.get() == 0
            && STATE.resarea_installed.get() == 0
            && STATE.mt_installed.get() == 0,
    ));
}
