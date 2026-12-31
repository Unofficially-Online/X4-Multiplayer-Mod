//! Slot 943's answer: which physics scene a zone's sector is in, from the table, pinned A, lazy table scenes, then
//! X4's own answer (C's view_scenes/answer.h). Called by X4 on any thread.
use core::sync::atomic::Ordering;

use x4::Address;

use super::anchors_set::{a_home_set, a_pin_from, anchor_set};
use super::state::STATE;
use super::table_latch::{entry_assign, first_free, holders, last_free, point_read};
use super::types::*;
use super::{asks_log, c_api};
use crate::perf::sector_owner::rides;

/// Whose slot-943 answer: Zone's or Highway's.
#[derive(Clone, Copy)]
pub enum Asker {
    /// U::Zone.
    Zone,
    /// U::Highway.
    Highway,
}

/// A is pinned elsewhere and X4 answers A for this sector: a table scene now, if a latched view point is in it and
/// a scene is free; never in a client's own presentation scope (C's vsc_lazy_scene).
pub fn lazy_scene(sector: Address) -> Address {
    // No latched view point there: a teleport's arrival in the sector (character_set::arrival_note) takes its
    // place until the next latch.
    if c_api::presentation_open() != 0 {
        return Address::NULL;
    }
    // The first who is there decides: a free entry, or none.
    let holders = holders();
    let mut found = (0..holders.count)
        .find(|&i| holders.read(i).is_some_and(|point| c_api::ancestor(point, SECTOR) == sector))
        .map(|i| (holders.point(i), i as u32));
    let room = STATE.arrival_room.get();
    let arrival = found.is_none() && !room.is_null() && c_api::ancestor(room, SECTOR) == sector;
    if arrival {
        found = Some((room, STATE.arrival_view.get()));
    }
    let Some((point, view)) = found else { return Address::NULL };
    let tick = c_api::issued_tick();
    let Some((entry, free)) = first_free(sector, tick).or_else(|| last_free(tick)) else {
        return Address::NULL;
    };
    entry_assign(entry, point, view, sector);
    STATE.lazy.bump();
    STATE.assigns.bump();
    if free == 3 {
        STATE.returns.bump();
    }
    if arrival {
        STATE.arrival_made.bump();
    }
    anchor_set(entry);
    entry.scene.get()
}

/// 'latch', A not pinned, X4 answers A for view point 1's new sector while A's anchor is still where another view
/// point stays: A pinned there; nobody stays: A moved to view point 1's zone now (C's vsc_a_pin_ask).
fn a_pin_ask(sector: Address) -> bool {
    let a = &STATE.a;
    if !STATE.anchor_latch.is_set()
        || !a.sector.get().is_null()
        || a.scene.get().is_null()
        || sector.is_null()
        || c_api::presentation_open() != 0
        || c_api::view_count() == 0
    {
        return false;
    }
    let Some(first) = point_read(0) else { return false };
    if c_api::ancestor(first, SECTOR) != sector {
        return false;
    }
    if a_pin_from(a.scene.get(), sector) {
        STATE.pins_ask.bump();
        return true;
    }
    // Nobody stays where A is anchored: A goes to view point 1's new zone before the body asked for is made.
    let now = a.scene.get().offset(x4::data::physics_scene::proposed::ANCHOR).load_plain::<Address>();
    if !now.is_null() && c_api::ancestor(now, SECTOR) != sector {
        a_home_set(c_api::view_point(0), &STATE.anchor_ask);
    }
    false
}

/// X4's answer for a zone of `sector` as it would be outside the slot scope it was asked in (C's vsc_unscoped).
fn unscoped(zone: Address, sector: Address, scene: Address) -> Address {
    let a = &STATE.a;
    if c_api::scope_slot() < 2 || sector.is_null() || a.scene.get().is_null() || c_api::view_count() == 0 {
        return scene;
    }
    let Some(first) = point_read(0) else { return scene };
    if super::table_latch::home_sector(c_api::ancestor(first, SECTOR)) == sector {
        if scene != a.scene.get() {
            STATE.scoped_home.bump();
            asks_log::ask_log(zone, sector, scene, true);
        }
        return a.scene.get();
    }
    if scene == a.scene.get() {
        STATE.scoped_other.bump();
        asks_log::ask_log(zone, sector, scene, false);
        return Address::NULL;
    }
    scene
}

