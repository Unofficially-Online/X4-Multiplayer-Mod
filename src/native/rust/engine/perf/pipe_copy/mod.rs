//! The wall between the simulation and the UI move (`X4MP_PIPE_COPY`: 0 off, the default; 1 verify; 2 wall; 3 wall and later start).
//!
//! X4's UI reads the live world only through functions its Lua calls: X4's exports (LuaJIT's FFI) and the Lua C
//! functions X4 registers. Every one of them is reached through a stub of ours (`arm`, `x4::wall`), armed before the
//! snapshot load, whose new Lua state binds them again.
//!
//! 1 verify: every call goes on to X4 and is counted (the live half of the audit); the questions of `asks` are also
//!   answered ahead (`answers`, before the UI move) and compared with what X4 answers. The UI gets X4's own answer.
//!   `X4MP_PIPE_COPY_FILE=<path>` writes the table every `report::EVERY` steps.
//! 2 wall: a UI move on a helper (`wall::job`) gets the answers made ahead and waits for the main thread
//!   (`wall::lend`) before anything else that may reach the world. On the main thread as 0.
//!   With `X4MP_PIPE_HUD=2` the helper runs beside slots 7 to 9.
//! 3: as 2, but the UI move starts after the picture and runs beside the next step's simulation.
mod answers;
mod arm;
mod asks;
mod controller;
pub(crate) mod fence;
mod layout;
mod lua_answers;
mod report;
mod scene;
mod table;
pub(crate) mod wall;

use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::lua::Lua;
use x4::wall::{Call, run};
use x4::{Address, Row, gate, guard, os};

use crate::determinism::attention::view_points::c_api::probe_frame;
use crate::perf::switches;
use answers::Met;
use asks::ASKS;
use table::FUNCTIONS;

/// Unread sentinel before the environment is read.
const UNREAD: u32 = u32::MAX;
/// Configured switch value (0 off, 1 verify, 2 wall, 3 wall beside the next step).
static SWITCH: AtomicU32 = AtomicU32::new(UNREAD);
/// The stubs are in place.
static ARMED: AtomicBool = AtomicBool::new(false);
/// The scene half's three places are ours (modes 2 and 3).
static SCENE: AtomicBool = AtomicBool::new(false);
/// Verify: the answers are made behind X4's target messages (`scene::watch`), not before the UI move.
static BEHIND: AtomicBool = AtomicBool::new(false);
/// `publish` made the answers for a UI move on a helper that has not begun.
static PREPARED: AtomicBool = AtomicBool::new(false);
/// The thread inside the UI move, 0 outside it.
static MOVER: AtomicU32 = AtomicU32::new(0);

/// UI moves seen.
static MOVES: AtomicU64 = AtomicU64::new(0);
/// Calls during the UI move, X4's own Lua.
static CALLS: AtomicU64 = AtomicU64::new(0);
/// Calls during the UI move inside our probe's bracket.
static PROBE_CALLS: AtomicU64 = AtomicU64::new(0);
/// Calls outside the UI move or on another thread.
static OUTSIDE: AtomicU64 = AtomicU64::new(0);
/// Questions that found an answer ready.
static READY: AtomicU64 = AtomicU64::new(0);
/// Questions that did not.
static MISSED: AtomicU64 = AtomicU64::new(0);
/// Verify: answers ahead that differ from X4's own.
static DIFFER: AtomicU64 = AtomicU64::new(0);

/// Parse the switch: unset, malformed or unknown = 0.
fn parse_mode(len: u32, first: u8) -> u32 {
    if len == 1 && (b'1'..=b'3').contains(&first) { u32::from(first - b'0') } else { 0 }
}

/// Read `X4MP_PIPE_COPY` once from the environment.
fn mode() -> u32 {
    let mut value = SWITCH.load(Acquire);
    if value == UNREAD {
        let mut text = [0u8; 4];
        value = parse_mode(switches::setting(c"X4MP_PIPE_COPY", &mut text), text[0]);
        SWITCH.store(value, Release);
    }
    value
}

/// The switch is not 0.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// The wall is asked for and in place: a UI move may run behind it on a helper.
pub(crate) fn walled() -> bool {
    SCENE.load(Acquire) && ARMED.load(Acquire)
}

/// `walled`, and the UI move starts after the picture and runs beside the next step (`X4MP_PIPE_COPY=3`).
pub(crate) fn beside() -> bool {
    walled() && mode() == 3
}

/// C's `x4pcopy_arm` (ui_replay/install.h `uirep_arm`).
mod to_c {
    x4::c_api_function! { [] x4pcopy arm() = super::arm() }
}

