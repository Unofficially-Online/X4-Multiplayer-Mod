//! What the C unit sees of own predict while its neighbours and tests still read it (tools/dev/rust_shell.py): the
//! state, the fitted models' functions, the feel rules, the bank reads and slot 10's swaps (c_shared.h keeps the
//! histogram edges and the open swaps' X4 words). Neighbour constants: pilot_predict's two noise floors and
//! predictor kinds, the pilot slots, a slot store's size.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::*;
use x4::{Address, CText};

use super::corrections_compute::Bands;
use super::paths_compute::{RunEnds, RunStart};
use super::rates_compute::Ticks;
use super::record::{Event, Record};
use super::slot::{Entry, Held, Models, Offset, Pose, Slot, Stat};
use super::state::STATE;
use super::suit_models;
use super::types::CHANNELS as OPRED_CHANNELS;
use super::types::{
    AXES, AXIS_DIM, AxisModel, BAND_ANGLE, BAND_FRACTION, BAND_MOTION, BAND_POSITION, BETTER, BUCKETS,
    CAP_STEP_MIN, CARRY_CLEAR, CARRY_MIN, CHANNELS, CMD_DIM, CURSOR, CommandModel, ENVELOPE_DECAY,
    ENVELOPE_GROWTH, ENVELOPE_MARGIN, FAST, FEATURES, HORIZON_MAX, HORIZON_STEPS, LAMBDA, LEAD_ANGLE,
    LEAD_POSITION, MODE_OBSERVE, MODE_OFF, MODE_PRESENT, MODE_SWAP, OUTLIER, P_TRACE, P0, PATH_AXIS,
    PATH_CHOSEN, PATH_DEAD, PATH_RATE, RAMP, RANGES, RATE_P0, RATE_SCORE, RATE_STEADY, RATE_STILL, READY,
    REFUSING, RESET_DEAD, RESET_JUMP, RESET_PARENT, RESET_READ, RESET_SHIP, RESETS, RING, RateModel,
    SAME_POSITION, SAME_ROTATION, SATURATED, SLOW, SNAP_ANGLE, SNAP_POSITION, SOFT, SOFT_STEPS, SPEED_RESUME,
    SPEED_SUSPEND, STALE_MOTION, STATES, TAU_MAX_MS, TELEPORT, TELEPORT_STEPS, TOLD_ANGLE, TOLD_RATE,
    TRUST_LEAD, TRUST_POSITION, UNEXPLAINED,
};
use super::types::{
    BANK_AUTOPILOT, BANK_FLIGHT, BANK_LINEAR, BANK_ROT, BANK_THROTTLE, BLOCK_BYTES, BLOCK_MIN,
};
use super::{
    axes_compute, banks_read, blocks_install, blocks_restore, blocks_verify, channels_find, command_compute,
    corrections_compute, displays_compute, frames_compute, held_compute, horizons_set, lua_export,
    models_rescale, paths_compute, poses_compute, predictions_arm, predictions_verify, rates_compute,
    records_find, rows_write, rules_set, slots_compute, squares_compute, steps_compute, sums_compute,
};

/// pilot_predict's linear noise floor, m/s (PREDICT_LINEAR_NOISE; compared with C at start).
pub const LINEAR_NOISE: f64 = 0.5;
/// pilot_predict's angular noise floor, rad/s (PREDICT_ANGULAR_NOISE; compared with C at start).
pub const ANGULAR_NOISE: f64 = 1e-3;

/// players/input's PILOT_SLOTS: how many pilot slots there are (compared with C at start).
pub const PILOT_SLOTS: usize = 8;
/// virtual_players' VPL_BLOCK_MAX: the bytes of a slot's store (compared with C at start).
pub const STORE_MAX: u32 = 0x600;
/// pilot_predict's PREDICT_KINDS: the predictors scored (model, dead reckoning, none, display).
pub const PREDICT_KINDS: usize = 4;

/// pilot_stock's PSTK_EVENTS_MAX: a stock record's most events.
pub const EVENTS_MAX: usize = 31;
/// pilot_stock's PSTK_RING: the staging and capture rings' steps.
pub const STOCK_RING: u64 = 64;
/// pilot_stock's PSTK_FLAG_CURSOR: the record holds X4's cursor steering outputs.
pub const FLAG_CURSOR: u8 = 2;
/// pilot_stock's PSTK_ACTION event kind.
pub const KIND_ACTION: u8 = 0;
/// pilot_stock's PSTK_STATE event kind.
pub const KIND_STATE: u8 = 1;
/// pilot_stock's PSTK_RANGE event kind.
pub const KIND_RANGE: u8 = 2;
/// pilot_stock's PSTK_SPACE event kind.
pub const KIND_SPACE: u8 = 3;
/// X4's input range id of the mouse wheel: an impulse of its own tick (the C's literal 0xa).
pub const WHEEL_RANGE_ID: u32 = 0xa;

/// pilot_stock's replayed ranges (pstk_replay_ranges, OPRED_RANGES long: C asserts it).
pub fn replay_ranges() -> &'static [u16] {
    refer_slice(replay_ranges_at(), RANGES)
}

/// pilot_stock's replayed states (pstk_replay_states, OPRED_STATES long: C asserts it).
pub fn replay_states() -> &'static [u16] {
    refer_slice(replay_states_at(), STATES)
}

/// pilot_predict's PREDICT_MODEL: the model predictor's statistics.
pub const PREDICTOR_MODEL: usize = 0;
/// pilot_predict's PREDICT_DEAD: constant velocity's statistics.
pub const PREDICTOR_DEAD: usize = 1;
/// pilot_predict's PREDICT_NONE: the simulated pose's (no lead).
pub const PREDICTOR_NONE: usize = 2;
/// pilot_predict's PREDICT_DISPLAY: the drawn pose's statistics.
pub const PREDICTOR_DISPLAY: usize = 3;

/// The status row's histogram edges (m), C's opred_pos_edges (c_shared.h).
pub fn pos_edges() -> &'static [f64; BUCKETS - 1] {
    refer(pos_edges_at().cast::<[f64; BUCKETS - 1]>()).expect("opred_pos_edges")
}

/// pilot_predict's 3-vector dot product (predict_dot3).
pub fn dot3(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    dot3_c(a.as_ptr(), b.as_ptr())
}

