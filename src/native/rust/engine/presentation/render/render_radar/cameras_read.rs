//! Validate the published camera list and identify radar banks without changing them.
use x4::Address;

use super::types::{Bank, CHAIN_SHOWN, Camera, Table, View};
use super::{c_api, pins_verify, x4_needs as fact};

/// Sample the published bank before the universe, player camera and list count.
pub fn view() -> Option<View> {
    let bank = c_api::bank_index(fact::global(fact::BANK))?;
    if bank > 1 {
        return None;
    }
    let universe = c_api::pointer(fact::global(fact::UNIVERSE))?;
    if universe.is_null() {
        return None;
    }
    let player = c_api::pointer(universe.offset(fact::PLAYER))?;
    let count = c_api::word(universe.offset(fact::COUNT))? as usize;
    (count <= fact::MAX_CAMERAS).then_some(View { bank, universe, player, count })
}

/// Require the fixed-offset controller, its map and the radar behavior before sampling the focus.
pub fn camera(view: &View, index: usize) -> Option<Camera> {
    let object = c_api::pointer(fact::camera_at(view.universe, index))?;
    if object.is_null() || object == view.player {
        return None;
    }
    let controller = c_api::pointer(object.offset(fact::CONTROLLER))?;
    if pins_verify::vtable(controller) != fact::CONTROLLER_VT {
        return None;
    }
    let map = c_api::pointer(controller.offset(fact::MAP))?;
    if pins_verify::vtable(map) != fact::MAP_VT {
        return None;
    }
    let behavior = c_api::pointer(map.offset(fact::BEHAVIOR))?;
    if pins_verify::vtable(behavior) != fact::BEHAVIOR_VT {
        return None;
    }
    let focus = c_api::word(map.offset(fact::FOCUS))?;
    if focus == 0 {
        return None;
    }
    c_api::bump_found();
    c_api::set_index(index as u32);
    c_api::set_camera(object);
    c_api::set_holomap(map);
    c_api::set_focus(focus);
    Some(Camera { object, controller, map, focus })
}

/// Validate both keys and record the chain even on a draw with no ship displacement.
pub fn snapshot(camera: Address, bank: u32, bytes: &mut Bank) -> Option<Table> {
    let table = c_api::table_of(camera, bank)?;
    if !c_api::read_table(&table, bytes)
        || !c_api::key(bytes, 0).is_null()
        || c_api::key(bytes, 1) != table.anchor
    {
        return None;
    }
    c_api::set_anchor(table.anchor);
    c_api::set_anchor_vt(pins_verify::vtable(table.anchor));
    c_api::set_count(table.count);
    c_api::set_chain_n(0);
    for i in 1..table.count {
        if c_api::chain_n() >= CHAIN_SHOWN {
            break;
        }
        let key = c_api::key(bytes, i);
        // 1 is the map itself; the others name whose cockpit it hangs in.
        let id = if i > 1 { c_api::word(key.offset(fact::ID)).unwrap_or(0) } else { 0 };
        c_api::append_chain(pins_verify::vtable(key), id);
    }
    Some(table)
}

/// Recover the refill pose for entries the earlier display pass already changed.
pub fn original(camera: Address, table: &Table, bytes: &Bank) -> Bank {
    let mut original = [0; size_of::<Bank>()];
    let len = table.count as usize * fact::ENTRY;
    original[..len].copy_from_slice(&bytes[..len]);
    let mut n = 0;
    while n < c_api::other_open() {
        if c_api::other_camera(n) == camera && c_api::other_entries(n) == table.entries {
            c_api::bump_rehung();
            let mut i = 0;
            while i < c_api::other_count(n) && i < table.count {
                if i == 0 || i > c_api::other_first(n) {
                    c_api::restore_original(&mut original, n, i);
                }
                i += 1;
            }
        }
        n += 1;
    }
    original
}

/// Check both snapshots, extracting the original pose even after a nonfinite current pose.
pub fn finite(bytes: &Bank, original: &Bank, count: u32) -> bool {
    (0..count).all(|i| {
        let valid = c_api::finite(&c_api::entry(bytes, i));
        let old = c_api::entry(original, i);
        valid && c_api::finite(&old)
    })
}
