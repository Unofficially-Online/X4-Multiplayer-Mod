//! Deterministic U::Ship::ShouldCockpitBeActive hook for slots 2..N (C twin: cockpit_active.h).
//! Uncrewed Xenon PE/P/SE/B ships stay stuck in `cockpit_inactive` unless `ShouldCockpitBeActive` returns 1,
//! and ActivateCockpit/DeactivateCockpit construct CockpitActivationStateListener (AssignNewID), so this runs
//! deterministically on every client alike whenever pilot_slots is armed.
use core::ffi::c_void;

use x4::Address;
use x4::data::{first_person_controller, universe_id, universe_id_map};
use x4::guard::{Filter, catch};

use super::c_api;
use super::types::PLAYER_SLOTS;

/// `floor_part->flags` offset on a connection/part record (same as dock_store's DKS_AREA_FLAGS).
const PART_FLAGS: usize = 0xe8;
/// `trigger_inside` bit tested by `U::Ship::ShouldCockpitBeActive` at `floor_part + 0xe8`.
const TRIGGER_INSIDE: u64 = 1 << 32;

/// One slot's observable state for cockpit activation.
#[derive(Clone, Copy)]
struct SlotView {
    /// In the pilot's seat.
    seated: bool,
    /// On foot.
    walking: bool,
    /// The ship asked about.
    ship: Address,
    /// The ship the player is on.
    aboard: Address,
    /// The player's camera on foot.
    fpc: Address,
}

/// Reason the hook flipped X4's `0` to `1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MatchKind {
    /// The player sits in it.
    Seated,
    /// The player walks in it.
    Walking,
}

/// Check whether a walking slot's FPC stands on a `trigger_inside` floor belonging to `ship`.
fn walker_inside_ship(
    fpc: Address,
    ship: Address,
    mut read_u64: impl FnMut(Address) -> Option<u64>,
    mut resolve_floor: impl FnMut(u64) -> Address,
    mut ship_of: impl FnMut(Address) -> Address,
) -> bool {
    if fpc.is_null() {
        return false;
    }
    let Some(floor_part) =
        read_u64(fpc.offset(first_person_controller::FLOOR_PART)).map(|v| Address::new(v as usize))
    else {
        return false;
    };
    if floor_part.is_null() {
        return false;
    }
    let Some(flags) = read_u64(floor_part.offset(PART_FLAGS)) else {
        return false;
    };
    if flags & TRIGGER_INSIDE == 0 {
        return false;
    }
    let Some(floor_id) = read_u64(fpc.offset(first_person_controller::FLOOR_COMPONENT_ID)) else {
        return false;
    };
    if floor_id == 0 {
        return false;
    }
    let floor_comp = resolve_floor(floor_id);
    if floor_comp.is_null() {
        return false;
    }
    if floor_comp == ship {
        return true;
    }
    ship_of(floor_comp) == ship
}

/// Pure decision over slots 2..=PLAYER_SLOTS after X4's original answered `0`.
fn slot_activates(
    ship: Address,
    mut slot_at: impl FnMut(u32) -> SlotView,
    mut read_u64: impl FnMut(Address) -> Option<u64>,
    mut resolve_floor: impl FnMut(u64) -> Address,
    mut ship_of: impl FnMut(Address) -> Address,
) -> Option<MatchKind> {
    if ship.is_null() {
        return None;
    }
    for k in 2..=PLAYER_SLOTS {
        let s = slot_at(k);
        if !s.seated {
            continue;
        }
        if !s.walking {
            let at = if s.aboard.is_null() { s.ship } else { s.aboard };
            if at == ship {
                return Some(MatchKind::Seated);
            }
            continue;
        }
        if walker_inside_ship(s.fpc, ship, &mut read_u64, &mut resolve_floor, &mut ship_of) {
            return Some(MatchKind::Walking);
        }
    }
    None
}

/// Resolve `floor_id` via the test override or X4's `AutoIDMap::Find(map, id, 4)`.
fn resolve_floor_live(floor_id: u64) -> Address {
    if c_api::cockpit_find_test_set() != 0 {
        return c_api::cockpit_find_test_call(floor_id);
    }
    let base = c_api::native_base();
    if base.is_null() {
        return Address::NULL;
    }
    let map_addr = Address::new(x4::image::b(base.as_c(), universe_id::global::MAP.rva).addr());
    let Some(map) = map_addr.read::<Address>().filter(|m| !m.is_null()) else {
        return Address::NULL;
    };
    let find_fn = Address::new(x4::image::b(base.as_c(), universe_id_map::function::FIND.rva).addr());
    catch(Filter::AccessViolation, || c_api::cockpit_map_find(find_fn, map, floor_id))
        .unwrap_or(Address::NULL)
}

/// Resolve the owning ship of `component` via the test override or `pfslot_ship_of`.
fn ship_of_live(component: Address) -> Address {
    catch(Filter::AccessViolation, || {
        if c_api::cockpit_ship_of_test_set() != 0 {
            c_api::cockpit_ship_of_test_call(component)
        } else {
            c_api::cockpit_ship_of(component)
        }
    })
    .unwrap_or(Address::NULL)
}