/// a b^T of two rotations (predict_mul_transposed).
pub fn mul_transposed(a: &[f64; 9], b: &[f64; 9], out: &mut [f64; 9]) {
    mul_transposed_c(a.as_ptr(), b.as_ptr(), out.as_mut_ptr());
}

/// a b of two rotations (predict_mul).
pub fn mul(a: &[f64; 9], b: &[f64; 9], out: &mut [f64; 9]) {
    mul_c(a.as_ptr(), b.as_ptr(), out.as_mut_ptr());
}

/// A rotation's rotation vector (predict_log).
pub fn log(e: &[f64; 9], w: &mut [f64; 3]) {
    log_c(e.as_ptr(), w.as_mut_ptr());
}

/// A rotation vector's rotation (predict_exp).
pub fn exp(w: &[f64; 3], e: &mut [f64; 9]) {
    exp_c(w.as_ptr(), e.as_mut_ptr());
}

/// Makes a rotation orthonormal again (predict_orthonormalize).
pub fn orthonormalize(r: &mut [f64; 9]) {
    orthonormalize_c(r.as_mut_ptr());
}

/// The angle between two rotations (predict_angle).
pub fn angle(a: &[f64; 9], b: &[f64; 9]) -> f64 {
    angle_c(a.as_ptr(), b.as_ptr())
}

/// The body rates from one pose to the next over dt (predict_rates).
pub fn rates_between(from: &Pose, to: &Pose, dt: f64, v: &mut [f64; AXES]) {
    rates_c(from, to, dt, v.as_mut_ptr());
}

/// Moves a pose by body rates over dt (predict_advance).
pub fn advance(pose: &mut Pose, v: &[f64; AXES], dt: f64) {
    advance_c(pose, v.as_ptr(), dt);
}

/// The pose block's floats of a pose (predict_floats).
pub fn floats_of(pose: &Pose, out: &mut [f32; 12]) {
    floats_c(pose, out.as_mut_ptr());
}

/// A pose block's deviation from the floats (predict_view_deviation): position (m), rotation.
pub fn view_deviation(block: &[f32; 16], xyz: &[f32; 12], deviation: &mut [f64; 2]) {
    view_deviation_c(block.as_ptr(), xyz.as_ptr(), deviation.as_mut_ptr());
}

/// Calls own_throttle's join (opred_throttle_path) into `out`.
pub fn throttle_path_call(
    path: ThrottlePath,
    slot: c_uint,
    tick: u64,
    h: c_uint,
    out: &mut [f64; HORIZON_STEPS],
) -> c_uint {
    path(slot, tick, h, out.as_mut_ptr())
}

/// A pose from a pose block's floats (predict_pose_from_bank).
pub fn pose_from_bank(bank: &[f32; 16], out: &mut Pose) -> bool {
    pose_from_bank_c(bank.as_ptr(), out) != 0
}

/// Copies `out.len()` bytes of slot `slot`'s store from `at` (C's memcpy from pslots[slot].store + at).
pub fn store_copy(slot: c_uint, at: u32, out: &mut [u8]) {
    store_read(slot, at, out.as_mut_ptr(), out.len() as c_uint);
}

/// The word C's opred_open_at holds for slot `i` (NULL: none open).
pub fn open_at(i: c_uint) -> Address {
    Address::new(open_at_c(i) as usize)
}

/// Sets C's opred_open_at for slot `i`.
pub fn open_at_set(i: c_uint, at: Address) {
    open_at_set_c(i, at.as_c().cast::<c_void>());
}

/// opred_bank_read's C arguments: `out` of `size` bytes (C writes there: NULL with a size faults as C's would).
fn bank_read_c(slot: c_uint, address: c_uint, out: *mut c_void, size: c_uint) -> c_int {
    assert!(!out.is_null() || size == 0, "opred_bank_read out");
    flag(banks_read::read(slot, address, slice_mut(out.cast::<u8>(), size as usize)))
}

/// opred_display_pose's C arguments: `out` is 12 floats.
fn display_pose_c(slot: c_uint, offset: f64, out: *mut f32) -> c_int {
    let out = slice_mut(out.cast::<[f32; 12]>(), 1).first_mut().expect("opred_display_pose out");
    flag(displays_compute::pose(slot, offset, out))
}

/// render_display's clearance near large objects: 1 clear, 0 near, -1 unknown (rdisp_clear_of).
pub fn clear_of(zone: Address, object: Address, at: &[f64; 3], lead: f64) -> c_int {
    clear_of_c(zone, object, at.as_ptr(), lead)
}

/// Calls own_solver's join (opred_solver_path): the poses at tick+1..tick+steps by X4's own flight.
#[allow(clippy::too_many_arguments)]
pub fn solver_path_call(
    path: SolverPath,
    tick: u64,
    steps: c_uint,
    u_now: &[f64; OPRED_CHANNELS],
    u: &[[f64; OPRED_CHANNELS]],
    at: &Pose,
    rates: &[f64; AXES],
    again: bool,
    out: &mut [Pose],
) -> bool {
    path(tick, steps, u_now.as_ptr(), u.as_ptr(), at, rates.as_ptr(), c_int::from(again), out.as_mut_ptr())
        != 0
}

/// C's optional `double v[N]` out argument (NULL: None).
fn array_out<'a, const N: usize>(at: *mut f64) -> Option<&'a mut [f64; N]> {
    slice_mut(at.cast::<[f64; N]>(), 1).first_mut()
}

/// C's optional `const double v[N]` argument (NULL: None).
fn array_in<'a, const N: usize>(at: *const f64) -> Option<&'a [f64; N]> {
    refer(at.cast::<[f64; N]>())
}

/// opred_run's C arguments: the inputs copied first (a caller's pose may lie in the slot), then the run.
#[allow(clippy::too_many_arguments)]
fn run_c(
    p: *const Slot,
    path: c_int,
    base: *const Pose,
    v0: *const f64,
    dv0: *const f64,
    u: *const [f64; OPRED_CHANNELS],
    count: c_uint,
    steps: f64,
    out: *mut Pose,
    ends: [*mut f64; 3],
    nonfinite: *mut u64,
) {
    let pose = *model(base, "opred_run base");
    let v = *array::<AXES>(v0, "opred_run v0");
    let dv = array_in::<AXES>(dv0).copied();
    let start = RunStart { pose: &pose, v: &v, dv: dv.as_ref() };
    let [v_out, dv_out, disp] = ends;
    paths_compute::run(
        model(p, "opred_run p"),
        path,
        &start,
        refer_slice(u, count as usize),
        steps,
        model_mut(out, "opred_run out"),
        RunEnds {
            v: array_out(v_out),
            dv: array_out(dv_out),
            disp: array_out(disp),
            nonfinite: slice_mut(nonfinite, 1).first_mut(),
        },
    );
}

