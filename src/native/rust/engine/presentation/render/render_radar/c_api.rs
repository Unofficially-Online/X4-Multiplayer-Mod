//! C owns the radar state read by the fixtures, the render wrappers and the status row.
use x4::c::*;
use crate::win_ffi::c_long;
use x4::mem::Plain;
use x4::{Address, CText};

use super::types::{self, Bank, Matrix, Pose, RawPose, Table, Vector};
use super::x4_needs::{self, EYE_BYTES};
use super::{banks_apply, bars, control_arm, draws_apply, frames_compute, pins_verify, status_write};

/// One guarded copy through the gate so its patched view is visible to radar too.
fn sample<T: Plain + Default>(at: Address) -> Option<T> {
    let mut value = T::default();
    let out = core::ptr::from_mut(&mut value).cast::<u8>();
    (sample_c(at, out, size_of::<T>()) != 0).then_some(value)
}

/// The published bank index, initially invalid if the read fails.
pub fn bank_index(at: Address) -> Option<u32> {
    let mut index = 2u32;
    (sample_c(at, core::ptr::from_mut(&mut index).cast(), size_of::<u32>()) != 0).then_some(index)
}

/// A pointer-sized sample, distinguishing a NULL value from a failed read.
pub fn pointer(at: Address) -> Option<Address> {
    sample(at)
}

/// A single count, runtime ID or block-cache word.
pub fn word(at: Address) -> Option<u64> {
    sample(at)
}

/// A complete pose in one read.
pub fn sample_pose(at: Address) -> Option<RawPose> {
    sample(at)
}

/// The map centre, including its fourth lane.
pub fn sample_centre(at: Address) -> Option<[f32; 4]> {
    sample(at)
}

/// The display's per-camera table lookup also enforces its chain bounds.
pub fn table_of(camera: Address, bank: u32) -> Option<Table> {
    let mut entries = Address::NULL;
    let mut count = 0;
    let mut anchor = Address::NULL;
    if lookup(camera, bank, &mut entries, &mut count, &mut anchor) == 0 {
        return None;
    }
    Some(Table { entries, count: count as u32, anchor })
}

/// Read exactly the populated portion of a camera bank in a single operation.
pub fn read_table(table: &Table, bytes: &mut Bank) -> bool {
    sample_c(table.entries, bytes.as_mut_ptr(), table.count as usize * x4_needs::ENTRY) != 0
}

/// Key in a local snapshot of the camera's ancestor chain.
pub fn key(bytes: &Bank, i: u32) -> Address {
    entry_key(bytes.as_ptr(), i)
}

/// Extract the four pose rows without the camera key.
pub fn entry(bytes: &Bank, i: u32) -> RawPose {
    let mut out = [0.0; 16];
    entry_pose(bytes.as_ptr(), i, out.as_mut_ptr());
    out
}

/// Copy one saved pose from render_display's earlier pass into the local snapshot.
pub fn restore_original(bytes: &mut Bank, n: u32, i: u32) {
    let at = i as usize * x4_needs::ENTRY + x4_needs::POSE;
    copy_other(bytes[at..].as_mut_ptr(), n, i);
}

/// Finiteness as checked by render_display.
pub fn finite(pose: &RawPose) -> bool {
    finite_c(pose.as_ptr()) != 0
}

/// Decode the engine's four float rows into a parent transform.
pub fn pose(raw: &RawPose) -> Pose {
    let mut out = Pose::default();
    pose_from(raw.as_ptr(), &mut out);
    out
}

/// Overwrite the xyz lanes of a full engine pose.
pub fn write_pose(pose: &Pose, raw: &mut RawPose) {
    pose_to(pose, raw.as_mut_ptr());
}

/// Invert a transform if the display accepts its basis.
pub fn inverse(pose: &Pose) -> Option<Pose> {
    let mut out = Pose::default();
    (inverse_c(pose, &mut out) != 0).then_some(out)
}

/// The display's transform product, in its original argument order.
pub fn compose(a: &Pose, b: &Pose) -> Pose {
    let mut out = Pose::default();
    compose_c(a, b, &mut out);
    out
}