/// Hooked `U::Ship::ShouldCockpitBeActive` entry (C's `pslot_cockpit_active`).
pub fn cockpit_active(ship: *mut c_void) -> u8 {
    let test_original = c_api::cockpit_original();
    let original = if test_original.is_null() {
        c_api::cockpit_page().offset(c_api::cockpit_trampoline() as usize)
    } else {
        test_original
    };
    let answer = c_api::cockpit_original_call(original, ship);
    c_api::cockpit_asked_add();
    if answer != 0 || c_api::armed() == 0 || ship.is_null() {
        return answer;
    }
    let ship_addr = Address::new(ship.addr());
    let matched = slot_activates(
        ship_addr,
        |k| {
            let s = c_api::slot_record(k).cast_const();
            let walking = c_api::record_walking(s) != 0;
            let fpc = if walking {
                if c_api::cockpit_fpc_test_set() != 0 {
                    c_api::cockpit_fpc_test_call(k)
                } else {
                    c_api::cockpit_walking_fpc(k)
                }
            } else {
                Address::NULL
            };
            SlotView {
                seated: c_api::record_seated(s) != 0,
                walking,
                ship: c_api::record_ship(s),
                aboard: c_api::slot_aboard(k),
                fpc,
            }
        },
        |addr| addr.read::<u64>(),
        resolve_floor_live,
        ship_of_live,
    );
    match matched {
        Some(MatchKind::Seated) => {
            c_api::cockpit_seated_add();
            1
        }
        Some(MatchKind::Walking) => {
            c_api::cockpit_walking_add();
            1
        }
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_slot() -> SlotView {
        SlotView {
            seated: false,
            walking: false,
            ship: Address::NULL,
            aboard: Address::NULL,
            fpc: Address::NULL,
        }
    }

    #[test]
    fn seated_slot_activates_own_or_aboard_ship() {
        let pe = Address::new(0x1000);
        let other = Address::new(0x2000);
        let carrier = Address::new(0x3000);
        let plain = |a: Address| Some(a.load_plain::<u64>());
        // Seated directly in pe
        let hit = slot_activates(
            pe,
            |k| if k == 2 { SlotView { seated: true, ship: pe, ..empty_slot() } } else { empty_slot() },
            plain,
            |_| Address::NULL,
            |_| Address::NULL,
        );
        assert_eq!(hit, Some(MatchKind::Seated));
        assert_eq!(
            slot_activates(
                other,
                |k| if k == 2 { SlotView { seated: true, ship: pe, ..empty_slot() } } else { empty_slot() },
                plain,
                |_| Address::NULL,
                |_| Address::NULL,
            ),
            None
        );
        // Seated at a post aboard another ship: aboard takes precedence over ship
        let aboard_slot = |k| {
            if k == 3 {
                SlotView { seated: true, ship: pe, aboard: carrier, ..empty_slot() }
            } else {
                empty_slot()
            }
        };
        assert_eq!(
            slot_activates(carrier, aboard_slot, plain, |_| Address::NULL, |_| Address::NULL),
            Some(MatchKind::Seated)
        );
        assert_eq!(slot_activates(pe, aboard_slot, plain, |_| Address::NULL, |_| Address::NULL), None);
        assert_eq!(
            slot_activates(Address::NULL, aboard_slot, plain, |_| Address::NULL, |_| Address::NULL),
            None
        );
    }

    #[test]
    fn walking_slot_requires_trigger_inside_and_matching_ship() {
        let mut fpc_buf = [0u8; first_person_controller::FLOOR_PART + 8];
        let mut part_buf = [0u8; PART_FLAGS + 8];
        let pe = Address::new(0x4000);
        let cockpit_room = Address::new(0x5000);
        let other_ship = Address::new(0x6000);

        let part_addr = Address::new(part_buf.as_mut_ptr().addr());
        let fpc_addr = Address::new(fpc_buf.as_mut_ptr().addr());
        let plain = |a: Address| Some(a.load_plain::<u64>());

        // Populate fpc: floor_id = 77, floor_part = &part_buf, flags = TRIGGER_INSIDE
        fpc_addr.offset(first_person_controller::FLOOR_COMPONENT_ID).store_plain(77u64);
        fpc_addr.offset(first_person_controller::FLOOR_PART).store_plain(part_addr);
        part_addr.offset(PART_FLAGS).store_plain(TRIGGER_INSIDE);

        let walker = |k| {
            if k == 2 {
                SlotView { seated: true, walking: true, ship: pe, aboard: Address::NULL, fpc: fpc_addr }
            } else {
                empty_slot()
            }
        };

        // Direct floor_comp == ship
        assert_eq!(
            slot_activates(
                pe,
                walker,
                plain,
                |id| if id == 77 { pe } else { Address::NULL },
                |_| Address::NULL
            ),
            Some(MatchKind::Walking)
        );
        // Floor is a cockpit room whose ShipOf(room) == pe
        assert_eq!(
            slot_activates(
                pe,
                walker,
                plain,
                |id| if id == 77 { cockpit_room } else { Address::NULL },
                |c| if c == cockpit_room { pe } else { Address::NULL },
            ),
            Some(MatchKind::Walking)
        );
        // Floor belongs to another ship
        assert_eq!(
            slot_activates(
                pe,
                walker,
                plain,
                |id| if id == 77 { cockpit_room } else { Address::NULL },
                |_| other_ship,
            ),
            None
        );
        // trigger_inside bit cleared -> does not activate
        part_addr.offset(PART_FLAGS).store_plain(0x10u64);
        assert_eq!(
            slot_activates(
                pe,
                walker,
                plain,
                |id| if id == 77 { pe } else { Address::NULL },
                |_| Address::NULL
            ),
            None
        );
    }
}
