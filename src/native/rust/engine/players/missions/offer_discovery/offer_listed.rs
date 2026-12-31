//! The hooked entry and X4's answer without changes (C: ofd_player, ofd_listed, ofd_dispatch, ofd_entry).
use x4::{Address, image, os};

use super::c_api;
use super::discovery_pass::owner;
use super::types::{
    ENTRY_PLACE, ENTRY_VALID, FLAG, IS_CLASS, MEMORY, MEMORY_HAS, PILOT_SLOTS, PLACE_CLASS, PLAYER, UNIVERSE,
};

/// Which slot's presentation asks now, or 0 in a simulation scope, canonical probe frame, or unbound slot.
pub(crate) fn presentation_viewer(
    scope_slot: u32,
    probe_frame: bool,
    present_open: bool,
    present_slot: u32,
    local_slot: u32,
) -> u32 {
    if scope_slot != 0 || probe_frame {
        return 0;
    }
    if present_open {
        return if (2..=PILOT_SLOTS).contains(&present_slot) { present_slot } else { 0 };
    }
    if (1..=PILOT_SLOTS).contains(&local_slot) { local_slot } else { 0 }
}

/// Whether `viewer` (0 canonical) may list an offer owned by `offer_owner` (0 unowned).
pub(crate) fn offer_visible_to(viewer: u32, offer_owner: u32) -> bool {
    viewer == 0 || offer_owner == 0 || offer_owner == viewer
}

/// Whose offer memory to read: slot `viewer`'s own player (`P_k`) for guests, else X4's universe player.
pub(crate) fn memory_player_for(viewer: u32, slot_player: Address, universe_player: Address) -> Address {
    if (2..=PILOT_SLOTS).contains(&viewer) && !slot_player.is_null() { slot_player } else { universe_player }
}

/// X4's player as the routine reads it: the universe's player; null when a read fails.
pub fn player() -> Address {
    let mut universe = Address::NULL;
    let mut player = Address::NULL;
    if !c_api::read_local(Address::new(image::p(UNIVERSE) as usize), &mut universe)
        || universe.is_null()
        || !c_api::read_local(universe.offset(PLAYER), &mut player)
    {
        return Address::NULL;
    }
    player
}

/// The place's class test passes, or the entry has no place (C reads the place, its vtable and IsClass; a failed
/// read there refuses the entry).
fn place_allows(entry: Address) -> bool {
    let mut place = Address::NULL;
    if !c_api::read_local(entry.offset(ENTRY_PLACE), &mut place) || place.is_null() {
        return true;
    }
    let mut vtable = Address::NULL;
    let mut is_class = Address::NULL;
    if !c_api::read_local(place, &mut vtable)
        || vtable.is_null()
        || !c_api::read_local(vtable.offset(IS_CLASS), &mut is_class)
        || is_class.is_null()
    {
        return false;
    }
    let mut flag: u8 = 0;
    if c_api::call_is_class(is_class, place, PLACE_CLASS) != 0
        && (!c_api::read_local(place.offset(FLAG), &mut flag) || flag == 0)
    {
        return false;
    }
    true
}

/// The player's offer memory has the entry's offer (C's memory vtable `has`; false when a read fails).
pub(super) fn remembered(player: Address, entry: Address) -> bool {
    let memory = player.offset(MEMORY);
    let mut vtable = Address::NULL;
    let mut has = Address::NULL;
    let mut id: u64 = 0;
    c_api::read_local(memory, &mut vtable)
        && !vtable.is_null()
        && c_api::read_local(vtable.offset(MEMORY_HAS), &mut has)
        && !has.is_null()
        && c_api::read_local(entry, &mut id)
        && c_api::call_has(has, memory, id) != 0
}

/// The routine's answer without its changes: X4's checks in X4's order, with this client's slot's own owner filter
/// and offer memory during local presentation.
pub(super) fn listed(entry: Address) -> u8 {
    let mut valid: u64 = 0;
    if entry.is_null() || !c_api::read_local(entry.offset(ENTRY_VALID), &mut valid) || valid == 0 {
        return 0;
    }
    let viewer = presentation_viewer(
        c_api::scope_slot(),
        c_api::probe_frame(),
        c_api::present_open(),
        c_api::present_slot(),
        c_api::local_slot(),
    );
    if viewer != 0 && !offer_visible_to(viewer, owner(entry)) {
        return 0;
    }
    if !place_allows(entry) {
        return 0;
    }
    if c_api::ancestor(entry) == 0 {
        return 0;
    }
    let slot_player =
        if (2..=PILOT_SLOTS).contains(&viewer) { c_api::slot_player(viewer) } else { Address::NULL };
    let player = memory_player_for(viewer, slot_player, player());
    if !player.is_null() && remembered(player, entry) {
        return 1;
    }
    u8::from(c_api::seen(entry) != 0)
}

/// X4's own routine inside the gate's pass, on its thread; the answer without changes everywhere else (C's
/// ofd_dispatch behind the stub's fixed address, ofd_entry).
pub fn dispatch(entry: Address) -> u8 {
    if c_api::depth() > 0 && os::thread_id() == c_api::pass_thread() {
        c_api::count_own();
        return c_api::original(entry);
    }
    c_api::count_asked();
    listed(entry)
}

