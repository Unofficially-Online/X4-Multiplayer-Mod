//! The two draw hooks, shared storage and display operations observed by native fixtures.
use x4::c::{c_char, c_int, c_uint, flag, refer};
use crate::win_ffi::c_long;
use x4::{Address, CText};

use super::category::{self, Category};
use super::types::{self, Camera, Object, Pose};
use super::{frame as draw, lua_export, output, sample, x4_needs};

/// The fixture inspects the live camera after each step.
pub fn camera() -> &'static Camera {
    refer(camera_ptr()).expect("rsm_cam")
}

/// A slot in one of the two fixed-size samples, including an incomplete last read.
pub fn object(which: u32, index: u32) -> &'static Object {
    refer(object_ptr(which, index)).expect("rsm_objs")
}

/// Return the sampler's category for a validated zero-based index.
pub fn category_at(index: u32) -> &'static Category {
    refer(category_ptr(index)).expect("rsm_cats")
}

/// Report every status attempt, including refused requests, to the row checker.
pub fn done(out: &mut [u8], answer: i32) -> i32 {
    status_done(c"render_smooth_status".as_ptr(), out.as_mut_ptr().cast(), out.len(), answer)
}

x4::c_api! {
    module "presentation/render/render_smooth" prefix x4rsm;
    functions {
        fn rsm_note(cat: *mut Category, share: f64, along: f64, a: f64, still: c_int, m: f64, mrad: f64) =
            refer(cat).expect("rsm_cat").note(share, along, a, still != 0, m, mrad);
        fn rsm_arm(on: c_int) -> c_int = flag(category::arm(on));
        fn rsm_status(out: *mut c_char, capacity: usize, part: c_uint) -> c_int =
            output::status(out, capacity, part);
        fn rsm_sample() = sample::take();
        fn rsm_frame() = draw::measure();
    }
    lua {
        lua_render_smooth = lua_export::arm;
        lua_render_smooth_status = lua_export::status;
    }
    imports {
        fn category_ptr(i: c_uint) -> *const Category = "&rsm_cats[i]";
        fn name(i: c_uint) -> CText = "rsm_names[i]";
        fn frame(i: c_uint) -> u64 = "rsm_frames[i]";
        fn tracked(i: c_uint) -> c_uint = "rsm_tracked[i]";
        fn objects() -> c_uint = "rsm_count[rsm_gen]";
        fn camera_ptr() -> *const Camera = "&rsm_cam";
        fn object_ptr(g: c_uint, i: c_uint) -> *const Object = "&rsm_objs[g][i]";
        fn hash(g: c_uint, h: c_uint) -> u32 = "rsm_hash[g][h]";
        fn put_hash(g: c_uint, h: c_uint, value: u32) = "(void)(rsm_hash[g][h] = value)";
        fn clear_hash(g: c_uint) = "memset(rsm_hash[g], 0, sizeof(rsm_hash[g]))";
        fn clear_tracked() = "memset(rsm_tracked, 0, sizeof(rsm_tracked))";
        fn track(i: c_uint) = "(void)++rsm_tracked[i]";
        fn set_count(g: c_uint, n: c_uint) = "(void)(rsm_count[g] = n)";
        fn count_frame(i: c_uint) = "(void)++rsm_frames[i]";
        fn active() -> c_int = "stats.active";
        fn issued() -> u64 = "stats.issued";
        fn frame_open() -> c_long = "InterlockedCompareExchange(&rf_frame_open, 0, 0)";
        fn mid_open() -> c_long = "InterlockedCompareExchange(&rmid_open, 0, 0)";
        fn frequency() -> i64 = "rf_freq()";
        fn us(ticks: i64) -> u64 = "rf_us(ticks)";
        fn fps() -> c_uint = "rf_fps";
        fn display_time() -> f64 = "rdisp_s_time";
        fn sample_c(at: Address, out: *mut u8, bytes: usize) -> c_int = "sample_read(at, out, bytes)";
        fn cache(object: Address, bank: c_uint) -> Address = "rdisp_vc(object, bank)";
        fn table_c(bank: c_uint, camera: &mut Address, table: &mut Address, entries: &mut Address,
            count: &mut u64, anchor: &mut Address) -> c_int =
            "rdisp_table(bank, camera, table, entries, count, anchor)";
        fn bytes() -> *mut u8 = "rsm_bytes";
        fn entry_key(i: c_uint) -> Address = "rdisp_entry_key(rsm_bytes, i)";
        fn entry_pose(i: c_uint, out: *mut f32) = "rdisp_entry_pose(rsm_bytes, i, out)";
        fn is_zone(key: Address) -> c_int = "rdisp_is_zone(key)";
        fn identity(out: &mut Pose) = "rdisp_identity(out)";
        fn finite(raw: *const f32) -> c_int = "rdisp_finite(raw)";
        fn pose_from(raw: *const f32, pose: &mut Pose) = "rdisp_xf_from(raw, pose)";
        fn motion(a: &Pose, b: &Pose, dp: *mut f64, w: *mut f64) = "rdisp_motion_of(a, b, dp, w)";
        fn norm(v: *const f64) -> f64 = "rdisp_norm3(v)";
        fn angle(a: *const f64, b: *const f64) -> f64 = "predict_angle(a, b)";
        fn note_count() -> c_uint = "rshot_note_count";
        fn note_at(i: c_uint) -> Address = "rshot_notes[i]";
        fn live(id: u64) -> Address = "rshot_live(id)";
        fn vtable(object: Address) -> u32 = "rradar_vt(object)";
        fn clear_categories() = "memset(rsm_cats, 0, sizeof(rsm_cats))";
        fn accept_ui() -> c_int = "accept_ui()";
        fn status_done(key: *const c_char, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(key, out, capacity, answer)";
    }
    c_vars {
        generation: c_uint = "rsm_gen";
        bank: c_uint = "rsm_bank";
        tick: u64 = "rsm_tick";
        seq: u64 = "rsm_seq";
        have_last: c_int = "rsm_have_last";
        last_d: f64 = "rsm_last_d";
        last_qpc: i64 = "rsm_last_qpc";
        armed: c_int = "rsm_armed";
        valid: c_int = "rsm_valid";
        measured: u64 = "rsm_measured";
        clock_stalls: u64 = "rsm_clock_stalls";
        advance: f64 = "rsm_adv_sum";
        samples: u64 = "rsm_samples";
        sample_fail: u64 = "rsm_sample_fail";
        no_zone: u64 = "rsm_no_zone";
        objects_max: c_uint = "rsm_objs_max";
        capped: u64 = "rsm_capped";
        reparented: u64 = "rsm_reparented";
        bank_changed: u64 = "rsm_bank_changed";
        zones_seen: u64 = "rsm_zones_seen";
        zones_far: u64 = "rsm_zones_far";
        sample_us: u64 = "rsm_sample_us";
        sample_us_sum: u64 = "rsm_sample_us_sum";
        sample_us_max: u64 = "rsm_sample_us_max";
        frame_us: u64 = "rsm_frame_us";
        frame_us_sum: u64 = "rsm_frame_us_sum";
        frame_calls: u64 = "rsm_frame_calls";
        frame_us_max: u64 = "rsm_frame_us_max";
        shots_out: u64 = "rsm_shots_out";
    }
    constants {
        RSM_ITEMS = types::ITEMS;
        RSM_HASH_BITS = types::HASH_BITS;
        RSM_HASH = types::HASH;
        RSM_ZONES = types::ZONES;
        RSM_NEAR_PER = types::NEAR_PER;
        RSM_TRACK = types::TRACK;
        RSM_FAR_M = types::FAR_M;
        RSM_FAR_ZONE_M = types::FAR_ZONE_M;
        RSM_GAP_MS = types::GAP_MS;
        RSM_MOVE_M = types::MOVE_M;
        RSM_MOVE_RAD = types::MOVE_RAD;
        RSM_CAMT = types::CAMT;
        RSM_CAMR = types::CAMR;
        RSM_ZONE = types::ZONE;
        RSM_FAR = types::FAR;
        RSM_NEAR = types::NEAR;
        RSM_SHOT = types::SHOT;
        RDISP_SNAP_POSITION = types::SNAP_POSITION;
        RDISP_SNAP_ANGLE = types::SNAP_ANGLE;
        RDISP_VIEW_INDEX = x4_needs::VIEW_INDEX;
        RDISP_VC_BLOCK = x4_needs::BLOCK;
        RDISP_VC_CHILDREN = x4_needs::CHILDREN;
        RDISP_ENTRY = x4_needs::ENTRY;
        RDISP_ENTRY_POSE = x4_needs::ENTRY_POSE;
        RDISP_ID = x4_needs::ID;
        RSHOT_VTABLE = x4_needs::SHOT_VTABLE;
        RSM_CATS = category::COUNT;
        RSM_BINS = category::LAST;
    }
    layouts {
        type rdisp_xf = Pose { r: r, t: t };
        type rsm_camera = Camera { valid: valid, moving: moving, turning: turning, drawn_valid: drawn_valid,
            camera: camera, zone: zone, zi: zi, sim: sim, dp: dp, step_m: step_m, step_rad: step_rad,
            sector: sector, drawn: drawn, drawn_seq: drawn_seq };
        type rsm_obj = Object { object: object, parent: parent, id: id, drawn_seq: drawn_seq, sim: sim,
            drawn: drawn, dp: dp, step_m: step_m, step_rad: step_rad, dist: dist, cat: cat,
            moving: moving, turning: turning, tracked: tracked, drawn_valid: drawn_valid };
        type rsm_cat = Category { frames: frames, still_frames: still_frames, n: n, still: still,
            back: back, hist: hist, err2: err2, share_max: share_max, m_max: m_max, mrad_max: mrad_max };
    }
}
