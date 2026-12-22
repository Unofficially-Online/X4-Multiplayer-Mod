//! The original C state, shared display calculations and the C and Lua callers of render_foot.
use x4::c::*;
use crate::win_ffi::c_long;
use x4::mem::Plain;
use x4::{Address, CText, Row, image, os};

use super::pivot;
use super::types::{self, Bank, Item, Person, Pose, ROWS, RawPose, Trace, Vector};
use super::{banks_apply, control_arm, frames_apply, pins_verify, players_read, rows_capture};
use super::{rows_write, samples_read, status_write, x4_needs};

/// Preserve the gate's guarded reader and any sample overlay.
fn sample<T: Plain + Default>(at: Address) -> Option<T> {
    let mut value = T::default();
    let out = core::ptr::from_mut(&mut value).cast::<u8>();
    (sample_c(at, out, size_of::<T>()) != 0).then_some(value)
}

/// Distinguish a successful read of NULL from a failed sample.
pub fn pointer(at: Address) -> Option<Address> {
    sample(at)
}

/// Sample a runtime ID.
pub fn word(at: Address) -> Option<u64> {
    sample(at)
}

/// Read a required pointer.
pub fn non_null(at: Address) -> Option<Address> {
    pointer(at).filter(|p| !p.is_null())
}

/// Sample one signed body map key.
pub fn key(at: Address) -> Option<i32> {
    sample(at)
}

/// Sample one control list count.
pub fn count(at: Address) -> Option<u32> {
    sample(at)
}

/// Sample one ground flag.
pub fn byte(at: Address) -> Option<u8> {
    sample(at)
}

/// Sample one speed or elapsed time.
pub fn real(at: Address) -> Option<f32> {
    sample(at)
}

/// Read all sixteen floats including the fourth lanes.
pub fn sample_pose(at: Address) -> Option<RawPose> {
    sample(at)
}

/// Read the live bank independently at the step and after the original draw.
pub fn read_bank() -> Option<u32> {
    let mut index = 2u32;
    let at = image::address(x4_needs::VIEW_INDEX);
    let ok = sample_c(at, core::ptr::from_mut(&mut index).cast(), size_of::<u32>());
    (ok != 0 && index <= 1).then_some(index)
}

/// Require the standing figure's vtable before following any of its fields.
pub fn npc(object: Address) -> bool {
    pointer(object).is_some_and(|vt| vt == image::address(x4_needs::NPC_VTABLE))
}

/// The step sample observed by C callers for this slot.
pub fn item(slot: u32) -> &'static Item {
    refer(item_ptr(slot)).expect("rfoot_items")
}

/// Read directly into the C item so later failures leave the original partial sample.
pub fn read_parent(at: Address, item: &Item) -> bool {
    sample_c(at, item.parent.as_ptr().cast(), size_of::<Address>()) != 0
}

/// Sample directly into the pending item so a later rejection leaves the original partial update.
pub fn read_block(at: Address, item: &Item) -> bool {
    sample_c(at, item.block.as_ptr().cast(), size_of::<Address>()) != 0
}

/// The same guarded copy is visible in the table even if the pose is later rejected.
pub fn read_pose(item: &Item) -> bool {
    sample_c(item.block.get(), item.pose.as_ptr().cast(), size_of::<RawPose>()) != 0
}

/// Use the display module's exact finite test.
pub fn finite(raw: &RawPose) -> bool {
    finite_c(raw.as_ptr()) != 0
}

/// Convert the engine matrix to the display's parent frame.
pub fn pose(raw: &RawPose) -> Pose {
    let mut out = Pose::default();
    pose_from(raw.as_ptr(), &mut out);
    out
}

/// Convert back to the engine's float representation in the display module.
pub fn write_pose(pose: &Pose, out: &mut RawPose) {
    pose_to(pose, out.as_mut_ptr());
}

/// Fill the pending sample's step vectors through the same display calculation.
pub fn measure_motion(a: &Pose, b: &Pose, item: &Item) {
    motion_c(a, b, item.dp.as_ptr().cast(), item.w.as_ptr().cast());
}

/// Advance along the sampled motion, including the display's local turn.
pub fn advance(start: &Pose, item: &Item, s: f64) -> Pose {
    let mut out = Pose::default();
    advance_c(start, item.dp.get().as_ptr(), item.w.get().as_ptr(), s, &mut out);
    out
}

