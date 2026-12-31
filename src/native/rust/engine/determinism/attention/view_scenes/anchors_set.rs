//! The scenes' anchors: X4's anchor call for every held scene, A's pin, and the latch hooks of view_points
//! (C's view_scenes/anchor.h).
use core::sync::atomic::Ordering;

use x4::Address;
use x4::c::Word;
use x4::data::physics_scene;

use super::c_api;
use super::state::STATE;
use super::table_latch::{self, entry_assign, holders, point_read, points_count};
use super::types::*;
use crate::perf::sector_owner::{left_out, rides};

/// The scene's anchor zone, read as C's volatile load of scene+0x40.
fn anchor_of(scene: Address) -> Address {
    scene.offset(physics_scene::proposed::ANCHOR).load_plain::<Address>()
}

/// X4's anchor call for one held scene when its view point's zone is not the anchor any more; the zone is held
/// across the call as X4's camera does (C's vsc_anchor).
pub fn anchor_set(entry: &Entry) {
    let scene = entry.scene.get();
    let zone = c_api::ancestor(entry.point.get(), ZONE);
    if scene.is_null() || zone.is_null() {
        return;
    }
    let now = anchor_of(scene);
    if now == zone {
        return;
    }
    let rebase = u8::from(!now.is_null() && c_api::ancestor(now, CLUSTER) == c_api::ancestor(zone, CLUSTER));
    // The scene takes its own reference, so this one is never the last.
    c_api::zone_hold(zone);
    let mut held = zone;
    c_api::scene_anchor(scene, &mut held, rebase);
    if c_api::zone_release(zone) == 0 {
        c_api::region_camera_fail(x4::CText::of(c"scene_anchor_ref"));
    }
    STATE.moves.bump();
    STATE.rebases.set(STATE.rebases.get().wrapping_add(u64::from(rebase)));
}

/// A is about to go to sector `next`: when another who holds a scene is still in A's anchor sector (which the
/// table does not hold), A is pinned to it instead (C's vsc_a_pin_from). With nobody there it is pinned, too, while the sector is
/// another PC's and something stands in A (`left_out::home_rests`): held by nobody, until it is empty.
pub fn a_pin_from(scene: Address, next: Address) -> bool {
    let now = anchor_of(scene);
    let was = if now.is_null() { Address::NULL } else { c_api::ancestor(now, SECTOR) };
    if was.is_null() {
        return false;
    }
    let tabled = STATE.entries.iter().any(|entry| entry.sector.get() == was);
    if next.is_null() || was == next || tabled {
        return false;
    }
    let holders = holders();
    for i in 1..holders.count {
        let Some(point) = holders.read(i) else { continue };
        if c_api::ancestor(point, SECTOR) != was {
            continue;
        }
        entry_assign(&STATE.a, point, i as u32, was);
        STATE.pins.bump();
        return true;
    }
    if left_out::home_rests(was, table_latch::scene_empty(scene)) {
        entry_assign(&STATE.a, Address::NULL, 0, was);
        STATE.pins.bump();
        return true;
    }
    false
}

/// A pinned by the sector of `zone` (C's vsc_a_pin).
fn a_pin(scene: Address, zone: Address) -> bool {
    let sector = if zone.is_null() { Address::NULL } else { c_api::ancestor(zone, SECTOR) };
    let next = if zone.is_null() || !sector.is_null() { sector } else { rides::place_of(zone) };
    a_pin_from(scene, next)
}

/// A moved to view point 1's zone now (the 'latch' anchor), counting the move into `counter`.
pub fn a_home_set(point: Address, counter: &x4::Cell<u64>) {
    let home = Entry::empty();
    home.scene.set(STATE.a.scene.get());
    home.point.set(point);
    let moves = STATE.moves.get();
    anchor_set(&home);
    counter.set(counter.get().wrapping_add(STATE.moves.get().wrapping_sub(moves)));
}

