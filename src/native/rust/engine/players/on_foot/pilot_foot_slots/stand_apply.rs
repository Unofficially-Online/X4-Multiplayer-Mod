//! Standing up: slot k's replayed GET_UP in its scope (X4's checks, the seat's release, the first-person controller,
//! its first update, X4's placement), the stand-up's seed and settle poses, and a walker's lost ship.
use x4::Address;
use x4::data::{first_person_controller, movement_controller, player, walking_bank};
use x4::guard::{self, Filter};

use super::bank_apply;
use super::c_api;
use super::placement_apply::{Placed, place};
use super::seats_find::{fpc_of, seat_lookup};
use super::ships_resolve::ship_here;
use super::sit_apply::sit_down_at;
use super::state::{STATE, bump, slot};
use super::types::{
    BANK_BYTES, CLICK_POSITION_SHIFT, IDENTITY_POSE, Pose, SEAT_ABOARD, SEAT_CLICK, SEAT_TOLD, TOLD_ABOARD,
};
use super::{armed, at, fail_with, moves, read_object};

/// Dynamic sector loading, as `x4::perf_hooks::satt_mode` says it.
const SECTOR_LOADING: u32 = 2;

/// The stand-up's base pose from the slot's own seat's UI anchor (X4's camera holds that for its own seated player),
/// relative to `seat_at`, the room the slot is under (pslot_at); counted seeded / unseeded (pfslot_seed).
pub fn seed(player_object: Address, seat_at: Address, fpc: Address) {
    if !STATE.seed_on.is_set() {
        return;
    }
    if !c_api::has_seat_pose() || fpc.is_null() {
        bump(&STATE.unseeded);
        return;
    }
    let mut out = [Address::NULL; 2];
    seat_lookup(player_object, &mut out);
    let position = player_object.offset(player::CONTROL_POSITION).load_plain::<i32>();
    let mut base = Pose::ZERO;
    base.floats[4] = 1.0;
    base.floats[9] = 1.0;
    base.floats[14] = 1.0;
    let [target, connection] = out;
    if target.is_null()
        || connection.is_null()
        || c_api::seat_pose(target, &mut base, seat_at, &position) == 0
    {
        bump(&STATE.unseeded);
        return;
    }
    fpc.offset(first_person_controller::BASE_POSE).store_plain(base.floats);
    bump(&STATE.seeded);
}

/// STOPGAP: a seated controller's own pose set to the end state of X4's seated glide, identity, at each placing
/// stand-up before the seed; counted settled (pfslot_settle).
pub fn settle(fpc: Address) {
    if !STATE.settle_on.is_set()
        || fpc.is_null()
        || fpc.offset(first_person_controller::SEATED).load_plain::<u8>() == 0
    {
        return;
    }
    let own = fpc.offset(movement_controller::POSE);
    let identity = IDENTITY_POSE.map(f32::to_bits);
    if own.load_plain::<[u32; 16]>() == identity {
        return;
    }
    own.store_plain(identity);
    bump(&STATE.settled);
}

/// What the guarded part of a stand-up made.
struct Made {
    /// The first-person controller, null none.
    fpc: Address,
    /// Where the placement put the player (placing stand-ups only).
    placed: Placed,
}

/// The guarded part: X4's FPC, its character into this sector's scene, its first update at the seat, then the
/// settle, the seed and the placement when `placing` (pfslot_stand's __try block).
fn make_and_place(k: u32, now: f64, placing: bool, made: &mut Made) {
    let player_object = c_api::slot_player(k);
    c_api::make_fpc(player_object);
    made.fpc = fpc_of(c_api::slot_player(k));
    if made.fpc.is_null() {
        return;
    }
    c_api::rescene(made.fpc); // a character made in an earlier walk: into this sector's scene
    if made.fpc.offset(first_person_controller::READY).load_plain::<u8>() == 0 {
        let mut pose = Pose::ZERO;
        c_api::pose_at(made.fpc, &mut pose, now, 1);
    }
    if placing {
        settle(made.fpc);
        seed(c_api::slot_player(k), c_api::slot_at(k), made.fpc);
        made.placed = place(k);
    }
}

