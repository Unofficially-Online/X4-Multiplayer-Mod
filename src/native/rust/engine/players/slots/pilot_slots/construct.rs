//! P_k's construction by X4's factory (take-2), its seat pointers while it holds a ship, and the seat's end.
//! The state (the canonical player, the slots' records, the seat's hooks of other modules, the kept counter)
//! is C's (c_shared.h, construct_state.h: other modules and the tests read it by name).
use core::ffi::{c_int, c_void};

use x4::call::vtable_entry_of_live;
use x4::data::{
    component, component_children, component_children_block, controller, player, positional, std_vector,
    universe,
};
use x4::image;
use x4::{Address, CText};

use super::c_api::{self, PslotSlot};
use super::join_ranges::mark;
use super::scope;
use super::types::{PLAYER_SLOTS, STEP_CONSTRUCT};

/// Controllers of one chain tried at most (C's literal 16).
const CHAIN_STEPS: u32 = 16;
/// Blocks of a parent's child table read at most (our bound, PSLOT_KIDS_BUCKETS).
const KIDS_BLOCKS: usize = 256;
/// Child pointers of one block read at most (our bound, PSLOT_KIDS_PER_BUCKET).
const KIDS_PER_BLOCK: usize = 4096;
/// Child pointers read at once.
const KIDS_AT_ONCE: usize = 64;
/// The words of a controlled-object vector (begin, end, capacity).
const VECTOR_WORDS: usize = std_vector::proposed::SIZE as usize / size_of::<Address>();

/// X4's IsClass(class id) on a controller or component, its byte answer.
type IsClassFn = extern "C" fn(*mut c_void, c_int) -> u8;
/// A controller's next controller in its ship's chain.
type NextFn = extern "C" fn(*mut c_void) -> *mut c_void;

/// The ship's controller chain holds `which` (or, with `which` NULL, a controller of class `cls`) within 16
/// steps: 1, 0 not, -1 the chain's head unreadable (C's pslot_controller_has; plain vtable loads as C's).
pub fn controller_has(ship: Address, cls: c_int, which: *const c_void) -> c_int {
    let Some(mut current) = ship.offset(positional::MOVEMENT_CONTROLLER).read::<*mut c_void>() else {
        return -1;
    };
    for _ in 0..CHAIN_STEPS {
        if current.is_null() {
            break;
        }
        let found = if which.is_null() {
            vtable_entry_of_live::<IsClassFn>(current, controller::slot::IS_CLASS)(current, cls) != 0
        } else {
            current.cast_const() == which
        };
        if found {
            return 1;
        }
        current = vtable_entry_of_live::<NextFn>(current, controller::slot::NEXT)(current);
    }
    0
}

/// X4's IsClass on a live component (C's pslot_is).
pub fn is(component: *mut c_void, cls: c_int) -> bool {
    vtable_entry_of_live::<IsClassFn>(component, component::slot::IS_CLASS)(component, cls) != 0
}

/// Slot k's player from X4's factory, the join range around it; the canonical player latched, a change of it
/// a failure (C's pslot_construct).
pub fn construct(k: u32) -> bool {
    let mut p1 = Address::NULL;
    let mut made = Address::NULL;
    mark(k, STEP_CONSTRUCT, false);
    let ok = c_api::factory_make(&raw mut p1, &raw mut made) != 0;
    mark(k, STEP_CONSTRUCT, true);
    if !ok {
        return scope::fail(c_api::factory_why()) != 0;
    }
    let latched = c_api::canonical_player();
    if !latched.is_null() && p1 != latched {
        return scope::fail(CText::of(c"p1_changed")) != 0;
    }
    c_api::canonical_player_set(p1);
    c_api::slot_player_set(k, made);
    true
}

/// The universe's own player read from the image (the canonical player when no slot was made).
fn universe_player() -> Option<Address> {
    let at = image::address_in(c_api::native_base(), universe::global::INSTANCE.rva);
    let world = at.read::<Address>().filter(|world| !world.is_null())?;
    world.offset(universe::PLAYER.offset).read::<Address>().filter(|p1| !p1.is_null())
}

/// take-2: every slot enrolled by `take` (an absent one later, pslot_enroll_late); with all of them absent
/// the canonical player is latched from the singleton, as the factory would have answered it.
pub fn construct_all(take: u64) -> bool {
    for k in 2..=PLAYER_SLOTS {
        if c_api::mask() >> (k - 1) & 1 == 0 || c_api::slot_enrolled(k, take) == 0 {
            continue;
        }
        if !construct(k) {
            return false;
        }
    }
    if c_api::canonical_player().is_null() {
        let Some(p1) = universe_player() else {
            return scope::fail(CText::of(c"p1_unknown")) != 0;
        };
        c_api::canonical_player_set(p1);
    }
    c_api::stage_set(CText::of(c"constructed"));
    true
}

/// `VECTOR_WORDS` words from `from` to `to` (C's memcpy of a controlled-object vector: plain).
fn copy_vector(from: Address, to: Address) {
    for i in 0..VECTOR_WORDS {
        let at = i * size_of::<Address>();
        to.offset(at).store_plain(from.offset(at).load_plain::<Address>());
    }
}

