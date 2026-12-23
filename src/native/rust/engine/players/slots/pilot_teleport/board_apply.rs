//! A suited slot's event at a ship is noted, and the death module's pass boards it the next tick: the suit off,
//! seated without a take in the ship it left, on foot where X4 puts its player.
use x4::guard::{self, Filter};
use x4::{Address, CText, Ordering, data};

use super::c_api;
use super::fold_digest;
use super::move_apply::{Teleport, post_teleported, room_alive_and_placed};
use super::state::STATE;
use super::types::BOARD_MARK;

/// The board's way: armed and live, and the pieces it needs (ptele_board_on).
pub fn board_on() -> bool {
    STATE.armed.get() != 0
        && STATE.installed.get() != 0
        && c_api::failed() == 0
        && c_api::foot_armed() != 0
        && c_api::body_armed() != 0
        && c_api::room_handler_set()
}

/// A suited slot's event (the board): noted for the pass; None noted, else why it was held (ptele_board_note).
pub fn note(slot: u32, event: &Teleport) -> Option<&'static str> {
    if c_api::slot_seated(slot) == 0 || c_api::slot_dead(slot) != 0 || c_api::death_lost(slot) != 0 {
        return Some("suit");
    }
    if event.control != 0 {
        return Some("control");
    }
    if event.bare != 0 || event.place.is_null() {
        return Some("no_place");
    }
    let id = match event.room.offset(data::component::RUNTIME_ID.offset).read::<u64>() {
        Some(id) if id != 0 && room_alive_and_placed(event.room) => id,
        _ => return Some("room"),
    };
    if c_api::under(event.room, c_api::slot_ship(slot)) != 0 {
        return Some("suit");
    }
    let noted = &STATE.slots[slot as usize];
    noted.board.set(1);
    noted.board_flag.set(event.posted);
    noted.board_room.set(event.room);
    noted.board_id.set(id);
    noted.board_tick.set(c_api::issued());
    // C's memcpy of X4's whole place record: plain reads, a fault there faults as C's.
    for (i, float) in noted.board_place.floats.iter().enumerate() {
        float.set(event.place.offset(i * size_of::<f32>()).load_plain::<f32>());
    }
    STATE.counts.board_noted.fetch_add(1, Ordering::SeqCst);
    None
}

/// The noted board can still be done: suit, slot and same room alive (not inside suit); game time into `now`.
fn still_due(slot: u32, room: Address, suit: Address, home: Address, now: &mut f64) -> Option<u64> {
    if c_api::slot_seated(slot) == 0
        || suit.is_null()
        || suit == home
        || c_api::under(room, suit) != 0
        || c_api::slot_player(slot).is_null()
        || c_api::slot_dead(slot) != 0
        || c_api::death_lost(slot) != 0
        || room.is_null()
    {
        return None;
    }
    let id = room.offset(data::component::RUNTIME_ID.offset).read::<u64>()?;
    if id != STATE.slots[slot as usize].board_id.get()
        || !room_alive_and_placed(room)
        || c_api::time_now(now) == 0
    {
        return None;
    }
    Some(id)
}

/// Kills the suit as X4's handler kills the player's old suit (Kill through its vtable, method "removed"), when its
/// vtable reads.
fn kill_suit(suit: Address, now: f64) {
    let Some(vtable) = suit.read::<Address>() else { return };
    if vtable.is_null() {
        return;
    }
    let entry = vtable.offset(data::component::slot::KILL.offset()).load_plain::<Address>();
    let kill = entry.as_c_fn::<c_api::KillFn>().expect("the suit's Kill");
    c_api::call_kill(kill, suit, data::component::proposed::KILL_METHOD_REMOVED, now);
}

/// Seat untaken in the home ship (keeping the NPC pilot), or shipless in `room` when no home ship exists.
fn seat_untaken(slot: u32, home: Address, room: Address) -> bool {
    if home.is_null() {
        return c_api::seat_room(slot, room, CText::of(c"board")) != 0;
    }
    c_api::set_seat_untaken(1);
    c_api::set_helm_board(1);
    let seated = c_api::seat_as(slot, c_api::death_home(slot), CText::of(c"board"), 1);
    c_api::set_helm_board(0);
    c_api::set_seat_untaken(0);
    seated != 0
}