/// opred_carry's C arguments: `before` (a ring entry of the slot) copied, carried, written back.
fn carry_c(p: *mut Slot, before: *mut Entry, tick: u64, pose: *const Pose) -> c_int {
    let pose = *model(pose, "opred_carry pose");
    let mut entry = *model(before, "opred_carry before");
    let kept = slots_compute::carry(model_mut(p, "opred_carry p"), &mut entry, tick, &pose);
    *model_mut(before, "opred_carry before") = entry;
    flag(kept)
}

/// render_frames' join: the display time of this slot 10 relative to the step, in steps.
pub type DisplayOffset = extern "C" fn() -> f64;
/// own_throttle's join: (slot, tick, h, path out) -> steps covered.
pub type ThrottlePath = extern "C" fn(c_uint, u64, c_uint, *mut f64) -> c_uint;
/// own_solver's join: (tick, steps, u_now, u, at, rates, again, path out) -> drawn.
pub type SolverPath = extern "C" fn(
    u64,
    c_uint,
    *const f64,
    *const [f64; OPRED_CHANNELS],
    *const Pose,
    *const f64,
    c_int,
    *mut Pose,
) -> c_int;

/// C's `const double v[N]` argument as an array (C reads it: NULL faults there, here the expect).
fn array<'a, const N: usize>(at: *const f64, name: &str) -> &'a [f64; N] {
    refer(at.cast::<[f64; N]>()).expect(name)
}

/// C's `double v[N]` out or in/out argument as an array (NULL: the expect, where C faults).
fn array_mut<'a, const N: usize>(at: *mut f64, name: &str) -> &'a mut [f64; N] {
    slice_mut(at.cast::<[f64; N]>(), 1).first_mut().expect(name)
}

/// C's model pointer as a reference (NULL: the expect, where C faults).
fn model<'a, T>(at: *const T, name: &str) -> &'a T {
    refer(at).expect(name)
}

/// C's model pointer as a mutable reference (NULL: the expect, where C faults).
fn model_mut<'a, T>(at: *mut T, name: &str) -> &'a mut T {
    slice_mut(at, 1).first_mut().expect(name)
}

/// The OWN_PREDICT row into C's buffer (opred_row: status_begin .. status_end).
pub fn row_into(out: *mut c_char, capacity: usize) -> c_int {
    row(out, capacity, rows_write::row)
}

/// OWN_PREDICT_STATUS into C's buffer (opred_status: status_begin .. status_end).
pub fn status_into(out: *mut c_char, capacity: usize) -> c_int {
    row(out, capacity, rows_write::status)
}

/// opred_rls_gain's C arguments: P (n x n), x (n), k (n) as slices, then the gain.
fn rls_gain_c(p: *mut f64, n: c_uint, x: *const f64, k: *mut f64) -> c_int {
    let n = n as usize;
    assert!(!p.is_null() && !x.is_null() && !k.is_null(), "opred_rls_gain");
    flag(squares_compute::gain(slice_mut(p, n * n), n, refer_slice(x, n), slice_mut(k, n)))
}