/// Pure decision for `map_mission`: returns `entry` when visible to `viewer` (0 canonical, or matching/unowned),
/// or `Address::NULL` to hide a foreign accepted mission from `UniverseMapBehavior`'s map cache.
pub(crate) fn map_mission_for_viewer(entry: Address, viewer: u32, mission_owner: u32) -> Address {
    if entry.is_null() || !offer_visible_to(viewer, mission_owner) { Address::NULL } else { entry }
}

/// Accepted-mission filter for `UniverseMapBehavior` (`0xdd9d00`): returns `entry` when visible to the local
/// viewer, or `Address::NULL` to skip a foreign mission's HoloMap markers and `componentmissions` (C's `ofd_map_mission`).
pub fn map_mission(entry: Address) -> Address {
    if entry.is_null() {
        return Address::NULL;
    }
    let viewer = presentation_viewer(
        c_api::scope_slot(),
        c_api::probe_frame(),
        c_api::present_open(),
        c_api::present_slot(),
        c_api::local_slot(),
    );
    if viewer == 0 {
        return entry;
    }
    map_mission_for_viewer(entry, viewer, owner(entry))
}

#[cfg(test)]
mod tests {
    use x4::Address;

    use super::{
        PILOT_SLOTS, map_mission_for_viewer, memory_player_for, offer_visible_to, presentation_viewer,
    };

    /// Local presentation resolves the viewing slot; simulation scopes and canonical probe frames return 0.
    #[test]
    fn presentation_viewer_separates_local_ui_from_canonical_and_sim_scopes() {
        assert_eq!(presentation_viewer(0, false, false, 0, 1), 1);
        assert_eq!(presentation_viewer(0, false, true, 2, 2), 2);
        assert_eq!(presentation_viewer(0, false, false, 0, 2), 2);
        assert_eq!(presentation_viewer(0, false, true, 3, 1), 3);
        assert_eq!(presentation_viewer(0, false, false, 0, 0), 0);
        assert_eq!(presentation_viewer(0, false, true, 1, 1), 0);
        assert_eq!(presentation_viewer(0, false, true, PILOT_SLOTS + 1, 2), 0);
        assert_eq!(presentation_viewer(0, false, false, 0, PILOT_SLOTS + 1), 0);
        // Simulation scopes and the probe's canonical frame must stay unfiltered across all clients.
        assert_eq!(presentation_viewer(2, false, true, 2, 2), 0);
        assert_eq!(presentation_viewer(1, false, false, 0, 1), 0);
        assert_eq!(presentation_viewer(0, true, false, 0, 1), 0);
        assert_eq!(presentation_viewer(0, true, true, 2, 2), 0);
    }

    /// Local presentation hides foreign-owned offers so map icons match the Mission Offers menu filter.
    #[test]
    fn offer_visible_to_matches_mission_offers_menu_ownership() {
        // Canonical / probe / sim (viewer == 0) sees all offers identically on every client.
        assert!(offer_visible_to(0, 0));
        assert!(offer_visible_to(0, 1));
        assert!(offer_visible_to(0, 2));
        // Host (slot 1) sees unowned and slot 1 offers, never slot 2+ offers.
        assert!(offer_visible_to(1, 0));
        assert!(offer_visible_to(1, 1));
        assert!(!offer_visible_to(1, 2));
        assert!(!offer_visible_to(1, 3));
        // Guest (slot 2) sees unowned and slot 2 offers, never slot 1 or slot 3 offers.
        assert!(offer_visible_to(2, 0));
        assert!(!offer_visible_to(2, 1));
        assert!(offer_visible_to(2, 2));
        assert!(!offer_visible_to(2, 3));
    }

    /// Guests presenting read their own player's offer memory (P_k) rather than slot 1's (P_1).
    #[test]
    fn memory_player_uses_guest_player_during_guest_presentation() {
        let p1 = Address::new(0x1000);
        let p2 = Address::new(0x2000);
        let p3 = Address::new(0x3000);
        assert_eq!(memory_player_for(2, p2, p1), p2);
        assert_eq!(memory_player_for(3, p3, p1), p3);
        assert_eq!(memory_player_for(1, p2, p1), p1);
        assert_eq!(memory_player_for(0, p2, p1), p1);
        assert_eq!(memory_player_for(2, Address::NULL, p1), p1);
    }

    /// HoloMap accepted-mission cache hides foreign missions during local presentation, never in canonical/sim frames.
    #[test]
    fn map_mission_hides_foreign_accepted_missions_during_local_presentation() {
        let entry = Address::new(0x4000);
        assert_eq!(map_mission_for_viewer(Address::NULL, 1, 1), Address::NULL);
        // Canonical / sim viewer == 0 keeps all entries.
        assert_eq!(map_mission_for_viewer(entry, 0, 1), entry);
        assert_eq!(map_mission_for_viewer(entry, 0, 2), entry);
        // Host (slot 1) keeps unowned and slot 1 missions, hides slot 2+.
        assert_eq!(map_mission_for_viewer(entry, 1, 0), entry);
        assert_eq!(map_mission_for_viewer(entry, 1, 1), entry);
        assert_eq!(map_mission_for_viewer(entry, 1, 2), Address::NULL);
        // Guest (slot 2) keeps unowned and slot 2 missions, hides slot 1 and slot 3.
        assert_eq!(map_mission_for_viewer(entry, 2, 0), entry);
        assert_eq!(map_mission_for_viewer(entry, 2, 2), entry);
        assert_eq!(map_mission_for_viewer(entry, 2, 1), Address::NULL);
        assert_eq!(map_mission_for_viewer(entry, 2, 3), Address::NULL);
    }
}
