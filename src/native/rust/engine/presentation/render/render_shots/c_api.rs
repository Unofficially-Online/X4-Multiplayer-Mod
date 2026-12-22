//! C calls from the shared display, Move callback and gate, plus the tables visible to C fixtures.
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::mem::Plain;
use x4::{Address, CText};

use super::super::render_ahead::types::{Item as DisplayItem, Ship};
use super::types::{self, Item, Pose, RawPose, Vector};
use super::x4_needs::{self, BUCKET_BYTES};
use super::{banks_apply, control_arm, frames_apply, leads_compute, pins_verify, samples_read};
use super::{shots_find, status_write};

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

/// Read the registry flags, generations and object pointers in one guarded operation.
pub fn bucket(at: Address) -> Option<[u8; BUCKET_BYTES]> {
    sample(at)
}

/// Read all sixteen floats including the fourth lanes.
pub fn sample_pose(at: Address) -> Option<RawPose> {
    sample(at)
}

/// Resolve the same object for callers on either side of the bridge.
pub fn live(id: u64) -> Address {
    x4_needs::live(id).unwrap_or(Address::NULL)
}

/// Both generations live at fixed addresses for the life of the module.
pub fn generation_items(g: u32) -> &'static [Item] {
    refer_slice(items_ptr(g), types::ITEMS as usize)
}

/// The slot number in the hash is one-based only inside the hash.
pub fn item(g: u32, index: u32) -> &'static Item {
    &generation_items(g)[index as usize]
}

/// Sample directly into the pending item so a later rejection leaves the original partial update.
pub fn read_block(at: Address, item: &Item) -> bool {
    sample_c(at, item.block.as_ptr().cast(), size_of::<Address>()) != 0
}

/// The same guarded copy is visible in the table even if the pose is later rejected.
pub fn read_pose(item: &Item) -> bool {
    sample_c(item.block.get(), item.pose.as_ptr().cast(), size_of::<RawPose>()) != 0
}

/// Keep the display generation lookup separate from reading its item.
pub fn display_item(object: Address) -> Option<&'static DisplayItem> {
    let index = u32::try_from(lookup(object)).ok()?;
    refer(display_ptr(index))
}

/// Every place, including an empty one, is visited in table order during a destination search.
pub fn ahead_ship(index: usize) -> &'static Ship {
    refer(ship_ptr(index as u32)).expect("rahead_ships")
}

/// Require the sampled runtime ID still to occupy this place.
pub fn ahead_at(place: u16, id: u64) -> Option<&'static Ship> {
    refer(ahead_at_c(u32::from(place), id))
}

/// Predicted displacement at the original frame time.
pub fn ahead_lead(ship: &Ship, s: f64, left: f64) -> Vector {
    let mut lead = [0.0; 3];
    ahead_lead_c(ship, s, left, lead.as_mut_ptr());
    lead
}

/// Only a zone known to the display's wide sample is eligible.
pub fn far_zone(parent: Address) -> Option<&'static Pose> {
    refer(zone_ptr(parent))
}

/// Measure reach after transforming into the display zone.
pub fn within(zone: &Pose, raw: &RawPose) -> bool {
    within_c(zone, raw.as_ptr(), types::FAR_METRES) != 0
}

