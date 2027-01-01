//! The seats' end (a release in the slot's scope, a retire with a dying ship, all at the stop), the table of
//! a slot controller's stock entries called outside its scope, the checks of every live pass, the pass and
//! the replay of slots 2..N, arming and an abnormal stop, slot k's objects for other modules. Its state (the
//! stop's wait counter, the caller ring and table) stays C (lifecycle_state.h, c_shared.h: the thunks and
//! the tests read them by name).
use core::ffi::{CStr, c_int};

use x4::data::{component, player_controller, ship};
use x4::guard::{self, Filter};
use x4::image;
use x4::{Address, CText, Row};

use super::c_api::{self, PslotSlot};
use super::types::{CALLER_RING, CALLER_TABLE, PLAYER_SLOTS, RETIRED, VT_SLOTS};
use super::{construct, hooks, pilot_post, scope, scope_store, seat, update};

/// At the start menu the old world is gone. Drop each extra reference exactly once.
pub fn drop_players() -> i32 {
    let mut count = 0;
    for k in others() {
        count += i32::from(construct::drop_player(k, c_api::slot_record(k).cast_const()));
    }
    count
}

/// The most frames a stop found off the frame thread waits for the frame thread to release the seats (C's
/// PSLOT_STOP_WAIT).
pub const STOP_WAIT: u32 = 120;

/// The C's "<name>" failure texts: false for the caller's return (C's pslot_fail).
fn fail(why: &'static CStr) -> bool {
    scope::fail(CText::of(why)) != 0
}

/// Slots 2..N.
fn others() -> core::ops::RangeInclusive<u32> {
    2..=PLAYER_SLOTS
}

/// Any of slots 2..N seated (C's `seated |= pslots[k].seated`).
fn any_seated() -> bool {
    others().any(|k| c_api::slot_seated(k) != 0)
}

/// The seat's state back to unseated: no post, nothing aboard, P_k's seat pointers back (on foot, docked).
fn unseat(s: *const PslotSlot) {
    scope_store::release_pointers(c_api::record_store(s), c_api::record_length(s));
    construct::unseat_player(s);
    c_api::record_seated_set(s, 0, 1);
    c_api::record_walking_clear(s);
    c_api::record_docked_clear(s);
    c_api::record_at_post_set(s, 0);
    c_api::record_aboard_clear(s);
    c_api::record_ship_set(s, Address::NULL);
    c_api::record_runtime_set(s, 0);
}

// ---- Release ----

/// Slot k's seat ends (C's pslot_release): its controller goes back to X4's vtable and X4's release runs in
/// the slot's scope; on foot or docked only the seat's pointers go back. False on failure.
pub fn release(k: u32) -> bool {
    let s = c_api::slot_record(k).cast_const();
    if others().contains(&k) {
        pilot_post::drop_held(k, s); // a held pilot post entry goes back with the seat
    }
    if c_api::record_seated(s) == 0 {
        return true;
    }
    // On foot (pilot_foot_slots), docked, or shipless: no controller; only the seat's pointers go back.
    if c_api::record_walking(s) != 0 || c_api::record_docked(s) != 0 || c_api::record_ship(s).is_null() {
        unseat(s);
        return true;
    }
    let ship_object = c_api::record_ship(s);
    let vtable = ship_object.read::<Address>().filter(|v| !v.is_null());
    let entry = vtable.and_then(|v| seat::entry(v, ship::slot::RELEASE_CONTROL));
    if entry != Some(c_api::fn_release()) {
        return fail(c"release_vtable");
    }
    if !scope::enter(k) {
        return fail(c"release_scope");
    }
    let stock = image::address_in(c_api::native_base(), player_controller::global::VTABLE.rva);
    let restored = c_api::vtable_swap(c_api::record_controller(s), stock, c_api::slot_vtable_copy(k)) != 0;
    let mut fault = false;
    if restored {
        c_api::own_release_add(1);
        fault = guard::catch(Filter::AccessViolation, || c_api::fn_release_call(ship_object)).is_err();
        c_api::own_release_add(-1);
        c_api::record_controller_set(s, Address::NULL);
    }
    let left = scope::leave(k);
    if !restored {
        return fail(c"release_vtable_lost");
    }
    scope_store::release_pointers(c_api::record_store(s), c_api::record_length(s));
    construct::unseat_player(s);
    c_api::record_seated_set(s, 0, 1);
    c_api::record_ship_set(s, Address::NULL);
    c_api::record_runtime_set(s, 0);
    if fault {
        return fail(c"release_fault");
    }
    left || fail(c"release_leave")
}