/// X4LS_SCENE_A_KEEP: while A is not pinned, A's anchor sector with a latched view point still in it keeps A, so the
/// latch pins A there and its bodies (a station's floor) stay with it; never in a presentation scope (C's twin).
pub fn a_keeps_sector(sector: Address) -> bool {
    let a = &STATE.a;
    if !STATE.a_keep_on.is_set()
        || sector.is_null()
        || a.scene.get().is_null()
        || !a.sector.get().is_null()
        || c_api::presentation_open() != 0
    {
        return false;
    }
    let now = a.scene.get().offset(x4::data::physics_scene::proposed::ANCHOR).load_plain::<Address>();
    if now.is_null() || c_api::ancestor(now, SECTOR) != sector {
        return false;
    }
    let holders = holders();
    (0..holders.count).filter_map(|i| holders.read(i)).any(|point| c_api::ancestor(point, SECTOR) == sector)
}

/// X4's own slot-943 answer, or the test's replacement.
fn native_answer(asker: Asker, zone: Address) -> Address {
    match asker {
        Asker::Zone => c_api::zone_scene_native(zone),
        Asker::Highway => c_api::highway_scene_native(zone),
    }
}

/// Slot 943: the table, pinned A, then X4's answer; X4's B the table does not hold is no scene, and X4's A while A
/// is pinned elsewhere is a table scene made now, or none (C's vsc_answer).
pub fn scene_resolve(asker: Asker, zone: Address) -> Address {
    if STATE.active.load(Ordering::SeqCst) == 0 {
        return native_answer(asker, zone);
    }
    if matches!(asker, Asker::Highway)
        && let Some(scene) = rides::answer(zone, || native_answer(asker, zone))
    {
        return scene;
    }
    let sector = c_api::ancestor(zone, SECTOR);
    if !sector.is_null()
        && let Some(entry) = STATE.entries.iter().find(|entry| entry.sector.get() == sector)
    {
        return entry.scene.get();
    }
    let pinned = STATE.a.sector.get();
    if !sector.is_null() && pinned == sector {
        return STATE.a.scene.get();
    }
    let scene = unscoped(zone, sector, native_answer(asker, zone));
    // No scene from X4, or its B, for a sector the table does not hold yet: a table scene now when a view point is
    // in it, else none.
    if scene.is_null() || scene == STATE.entries[0].scene.get() {
        if a_keeps_sector(sector) {
            STATE.a_keeps.bump();
            return STATE.a.scene.get();
        }
        let made = if sector.is_null() { Address::NULL } else { lazy_scene(sector) };
        if !made.is_null() {
            if scene.is_null() {
                STATE.lazy_none.bump();
            } else {
                STATE.lazy_b.bump();
            }
        }
        return made;
    }
    let a_scene = STATE.a.scene.get();
    if pinned.is_null() && scene == a_scene && a_pin_ask(sector) {
        return lazy_scene(sector);
    }
    if !pinned.is_null() && scene == a_scene {
        return if sector.is_null() { Address::NULL } else { lazy_scene(sector) };
    }
    scene
}

/// The scene slot 943 answers for a zone, without changing the table: the table, pinned A, X4's own A or nothing
/// (C's vsc_scene_of).
pub fn scene_of(zone: Address) -> Address {
    let sector = if zone.is_null() { Address::NULL } else { c_api::ancestor(zone, SECTOR) };
    if sector.is_null() {
        return rides::scene(zone);
    }
    if let Some(entry) = STATE.entries.iter().find(|entry| entry.sector.get() == sector) {
        return entry.scene.get();
    }
    let a = &STATE.a;
    if !a.sector.get().is_null() {
        return if a.sector.get() == sector { a.scene.get() } else { Address::NULL };
    }
    let scene = unscoped(zone, sector, c_api::zone_scene_native(zone));
    if !scene.is_null() && scene == a.scene.get() {
        return scene;
    }
    // X4LS_SCENE_A_KEEP: what slot 943 answers there now.
    if a_keeps_sector(sector) { a.scene.get() } else { Address::NULL }
}
