//! A player's Move through the wrapper (C's pt_move, pt_run, pt_run_one, pt_first_call): X4's Move unchanged
//! outside an admitted frame on the UI thread; inside one, the first deadline set at a player's first call,
//! the slot's scope and the Move keyed by move_rng, the fires counted, then the slots' parked players' Moves.
use x4::c::{Opaque, c_uint};
use x4::data::player::FLEET_REBUILD_DUE;
use x4::data::thread_state::{GAME_TIME, INITIALIZED};
use x4::{Address, Ordering, image, os, perf_hooks, tls};

use super::state::{CALLS, STATE};
use super::types::{FIRST, HazardFn, MoveFn, OBJECTS, STAND_IN_TAG};
use super::{c_api, fleet_pass, memory_pass};

/// X4's autopilot failure deadline in the player (read beside the first deadline for the status).
const AUTOPILOT_DUE: usize = x4::data::player::AUTOPILOT_FAILURE_DUE;

/// An object's place in the table: new (now recorded), known, or no room (C's 1, 0, -1).
enum Seen {
    /// Not seen before; now recorded.
    New,
    /// Already in the table.
    Known,
    /// Not in the table, and the table has no room.
    Full,
}

/// Records `object` at its first call while the table has room.
fn first_call(object: Address) -> Seen {
    let count = STATE.object_count.get() as usize;
    if (0..count).any(|i| STATE.objects.at(i) == object) {
        return Seen::Known;
    }
    if count >= OBJECTS {
        return Seen::Full;
    }
    STATE.objects.set_at(count, object);
    STATE.object_count.set(count as u32 + 1);
    Seen::New
}

/// The thread's time from its TLS block: its ready byte set and its game time finite (C's two read_local).
fn thread_now(tls_block: Address) -> Option<f64> {
    if tls_block.is_null() || tls_block.offset(INITIALIZED).read::<u8>()? == 0 {
        return None;
    }
    tls_block.offset(GAME_TIME).read::<f64>().filter(|now| now.is_finite())
}

/// In an admitted frame on the UI thread (C's `stats.active && boot_phase == 3 && stats.issued && UI
/// thread`).
fn admitted_frame() -> bool {
    c_api::stats_active() != 0
        && c_api::boot_phase() == 3
        && c_api::stats_issued() != 0
        && os::thread_id() == c_api::ui_thread()
}

/// Sector loading's mode that is on.
const SECTOR_LOADING: u32 = 2;

/// X4's vfunc674, or a test's stand-in.
fn original_move() -> MoveFn {
    STATE
        .original_override
        .get()
        .or_else(|| image::address(x4::data::player::proposed::function::MOVE.rva).as_c_fn::<MoveFn>())
        .expect("U::Player::vfunc674")
}

/// The Move X4 calls through the entry, with this thread's TLS block.
pub fn entry(object: Opaque) {
    run(original_move(), object, tls::x4_block());
}

/// Sector loading on: X4 reaches its own player's Move only on the PCs whose world that player is in, so the parked
/// players' Moves cannot hang on it. They run here, once a step on every PC (pilot_slots' updates, frame thread, no
/// scope open); pilot_foot_body names the players of this PC's world.
pub fn parked_moves() {
    if STATE.installed.is_set() && perf_hooks::satt_mode() == SECTOR_LOADING {
        run_parked(original_move(), Opaque::NULL, tls::x4_block());
    }
}

/// The player's Move, then the parked ones behind it.
pub fn run(original: MoveFn, object: Opaque, tls_block: Address) {
    run_one(original, object, tls_block);
    run_parked(original, object, tls_block);
}

/// In an admitted frame on the UI thread, with pilot_foot_body's list set: the Move of each slot's player X4 does not
/// reach, behind `object` or (none) at the slots' updates, driven first when the thread's time is readable.
fn run_parked(original: MoveFn, object: Opaque, tls_block: Address) {
    let Some(parked) = STATE.hooks.slot_parked.get() else {
        return;
    };
    if !admitted_frame() {
        return;
    }
    let mut more = [Opaque::NULL; OBJECTS];
    let n = parked(object, more.as_mut_ptr(), OBJECTS as c_uint) as usize;
    for &other in &more[..n] {
        if let (Some(drive), Some(now)) = (STATE.hooks.slot_drive.get(), thread_now(tls_block)) {
            drive(other, now);
        }
        run_one(original, other, tls_block);
    }
}