/// Slot k walks in another room than its seat's: its ship can go from the record without moving anybody.
fn walks_apart(s: *const PslotSlot) -> bool {
    c_api::record_seated(s) != 0
        && c_api::record_walking(s) != 0
        && c_api::record_controller(s).is_null()
        && !c_api::record_ship(s).is_null()
        && !c_api::record_walk_room(s).is_null()
}

/// Walking slot k lets go of its parked ship and stays where it stands (C's pslot_let_go): the record becomes that of
/// a walker without a ship (`seat::seat_room`), its walk, its place and its store untouched. Its caller has asked that
/// the room is not in that ship. False and nothing changed for a slot that does not walk in another room than its
/// seat's, or with a scope or a presentation open.
pub fn let_go(k: u32) -> bool {
    if !others().contains(&k) || c_api::scope_slot() != 0 || c_api::presentation_open() != 0 {
        return false;
    }
    let s = c_api::slot_record(k).cast_const();
    if !walks_apart(s) {
        return false;
    }
    pilot_post::drop_held(k, s);
    for i in 0..seat::VECTOR_MAX {
        c_api::record_vector(s, i).store_plain(Address::NULL);
    }
    c_api::record_post_set(s, 0);
    c_api::record_ship_set(s, Address::NULL);
    c_api::record_room_set(s, Address::NULL);
    c_api::record_runtime_set(s, 0);
    c_api::record_roomless_set(s, 0);
    c_api::record_docked_set(s, 0, 0);
    c_api::record_at_post_set(s, 0);
    c_api::record_aboard_clear(s);
    construct::hold_nothing(s);
    true
}

/// Slot k's ship is already being killed (C's pslot_retire): the controller stays with it under C_k's
/// vtable copy until X4 deletes it (kept as retired: readers get the last answers); the seat ends.
pub fn retire(k: u32) {
    let s = c_api::slot_record(k).cast_const();
    if others().contains(&k) {
        pilot_post::drop_held(k, s); // a held pilot post entry goes back with the seat
    }
    let next = c_api::record_retired_next(s);
    c_api::record_retired_next_set(s, next.wrapping_add(1));
    c_api::record_retired_set(s, next % RETIRED, c_api::record_controller(s));
    c_api::record_controller_set(s, Address::NULL);
    c_api::record_seated_set(s, 0, 1);
    c_api::record_docked_clear(s);
    c_api::record_at_post_set(s, 0);
    c_api::record_aboard_clear(s);
    scope_store::release_pointers(c_api::record_store(s), c_api::record_length(s));
    construct::unseat_player(s);
    c_api::record_room_set(s, Address::NULL);
    c_api::record_ship_set(s, Address::NULL);
    c_api::record_runtime_set(s, 0);
}

/// Every seat ends and the call site goes back (C's pslot_release_all, the tick after the stop).
pub fn release_all() -> bool {
    for k in others() {
        if !release(k) {
            return false;
        }
    }
    if !hooks::hook_uninstall() {
        return fail(c"hook_restore");
    }
    c_api::stage_set(CText::of(c"released"));
    true
}

// ---- Callers outside the scope ----

