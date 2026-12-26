//! A walking slot's move: in its scope, the upward pointer to the room and X4's room handler with X4's place; and
//! X4's own handler with its first test of the room.
use x4::guard::{self, Filter};
use x4::{Address, CText, Ordering, data};

use super::c_api;
use super::state::STATE;
use super::{fail, fold_digest};

/// One TeleportEvent as X4 dispatches it to slot 76 (the handler's arguments after `self`).
#[derive(Clone, Copy)]
pub struct Teleport {
    /// The event's target (the listener itself when it is for this entity).
    pub target: Address,
    /// The game time handed over.
    pub time: f64,
    /// The room X4 moves the entity into.
    pub room: Address,
    /// X4's place in the room (position first), NULL none.
    pub place: Address,
    /// The control flag (a control position's move).
    pub control: u8,
    /// The posted flag (handed to the success event).
    pub posted: u8,
    /// The bare flag (no place).
    pub bare: u8,
}

/// X4's handler for `entity` (or a test's in its place) (ptele_x4).
pub fn call_x4(entity: Address, event: &Teleport) {
    c_api::call_handler(entity, event);
}

/// X4's handler's own first test of the room (0x705346..): there, not flagged, and its accepts_teleport answer
/// (a test's stand-in when set); a fault in that call refuses (ptele_room_takes).
pub fn room_takes(room: Address) -> bool {
    if room.is_null() {
        return false;
    }
    match room.offset(data::room::proposed::TELEPORT_REFUSED.offset).read::<i32>() {
        Some(0) => {}
        _ => return false,
    }
    if c_api::room_ok_test_set() {
        return c_api::room_ok_test(room) != 0;
    }
    let vtable = match room.read::<Address>() {
        Some(vtable) if !vtable.is_null() => vtable,
        _ => return false,
    };
    // C's call through the entry inside __try: a NULL entry faults there and is taken like any fault.
    let answer = guard::catch(Filter::AccessViolation, || {
        let entry = vtable.offset(data::room::slot::ACCEPTS_TELEPORT.offset()).load_plain::<Address>();
        entry.as_c_fn::<c_api::RoomAskFn>().map(|ask| c_api::call_room_ask(ask, room))
    });
    matches!(answer, Ok(Some(ok)) if ok != 0)
}

/// MD's U::TeleportSuccessfulEvent on slot `slot`'s player at once, in its scope (X4's order: after the move,
/// after the room notices); only when the MD events are on and X4's game time reads (ptele_teleported).
pub fn post_teleported(slot: u32, was: u64, is: u64, flag: u8) {
    let mut now = 0f64;
    if (c_api::events_more() == 0 && c_api::event_test() == 0)
        || is == 0
        || c_api::time_set() == 0
        || c_api::time_now(&mut now) == 0
    {
        return;
    }
    c_api::event_teleported(slot, was, is, flag, now);
}

/// Why a walking slot's move is held before anything is changed, in C's order of checks; None: it can go.
fn held_before(slot: u32, event: &Teleport) -> Option<&'static str> {
    if c_api::slot_seated(slot) == 0 {
        return Some("unseated");
    }
    if c_api::slot_dead(slot) != 0 {
        return Some("dead");
    }
    if c_api::death_armed() != 0 && c_api::death_out(slot) != 0 {
        return Some("suit");
    }
    if c_api::slot_walking(slot) == 0 || c_api::walking_fpc(slot).is_null() {
        return Some("seated");
    }
    if (c_api::body_mask() >> (slot - 1)) & 1 != 0 {
        return Some("body");
    }
    if c_api::slot_ship_dying(slot) != 0 {
        return Some("dying");
    }
    if event.control != 0 {
        return Some("control");
    }
    if event.bare != 0 || event.place.is_null() {
        return Some("no_place");
    }
    if !room_alive_and_placed(event.room) {
        return Some("room");
    }
    None
}

/// The room is alive (lifecycle 0) and hangs in the universe, both bytes read (the "room" check of the move and
/// the board).
pub fn room_alive_and_placed(room: Address) -> bool {
    match room.offset(data::component::LIFECYCLE).read::<u8>() {
        Some(0) => {}
        _ => return false,
    }
    !matches!(room.offset(data::component::IN_UNIVERSE.offset).read::<u8>(), None | Some(0))
}

/// X4's original handler for the event's player as the bodies' guard delivers it: the room, the place and the
/// posted flag; not into control, with a place (ptele_deliver). `context` is the move's `Teleport`.
extern "C" fn deliver(player: *mut x4::c::void, context: *mut x4::c::void) {
    // enter_room passes its own `Teleport`, alive for the guarded call.
    let event = x4::c::refer(context.cast_const().cast::<Teleport>()).expect("ptele_deliver context");
    let player = Address::new(player as usize);
    call_x4(player, &Teleport { target: player, control: 0, bare: 0, ..*event });
}

/// A C reason as the row's text (the bodies' and this module's whys are static literals).
fn text_str(why: CText) -> &'static str {
    why.bytes().and_then(|bytes| core::str::from_utf8(bytes).ok()).unwrap_or("?")
}

