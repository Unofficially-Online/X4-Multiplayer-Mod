//! What the C unit sees of the near solver while C code still reads it (tools/dev/rust_shell.py): the state the
//! tests set, the functions own_solver's Lua, core/gate.c and the tests call, the hook X4 calls, and what the
//! module asks of C: the session's tick, the UI thread, own_solver's switches (C or Rust), pilot_predict's pose
//! math and view_points' compare-and-swap.
use core::ffi::{c_char, c_int, c_uint, c_void};
use core::mem::{offset_of, size_of};

use x4::Address;
use x4::c::{Volatile, flag, refer, row_part, slice_mut};
use crate::win_ffi::c_long;
use x4::data::navigation_agent::proposed::MOTION_SOLVER;
use x4::data::navigation_agent::site::UPDATE_FLIGHT_CALL_SOLVE;
use x4::data::navigation_controller::AGENT;
use x4::data::steering_flight_control_model::proposed::pin::STEP_WHOLE;

pub use super::super::own_solver::c_api::SolveFn;
use super::super::own_solver::{Pose, SolverState, target_address};
use super::ahead_fly::look;
use super::hook_arm::{arm, memory};
use super::hook_copy::{find, hook};
use super::rows_write::{frame, free, ship_row, status};
use super::site_swap::{overlaps, restore, unpatch_copy};
use super::state::STATE;
use super::types::{AHEAD, KINDS, RING, SHIPS, Ship};

/// The controller's Agent (C's OSOLV_AGENT).
pub const AGENT_AT: usize = AGENT;
/// The Agent's solver block (C's NSOLV_AGENT_BLOCK).
pub const BLOCK_AT: usize = MOTION_SOLVER;

/// X4's motion solver (C's (osolv_fn)X4P(OSOLV_TARGET)).
pub fn x4_solver() -> SolveFn {
    Address::new(target_address()).as_c_fn::<SolveFn>().expect("X4's motion solver")
}

/// Where states[half] of a place's states lies (C's &s->states[half]).
pub fn state_address(states: Address, half: usize) -> Address {
    states.offset(half * size_of::<SolverState>())
}

/// Where the pose argument of states[half] lies (C's s->states[half].pose); nothing is read.
pub fn pose_address(states: Address, half: usize) -> Address {
    state_address(states, half).offset(offset_of!(SolverState, pose))
}

/// The state at states[half] (C's s->states[half]: ours, in the states' allocation; the workers and our thread
/// share it as C does, by the tick words).
pub fn state_at(states: Address, half: usize) -> &'static mut SolverState {
    &mut slice_mut(state_address(states, half).value() as *mut SolverState, 1)[0]
}

/// The work state's address (C's nsolv_work).
pub fn work_address() -> Address {
    Address::new(STATE.work.get().expect("nsolv_work").as_ptr() as usize)
}

/// Word `i` of X4's block (C's plain read in osolv_copy).
pub fn word_at(block: *mut c_void, i: usize) -> u64 {
    Address::new(block as usize).offset(8 * i).load_plain::<u64>()
}

/// The call's four arguments into a state (C's four memcpy of X4's memory).
pub fn copy_args(
    to: &mut SolverState,
    acceleration: *mut c_void,
    local: *mut c_void,
    pose: *mut c_void,
    velocity: *mut c_void,
) {
    to.acceleration = Address::new(acceleration as usize).load_plain::<[u64; 4]>();
    to.local = Address::new(local as usize).load_plain::<[f32; 8]>();
    to.pose = Address::new(pose as usize).load_plain::<[f32; 16]>();
    to.velocity = Address::new(velocity as usize).load_plain::<[f32; 8]>();
}

/// One private step of X4's solver (or the tests' stand-in) on the state at `work`, the block and the four
/// arguments where they lie in it. No borrow of the state is held: the solver writes it.
pub fn solve_at(solve: SolveFn, work: Address) -> u64 {
    let at = |offset: usize| work.offset(offset).value() as *mut c_void;
    solve(
        at(0),
        at(offset_of!(SolverState, acceleration)),
        at(offset_of!(SolverState, local)),
        at(offset_of!(SolverState, pose)),
        at(offset_of!(SolverState, velocity)),
    )
}

/// A pose from the 16 floats at `bank` (pilot_predict's predict_pose_from_bank; read as C reads it).
pub fn pose_from_bank(bank: Address, out: &mut Pose) -> bool {
    pose_from_bank_c(bank.value() as *const f32, core::ptr::from_mut(out).cast::<f64>()) != 0
}

/// The call's displacement swapped by view_points' compare-and-swap of 4 bytes at `rva`.
pub fn swap_call_rel(rva: u32, expected: [u8; 4], value: [u8; 4]) -> bool {
    view_cas_bytes(rva, expected.as_ptr(), value.as_ptr(), 4) != 0
}