/// A caller's image RVA (9.00's numbers; all ones outside the image), as C's X4RB of pnat_base.
fn caller_rva(address: u64) -> u32 {
    let base = c_api::native_base().value() as u64;
    if address < base {
        return u32::MAX;
    }
    let rva = image::rva900((address - base) as usize);
    if rva < c_api::image_span() as usize { rva as u32 } else { u32::MAX }
}

/// The thunks' caller ring into the table (C's pslot_callers_drain; frame thread, every pass): out of order
/// is fine for counts; what the ring or the table could not hold is counted as dropped.
pub fn callers_drain() {
    let head = c_api::caller_head();
    let mut tail = c_api::caller_tail();
    if head.wrapping_sub(tail) > CALLER_RING {
        let lost = head.wrapping_sub(tail).wrapping_sub(CALLER_RING);
        c_api::caller_dropped_set(c_api::caller_dropped().wrapping_add(u64::from(lost)));
        tail = head.wrapping_sub(CALLER_RING);
        c_api::caller_tail_set(tail);
    }
    while tail != head {
        let at = tail & (CALLER_RING - 1);
        let slot = c_api::caller_ring_slot(at);
        let rva = caller_rva(c_api::caller_ring_address(at));
        let callers = c_api::callers();
        let found = (0..callers).find(|&i| c_api::caller_slot(i) == slot && c_api::caller_rva(i) == rva);
        let row = match found {
            Some(i) => Some(i),
            None if callers == CALLER_TABLE => None,
            None => {
                c_api::caller_set(callers, slot, rva);
                c_api::caller_count_clear(callers);
                c_api::callers_set(callers + 1);
                Some(callers)
            }
        };
        match row {
            Some(i) => c_api::caller_count_add(i),
            None => c_api::caller_dropped_set(c_api::caller_dropped().wrapping_add(1)),
        }
        tail = tail.wrapping_add(1);
        c_api::caller_tail_set(tail);
    }
}

/// "callers=<n> dropped=<n>" and " slot:caller rva:count" of the stock entries called outside the scope
/// while simulating, by slot (C's pslot_callers_text; 0 when it does not fit).
pub fn callers_text(row: &mut Row<'_>) {
    let callers = c_api::callers();
    row.append_text("callers=").append_uint(callers);
    row.append_text(" dropped=").append_u64(c_api::caller_dropped());
    for slot in 0..VT_SLOTS {
        for i in (0..callers).filter(|&i| c_api::caller_slot(i) == slot) {
            row.append_char(b' ').append_uint(slot);
            row.append_char(b':').append_hex(c_api::caller_rva(i));
            row.append_char(b':').append_u64(c_api::caller_count(i));
        }
    }
}

// ---- Checks ----

/// The universe's player is still the canonical one (C's reads of X4B(pnat_base, VPL_UNIVERSE) and its
/// singleton: both readable, the universe not none).
fn singleton_kept() -> bool {
    let canonical = c_api::canonical_player();
    scope::universe_object().is_some_and(|world| scope::singleton(world).read::<Address>() == Some(canonical))
}

/// The updates of the last frame ran; else (X4 skipped its call: slot 1 dead, or walking) slots 2..N update
/// here, the frame after. False on failure.
fn updates_done(tick: u64) -> bool {
    if c_api::update_tick().wrapping_add(1) == tick {
        return true;
    }
    // X4 skips the call when its player has no PlayerController (9fe2b4): a dead slot 1 can be there, on
    // every client, as it is simulation state; or slot 1 walks (players/on_foot/pilot_foot.h).
    if c_api::resolve_dead(0) == 0 && c_api::foot_walking() == 0 {
        return fail(c"update_missing");
    }
    let mut now = 0f64;
    if c_api::native_time(&mut now) == 0 {
        return fail(c"update_time");
    }
    c_api::pass_now_set(now.to_bits());
    c_api::pass_tick_set(tick);
    update::update_slots(now);
    true
}

