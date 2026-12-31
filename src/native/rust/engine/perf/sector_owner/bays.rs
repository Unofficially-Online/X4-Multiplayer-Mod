//! Which ships in its docks X4 lets go when a ship or a station dies.
//! X4's kill goes through all that hangs on what dies. When it comes to a docking bay (slot 680 of U::DockingBay), it
//! looks at the ship in it: from a bay that is open to space the ship goes out at once and lives on. What lies in a hold
//! goes down with it, and so does what lies still in a bay with X4's flag for that (`KEEPS`).
//! What it looks at is not the same on every PC: how far a ship has come in or out is worked out by the sector's owner
//! alone, and the others hear of it at the next turn.
//! MEASURED, slc-supply3: a freighter was killed in step 1,401 on both PCs, with one ship told aboard. Its laser tower was
//! shot in 1,460 and left a wreck at the owner; the other PC had nothing left when the end of that wreck was told.
//! s80-pairs has the same (1,953). READING of X4 says how; which of these values was otherwise there no row told.
//! So the owner asks X4's question when it tells the death, and says of each ship aboard where it will be: in its dock,
//! or, when it goes free, in the zone of what dies (`aboard`). Every PC does that before X4 kills, which then finds nobody
//! to decide about.
//! One thing is otherwise than X4 has it: a ship that comes in, and is past half of its way, goes free too. X4 would let
//! it die, but a PC on which it lies there already would let it go.
//! What begins to leave its bay between the telling and the death goes down all the same, on every PC (`aboard`).
//! Not covered: a ship that goes free stands where it came out, on the PCs that do not own it, until the next turn. The
//! scripts of all PCs see it where the dying one was told to be until then (`told::goes_free`).
use x4::data::{class_id, component, docking_bay, movement_controller, positional, zone};
use x4::{Address, Component, call};

use super::{jumps, leave};

/// A bay's macro has its values here,
const VALUES: usize = 0x18;
/// and in them: the bay is open to space, no hold;
const OPEN: usize = 0x5f8;
/// a ship that lies still in it goes down with it.
const KEEPS: usize = 0x605;
/// The state of a bay (`docking_bay::STATE`) whose ship comes in,
const COMES: u32 = 2;
/// and of one whose ship is not docked yet, or no longer.
const NOT_DOCKED: u32 = 6;
/// The class of what moves a ship out of its bay.
const LEAVES: i32 = 0x2d;
/// Movers of one ship that are asked, one behind the other, at most.
const MOVERS: usize = 16;
/// Things between a bay and what dies, at most.
const DEEP: usize = 32;

/// A mover's own answer whether it is of a class,
type IsClassFn = extern "C" fn(*mut core::ffi::c_void, i32) -> u8;
/// and the next one of the same ship.
type NextFn = extern "C" fn(*mut core::ffi::c_void) -> *mut core::ffi::c_void;

/// What X4 looks at in a bay whose end has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bay {
    /// See `OPEN`.
    pub(super) is_open: bool,
    /// See `KEEPS`.
    pub(super) keeps: bool,
    /// See `COMES`, `NOT_DOCKED`.
    pub(super) state: u32,
    /// Something moves the ship out.
    pub(super) is_left: bool,
}

impl Bay {
    /// The ship in it goes free.
    pub(super) const fn lets_go(self) -> bool {
        let is_on_its_way = matches!(self.state, COMES | NOT_DOCKED) || self.is_left;
        self.is_open && (is_on_its_way || !self.keeps)
    }
}

/// `object` is of the class `class`.
fn is(object: Address, class: u32) -> bool {
    object.component().and_then(|own| own.is_class(class as i32)) == Some(true)
}

/// What `object` hangs on.
fn up(object: Address) -> Option<Address> {
    object.offset(component::PARENT.offset).read::<Address>().filter(|up| !up.is_null())
}

/// Something moves `ship` out of its bay.
pub(super) fn is_moved_out(ship: Address) -> bool {
    let mut mover = ship.offset(positional::MOVEMENT_CONTROLLER).read::<Address>();
    for _ in 0..MOVERS {
        let Some(own) = mover.and_then(|own| Component::from_ptr(own.value() as *const u8)) else {
            return false;
        };
        let is_class = call::vtable_entry::<IsClassFn>(own, movement_controller::slot::IS_CLASS);
        let next = call::vtable_entry::<NextFn>(own, movement_controller::slot::NEXT);
        let (Some(is_class), Some(next)) = (is_class, next) else {
            return false;
        };
        if is_class(own.ptr().cast(), LEAVES) != 0 {
            return true;
        }
        mover = Some(Address::new(next(own.ptr().cast()) as usize)).filter(|own| !own.is_null());
    }
    false
}

/// No other ship is between `bay` and `dies`: one that lies in a ship aboard goes where that ship goes.
fn is_its_own(bay: Address, dies: Address) -> bool {
    let mut above = up(bay);
    for _ in 0..DEEP {
        match above {
            Some(own) if own == dies => return true,
            Some(own) if !is(own, class_id::proposed::SHIP) => above = up(own),
            _ => return false,
        }
    }
    false
}

/// A player is in `ship`, or `dies`, in whose docks it lies, is a player's own ship. No PC takes such a one out of its dock
/// (session/own_snap/docks_of.h).
fn is_with_a_player(ship: Address, dies: Address) -> bool {
    jumps::is_their_ship(dies) || jumps::aboard(ship) != 0
}

/// X4 lets `ship` go when `dies` does, in whose docks it lies. Not said where a player is with it: there X4 alone decides,
/// as before.
pub(super) fn goes_free(ship: Address, dies: Address) -> bool {
    let Some(bay) = up(ship).filter(|&bay| is(bay, docking_bay::proposed::CLASS_DOCKING_BAY)) else {
        return false;
    };
    let is_whole = ship.offset(component::CREATION_MODE).read::<u32>() == Some(0);
    if !is_whole || !is_its_own(bay, dies) || is_with_a_player(ship, dies) {
        return false;
    }
    let values = bay
        .offset(component::MACRO)
        .read::<Address>()
        .filter(|own| !own.is_null())
        .and_then(|own| own.offset(VALUES).read::<Address>())
        .filter(|own| !own.is_null());
    let Some(values) = values else { return false };
    let flag = |at: usize| values.offset(at).read::<u8>().is_some_and(|own| own != 0);
    let state = bay.offset(docking_bay::STATE).read::<u32>().unwrap_or(0);
    Bay { is_open: flag(OPEN), keeps: flag(KEEPS), state, is_left: is_moved_out(ship) }.lets_go()
}

/// The object with the key `key` is a zone here.
pub(super) fn is_zone(key: u64) -> bool {
    leave::here(key).is_some_and(|own| is(own, zone::CLASS_ZONE))
}
