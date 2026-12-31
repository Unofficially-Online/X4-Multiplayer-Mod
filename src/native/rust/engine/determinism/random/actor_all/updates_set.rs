//! The five keyed updates: a ship's Move, a pathing Agent update, and the steering, navigation and weapon
//! fallbacks. Each runs X4's own update with the actor's keyed word, or with the thread's word when it is nested in
//! an open scope or its actor has no portable ID (C's actor_all_*_execute).
use x4::c::{Opaque, Word};
use x4::data::{component, flight_control_model, navigation_agent, navigation_controller};
use x4::guard::{self, Flow};
use x4::{Address, AtomicU32, Ordering, Row, gate, image, os, stack};

use super::c_api;
use super::identity_find::{guarded_u64, identity_find};
use super::ordinals_count::ordinal_count;
use super::scope_set::{key_compute, scope_close, scope_open};
use super::state::STATE;
use super::tallies_count::{call_count, timed_count};
use super::types::{field, path};
use crate::determinism::navigation::path_parallel::alone;
use crate::diagnostics::crash_note::note_aside;

/// X4's ship or weapon Move.
pub type MoveFn = extern "C" fn(Opaque);
/// X4's pathing Agent update (self, commands, dt, time, cheap).
pub type AgentFn = extern "C" fn(Opaque, Opaque, f32, f64, u8);
/// X4's steering update (self, slot, dt, time, cheap, player).
pub type FlightFn = extern "C" fn(Opaque, Opaque, f32, f64, u8, u8);
/// X4's navigation upkeep (self, time).
pub type NavFn = extern "C" fn(Opaque, f64);

/// The scope counter a path opens and checks: ship-side scopes on the simulation thread, agent-side per thread.
#[derive(Clone, Copy)]
enum Nesting {
    /// Ship Move, navigation upkeep and weapon Move (STATE.ship_depth).
    Ship,
    /// Agent update and steering (the C-shared thread-local agent depth).
    Agent,
}

impl Nesting {
    /// A scope of this kind is open: the call continues its stream.
    fn is_open(self) -> bool {
        match self {
            Nesting::Ship => STATE.ship_depth.get() != 0,
            Nesting::Agent => c_api::agent_depth() != 0,
        }
    }

    /// One more scope of this kind open (C's `++depth`).
    fn enter(self) {
        match self {
            Nesting::Ship => STATE.ship_depth.bump(),
            Nesting::Agent => c_api::set_agent_depth(c_api::agent_depth().wrapping_add(1)),
        }
    }

    /// One scope of this kind closed (C's `--depth`).
    fn leave(self) {
        match self {
            Nesting::Ship => STATE.ship_depth.drop_one(),
            Nesting::Agent => c_api::set_agent_depth(c_api::agent_depth().wrapping_sub(1)),
        }
    }
}

/// Whether a call is one of the timed ones, and its start stamp (taken first, before any other work, as C).
#[derive(Clone, Copy)]
struct Start {
    /// This call is timed (one in 16 per thread).
    timed: bool,
    /// The time stamp counter at the call's start (0 when not timed).
    t0: u64,
}

/// Count the call for the one-in-16 timing and stamp it when it is timed.
fn start_read() -> Start {
    let timed = timed_count();
    Start { timed, t0: if timed { os::timestamp_counter() } else { 0 } }
}

/// Run X4's update on the thread's own word, counting the call as nested or unmapped.
fn plain_apply(path: usize, field: usize, original: impl FnOnce()) {
    call_count(path, field);
    original();
}

/// Run X4's update inside a keyed scope: the key in, the nesting counter up, the update under a finally that
/// lowers the counter, puts the caller's word back, tallies the draws and counts an unwound scope.
#[allow(clippy::too_many_arguments)]
fn keyed_apply(
    path: usize,
    nesting: Nesting,
    rng: Word<u64>,
    key: u64,
    id: u64,
    key_class: u32,
    start: Start,
    original: impl FnOnce(),
) {
    let scope = scope_open(path, rng, key, id, key_class, start.t0, start.timed);
    nesting.enter();
    guard::finally_flow(
        || {
            original();
            Flow::Done(())
        },
        |abnormal| {
            nesting.leave();
            scope_close(&scope, rng);
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
        },
    );
}