/// Docked slot k's seat (pslot_ctl_end: X4 ended its controller): the first pass after checks it was a
/// docking of its own ship.
fn dock_kept(k: u32, s: *const PslotSlot) -> bool {
    if c_api::record_dock_checked(s) != 0 {
        return true;
    }
    let ship_object = c_api::record_ship(s);
    let found = c_api::resolve_found(k - 1);
    if c_api::resolve_dead(k - 1) == 0 && !found.is_null() && found != ship_object {
        return fail(c"ship_lost");
    }
    if c_api::foot_ship_docks(ship_object) == 0 {
        return fail(c"controller_lost");
    }
    c_api::record_dock_checked_set(s);
    true
}

/// Seated slot k flies its own ship (in its suit while dead: not the slot's ship) with C_k under its vtable
/// copy, and P_k is alive.
fn seat_kept(k: u32, s: *const PslotSlot) -> bool {
    let ship_object = c_api::record_ship(s);
    if c_api::resolve_dead(k - 1) == 0
        && (c_api::resolve_resolved(k - 1) == 0 || c_api::resolve_object(k - 1) != ship_object)
    {
        return fail(c"ship_lost");
    }
    let controller = c_api::record_controller(s);
    if construct::controller_has(ship_object, 0, controller.as_c().cast_const().cast()) != 1
        || controller.read::<Address>() != Some(c_api::slot_vtable_copy(k))
    {
        return fail(c"controller_lost");
    }
    let refs = c_api::record_player(s).offset(component::REFERENCE_COUNT).read::<i32>();
    if refs.is_none_or(|refs| refs < 1) {
        return fail(c"player_lost");
    }
    true
}

/// Every live pass (C's pslot_check): the call site and every seat as installed, last frame's updates done.
pub fn check(tick: u64) -> bool {
    if !hooks::hook_intact() {
        return fail(c"hook_lost");
    }
    if !updates_done(tick) {
        return false;
    }
    if !singleton_kept() {
        return fail(c"singleton_changed");
    }
    for k in others() {
        let s = c_api::slot_record(k).cast_const();
        // Not seated; on foot: no controller to check (pilot_foot_slots checks its FPC and parent).
        if c_api::record_seated(s) == 0 || c_api::record_walking(s) != 0 {
            continue;
        }
        let kept = if c_api::record_docked(s) != 0 { dock_kept(k, s) } else { seat_kept(k, s) };
        if !kept {
            return false;
        }
    }
    true
}

// ---- The pass and the replay ----

/// The slots' part of a pass (C's pslot_pass; pnat_pass, every tick): P_k built at take-2, seated at take-1,
/// checked from the take to the stop, released the tick after; false stops with 161.
pub fn pass(tick: u64) -> bool {
    if c_api::armed() == 0 {
        return true;
    }
    let take = c_api::pilot_start().wrapping_sub(c_api::suppress_lead());
    if c_api::failed() != 0 {
        return scope::fail(c_api::why()) != 0;
    }
    if tick.wrapping_add(2) == take {
        return construct::construct_all(take);
    }
    if tick.wrapping_add(1) == take {
        // one enrolled at take+1: its player now
        return hooks::seat_all(take) && seat::enroll_late(tick, take);
    }
    let stop = c_api::pilot_stop();
    if tick >= take && tick <= stop {
        if !seat::enroll_late(tick, take) {
            return false;
        }
        callers_drain();
        if !check(tick) {
            return false;
        }
        c_api::room_attention_pass(); // a seated slot's room below inroom: X4 recomputes it
        c_api::player_attention_pass();
        c_api::waypoint_pass(tick); // every player's mission waypoint from its active mission
        c_api::offer_pass(tick); // every player's mission offers discovered alike on every client
        crate::players::player_timer::fleet_pass(tick); // every company's fleets that wait for ships
        crate::players::player_timer::memory_pass(tick); // what every player has remembered long enough
        crate::perf::sector_owner::price_memory::pass(tick); // and the stations that have left a company's sight
        c_api::engine_event_pass(tick, take); // ships whose engine-parameter refresh was lost get it back
        c_api::stage_set(CText::of(c"live"));
        return true;
    }
    if tick == stop.wrapping_add(1) {
        return release_all();
    }
    true
}

