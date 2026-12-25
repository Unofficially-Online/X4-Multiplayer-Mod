//! A seat: the take of the ship's controls in slot k's scope (X4's own take, its controller checked), C_k's
//! vtable copy, the control posts by name, a continued session's saved posts and starts, late seats of
//! absent slots. The seat's state (the untaken seat other modules set, the saved starts, the counters, the
//! late seat's option) stays C (seat_state.h: other modules and the tests read it by name).
use core::ffi::c_void;

use x4::data::cam_cull::COMP_STATE_OFFSET;
use x4::data::{
    component, container, control_position_names, control_post, controller, input, input_manager, player,
    player_controller, ship, std_string,
};
use x4::facts::{Global, Slot};
use x4::guard::{self, Filter};
use x4::image;
use x4::{Address, CText};

use super::c_api::{self, PslotSlot};
use super::construct;
use super::join_ranges::mark;
use super::scope;
use super::scope_store;
use super::types::{PLAYER_SLOTS, POST_NAME_MAX, STEP_SEAT, VT_SLOTS};

/// The cockpit room's class (C's PSLOT_ROOM_CLASS).
pub const ROOM_CLASS: i32 = 0x19;
/// The ship's controller's class (C's PSLOT_CONTROLLER_CLASS).
pub const CONTROLLER_CLASS: i32 = 0x2f;
/// Entries of a seat's controlled-object vector (C's PSLOT_VEC_MAX).
pub const VECTOR_MAX: u32 = 64;
/// Bytes of one entry of X4's control position names (a string; C's literal 32).
const NAME_ENTRY: usize = 32;
/// Control position names read at most when one is looked up by name (C's literal bound).
const NAMES_MAX: usize = 4096;
/// The bytes between a ship's two view parents (C's literal 0x80).
const VIEW_STRIDE: usize = 0x80;
/// A name's buffer: its bytes and the NUL.
const NAME_BYTES: usize = POST_NAME_MAX + 1;

/// The C's "<name>" failure texts of a seat.
fn fail(why: &'static core::ffi::CStr) -> bool {
    scope::fail(CText::of(why)) != 0
}

/// A global of X4's image from pilot native's base (C's X4B(pnat_base, rva)).
fn global_at(global: &Global) -> Address {
    image::address_in(c_api::native_base(), global.rva)
}

/// Entry `slot` of a vtable, read guarded (C's read_local of vtable + slot).
pub(super) fn entry(vtable: Address, slot: Slot) -> Option<Address> {
    vtable.offset(slot.0 as usize * size_of::<Address>()).read::<Address>()
}

/// X4's table of control position names: its begin and end (C's reads at 0x6cf1600 and +0x40 / +0x48);
/// None when pilot native has no base or any read fails.
fn names() -> Option<(Address, Address)> {
    if c_api::native_base().is_null() {
        return None;
    }
    let table =
        global_at(&control_post::global::POSITION_NAMES).read::<Address>().filter(|t| !t.is_null())?;
    let begin = table.offset(control_position_names::proposed::BEGIN).read::<Address>()?;
    let end = table.offset(control_position_names::proposed::END).read::<Address>()?;
    (!begin.is_null() && end.value() >= begin.value()).then_some((begin, end))
}

/// Control position `index`'s name as read: its bytes and length, None when there is none, it is too long for
/// `capacity` (NUL included) or its text cannot be read (C's reads of pslot_post_name; not yet checked).
fn read_name(index: i32, capacity: usize) -> Option<([u8; NAME_BYTES], usize)> {
    let index = usize::try_from(index).ok().filter(|&i| i > 0)?;
    let (begin, end) = names()?;
    if (end.value() - begin.value()) / NAME_ENTRY <= index {
        return None;
    }
    let at = begin.offset(NAME_ENTRY * index);
    let length = at.offset(std_string::SIZE).read::<u64>()?;
    let room = at.offset(std_string::CAPACITY).read::<u64>()?;
    let length = usize::try_from(length).ok().filter(|&n| n != 0 && n < capacity && n <= POST_NAME_MAX)?;
    // A long string's text is on the heap (its first word), a short one's inside the entry.
    let long = room >= u64::from(std_string::proposed::INLINE_CAPACITY_10);
    let text = if long { at.read::<Address>()? } else { at };
    let mut name = [0u8; NAME_BYTES];
    text.read_into(&mut name[..length]).then_some((name, length))
}