/// The predictor's matrix product.
pub fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.0; 9];
    multiply_c(a.as_ptr(), b.as_ptr(), out.as_mut_ptr());
    out
}

/// Length of a centre error vector.
pub fn norm(v: &Vector) -> f64 {
    norm_c(v.as_ptr())
}

/// Preserve the exact original bytes before applying the correction.
pub fn save_pose(n: u32, i: u32, pose: &RawPose) {
    save_c(n, i, pose.as_ptr());
}

/// Store the replacement bytes for both the ownership mark and the draw.
pub fn save_written(n: u32, i: u32, pose: &RawPose) {
    written_c(n, i, pose.as_ptr());
}

/// Record the bank identity and original snapshot in the shared camera record.
pub fn mark(n: u32, camera: Address, table: &Table, bank: u32, bytes: &Bank) {
    mark_c(n, camera, table.entries, table.anchor, bank, bytes.as_ptr());
}

/// The exact pose that was in the engine bank at entry.
pub fn saved(n: u32, i: u32) -> [u8; size_of::<RawPose>()] {
    saved_bytes(n, i).load_plain()
}

/// The replacement pose prepared for this draw.
pub fn written(n: u32, i: u32) -> [u8; size_of::<RawPose>()] {
    written_bytes(n, i).load_plain()
}

/// Saved eye of a camera in a render-only frame.
pub fn eye_bytes(n: u32) -> [u8; EYE_BYTES] {
    eye_ptr(n).load_plain()
}

/// Only the three accepted lengths ever cause C to inspect the supplied text.
fn mode_of(text: *const c_char, length: usize) -> i32 {
    if text.is_null() || !matches!(length, 6 | 7 | 10) {
        return types::OFF;
    }
    control_arm::mode(refer_slice(text.cast::<u8>(), length))
}

/// Ignore invalid lengths without dereferencing the Lua pointer.
fn bars_mode_of(text: *const c_char, length: usize) -> i32 {
    if text.is_null() || !matches!(length, 4 | 5 | 7) {
        return types::OFF;
    }
    bars::mode(refer_slice(text.cast::<u8>(), length))
}

/// GetOffset has already filled all four rows. Keep the fourth lanes when overriding the answer.
fn adjust(camera: *mut u8, out: *mut f32, map: *mut u8, mode: i32) {
    let camera = Address::new(camera as usize);
    let map = Address::new(map as usize);
    let asked = refer(out.cast::<RawPose>()).expect("GetOffset result");
    if let Some(entry) = bars::adjust(camera, map, asked, mode) {
        slice_mut(out, entry.len()).copy_from_slice(&entry);
    }
}

/// Leave the output untouched when a near-vertical ship has no usable heading.
fn heading(x: *const Pose, y: *mut f64) -> c_int {
    let Some(frame) = frames_compute::heading(&refer(x).expect("x").r) else {
        return 0;
    };
    slice_mut(y, frame.len()).copy_from_slice(&frame);
    1
}

/// The test's two full rotation matrices.
fn angle(a: *const f64, b: *const f64) -> f64 {
    frames_compute::angle(refer(a.cast::<Matrix>()).expect("a"), refer(b.cast::<Matrix>()).expect("b"))
}

/// Format the next chain member in the remaining space.
pub fn format_chain(out: &mut [u8], index: u32) -> usize {
    chain_c(out.as_mut_ptr().cast(), out.len(), index) as usize
}

/// The chain is computed before the first call to the status builder.
fn status(out: *mut c_char, capacity: usize) -> c_int {
    let mut chain = [0u8; status_write::CHAIN_BYTES];
    status_write::chain(&mut chain);
    row(out, capacity, |r| status_write::status(r, CText::from_c(chain.as_ptr().cast())))
}