/// When the UI replay is armed (the start menu, the UI thread): put the stubs in place. The load makes a new Lua
/// state, which binds every function through them.
pub(crate) fn arm() {
    if requested()
        && !ARMED.load(Acquire)
        && answers::prepare()
        && lua_answers::prepare()
        && wall::prepare()
        && arm::install(decide, mode())
    {
        ARMED.store(true, Release);
    }
}

/// The current thread is inside the UI move.
fn moving() -> bool {
    let mover = MOVER.load(Relaxed);
    mover != 0 && mover == os::thread_id()
}

/// Fewer Lua C functions than this behind stubs: X4 made its Lua state before the stubs (it registers about 800).
const LUA_LEAST: u32 = 400;

/// The session's first pass (with the UI replay's own hooks): the scene half. Without its three places, or with Lua C
/// functions past the wall, it stays shut: every job would race there.
pub(crate) fn install() {
    if mode() >= 2 && ARMED.load(Acquire) && table::lua_functions() >= LUA_LEAST && !SCENE.load(Acquire) {
        SCENE.store(fence::install() && scene::install(), Release);
    }
    if mode() == 1 && ARMED.load(Acquire) && !BEHIND.load(Acquire) {
        BEHIND.store(scene::watch(), Release);
    }
}

/// Every call of X4's functions through a stub: where it goes on to, or NULL when it is answered.
fn decide(call: &mut Call) -> Address {
    let function = &FUNCTIONS[call.number as usize];
    let target = Address::new(function.target.load(Relaxed));
    let mover = MOVER.load(Relaxed);
    if mover == 0 || mover != os::thread_id() {
        OUTSIDE.fetch_add(1, Relaxed);
        function.outside.fetch_add(1, Relaxed);
        return target;
    }
    if probe_frame() != 0 {
        PROBE_CALLS.fetch_add(1, Relaxed);
        function.probe.fetch_add(1, Relaxed);
        wall::need();
        return target;
    }
    CALLS.fetch_add(1, Relaxed);
    function.calls.fetch_add(1, Relaxed);
    let tick = gate::tick();
    if function.step.swap(tick as u32, Relaxed) != tick as u32 {
        function.steps.fetch_add(1, Relaxed);
    }
    let class = function.class.load(Relaxed);
    if class >= table::ASK && call.number as usize >= table::EXPORTS {
        if let Some(next) = ask_lua(call, function, target, tick) {
            return next;
        }
        MISSED.fetch_add(1, Relaxed);
    } else if class >= table::ASK {
        let place = class - table::ASK;
        let ask = &ASKS[place as usize];
        if let Met::Ready(at) = answers::meet(place, ask, call, tick) {
            function.ready.fetch_add(1, Relaxed);
            READY.fetch_add(1, Relaxed);
            if wall::on_helper() && !wall::lent() {
                answers::give(at, ask, call);
                return Address::NULL;
            }
            if mode() == 1 {
                let stack = answers::stack_of(call);
                if run(call, target, &stack) {
                    if !answers::agrees(at, ask, call) {
                        function.differs(tick);
                        DIFFER.fetch_add(1, Relaxed);
                    }
                    return Address::NULL;
                }
            }
            return target;
        }
        MISSED.fetch_add(1, Relaxed);
    }
    if class == table::LATER && wall::later(call, target) {
        return Address::NULL;
    }
    if class != table::LOCAL && wall::on_helper() && !wall::lent() {
        function.waits.fetch_add(1, Relaxed);
        wall::need();
    }
    target
}

/// A Lua C function the wall answers ahead: where the call goes on to, None without an answer.
fn ask_lua(call: &mut Call, function: &table::Function, target: Address, tick: u64) -> Option<Address> {
    let state = Lua::from_c(call.ints[0] as usize as *mut _).state();
    let lua_answers::Met::Ready(at) = lua_answers::meet(call.number as u32, state, tick) else { return None };
    function.ready.fetch_add(1, Relaxed);
    READY.fetch_add(1, Relaxed);
    if wall::on_helper() && !wall::lent() {
        call.rax = lua_answers::give(at, state);
        return Some(Address::NULL);
    }
    if mode() != 1 {
        return Some(target);
    }
    let Some((count, same)) = lua_answers::agrees(at, state) else { return Some(target) };
    if !same {
        function.differs(tick);
        DIFFER.fetch_add(1, Relaxed);
    }
    call.rax = count;
    Some(Address::NULL)
}

/// The main thread, the world at rest, no UI move running: the answers for the next UI move.
pub(crate) fn publish(controller: Address) {
    if ARMED.load(Acquire) {
        if walled() {
            scene::publish(controller);
            PREPARED.store(true, Release);
        }
        ask();
    }
}

/// Every question of the last steps again.
fn ask() {
    answers::publish(ASKS, gate::tick());
    lua_answers::publish(gate::tick());
}