/// Use the display's length calculation.
pub fn norm(v: &Vector) -> f64 {
    norm_c(v.as_ptr())
}

/// Start the cached-parent walk with the display's identity.
pub fn identity() -> Pose {
    let mut out = Pose::default();
    identity_c(&mut out);
    out
}

/// Compose a pose with its parent.
pub fn compose(a: &Pose, b: &Pose) -> Pose {
    let mut out = Pose::default();
    compose_c(a, b, &mut out);
    out
}

/// Invert the destination room when its axes permit it.
pub fn inverse(pose: &Pose) -> Option<Pose> {
    let mut out = Pose::default();
    (inverse_c(pose, &mut out) != 0).then_some(out)
}

/// Copy the active portion of the view table in one guarded read.
pub fn read_table(bank: u32, bytes: &mut Bank) -> Option<u32> {
    let mut camera = Address::NULL;
    let mut table = Address::NULL;
    let mut entries = Address::NULL;
    let mut count = 0;
    let mut anchor = Address::NULL;
    if table_c(bank, &mut camera, &mut table, &mut entries, &mut count, &mut anchor) == 0 {
        return None;
    }
    let size = count as usize * x4_needs::ENTRY;
    (sample_c(entries, bytes.as_mut_ptr(), size) != 0).then_some(count as u32)
}

/// Extract the four camera pose rows without the key.
pub fn entry_pose(bytes: &Bank, i: u32) -> RawPose {
    let mut out = [0.0; 16];
    entry_c(bytes.as_ptr(), i, out.as_mut_ptr());
    out
}

/// The C ring retains the original zeroed virtual pages for the life of the gate.
pub fn allocate_ring() {
    let memory = os::alloc(ROWS as usize * size_of::<Trace>()).unwrap_or(Address::NULL);
    set_ring(memory);
    keep_ring();
}

/// Index the shared ring only after checking it is present.
pub fn trace(seq: u64) -> &'static Trace {
    refer(row_ptr(seq % ROWS)).expect("rfoot_ring")
}

/// Clear the reserved row before writing the sequence.
pub fn new_row(seq: u64) -> &'static Trace {
    let slot = row_ptr(seq % ROWS);
    clear_row(slot);
    refer(slot).expect("rfoot_ring")
}

/// Only a recognised length reads any bytes from the caller.
fn mode_of(text: *const c_char, length: usize) -> c_int {
    if text.is_null() || !matches!(length, 4..=7) {
        return types::OFF;
    }
    control_arm::parse(refer_slice(text.cast::<u8>(), length))
}

/// Read the slot counters before beginning the C buffer.
fn status(out: *mut c_char, capacity: usize) -> c_int {
    let (named, live) = status_write::counts();
    row(out, capacity, |r| status_write::status(r, named, live))
}

/// Advance the caller's cursor even when the selected trace does not fit.
fn row_text(seq: u64, out: *mut c_char, capacity: usize, next: *mut u64) -> c_int {
    let Some((frame, cursor)) = rows_write::find(seq) else {
        return 0;
    };
    let mut row = Row::begin_c(out, capacity);
    rows_write::write(&mut row, frame);
    slice_mut(next, 1)[0] = cursor;
    row.end()
}

