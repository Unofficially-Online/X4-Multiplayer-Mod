//! Shape hold around T. Bullets are cast in the Move passes before the scene step refreshes any compound, so the
//! casts of T+1 see each body as the scene step of T left it. With native_gate_join_shape_hold the session after T
//! and the joiner at its admission refresh every part of every body of the three physics scenes at T's game time (on
//! this thread's clock), then push every holder's due 1.5 ticks past T. Crash note
//! JOIN_SHAPE_HOLD; status shape_hold=on:calls:forced:held.
use x4::data::{
    component, physics_body, physics_record, physics_scene, physics_system, shape_holder, thread_block,
};
use x4::facts::Global;
use x4::{Address, Row, image};

use super::c_api::{
    Tables, crash_note, identity_key, reader, shape_key_first, shape_update, thread_block_now, tick_dt,
};
use super::state::{SCENES, STATE};

/// The three physics scenes whose bodies the hold walks, in C's order.
const SCENE_GLOBALS: [Global; SCENES] =
    [physics_scene::global::MAIN, physics_scene::global::CUTSCENE, physics_scene::global::THIRD];

/// Our bound on a scene's body slots (more: the scene is not walked).
const SLOTS_MAX: u64 = 0x80_0000;

/// The holders' due goes this many ticks past now.
const DUE_TICKS: f64 = 1.5;

/// The crash-note row's buffer (C's char row[280]).
const HOLD_ROW: usize = 280;

/// What one hold counted.
#[derive(Clone, Copy, Default)]
struct HoldCounts {
    /// Bodies in the scenes' slots.
    bodies: u64,
    /// Bodies refreshed.
    forced: u64,
    /// Holders whose due was pushed.
    held: u64,
    /// Bodies without a record, owner or holder.
    plain: u64,
    /// Refreshed bodies whose object the region camera saw for the first time.
    seen: u64,
}

/// C's join_shape_hold: every body of the three scenes held until 1.5 ticks past `now`; with `force` (all
/// clients since 25 Dec) each refreshed first, with this thread's game time at `now`. Counted, and one crash-note row.
pub fn hold(completed: u64, now: f64, force: i32) {
    let due = now + DUE_TICKS * tick_dt();
    let mut counts = HoldCounts::default();
    let block = if force != 0 { thread_block_now() } else { Address::NULL };
    let clock = block.offset(thread_block::proposed::GAME_TIME);
    let mut saved: u64 = 0;
    if !block.is_null() {
        saved = clock.load_plain::<u64>();
        clock.store_plain::<u64>(now.to_bits());
    }
    for (s, global) in SCENE_GLOBALS.iter().enumerate() {
        if let Some(scene) = scene_of(s, *global) {
            scene_hold(scene, force != 0, due, &mut counts);
        }
    }
    let mut was: u64 = 0;
    if !block.is_null() {
        was = saved;
        clock.store_plain::<u64>(saved);
    }
    STATE.shape_hold_calls.set(STATE.shape_hold_calls.get().wrapping_add(1));
    STATE.shape_hold_forced.set(STATE.shape_hold_forced.get().wrapping_add(counts.forced));
    STATE.shape_hold_held.set(STATE.shape_hold_held.get().wrapping_add(counts.held));
    hold_note(completed, force, &counts, now.to_bits(), was);
}

/// Scene `s`: the test's stand-in, else the scene X4's global holds (None: the global is unreadable).
fn scene_of(s: usize, global: Global) -> Option<Address> {
    let test = STATE.shape_scene_test.at(s);
    if !test.is_null() { Some(test) } else { reader().read::<Address>(image::address(global.rva)) }
}

