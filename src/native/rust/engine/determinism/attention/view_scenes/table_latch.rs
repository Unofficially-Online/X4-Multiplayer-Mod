//! The table of scenes, kept at every latch: who holds which scene, in slot order (C's view_scenes/table.h).
use core::sync::atomic::{Ordering, fence};

use x4::Address;
use x4::data::{component, physics_scene, physics_system};

use super::c_api::{self, VIEW_POINTS_MAX};
use super::state::STATE;
use super::types::*;
use super::{anchors_set, scenes_arm};
use crate::perf::sector_owner::left_out;

/// Forget which entry served each view point (C's vsc_view_forget).
pub fn views_forget() {
    STATE.view_entry.fill(-1);
    STATE.view_id.fill(0);
}

/// Whether `object` is still the object of runtime ID `id` (its slot not reused) (C's vsc_read_ok).
pub fn object_read_ok(object: Address, id: u64) -> bool {
    !object.is_null() && object.offset(component::RUNTIME_ID.offset).read::<u64>() == Some(id)
}

/// The latched view points to walk: C's `i < view_count && i < VIEW_MAX`.
pub fn points_count() -> usize {
    (c_api::view_count() as usize).min(VIEW_POINTS_MAX)
}

/// View point `i` and whether it is still the object latched (C's vsc_read_ok(x4_component_pointer(..), id)).
pub fn point_read(i: usize) -> Option<Address> {
    let point = c_api::view_point(i as u32);
    object_read_ok(point, c_api::view_id(i as u32)).then_some(point)
}

/// Whoever holds a scene, view point 1 first (C's vsc_holders): the view points, and behind them the players whose view this PC
/// leaves out (`perf/sector_owner/left_out`).
pub struct Holders {
    /// The object and its runtime ID.
    all: [(Address, u64); VIEW_POINTS_MAX],
    /// How many there are.
    pub count: usize,
}

impl Holders {
    /// The one at the place `i`.
    pub fn point(&self, i: usize) -> Address {
        self.all[i].0
    }

    /// Its runtime ID.
    pub fn id(&self, i: usize) -> u64 {
        self.all[i].1
    }

    /// The one at the place `i`, if it is still the object it was.
    pub fn read(&self, i: usize) -> Option<Address> {
        object_read_ok(self.point(i), self.id(i)).then_some(self.point(i))
    }
}

/// All who hold a scene now. None without a view point: the first one here is always view point 1.
pub fn holders() -> Holders {
    let mut all = [(Address::NULL, 0); VIEW_POINTS_MAX];
    let mut count = points_count();
    for (i, own) in all.iter_mut().enumerate().take(count) {
        *own = (c_api::view_point(i as u32), c_api::view_id(i as u32));
    }
    let views = count;
    while count != 0 && count < VIEW_POINTS_MAX {
        let point = left_out::point(count - views);
        let Some(id) =
            (!point.is_null()).then(|| point.offset(component::RUNTIME_ID.offset).read::<u64>()).flatten()
        else {
            break;
        };
        all[count] = (point, id);
        count += 1;
    }
    Holders { all, count }
}

/// The entry that served the holder `id` at the last latch. By its ID: a view left out moves the later ones up (C's
/// vsc_entry_was).
fn entry_was(id: u64) -> Option<usize> {
    let is_own =
        |&i: &usize| STATE.view_id.at(i) == id && (0..ENTRIES as i32).contains(&STATE.view_entry.at(i));
    (0..VIEW_POINTS_MAX).filter(|_| id != 0).find(is_own).map(|i| STATE.view_entry.at(i) as usize)
}

/// No body left in a scene: its PhysicsSystem counts none and has none in its active list; unreadable is not
/// empty (C's vsc_empty).
pub fn scene_empty(scene: Address) -> bool {
    if scene.is_null() {
        return false;
    }
    let Some(system) = scene.offset(physics_scene::proposed::SYSTEM).read::<Address>() else { return false };
    if system.is_null() {
        return false;
    }
    let Some(count) = system.offset(physics_system::BODY_COUNT).read::<u32>() else { return false };
    let Some(active) = system.offset(physics_system::proposed::ACTIVE_BODIES).read::<u64>() else {
        return false;
    };
    count == 0 && active == 0
}

/// How free an entry is: 0 held, waiting or no scene; 1 free (never used or the grace over); 2 free early
/// (released and empty) (C's vsc_free).
pub fn entry_free(entry: &Entry, tick: u64) -> i32 {
    if !entry.sector.get().is_null() || entry.scene.get().is_null() {
        return 0;
    }
    let released = entry.released.get();
    if released == 0 || tick >= released.wrapping_add(GRACE_TICKS) {
        return 1;
    }
    if scene_empty(entry.scene.get()) { 2 } else { 0 }
}