/// The pointer stored at `at`, read through the guarded copy (C's `actor_all_read(p, &q, 8)`).
fn pointer_read(at: Address) -> Option<Address> {
    guarded_u64(at).map(|value| Address::new(value as usize))
}

/// The portable ID (and its class) of the object a pointer read leads to; 0 when the read fails or it has none.
fn object_identity(object: Option<Address>, key_class: &mut u32) -> u64 {
    match object {
        Some(object) => identity_find(object, key_class),
        None => 0,
    }
}

/// The word to key, when the call has one and its actor a portable ID.
fn keyable(rng: Option<Word<u64>>, id: u64) -> Option<Word<u64>> {
    rng.filter(|_| id != 0)
}

/// Rows of ships without a portable ID written so far (`unnamed_tell`).
static TOLD: AtomicU32 = AtomicU32::new(0);

/// Crash note SHIP_UNNAMED, the first `UNNAMED_ROWS` times: a ship without a portable ID moves, so it draws from the thread's
/// common word. Its class and runtime ID, and X4's callers.
fn unnamed_tell(ship: Address) {
    const UNNAMED_ROWS: u32 = 8;
    if TOLD.fetch_add(1, Ordering::Relaxed) >= UNNAMED_ROWS {
        return;
    }
    let mut frames = [0u32; 12];
    let count = stack::capture_rvas(1, &mut frames);
    let class = ship.read::<usize>().unwrap_or(0).wrapping_sub(image::base() as usize);
    let mut buffer = [0u8; 384];
    let mut row = Row::begin(&mut buffer);
    row.append_text("[X4LAN] NATIVE_GATE SHIP_UNNAMED tick=").append_u64(gate::tick());
    row.append_text(" id=")
        .append_hex_u64(runtime_id(ship))
        .append_text(" class=")
        .append_hex_u64(class as u64);
    row.append_text(" frames=");
    for (i, frame) in frames.iter().take(count).enumerate() {
        row.append_text(if i == 0 { "" } else { "," }).append_hex(*frame);
    }
    row.append_text("\r\n");
    let length = row.len();
    if length < buffer.len() {
        note_aside::write(&buffer[..length]);
    }
}