x4::c_api! {
    module "presentation/render/own_predict" prefix x4opred;
    state {
        opred_slots: [Slot; PILOT_SLOTS] = STATE.slots;
        opred_mode: c_int = STATE.arming.mode;
        opred_armed: c_int = STATE.arming.armed;
        opred_others: c_int = STATE.arming.others;
        opred_cap: c_uint = STATE.arming.cap;
        opred_tau_ms: c_uint = STATE.arming.tau_ms;
        opred_horizon: c_uint = STATE.arming.horizon;
        opred_frames: u64 = STATE.arming.frames;
        opred_last_tick: u64 = STATE.arming.last_tick;
        opred_stage: CText = STATE.arming.stage;
        opred_failures: Volatile<i64> = STATE.arming.failures;
        opred_display_offset: Option<extern "C" fn() -> f64> = STATE.joins.display_offset;
        opred_throttle_path: Option<extern "C" fn(c_uint, u64, c_uint, *mut f64) -> c_uint> =
            STATE.joins.throttle_path;
        opred_solver_path: Option<extern "C" fn(u64, c_uint, *const f64, *const [f64; OPRED_CHANNELS], *const Pose,
                                                *const f64, c_int, *mut Pose) -> c_int> = STATE.joins.solver_path;
        opred_solver_drawn: u64 = STATE.joins.solver_drawn;
        opred_solver_switches: u64 = STATE.joins.solver_switches;
        opred_blocks: [[f32; 32]; PILOT_SLOTS] = STATE.blocks;
        opred_open_saved: [Address; PILOT_SLOTS] = STATE.open.saved;
        opred_open_object: [Address; PILOT_SLOTS] = STATE.open.object;
        opred_open: c_int = STATE.open.count;
        opred_present_catchup: u64 = STATE.present.catchup;
        opred_present_calls: u64 = STATE.present.calls;
        opred_present_applied: u64 = STATE.present.applied;
        opred_present_restored: u64 = STATE.present.restored;
        opred_present_lost: u64 = STATE.present.lost;
        opred_present_refused: u64 = STATE.present.refused;
        opred_present_stale: u64 = STATE.present.stale;
        opred_present_previous: u64 = STATE.present.previous;
        opred_present_thread: u64 = STATE.present.thread;
        opred_follow_written: u64 = STATE.follow.written;
        opred_follow_restored: u64 = STATE.follow.restored;
        opred_follow_eye: u64 = STATE.follow.eye;
        opred_follow_rdisp: u64 = STATE.follow.rdisp;
        opred_follow_outside: u64 = STATE.follow.outside;
        opred_follow_parent: u64 = STATE.follow.parent;
        opred_follow_table: u64 = STATE.follow.table;
        opred_follow_cached: u64 = STATE.follow.cached;
        opred_follow_replaced: u64 = STATE.follow.replaced;
        opred_hud_exact: u64 = STATE.hud.exact;
        opred_hud_provisional: u64 = STATE.hud.provisional;
        opred_hud_stale: u64 = STATE.hud.stale;
        opred_hud_refused: u64 = STATE.hud.refused;
        opred_run_from: u64 = STATE.run_from;
        opred_stop_rule: c_int = STATE.stop_rule;
        opred_turns_rule: c_int = STATE.turns_rule;
        opred_zones_rule: c_int = STATE.zones_rule;
        opred_smooth_rule: c_int = STATE.smooth_rule;
        opred_ramp_rule: c_int = STATE.ramp_rule;
        opred_suit_mode: c_int = STATE.suit_mode;
    }
    functions {
        fn opred_index(list: *const u16, count: c_uint, id: c_uint) -> c_int =
            channels_find::index(refer_slice(list, count as usize), id);
        fn opred_rls_init(p: *mut f64, n: c_uint) = {
            assert!(!p.is_null(), "opred_rls_init P");
            squares_compute::init(slice_mut(p, n as usize * n as usize), n as usize)
        };
        fn opred_rls_gain(p: *mut f64, n: c_uint, x: *const f64, k: *mut f64) -> c_int = rls_gain_c(p, n, x, k);
        fn opred_dot(a: *const f64, b: *const f64, n: c_uint) -> f64 =
            squares_compute::dot(refer_slice(a, n as usize), refer_slice(b, n as usize), n as usize);
        fn opred_command_reset(m: *mut CommandModel) = command_compute::reset(model_mut(m, "opred_command_reset m"));
        fn opred_command_ready(m: *const CommandModel, c: c_uint) -> c_int =
            flag(command_compute::ready(model(m, "opred_command_ready m"), c as usize));
        fn opred_command_learn(m: *mut CommandModel, u_prev: *const f64, phi: *const f64, u_now: *const f64) =
            command_compute::learn(
                model_mut(m, "opred_command_learn m"),
                array(u_prev, "u_prev"),
                array(phi, "phi"),
                array(u_now, "u_now"),
            );
        fn opred_command_step(m: *const CommandModel, u_prev: *const f64, phi: *const f64, u: *mut f64) =
            command_compute::step(model(m, "opred_command_step m"), array(u_prev, "u_prev"), array(phi, "phi"),
                array_mut(u, "u"));
        fn opred_noise(axis: c_uint) -> f64 = axes_compute::noise(axis);
        fn opred_axis_reset(a: *mut AxisModel) = axes_compute::reset(model_mut(a, "opred_axis_reset a"));
        fn opred_axis_ready(a: *const AxisModel) -> c_int = flag(axes_compute::ready(model(a, "opred_axis_ready a")));
        fn opred_axis_predict(a: *const AxisModel, v: f64, u: *const f64) -> f64 =
            axes_compute::predict(model(a, "opred_axis_predict a"), v, array(u, "u"));
        fn opred_axis_learn(a: *mut AxisModel, axis: c_uint, v_prev: f64, u_prev: *const f64, u: *const f64,
                            v_now: f64) =
            axes_compute::learn(model_mut(a, "opred_axis_learn a"), axis, v_prev, array(u_prev, "u_prev"),
                array(u, "u"), v_now);
        fn opred_axes_step(axes: *const AxisModel, model_on: c_int, v: *mut f64, u: *const f64, nonfinite: *mut u64) =
            axes_compute::axes_step(
                refer(axes.cast::<[AxisModel; AXES]>()).expect("opred_axes_step axes"),
                model_on != 0,
                array_mut(v, "v"),
                array(u, "u"),
                slice_mut(nonfinite, 1).first_mut(),
            );
        fn opred_fold(h: *mut Held, r: *const Record, actions: *mut u64, edges: *mut u64) =
            held_compute::fold(model_mut(h, "opred_fold h"), model(r, "opred_fold r"), slice_mut(actions, 1).first_mut(),
                slice_mut(edges, 1).first_mut());
        fn opred_features(h: *const Held, phi: *mut f64) =
            held_compute::features(model(h, "opred_features h"), array_mut(phi, "phi"));
        fn opred_record_applied(slot: c_uint, t: u64, r: *mut Record) -> c_int =
            flag(records_find::applied(slot, t, slice_mut(r, 1).first_mut()));
        fn opred_record_pending(slot: c_uint, own: c_int, t: u64, r: *mut Record) -> c_int =
            flag(records_find::pending(slot, own != 0, t, slice_mut(r, 1).first_mut()));
        fn opred_run(p: *const Slot, path: c_int, base: *const Pose, v0: *const f64, dv0: *const f64,
                     u: *const [f64; OPRED_CHANNELS], count: c_uint, steps: f64, out: *mut Pose, v_out: *mut f64,
                     dv_out: *mut f64, disp: *mut f64, nonfinite: *mut u64) =
            run_c(p, path, base, v0, dv0, u, count, steps, out, [v_out, dv_out, disp], nonfinite);
        fn opred_rate_score(p: *mut Slot, now: *const Entry) = {
            let now = *model(now, "opred_rate_score now");
            paths_compute::rate_score(model_mut(p, "opred_rate_score p"), &now)
        };
        fn opred_future(p: *mut Slot, slot: c_uint, tick: u64, h: c_uint, u_now: *const f64,
                        u: *mut [f64; OPRED_CHANNELS]) -> c_uint = {
            let u_now = *array::<OPRED_CHANNELS>(u_now, "opred_future u_now");
            paths_compute::future(model(p, "opred_future p"), slot, tick, h, &u_now, slice_mut(u, h as usize))
        };
        fn opred_sums(now: *const Held, u_now: *const f64, differs: *mut c_uint) -> c_int =
            sums_compute::sums(model(now, "opred_sums now"), array(u_now, "u_now"),
                model_mut(differs, "opred_sums differs"));
        fn opred_mouse(now: *const Held, u_now: *const f64, then: *const Held, exact: c_int, u: *mut f64) = {
            let then = *model(then, "opred_mouse then");
            sums_compute::mouse(model(now, "opred_mouse now"), array(u_now, "u_now"), &then, exact,
                array_mut(u, "u"))
        };
        fn opred_band_part(continuation: *const Pose, next: *const Pose, band_position: f64, band_angle: f64,
                          b: *mut Offset) = {
            let (continuation, next) = (*model(continuation, "continuation"), *model(next, "next"));
            *model_mut(b, "band") = corrections_compute::band_part(&continuation, &next, band_position, band_angle);
        };
        fn opred_smooth(c: *mut Offset, continuation: *const Pose, next: *const Pose, lambda: f64,
                        snap_position: f64, band_position: f64, band_angle: f64) -> c_int = {
            let (continuation, next) = (*model(continuation, "continuation"), *model(next, "next"));
            let bands = Bands { lambda, snap_position, band_position, band_angle };
            flag(corrections_compute::smooth(model_mut(c, "opred_smooth c"), &continuation, &next, &bands))
        };
        fn opred_stat_add(s: *mut Stat, value: f64, edges: *const f64) =
            poses_compute::stat_add(model_mut(s, "opred_stat_add s"), value, array_in(edges));
        fn opred_floats(pose: *const Pose, out: *mut f32) =
            poses_compute::floats(model(pose, "opred_floats pose"),
                slice_mut(out.cast::<[f32; 12]>(), 1).first_mut().expect("opred_floats out"));
        fn opred_same(block: *const f32, xyz: *const f32) -> c_int =
            flag(poses_compute::same(refer(block.cast::<[f32; 16]>()).expect("opred_same block"),
                refer(xyz.cast::<[f32; 12]>()).expect("opred_same xyz")));
        fn opred_cap_step(cap: f64, lead: f64, free: c_int, step: f64) -> f64 =
            corrections_compute::cap_step(cap, lead, free != 0, step);
        fn opred_cap_apply(shown: *mut Pose, sim: *const Pose, cap: f64) -> c_int = {
            let sim = *model(sim, "opred_cap_apply sim");
            flag(corrections_compute::cap_apply(model_mut(shown, "opred_cap_apply shown"), &sim, cap))
        };
        fn opred_along(base: *const Pose, path: *const Pose, count: c_uint, steps: f64, out: *mut Pose,
                       rates: *mut f64) = {
            let base = *model(base, "opred_along base");
            poses_compute::along(&base, refer_slice(path, count as usize), steps, model_mut(out, "opred_along out"),
                array_mut(rates, "rates"))
        };
        fn opred_reset(p: *mut Slot, cause: c_uint) = slots_compute::reset(model_mut(p, "opred_reset p"), cause);
        fn opred_carry(p: *mut Slot, before: *mut Entry, tick: u64, pose: *const Pose) -> c_int =
            carry_c(p, before, tick, pose);
        fn opred_fold_applied(p: *mut Slot, slot: c_uint, tick: u64) =
            slots_compute::fold_applied(model_mut(p, "opred_fold_applied p"), slot, tick);
        fn opred_check(p: *mut Slot, now: *const Entry) = {
            let now = *model(now, "opred_check now");
            predictions_verify::check(model_mut(p, "opred_check p"), &now)
        };
        fn opred_arm(mode: c_int, others: c_int, tau_ms: c_uint, cap: c_uint, why: *mut CText) -> c_int =
            flag(predictions_arm::arm(mode, others, tau_ms, cap, model_mut(why, "opred_arm why")));
        fn opred_delay_adopted() = horizons_set::delay_adopted();
        fn opred_frame(tick: u64, why: *mut CText) -> c_int =
            flag(frames_compute::frame(tick, model_mut(why, "opred_frame why")));
        fn opred_slot_frame(index: c_uint, tick: u64) = steps_compute::slot_frame(index, tick);
        fn opred_suit_set(mode: c_int) -> c_int = flag(suit_models::set(mode));
        fn opred_feel(stop: c_int, turns: c_int, zones: c_int, smooth: c_int, ramp: c_int) -> c_int =
            flag(rules_set::feel(stop, turns, zones, smooth, ramp));
        fn opred_rate_reset(r: *mut RateModel) = rates_compute::reset(model_mut(r, "opred_rate_reset r"));
        fn opred_rate_target(r: *const RateModel, u: *const f64) -> f64 =
            rates_compute::target(model(r, "opred_rate_target r"), array(u, "u"));
        fn opred_rate_ready(r: *const RateModel) -> c_int = flag(rates_compute::ready(model(r, "opred_rate_ready r")));
        fn opred_rate_use(r: *const RateModel) -> c_int = flag(rates_compute::usable(model(r, "opred_rate_use r")));
        fn opred_rate_step(r: *const RateModel, v: f64, dv: *mut f64, u: *const f64) -> f64 =
            rates_compute::step(model(r, "opred_rate_step r"), v, model_mut(dv, "opred_rate_step dv"), array(u, "u"));
        fn opred_row(out: *mut c_char, capacity: usize) -> c_int = row_into(out, capacity);
        fn opred_status(out: *mut c_char, capacity: usize) -> c_int = status_into(out, capacity);
        fn opred_mean(s: *const Stat) -> f64 = rows_write::mean(model(s, "opred_mean s"));
        fn opred_ready_mask(p: *const Slot) -> c_uint = rows_write::ready_mask(model(p, "opred_ready_mask p"));
        fn opred_rate_switched(from_hz: c_uint, to_hz: c_uint) = models_rescale::rate_switched(from_hz, to_hz);
        fn opred_store_offset(address: c_uint, size: c_uint) -> c_int = banks_read::store_offset(address, size);
        fn opred_bank_read(slot: c_uint, address: c_uint, out: *mut c_void, size: c_uint) -> c_int =
            bank_read_c(slot, address, out, size);
        fn opred_autopilot(slot: c_uint) -> c_uint = banks_read::autopilot(slot);
        fn opred_display_pose(slot: c_uint, offset: f64, out: *mut f32) -> c_int = display_pose_c(slot, offset, out);
        fn opred_hud_offset() -> f64 = displays_compute::hud_offset();
        fn opred_owns(object: *const c_void) -> c_int = flag(blocks_verify::owns(Address::new(object as usize)));
        fn opred_present_enter_as(hud: c_int) -> c_int = flag(blocks_install::enter_as(hud != 0));
        fn opred_present_enter() -> c_int = flag(blocks_install::enter_as(false));
        fn opred_present_leave(entered: c_int) = blocks_restore::leave(entered != 0);
        fn opred_check_live() -> c_int = flag(blocks_verify::live());
        fn opred_rate_learn(r: *mut RateModel, axis: c_uint, v2: f64, v1: f64, v0: f64, u2: *const f64,
                            u1: *const f64, u0: *const f64) =
            rates_compute::learn(model_mut(r, "opred_rate_learn r"), axis, &Ticks {
                v2,
                v1,
                v0,
                u2: array(u2, "u2"),
                u1: array(u1, "u1"),
                u0: array(u0, "u0"),
            });
    }
    lua {
        lua_own_predict = lua_export::own_predict;
        lua_own_predict_feel = lua_export::own_predict_feel;
        lua_own_predict_frame = lua_export::own_predict_frame;
        lua_own_predict_status = lua_export::own_predict_status;
        lua_own_predict_hud_arm = lua_export::own_predict_hud_arm;
        lua_own_predict_hud = lua_export::own_predict_hud;
        lua_own_predict_hud_open = lua_export::own_predict_hud_open;
        lua_own_predict_hud_status = lua_export::own_predict_hud_status;
    }
    imports {
        fn replay_ranges_at() -> *const u16 = "pstk_replay_ranges";
        fn replay_states_at() -> *const u16 = "pstk_replay_states";
        fn staged_tick(row: c_uint, i: c_uint) -> u64 = "pstk_ring[row][i].tick";
        fn staged_length(row: c_uint, i: c_uint) -> c_uint = "pstk_ring[row][i].length";
        fn staged_present(row: c_uint, i: c_uint) -> c_uint = "pstk_ring[row][i].present";
        fn staged_decode(row: c_uint, i: c_uint, r: &mut Record) -> c_int =
            "pstk_decode(pstk_ring[row][i].bytes, pstk_ring[row][i].length, r)";
        fn delay_follows_rate() -> c_int = "pilot_delay_of != NULL";
        fn delay() -> c_uint = "pilot_delay";
        fn delay_for(tick: u64) -> c_uint = "pilot_delay_for(tick)";
        fn stats_issued() -> u64 = "stats.issued";
        fn stats_slot() -> c_uint = "stats.slot";
        fn pilot_armed() -> c_int = "pilot_armed";
        fn pilot_source_is_wire() -> c_int = "pilot_source == PILOT_SOURCE_WIRE";
        fn native_armed() -> c_int = "pnat_armed";
        fn native_mode_is_stock() -> c_int = "pnat_mode == PNAT_MODE_STOCK";
        fn stock_capturing() -> c_int = "pstk_capturing";
        fn stock_capture_slot() -> c_uint = "pstk_capture_slot";
        fn stock_slot_mask() -> c_uint = "pstk_slot_mask";
        fn stock_frame_tick() -> u64 = "pstk_frame_tick";
        fn suit_of(object: Address) -> c_int = "opred_suit_of(object)";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn slot_present(slot: c_uint, tick: u64) -> c_int = "pilot_slot_present(slot, tick)";
        fn pilot_predict_armed() -> c_int = "predict_armed";
        fn render_rng_installed() -> c_int = "render_rng_installed";
        fn render_rng_split() -> c_int = "render_rng_mode == RENDER_RNG_SPLIT";
        fn predict_pins() -> c_int = "predict_pins()";
        fn display_pins() -> c_int = "rdisp_pins()";
        fn open_at_clear() = "memset(opred_open_at, 0, sizeof(opred_open_at))";
        fn slot_object(index: c_uint) -> Address = "pilot_slots[index].object";
        fn slot_dead(index: c_uint) -> c_uint = "pilot_slots[index].dead";
        fn slot_resolved(index: c_uint) -> c_uint = "pilot_slots[index].resolved";
        fn pose_from_bank_c(bank: *const f32, out: &mut Pose) -> c_int = "predict_pose_from_bank(bank, out)";
        fn clear_of_c(zone: Address, object: Address, at: *const f64, lead: f64) -> c_int =
            "rdisp_clear_of(zone, object, at, lead)";
        fn offset_apply(pose: &Pose, c: &Offset, out: &mut Pose) = "predict_offset_apply(pose, c, out)";
        fn tick_dt() -> f64 = "PREDICT_DT";
        fn tick_dt_at(tick: u64) -> f64 = "gate_tick_dt_at(tick)";
        fn pos_edges_at() -> *const f64 = "opred_pos_edges";
        fn dot3_c(a: *const f64, b: *const f64) -> f64 = "predict_dot3(a, b)";
        fn mul_transposed_c(a: *const f64, b: *const f64, out: *mut f64) = "predict_mul_transposed(a, b, out)";
        fn mul_c(a: *const f64, b: *const f64, out: *mut f64) = "predict_mul(a, b, out)";
        fn log_c(e: *const f64, w: *mut f64) = "predict_log(e, w)";
        fn exp_c(w: *const f64, e: *mut f64) = "predict_exp(w, e)";
        fn orthonormalize_c(r: *mut f64) = "predict_orthonormalize(r)";
        fn angle_c(a: *const f64, b: *const f64) -> f64 = "predict_angle(a, b)";
        fn distance(a: &Pose, b: &Pose) -> f64 = "predict_distance(a, b)";
        fn rates_c(from: &Pose, to: &Pose, dt: f64, v: *mut f64) = "predict_rates(from, to, dt, v)";
        fn advance_c(pose: &mut Pose, v: *const f64, dt: f64) = "predict_advance(pose, v, dt)";
        fn floats_c(pose: &Pose, out: *mut f32) = "predict_floats(pose, out)";
        fn view_deviation_c(block: *const f32, xyz: *const f32, deviation: *mut f64) =
            "predict_view_deviation(block, xyz, deviation)";
        fn local_used(i: c_uint) -> c_uint = "pstk_locals[i].used";
        fn local_capture(i: c_uint) -> u64 = "pstk_locals[i].capture";
        fn local_apply(i: c_uint) -> u64 = "pstk_locals[i].apply";
        fn local_decode(i: c_uint, r: &mut Record) -> c_int = "pstk_decode(pstk_locals[i].bytes, pstk_locals[i].length, r)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn stats_active() -> c_int = "stats.active";
        fn boot_phase() -> c_int = "boot_phase";
        fn arm_joined(kind: c_int, others: c_int, tau_ms: c_uint, cap: c_uint, why: &mut CText) -> c_int =
            "opred_arm_joined(kind, others, tau_ms, cap, why)";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn hud_arm() -> c_int = "ophud_arm()";
        fn hud_why() -> CText = "ophud_why";
        fn hud_enter_as(force: c_int) -> c_int = "ophud_enter_as(force)";
        fn hud_open() -> c_int = "ophud_open";
        fn hud_leave() = "ophud_leave()";
        fn hud_unbalanced_count() = "(void)++ophud_unbalanced";
        fn hud_status(out: *mut c_char, capacity: usize) -> c_int = "ophud_status(out, capacity)";
        fn hud_in_ui() -> c_int = "ophud_in_ui";
        fn pres_paused() -> c_int = "pres_paused";
        fn fpres_open() -> c_int = "fpres_open";
        fn fpres_view_mark(slot: c_uint) = "fpres_view_mark(slot)";
        fn region_count() -> c_uint = "(unsigned)VPL_REGION_COUNT";
        fn region_in_store(i: c_uint) -> c_int =
            "vpl_regions[i].base == VPL_BASE_IMAGE && (PSLOT_CLASSES >> vpl_regions[i].cls & 1u)";
        fn region_offset(i: c_uint) -> c_uint = "vpl_regions[i].offset";
        fn region_size(i: c_uint) -> c_uint = "vpl_regions[i].size";
        fn native_base() -> Address = "pnat_base";
        fn slot_seated(slot: c_uint) -> c_int = "pslots[slot].seated != 0";
        fn store_read(slot: c_uint, at: c_uint, out: *mut u8, size: c_uint) =
            "(void)memcpy(out, pslots[slot].store + at, size)";
        fn join_catching_up() -> c_int = "join_catching_up()";
        fn ui_thread() -> u32 = "ui_thread";
        fn open_at_c(i: c_uint) -> *mut c_void = "(void *)opred_open_at[i]";
        fn open_at_set_c(i: c_uint, at: *mut c_void) = "(void)(opred_open_at[i] = at)";
        fn block_at(i: c_uint) -> Address = "(unsigned char *)opred_blocks[i]";
    }
    constants {
        OPRED_SUIT_LEAD = suit_models::LEAD;
        OPRED_SUIT_OFF = suit_models::OFF;
        OPRED_SUIT_REFIT = suit_models::REFIT;
        OPRED_SUIT_MODES = suit_models::NAMES.len();
        OPRED_OFF = MODE_OFF;
        OPRED_OBSERVE = MODE_OBSERVE;
        OPRED_PRESENT = MODE_PRESENT;
        OPRED_SWAP = MODE_SWAP;
        OPRED_HORIZON_MAX = HORIZON_MAX;
        OPRED_TAU_MAX_MS = TAU_MAX_MS;
        OPRED_CURSOR = CURSOR;
        OPRED_RANGES = RANGES;
        OPRED_STATES = STATES;
        OPRED_FEATURES = FEATURES;
        OPRED_CHANNELS = CHANNELS;
        OPRED_CMD_DIM = CMD_DIM;
        OPRED_AXES = AXES;
        OPRED_AXIS_DIM = AXIS_DIM;
        OPRED_READY = READY;
        OPRED_BETTER = BETTER;
        OPRED_SLOW = SLOW;
        OPRED_FAST = FAST;
        OPRED_LAMBDA = LAMBDA;
        OPRED_P0 = P0;
        OPRED_P_TRACE = P_TRACE;
        OPRED_OUTLIER = OUTLIER;
        OPRED_UNEXPLAINED = UNEXPLAINED;
        OPRED_REFUSING = REFUSING;
        OPRED_ENVELOPE_DECAY = ENVELOPE_DECAY;
        OPRED_ENVELOPE_MARGIN = ENVELOPE_MARGIN;
        OPRED_ENVELOPE_GROWTH = ENVELOPE_GROWTH;
        OPRED_SATURATED = SATURATED;
        OPRED_RATE_STEADY = RATE_STEADY;
        OPRED_RATE_STILL = RATE_STILL;
        OPRED_RATE_P0 = RATE_P0;
        PSTK_EVENTS_MAX = EVENTS_MAX;
        PSTK_RING = STOCK_RING;
        PSTK_FLAG_CURSOR = FLAG_CURSOR;
        PSTK_ACTION = KIND_ACTION;
        PSTK_STATE = KIND_STATE;
        PSTK_RANGE = KIND_RANGE;
        PSTK_SPACE = KIND_SPACE;
        OPRED_PATH_DEAD = PATH_DEAD;
        OPRED_PATH_CHOSEN = PATH_CHOSEN;
        OPRED_PATH_AXIS = PATH_AXIS;
        OPRED_PATH_RATE = PATH_RATE;
        OPRED_RATE_SCORE = RATE_SCORE;
        OPRED_TOLD_RATE = TOLD_RATE;
        OPRED_TOLD_ANGLE = TOLD_ANGLE;
        OPRED_SNAP_ANGLE = SNAP_ANGLE;
        OPRED_CAP_STEP_MIN = CAP_STEP_MIN;
        OPRED_LEAD_POSITION = LEAD_POSITION;
        OPRED_SAME_POSITION = SAME_POSITION;
        OPRED_SAME_ROTATION = SAME_ROTATION;
        OPRED_CARRY_MIN = CARRY_MIN;
        OPRED_SPEED_SUSPEND = SPEED_SUSPEND;
        OPRED_CARRY_CLEAR = CARRY_CLEAR;
        PREDICT_MODEL = PREDICTOR_MODEL;
        PREDICT_DEAD = PREDICTOR_DEAD;
        PREDICT_NONE = PREDICTOR_NONE;
        PREDICT_DISPLAY = PREDICTOR_DISPLAY;
        OPRED_STALE_MOTION = STALE_MOTION;
        OPRED_TELEPORT = TELEPORT;
        OPRED_TELEPORT_STEPS = TELEPORT_STEPS;
        OPRED_SPEED_RESUME = SPEED_RESUME;
        OPRED_LEAD_ANGLE = LEAD_ANGLE;
        OPRED_TRUST_POSITION = TRUST_POSITION;
        OPRED_TRUST_LEAD = TRUST_LEAD;
        OPRED_RAMP = RAMP;
        OPRED_SOFT = SOFT;
        OPRED_SOFT_STEPS = SOFT_STEPS;
        OPRED_SNAP_POSITION = SNAP_POSITION;
        OPRED_BAND_POSITION = BAND_POSITION;
        OPRED_BAND_ANGLE = BAND_ANGLE;
        OPRED_BAND_FRACTION = BAND_FRACTION;
        OPRED_BAND_MOTION = BAND_MOTION;
        OPRED_RESET_READ = RESET_READ;
        OPRED_RESET_PARENT = RESET_PARENT;
        OPRED_RESET_JUMP = RESET_JUMP;
        OPRED_RESET_SHIP = RESET_SHIP;
        OPRED_RESET_DEAD = RESET_DEAD;
        OPRED_RING = RING;
        OPRED_RESETS = RESETS;
        OPRED_BUCKETS = BUCKETS;
        PILOT_SLOTS = PILOT_SLOTS;
        VPL_BLOCK_MAX = STORE_MAX;
        OPRED_BLOCK_BYTES = BLOCK_BYTES;
        OPRED_BLOCK_MIN = BLOCK_MIN;
        OPRED_BANK_ROT = BANK_ROT;
        OPRED_BANK_THROTTLE = BANK_THROTTLE;
        OPRED_BANK_LINEAR = BANK_LINEAR;
        OPRED_BANK_FLIGHT = BANK_FLIGHT;
        OPRED_BANK_AUTOPILOT = BANK_AUTOPILOT;
        PREDICT_KINDS = PREDICT_KINDS;
        PREDICT_LINEAR_NOISE = LINEAR_NOISE;
        PREDICT_ANGULAR_NOISE = ANGULAR_NOISE;
    }
    layouts {
        type opred_command = CommandModel { w: w, P: p, err_model: err_model, err_hold: err_hold, lo: lo, hi: hi,
                                            samples: samples, seen: seen };
        type opred_axis = AxisModel { w: w, P: p, err_model: err_model, err_hold: err_hold, err_fast: err_fast,
                                      envelope: envelope, refusing: refusing, samples: samples, refused: refused,
                                      saturated: saturated };
        type opred_rate = RateModel { G: g, PG: pg, w: w, Pw: pw, envelope: envelope, err: err, steady: steady,
                                      fitted: fitted, checks: checks, used: used, ap: ap, ap_err: ap_err,
                                      ap_checks: ap_checks };
        type pstk_event = Event { kind: kind, id: id, value: value };
        type pstk_record = Record { flags: flags, capture16: capture16, cursor: cursor, aim: aim, steer: steer,
            view: view, fov: fov, target: target, count: count, events: events, pick: pick, pick_point: pick_point,
            pick_vector: pick_vector, pick_distance: pick_distance, has_ledger: has_ledger, ledger: ledger };
        type predict_pose = Pose { p: p, r: r };
        type predict_offset = Offset { p: p, r: r };
        type opred_held = Held { range: range, state: state, cursor: cursor };
        type opred_entry = Entry { tick: tick, made: made, valid: valid, rates_valid: rates_valid, u_valid: u_valid,
                                   flight: flight, predicted: predicted, display_valid: display_valid,
                                   disp_valid: disp_valid, synthetic: synthetic, autopilot: autopilot, sim: sim,
                                   rates: rates, u: u, made_pose: made_pose, made_old: made_old,
                                   old_valid: old_valid, disp: disp };
        type opred_stat = Stat { n: n, sum: sum, sq: sq, max: max, bucket: bucket };
        type opred_models = Models { cmd: command, axis: axis, rate: rate, valid: valid };
        type opred_slot = Slot { enabled: enabled, own: own, suspended: suspended, have_end: have_end, ready: ready,
                                 checked_now: checked_now, object: object, parent: parent, cmd: command, axis: axis,
                                 held: held, held_tick: held_tick, phi: features, ring: ring,
                                 correction: correction, end: end, display: display, sim: sim,
                                 end_rates: end_rates, h_eff: horizon_steps, shown: shown, sim_floats: sim_floats,
                                 prev_floats: prev_floats, prev_valid: prev_valid, display_tick: display_tick,
                                 pos: pos, ang: ang, lead_pos: lead_pos, lead_ang: lead_ang, old_pos: old_pos,
                                 old_ang: old_ang, last_shown_pos: last_shown_pos, last_shown_ang: last_shown_ang,
                                 last_pos: last_pos, last_ang: last_ang, lead_now_pos: lead_now_pos,
                                 lead_now_ang: lead_now_ang, cap: cap, capped: capped, clear: clear,
                                 carried: carried, carry_until: carry_until, distrust_until: distrust_until,
                                 distrusts: distrusts, distrusted: distrusted, samples: samples,
                                 predictions: predictions, checked: checked, resets: resets, snaps: snaps,
                                 bounded: bounded, suspends: suspends, missing: missing, missing_now: missing_now,
                                 actions: actions, edges: edges, nonfinite: nonfinite, solver_tick: solver_tick,
                                 soft_until: soft_until, solver_h: solver_h, solver_was: solver_was,
                                 sums_differ: sums_differ, switched: switched, solver_u: solver_u, stale: stale,
                                 stopped: stopped, frame_n: frame_n, frame_still: frame_still,
                                 frame_sum: frame_sum, frame_max: frame_max, frame_last: frame_last,
                                 frame_parent: frame_parent, frame_jerk_n: frame_jerk_n,
                                 frame_jerk_sq: frame_jerk_sq, frame_jerk_max: frame_jerk_max,
                                 frame_rot: frame_rot, frame_turn: frame_turn, frame_rot_valid: frame_rot_valid,
                                 raw_valid: raw_valid, raw_flight: raw_flight, raw_autopilot: raw_autopilot,
                                 raw_sample: raw_sample, raw_u: raw_u, raw_v: raw_v, raw_lead: raw_lead,
                                 rate: rate, end_dv: end_dv, rate_mask: rate_mask, band: band, suit: suit,
                                 other: other, suit_ticks: suit_ticks, suit_swaps: suit_swaps, suit_solver: suit_solver };
    }
}