/// The scene for `sector`: the one that still rests from it, for what stands there is in it and does not ask
/// again (3); else the first that is free (B first) and how; while the PCs share the sectors out only one with nothing in it
/// (`left_out::may_take`) (C's vsc_first_free).
pub fn first_free(sector: Address, tick: u64) -> Option<(&'static Entry, i32)> {
    if STATE.spare_on.is_set()
        && !sector.is_null()
        && let Some(entry) = STATE.entries.iter().find(|entry| {
            !entry.scene.get().is_null()
                && entry.sector.get().is_null()
                && entry.released.get() != 0
                && entry.left.get() == sector
        })
    {
        return Some((entry, 3));
    }
    let is_empty = |entry: &Entry| entry.released.get() == 0 || scene_empty(entry.scene.get());
    let free = STATE.entries.iter().map(|entry| (entry, entry_free(entry, tick)));
    free.filter(|&(_, free)| free != 0).find(|&(entry, _)| left_out::may_take(is_empty(entry)))
}

/// When `first_free` has none and no more can be made: the first that is free, whatever still stands in it (C's
/// vsc_last_free).
pub fn last_free(tick: u64) -> Option<(&'static Entry, i32)> {
    let found =
        STATE.entries.iter().map(|entry| (entry, entry_free(entry, tick))).find(|&(_, free)| free != 0);
    if found.is_some() {
        left_out::taken_full();
    }
    found
}

/// Give `entry` to view point `view` (at `point`) for `sector`: the sector is published last (C's assignment with
/// MemoryBarrier).
pub fn entry_assign(entry: &Entry, point: Address, view: u32, sector: Address) {
    entry.point.set(point);
    entry.view.set(view);
    entry.released.set(0);
    fence(Ordering::SeqCst);
    entry.sector.set(sector);
}

/// Whether some table entry serves `sector`.
fn sector_held(sector: Address) -> bool {
    STATE.entries.iter().any(|entry| entry.sector.get() == sector)
}

/// A suit can lose its parent a frame before the ship takes its place. Only an unpinned
/// home scene may supply the missing sector during that gap.
fn use_anchor(home: Address, latch: bool, scene: Address, pinned: Address) -> bool {
    home.is_null() && latch && !scene.is_null() && pinned.is_null()
}

/// Resolve the sector held by the home scene while its walking owner is between parents.
pub fn home_sector(home: Address) -> Address {
    let a = &STATE.a;
    let scene = a.scene.get();
    if !use_anchor(home, STATE.anchor_latch.is_set(), scene, a.sector.get()) {
        return home;
    }
    match scene.offset(physics_scene::proposed::ANCHOR).read::<Address>() {
        Some(zone) => c_api::ancestor(zone, SECTOR),
        None => Address::NULL,
    }
}