/// Slot k's records of this tick replayed in its scope: the scans' frames and the UI target sweep after a
/// replay; the scope closes also when X4 throws. Some(replayed), None when the scope failed to close.
fn replay_scoped(k: u32, s: *const PslotSlot, now: f64) -> Option<bool> {
    let mut left = false;
    let replayed = guard::finally(
        || {
            let replayed = c_api::slot_replay(k, now) != 0;
            if replayed && c_api::scan_long_armed() != 0 {
                c_api::scan_long_frame_slot(k, now);
            }
            if replayed && c_api::scan_mode_armed() != 0 {
                c_api::scan_mode_frame_slot(k, now);
            }
            if replayed {
                c_api::target_sweep(c_api::record_player(s));
            }
            replayed
        },
        || left = scope::leave(k),
    );
    left.then_some(replayed)
}

/// After slot 1's replay (pstk_frame), every seated slot's events of this tick (C's pslot_replay).
pub fn replay(tick: u64) -> bool {
    if c_api::armed() == 0 {
        return true;
    }
    let mut now = 0f64;
    if c_api::native_time(&mut now) == 0 {
        return fail(c"replay_time");
    }
    for k in others() {
        let s = c_api::slot_record(k).cast_const();
        if c_api::record_seated(s) == 0 || c_api::resolve_dead(k - 1) != 0 {
            continue; // a dead slot's records are consumed and ignored, in a suit too
        }
        // neutral while enrolled until its records at H+delay (hot join), and after a drop release frame
        let framed = c_api::slot_frame_tick(k - 1) == tick;
        if c_api::slot_silent(k, tick, c_api::pilot_delay()) != 0 && !framed {
            continue;
        }
        if !framed {
            return fail(c"replay_missing");
        }
        if !scope::enter(k) {
            return fail(c"replay_scope");
        }
        let Some(replayed) = replay_scoped(k, s, now) else {
            return fail(c"replay_leave");
        };
        if c_api::helm_flush(k) == 0 {
            return false; // the NPC pilot's signals of this replay, outside the scope (stop 225)
        }
        if !replayed {
            return fail(c"replay_refused");
        }
        c_api::record_replays_add(s);
    }
    true
}

// ---- Arming and the stop ----

/// A refused arming's reason (C's pstk_arm_refuse): its answer.
fn refuse(why: &'static CStr) -> c_int {
    c_api::arm_refuse(CText::of(why))
}

/// The slots' state as arming leaves it: no seats, no failure, no hook, counters and the caller table empty.
fn arm_clear(mask: u32) {
    c_api::slots_clear();
    c_api::getters_clear();
    c_api::mask_set(mask);
    c_api::failed_clear();
    c_api::stage_set(CText::of(c"armed"));
    c_api::why_set(CText::of(c"-"));
    c_api::canonical_player_set(Address::NULL);
    c_api::update_tick_set(0);
    c_api::hook_installed_clear();
    c_api::refusal_clear();
    c_api::refusal_counters_clear();
    c_api::callers_set(0);
    c_api::caller_tail_set(c_api::caller_head());
    c_api::caller_dropped_set(0);
    c_api::stop_waits_set(0);
    c_api::canonical_gone_clear();
    c_api::leave_last_set(CText::NULL);
    c_api::leave_fails_clear();
    c_api::leave_seatless_clear();
    c_api::leave_slot_set(0);
    c_api::leave_ids_set(0, 0);
    c_api::unseat_kept_clear();
    c_api::absent_lost_clear();
    c_api::start_throttles_clear();
    c_api::room_attention_reset();
    c_api::player_attention_reset();
}