/// P_k's seat: its parent and controlled-object vector while it holds the ship (empty when shipless)
/// (C's pslot_seat_player); its own vector is kept in the record.
pub fn seat_player(s: *const PslotSlot) {
    let objects = c_api::record_player(s).offset(player::CONTROLLED_OBJECTS);
    copy_vector(objects, c_api::record_saved_vector(s));
    let held_index = if c_api::record_ship(s).is_null() { 0 } else { c_api::record_post(s) + 1 };
    let held = c_api::record_vector(s, held_index);
    let seat = [c_api::record_vector(s, 0), held, held];
    for (i, word) in seat.into_iter().enumerate() {
        objects.offset(i * size_of::<Address>()).store_plain(word);
    }
    c_api::record_player(s).offset(component::PARENT.offset).store_plain(c_api::record_at(s));
}

/// P_k's controlled-object vector as a walker's without a ship has it: the seat's, empty.
pub fn hold_nothing(s: *const PslotSlot) {
    let objects = c_api::record_player(s).offset(player::CONTROLLED_OBJECTS);
    for i in 0..VECTOR_WORDS {
        objects.offset(i * size_of::<Address>()).store_plain(c_api::record_vector(s, 0));
    }
}

/// `component` is in its parent's child table, with bounded reads; false also when nothing can be read (C's
/// pslot_listed).
pub fn listed(component: Address) -> bool {
    let block_size = component_children::proposed::BLOCK_SIZE as usize;
    if component.is_null() {
        return false;
    }
    let Some(parent) = component.offset(component::PARENT.offset).read::<Address>().filter(|p| !p.is_null())
    else {
        return false;
    };
    let Some(table) = parent.offset(component::CHILDREN).read::<Address>().filter(|t| !t.is_null()) else {
        return false;
    };
    let blocks_begin = table.offset(component_children::proposed::BLOCKS_BEGIN.offset);
    let blocks_end = table.offset(component_children::proposed::BLOCKS_END.offset);
    let (Some(begin), Some(end)) = (blocks_begin.read::<Address>(), blocks_end.read::<Address>()) else {
        return false;
    };
    if begin.is_null() || end < begin {
        return false;
    }
    let bytes = end.value() - begin.value();
    if bytes % block_size != 0 || bytes / block_size > KIDS_BLOCKS {
        return false;
    }
    (0..bytes / block_size).any(|b| block_lists(begin.offset(b * block_size), component))
}

/// One block of the child table holds `component` (unreadable or odd blocks: no).
fn block_lists(block: Address, component: Address) -> bool {
    let word = size_of::<Address>();
    let (Some(at), Some(last)) = (
        block.offset(component_children_block::proposed::BEGIN.offset).read::<Address>(),
        block.offset(component_children_block::proposed::END.offset).read::<Address>(),
    ) else {
        return false;
    };
    if at.is_null() || last < at {
        return false;
    }
    let bytes = last.value() - at.value();
    if bytes % word != 0 || bytes / word > KIDS_PER_BLOCK {
        return false;
    }
    let mut p = at;
    while p < last {
        let n = ((last.value() - p.value()) / word).min(KIDS_AT_ONCE);
        let mut kids = [Address::NULL; KIDS_AT_ONCE];
        if !p.read_slice(&mut kids[..n]) {
            return false;
        }
        if kids[..n].contains(&component) {
            return true;
        }
        p = p.offset(word * KIDS_AT_ONCE);
    }
    false
}

/// The seat's end (C's pslot_unseat_player): a P_k that X4 holds in its parent's child table keeps its parent
/// (a Player in a child list without one crashed X4's camera code); its own vector back.
pub fn unseat_player(s: *const PslotSlot) {
    let player = c_api::record_player(s);
    if c_api::unplace_set() != 0 {
        c_api::unplace(player);
    }
    if c_api::view_slot_player() == player {
        c_api::view_slot_player_set(Address::NULL);
    }
    if listed(player) {
        c_api::unseat_kept_add();
    } else {
        player.offset(component::PARENT.offset).store_plain(Address::NULL);
    }
    c_api::record_walk_room_set(s, Address::NULL);
    copy_vector(c_api::record_saved_vector(s), player.offset(player::CONTROLLED_OBJECTS));
}

/// Restore the parts of a seated player that belong to the player. The old parent is already gone.
pub fn drop_player(k: u32, s: *const PslotSlot) -> bool {
    use x4::data::x_lib_object::proposed as reference;

    let player = c_api::record_player(s);
    if player.is_null() {
        return false;
    }
    if c_api::record_seated(s) != 0 {
        player.offset(component::PARENT.offset).store_plain(Address::NULL);
        copy_vector(c_api::record_saved_vector(s), player.offset(player::CONTROLLED_OBJECTS));
        c_api::record_seated_set(s, 0, 1);
    }
    c_api::slot_player_set(k, Address::NULL);
    c_api::record_controller_set(s, Address::NULL);
    c_api::record_ship_set(s, Address::NULL);
    c_api::record_room_set(s, Address::NULL);
    c_api::record_walk_room_set(s, Address::NULL);
    c_api::record_aboard_clear(s);
    super::scope_store::zero_pointers(c_api::record_store(s), c_api::record_length(s));
    super::scope_store::zero_pointers(c_api::record_first(s), c_api::record_first_length(s));
    if player.offset(component::REFERENCE_COUNT).decrement_i32() != 0
        || player.offset(component::REFERENCE_STATE).compare_exchange_i32(2, 3) != 2
    {
        return false;
    }
    let interface = player.offset(reference::XLIB_REFERENCE_INTERFACE).value() as *mut c_void;
    type Release = extern "C" fn(*mut c_void);
    vtable_entry_of_live::<Release>(interface, reference::slot::REFERENCE_INTERFACE_RELEASE)(interface);
    true
}