/// The death module's why, and the board's "failed" answer.
fn refuse(why: CText) -> bool {
    c_api::set_death_why(why);
    false
}

/// The board, from the death module's pass outside every scope: true done or nothing due (X4 asks again), false
/// failed (pdeath_why names it) (ptele_board).
pub fn board(slot: u32) -> bool {
    let noted = &STATE.slots[slot as usize];
    if noted.board.get() == 0 {
        return true;
    }
    noted.board.set(0);
    let room = noted.board_room.get();
    let suit = c_api::slot_ship(slot);
    let home = c_api::home_ship(slot);
    let mut now = 0f64;
    let Some(id) = still_due(slot, room, suit, home, &mut now) else {
        STATE.counts.board_gone.fetch_add(1, Ordering::SeqCst);
        return true;
    };
    // The suit, as the way home leaves it (pilot_death's pass): its body off it, its seat's pointers back, killed.
    let (mut left_object, mut left_room) = (0u64, 0u64);
    let mut left_class = data::component::proposed::CLASS_NONE;
    c_api::vehicle_where(slot, &mut left_object, &mut left_room);
    let mut control_id = 0u64;
    c_api::control_of(suit, &mut control_id, &mut left_class);
    if c_api::body_release(slot) == 0 {
        return refuse(c_api::body_why());
    }
    if c_api::slot_release(slot) == 0 {
        return refuse(c_api::slot_why());
    }
    kill_suit(suit, now);
    if !seat_untaken(slot, home, room) {
        return false;
    }
    // Clear the transient docked/post flags and controlled-object entry before entering slot k's scope so
    // pslot_post_enter_cell does not claim the ship's pilot post and the boarding player never claims ship
    // controls while a hired NPC captain occupies the pilot chair. (Saved-on-foot starts keep the vector
    // populated through pres_start at pilot_start and clear it inside pfslot_stand at pilot_start+PSTART_LAG.)
    c_api::clear_slot_post(slot);
    c_api::clear_seat_vector(slot);
    if c_api::slot_enter(slot) == 0 {
        return refuse(CText::of(c"board_scope"));
    }
    // Then on foot where X4 puts its own player, in its scope.
    let stood = c_api::foot_stand(slot, now) != 0;
    let mut fault = false;
    if stood {
        c_api::clear_slot_post(slot);
        c_api::arrival_note(slot, room);
        let player = c_api::slot_player(slot);
        player.offset(data::component::PARENT.offset).store_plain(room);
        c_api::set_walk_room(slot, if room == c_api::slot_room(slot) { Address::NULL } else { room });
        let player = c_api::slot_player(slot);
        let place = c_api::board_place(slot);
        fault = guard::catch(Filter::AccessViolation, || {
            c_api::call_room_handler(player, player, now, room, place);
        })
        .is_err();
        if !fault {
            c_api::body_park_in(slot, room, -1);
        }
    }
    let left = c_api::slot_leave(slot) != 0;
    if !stood {
        return refuse(c_api::foot_why());
    }
    if fault {
        return refuse(CText::of(c"board_fault"));
    }
    if !left {
        return refuse(c_api::leave_named(CText::of(c"board_leave")));
    }
    // MD, in X4's order for its own player: the object and the room (deferred), the teleport at once, the suit's
    // controls left.
    if c_api::events_on() != 0 || c_api::event_test() != 0 {
        let player = c_api::slot_player(slot);
        let object = c_api::up_id(room, data::class_id::proposed::OBJECT as i32);
        c_api::event_post_object(player, left_object, object, now);
        c_api::event_post_room(c_api::slot_player(slot), left_room, id, now);
    }
    post_teleported(slot, left_room, id, noted.board_flag.get());
    c_api::control_id(slot, 0, left_object, left_class);
    c_api::death_home_done(slot);
    let at: [u32; 3] = core::array::from_fn(|i| noted.board_place.floats[i].get().to_bits());
    fold_digest(&[
        c_api::issued(),
        u64::from(slot) | BOARD_MARK,
        id,
        u64::from(at[0]) | (u64::from(at[1]) << 32),
        u64::from(at[2]),
    ]);
    noted.room.set(id);
    STATE.counts.board_done.fetch_add(1, Ordering::SeqCst);
    true
}