/// The anchors of every held scene and pinned A; with 'latch' A at view point 1's zone while not pinned
/// (C's vsc_anchors).
pub fn anchors_set() {
    for entry in &STATE.entries {
        if !entry.sector.get().is_null() && !entry.point.get().is_null() {
            anchor_set(entry);
        }
    }
    let a = &STATE.a;
    if a.sector.get().is_null()
        && STATE.anchor_latch.is_set()
        && !a.scene.get().is_null()
        && c_api::view_count() != 0
        && let Some(first) = point_read(0)
    {
        let zone = c_api::ancestor(first, ZONE);
        if !zone.is_null() && !a_pin(a.scene.get(), zone) {
            a_home_set(first, &STATE.anchor_home);
        }
    }
    if !a.sector.get().is_null() && !a.point.get().is_null() {
        anchor_set(a);
    }
}

/// view_points' latch holds its refresh until the group is in (C's vsc_refresh_hold).
pub fn refresh_hold() -> bool {
    STATE.armed.is_set() && !STATE.installed.is_set() && c_api::join_tick_base() == 0
}

/// The super highways' scenes, for the view points just latched (C's vsc_rides_latch). Not once the world is going: the view
/// points go with it, so a highway with a scene seems left, and its ships would be walked while X4 frees them.
pub fn rides_latch(joins: bool) {
    if c_api::world_gone() != 0 {
        return;
    }
    let points: [Address; rides::RIDES] = core::array::from_fn(|i| {
        if i < points_count() { point_read(i).unwrap_or(Address::NULL) } else { Address::NULL }
    });
    let anchor = |scene, point| {
        let own = Entry::empty();
        own.scene.set(scene);
        own.point.set(point);
        anchor_set(&own);
    };
    rides::latch(&points, joins, anchor);
}

/// view_points' latch, before its attention refresh: the table and the anchors for the view points just latched
/// (C's vsc_before_refresh).
pub fn before_refresh(tick: u64) {
    if !STATE.armed.is_set() || !STATE.created.is_set() || STATE.active.load(Ordering::SeqCst) == 0 {
        return;
    }
    // Before all else: who flies on a super highway is seen on every PC, whatever this PC's own player does.
    rides_latch(false);
    if c_api::view_count() == 0 {
        return;
    }
    let first = c_api::view_point(0);
    if first.is_null() || !table_latch::object_read_ok(first, c_api::view_id(0)) {
        return;
    }
    table_latch::table_latch(tick, c_api::ancestor(first, SECTOR));
    anchors_set();
    STATE.pre.bump();
}

/// A released scene can retain bodies. Read the zone only for an entry that owns this scene.
fn table_camera(entries: &[Entry], scene: Address, has_zone: impl Fn() -> bool) -> bool {
    entries.iter().any(|entry| entry.scene.get() == scene && has_zone())
}

/// Keep local camera changes out of latched scenes. In native mode A still honours a pin.
pub fn anchor_call(scene: Address, zone: Option<Word<Address>>, rebase: u8) {
    c_api::anchor_call_count();
    let a = &STATE.a;
    if STATE.active.load(Ordering::SeqCst) != 0
        && !scene.is_null()
        && let Some(zone_word) = zone
    {
        if scene == a.scene.get() && !zone_word.get().is_null() {
            if !a.sector.get().is_null() {
                STATE.anchor_skips.bump();
                return;
            }
            if STATE.anchor_latch.is_set() {
                STATE.anchor_camera.bump();
                return;
            }
            if a_pin(scene, zone_word.get()) {
                STATE.anchor_skips.bump();
                return;
            }
        } else if STATE.anchor_latch.is_set()
            && table_camera(&STATE.entries, scene, || !zone_word.get().is_null())
        {
            STATE.table_camera.bump();
            STATE.table_camera_tick.set(c_api::issued_tick());
            return;
        }
    }
    c_api::scene_anchor_through(scene, zone, rebase);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a managed scene can suppress a camera change, even after its sector is released.
    #[test]
    fn released_scene_still_owns_its_anchor() {
        let entries = [Entry::empty(), Entry::empty()];
        let scene = Address::new(8);
        entries[1].scene.set(scene);
        entries[1].sector.set(Address::new(16));
        assert!(table_camera(&entries, scene, || true));
        entries[1].sector.set(Address::NULL);
        entries[1].released.set(521);
        assert!(table_camera(&entries, scene, || true));
        assert!(!table_camera(&entries, scene, || false));
        assert!(!table_camera(&entries, Address::new(24), || panic!("foreign zone read")));
    }
}