/// Slot k stands up in its scope (its seat's controller gone): FPC, first update, placement when `placing`, this
/// client's first-person flags held; then position none, first person on, its bank started (pfslot_stand).
pub fn stand(k: u32, now: f64, placing: bool, placed: &mut Placed) -> bool {
    let walk = slot(k);
    let requested = at(walking_bank::global::CONTEXTS_REQUESTED.rva);
    let share = at(walking_bank::global::SEAT_COUNT.rva);
    let was_requested = requested.load_plain::<u8>();
    let was_share = share.load_plain::<u32>();
    requested.store_plain::<u8>(1);
    share.store_plain::<u32>(0);
    let mut made = Made { fpc: Address::NULL, placed: Placed::Nowhere };
    let faulted =
        guard::catch(Filter::AccessViolation, || make_and_place(k, now, placing, &mut made)).is_err();
    requested.store_plain(was_requested);
    share.store_plain(was_share);
    if faulted {
        return fail_with(c"slot_stand_fault");
    }
    let fpc = made.fpc;
    if fpc.is_null() {
        return fail_with(c"slot_fpc");
    }
    if fpc.offset(first_person_controller::READY).load_plain::<u8>() == 0 {
        return fail_with(c"slot_fpc_first_update");
    }
    let none = at(player::global::CONTROL_POSITION_NONE.rva).load_plain::<i32>();
    c_api::slot_player(k).offset(player::CONTROL_POSITION).store_plain(none);
    // Standing clears the player's controlled-object entry even on paths without Controllable::ReleaseControl
    // (docked stand-up and spacesuit boarding), so a walking player never falsely claims ship.controlled.
    c_api::clear_seat_vector(k);
    fpc.offset(first_person_controller::SEATED).store_plain::<u8>(0);
    c_api::slot_player(k).offset(player::proposed::FIRST_PERSON_CONTROLS).store_plain::<u8>(1);
    bank_apply::start(1); // the live bank is slot k's in this scope
    walk.fpc.set(fpc);
    walk.walking.set(1);
    c_api::set_slot_walking(k, 1);
    walk.stood_tick.set(c_api::issued());
    bump(&walk.stood);
    *placed = made.placed;
    true
}

/// The conversation manager blocks slot `k` from standing up (another player's owned conversation does not).
fn conversation_busy(k: u32) -> bool {
    c_api::blocks_stand(k) != 0
}

/// The seat's controller released in scope k, as pilot_slots' release does at the stop: X4's release under X4's
/// vtable again; false on a failure.
fn release_seat(k: u32) -> bool {
    let ship = c_api::slot_ship(k);
    let entry = read_object(ship).and_then(|vtable| super::read_pointer(c_api::release_entry(vtable)));
    if entry != Some(c_api::release_function()) {
        return fail_with(c"slot_release_vtable");
    }
    let release = entry.unwrap_or(Address::NULL);
    let copy = c_api::slot_vtable_copy(k);
    let vtable = c_api::controller_vtable();
    let controller = c_api::slot_controller(k);
    if controller.compare_exchange_u64(copy.value() as u64, vtable.value() as u64) != copy.value() as u64 {
        return fail_with(c"slot_controller_vtable");
    }
    c_api::own_release_begin();
    let faulted = guard::catch(Filter::AccessViolation, || c_api::call_with_ship(release, ship)).is_err();
    c_api::own_release_end();
    c_api::set_slot_controller(k, Address::NULL);
    if faulted {
        return fail_with(c"slot_release_fault");
    }
    true
}