x4::c_api! {
    module "presentation/render/render_foot" prefix x4rfoot;
    functions {
        fn rfoot_mode_of(text: *const c_char, length: usize) -> c_int = mode_of(text, length);
        fn rfoot_mode_name(mode: c_int) -> CText = control_arm::name(mode);
        fn rfoot_mode_now() -> c_int = control_arm::now();
        fn rfoot_claims(id: u64) -> c_int = flag(control_arm::claims(id));
        fn rfoot_arm(mode: c_int, started: c_int) -> c_int = flag(control_arm::arm(mode, started != 0));
        fn rfoot_pivot_arm(on: c_int, started: c_int) -> c_int = flag(pivot::arm(on != 0, started != 0));
        fn rfoot_pivot_time(scene: f64, shift: f64, held: *mut c_int) -> f64 = {
            let (time, clamped) = pivot::time(scene, shift);
            put(held, flag(clamped));
            time
        };
        fn rfoot_face(pose: *mut Pose, heading: f64) -> f64 = {
            let mut d = get(pose);
            let turn = pivot::face(&mut d, heading);
            put(pose, d);
            turn
        };
        fn rfoot_follow_place(item: *const Item, at: f64, on: c_int, pose: *mut Pose, turn: *mut f64) -> f64 = {
            let mut d = get(pose);
            let (t, angle) = pivot::place(refer(item).expect("rfoot_item"), at, on != 0, &mut d);
            put(turn, angle);
            put(pose, d);
            t
        };
        fn rfoot_rows_arm(started: c_int) -> c_int = control_arm::rows(started != 0);
        fn rfoot_figure(slot: c_uint, id: u64) -> c_int = flag(control_arm::figure(slot, id));
        fn rfoot_check() -> c_int = flag(control_arm::check());
        fn rfoot_pins() -> c_int = flag(pins_verify::pins());
        fn rfoot_restore() = control_arm::restore();
        fn rfoot_own_landing() -> c_int = flag(players_read::landing());
        fn rfoot_own_air() -> c_int = players_read::air();
        fn rfoot_sample() = samples_read::sample();
        fn rfoot_enter() -> c_int = flag(frames_apply::enter());
        fn rfoot_frame() = rows_capture::frame();
        fn rfoot_leave(entered: c_int) = banks_apply::leave(entered != 0);
        fn rfoot_status(out: *mut c_char, capacity: usize) -> c_int = status(out, capacity);
        fn rfoot_row_text(seq: u64, out: *mut c_char, capacity: usize, next: *mut u64) -> c_int =
            row_text(seq, out, capacity, next);
    }
    imports {
        fn base() -> Address = "image";
        fn hash(i: c_uint, at: Address) -> c_int =
            "hash_ok(at, rfoot_pin_table[i].size, rfoot_pin_table[i].sha)";
        fn display_pins() -> c_int = "rdisp_pins()";
        fn sample_c(at: Address, out: *mut u8, bytes: usize) -> c_int = "sample_read(at, out, bytes)";
        fn session_active() -> c_int = "stats.active";
        fn issued() -> u64 = "stats.issued";
        fn active_interlocked() -> c_long = "InterlockedCompareExchange(&rfoot_active, 0, 0)";
        fn exchange_active(value: c_long) = "(void)InterlockedExchange(&rfoot_active, value)";
        fn active() -> c_long = "rfoot_active";
        fn failures_interlocked() -> i64 = "InterlockedCompareExchange64(&rfoot_failures, 0, 0)";
        fn count_failure() = "(void)InterlockedIncrement64(&rfoot_failures)";
        fn clear_failures() = "(void)(rfoot_failures = 0)";
        fn failures() -> i64 = "rfoot_failures";
        fn no_reason() -> c_int = "(!strcmp(rfoot_why, \"-\"))";
        fn failed() -> c_int = "(!strcmp(rfoot_stage, \"failed\"))";
        fn mode() -> c_int = "rfoot_mode";
        fn set_mode(value: c_int) = "(void)(rfoot_mode = value)";
        fn armed() -> c_int = "rfoot_armed";
        fn set_armed(value: c_int) = "(void)(rfoot_armed = value)";
        fn pending() -> c_int = "rfoot_pending";
        fn set_pending(value: c_int) = "(void)(rfoot_pending = value)";
        fn pins_checked() -> c_int = "rfoot_pins_checked";
        fn set_pins_checked(value: c_int) = "(void)(rfoot_pins_checked = value)";
        fn restored() -> c_int = "rfoot_restored";
        fn set_restored(value: c_int) = "(void)(rfoot_restored = value)";
        fn open() -> c_int = "rfoot_open";
        fn set_open(value: c_int) = "(void)(rfoot_open = value)";
        fn open_thread() -> u32 = "rfoot_open_thread";
        fn set_open_thread(value: u32) = "(void)(rfoot_open_thread = value)";
        fn stage() -> CText = "rfoot_stage";
        fn set_stage(value: CText) = "(void)(rfoot_stage = value)";
        fn why() -> CText = "rfoot_why";
        fn set_why(value: CText) = "(void)(rfoot_why = value)";
        fn window() -> c_int = "rfoot_window";
        fn set_window(value: c_int) = "(void)(rfoot_window = value)";
        fn offset() -> f64 = "rfoot_s";
        fn set_offset(value: f64) = "(void)(rfoot_s = value)";
        fn disp_max() -> f64 = "rfoot_disp_max";
        fn set_disp_max(value: f64) = "(void)(rfoot_disp_max = value)";
        fn start() -> i64 = "rfoot_t0";
        fn set_start(value: i64) = "(void)(rfoot_t0 = value)";
        fn own_ground() -> c_int = "rfoot_own_ground";
        fn set_own_ground(value: c_int) = "(void)(rfoot_own_ground = value)";
        fn ground_tick() -> u64 = "rfoot_own_ground_tick";
        fn set_ground_tick(value: u64) = "(void)(rfoot_own_ground_tick = value)";
        fn rows_on() -> c_int = "rfoot_rows_on";
        fn set_rows_on(value: c_int) = "(void)(rfoot_rows_on = value)";
        fn ride_player(slot: c_uint) -> Address = "rfoot_ride_player(slot)";
        fn ride_time(now: &mut f64) -> c_int = "rfoot_ride_time(now)";
        fn ride_sample(player: Address, now: f64, frame: Address, out: *mut f32) -> c_int =
            "rfoot_ride_sample(player, now, frame, out)";
        fn ride_local(real: &Pose, inverse: &Pose, out: &mut Pose) = "rfoot_ride_local(real, inverse, out)";
        fn part_fixed() -> u64 = "rfoot_part_fixed";
        fn bump_part_fixed() = "(void)++rfoot_part_fixed";
        fn part_tries() -> u64 = "rfoot_part_tries";
        fn part_far() -> u64 = "rfoot_part_far";
        fn bump_part_far() = "(void)++rfoot_part_far";
        fn part_max() -> f64 = "rfoot_part_max";
        fn set_part_max(value: f64) = "(void)(rfoot_part_max = value)";
        fn pivot_on() -> c_int = "rfoot_pivot";
        fn set_pivot(value: c_int) = "(void)(rfoot_pivot = value)";
        fn pivot_time() -> f64 = "rfoot_tp";
        fn set_pivot_time(value: f64) = "(void)(rfoot_tp = value)";
        fn pivot_frames() -> u64 = "rfoot_pivot_frames";
        fn set_pivot_frames(value: u64) = "(void)(rfoot_pivot_frames = value)";
        fn pivot_held() -> u64 = "rfoot_pivot_held";
        fn set_pivot_held(value: u64) = "(void)(rfoot_pivot_held = value)";
        fn pivot_max() -> f64 = "rfoot_pivot_turn_max";
        fn set_pivot_max(value: f64) = "(void)(rfoot_pivot_turn_max = value)";
        fn display_time() -> f64 = "rdisp_s_time";
        fn eye_shift() -> f64 = "fpred_shift";
        fn carried() -> u64 = "rfoot_carried";
        fn bump_carried() = "(void)++rfoot_carried";
        fn carry_max() -> f64 = "rfoot_carry_max";
        fn set_carry_max(value: f64) = "(void)(rfoot_carry_max = value)";
        fn lift_max() -> f64 = "rfoot_lift_max";
        fn set_lift_max(value: f64) = "(void)(rfoot_lift_max = value)";
        fn floor(i: c_uint) -> f64 = "rfoot_floor[i]";
        fn set_floor(i: c_uint, value: f64) = "(void)(rfoot_floor[i] = value)";
        fn floor_room(i: c_uint) -> Address = "rfoot_floor_room[i]";
        fn set_floor_room(i: c_uint, value: Address) = "(void)(rfoot_floor_room[i] = value)";
        fn drawn(i: c_uint) -> u8 = "rfoot_drawn[i]";
        fn set_drawn(i: c_uint, value: u8) = "(void)(rfoot_drawn[i] = value)";
        fn drawn_lift(i: c_uint) -> f32 = "rfoot_drawn_lift[i]";
        fn set_drawn_lift(i: c_uint, value: f32) = "(void)(rfoot_drawn_lift[i] = value)";
        fn item_ptr(i: c_uint) -> *mut Item = "&rfoot_items[i]";
        fn clear_items() = "(void)memset(rfoot_items, 0, sizeof(rfoot_items))";
        fn clear_floor_rooms() = "(void)memset(rfoot_floor_room, 0, sizeof(rfoot_floor_room))";
        fn clear_drawn() = "(void)memset(rfoot_drawn, 0, sizeof(rfoot_drawn))";
        fn clear_lifts() = "(void)memset(rfoot_drawn_lift, 0, sizeof(rfoot_drawn_lift))";
        fn named(i: c_uint) -> c_int = "(rfoot_ids[i] != 0)";
        fn figure_id(i: c_uint) -> u64 = "(uint64_t)InterlockedCompareExchange64(&rfoot_ids[i], 0, 0)";
        fn replace_id(i: c_uint, id: u64) = "(void)InterlockedExchange64(&rfoot_ids[i], (LONG64)id)";
        fn has_ring() -> c_int = "(rfoot_ring != NULL)";
        fn set_ring(at: Address) = "(void)(rfoot_ring = (rfoot_row *)at)";
        fn keep_ring() = "SESSION_BUFFER(rfoot_ring)";
        fn row_ptr(i: u64) -> *mut Trace = "&rfoot_ring[i]";
        fn clear_row(at: *mut Trace) = "(void)memset(at, 0, sizeof(*at))";
        fn row_seq() -> i64 = "rfoot_row_seq";
        fn total() -> u64 = "(uint64_t)InterlockedCompareExchange64(&rfoot_row_seq, 0, 0)";
        fn reserve() -> u64 = "(uint64_t)InterlockedIncrement64(&rfoot_row_seq)";
        fn block(i: c_uint) -> Address = "rfoot_blocks[i]";
        fn copy_block(at: Address, out: Address) -> c_int = "sample_read(at, out, RDISP_BLOCK_BYTES)";
        fn swap_count() -> c_uint = "rfoot_swap_count";
        fn bump_swap_count() = "(void)++rfoot_swap_count";
        fn clear_swaps() = "(void)(rfoot_swap_count = 0)";
        fn swap_slot(i: c_uint) -> Address = "rfoot_swaps[i].slot";
        fn set_swap_slot(i: c_uint, at: Address) = "(void)(rfoot_swaps[i].slot = at)";
        fn swap_engine(i: c_uint) -> Address = "rfoot_swaps[i].engine";
        fn set_swap_engine(i: c_uint, at: Address) = "(void)(rfoot_swaps[i].engine = at)";
        fn swap_mine(i: c_uint) -> Address = "rfoot_swaps[i].mine";
        fn set_swap_mine(i: c_uint, at: Address) = "(void)(rfoot_swaps[i].mine = at)";
        fn samples() -> u64 = "rfoot_samples";
        fn bump_samples() = "(void)++rfoot_samples";
        fn sampled() -> u64 = "rfoot_sampled";
        fn bump_sampled() = "(void)++rfoot_sampled";
        fn dead() -> u64 = "rfoot_dead";
        fn bump_dead() = "(void)++rfoot_dead";
        fn not_npc() -> u64 = "rfoot_not_npc";
        fn bump_not_npc() = "(void)++rfoot_not_npc";
        fn no_block() -> u64 = "rfoot_no_block";
        fn bump_no_block() = "(void)++rfoot_no_block";
        fn first() -> u64 = "rfoot_first";
        fn bump_first() = "(void)++rfoot_first";
        fn moved() -> u64 = "rfoot_moved";
        fn bump_moved() = "(void)++rfoot_moved";
        fn still() -> u64 = "rfoot_still";
        fn bump_still() = "(void)++rfoot_still";
        fn snaps() -> u64 = "rfoot_snaps";
        fn bump_snaps() = "(void)++rfoot_snaps";
        fn reparented() -> u64 = "rfoot_reparented";
        fn bump_reparented() = "(void)++rfoot_reparented";
        fn frames() -> u64 = "rfoot_frames";
        fn bump_frames() = "(void)++rfoot_frames";
        fn swapped() -> u64 = "rfoot_swapped";
        fn bump_swapped() = "(void)++rfoot_swapped";
        fn restores() -> u64 = "rfoot_restores";
        fn bump_restores() = "(void)++rfoot_restores";
        fn stale() -> u64 = "rfoot_stale";
        fn bump_stale() = "(void)++rfoot_stale";
        fn foreign() -> u64 = "rfoot_foreign";
        fn bump_foreign() = "(void)++rfoot_foreign";
        fn nested() -> u64 = "rfoot_nested";
        fn bump_nested() = "(void)++rfoot_nested";
        fn rows_n() -> u64 = "rfoot_rows_n";
        fn bump_rows_n() = "(void)++rfoot_rows_n";
        fn anim_reads() -> u64 = "rfoot_anim_reads";
        fn bump_anim_reads() = "(void)++rfoot_anim_reads";
        fn anim_fail() -> u64 = "rfoot_anim_fail";
        fn bump_anim_fail() = "(void)++rfoot_anim_fail";
        fn places() -> u64 = "rfoot_places";
        fn bump_places() = "(void)++rfoot_places";
        fn place_other_room() -> u64 = "rfoot_place_other_room";
        fn bump_place_other_room() = "(void)++rfoot_place_other_room";
        fn place_snaps() -> u64 = "rfoot_place_snaps";
        fn bump_place_snaps() = "(void)++rfoot_place_snaps";
        fn followed() -> u64 = "rfoot_followed";
        fn bump_followed() = "(void)++rfoot_followed";
        fn place_across() -> u64 = "rfoot_place_across";
        fn bump_place_across() = "(void)++rfoot_place_across";
        fn floors() -> u64 = "rfoot_floors";
        fn bump_floors() = "(void)++rfoot_floors";
        fn airborne() -> u64 = "rfoot_airborne";
        fn bump_airborne() = "(void)++rfoot_airborne";
        fn no_floor() -> u64 = "rfoot_no_floor";
        fn bump_no_floor() = "(void)++rfoot_no_floor";
        fn lift_wild() -> u64 = "rfoot_lift_wild";
        fn bump_lift_wild() = "(void)++rfoot_lift_wild";
        fn lifted() -> u64 = "rfoot_lifted";
        fn bump_lifted() = "(void)++rfoot_lifted";
        fn landings() -> u64 = "rfoot_landings";
        fn bump_landings() = "(void)++rfoot_landings";
        fn live(id: u64) -> Address = "rshot_live(id)";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn primary() -> Address = "pslot_p1";
        fn walking(slot: c_uint) -> Address = "pfslot_walking_fpc(slot)";
        fn room(slot: c_uint) -> Address = "pslot_at(&pslots[slot])";
        fn frame_open() -> c_long = "InterlockedCompareExchange(&rf_frame_open, 0, 0)";
        fn mid_open() -> c_long = "InterlockedCompareExchange(&rmid_open, 0, 0)";
        fn frequency() -> i64 = "rf_freq()";
        fn qpc() -> i64 = "rf_qpc()";
        fn present() -> i64 = "rdisp_present_at()";
        fn walk_on() -> c_int = "rdisp_walk_on";
        fn set_walk_on(value: c_int) = "(void)(rdisp_walk_on = value)";
        fn walk_frames() -> u64 = "rdisp_walk_frames";
        fn walk_steps() -> u64 = "rdisp_walk_steps";
        fn walk_own() -> c_int = "rdisp_walk_own()";
        fn install_claims() = "(void)(rdisp_claimed = rfoot_claims)";
        fn motion_mode() -> c_int = "rdisp_motion_mode";
        fn camera_mode() -> c_int = "rdisp_camera_mode";
        fn display_window() -> c_int = "rdisp_window";
        fn world_offset() -> f64 = "rdisp_s_world";
        fn camera_offset() -> f64 = "rdisp_s_camera";
        fn bank() -> c_uint = "rdisp_bank";
        fn zone() -> Address = "rdisp_zone";
        fn view_cache(object: Address, bank: c_uint) -> Address = "rdisp_vc(object, bank)";
        fn table_c(bank: c_uint, camera: &mut Address, table: &mut Address, entries: &mut Address,
            count: &mut u64, anchor: &mut Address) -> c_int =
            "rdisp_table(bank, camera, table, entries, count, anchor)";
        fn is_zone(key: Address) -> c_int = "rdisp_is_zone(key)";
        fn entry_key(bytes: *const u8, i: c_uint) -> Address = "rdisp_entry_key(bytes, i)";
        fn entry_c(bytes: *const u8, i: c_uint, out: *mut f32) = "rdisp_entry_pose(bytes, i, out)";
        fn identity_c(out: &mut Pose) = "rdisp_identity(out)";
        fn compose_c(a: &Pose, b: &Pose, out: &mut Pose) = "rdisp_compose(a, b, out)";
        fn inverse_c(pose: &Pose, out: &mut Pose) -> c_int = "rdisp_inverse(pose, out)";
        fn finite_c(raw: *const f32) -> c_int = "rdisp_finite(raw)";
        fn pose_from(raw: *const f32, pose: &mut Pose) = "rdisp_xf_from(raw, pose)";
        fn pose_to(pose: &Pose, raw: *mut f32) = "rdisp_xf_to(pose, raw)";
        fn motion_c(a: &Pose, b: &Pose, dp: *mut f64, w: *mut f64) = "rdisp_motion_of(a, b, dp, w)";
        fn advance_c(pose: &Pose, dp: *const f64, w: *const f64, s: f64, out: &mut Pose) =
            "rdisp_advance(pose, dp, w, s, out)";
        fn norm_c(v: *const f64) -> f64 = "rdisp_norm3(v)";
    }
    constants {
        RFOOT_NPC_VTABLE = x4_needs::NPC_VTABLE;
        RFOOT_NPC_BODY = x4_needs::BODY;
        RFOOT_BODY_STATE = x4_needs::STATE;
        RFOOT_STATE_MAP = x4_needs::MAP;
        RFOOT_STATE_MOTION = x4_needs::MOTION_HANDLE;
        RFOOT_DEFAULT_HANDLE = x4_needs::DEFAULT;
        RFOOT_ASSETS = x4_needs::ASSETS;
        RFOOT_ASSET_COUNTS = x4_needs::COUNTS;
        RFOOT_ASSET_TABLES = x4_needs::TABLES;
        RFOOT_ASSET_ENTRY = x4_needs::ASSET_ENTRY;
        RFOOT_INSTANCE_CONTROLS = x4_needs::HOLDER;
        RFOOT_CONTROLS = x4_needs::CONTROLS;
        RFOOT_CONTROL_MOTION = x4_needs::CONTROL_MOTION;
        RFOOT_CONTROL_ELAPSED = x4_needs::ELAPSED;
        RFOOT_MOTION_DATA = x4_needs::MOTION_DATA;
        RFOOT_FPC_VTABLE = x4_needs::FPC_VTABLE;
        RFOOT_MOVEMENT = x4_needs::MOVEMENT;
        RFOOT_FPC_POSE = x4_needs::POSE;
        RFOOT_FPC_GROUND = x4_needs::GROUND;
        RFOOT_FPC_VSPEED = x4_needs::SPEED;
        RSHOT_PARENT = x4_needs::PARENT;
        RDISP_BLOCK_BYTES = x4_needs::BLOCK_BYTES;
        RDISP_VC_BLOCK = x4_needs::BLOCK;
        RDISP_VIEW_INDEX = x4_needs::VIEW_INDEX;
        RDISP_ENTRY = x4_needs::ENTRY;
        RDISP_CHAIN_MAX = types::CHAIN_MAX;
        RDISP_SNAP_ANGLE = types::SNAP_ANGLE;
        PILOT_SLOTS = types::SLOTS;
        RFOOT_ROW_PEOPLE = types::PEOPLE;
        RFOOT_FLOOR_SPEED = types::FLOOR_SPEED;
        RFOOT_LIFT_MAX = types::LIFT_MAX;
        RFOOT_SNAP_M = types::SNAP_M;
        RFOOT_CYCLE_TICKS = types::CYCLE_TICKS;
        RFOOT_BACK = types::BACK;
        RFOOT_ROWS = types::ROWS;
        RFOOT_ANIMS = types::ANIMS;
        RFOOT_CHAIN = types::CHAIN;
        RFOOT_OFF = types::OFF;
        RFOOT_MOVE = types::MOVE;
        RFOOT_OBSERVE = types::OBSERVE;
        RFOOT_FOLLOW = types::FOLLOW;
        RFOOT_CYCLE = types::CYCLE;
        RFOOT_CARRY = types::CARRY;
        RFOOT_EYE = types::EYE;
    }
    layouts {
        type rdisp_xf = Pose { r: r, t: t };
        type rfoot_item = Item { object: object, block: block, parent: parent, id: id, tick: tick,
            pose: pose, dp: dp, w: w, valid: valid, motion: motion, snap: snap, place_ok: place_ok,
            place_motion: place_motion, place_room: place_room, place: place, place_d: place_d,
            place_y: place_y, place_dy: place_dy,
            ground: ground, lift: lift, lift_d: lift_d };
        type rfoot_person_row = Person { id: id, ok: ok, drawn: drawn, player_ok: player_ok, anims: anims,
            current: current, ground: ground, local: local, yaw: yaw, zone: zone, player: player,
            player_yaw: player_yaw, elapsed: elapsed, lift: lift, motion: motion };
        type rfoot_row = Trace { seq: seq, tick: tick, us: us, present_us: present_us, s_world: s_world,
            s_camera: s_camera, kind: kind, cam_ok: cam_ok, walking: walking, people: people, mode: mode,
            cam: cam, fwd: fwd, p: p, slot: slot };
    }
}