/// A post name is a lower-case letter, then lower-case letters, digits and '_'.
fn well_formed(name: &[u8]) -> bool {
    name.first().is_some_and(u8::is_ascii_lowercase)
        && name.iter().all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Control position `index`'s name into `out` (capacity bytes, NUL-ended), as X4 names it (C's
/// pslot_post_name): true for a well-formed name; `out` holds what was read also when it is not.
pub fn post_name(index: i32, out: Address, capacity: usize) -> bool {
    let Some((name, length)) = read_name(index, capacity) else {
        return false;
    };
    for (i, &byte) in name[..=length].iter().enumerate() {
        out.offset(i).store_plain(byte);
    }
    well_formed(&name[..length])
}

/// The control position named `name`, 0 none (C's pslot_post_index).
pub fn post_index(name: CText) -> i32 {
    let Some(wanted) = name.bytes().filter(|n| !n.is_empty()) else {
        return 0;
    };
    let Some((begin, end)) = names() else {
        return 0;
    };
    if (end.value() - begin.value()) / NAME_ENTRY > NAMES_MAX {
        return 0;
    }
    let count = (end.value() - begin.value()).div_ceil(NAME_ENTRY);
    (1..count)
        .find(|&i| {
            let i = i32::try_from(i).unwrap_or(i32::MAX);
            read_name(i, NAME_BYTES)
                .is_some_and(|(n, length)| well_formed(&n[..length]) && &n[..length] == wanted)
        })
        .map_or(0, |i| i32::try_from(i).unwrap_or(0))
}

/// The take's flight control byte held at the slot's own value: where it is and what it was.
struct HeldFlag {
    /// The input object's flight control byte.
    at: Address,
    /// Its value before the take.
    was: u8,
}

/// The take's flight control from the slot's store, not this client's input: X4's input object's byte set to
/// the canonical flight control when it differs (C's flag before the take); None when nothing was held.
fn hold_flight_flag() -> Option<HeldFlag> {
    let object = global_at(&input::global::MANAGER).read::<Address>().filter(|o| !o.is_null())?;
    let at = object.offset(input_manager::proposed::OBJECT_FLIGHT_CONTROL);
    let was = at.read::<u8>()?;
    let want = global_at(&player_controller::global::INPUT_FLIGHT_CONTROL).load_plain::<u8>() != 0;
    if (was != 0) == want {
        return None;
    }
    at.store_plain(u8::from(want));
    c_api::take_flags_add();
    Some(HeldFlag { at, was })
}

/// The ship's take and its controller in slot k's scope (X4's 716670 without the connection): the controller
/// X4 answers after the take, None when the take or the answer faulted.
fn take(ship: Address, adopt: bool) -> Option<Address> {
    guard::catch(Filter::AccessViolation, || {
        if !adopt {
            c_api::fn_take_call(ship);
        }
        c_api::native_controller(c_api::controller_key())
    })
    .ok()
}

/// The controller is the ship's new PlayerController: X4's vtable, its object the ship, the ship's chain
/// holds it.
fn controller_is_ships(controller: Address, ship: Address) -> bool {
    let stock = global_at(&player_controller::global::VTABLE);
    !controller.is_null()
        && controller.read::<Address>() == Some(stock)
        && controller.offset(controller::OBJECT).read::<Address>() == Some(ship)
        && construct::controller_has(ship, 0, controller.as_c().cast_const().cast::<c_void>()) == 1
}

/// The record's player side of the seat (C's writes of 716670's player part): its position, the canonical
/// assist bytes, no activity, soft target or shoot flag.
fn seat_player_side(player_object: Address, position: i32) {
    player_object.offset(player::CONTROL_POSITION).store_plain(position);
    let assist = c_api::canonical_player().offset(player::ASSIST_ACTIVITY).load_plain::<u32>();
    player_object.offset(player::ASSIST_ACTIVITY).store_plain(assist);
    player_object.offset(player::ACTIVITY).store_plain(0u32);
    player_object.offset(player::proposed::SOFT_TARGET).store_plain(0u64);
    player_object.offset(player::proposed::BYTE_6E20).store_plain(0u8);
}

/// `n` bytes from `from` to `to` (C's memcpy of a store: plain bytes).
fn copy_bytes(from: Address, to: Address, n: u32) {
    for i in 0..n as usize {
        to.offset(i).store_plain(from.offset(i).load_plain::<u8>());
    }
}

/// The seat's store: the first seat's canonical SIM block, a later seat (a suit, the way home, a respawn)
/// from it again; false when the regions do not fit the block. Any owned SharedPtr in the previous store is
/// released before overwriting, and pointer regions start zeroed so X4's UpdateEnvironment addrefs slot k's zone.
fn seat_store(s: *const PslotSlot) -> bool {
    scope_store::release_pointers(c_api::record_store(s), c_api::record_length(s));
    let first = c_api::record_first_length(s);
    if first != 0 {
        copy_bytes(c_api::record_first(s), c_api::record_store(s), first);
        scope_store::zero_pointers(c_api::record_store(s), first);
        c_api::record_length_set(s, first);
        return true;
    }
    let length = scope_store::store_init(c_api::record_store(s));
    c_api::record_length_set(s, length);
    if length == 0 {
        return false;
    }
    copy_bytes(c_api::record_store(s), c_api::record_first(s), length);
    c_api::record_first_length_set(s, length);
    true
}

/// C_k's own vtable: X4's column word, the counting thunks, the routes of slots 6/7/10 and our own entries;
/// X4's getters noted once for the thunks.
fn fill_vtable(s: *const PslotSlot) {
    let stock = global_at(&player_controller::global::VTABLE);
    c_api::vt_column_set(s, c_api::stock_column());
    c_api::vt_spare_clear(s);
    for i in 0..VT_SLOTS {
        if c_api::getter_original(i).is_null() {
            let getter = stock.offset(i as usize * size_of::<Address>()).load_plain::<Address>();
            c_api::getter_original_set(i, getter);
        }
        c_api::vt_slot_set(s, i, c_api::thunk(i));
    }
    let own: [(u32, Address); 15] = [
        (6, c_api::route6()),
        (7, c_api::route7()),
        (10, c_api::route10()),
        (33, c_api::vf33()),
        (34, c_api::vf34()),
        (35, c_api::vf35()),
        (36, c_api::vf36()),
        (49, c_api::vf49()),
        (50, c_api::vf50()),
        (14, c_api::vf14()),
        (23, c_api::vf23()),
        (51, c_api::vf51()),
        (52, c_api::vf52()),
        (53, c_api::vf53()), // the docking's questions
        (22, c_api::vf22()), // a contact of its ship
    ];
    for (i, at) in own {
        c_api::vt_slot_set(s, i, at);
    }
    scope_store::set_routes(s, false);
}

/// Slot k seated on foot in `room` with no ship of its own (C's pslot_seat_room: shipless passenger teleport).
pub fn seat_room(k: u32, room: Address) -> bool {
    let s = c_api::slot_record(k).cast_const();
    c_api::seat_untaken_set(0);
    let player_object = c_api::record_player(s);
    if player_object.is_null() || room.is_null() {
        return fail(c"no_player");
    }
    if player_object.offset(component::PARENT.offset).read::<Address>().is_none_or(|p| !p.is_null()) {
        return fail(c"player_parented");
    }
    c_api::record_roomless_set(s, 0);
    seat_player_side(player_object, 0);
    for i in 0..VECTOR_MAX {
        c_api::record_vector(s, i).store_plain(Address::NULL);
    }
    c_api::record_post_set(s, 0);
    c_api::record_ship_set(s, Address::NULL);
    c_api::record_room_set(s, Address::NULL);
    c_api::record_walk_room_set(s, room);
    c_api::slot_controller_clear(k);
    c_api::record_runtime_set(s, 0);
    if !seat_store(s) {
        return fail(c"store");
    }
    construct::seat_player(s);
    if !scope::enter(k) {
        construct::unseat_player(s);
        return fail(c"seat_scope");
    }
    if k == c_api::own_slot() {
        c_api::view_slot_player_set(player_object);
    }
    if !scope::leave(k) {
        construct::unseat_player(s);
        return fail(c"seat_leave");
    }
    c_api::record_seated_set(s, 1, 0);
    c_api::record_docked_set(s, 0, 0);
    c_api::record_at_post_set(s, 0);
    c_api::record_aboard_clear(s);
    true
}

/// Slot k seated in `ship` (C's pslot_seat_ship): X4's take of the controls in slot k's scope, C_k checked,
/// its own vtable; without a take (the untaken seat) the seat as the docked seat leaves it. False on failure.
///
/// Slot k's in the eyes of a highway from its first moment (highway_players): a ship in a highway's traffic
/// leaves it first.
pub fn seat_ship(k: u32, ship: Address) -> bool {
    let seated = if c_api::highway_take_begin(k, ship) == 0 {
        fail(c"seat_highway")
    } else {
        seat_ship_taken(k, ship)
    };
    c_api::highway_take_end();
    seated
}

/// The seat itself.
fn seat_ship_taken(k: u32, ship: Address) -> bool {
    let s = c_api::slot_record(k).cast_const();
    let untaken = c_api::seat_untaken() != 0;
    c_api::seat_untaken_set(0);
    let vtable = ship.read::<Address>().filter(|v| !v.is_null());
    let ours = vtable.is_some_and(|v| {
        entry(v, ship::slot::TAKE_CONTROL) == Some(c_api::fn_take())
            && entry(v, ship::slot::RELEASE_CONTROL) == Some(c_api::fn_release())
    });
    if !ours {
        return fail(c"ship_vtable");
    }
    let mut adopt = false;
    if !untaken && construct::controller_has(ship, CONTROLLER_CLASS, core::ptr::null()) != 0 {
        if c_api::adopt() == 0 {
            return fail(c"ship_controlled");
        }
        adopt = true;
    }
    let room = ship.offset(container::ROOM).read::<Address>().filter(|r| !r.is_null());
    let room = room.filter(|r| construct::is(r.as_c().cast::<c_void>(), ROOM_CLASS));
    c_api::record_roomless_set(s, i32::from(room.is_none()));
    let room = room.unwrap_or(ship);
    let player_object = c_api::record_player(s);
    if player_object.offset(component::PARENT.offset).read::<Address>().is_none_or(|p| !p.is_null()) {
        return fail(c"player_parented");
    }
    let Some(post) = global_at(&control_post::global::PILOT).read::<Address>() else {
        return fail(c"post");
    };
    let mut index = 0i64;
    if !post.is_null() {
        match post.offset(control_post::proposed::VECTOR_INDEX).read::<i64>() {
            Some(i) if (0..i64::from(VECTOR_MAX) - 1).contains(&i) => index = i,
            _ => return fail(c"post_index"),
        }
    }
    let position = global_at(&player::global::CONTROL_POSITION_PILOT).read::<i32>().unwrap_or(0);
    if position == 0 {
        return fail(c"pilot_position");
    }
    seat_player_side(player_object, position);
    for i in 0..VECTOR_MAX {
        c_api::record_vector(s, i).store_plain(Address::NULL);
    }
    let post_index = u32::try_from(index).unwrap_or(0);
    c_api::record_post_set(s, post_index);
    c_api::record_vector(s, post_index).store_plain(ship);
    c_api::record_ship_set(s, ship);
    c_api::record_room_set(s, room);
    c_api::record_walk_room_set(s, Address::NULL);
    c_api::slot_controller_clear(k);
    let mut runtime = [0u8; 8];
    let _ = ship.offset(8).read_into(&mut runtime);
    c_api::record_runtime_set(s, u64::from_le_bytes(runtime));
    let again = c_api::record_first_length(s) != 0;
    if !seat_store(s) {
        return fail(c"store");
    }
    construct::seat_player(s);
    if !scope::enter(k) {
        construct::unseat_player(s);
        return fail(c"seat_scope");
    }
    // The take's flight control from the slot's store (also at every later seat).
    let from_store = (c_api::first_stores() != 0 || again) && !adopt && !untaken;
    let held = if from_store { hold_flight_flag() } else { None };
    let taken = if untaken { None } else { Some(take(ship, adopt)) };
    if let Some(held) = held {
        held.at.store_plain(held.was);
    }
    let fault = taken.is_some_and(|t| t.is_none());
    let controller = taken.flatten().unwrap_or(Address::NULL);
    let ok = untaken || (!fault && controller_is_ships(controller, ship));
    if ok && !untaken {
        c_api::record_controller_set(s, controller);
    }
    if ok && adopt {
        c_api::adopted_mark(1 << (k - 1));
    }
    if ok && k == c_api::own_slot() {
        c_api::view_slot_player_set(player_object);
    }
    if ok && !untaken {
        c_api::chair_seat(k); // 716670's tail: the seat's chair activated in this scope
    }
    if ok {
        c_api::helm_seat(k); // the NPC in the seat leaves, as beside X4's own seated player
    }
    let left = scope::leave(k);
    if ok && left && c_api::helm_flush(k) == 0 {
        return fail(c"seat_helm"); // its signal, outside the scope
    }
    if !ok {
        construct::unseat_player(s);
    }
    if !left {
        return fail(c"seat_leave");
    }
    if fault {
        return fail(c"take_fault");
    }
    if !ok {
        return fail(c"take_controller");
    }
    // C_k's own vtable; a seat without a take has it too, for the controller its undocking makes.
    fill_vtable(s);
    if untaken {
        c_api::record_seated_set(s, 1, 0);
        c_api::record_docked_set(s, 1, 1);
        c_api::untaken_seats_add();
        return true;
    }
    let stock = global_at(&player_controller::global::VTABLE);
    if c_api::vtable_swap(controller, c_api::slot_vtable_copy(k), stock) == 0 {
        return fail(c"controller_vtable");
    }
    c_api::record_seated_set(s, 1, 0);
    c_api::record_docked_set(s, 0, 0);
    c_api::record_at_post_set(s, 0);
    c_api::record_aboard_clear(s);
    true
}

/// Slot k's seat in its resolved ship (C's pslot_seat): a saved secondary post, a saved on-foot start or a
/// docked ship make it the untaken seat; the join ranges marked around it.
pub fn seat(k: u32) -> bool {
    let s = c_api::slot_record(k).cast_const();
    let i = k - 1;
    if c_api::record_player(s).is_null() {
        return fail(c"no_player");
    }
    let object = c_api::resolve_object(i);
    if c_api::resolve_resolved(i) == 0 || object.is_null() || c_api::resolve_player(i) != 0 {
        return fail(c"ship_unresolved");
    }
    let mut post = 0;
    // a continued session's slot saved at a secondary post: its first seat there, untaken
    if c_api::start_post_saved(k) != 0 {
        post = post_index(c_api::start_post_text(k));
        if post == 0 {
            return fail(c"start_post");
        }
        c_api::start_post_clear(k);
        c_api::seat_untaken_set(1);
    }
    // saved on foot: untaken as the board's seat, stood up in the window (pilot_start)
    let foot = c_api::start_on_foot(k) != 0;
    if foot {
        c_api::seat_untaken_set(1);
        c_api::helm_board_set(1);
    }
    if c_api::seat_untaken() == 0 && c_api::foot_armed() != 0 && c_api::seat_docked(object) != 0 {
        c_api::seat_untaken_set(1);
        c_api::docked_seats_add();
    }
    mark(k, STEP_SEAT, false);
    let ok = seat_ship(k, object);
    mark(k, STEP_SEAT, true);
    if foot {
        c_api::helm_board_set(0);
    }
    if ok && post != 0 {
        c_api::record_player(s).offset(player::CONTROL_POSITION).store_plain(post);
        c_api::record_at_post_set(s, post);
        c_api::start_posts_add();
    }
    ok
}

/// The word at `at` from `expected` to `new` in one interlocked step (C's InterlockedCompareExchangePointer):
/// true when it held `expected`.
fn exchange(at: Address, expected: Address, new: Address) -> bool {
    let expected = expected.value() as u64;
    at.compare_exchange_u64(expected, new.value() as u64) == expected
}

/// Slot k's late seat (C's pslot_seat_live): with the live pose option both view parents of its ship cleared
/// around the seat (a joiner has no view cache), put back after.
pub fn seat_live(k: u32) -> bool {
    let object = c_api::resolve_object(k - 1);
    if c_api::seat_live_pose() == 0 || object.is_null() {
        return seat(k);
    }
    let view = |v: usize| object.offset(component::VIEW_CACHE + VIEW_STRIDE * v);
    let mut took = [Address::NULL; 2];
    for (v, kept) in took.iter_mut().enumerate() {
        let Some(parent) = view(v).read::<Address>().filter(|p| !p.is_null()) else {
            continue;
        };
        if exchange(view(v), parent, Address::NULL) {
            *kept = parent;
            c_api::seat_live_cleared_add();
        }
    }
    let ok = seat(k);
    for (v, parent) in took.into_iter().enumerate() {
        if !parent.is_null() {
            let _ = exchange(view(v), Address::NULL, parent);
        }
    }
    c_api::seat_live_seats_add();
    ok
}

/// X4 keeps a destroyed ship registered as a wreck (about 30 minutes, with its ID and its place) and makes no
/// controller for it: its state is not 0, or it is dying. A ship that cannot be read counts as one.
fn wrecked(ship: Address) -> bool {
    ship.offset(COMP_STATE_OFFSET as usize).read::<u32>() != Some(0)
        || ship.offset(component::LIFECYCLE).read::<u8>() != Some(0)
}

/// An absent slot (hot join) enrolled at E after `take`: its player at E-2, its seat at E-1, as take-2 and
/// take-1 do for the others (C's pslot_enroll_late). Its ship may be gone or a wreck by then: the slot comes in as
/// one whose ship was just lost (the death pass at E). False when a step fails, or without the respawn (161).
pub fn enroll_late(tick: u64, take: u64) -> bool {
    for k in 2..=PLAYER_SLOTS {
        let e = c_api::enroll_tick(k - 1);
        if (c_api::mask() >> (k - 1)) & 1 == 0 || c_api::slot_absent(k) == 0 || e == u64::MAX || e <= take {
            continue;
        }
        if tick.wrapping_add(2) == e && c_api::slot_player(k).is_null() && !construct::construct(k) {
            return false;
        }
        if tick.wrapping_add(1) == e && c_api::slot_seated(k) == 0 {
            let ship = c_api::resolve_object(k - 1);
            if c_api::resolve_resolved(k - 1) == 0 || ship.is_null() || wrecked(ship) {
                if c_api::respawn_armed() != 0 {
                    c_api::absent_lost_mark(k);
                    c_api::start_post_clear(k); // the lost ship's post is none of the new one's
                    c_api::late_lost_add();
                    continue;
                }
                return fail(c"absent_ship_lost");
            }
            if !seat_live(k) {
                return false; // its body follows after the settle ticks (pfbody_guard, as after a respawn)
            }
        }
    }
    true
}
