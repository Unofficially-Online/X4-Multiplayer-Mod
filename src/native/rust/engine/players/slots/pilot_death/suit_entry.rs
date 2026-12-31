//! X4's suited entry for an additional player, with either immediate boarding or a pending seat change.
use x4::c::Opaque;
use x4::data::{component, connection, player, space_suit};
use x4::guard::{Filter, catch};
use x4::{Address, CText, image};

use super::types::PLAYER_SLOTS;
use super::{c_api, pins_verify, x4_needs};
use crate::perf::sector_owner::suit_home;

/// X4's answer whether a player may go into a ship: player, ship, at the helm, by force.
type MayFn = extern "C" fn(Address, Address, u8, u8) -> i32;
/// It says yes,
const MAY: i32 = 1;
/// or no, for there is no free place on the bridge.
const NO_PLACE: i32 = 6;

/// How a player on foot went aboard by a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Went {
    /// This PC's X4 said yes, too.
    Agreed,
    /// They went, though this PC's X4 would have said no.
    Otherwise,
    /// They did not: X4 has no free place there on this PC.
    Crowded,
    /// Nobody is there who could go.
    Nobody,
}

/// What becomes of a player whose way is told when this PC's X4 answers `may`.
pub(crate) const fn went(may: i32) -> Went {
    match may {
        MAY => Went::Agreed,
        NO_PLACE => Went::Crowded,
        _ => Went::Otherwise,
    }
}

/// X4's TeleportTo: player, ship, at the helm, stands up, at once, by force, when, room, place in it, without a sign.
type TeleportFn = extern "C" fn(Address, Address, u8, u8, u8, u8, f64, Address, Address, u8) -> u8;

/// X4 fades so long before the player is aboard, in seconds of the game (READING, 0x710390).
const FADES: f64 = 0.5;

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

/// X4's own entry, or a test's.
fn x4_enters(player: Opaque, suit: Opaque, room: Opaque, fourth: Opaque, fifth: u8) {
    let test = c_api::entry_original();
    let at = if test.is_null() {
        image::address_in(c_api::native_base(), player::proposed::function::ENTER_SHIP_FROM_SUIT.rva)
    } else {
        test
    };
    let call: extern "C" fn(Opaque, Opaque, Opaque, Opaque, u8) = at.as_c_fn().expect("suited entry");
    call(player, suit, room, fourth, fifth);
}

/// The player in slot `k` is out in a suit and lives.
fn is_out(k: u32) -> bool {
    c_api::armed() != 0 && c_api::slot_out(k) == 2 && c_api::entry_dead(k) == 0
}

/// The player in slot `k`, who is out, goes aboard by `original`, or as the seat changes.
fn enters(k: u32, room: Opaque, suit: Opaque, original: impl FnOnce()) {
    if c_api::entry_board() != 0 {
        board(k, room, suit, original);
    } else {
        c_api::entry_arrive(k, destination(room, suit));
    }
}

/// X4 lets `player` into `ship` in so many seconds (`after`), as its own entry does.
fn teleports(player: Address, ship: Address, after: f64) {
    let mut now = 0.0;
    if c_api::suit_time(&mut now) == 0 {
        return;
    }
    let at = image::address_in(c_api::native_base(), player::proposed::function::TELEPORT_TO.rva);
    let call: TeleportFn = at.as_c_fn().expect("teleport to");
    call(player, ship, 0, 1, 0, 1, now + after, Address::NULL, Address::NULL, 0);
}

/// Every PC, in the step of the record that says so (`sector_owner::suit_home`): the player in `slot` goes out of `suit` into the
/// room `to` through its door, or into the ship `to` where the suit is docked. Whether this PC's suit is tied to that ship; None:
/// no such player is out.
pub(crate) fn comes(slot: u32, suit: Address, to: Address, by_door: bool) -> Option<bool> {
    let player = if slot == 1 { c_api::first_player() } else { c_api::slot_player(slot) };
    if player.is_null() || slot != 1 && !is_out(slot) {
        return None;
    }
    let has_tie = by_door || target(suit) == Some(to);
    let as_c = |own: Address| Opaque::of_value(own.value());
    let goes = || {
        if has_tie {
            let room = if by_door { to } else { Address::NULL };
            x4_enters(as_c(player), as_c(suit), as_c(room), as_c(Address::NULL), 0);
        } else {
            teleports(player, to, FADES); // the suit is not tied to it
        }
    };
    if slot != 1 {
        enters(slot, as_c(to), as_c(suit), goes);
    } else if catch(Filter::AccessViolation, goes).is_err() {
        pins_verify::fail(CText::of(c"enter_fault"));
    }
    Some(has_tie)
}

/// Every PC, in the step of the record that says so (`sector_owner::key_aboard`): the player in `slot`, who is on foot, goes into
/// `ship` at once, as X4 does it behind the undock key: player 1 as every other.
pub(crate) fn goes_aboard(slot: u32, ship: Address) -> Went {
    let player = if slot == 1 { c_api::first_player() } else { c_api::slot_player(slot) };
    let is_on_foot =
        || slot == 1 || c_api::armed() != 0 && c_api::seated(slot) != 0 && c_api::walking(slot) != 0;
    if player.is_null() || !is_on_foot() || c_api::entry_dead(slot) != 0 {
        return Went::Nobody;
    }
    let scope = c_api::scope_slot();
    let enters = slot != 1 && scope != slot;
    if (slot == 1 || enters) && scope != 0 || enters && c_api::scope_enter(slot) == 0 {
        c_api::enters_unscoped_add();
        return Went::Nobody;
    }
    let result = catch(Filter::AccessViolation, || {
        let at = image::address_in(c_api::native_base(), player::proposed::function::MAY_TELEPORT_TO.rva);
        let may: MayFn = at.as_c_fn().expect("may teleport to");
        let went = went(may(player, ship, 0, 1));
        if went != Went::Crowded {
            teleports(player, ship, 0.0);
        }
        went
    });
    if enters && c_api::entry_leave(slot) == 0 {
        pins_verify::fail(c_api::entry_leave_reason(CText::of(c"enter_leave")));
    }
    result.unwrap_or_else(|_| {
        pins_verify::fail(CText::of(c"enter_fault"));
        Went::Nobody
    })
}

/// Intercept even an ineligible slot player. Only an unrelated player falls through to X4. In a sector one PC works out
/// nobody comes aboard here: every PC does it in the step of a record.
pub fn enter(player: Opaque, suit: Opaque, room: Opaque, fourth: Opaque, fifth: u8) {
    let original = || x4_enters(player, suit, room, fourth, fifth);
    let is_now = |slot: u32| {
        let suit = Address::new(suit.value());
        suit_home::is_now(slot, suit, Address::new(room.value()), || target(suit))
    };
    if !player.is_null() {
        for k in 2..=PLAYER_SLOTS {
            if c_api::slot_player(k).value() != player.value() {
                continue;
            }
            c_api::enters_add();
            if is_out(k) && is_now(k) {
                enters(k, room, suit, original);
            }
            return;
        }
        if player.value() == c_api::first_player().value() && !is_now(1) {
            return;
        }
    }
    original();
}