/// A place C names by its address (C's nsolv_ship *).
fn ship_of(s: *mut Ship) -> &'static Ship {
    refer(s.cast_const()).expect("nsolv_ship")
}

/// A place's address as C holds it (NULL for none).
fn ship_ptr(s: Option<&'static Ship>) -> *mut Ship {
    s.map_or(core::ptr::null_mut(), |s| core::ptr::from_ref(s).cast_mut())
}

x4::c_api! {
    module "determinism/flight/near_solver" prefix x4nsolv;
    state {
        nsolv_ships: [Ship; 16] = STATE.ships;
        nsolv_count: c_uint = STATE.count;
        nsolv_armed: c_int = STATE.armed;
        nsolv_installed: c_int = STATE.installed;
        nsolv_stop: Volatile<c_long> = STATE.stop;
        nsolv_failed: Volatile<c_long> = STATE.failed;
        nsolv_stage: *const c_char = STATE.stage;
        nsolv_page: *mut u8 = STATE.page;
        nsolv_thread: *mut c_void = STATE.thread.handle;
        nsolv_event: *mut c_void = STATE.thread.event;
        nsolv_tick: Volatile<i64> = STATE.counters.tick;
        nsolv_copies: Volatile<i64> = STATE.counters.copies;
        nsolv_twice: Volatile<i64> = STATE.counters.twice;
        nsolv_late: Volatile<i64> = STATE.counters.late;
        nsolv_copy_ns: Volatile<i64> = STATE.counters.copy_ns;
        nsolv_csr: c_uint = STATE.thread.csr;
        nsolv_us: f64 = STATE.thread.us;
        nsolv_us_sum: f64 = STATE.thread.us_sum;
        nsolv_us_max: f64 = STATE.thread.us_max;
        nsolv_us_n: u64 = STATE.thread.us_n;
        nsolv_flown: u64 = STATE.thread.flown;
        nsolv_test_fn: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u64> =
            STATE.test_solve;
        nsolv_own: Volatile<*mut c_void> = STATE.own;
    }
    functions {
        fn nsolv_find(block: *mut c_void) -> *mut Ship = ship_ptr(find(block as u64));
        #[hook] fn nsolv_hook(
            block: *mut c_void,
            acceleration: *mut c_void,
            local: *mut c_void,
            pose: *mut c_void,
            velocity: *mut c_void,
        ) -> u64 = hook(block, acceleration, local, pose, velocity);
        fn nsolv_look(tick: u64) = look(tick);
        fn nsolv_free(s: *mut Ship) = free(ship_of(s));
        fn nsolv_ship_row(s: *mut Ship, tick: u64, own: c_int, out: *mut c_char, capacity: usize) -> c_int =
            ship_row(ship_of(s), tick, own, slice_mut(out.cast::<u8>(), capacity));
        fn nsolv_frame(tick: u64, out: *mut c_char, capacity: usize) -> c_int =
            frame(tick, slice_mut(out.cast::<u8>(), capacity));
        fn nsolv_status(out: *mut c_char, capacity: usize) -> c_int = row_part(out, capacity, status);
        fn nsolv_overlaps(source: *const c_void, bytes: usize) -> c_int = flag(overlaps(source as usize, bytes));
        fn nsolv_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) = if overlaps(source as usize, bytes) {
            unpatch_copy(source as usize, slice_mut(copy.cast::<u8>(), bytes));
        };
        fn nsolv_restore() = restore();
        fn nsolv_memory(count: c_uint) -> c_int = flag(memory(count));
        fn nsolv_arm(count: c_uint) -> c_int = flag(arm(count));
    }
    imports {
        fn issued_tick() -> u64 = "stats.issued";
        fn session_active() -> c_int = "stats.active";
        fn ui_thread() -> u32 = "ui_thread";
        fn own_solver_armed() -> c_int = "osolv_armed";
        fn own_solver_checks() -> c_int = "osolv_checks";
        fn predict_dt() -> f64 = "PREDICT_DT";
        fn pose_from_bank_c(bank: *const f32, out: *mut f64) -> c_int = "predict_pose_from_bank(bank, (predict_pose *)out)";
        fn view_cas_bytes(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int = "view_cas_bytes(rva, expected, value, n)";
    }
    constants {
        NSOLV_SHIPS = SHIPS;
        NSOLV_RING = RING;
        NSOLV_AHEAD = AHEAD;
        NSOLV_KINDS = KINDS;
        NSOLV_SITE = UPDATE_FLIGHT_CALL_SOLVE.rva;
        NSOLV_STEER = STEP_WHOLE.rva;
        NSOLV_STEER_SIZE = STEP_WHOLE.size;
        NSOLV_AGENT_BLOCK = MOTION_SOLVER;
    }
    layouts {
        type nsolv_ship = Ship { block: block, tick: tick, states: states, poses: poses, ahead: ahead };
    }
}