/// One scene's bodies (C's loop body over a scene): a scene NULL, or its system, slot count (or more than
/// SLOTS_MAX) or body list unreadable or NULL, skips it.
fn scene_hold(scene: Address, force: bool, due: f64, counts: &mut HoldCounts) {
    let read = reader();
    if scene.is_null() {
        return;
    }
    let Some(system) = read.read::<Address>(scene.offset(physics_scene::proposed::SYSTEM)) else { return };
    if system.is_null() {
        return;
    }
    let Some(slots) = read.read::<u64>(system.offset(physics_system::SLOT_COUNT)) else { return };
    if slots > SLOTS_MAX {
        return;
    }
    let Some(list) = read.read::<Address>(system.offset(physics_system::BODIES)) else { return };
    if list.is_null() {
        return;
    }
    let frame = read.read::<Address>(scene.offset(physics_scene::proposed::ANCHOR)).unwrap_or(Address::NULL);
    for i in 0..slots {
        let entry = list.offset((i as usize).wrapping_mul(size_of::<Address>()));
        // a free slot holds a free-list link (low bit set)
        let Some(body) = read.read::<Address>(entry) else { continue };
        if body.is_null() || body.value() & 1 != 0 {
            continue;
        }
        counts.bodies += 1;
        let Some((record, owner, holder)) = body_parts(body) else {
            counts.plain += 1;
            continue;
        };
        let mut holder = holder;
        if force && !frame.is_null() {
            // as the scene step's loop: a scene with its frame, a record with its owner
            body_refresh(record, owner, counts);
            match read.read::<Address>(record.offset(physics_record::proposed::SHAPE_HOLDER)) {
                Some(again) if !again.is_null() => holder = again,
                _ => continue,
            }
        }
        holder.offset(shape_holder::proposed::DUE_TIME).store_plain::<u64>(due.to_bits());
        counts.held += 1;
    }
}

/// A body's record, the record's owner and its shape holder, read in C's order; None when one is unreadable or
/// NULL (a plain body).
fn body_parts(body: Address) -> Option<(Address, Address, Address)> {
    let read = reader();
    let record =
        read.read::<Address>(body.offset(physics_body::proposed::RECORD)).filter(|r| !r.is_null())?;
    let owner =
        read.read::<Address>(record.offset(physics_record::proposed::OWNER)).filter(|o| !o.is_null())?;
    let holder = read.read::<Address>(record.offset(physics_record::proposed::SHAPE_HOLDER));
    let holder = holder.filter(|h| !h.is_null())?;
    Some((record, owner, holder))
}

/// The forced refresh of one body, and whether the region camera saw its object for the first time.
fn body_refresh(record: Address, owner: Address, counts: &mut HoldCounts) {
    shape_update(record, 1);
    counts.forced += 1;
    let runtime = reader().read::<u64>(owner.offset(component::RUNTIME_ID.offset));
    if let Some(runtime) = runtime.filter(|r| *r != 0) {
        let key = identity_key(runtime);
        if key != 0 && shape_key_first(key) > 0 {
            counts.seen += 1;
        }
    }
}

/// The JOIN_SHAPE_HOLD crash-note row.
fn hold_note(completed: u64, force: i32, counts: &HoldCounts, now_bits: u64, was: u64) {
    let mut buffer = [0u8; HOLD_ROW];
    let mut row = Row::begin(&mut buffer);
    row.append_text("[X4LAN] NATIVE_GATE JOIN_SHAPE_HOLD tick=")
        .append_u64(completed)
        .append_text(" joiner=")
        .append_int(STATE.shape_joiner.get())
        .append_text(" force=")
        .append_int(force)
        .append_text(" bodies=")
        .append_u64(counts.bodies)
        .append_text(" forced=")
        .append_u64(counts.forced)
        .append_text(" held=")
        .append_u64(counts.held)
        .append_text(" plain=")
        .append_u64(counts.plain)
        .append_text(" seen=")
        .append_u64(counts.seen)
        .append_text(" now=")
        .append_hex64(now_bits)
        .append_text(" tls=")
        .append_hex64(was)
        .append_text("\r\n");
    let length = row.len();
    crash_note(&buffer, length);
}

/// C's join_shape_hold_admit (the joiner's admission, before BODY writes the session's motion properties): with
/// the hold on, the joiner's forced hold at the package's T and its game time.
pub fn hold_admit(session: Tables) {
    if STATE.shape_hold_on.get() == 0 {
        return;
    }
    let now = f64::from_bits(session.game_bits());
    hold(session.tick(), now, 1);
}