x4::c_api! {
    module "presentation/render/render_radar" prefix x4rradar;
    functions {
        fn rrbars_mode_of(text: *const c_char, length: usize) -> c_int = bars_mode_of(text, length);
        fn rrbars_arm(mode: c_int, started: c_int) -> c_int = flag(bars::arm(mode, started != 0));
        fn rrbars_check() -> c_int = flag(bars::check());
        fn rrbars_restore() = bars::restore();
        fn rrbars_adjust(camera: *mut u8, out: *mut f32, holomap: *mut u8, mode: c_long) =
            adjust(camera, out, holomap, mode);
        fn rradar_mode_of(text: *const c_char, length: usize) -> c_int = mode_of(text, length);
        fn rradar_arm(mode: c_int, started: c_int) -> c_int = flag(control_arm::arm(mode, started != 0));
        fn rradar_check() -> c_int = flag(control_arm::check());
        fn rradar_restore() = control_arm::restore();
        fn rradar_pins() -> c_int = flag(pins_verify::pins());
        fn rradar_vt(object: *const u8) -> u32 = pins_verify::vtable(Address::new(object as usize));
        fn rradar_heading(x: *const Pose, y: *mut f64) -> c_int = heading(x, y);
        fn rradar_angle(a: *const f64, b: *const f64) -> f64 = angle(a, b);
        fn rradar_enter() -> c_int = flag(draws_apply::enter());
        fn rradar_leave(entered: c_int) = banks_apply::leave(entered != 0);
        fn rradar_status(out: *mut c_char, capacity: usize) -> c_int = status(out, capacity);
    }
    imports {
        fn bars_armed() -> c_int = "rrbars.armed";
        fn bars_mode() -> c_long = "rrbars.mode";
        fn bars_enable() = "(void)(rrbars.armed = 1)";
        fn bars_pending(value: c_long) -> c_long = "InterlockedExchange(&rrbars.pending, value)";
        fn bars_stage(value: CText) = "(void)(rrbars.stage = value)";
        fn bars_installed() -> c_int = "rrbars.installed";
        fn bars_intact() -> c_int = "rrbars.intact";
        fn bars_install(mode: c_long) -> c_int = "rrbars_install(mode)";
        fn bars_changed() -> c_int = "rrbars_site_changed()";
        fn bars_lost() = "(void)(rrbars.intact = 0)";
        fn bars_off() = "(void)InterlockedExchange(&rrbars.mode, RRBARS_OFF)";
        fn bars_fail(reason: CText) -> c_int = "rrbars_fail(reason)";
        fn bars_remove() -> c_int = "rrbars_remove()";
        fn bars_removed() = "(void)(rrbars.installed = 0)";
        fn bars_restored() = "(void)(rrbars.restored = 1)";
        fn bars_call() = "(void)++rrbars.calls";
        fn bars_radar() = "(void)++rrbars.radar";
        fn bars_match() = "(void)++rrbars.matched";
        fn bars_unfinite() = "(void)++rrbars.unfinite";
        fn bars_replace() = "(void)++rrbars.replaced";
        fn bars_record(rot: f64, view: f64, dt: f64, turn: f64) = "rrbars_record(rot, view, dt, turn)";
        fn base() -> Address = "image";
        fn hash(i: c_uint, at: Address) -> c_int =
            "hash_ok(at, rradar_pin_table[i].size, rradar_pin_table[i].sha)";
        fn display_pins() -> c_int = "rdisp_pins()";
        fn sample_c(at: Address, out: *mut u8, bytes: usize) -> c_int = "sample_read(at, out, bytes)";
        fn session_active() -> c_int = "stats.active";
        fn frame_open() -> c_long = "InterlockedCompareExchange(&rf_frame_open, 0, 0)";
        fn active_interlocked() -> c_long = "InterlockedCompareExchange(&rradar_active, 0, 0)";
        fn exchange_active(value: c_long) = "(void)InterlockedExchange(&rradar_active, value)";
        fn active() -> c_long = "rradar_active";
        fn failures_interlocked() -> i64 = "InterlockedCompareExchange64(&rradar_failures, 0, 0)";
        fn count_failure() = "(void)InterlockedIncrement64(&rradar_failures)";
        fn clear_failures() = "(void)(rradar_failures = 0)";
        fn failures() -> i64 = "rradar_failures";
        fn no_reason() -> c_int = "(!strcmp(rradar_why, \"-\"))";
        fn failed() -> c_int = "(!strcmp(rradar_stage, \"failed\"))";
        fn chain_c(out: *mut c_char, capacity: usize, i: c_uint) -> c_int =
            "snprintf(out, capacity, \"%s%x\", i ? \",\" : \"\", rradar_seen.chain_vt[i])";
        fn append_chain(vt: u32, id: u64) =
            "(void)(rradar_seen.chain_id[rradar_seen.chain_n] = id, rradar_seen.chain_vt[rradar_seen.chain_n++] = vt)";
        fn chain_id(i: c_uint) -> u64 = "rradar_seen.chain_id[i]";
        fn prediction_open() -> c_int = "opred_open";
        fn prediction_object(i: c_uint) -> Address = "opred_open_object[i]";
        fn prediction_slot(i: c_uint) -> Address = "(unsigned char *)opred_open_at[i]";
        fn prediction_block(i: c_uint) -> Address = "(unsigned char *)opred_blocks[i]";
        fn prediction_saved(i: c_uint) -> Address = "opred_open_saved[i]";
        fn display_open() -> c_int = "rdisp_open";
        fn display_bank() -> c_uint = "rdisp_bank";
        fn swap_count() -> c_uint = "rdisp_swap_count";
        fn swap_slot(i: c_uint) -> Address = "rdisp_swaps[i].slot";
        fn swap_mine(i: c_uint) -> Address = "rdisp_swaps[i].mine";
        fn swap_engine(i: c_uint) -> Address = "rdisp_swaps[i].engine";
        fn view_cache(object: Address, bank: c_uint) -> Address = "rdisp_vc(object, bank)";
        fn lookup(camera: Address, bank: c_uint, entries: &mut Address, count: &mut u64,
            anchor: &mut Address) -> c_int =
            "rdisp_table_of(camera, bank, entries, count, anchor)";
        fn entry_key(bytes: *const u8, i: c_uint) -> Address = "rdisp_entry_key(bytes, i)";
        fn entry_pose(bytes: *const u8, i: c_uint, out: *mut f32) = "rdisp_entry_pose(bytes, i, out)";
        fn finite_c(pose: *const f32) -> c_int = "rdisp_finite(pose)";
        fn pose_from(raw: *const f32, pose: &mut Pose) = "rdisp_xf_from(raw, pose)";
        fn pose_to(pose: &Pose, raw: *mut f32) = "rdisp_xf_to(pose, raw)";
        fn inverse_c(pose: &Pose, out: &mut Pose) -> c_int = "rdisp_inverse(pose, out)";
        fn compose_c(a: &Pose, b: &Pose, out: &mut Pose) = "rdisp_compose(a, b, out)";
        fn multiply_c(a: *const f64, b: *const f64, out: *mut f64) = "predict_mul(a, b, out)";
        fn norm_c(v: *const f64) -> f64 = "rdisp_norm3(v)";
        fn add_turn(turn: f64) = "rdisp_stat_add(&rradar_d, turn, NULL)";
        fn mean() -> f64 = "rdisp_mean(&rradar_d)";
        fn turn_count() -> u64 = "rradar_d.n";
        fn other_open() -> c_uint = "rdisp_other_open";
        fn other_camera(n: c_uint) -> Address = "rdisp_others[n].camera";
        fn other_entries(n: c_uint) -> Address = "rdisp_others[n].entries";
        fn other_count(n: c_uint) -> c_uint = "rdisp_others[n].count";
        fn other_first(n: c_uint) -> c_uint = "rdisp_others[n].first";
        fn copy_other(out: *mut u8, n: c_uint, i: c_uint) = "(void)memcpy(out, rdisp_others[n].saved[i], 64)";
        fn camera_count() -> c_uint = "rradar_camera_count";
        fn clear_cameras() = "(void)(rradar_camera_count = 0)";
        fn bump_camera_count() = "(void)++rradar_camera_count";
        fn read_eye(n: c_uint, at: Address) -> c_int =
            "sample_read(at, rradar_cameras[n].eye_bytes, RDISP_EYE_BYTES)";
        fn eye_ptr(n: c_uint) -> Address = "rradar_cameras[n].eye_bytes";
        fn eye_saved(n: c_uint) -> c_int = "rradar_cameras[n].eye";
        fn set_eye(n: c_uint, value: c_int) = "(void)(rradar_cameras[n].eye = value)";
        fn save_c(n: c_uint, i: c_uint, pose: *const f32) =
            "(void)memcpy(rradar_cameras[n].saved[i], pose, 64)";
        fn written_c(n: c_uint, i: c_uint, pose: *const f32) =
            "(void)memcpy(rradar_cameras[n].written[i], pose, 64)";
        fn saved_bytes(n: c_uint, i: c_uint) -> Address = "rradar_cameras[n].saved[i]";
        fn written_bytes(n: c_uint, i: c_uint) -> Address = "rradar_cameras[n].written[i]";
        fn mark_c(n: c_uint, cam: Address, entries: Address, anchor: Address, bank: c_uint,
            bytes: *const u8) =
            "rdisp_mark_set(&rradar_cameras[n].mark,cam,entries,anchor,bank,rradar_cameras[n].count,bytes)";
        fn mark_pose(n: c_uint, i: c_uint) =
            "rdisp_mark_pose(&rradar_cameras[n].mark, i, rradar_cameras[n].written[i])";
        fn kept(n: c_uint) -> c_int = "rdisp_mark_kept(&rradar_cameras[n].mark)";
        fn held_camera(n: c_uint) -> Address = "rradar_cameras[n].camera";
        fn set_held_camera(n: c_uint, value: Address) = "(void)(rradar_cameras[n].camera = value)";
        fn entries(n: c_uint) -> Address = "rradar_cameras[n].entries";
        fn set_entries(n: c_uint, value: Address) = "(void)(rradar_cameras[n].entries = value)";
        fn held_count(n: c_uint) -> c_uint = "rradar_cameras[n].count";
        fn set_held_count(n: c_uint, value: c_uint) = "(void)(rradar_cameras[n].count = value)";
        fn mode() -> c_int = "rradar_mode";
        fn set_mode(value: c_int) = "(void)(rradar_mode = value)";
        fn armed() -> c_int = "rradar_armed";
        fn set_armed(value: c_int) = "(void)(rradar_armed = value)";
        fn pending() -> c_int = "rradar_pending";
        fn set_pending(value: c_int) = "(void)(rradar_pending = value)";
        fn pins_checked() -> c_int = "rradar_pins_checked";
        fn set_pins_checked(value: c_int) = "(void)(rradar_pins_checked = value)";
        fn lag_on() -> c_int = "rradar_lag_on";
        fn set_lag_on(value: c_int) = "(void)(rradar_lag_on = value)";
        fn restored() -> c_int = "rradar_restored";
        fn set_restored(value: c_int) = "(void)(rradar_restored = value)";
        fn open() -> c_int = "rradar_open";
        fn set_open(value: c_int) = "(void)(rradar_open = value)";
        fn open_thread() -> u32 = "rradar_open_thread";
        fn set_open_thread(value: u32) = "(void)(rradar_open_thread = value)";
        fn stage() -> CText = "rradar_stage";
        fn set_stage(value: CText) = "(void)(rradar_stage = value)";
        fn why() -> CText = "rradar_why";
        fn set_why(value: CText) = "(void)(rradar_why = value)";
        fn whole() -> c_int = "rradar_whole";
        fn set_whole(value: c_int) = "(void)(rradar_whole = value)";
        fn index() -> c_uint = "rradar_seen.index";
        fn set_index(value: c_uint) = "(void)(rradar_seen.index = value)";
        fn count() -> c_uint = "rradar_seen.count";
        fn set_count(value: c_uint) = "(void)(rradar_seen.count = value)";
        fn zone_at() -> c_uint = "rradar_seen.zone_at";
        fn set_zone_at(value: c_uint) = "(void)(rradar_seen.zone_at = value)";
        fn chain_n() -> c_uint = "rradar_seen.chain_n";
        fn set_chain_n(value: c_uint) = "(void)(rradar_seen.chain_n = value)";
        fn model() -> c_int = "rradar_seen.model";
        fn set_model(value: c_int) = "(void)(rradar_seen.model = value)";
        fn camera() -> Address = "rradar_seen.camera";
        fn set_camera(value: Address) = "(void)(rradar_seen.camera = value)";
        fn anchor() -> Address = "rradar_seen.anchor";
        fn set_anchor(value: Address) = "(void)(rradar_seen.anchor = value)";
        fn holomap() -> Address = "rradar_seen.holomap";
        fn set_holomap(value: Address) = "(void)(rradar_seen.holomap = value)";
        fn zone() -> Address = "rradar_seen.zone";
        fn set_zone(value: Address) = "(void)(rradar_seen.zone = value)";
        fn ship() -> Address = "rradar_seen.ship";
        fn set_ship(value: Address) = "(void)(rradar_seen.ship = value)";
        fn anchor_vt() -> u32 = "rradar_seen.anchor_vt";
        fn set_anchor_vt(value: u32) = "(void)(rradar_seen.anchor_vt = value)";
        fn focus() -> u64 = "rradar_seen.focus";
        fn set_focus(value: u64) = "(void)(rradar_seen.focus = value)";
        fn lag_max() -> f64 = "rradar_lag_max";
        fn set_lag_max(value: f64) = "(void)(rradar_lag_max = value)";
        fn other_max() -> f64 = "rradar_other_max";
        fn set_other_max(value: f64) = "(void)(rradar_other_max = value)";
        fn big_max() -> f64 = "rradar_big_max";
        fn set_big_max(value: f64) = "(void)(rradar_big_max = value)";
        fn residual_last() -> f64 = "rradar_residual_last";
        fn set_residual_last(value: f64) = "(void)(rradar_residual_last = value)";
        fn residual_max() -> f64 = "rradar_residual_max";
        fn set_residual_max(value: f64) = "(void)(rradar_residual_max = value)";
        fn centre_err_max() -> f64 = "rradar_centre_err_max";
        fn set_centre_err_max(value: f64) = "(void)(rradar_centre_err_max = value)";
        fn d_last() -> f64 = "rradar_d_last";
        fn set_d_last(value: f64) = "(void)(rradar_d_last = value)";
        fn d_max() -> f64 = "rradar_d_max";
        fn set_d_max(value: f64) = "(void)(rradar_d_max = value)";
        fn calls() -> u64 = "rradar_calls";
        fn bump_calls() = "(void)++rradar_calls";
        fn idle() -> u64 = "rradar_idle";
        fn bump_idle() = "(void)++rradar_idle";
        fn found() -> u64 = "rradar_found";
        fn bump_found() = "(void)++rradar_found";
        fn no_focus() -> u64 = "rradar_no_focus";
        fn bump_no_focus() = "(void)++rradar_no_focus";
        fn table() -> u64 = "rradar_table";
        fn bump_table() = "(void)++rradar_table";
        fn frame_miss() -> u64 = "rradar_frame_miss";
        fn bump_frame_miss() = "(void)++rradar_frame_miss";
        fn level() -> u64 = "rradar_level";
        fn bump_level() = "(void)++rradar_level";
        fn identity() -> u64 = "rradar_identity";
        fn bump_identity() = "(void)++rradar_identity";
        fn yaw() -> u64 = "rradar_yaw";
        fn bump_yaw() = "(void)++rradar_yaw";
        fn full_model() -> u64 = "rradar_full_model";
        fn bump_full_model() = "(void)++rradar_full_model";
        fn miss() -> u64 = "rradar_miss";
        fn bump_miss() = "(void)++rradar_miss";
        fn rehung() -> u64 = "rradar_rehung";
        fn bump_rehung() = "(void)++rradar_rehung";
        fn written_count() -> u64 = "rradar_written";
        fn bump_written() = "(void)++rradar_written";
        fn restores() -> u64 = "rradar_restores";
        fn bump_restores() = "(void)++rradar_restores";
        fn eye() -> u64 = "rradar_eye";
        fn bump_eye() = "(void)++rradar_eye";
        fn foreign() -> u64 = "rradar_foreign";
        fn bump_foreign() = "(void)++rradar_foreign";
        fn cached() -> u64 = "rradar_cached";
        fn bump_cached() = "(void)++rradar_cached";
        fn full() -> u64 = "rradar_full";
        fn bump_full() = "(void)++rradar_full";
        fn nested() -> u64 = "rradar_nested";
        fn bump_nested() = "(void)++rradar_nested";
        fn lag() -> u64 = "rradar_lag";
        fn bump_lag() = "(void)++rradar_lag";
        fn refill() -> u64 = "rradar_refill";
        fn bump_refill() = "(void)++rradar_refill";
        fn other() -> u64 = "rradar_other";
        fn bump_other() = "(void)++rradar_other";
        fn big() -> u64 = "rradar_big";
        fn bump_big() = "(void)++rradar_big";
        fn hung() -> u64 = "rradar_hung";
        fn bump_hung() = "(void)++rradar_hung";
        fn hung_whole() -> u64 = "rradar_hung_whole";
        fn add_hung_whole(whole: c_uint) = "(void)(rradar_hung_whole += whole)";
        fn map_turned() -> u64 = "rradar_map_turned";
        fn bump_map_turned() = "(void)++rradar_map_turned";
    }
    constants {
        RRADAR_OFF = types::OFF;
        RRADAR_ROTATE = types::ROTATE;
        RRADAR_OBSERVE = types::OBSERVE;
        RRADAR_ROTATE_SIM = types::ROTATE_SIM;
        RRADAR_MODEL_NONE = types::NONE;
        RRADAR_MODEL_YAW = types::YAW;
        RRADAR_MODEL_FULL = types::FULL;
        RRADAR_MODEL_HUNG = types::HUNG;
        RRADAR_MODEL_TOL = types::TOLERANCE;
        RRADAR_TURN_MAX = types::TURN_MAX;
        RRADAR_CAMERAS = types::CAMERAS;
        RRADAR_CHAIN_SHOWN = types::CHAIN_SHOWN;
        PILOT_SLOTS = types::PILOT_SLOTS;
        RRADAR_IMAGE_SIZE = x4_needs::IMAGE_END;
        RRADAR_CONTROLLER = x4_needs::CONTROLLER;
        RRADAR_CONTROLLER_VT = x4_needs::CONTROLLER_VT;
        RRADAR_HOLOMAP = x4_needs::MAP;
        RRADAR_HOLOMAP_VT = x4_needs::MAP_VT;
        RRADAR_BEHAVIOR = x4_needs::BEHAVIOR;
        RRADAR_BEHAVIOR_VT = x4_needs::BEHAVIOR_VT;
        RRADAR_OFFSET = x4_needs::OFFSET;
        RRADAR_FOCUS = x4_needs::FOCUS;
        RRADAR_CENTRE = x4_needs::CENTRE;
        RDISP_VIEW_INDEX = x4_needs::BANK;
        RDISP_UNIVERSE = x4_needs::UNIVERSE;
        RDISP_CAMERA = x4_needs::PLAYER;
        RDISP_CAMERA_LIST_COUNT = x4_needs::COUNT;
        RDISP_CAMERA_LIST = x4_needs::CAMERAS;
        RDISP_CAMERA_LIST_MAX = x4_needs::MAX_CAMERAS;
        RDISP_ID = x4_needs::ID;
        RDISP_VC = x4_needs::CACHE;
        RDISP_VC_STRIDE = x4_needs::STRIDE;
        RDISP_VC_BLOCK = x4_needs::BLOCK;
        RDISP_CAMERA_BLOCKS = x4_needs::BLOCKS;
        RDISP_EYE = x4_needs::EYE;
        RDISP_EYE_BYTES = EYE_BYTES;
        RDISP_CHAIN_MAX = types::CHAIN_MAX;
        RDISP_ENTRY = x4_needs::ENTRY;
        RDISP_ENTRY_POSE = x4_needs::POSE;
    }
    layouts {
        type rdisp_xf = Pose { r: r, t: t };
    }
}