/// Arming (C's pslot_arm_using; Lua, before the first admitted tick, pins checked by the caller): slots 2..N
/// of `mask`; the same mask again is fine. 1, or pstk_arm_refuse's answer.
pub fn arm_using(mask: u32) -> c_int {
    let mask = mask & !1;
    if c_api::armed() != 0 {
        return if c_api::mask() == mask { 1 } else { refuse(c"slots_rerun") };
    }
    if mask == 0 {
        return refuse(c"slots_none");
    }
    if c_api::pilot_start() < c_api::suppress_lead() + 3 {
        return refuse(c"slots_window"); // the player needs take-2 >= 1
    }
    if c_api::factory_ready() == 0 {
        return refuse(c"slots_factory");
    }
    if c_api::fn_update_address().is_null() {
        return refuse(c"slots_fns");
    }
    arm_clear(mask);
    c_api::armed_set();
    1
}

/// An abnormal stop (C's pslot_restore): the seats released on the frame thread outside any scope, else
/// left working (their scopes stay correct) and the stage says so.
pub fn restore() {
    if c_api::armed() == 0 {
        return;
    }
    let mut seated = any_seated();
    if seated && scope_store::frame_thread() && c_api::scope_slot() == 0 {
        for k in others() {
            if c_api::slot_seated(k) != 0 {
                release(k);
            }
        }
        seated = any_seated();
    }
    if !seated {
        hooks::hook_uninstall();
    } else {
        c_api::stage_set(CText::of(c"left_seated"));
    }
}

/// A failure found outside the pass (C's pslot_stop_deferred): the seats are the frame thread's to release,
/// so the tick gate lets the frames run until its next pass stops, STOP_WAIT frames at most.
pub fn stop_deferred() -> bool {
    if c_api::armed() == 0 || !any_seated() || c_api::on_ui_thread() != 0 {
        return false;
    }
    let waits = c_api::stop_waits().wrapping_add(1);
    c_api::stop_waits_set(waits);
    waits <= STOP_WAIT
}

// ---- Slot k's objects for other modules ----

/// Slot k of 2..N while seated (the local-player work: slot k presented on client k).
fn seated(k: u32) -> Option<*const PslotSlot> {
    (others().contains(&k) && c_api::slot_seated(k) != 0).then(|| c_api::slot_record(k).cast_const())
}

/// The player of slot k of 2..N and the ship at whose controls that player sits, docked or not; None on foot. The same on
/// every PC. A ship's own list of its posts names that player inside slot k's scope alone (`pilot_post`).
pub fn at_controls(k: u32) -> Option<(Address, Address)> {
    let own = seated(k).filter(|&own| c_api::record_walking(own) == 0)?;
    Some((c_api::record_player(own), c_api::record_ship(own)))
}

/// Slot k's player while seated, NULL otherwise (C's vpl_slot_player; slot 1's is the singleton).
pub fn slot_player(k: u32) -> Address {
    seated(k).map_or(Address::NULL, |s| c_api::record_player(s))
}

/// Slot 1's player while the scope of another slot or the picture's is open: X4 has another one as its own then. None: X4's
/// own is slot 1's.
pub fn set_aside() -> Option<Address> {
    let is_open = c_api::scope_slot() != 0 || c_api::presentation_open() != 0;
    is_open.then(|| c_api::canonical_player()).filter(|own| !own.is_null())
}

/// Slot k's ship while seated, NULL otherwise (C's vpl_slot_ship).
pub fn slot_ship(k: u32) -> Address {
    seated(k).map_or(Address::NULL, |s| c_api::record_ship(s))
}

/// Slot k's PlayerController while seated, NULL otherwise (C's vpl_slot_controller).
pub fn slot_controller(k: u32) -> Address {
    seated(k).map_or(Address::NULL, |s| c_api::record_controller(s))
}

/// Slot k of 2..N seated (C's vpl_slot_seated).
pub fn slot_seated(k: u32) -> bool {
    seated(k).is_some()
}