/// The table for this frame, from all who hold a scene (`holders`); `home` is view point 1's sector, A's
/// (C's vsc_latch_home).
pub fn table_latch(tick: u64, home: Address) {
    let home = home_sector(home);
    STATE.arrival_room.set(Address::NULL); // the arrival is the latched view point's from here (arrival_note)
    let holders = holders();
    let count = holders.count;
    let mut sectors = [Address::NULL; VIEW_POINTS_MAX];
    let mut own = [Address::NULL; VIEW_POINTS_MAX];
    let mut lies_in = [Address::NULL; VIEW_POINTS_MAX];
    for entry in &STATE.entries {
        entry.point.set(Address::NULL);
    }
    STATE.a.point.set(Address::NULL);
    let a = &STATE.a;
    // 'latch': view point 1 left A's anchor sector and another view point stays there, or what is in A has to: A is pinned to it
    // first.
    if STATE.anchor_latch.is_set()
        && !a.scene.get().is_null()
        && a.sector.get().is_null()
        && !home.is_null()
        && anchors_set::a_pin_from(a.scene.get(), home)
    {
        STATE.pins_latch.bump();
    }
    // View point 1's sector is X4's own A's, unless the table holds it or A is pinned to another sector.
    let mut home_native = !home.is_null();
    if !home.is_null() && sector_held(home) {
        home_native = false;
    }
    if !a.sector.get().is_null() && a.sector.get() != home {
        home_native = false;
    }
    // Who still holds a scene: the first view point in slot order; the others in a held sector need nothing.
    for i in 0..count {
        sectors[i] = if i == 0 {
            home
        } else {
            holders.read(i).map_or(Address::NULL, |point| c_api::ancestor(point, SECTOR))
        };
        lies_in[i] = sectors[i];
        // A's, pinned.
        if !sectors[i].is_null() && !a.sector.get().is_null() && sectors[i] == a.sector.get() {
            if a.point.get().is_null() {
                a.point.set(holders.point(i));
                a.view.set(i as u32);
            }
            sectors[i] = Address::NULL;
        }
        if home_native && sectors[i] == home {
            sectors[i] = Address::NULL;
        }
        own[i] = sectors[i];
        if sectors[i].is_null() {
            continue;
        }
        if let Some((k, entry)) =
            STATE.entries.iter().enumerate().find(|(_, entry)| entry.sector.get() == sectors[i])
        {
            if entry.point.get().is_null() {
                entry.point.set(holders.point(i));
                entry.view.set(i as u32);
                if i == 0 && STATE.view_entry.at(0) != k as i32 {
                    STATE.keeps.bump();
                }
            }
            sectors[i] = Address::NULL;
        }
    }
    // A goes back to X4 when nobody is left in its sector, or when view point 1 is in it again. While the PCs share the
    // sectors out it rests there first until it is empty (`left_out::rests`).
    if !a.sector.get().is_null()
        && (a.sector.get() == home
            || (a.point.get().is_null() && !left_out::rests(scene_empty(a.scene.get()))))
    {
        a.sector.set(Address::NULL);
        a.point.set(Address::NULL);
        STATE.unpins.bump();
    }
    // A view point whose old sector's scene nobody holds and whose new sector has none: the scene goes with it, unless
    // it rests where it is (`left_out::rests`): then it is given back below and the new sector gets one of its own.
    for i in 1..count {
        let Some(k) = entry_was(holders.id(i)).filter(|_| !sectors[i].is_null()) else { continue };
        let entry = &STATE.entries[k];
        if entry.sector.get().is_null() || !entry.point.get().is_null() {
            continue;
        }
        if sector_held(sectors[i]) || left_out::rests(scene_empty(entry.scene.get())) {
            continue;
        }
        entry_assign(entry, holders.point(i), i as u32, sectors[i]);
        STATE.follows.bump();
    }
    // Nobody in it any more: back to the pool once empty, after the grace at the latest.
    for entry in &STATE.entries {
        if !entry.sector.get().is_null() && entry.point.get().is_null() {
            entry.left.set(entry.sector.get());
            entry.sector.set(Address::NULL);
            entry.released.set(tick);
            STATE.releases.bump();
        }
    }
    // New sectors, in slot order, to the first free scene (B first).
    STATE.blocked_now.set(0);
    for i in 0..count {
        if sectors[i].is_null() || sector_held(sectors[i]) {
            continue;
        }
        let found = first_free(sectors[i], tick)
            .or_else(|| scenes_arm::scene_grow().map(|entry| (entry, 0)))
            .or_else(|| last_free(tick));
        let Some((entry, free)) = found else {
            STATE.blocked_now.bump();
            continue;
        };
        if free == 2 {
            STATE.early.bump();
        }
        if free == 3 {
            STATE.returns.bump();
        }
        entry_assign(entry, holders.point(i), i as u32, sectors[i]);
        STATE.assigns.bump();
    }
    if STATE.blocked_now.get() != 0 {
        STATE.blocked_ticks.bump();
    }
    // One stays free for who arrives inside a step (scene_resolve::lazy_scene).
    if first_free(Address::NULL, tick).is_none() {
        let _ = scenes_arm::scene_grow();
    }
    views_forget();
    for (i, &sector) in own.iter().enumerate().take(count).filter(|&(i, _)| !lies_in[i].is_null()) {
        // In A's sector, X4's own or pinned; or in one the table holds, or has no scene for.
        let mut scene = if sector.is_null() { a.scene.get() } else { Address::NULL };
        let held = STATE.entries.iter().position(|entry| !sector.is_null() && entry.sector.get() == sector);
        if let Some(k) = held {
            STATE.view_entry.set_at(i, k as i32);
            STATE.view_id.set_at(i, holders.id(i));
            scene = STATE.entries[k].scene.get();
        }
        left_out::holds(i, holders.point(i), scene, i >= points_count());
    }
    left_out::resting(resting());
}

/// How many scenes no player is in the sector of still have something in them: a number for the log (C's vsc_resting).
fn resting() -> u64 {
    let is_left = |entry: &Entry| entry.point.get().is_null() && !scene_empty(entry.scene.get());
    let of_table = STATE.entries.iter().filter(|entry| entry.released.get() != 0 && is_left(entry)).count();
    of_table as u64 + u64::from(!STATE.a.sector.get().is_null() && is_left(&STATE.a))
}

/// The table at the frame's latch, from region_camera's view point 1 sector (C's vsc_latch).
pub fn latch(tick: u64) {
    table_latch(tick, c_api::view_sector());
}

/// The frame: the scenes made once, then the table and the anchors (C's vsc_frame); false when making failed.
pub fn frame_latch(tick: u64) -> bool {
    if !STATE.created.is_set() {
        if !scenes_arm::scenes_arm() {
            return false;
        }
        STATE.active.swap(1, Ordering::SeqCst);
        anchors_set::rides_latch(c_api::join_tick_base() != 0);
    }
    latch(tick);
    anchors_set::anchors_set();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Use a held zone only in the gap between the suit and its replacement ship.
    #[test]
    fn only_an_unpinned_scene_can_bridge_a_missing_home() {
        let none = Address::NULL;
        let scene = Address::new(8);
        let sector = Address::new(16);
        assert!(use_anchor(none, true, scene, none));
        assert!(!use_anchor(sector, true, scene, none));
        assert!(!use_anchor(none, true, scene, sector));
        assert!(!use_anchor(none, true, none, none));
        assert!(!use_anchor(none, false, scene, none));
    }
}