/// Slot k's replayed GET_UP in its scope. Walking, the key does nothing (as X4's own); a seat click sits it down;
/// seated: X4's own checks, the release and the stand-up (pfslot_get_up). False only on a failure.
pub fn get_up(k: u32, now: f64, value: u32) -> bool {
    if !moves(k) || !armed() || c_api::scope_slot() != k || c_api::frame_thread() == 0 {
        return fail_with(c"slot_scope");
    }
    if value != 0 && (value & 0xff) != SEAT_CLICK {
        return fail_with(c"slot_getup_value");
    }
    let walk = slot(k);
    bump(&walk.getups);
    if value != 0 {
        // a seat click; above the low byte the seat's control position plus one (0: the pilot's), or the pilot's
        // seat as told
        bump(&STATE.seat_clicks);
        if walk.walking.get() != 0 {
            let above = value >> CLICK_POSITION_SHIFT;
            let told = if (SEAT_TOLD + 1..=SEAT_TOLD + 3).contains(&above) { above - SEAT_TOLD } else { 0 };
            if told == 0 && (SEAT_ABOARD..2 * SEAT_ABOARD).contains(&above) {
                let named = (above - SEAT_ABOARD) as i32;
                return sit_down_at(k, if named != 0 { named - 1 } else { 0 }, TOLD_ABOARD);
            }
            let position = if above != 0 && told == 0 { above as i32 - 1 } else { 0 };
            // sector loading on: this click means the slot's own ship (another one's goes as an event, ui_compslot),
            // whatever room this PC has it in
            if x4::perf_hooks::satt_mode() == SECTOR_LOADING && !ship_here(k).is_null() {
                c_api::body_walk_home(k);
            }
            return sit_down_at(k, position, told as i32);
        }
        bump(&walk.ignored);
        return true;
    }
    if walk.walking.get() != 0 {
        bump(&walk.ignored);
        bump(&STATE.walk_keys);
        return true; // as X4's own player: nothing
    }
    let unseated = c_api::slot_seated(k) == 0
        || (c_api::slot_controller(k).is_null() && c_api::slot_docked(k) == 0)
        || c_api::pilot_dead(k) != 0;
    if unseated {
        bump(&walk.ignored);
        return true;
    }
    if conversation_busy(k) {
        bump(&walk.kept);
        return true;
    }
    let player_object = c_api::slot_player(k);
    let may = guard::catch(Filter::AccessViolation, || c_api::may_stand(player_object));
    let Ok(may) = may else {
        return fail_with(c"slot_may_stand_fault");
    };
    if may == 0 {
        bump(&walk.kept);
        return true;
    }
    let from_dock = c_api::slot_docked(k) != 0 && c_api::slot_controller(k).is_null();
    if !from_dock && !release_seat(k) {
        return false;
    }
    if c_api::slot_aboard(k).is_null() {
        // another ship's post: its NPC pilot is none of this slot's
        c_api::helm_stand(k); // X4's signal to the ship's NPC pilot: back to its chair
        if c_api::helm_failed() != 0 {
            return false;
        }
    }
    let mut placed = Placed::Nowhere;
    if !stand(k, now, true, &mut placed) {
        return false;
    }
    let from_post = from_dock && c_api::slot_at_post(k) != 0;
    if from_dock {
        c_api::set_slot_docked(k, 0);
        bump(if from_post { &STATE.post_getups } else { &STATE.dock_getups });
        c_api::set_slot_at_post(k, 0);
        c_api::set_slot_aboard(k, Address::NULL);
    }
    if !from_post {
        // In a dock, too: X4's own stand-up tells it wherever the ship is.
        c_api::vehicle_control(k, 0); // MD: its player left the ship's controls
    }
    bump(if placed != Placed::Nowhere { &walk.placed } else { &walk.unplaced });
    if placed == Placed::Tagged {
        bump(&walk.tagged);
    }
    true
}

/// The death module: slot k's ship went while it walked. The walk ends where it is, as a sit-down leaves P_k but
/// without a take (pfslot_lose).
pub fn lose(k: u32) {
    if !moves(k) {
        return;
    }
    let walk = slot(k);
    if !armed() || walk.walking.get() == 0 {
        return;
    }
    let fpc = walk.fpc.get();
    if !fpc.is_null() {
        fpc.offset(first_person_controller::SEATED).store_plain::<u8>(1);
    }
    let player_object = c_api::slot_player(k);
    if !player_object.is_null() {
        player_object.offset(player::proposed::FIRST_PERSON_CONTROLS).store_plain::<u8>(0);
    }
    walk.bank.set([0; BANK_BYTES]); // outside any scope the store is slot k's bank
    walk.walking.set(0);
    bump(&walk.lost);
}