/// Submit the three coordinates from each row to the one-frame override table.
pub fn request_override(object: Address, pose: &[f32; 12]) -> bool {
    override_c(object, pose.as_ptr()) != 0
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

/// Use the prediction module's dot product in its own evaluation order.
pub fn dot(a: &Vector, b: &Vector) -> f64 {
    dot_c(a.as_ptr(), b.as_ptr())
}

/// Only inspect the text for the three supported lengths.
fn mode_of(text: *const c_char, length: usize) -> c_int {
    if text.is_null() || !matches!(length, 4..=6) {
        return types::OFF;
    }
    control_arm::mode(refer_slice(text.cast::<u8>(), length))
}

/// The C fixture supplies two complete vectors.
fn weight(relative: *const f64, velocity: *const f64, age: f64, lead: f64) -> f64 {
    let r = refer(relative.cast::<Vector>()).expect("relative position");
    let v = refer(velocity.cast::<Vector>()).expect("relative motion");
    leads_compute::weight(r, v, age, lead)
}

x4::c_api! {
    module "presentation/render/render_shots" prefix x4rshot;
    functions {
        fn rshot_mode_of(text: *const c_char, length: usize) -> c_int = mode_of(text, length);
        fn rshot_arm(mode: c_int, started: c_int) -> c_int = flag(control_arm::arm(mode, started != 0));
        fn rshot_bend_set(on: c_int, started: c_int) -> c_int = flag(control_arm::bend(on, started != 0));
        fn rshot_check() -> c_int = flag(control_arm::check());
        fn rshot_pins() -> c_int = flag(pins_verify::pins());
        fn rshot_live(id: u64) -> Address = live(id);
        fn rshot_note(object: *mut c_void) = shots_find::note(Address::new(object as usize));
        fn rshot_reset() = control_arm::reset();
        fn rshot_lookup(g: c_uint, object: *const c_void) -> c_int =
            shots_find::lookup(g, Address::new(object as usize)).map_or(-1, |i| i as c_int);
        fn rshot_bend_weight(rel: *const f64, vel: *const f64, age: f64, lead: f64) -> f64 =
            weight(rel, vel, age, lead);
        fn rshot_sample() = samples_read::sample_frame();
        fn rshot_enter() -> c_int = flag(frames_apply::enter());
        fn rshot_leave(entered: c_int) = banks_apply::leave(entered != 0);
        fn rshot_restore() = control_arm::restore();
        fn rshot_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::status);
    }
    imports {
        fn base() -> Address = "image";
        fn hash(i: c_uint, at: Address) -> c_int =
            "hash_ok(at, rshot_pin_table[i].size, rshot_pin_table[i].sha)";
        fn display_pins() -> c_int = "rdisp_pins()";
        fn sample_c(at: Address, out: *mut u8, bytes: usize) -> c_int = "sample_read(at, out, bytes)";
        fn move_installed() -> c_int = "(bullet_installed & 2)";
        fn move_entry() -> u32 = "bullet_entries[1]";
        fn move_wrapper() -> Address = "(unsigned char *)(void *)bullet_move";
        fn session_active() -> c_int = "stats.active";
        fn slot() -> c_uint = "stats.slot";
        fn issued() -> u64 = "stats.issued";
        fn tick_hz() -> c_uint = "gate_tick_hz";
        fn us(ticks: i64) -> u64 = "rf_us(ticks)";
        fn active_interlocked() -> c_long = "InterlockedCompareExchange(&rshot_active, 0, 0)";
        fn exchange_active(value: c_long) = "(void)InterlockedExchange(&rshot_active, value)";
        fn active() -> c_long = "rshot_active";
        fn failures_interlocked() -> i64 = "InterlockedCompareExchange64(&rshot_failures, 0, 0)";
        fn count_failure() = "(void)InterlockedIncrement64(&rshot_failures)";
        fn clear_failures() = "(void)(rshot_failures = 0)";
        fn failures() -> i64 = "rshot_failures";
        fn no_reason() -> c_int = "(!strcmp(rshot_why, \"-\"))";
        fn failed() -> c_int = "(!strcmp(rshot_stage, \"failed\"))";
        fn mode() -> c_int = "rshot_mode";
        fn set_mode(value: c_int) = "(void)(rshot_mode = value)";
        fn armed() -> c_int = "rshot_armed";
        fn set_armed(value: c_int) = "(void)(rshot_armed = value)";
        fn pending() -> c_int = "rshot_pending";
        fn set_pending(value: c_int) = "(void)(rshot_pending = value)";
        fn pins_checked() -> c_int = "rshot_pins_checked";
        fn set_pins_checked(value: c_int) = "(void)(rshot_pins_checked = value)";
        fn restored() -> c_int = "rshot_restored";
        fn set_restored(value: c_int) = "(void)(rshot_restored = value)";
        fn open() -> c_int = "rshot_open";
        fn set_open(value: c_int) = "(void)(rshot_open = value)";
        fn open_thread() -> u32 = "rshot_open_thread";
        fn set_open_thread(value: u32) = "(void)(rshot_open_thread = value)";
        fn stage() -> CText = "rshot_stage";
        fn set_stage(value: CText) = "(void)(rshot_stage = value)";
        fn why() -> CText = "rshot_why";
        fn set_why(value: CText) = "(void)(rshot_why = value)";
        fn bend_rule() -> c_int = "rshot_bend_rule";
        fn set_bend_rule(value: c_int) = "(void)(rshot_bend_rule = value)";
        fn generation() -> c_uint = "rshot_gen";
        fn set_generation(value: c_uint) = "(void)(rshot_gen = value)";
        fn valid() -> c_int = "rshot_valid";
        fn set_valid(value: c_int) = "(void)(rshot_valid = value)";
        fn window() -> c_int = "rshot_window";
        fn set_window(value: c_int) = "(void)(rshot_window = value)";
        fn tick() -> u64 = "rshot_tick";
        fn set_tick(value: u64) = "(void)(rshot_tick = value)";
        fn offset() -> f64 = "rshot_s";
        fn set_offset(value: f64) = "(void)(rshot_s = value)";
        fn lead_last() -> f64 = "rshot_lead_last";
        fn set_lead_last(value: f64) = "(void)(rshot_lead_last = value)";
        fn lead_max() -> f64 = "rshot_lead_max";
        fn set_lead_max(value: f64) = "(void)(rshot_lead_max = value)";
        fn disp_max() -> f64 = "rshot_disp_max";
        fn set_disp_max(value: f64) = "(void)(rshot_disp_max = value)";
        fn bend_last() -> f64 = "rshot_bend_last";
        fn set_bend_last(value: f64) = "(void)(rshot_bend_last = value)";
        fn bend_max() -> f64 = "rshot_bend_max";
        fn set_bend_max(value: f64) = "(void)(rshot_bend_max = value)";
        fn note_count() -> c_uint = "rshot_note_count";
        fn note_at(i: c_uint) -> Address = "rshot_notes[i]";
        fn append_note(object: Address) = "(void)(rshot_notes[rshot_note_count++] = object)";
        fn clear_notes() = "(void)(rshot_note_count = 0)";
        fn current_count() -> c_uint = "rshot_count[rshot_gen]";
        fn set_count(g: c_uint, value: c_uint) = "(void)(rshot_count[g] = value)";
        fn items_ptr(g: c_uint) -> *mut Item = "rshot_items[g]";
        fn block(i: c_uint) -> Address = "rshot_blocks[i]";
        fn copy_block(at: Address, out: Address) -> c_int = "sample_read(at, out, RDISP_BLOCK_BYTES)";
        fn swap_count() -> c_uint = "rshot_swap_count";
        fn bump_swap_count() = "(void)++rshot_swap_count";
        fn clear_swaps() = "(void)(rshot_swap_count = 0)";
        fn swap_slot(i: c_uint) -> Address = "rshot_swaps[i].slot";
        fn set_swap_slot(i: c_uint, at: Address) = "(void)(rshot_swaps[i].slot = at)";
        fn swap_engine(i: c_uint) -> Address = "rshot_swaps[i].engine";
        fn set_swap_engine(i: c_uint, at: Address) = "(void)(rshot_swaps[i].engine = at)";
        fn swap_mine(i: c_uint) -> Address = "rshot_swaps[i].mine";
        fn set_swap_mine(i: c_uint, at: Address) = "(void)(rshot_swaps[i].mine = at)";
        fn noted() -> u64 = "rshot_noted";
        fn bump_noted() = "(void)++rshot_noted";
        fn notes_capped() -> u64 = "rshot_notes_capped";
        fn bump_notes_capped() = "(void)++rshot_notes_capped";
        fn samples() -> u64 = "rshot_samples";
        fn bump_samples() = "(void)++rshot_samples";
        fn sample_skip() -> u64 = "rshot_sample_skip";
        fn bump_sample_skip() = "(void)++rshot_sample_skip";
        fn items_max() -> u64 = "rshot_items_max";
        fn set_items_max(value: u64) = "(void)(rshot_items_max = value)";
        fn capped() -> u64 = "rshot_capped";
        fn bump_capped() = "(void)++rshot_capped";
        fn dead() -> u64 = "rshot_dead";
        fn bump_dead() = "(void)++rshot_dead";
        fn not_bullet() -> u64 = "rshot_not_bullet";
        fn bump_not_bullet() = "(void)++rshot_not_bullet";
        fn elsewhere() -> u64 = "rshot_elsewhere";
        fn bump_elsewhere() = "(void)++rshot_elsewhere";
        fn no_block() -> u64 = "rshot_no_block";
        fn bump_no_block() = "(void)++rshot_no_block";
        fn first() -> u64 = "rshot_first";
        fn bump_first() = "(void)++rshot_first";
        fn moved() -> u64 = "rshot_moved";
        fn bump_moved() = "(void)++rshot_moved";
        fn snaps() -> u64 = "rshot_snaps";
        fn bump_snaps() = "(void)++rshot_snaps";
        fn reparented() -> u64 = "rshot_reparented";
        fn bump_reparented() = "(void)++rshot_reparented";
        fn frames() -> u64 = "rshot_frames";
        fn bump_frames() = "(void)++rshot_frames";
        fn swapped() -> u64 = "rshot_swapped";
        fn bump_swapped() = "(void)++rshot_swapped";
        fn restores() -> u64 = "rshot_restores";
        fn bump_restores() = "(void)++rshot_restores";
        fn stale() -> u64 = "rshot_stale";
        fn bump_stale() = "(void)++rshot_stale";
        fn gone() -> u64 = "rshot_gone";
        fn bump_gone() = "(void)++rshot_gone";
        fn clamped() -> u64 = "rshot_clamped";
        fn bump_clamped() = "(void)++rshot_clamped";
        fn own() -> u64 = "rshot_own";
        fn bump_own() = "(void)++rshot_own";
        fn probe() -> u64 = "rshot_probe";
        fn bump_probe() = "(void)++rshot_probe";
        fn probe_refused() -> u64 = "rshot_probe_refused";
        fn bump_probe_refused() = "(void)++rshot_probe_refused";
        fn full() -> u64 = "rshot_full";
        fn bump_full() = "(void)++rshot_full";
        fn foreign() -> u64 = "rshot_foreign";
        fn bump_foreign() = "(void)++rshot_foreign";
        fn nested() -> u64 = "rshot_nested";
        fn bump_nested() = "(void)++rshot_nested";
        fn bent() -> u64 = "rshot_bent";
        fn bump_bent() = "(void)++rshot_bent";
        fn pilot_count() -> c_uint = "pilot_slot_count";
        fn pilot(i: c_uint) -> Address = "pilot_slots[i].object";
        fn prediction_open() -> c_int = "opred_open";
        fn prediction_object(i: c_uint) -> Address = "opred_open_object[i]";
        fn prediction_slot(i: c_uint) -> Address = "(unsigned char *)opred_open_at[i]";
        fn prediction_block(i: c_uint) -> Address = "(unsigned char *)opred_blocks[i]";
        fn prediction_saved(i: c_uint) -> Address = "opred_open_saved[i]";
        fn pilot_coordinate(i: c_uint, j: c_uint) -> f32 = "opred_blocks[i][j]";
        fn motion_mode() -> c_int = "rdisp_motion_mode";
        fn display_window() -> c_int = "rdisp_window";
        fn render_frame() -> c_int = "rdisp_render_frame";
        fn world_offset() -> f64 = "rdisp_s_world";
        fn bank() -> c_uint = "rdisp_bank";
        fn items_valid() -> c_int = "rdisp_items_valid";
        fn last_tick() -> u64 = "rdisp_last_tick";
        fn zone() -> Address = "rdisp_zone";
        fn view_cache(object: Address, bank: c_uint) -> Address = "rdisp_vc(object, bank)";
        fn vtable(object: Address) -> u32 = "rradar_vt(object)";
        fn lookup(object: Address) -> c_int = "rdisp_lookup(rdisp_gen, object)";
        fn display_ptr(i: c_uint) -> *const DisplayItem = "&rdisp_items[rdisp_gen][i]";
        fn zone_ptr(parent: Address) -> *const Pose = "rdisp_far_zone(parent)";
        fn within_c(zone: &Pose, raw: *const f32, reach: f64) -> c_int = "rdisp_far_within(zone, raw, reach)";
        fn bump_far() = "(void)++rdisp_far_shots";
        fn override_c(object: Address, pose: *const f32) -> c_int = "rdisp_override(object, pose)";
        fn finite_c(raw: *const f32) -> c_int = "rdisp_finite(raw)";
        fn pose_from(raw: *const f32, pose: &mut Pose) = "rdisp_xf_from(raw, pose)";
        fn pose_to(pose: &Pose, raw: *mut f32) = "rdisp_xf_to(pose, raw)";
        fn motion_c(a: &Pose, b: &Pose, dp: *mut f64, w: *mut f64) = "rdisp_motion_of(a, b, dp, w)";
        fn advance_c(pose: &Pose, dp: *const f64, w: *const f64, s: f64, out: &mut Pose) =
            "rdisp_advance(pose, dp, w, s, out)";
        fn norm_c(v: *const f64) -> f64 = "rdisp_norm3(v)";
        fn dot_c(a: *const f64, b: *const f64) -> f64 = "predict_dot3(a, b)";
        fn ahead_count() -> c_uint = "rahead_count";
        fn ship_ptr(i: c_uint) -> *const Ship = "&rahead_ships[i]";
        fn ahead_at_c(place: c_uint, id: u64) -> *const Ship = "rahead_at(place, id)";
        fn ahead_lead_c(ship: &Ship, s: f64, left: f64, out: *mut f64) = "rahead_lead_of(ship, s, left, out)";
        fn ahead_left(s: f64) -> f64 = "rahead_left(s)";
    }
    constants {
        RSHOT_VTABLE = x4_needs::VTABLE;
        RSHOT_RENDER_SLOT = x4_needs::DRAW_SLOT;
        RSHOT_RENDER = x4_needs::DRAW;
        RSHOT_SHOOTER = x4_needs::SOURCE;
        RSHOT_PARENT = x4_needs::PARENT;
        RSHOT_REGISTRY = x4_needs::REGISTRY;
        RSHOT_REGISTRY_BLOCKS = x4_needs::BLOCKS;
        RDISP_VC_BLOCK = x4_needs::BLOCK;
        RDISP_ID = x4_needs::ID;
        RDISP_BLOCK_BYTES = x4_needs::BLOCK_BYTES;
        RDISP_SNAP_POSITION = types::SNAP_POSITION;
        RDISP_SNAP_ANGLE = types::SNAP_ANGLE;
        RDISP_FAR_M = types::FAR_METRES;
        PILOT_SLOTS = types::PILOT_SLOTS;
        RAHEAD_SHIPS = types::AHEAD_SHIPS;
        RSHOT_NOTES = types::NOTES;
        RSHOT_ITEMS = types::ITEMS;
        RSHOT_HASH_BITS = types::HASH_BITS;
        RSHOT_HASH = types::HASH;
        RSHOT_GAP = types::GAP;
        RSHOT_TAU = types::TAU;
        RSHOT_PROBE_M = types::PROBE_METRES;
        RSHOT_BEND_NEAR = types::BEND_NEAR;
        RSHOT_BEND_FAR = types::BEND_FAR;
        RSHOT_BEND_LEAD = types::BEND_LEAD;
        RSHOT_BEND_LEAD_MAX = types::BEND_LEAD_MAX;
        RSHOT_OFF = types::OFF;
        RSHOT_LEAD = types::LEAD;
        RSHOT_MOTION = types::MOTION;
        RSHOT_PROBE = types::PROBE;
    }
    layouts {
        type rdisp_xf = Pose { r: r, t: t };
        type rshot_item = Item { object: object, block: block, zone: zone, id: id, tick: tick, first: first,
            pose: pose, dp: dp, w: w, own: own, motion: motion, snap: snap, aimed: aimed, seen: seen,
            from: from, to: to, from_id: from_id, to_id: to_id };
        type rdisp_item = DisplayItem { object: object, block: block, parent: parent, id: id, pose: pose,
            dp: dp, w: w, motion: motion, moved: moved, snap: snap, other: other, fresh: fresh,
            ahead: ahead };
        type rahead_ship = Ship { id: id, tick: tick, object: object, parent: parent, h: h, g: g, dp: dp,
            w: w, cp: cp, cr: cr, at: at, step: step, body: body };
    }
}