/// The hazard hooks as read once at the Move's start (C's two const copies), when both are set and the Move
/// runs on the UI thread of an active session.
type Hazard = Option<(HazardFn, HazardFn)>;

/// X4's Move with the hazard hooks around it (tick 0 and index 0: outside the frame or the table).
fn plain_move(original: MoveFn, object: Opaque, hazard: Hazard) {
    if let Some((before, _)) = hazard {
        before(object, 0, 0);
    }
    original(object);
    if let Some((_, after)) = hazard {
        after(object, 0, 0);
    }
}

/// One player's Move (C's pt_run_one).
fn run_one(original: MoveFn, object: Opaque, tls_block: Address) {
    CALLS.fetch_add(1, Ordering::SeqCst);
    let hooks = &STATE.hooks;
    let hazard = match (hooks.hazard_before.get(), hooks.hazard_after.get()) {
        (Some(before), Some(after))
            if c_api::stats_active() != 0 && os::thread_id() == c_api::ui_thread() =>
        {
            Some((before, after))
        }
        _ => None,
    };
    if !admitted_frame() {
        plain_move(original, object, hazard);
        return;
    }
    let player = Address::new(object.value());
    let due_at = player.offset(FLEET_REBUILD_DUE);
    let (Some(now), Some(mut due)) = (thread_now(tls_block), due_at.read::<f64>()) else {
        STATE.counts.unreadable.bump();
        plain_move(original, object, hazard);
        return;
    };
    STATE.counts.admitted.bump();
    match first_call(player) {
        Seen::Full => STATE.counts.full.bump(),
        Seen::Known => {}
        Seen::New => {
            let value = now + FIRST;
            STATE.deadlines.before.set(due.to_bits());
            due_at.store_plain::<f64>(value);
            STATE.deadlines.after.set(value.to_bits());
            due = value;
            STATE.deadlines.autopilot.set(player.offset(AUTOPILOT_DUE).read::<u64>().unwrap_or(0));
            STATE.counts.rebased.bump();
            if STATE.counts.first.get() == 0 {
                STATE.counts.first.set(c_api::stats_issued());
            }
        }
    }
    if fleet_pass::holds(c_api::stats_issued()) {
        due = now + fleet_pass::HOLD;
        due_at.store_plain::<f64>(due);
    }
    memory_pass::hold(c_api::stats_issued());
    keyed_move(original, object, player, hazard);
    if let Some(after) = due_at.read::<f64>()
        && after.to_bits() != due.to_bits()
    {
        STATE.counts.fires.bump();
        STATE.counts.last_fire.set(c_api::stats_issued());
        STATE.deadlines.next.set(after.to_bits());
    }
}

/// The admitted Move: the slot's scope (and its crowd agent) around it, the hazard hooks with the tick and
/// the table index, and the Move keyed as an NPC's by the table index's stand-in ID.
fn keyed_move(original: MoveFn, object: Opaque, player: Address, hazard: Hazard) {
    // DECLARED DEVIATION: a scope opened while pilot_foot_body's closer is unset stays open (C called through
    // null).
    let hooks = &STATE.hooks;
    let scoped = hooks.slot_enter.get().map_or(0, |enter| enter(object));
    if scoped != 0
        && let Some(agent) = hooks.slot_agent.get()
    {
        agent(scoped, object);
    }
    let count = STATE.object_count.get() as usize;
    let index = (0..count).find(|&i| STATE.objects.at(i) == player).map_or(0, |i| i as u32 + 1);
    let stand_in = if index == 0 { 0 } else { STAND_IN_TAG | u64::from(index) };
    if let Some((before, _)) = hazard {
        before(object, c_api::stats_issued(), index);
    }
    c_api::move_keyed(original, object, stand_in);
    if let Some((_, after)) = hazard {
        after(object, c_api::stats_issued(), index);
    }
    if scoped != 0
        && let Some(leave) = hooks.slot_leave.get()
    {
        leave(scoped);
    }
}