/// The runtime ID at `ship`; 0: unreadable.
fn runtime_id(ship: Address) -> u64 {
    ship.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// A ship's Move on the simulation thread, no fixture match: keyed by (tick, ID, ordinal).
pub fn ship_execute(original: MoveFn, actor: Opaque, rng: Option<Word<u64>>) {
    let start = start_read();
    if Nesting::Ship.is_open() {
        return plain_apply(path::SHIP, field::NESTED, || original(actor));
    }
    let mut key_class = 0u32;
    let id = if rng.is_some() { identity_find(Address::new(actor.value()), &mut key_class) } else { 0 };
    let Some(rng) = keyable(rng, id) else {
        unnamed_tell(Address::new(actor.value()));
        return plain_apply(path::SHIP, field::UNMAPPED, || original(actor));
    };
    let key = key_compute(path::SHIP, gate::tick(), id, 0, ordinal_count(path::SHIP, id), 0);
    keyed_apply(path::SHIP, Nesting::Ship, rng, key, id, key_class, start, || original(actor));
}

/// The agent's identity from path_parallel's hint when lean mode gives one for this agent (checked against a fresh
/// read in lean mode 2, the fresh one winning and counted when they differ); else None.
fn hinted_identity(agent: Address, actor: Opaque) -> Option<(u64, u32)> {
    if c_api::lean_mode() == 0 || c_api::hint_agent() != actor || c_api::hint_id() == 0 {
        return None;
    }
    let mut id = c_api::hint_id();
    let mut key_class = c_api::hint_klass();
    if c_api::lean_mode() == 2 {
        // check: the old way beside it; a difference is counted and the old value used
        let mut fresh_class = 0u32;
        let fresh =
            object_identity(pointer_read(agent.offset(navigation_agent::COMPONENT)), &mut fresh_class);
        if fresh != id || (fresh != 0 && fresh_class != key_class) {
            c_api::lean_hint_bad_bump();
            id = fresh;
            key_class = fresh_class;
        }
    }
    Some((id, key_class))
}

/// A pathing Agent update on any thread, no fixture match: keyed by (tick, ID, dt, time), the tick that of the step
/// that is flown (`alone`).
pub fn agent_execute(
    original: AgentFn,
    actor: Opaque,
    commands: Opaque,
    dt: f32,
    time: f64,
    cheap: u8,
    rng: Option<Word<u64>>,
) {
    let start = start_read();
    let run = || original(actor, commands, dt, time, cheap);
    if Nesting::Agent.is_open() {
        return plain_apply(path::AGENT, field::NESTED, run);
    }
    let agent = Address::new(actor.value());
    let hinted = if rng.is_some() { hinted_identity(agent, actor) } else { None };
    let (id, key_class) = match hinted {
        Some(found) => found,
        None => {
            let mut key_class = 0u32;
            let object = rng.and_then(|_| pointer_read(agent.offset(navigation_agent::COMPONENT)));
            (object_identity(object, &mut key_class), key_class)
        }
    };
    let Some(rng) = keyable(rng, id) else {
        return plain_apply(path::AGENT, field::UNMAPPED, run);
    };
    let key = key_compute(path::AGENT, alone::step(), id, u64::from(dt.to_bits()), 0, time.to_bits());
    keyed_apply(path::AGENT, Nesting::Agent, rng, key, id, key_class, start, run);
}

/// A steering update outside an agent scope (fallback): model -> agent -> object, keyed by (tick, ID, dt, time).
#[allow(clippy::too_many_arguments)]
pub fn flight_execute(
    original: FlightFn,
    actor: Opaque,
    slot: Opaque,
    dt: f32,
    time: f64,
    cheap: u8,
    player: u8,
    rng: Option<Word<u64>>,
) {
    let start = start_read();
    let run = || original(actor, slot, dt, time, cheap, player);
    if Nesting::Agent.is_open() {
        return plain_apply(path::FLIGHT, field::NESTED, run);
    }
    let model = Address::new(actor.value());
    let mut key_class = 0u32;
    let object = rng
        .and_then(|_| pointer_read(model.offset(flight_control_model::proposed::AGENT)))
        .and_then(|agent| pointer_read(agent.offset(navigation_agent::COMPONENT)));
    let id = object_identity(object, &mut key_class);
    let Some(rng) = keyable(rng, id) else {
        return plain_apply(path::FLIGHT, field::UNMAPPED, run);
    };
    let key = key_compute(path::FLIGHT, gate::tick(), id, u64::from(dt.to_bits()), 0, time.to_bits());
    keyed_apply(path::FLIGHT, Nesting::Agent, rng, key, id, key_class, start, run);
}

/// Navigation upkeep outside a ship scope (fallback, simulation thread): keyed by (tick, ID, ordinal, time).
pub fn nav_execute(original: NavFn, actor: Opaque, time: f64, rng: Option<Word<u64>>) {
    let start = start_read();
    if Nesting::Ship.is_open() {
        return plain_apply(path::NAV, field::NESTED, || original(actor, time));
    }
    let controller = Address::new(actor.value());
    let mut key_class = 0u32;
    let object = rng.and_then(|_| pointer_read(controller.offset(navigation_controller::OWNER)));
    let id = object_identity(object, &mut key_class);
    let Some(rng) = keyable(rng, id) else {
        return plain_apply(path::NAV, field::UNMAPPED, || original(actor, time));
    };
    let key = key_compute(path::NAV, gate::tick(), id, 0, ordinal_count(path::NAV, id), time.to_bits());
    keyed_apply(path::NAV, Nesting::Ship, rng, key, id, key_class, start, || original(actor, time));
}

/// A weapon's Move outside a ship scope (fallback, simulation thread): the weapon's own ID and ordinal.
pub fn weapon_execute(original: MoveFn, actor: Opaque, rng: Option<Word<u64>>) {
    let start = start_read();
    if Nesting::Ship.is_open() {
        return plain_apply(path::WEAPON, field::NESTED, || original(actor));
    }
    let mut key_class = 0u32;
    let id = if rng.is_some() { identity_find(Address::new(actor.value()), &mut key_class) } else { 0 };
    let Some(rng) = keyable(rng, id) else {
        return plain_apply(path::WEAPON, field::UNMAPPED, || original(actor));
    };
    let key = key_compute(path::WEAPON, gate::tick(), id, 0, ordinal_count(path::WEAPON, id), 0);
    keyed_apply(path::WEAPON, Nesting::Ship, rng, key, id, key_class, start, || original(actor));
}