/// native_gate_teleport_room_entry, in the walking slot's scope: X4's original handler on a connected, guarded
/// player, parked again before leaving. None done, else the why (ptele_enter_room).
fn enter_room(slot: u32, old: Address, event: &Teleport) -> Option<CText> {
    // X4 needs a real source connection for the old room ID and for removal from that room, and the destination
    // must already be the character's scene when the handler places it. X4 owns the change of room, the placement
    // of the walking character and the success event. The parent is left alone on an incomplete disconnect (the
    // stop path releases a listed player).
    let player = c_api::slot_player(slot);
    if c_api::slot_listed(player) != 0 {
        return Some(CText::of(c"slot_connected"));
    }
    player.offset(data::component::PARENT.offset).store_plain(Address::NULL);
    let mut fault: i32 = 0;
    let mut why = c_api::body_call_into(slot, old, &mut fault);
    if why.is_null() && fault == 0 && c_api::body_parent(slot) != old {
        why = CText::of(c"teleport_source");
    }
    if why.is_null() && fault == 0 {
        c_api::fpc_rescene_at(c_api::walking_fpc(slot), event.room);
        let deliver = Address::new(deliver as *const () as usize);
        let context = Address::new(core::ptr::from_ref(event) as usize);
        why = c_api::body_guarded(slot, event.room, &mut fault, deliver, context);
    }
    let parent = c_api::body_parent(slot);
    if fault != 0 || parent == Address::new(1) {
        return Some(CText::of(c"teleport_fault"));
    }
    if why.is_null() && parent != event.room {
        why = CText::of(c"teleport_arrival");
    }
    let mut level = -1;
    if !parent.is_null() {
        level = player.offset(data::component::ATTENTION.offset).read::<i32>().unwrap_or(-1);
        let off = c_api::body_park_call(slot, &mut fault);
        if fault != 0 {
            return Some(CText::of(c"teleport_fault"));
        }
        if !c_api::body_parent(slot).is_null() {
            return Some(if off.is_null() { CText::of(c"teleport_park") } else { off });
        }
        if why.is_null() {
            why = off;
        }
    }
    let room = if why.is_null() { event.room } else { old };
    player.offset(data::component::PARENT.offset).store_plain(room);
    c_api::set_walk_room(slot, if room == c_api::slot_room(slot) { Address::NULL } else { room });
    if why.is_null() {
        c_api::body_park_in(slot, room, level);
        return None;
    }
    Some(why)
}

/// Slot `slot`'s move: None done, else why it was held (ptele_apply).
pub fn apply(slot: u32, event: &Teleport) -> Option<&'static str> {
    if let Some(why) = held_before(slot, event) {
        return Some(why);
    }
    let player = c_api::slot_player(slot);
    let old = match player.offset(data::component::PARENT.offset).read::<Address>() {
        Some(old) if !old.is_null() && old == c_api::slot_at(slot) => old,
        _ => return Some("moved"),
    };
    if !c_api::room_handler_set() {
        return Some("functions");
    }
    let own = c_api::scope_slot() == slot;
    if !own && (c_api::scope_slot() != 0 || c_api::slot_enter(slot) == 0) {
        return Some("scope");
    }
    let was = c_api::up_id(old, data::class_id::proposed::ROOM as i32);
    let is = event.room.offset(data::component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    c_api::arrival_note(slot, event.room); // view scenes: the arrival's sector gets its scene at once
    let mut why = None;
    let mut fault = false;
    if STATE.room_entry.get() != 0 {
        why = enter_room(slot, old, event);
        if let Some(text) = why {
            STATE.failed_slot.set(slot);
            fail(text);
        }
    } else {
        player.offset(data::component::PARENT.offset).store_plain(event.room);
        c_api::set_walk_room(
            slot,
            if event.room == c_api::slot_room(slot) { Address::NULL } else { event.room },
        );
        // X4's own: the player in that room, so the place and the events.
        fault = guard::catch(Filter::AccessViolation, || {
            c_api::call_room_handler(player, player, event.time, event.room, event.place);
        })
        .is_err();
        if !fault {
            c_api::room_notice(slot, old, event.room);
            post_teleported(slot, was, is, event.posted);
        }
    }
    if !own && c_api::slot_leave(slot) == 0 {
        fail(c_api::leave_named(CText::of(c"teleport_leave")));
    }
    if let Some(text) = why {
        return Some(text_str(text));
    }
    if fault {
        fail(CText::of(c"teleport_fault"));
        return Some("fault");
    }
    let mut at = [0u32; 3];
    let _ = event.place.read_slice(&mut at); // the place's position, as bits
    fold_digest(&[
        c_api::issued(),
        u64::from(slot),
        is,
        u64::from(at[0]) | (u64::from(at[1]) << 32),
        u64::from(at[2]),
    ]);
    STATE.slots[slot as usize].room.set(is);
    STATE.slots[slot as usize].applied.fetch_add(1, Ordering::SeqCst);
    STATE.counts.applied.fetch_add(1, Ordering::SeqCst);
    None
}
