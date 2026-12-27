//! X4's suited entry for an additional player, with either immediate boarding or a pending seat change.
use x4::c::Opaque;
use x4::data::{component, connection, player, space_suit};
use x4::guard::{Filter, catch};
use x4::{Address, CText, image};

use super::types::PLAYER_SLOTS;
use super::{c_api, pins_verify, x4_needs};

/// A stored home is usable only while the lookup succeeds and the lifecycle byte is clear.
pub fn home(k: u32) -> Address {
    if !(2..=PLAYER_SLOTS).contains(&k) || c_api::entry_home(k) == 0 || c_api::entry_map_ready() == 0 {
        return Address::NULL;
    }
    let ship = c_api::entry_lookup(c_api::entry_home(k));
    if ship.is_null() || ship.offset(component::LIFECYCLE).read::<u8>() != Some(0) {
        return Address::NULL;
    }
    ship
}

/// Read a required non-null pointer in the connection walk.
fn link(at: Address, field: usize) -> Option<Address> {
    at.offset(field).read::<Address>().filter(|p| !p.is_null())
}

/// Follow the suit's dock connection and return the first container above its owner.
pub fn target(suit: Address) -> Option<Address> {
    if c_api::entry_find_ready() == 0 || suit.is_null() {
        return None;
    }
    let connections = link(suit, component::CONNECTIONS)?;
    let flags = image::address_in(c_api::native_base(), component::global::CONNECTION_FIND_FLAGS.rva);
    let flags = flags.read::<u8>()?;
    let mut out = [0u64; 8];
    catch(Filter::AccessViolation, || {
        let slot = space_suit::proposed::SPACESUIT_DOCK_CONNECTION;
        let filter = image::address_in(c_api::native_base(), component::global::CONNECTION_FIND_FILTER.rva);
        c_api::entry_find(out.as_mut_ptr(), connections, slot, flags, filter);
    })
    .ok()?;
    if out[0] == 0 || out[1] == 0 {
        return None;
    }
    let holder = link(Address::new(out[1] as usize), connection::HOLDER)?;
    let owner = link(holder, connection::OWNER)?;
    let mut current = link(owner, component::PARENT.offset)?;
    for _ in 0..32 {
        let table = link(current, 0)?;
        if catch(Filter::AccessViolation, || x4_needs::is_container(current, table)).ok()? {
            return Some(current);
        }
        current = link(current, component::PARENT.offset)?;
    }
    None
}

/// Prefer the explicit room over a connection search.
fn destination(room: Opaque, suit: Opaque) -> Address {
    if room.is_null() {
        target(Address::new(suit.value())).unwrap_or(Address::NULL)
    } else {
        Address::new(room.value())
    }
}

/// Let X4 move a boarding player only inside its own scope. Report leave failure before an entry fault. A slot whose
/// left ship is not known (behind every load) or gone boards as every other; the board stands it there without a ship.
fn board(k: u32, room: Opaque, suit: Opaque, original: impl FnOnce()) {
    let homeless = home(k).is_null();
    let ship = c_api::entry_ship(destination(room, suit));
    if c_api::entry_others(k, ship) != 0 {
        c_api::board_others_add();
        return;
    }
    let own = c_api::scope_slot() == k;
    if !own && (c_api::scope_slot() != 0 || c_api::scope_enter(k) == 0) {
        c_api::enters_unscoped_add();
        return;
    }
    let result = catch(Filter::AccessViolation, original);
    if !own && c_api::entry_leave(k) == 0 {
        pins_verify::fail(c_api::entry_leave_reason(CText::of(c"enter_leave")));
    }
    if result.is_err() {
        pins_verify::fail(CText::of(c"enter_fault"));
    }
    if homeless {
        c_api::board_no_home_add();
    }
    c_api::enters_x4_add();
}

/// Intercept even an ineligible slot player. Only an unrelated player falls through to X4.
pub fn enter(player: Opaque, suit: Opaque, room: Opaque, fourth: Opaque, fifth: u8) {
    let test = c_api::entry_original();
    let at = if test.is_null() {
        image::address_in(c_api::native_base(), player::proposed::function::ENTER_SHIP_FROM_SUIT.rva)
    } else {
        test
    };
    let original = || {
        let call: extern "C" fn(Opaque, Opaque, Opaque, Opaque, u8) = at.as_c_fn().expect("suited entry");
        call(player, suit, room, fourth, fifth);
    };
    if !player.is_null() {
        for k in 2..=PLAYER_SLOTS {
            if c_api::slot_player(k).value() != player.value() {
                continue;
            }
            c_api::enters_add();
            if c_api::armed() == 0 || c_api::slot_out(k) != 2 || c_api::entry_dead(k) != 0 {
                return;
            }
            if c_api::entry_board() != 0 {
                board(k, room, suit, original);
            } else {
                c_api::entry_arrive(k, destination(room, suit));
            }
            return;
        }
    }
    original();
}