/// X4's target messages of a UI move are done, on the thread that runs it.
fn pumped() {
    if mode() == 1 && moving() {
        // our own questions are not the UI's
        let mover = MOVER.swap(0, Relaxed);
        ask();
        MOVER.store(mover, Relaxed);
    }
}

/// X4's outermost UI move on whichever thread runs it; behind the wall when `publish` prepared it.
pub(crate) fn around(outer: bool, controller: Address, run: impl FnOnce()) {
    if !outer || !ARMED.load(Acquire) {
        return run();
    }
    if mode() == 1 && !BEHIND.load(Acquire) {
        publish(controller);
    }
    controller::moves(controller);
    MOVER.store(os::thread_id(), Relaxed);
    MOVES.fetch_add(1, Relaxed);
    let run = || guard::finally(run, || MOVER.store(0, Relaxed));
    if PREPARED.swap(false, Acquire) && gate::on_hud_thread() {
        wall::job(run);
    } else {
        run();
    }
    report::step(gate::tick());
}

/// Put X4's tables back (the stubs stay: Lua holds their addresses); false when one did not go back.
pub(crate) fn restore() -> bool {
    if !ARMED.swap(false, Acquire) {
        return true;
    }
    report::now();
    let scene =
        !(SCENE.swap(false, Acquire) | BEHIND.swap(false, Acquire)) || (scene::restore() & fence::restore());
    arm::restore() & scene
}

/// The `PERF_ENGINE` row's fields.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("pc_armed", u64::from(ARMED.load(Relaxed)));
    row.text("pc_stage", arm::stage());
    row.u64("pc_exports", u64::from(table::exports()));
    row.u64("pc_lua", u64::from(table::lua_functions()));
    row.u64("pc_moves", MOVES.load(Relaxed));
    row.u64("pc_calls", CALLS.load(Relaxed));
    row.u64("pc_probe_calls", PROBE_CALLS.load(Relaxed));
    row.u64("pc_outside", OUTSIDE.load(Relaxed));
    row.u64("pc_ready", READY.load(Relaxed));
    row.u64("pc_missed", MISSED.load(Relaxed));
    row.u64("pc_differ", DIFFER.load(Relaxed));
    row.u64("pc_questions", answers::used());
    row.u64("pc_lua_questions", lua_answers::used());
    row.u64("pc_lua_states", lua_answers::states());
    row.u64("pc_lua_ns", lua_answers::LUA_NS.load(Relaxed));
    row.u64("pc_published", answers::PUBLISHED.load(Relaxed));
    row.u64("pc_asked", answers::ASKED.load(Relaxed));
    row.u64("pc_publish_ns", answers::PUBLISH_NS.load(Relaxed));
    row.u64("pc_publish_max", answers::PUBLISH_MAX.load(Relaxed));
    row.u64("pc_refused", answers::REFUSED.load(Relaxed));
    row.u64("pc_behind", u64::from(BEHIND.load(Relaxed)));
    row.u64("pc_scene", u64::from(SCENE.load(Relaxed)));
    row.u64("pc_scene_given", scene::GIVEN.load(Relaxed));
    row.u64("pc_scene_waits", scene::UNKNOWN.load(Relaxed));
    row.u64("pc_drains", fence::DRAINS.load(Relaxed));
    row.u64("pc_freed", fence::FREED.load(Relaxed));
    row.u64("pc_drains_beside", fence::BESIDE.load(Relaxed));
    row.u64("pc_drain_joins", fence::JOINS.load(Relaxed));
    row.u64("pc_drain_ns", fence::WAIT_NS.load(Relaxed));
    row.u64("pc_jobs", wall::JOBS.load(Relaxed));
    row.u64("pc_job_ns", wall::JOB_NS.load(Relaxed));
    row.u64("pc_needs", wall::NEEDS.load(Relaxed));
    row.u64("pc_need_ns", wall::NEED_NS.load(Relaxed));
    row.u64("pc_ctl", controller::TAKEN.load(Relaxed));
    row.u64("pc_ctl_joins", controller::JOINED.load(Relaxed));
    row.u64("pc_ctl_others", controller::OTHERS.load(Relaxed));
    row.u64("pc_later", wall::SETTLED.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::parse_mode;

    /// Only '1' to '3' switch it on.
    #[test]
    fn the_switch_is_off_unless_asked() {
        assert_eq!((parse_mode(0, 0), parse_mode(1, b'0'), parse_mode(2, b'1')), (0, 0, 0));
        assert_eq!((parse_mode(1, b'1'), parse_mode(1, b'2'), parse_mode(1, b'3')), (1, 2, 3));
        assert_eq!(parse_mode(1, b'4'), 0);
    }
}
