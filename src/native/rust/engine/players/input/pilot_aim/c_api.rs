//! What the C unit sees of pilot aim while C code still reads it (tools/dev/rust_shell.py): the vtable entries X4
//! calls (the return-address ones stay C in c_kept.h and call the answers here), the rules pilot_aim_present
//! asks; the neighbours' C it reads and calls (pilot_native, pilot_stock, pilot_fire, pilot_slots, ui_replay,
//! own_predict, render_ahead, pilot_aim_present, the gate); X4's functions as C's typed pointers.
use core::ffi::c_void;

use x4::c::*;
use x4::{Address, CText, data};

use super::state::STATE;
use super::types::{
    AimCall, DOT_FAR, EDGE, EDGES, ENTRIES, EPSILON, EdgeRow, FOLD_DOMAIN, GUNS, LOCK_FRESH, LockState,
    SLOTS, STEER_ASSIST, STEER_MANUAL, TrackState, path,
};
use super::{
    aim_apply, aim_read, answers_resolve, assist_resolve, cone_compute, config_read, dots_resolve,
    lock_resolve, lua_export, receipt_encode, session_arm, session_restore, status_write, track_compute,
};

/// X4's aim at slot 21 (C's pstk_aim_fn): controller, two points out, space, weapon, transform, a7..a13.
pub type AimFn = extern "C" fn(
    *mut c_void,
    *mut f32,
    *mut f32,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    f32,
    f32,
    u8,
    u8,
    u8,
    u8,
    u8,
) -> u8;
/// A controller's yes/no answer (C's paim_manual_fn; also the dot predicate on a weapon).
pub type ManualFn = extern "C" fn(*mut c_void) -> u8;
/// A controller's target into an out word (C's paim_target_fn).
pub type TargetFn = extern "C" fn(*mut c_void, *mut *mut c_void, *mut c_void) -> *mut *mut c_void;
/// A controller's (or gun's) float answer (C's paim_float_fn).
pub type FloatFn = extern "C" fn(*mut c_void) -> f32;
/// Test: this client's slot (paim_own_slot_override).
pub type OwnSlotFn = extern "C" fn() -> c_uint;
/// Test: a slot's target (paim_target_override).
pub type TargetOverrideFn = extern "C" fn(c_uint) -> *mut u8;
/// X4's aim point of a target nearest a gun (component.aim_point_nearest).
pub type PointOfFn = extern "C" fn(*mut c_void, *mut c_void) -> *const f32;
/// X4's data of a macro (macro.ship_data, macro.get_destructible_defaults).
pub type MacroDataFn = extern "C" fn(*mut c_void) -> *mut u8;
/// X4's squared distance (target, gun, 0, game time, mode) (component.get_distance_sq_to).
/// It writes into the sixth place, whatever it is given: that must be ours to lose.
pub type DistanceFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, f64, c_int, c_int) -> f32;
/// A gun's range (gun, 0) (weapon.range).
pub type RangeFn = extern "C" fn(*mut c_void, c_uint) -> f32;
/// The target kind the lock's minimum distance applies to (component.lock_min_distance_applies).
pub type LargeFn = extern "C" fn(*mut c_void) -> u8;
/// A component's class test: (component, class).
pub type ClassFn = extern "C" fn(*mut c_void, c_int) -> u8;

/// X4's functions the range gate, the cone and the lock ask (C's paim_fns); set at arming, tests replace them.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// The target's aim point nearest the gun.
    pub point: Option<PointOfFn>,
    /// A macro's ship data.
    pub class_of: Option<MacroDataFn>,
    /// A macro's destructible defaults.
    pub macro_of: Option<MacroDataFn>,
    /// The squared distance.
    pub distance: Option<DistanceFn>,
}

impl Functions {
    /// None yet (a static's initial value).
    pub const NONE: Self = Self { point: None, class_of: None, macro_of: None, distance: None };
}

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// An address as C's `void *`.
fn void(address: Address) -> *mut c_void {
    address.as_c().cast::<c_void>()
}

/// pilot_native's image base (pnat_base; tests redirect it).
pub fn pnat_base() -> Address {
    native_base()
}

/// X4's functions of the rules filled from their entries at arming (paim_arm's casts).
pub fn set_functions(point: Address, class_of: Address, macro_of: Address, distance: Address) {
    STATE.functions.set(Functions {
        point: point.as_c_fn::<PointOfFn>(),
        class_of: class_of.as_c_fn::<MacroDataFn>(),
        macro_of: macro_of.as_c_fn::<MacroDataFn>(),
        distance: distance.as_c_fn::<DistanceFn>(),
    });
}

/// paim_fn.distance is set.
pub fn distance_set() -> bool {
    STATE.functions.get().distance.is_some()
}

/// paim_fn.distance(target, gun, NULL, now, mode) (set: checked by the caller).
pub fn distance(target: Address, gun: Address, now: f64, mode: i32) -> f32 {
    let f = STATE.functions.get().distance.expect("paim_fn.distance");
    f(void(target), void(gun), core::ptr::null_mut(), now, mode, 0)
}

/// paim_fn.point is set.
pub fn point_set() -> bool {
    STATE.functions.get().point.is_some()
}

/// paim_fn.point(target, gun): the aim point (3 floats, target frame) or NULL.
pub fn aim_point(target: Address, gun: Address) -> Address {
    let f = STATE.functions.get().point.expect("paim_fn.point");
    at(f(void(target), void(gun)))
}

/// paim_fn.class_of is set.
pub fn class_of_set() -> bool {
    STATE.functions.get().class_of.is_some()
}

/// paim_fn.class_of(macro): the macro's ship data or NULL.
pub fn class_of(r#macro: Address) -> Address {
    at(STATE.functions.get().class_of.expect("paim_fn.class_of")(void(r#macro)))
}

/// paim_fn.macro_of is set.
pub fn macro_of_set() -> bool {
    STATE.functions.get().macro_of.is_some()
}

/// paim_fn.macro_of(macro): the macro's destructible defaults or NULL.
pub fn macro_of(r#macro: Address) -> Address {
    at(STATE.functions.get().macro_of.expect("paim_fn.macro_of")(void(r#macro)))
}

/// A gun's range through its vtable's entry (non-NULL): range(gun, 0).
pub fn call_range(entry: Address, gun: Address) -> f32 {
    entry.as_c_fn::<RangeFn>().expect("the gun's range")(void(gun), 0)
}

/// The target's vtable entry (non-NULL) of the minimum distance's kind: large(target).
pub fn call_large(entry: Address, target: Address) -> u8 {
    entry.as_c_fn::<LargeFn>().expect("the target's kind")(void(target))
}

/// The object's vtable entry (non-NULL) of its class test: is_class(object, class).
pub fn call_is_class(entry: Address, object: Address, class: u32) -> bool {
    entry.as_c_fn::<ClassFn>().expect("the object's class test")(void(object), class as c_int) != 0
}

/// pilot_fire's game time; None when not readable (pfire_now).
pub fn fire_now() -> Option<f64> {
    let mut now = 0.0f64;
    (fire_now_into(&mut now) != 0).then_some(now)
}

/// A test's target override is set.
pub fn target_override_set() -> bool {
    STATE.target_override.get().is_some()
}

/// A test's target of a slot (set: checked by the caller).
pub fn target_override(slot: u32) -> Address {
    at(STATE.target_override.get().expect("paim_target_override")(slot))
}

/// A test's slot of this client, if set.
pub fn own_slot_override() -> Option<u32> {
    STATE.own_slot_override.get().map(|f| f())
}

/// A test's range of a gun, if set.
pub fn gun_range_override(gun: Address) -> Option<f32> {
    STATE.gun_range_override.get().map(|f| f(void(gun)))
}

/// X4's manual aim predicate asked now (a test's override first), with no controller as C asks it.
pub fn manual_aim_now() -> u8 {
    let manual = match STATE.manual_override.get() {
        Some(f) => f,
        None => {
            let rva = data::player_shoot_controller::proposed::rva::MANUAL_AIM;
            x4::image::address(rva).as_c_fn::<ManualFn>().expect("X4's manual aim")
        }
    };
    manual(core::ptr::null_mut())
}

/// An identity matrix with `object`'s transform in `space` applied (pstk_identity + pstk_fn.transform, which
/// C calls unchecked here).
pub fn frame_of(object: Address, space: Address) -> [f32; 16] {
    let mut t = [0.0f32; 16];
    identity(t.as_mut_ptr());
    transform(object, t.as_mut_ptr(), space);
    t
}

/// pstk_apply(t, p): `p` through the matrix.
pub fn apply(t: &[f32; 16], p: &[f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    apply_c(t.as_ptr(), p.as_ptr(), out.as_mut_ptr());
    out
}

/// pstk_apply(t, point) of X4's point (3 floats).
pub fn apply_at(t: &[f32; 16], point: Address) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    apply_c(t.as_ptr(), point.as_c().cast::<f32>(), out.as_mut_ptr());
    out
}

/// X4's aim point out (16 bytes at `out`, written as C's memcpy).
pub fn write_point(out: Address, q: &[f32; 4]) {
    slice_mut(out.as_c().cast::<f32>(), 4).copy_from_slice(q);
}

/// The first three floats at X4's aim point out (read plain, as C's fold reads them).
pub fn read_point(out: Address) -> [f32; 3] {
    let p = slice(out.as_c().cast::<f32>(), 3);
    [p[0], p[1], p[2]]
}

/// pilot_stock's replayed aim point of slot 1.
pub fn stock_aim_replay() -> [f32; 3] {
    let mut p = [0.0f32; 3];
    stock_aim_replay_into(p.as_mut_ptr());
    p
}

/// pilot_stock's record aim point of slot i + 1.
pub fn frame_aim(i: u32) -> [f32; 3] {
    let mut p = [0.0f32; 3];
    frame_aim_into(i, p.as_mut_ptr());
    p
}

/// pilot_stock's own aim take (focus rule) into C's out-parameters.
pub fn stock_aim_take(aim: &mut [f32; 3], steer: &mut u8) -> i32 {
    stock_aim_take_c(aim.as_mut_ptr(), steer)
}

/// pilot_stock's aim sample into C's out-parameters; true when sampled.
pub fn stock_aim_sample(aim: &mut [f32; 3], steer: &mut u8) -> bool {
    stock_aim_sample_c(aim.as_mut_ptr(), steer) != 0
}

/// pilot_aim_present's note of the sample shown at once.
pub fn note_sample(slot: u32, aim: &[f32; 3], steer: u8) {
    note_sample_c(slot, aim.as_ptr(), steer);
}

/// pilot_aim_present's answer for this client's own guns: (answered, its answer).
pub fn present_locked(controller: Address, from: usize) -> (bool, u8) {
    let mut answered: c_int = 0;
    let shown = present_locked_c(void(controller), from, &mut answered);
    (answered != 0, shown)
}

/// X4's aim through paim_original (C calls it unchecked).
pub fn original_aim(call: &AimCall) -> u8 {
    let f = STATE.original.get().expect("paim_original");
    f(
        void(call.controller),
        call.first.as_c().cast::<f32>(),
        call.second.as_c().cast::<f32>(),
        void(call.space),
        void(call.weapon),
        void(call.transform),
        call.a7,
        call.a8,
        call.a9,
        call.a10,
        call.a11,
        call.a12,
        call.a13,
    )
}

/// X4's slot 15 answer (paim_manual_original, unchecked as C).
pub fn manual_original(controller: Address) -> u8 {
    STATE.manual_original.get().expect("paim_manual_original")(void(controller))
}

/// X4's slot 34 answer (paim_lock_original).
pub fn lock_original(controller: Address) -> u8 {
    STATE.lock_original.get().expect("paim_lock_original")(void(controller))
}

/// X4's slot 16 answer (paim_player_original).
pub fn player_original(controller: Address) -> u8 {
    STATE.player_original.get().expect("paim_player_original")(void(controller))
}

/// X4's dot predicate (paim_dot_original).
pub fn dot_original(gun: Address) -> u8 {
    STATE.dot_original.get().expect("paim_dot_original")(void(gun))
}

/// X4's slot 11 answer (paim_reach_original).
pub fn reach_original(controller: Address) -> f32 {
    STATE.reach_original.get().expect("paim_reach_original")(void(controller))
}

/// X4's slot 13 answer (paim_distance_original).
pub fn distance_original(controller: Address) -> f32 {
    STATE.distance_original.get().expect("paim_distance_original")(void(controller))
}

/// X4's slot 17 answer (paim_target_original).
pub fn target_original(controller: Address, out: Address, weapon: Address) -> Address {
    let f = STATE.target_original.get().expect("paim_target_original");
    at(f(void(controller), out.as_c().cast::<*mut c_void>(), void(weapon)))
}

/// X4's slot 18 answer (paim_via_original).
pub fn via_original(controller: Address, out: Address, weapon: Address) -> Address {
    let f = STATE.via_original.get().expect("paim_via_original");
    at(f(void(controller), out.as_c().cast::<*mut c_void>(), void(weapon)))
}

/// A return address of X4's code as C compares it (`(uintptr_t)X4P(rva)`).
fn code_at(rva: u32) -> usize {
    x4::image::address(rva).value()
}

/// Weapon::Move after its slot 18 call (the gimbal's turn).
pub fn turn_return() -> usize {
    code_at(data::weapon::proposed::MOVE_TURN_TARGET_RETURN)
}

/// The dot predicate after its slot 16 call.
pub fn dot_ask_return() -> usize {
    code_at(data::weapon::proposed::AIM_DOT_ASK_RETURN)
}

/// The HUD's lead marker after its slot 16 call.
pub fn hud_lead_return() -> usize {
    code_at(data::weapon::proposed::LEAD_ON_TARGET_IS_PLAYER_RETURN)
}

/// The dot's place after slot 13.
pub fn dot_target_return() -> usize {
    code_at(data::weapon::proposed::AIM_DOT_PLACE_TARGET_RETURN)
}

/// The dot's draw after slot 13 (in or out of range).
pub fn dot_colour_return() -> usize {
    code_at(data::weapon::proposed::AIM_DOT_DRAW_COLOUR_RETURN)
}

/// The dot's place after slot 11.
pub fn dot_reach_return() -> usize {
    code_at(data::weapon::proposed::AIM_DOT_PLACE_REACH_RETURN)
}

/// Weapon slot 693 after its draws_aim_dot call.
pub fn dot_render_return() -> usize {
    code_at(data::weapon::rva::DRAW_AIM_INDICATOR_THEN_BASE_AIM_INDICATOR_WANTED_RETURN)
}

/// Weapon slot 695 after its draws_aim_dot call.
pub fn dot_render2_return() -> usize {
    code_at(data::weapon::rva::DRAW_CHILDREN_AND_AIM_INDICATOR_AIM_INDICATOR_WANTED_RETURN)
}

/// srow_done("pilot_aim_status", out, sizeof out, n).
pub fn row_done(out: &mut [u8], n: i32) -> i32 {
    row_done_c(out.as_mut_ptr().cast::<c_char>(), out.len(), n)
}

/// One of X4's aim calls as the hook received it.
#[allow(clippy::too_many_arguments)]
fn aim_call(
    controller: *mut c_void,
    first: *mut f32,
    second: *mut f32,
    space: *mut c_void,
    weapon: *mut c_void,
    transform: *mut c_void,
    a7: f32,
    a8: f32,
    a9: u8,
    a10: u8,
    a11: u8,
    a12: u8,
    a13: u8,
) -> AimCall {
    AimCall {
        controller: at(controller),
        first: at(first),
        second: at(second),
        space: at(space),
        weapon: at(weapon),
        transform: at(transform),
        a7,
        a8,
        a9,
        a10,
        a11,
        a12,
        a13,
    }
}

/// C's three-float array argument as a Rust array (C dereferences it).
fn floats3<'a>(p: *mut f32) -> &'a mut [f32; 3] {
    slice_mut(p, 3).try_into().expect("three floats")
}

/// C's const three-float array argument.
fn floats3_in(p: *const f32) -> [f32; 3] {
    let s = slice(p, 3);
    [s[0], s[1], s[2]]
}

/// C's answer of pin_holds as a flag.
pub fn pin_holds(i: c_uint) -> bool {
    pin_holds_c(i) != 0
}

/// C's answer of entry_swap_in as a flag.
pub fn entry_swap_in(i: c_uint) -> bool {
    entry_swap_in_c(i) != 0
}

/// C's answer of entry_swap_out as a flag.
pub fn entry_swap_out(i: c_uint) -> bool {
    entry_swap_out_c(i) != 0
}

/// C's answer of fire_pins as a flag.
pub fn fire_pins() -> bool {
    fire_pins_c() != 0
}

/// C's answer of fire_records as a flag.
pub fn fire_records() -> bool {
    fire_records_c() != 0
}

/// C's answer of fire_leased as a flag.
pub fn fire_leased(s: c_uint) -> bool {
    fire_leased_c(s) != 0
}

/// C's answer of gun_foreign as a flag.
pub fn gun_foreign(s: c_uint, g: c_uint) -> bool {
    gun_foreign_c(s, g) != 0
}

/// C's answer of transform_set as a flag.
pub fn transform_set() -> bool {
    transform_set_c() != 0
}

/// C's answer of zone_set as a flag.
pub fn zone_set() -> bool {
    zone_set_c() != 0
}

/// C's answer of stock_aim_valid as a flag.
pub fn stock_aim_valid() -> bool {
    stock_aim_valid_c() != 0
}

/// C's answer of frame_has_aim as a flag.
pub fn frame_has_aim(i: c_uint) -> bool {
    frame_has_aim_c(i) != 0
}

/// C's answer of stock_focused as a flag.
pub fn stock_focused() -> bool {
    stock_focused_c() != 0
}

/// C's answer of presentation_open as a flag.
pub fn presentation_open() -> bool {
    presentation_open_c() != 0
}

/// C's answer of presentation_resume as a flag.
pub fn presentation_resume() -> bool {
    presentation_resume_c() != 0
}

/// C's answer of prediction_present as a flag.
pub fn prediction_present() -> bool {
    prediction_present_c() != 0
}

/// C's answer of prediction_others as a flag.
pub fn prediction_others() -> bool {
    prediction_others_c() != 0
}

/// C's answer of prediction_enabled as a flag.
pub fn prediction_enabled(i: c_uint) -> bool {
    prediction_enabled_c(i) != 0
}

x4::c_api! {
    module "players/input/pilot_aim" prefix x4paim;
    state {
        paim_entry_installed: [c_int; 9] = STATE.entry_installed;
        paim_pins_checked: c_int = STATE.pins_checked;
        paim_assist_on: c_int = STATE.assist_on;
        paim_why: CText = STATE.why;
        paim_original: Option<extern "C" fn(*mut c_void, *mut f32, *mut f32, *mut c_void, *mut c_void, *mut c_void, f32, f32, u8, u8, u8, u8, u8) -> u8> = STATE.original;
        paim_manual_original: Option<extern "C" fn(*mut c_void) -> u8> = STATE.manual_original;
        paim_lock_original: Option<extern "C" fn(*mut c_void) -> u8> = STATE.lock_original;
        paim_player_original: Option<extern "C" fn(*mut c_void) -> u8> = STATE.player_original;
        paim_dot_original: Option<extern "C" fn(*mut c_void) -> u8> = STATE.dot_original;
        paim_target_original: Option<extern "C" fn(*mut c_void, *mut *mut c_void, *mut c_void) -> *mut *mut c_void> = STATE.target_original;
        paim_via_original: Option<extern "C" fn(*mut c_void, *mut *mut c_void, *mut c_void) -> *mut *mut c_void> = STATE.via_original;
        paim_reach_original: Option<extern "C" fn(*mut c_void) -> f32> = STATE.reach_original;
        paim_distance_original: Option<extern "C" fn(*mut c_void) -> f32> = STATE.distance_original;
        paim_fn: Functions = STATE.functions;
        paim_target: Opaque = STATE.target;
        paim_target_for: Opaque = STATE.target_for;
        paim_turn_for: Opaque = STATE.turn_for;
        paim_turn_target: Opaque = STATE.turn_target;
        paim_dot_for: Opaque = STATE.dot_for;
        paim_locks: [[LockState; 16]; 8] = STATE.locks;
        paim_dot_asks: Volatile<i64> = STATE.counts.dot_asks;
        paim_dot_shown: Volatile<i64> = STATE.counts.dot_shown;
        paim_dot_distances: Volatile<i64> = STATE.counts.dot_distances;
        paim_dot_elsewhere: Volatile<i64> = STATE.counts.dot_elsewhere;
        paim_hud_leads: Volatile<i64> = STATE.counts.hud_leads;
        paim_out_of_range: Volatile<i64> = STATE.counts.out_of_range;
        paim_last_distance2: f32 = STATE.last_distance2;
        paim_last_reach: f32 = STATE.last_reach;
        paim_last_cosine: f32 = STATE.last_cosine;
        paim_last_cone: f32 = STATE.last_cone;
        paim_last_min_distance: f32 = STATE.last_min_distance;
        paim_last_origin: [f32; 3] = STATE.last_origin;
        paim_last_at: [f32; 3] = STATE.last_at;
        paim_calls: Volatile<i64> = STATE.counts.calls;
        paim_aimed: Volatile<i64> = STATE.counts.aimed;
        paim_rest: Volatile<i64> = STATE.counts.rest;
        paim_other: Volatile<i64> = STATE.counts.other;
        paim_foreign: Volatile<i64> = STATE.counts.foreign;
        paim_samples: Volatile<i64> = STATE.counts.samples;
        paim_sample_failures: Volatile<i64> = STATE.counts.sample_failures;
        paim_manual_samples: Volatile<i64> = STATE.counts.manual_samples;
        paim_no_scope: Volatile<i64> = STATE.counts.no_scope;
        paim_manual_calls: Volatile<i64> = STATE.counts.manual_calls;
        paim_manual_answers: Volatile<i64> = STATE.counts.manual_answers;
        paim_target_calls: Volatile<i64> = STATE.counts.target_calls;
        paim_target_answers: Volatile<i64> = STATE.counts.target_answers;
        paim_assist_samples: Volatile<i64> = STATE.counts.assist_samples;
        paim_assisted: Volatile<i64> = STATE.counts.assisted;
        paim_assist_missed: Volatile<i64> = STATE.counts.assist_missed;
        paim_cone_hits: Volatile<i64> = STATE.counts.cone_hits;
        paim_cone_misses: Volatile<i64> = STATE.counts.cone_misses;
        paim_cone_unread: Volatile<i64> = STATE.counts.cone_unread;
        paim_class_refused: Volatile<i64> = STATE.counts.class_refused;
        paim_lock_refused: Volatile<i64> = STATE.counts.lock_refused;
        paim_config_unread: Volatile<i64> = STATE.counts.config_unread;
        paim_via_calls: Volatile<i64> = STATE.counts.via_calls;
        paim_via_answers: Volatile<i64> = STATE.counts.via_answers;
        paim_lock_calls: Volatile<i64> = STATE.counts.lock_calls;
        paim_lock_answers: Volatile<i64> = STATE.counts.lock_answers;
        paim_tracked: Volatile<i64> = STATE.counts.tracked;
        paim_track_far: Volatile<i64> = STATE.counts.track_far;
        paim_track_fresh: Volatile<i64> = STATE.counts.track_fresh;
        paim_slot_points: [u64; 8] = STATE.slot_points;
        paim_slot_cones: [u64; 8] = STATE.slot_cones;
        paim_slot_locks: [u64; 8] = STATE.slot_locks;
        paim_script_on: c_int = STATE.script_on;
        paim_script_point: [f32; 3] = STATE.script_point;
        paim_quiet: c_int = STATE.quiet;
        paim_track_last: TrackState = STATE.track_last;
        paim_edges: [EdgeRow; 6] = STATE.edges;
        paim_edge_count: c_uint = STATE.edge_count;
        paim_fold: u64 = STATE.fold;
        paim_fold_count: c_uint = STATE.fold_count;
        paim_fold_total: i64 = STATE.fold_total;
        paim_own_slot_override: Option<extern "C" fn() -> c_uint> = STATE.own_slot_override;
        paim_gun_range_override: Option<extern "C" fn(*mut c_void) -> f32> = STATE.gun_range_override;
        paim_manual_override: Option<extern "C" fn(*mut c_void) -> u8> = STATE.manual_override;
        paim_assist_override: c_int = STATE.assist_override;
        paim_target_override: Option<extern "C" fn(c_uint) -> *mut u8> = STATE.target_override;
        paim_range_override: c_int = STATE.range_override;
    }
    functions {
        fn paim_assist_rule(mode: u32, other: u32, steering: u8) -> c_int =
            flag(assist_resolve::assist_rule(mode, other, steering != 0));
        fn paim_assist_wanted(steering: u8) -> c_int = flag(assist_resolve::assist_wanted(steering != 0));
        fn paim_config(cone: *mut f32, min_distance: *mut f32) -> c_int = {
            let cone = Word::from_c(cone).expect("paim_config: cone");
            let min_distance = Word::from_c(min_distance).expect("paim_config: min_distance");
            let (mut c, mut m) = (cone.get(), min_distance.get());
            let ok = config_read::config_into(&mut c, &mut m);
            cone.set(c);
            min_distance.set(m);
            flag(ok)
        };
        fn paim_slot_target(slot: c_uint) -> *mut u8 = assist_resolve::slot_target(slot).as_c();
        fn paim_assist_target(slot: c_uint, gun: *mut u8, ranged: c_int) -> *mut u8 =
            assist_resolve::assist_target(slot, at(gun), ranged != 0).as_c();
        fn paim_dot(a: *const f32, b: *const f32) -> f32 = cone_compute::dot(&floats3_in(a), &floats3_in(b));
        fn paim_cone(slot: c_uint, q: *const f32, target: *mut u8, gun: *mut c_void, space: *mut c_void,
                     cone: f32, cosine: *mut f32) -> c_int = {
            let cosine = Word::from_c(cosine).expect("paim_cone: cosine");
            let mut c = cosine.get();
            let inside = cone_compute::cone(slot, &floats3_in(q), at(target), at(gun), at(space), cone, &mut c);
            cosine.set(c);
            flag(inside)
        };
        fn paim_lock_ok(target: *mut u8, gun: *mut c_void, min_distance: f32) -> c_int =
            flag(lock_resolve::lock_ok(at(target), at(gun), min_distance));
        fn paim_receipt_take() -> u64 = receipt_encode::receipt_take();
        fn paim_fold_note(slot: c_uint, gun: c_uint, path: c_uint, answer: c_uint, out: *const f32, cosine: f32) =
            receipt_encode::fold_note(slot, gun, path, answer, (!out.is_null()).then(|| floats3_in(out)), cosine);
        fn paim_edge_note(slot: c_uint, gun: c_uint, cosine: f32, cone: f32) =
            receipt_encode::edge_note(slot, gun, cosine, cone);
        fn paim_manual_get(controller: *mut c_void) -> u8 = answers_resolve::manual(at(controller));
        fn paim_target_get(controller: *mut c_void, out: *mut *mut c_void, weapon: *mut c_void) -> *mut *mut c_void =
            answers_resolve::target(at(controller), at(out), at(weapon)).as_c().cast::<*mut c_void>();
        fn paim_via_answer(controller: *mut c_void, out: *mut *mut c_void, weapon: *mut c_void, from: usize)
            -> *mut *mut c_void =
            answers_resolve::via(at(controller), at(out), at(weapon), from).as_c().cast::<*mut c_void>();
        fn paim_locked_answer(controller: *mut c_void, from: usize) -> u8 =
            answers_resolve::locked(at(controller), from);
        fn paim_aim(controller: *mut c_void, first: *mut f32, second: *mut f32, space: *mut c_void,
                    weapon: *mut c_void, transform: *mut c_void, a7: f32, a8: f32, a9: u8, a10: u8, a11: u8,
                    a12: u8, a13: u8) -> u8 =
            aim_apply::aim(&aim_call(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11,
                                     a12, a13));
        fn paim_own_slot() -> c_uint = dots_resolve::own_slot();
        fn paim_own_gun(controller: *const c_void) -> *mut u8 = dots_resolve::own_gun(at(controller)).as_c();
        fn paim_player_answer(controller: *mut c_void, from: usize) -> u8 =
            dots_resolve::player(at(controller), from);
        fn paim_distance_answer(controller: *mut c_void, target_distance: c_int, from: usize) -> f32 =
            dots_resolve::distance(at(controller), target_distance != 0, from);
        fn paim_dot_answer(weapon: *mut c_void, from: usize) -> u8 = dots_resolve::dot(at(weapon), from);
        fn paim_turn_by(a: *const f32, b: *const f32, v: *const f32, out: *mut f32) =
            *floats3(out) = track_compute::turn_by(&floats3_in(a), &floats3_in(b), &floats3_in(v));
        fn paim_track(slot: c_uint, aim: *mut f32) = track_compute::track(slot, floats3(aim));
        fn paim_take(slot: c_uint, aim: *mut f32, steer: *mut u8) -> c_int = {
            let steer = slice_mut(steer, 1);
            aim_read::take(slot, floats3(aim), &mut steer[0])
        };
        fn paim_arm(assist: c_int) -> c_int = flag(session_arm::arm(assist != 0));
        fn paim_restore() = session_restore::restore();
        fn paim_status(out: *mut c_char, cap: usize) -> c_int =
            row_length(out, cap, |row| { status_write::status(row, cap); });
    }
    lua {
        lua_pilot_aim = lua_export::pilot_aim;
        lua_pilot_aim_script = lua_export::pilot_aim_script;
        lua_pilot_aim_status = lua_export::pilot_aim_status;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn ui_thread() -> c_uint = "ui_thread";
        fn native_base() -> Address = "pnat_base";
        fn aim_armed() -> c_int = "paim_armed";
        fn set_aim_armed(on: c_int) = "(void)(paim_armed = on)";
        fn script_fire() -> c_int = "paim_script_fire";
        fn set_script_fire(on: c_int) = "(void)(paim_script_fire = on)";
        fn set_original_aim() = "(void)(paim_original = (pstk_aim_fn)(void *)(X4P(PAIM_MINDLESS_AIM)))";
        fn issued() -> u64 = "stats.issued";
        fn pilot_delay() -> c_uint = "pilot_delay";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn slot_object(i: c_uint) -> Address = "(unsigned char *)pilot_slots[i].object";
        fn ship_given(slot: c_uint, ship: Address) -> c_int = "uitrade_ship_given(slot, ship)";
        fn slot_player(slot: c_uint) -> Address = "(unsigned char *)uirep_slot_player(slot)";
        fn seed(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, actor, stream, ordinal, detail)";
        fn pin_count() -> c_uint = "(unsigned)(sizeof(paim_pins_list) / sizeof(*paim_pins_list))";
        fn pin_holds_c(i: c_uint) -> c_int =
            "hash_ok(X4P(paim_pins_list[i].rva), paim_pins_list[i].size, paim_pins_list[i].sha) != 0";
        fn entry_swap_in_c(i: c_uint) -> c_int =
            "pnat_swap8(paim_entry(i), (void *)(X4P(paim_entries[i].target)), paim_entries[i].ours, 1) != 0";
        fn entry_swap_out_c(i: c_uint) -> c_int =
            "pnat_swap8(paim_entry(i), paim_entries[i].ours, (void *)(X4P(paim_entries[i].target)), 1) != 0";
        fn entry_why(i: c_uint) -> CText = "paim_entries[i].why";
        fn fire_pins_c() -> c_int = "pfire_pins() != 0";
        fn fire_records_c() -> c_int = "pfire_armed && pfire_mode == PFIRE_RECORD";
        fn fire_now_into(now: &mut f64) -> c_int = "pfire_now(now)";
        fn fire_slot_target(slot: c_uint) -> u64 = "pfire_slot_target(slot)";
        fn fire_find(id: u64) -> Address = "(unsigned char *)pfire_find(id)";
        fn fire_leased_c(s: c_uint) -> c_int = "pfire_slots[s].leased != 0";
        fn fire_gun_count(s: c_uint) -> c_uint = "(unsigned)pfire_slots[s].count";
        fn gun_controller(s: c_uint, g: c_uint) -> Address = "(unsigned char *)pfire_slots[s].guns[g].controller";
        fn gun_foreign_c(s: c_uint, g: c_uint) -> c_int = "pfire_slots[s].guns[g].foreign != 0";
        fn gun_object(s: c_uint, g: c_uint) -> Address = "(unsigned char *)pfire_slots[s].guns[g].object";
        fn transform_set_c() -> c_int = "pstk_fn.transform != NULL";
        fn zone_set_c() -> c_int = "pstk_fn.zone != NULL";
        fn zone_of(player: Address) -> Address = "pstk_fn.zone(player)";
        fn identity(t: *mut f32) = "pstk_identity(t)";
        fn transform(object: Address, t: *mut f32, space: Address) = "pstk_fn.transform(object, t, space, 0)";
        fn apply_c(t: *const f32, p: *const f32, out: *mut f32) = "pstk_apply(t, p, out)";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn stock_aim_tick() -> u64 = "pstk_aim_tick";
        fn stock_aim_valid_c() -> c_int = "pstk_aim_valid_replay != 0";
        fn stock_aim_replay_into(p: *mut f32) = "(void)memcpy(p, pstk_aim_replay, 12)";
        fn stock_aim_steer() -> u8 = "pstk_aim_steer_replay";
        fn frame_tick(i: c_uint) -> u64 = "pstk_slot_frames[i].tick";
        fn frame_has_aim_c(i: c_uint) -> c_int = "(pstk_slot_frames[i].r.flags & PSTK_FLAG_AIM) != 0";
        fn frame_aim_into(i: c_uint, p: *mut f32) = "(void)memcpy(p, pstk_slot_frames[i].r.aim, 12)";
        fn frame_steer(i: c_uint) -> u8 = "pstk_slot_frames[i].r.steer";
        fn stock_aim_take_c(aim: *mut f32, steer: *mut u8) -> c_int = "pstk_aim_take(aim, steer)";
        fn stock_focused_c() -> c_int = "pstk_focused() != 0";
        fn count_unfocused() = "(void)InterlockedIncrement64(&pstk_aim_unfocused)";
        fn stock_aim_sample_c(aim: *mut f32, steer: *mut u8) -> c_int = "pstk_aim_sample(aim, steer)";
        fn presentation_open_c() -> c_int = "pres_open != 0";
        fn presentation_slot() -> c_uint = "pres_slot";
        fn presentation_resume_c() -> c_int = "pres_resume() != 0";
        fn presentation_pause() = "(void)pres_pause()";
        fn prediction_present_c() -> c_int = "opred_armed && opred_mode == OPRED_PRESENT";
        fn prediction_others_c() -> c_int = "opred_others != 0";
        fn prediction_enabled_c(i: c_uint) -> c_int = "opred_slots[i].enabled != 0";
        fn prediction_lead(i: c_uint) -> f64 = "opred_slots[i].h_eff";
        fn drawn_steps_of(target: Address) -> f64 = "rahead_steps_of(target)";
        fn note_sample_c(slot: c_uint, aim: *const f32, steer: u8) = "paimp_note_sample(slot, aim, steer)";
        fn present_locked_c(controller: *mut c_void, from: usize, answered: &mut c_int) -> u8 =
            "paimp_locked_answer(controller, from, answered)";
        fn present_restore() = "paimp_restore()";
        fn row_done_c(out: *mut c_char, cap: usize, n: c_int) -> c_int = "srow_done(\"pilot_aim_status\", out, cap, n)";
        fn fire_source() -> c_int = "pnat_fire.source";
        fn set_fire_source(on: c_int) = "(void)(pnat_fire.source = on)";
        fn own_fire_cursor() -> u8 = "pnat_fire.cursor";
        fn fire_straight() -> i64 = "(long long)pnat_fire.straight";
        fn fire_at_cursor() -> i64 = "(long long)pnat_fire.at_cursor";
        fn fire_differs() -> i64 = "(long long)pnat_fire.differs";
        fn count_fire_differs() = "(void)InterlockedIncrement64(&pnat_fire.differs)";
    }
    constants {
        PILOT_SLOTS = SLOTS;
        PFIRE_GUNS = GUNS;
        PAIM_ENTRIES = ENTRIES;
        PAIM_EDGES = EDGES;
        PAIM_EDGE = EDGE;
        PAIM_EPSILON = EPSILON;
        PAIM_LOCK_FRESH = LOCK_FRESH;
        PAIM_FOLD_DOMAIN = FOLD_DOMAIN;
        PAIM_DOT_FAR = DOT_FAR;
        PAIM_STEER_MANUAL = STEER_MANUAL;
        PAIM_STEER_ASSIST = STEER_ASSIST;
        PAIM_PATH_REST = path::REST;
        PAIM_PATH_LOCK = path::LOCK;
        PAIM_PATH_CONE_HIT = path::CONE_HIT;
        PAIM_PATH_CONE_MISS = path::CONE_MISS;
        PAIM_PATH_POINT = path::POINT;
        PAIM_VTABLE_SLOT = data::shoot_controller::proposed::slot::AIM.offset();
        PAIM_MINDLESS_AIM = data::basic_shoot_controller::proposed::function::AIM.rva;
        PAIM_MANUAL = data::player_shoot_controller::proposed::rva::MANUAL_AIM;
        PAIM_MANUAL_SLOT = data::shoot_controller::proposed::slot::MANUAL_AIM.offset();
        PAIM_NOT_MANUAL = data::lib::proposed::rva::RETURN_FALSE_B38C0;
        PAIM_TARGET_SLOT = data::shoot_controller::proposed::slot::TARGET.offset();
        PAIM_NO_TARGET = data::shoot_controller::proposed::rva::NO_TARGET;
        PAIM_TARGET_VIA = data::basic_shoot_controller::proposed::function::TARGET_VIA.rva;
        PAIM_VIA_SLOT = data::shoot_controller::proposed::slot::TARGET_VIA.offset();
        PAIM_TURN_RETURN = data::weapon::proposed::MOVE_TURN_TARGET_RETURN;
        PAIM_LOCK_SLOT = data::shoot_controller::proposed::slot::LOCKED.offset();
        PAIM_ASSIST_MODE = data::options::global::OPTION_AIM_ASSIST_MODE.rva;
        PAIM_ASSIST_OTHER = data::options::global::OPTION_AIM_ASSIST.rva;
        PAIM_DISTANCE = data::component::function::GET_DISTANCE_SQ_TO.rva;
        PAIM_RANGE_SLOT = data::weapon::slot::RANGE.offset();
        PAIM_RANGE_SCALE = data::game_parameters::global::INSTANCE.rva;
        PAIM_PLAYER_AIM = data::player_shoot_controller::proposed::function::AIM.rva;
        PAIM_AIM_POINT = data::component::proposed::function::AIM_POINT_NEAREST.rva;
        PAIM_CLASS_OF = data::r#macro::proposed::function::SHIP_DATA.rva;
        PAIM_MACRO_OF = data::r#macro::function::GET_DESTRUCTIBLE_DEFAULTS.rva;
        PAIM_ASSIST_STATE = data::ffi::proposed::function::GET_AIM_ASSIST_STATE.rva;
        PAIM_CLASS_FLAG = data::macro_ship_data::proposed::AIM_ASSIST;
        PAIM_AIM_TARGETS = data::destructible_definition::proposed::AIM_TARGETS;
        PAIM_LARGE_SLOT = data::component::proposed::slot::LOCK_MIN_DISTANCE_APPLIES.offset();
        PAIM_CONE = data::input_config::proposed::AIM_ASSIST_ANGLE;
        PAIM_MIN_DISTANCE = data::input_config::proposed::AIM_ASSIST_RANGE;
        PAIM_PLAYER_SLOT = data::shoot_controller::proposed::slot::IS_PLAYER.offset();
        PAIM_YES = data::stub::rva::RETURN_TRUE;
        PAIM_REACH_SLOT = data::player_shoot_controller::slot::GET_AIM_RAY_DISTANCE.offset();
        PAIM_TARGET_DISTANCE_SLOT = data::shoot_controller::proposed::slot::TARGET_DISTANCE.offset();
        PAIM_ONE = data::stub::proposed::rva::RETURN_ONE_FLOAT;
        PAIM_DOT_SLOT = data::weapon::slot::DRAWS_AIM_DOT.offset();
        PAIM_DOT_ASKED = data::weapon::function::AIM_INDICATOR_WANTED.rva;
        PAIM_DOT_ASK_RETURN = data::weapon::proposed::AIM_DOT_ASK_RETURN;
        PAIM_DOT_RENDER = data::weapon::rva::DRAW_AIM_INDICATOR_THEN_BASE_AIM_INDICATOR_WANTED_RETURN;
        PAIM_DOT_RENDER2 = data::weapon::rva::DRAW_CHILDREN_AND_AIM_INDICATOR_AIM_INDICATOR_WANTED_RETURN;
        PAIM_DOT_TARGET_RETURN = data::weapon::proposed::AIM_DOT_PLACE_TARGET_RETURN;
        PAIM_DOT_REACH_RETURN = data::weapon::proposed::AIM_DOT_PLACE_REACH_RETURN;
        PAIM_DOT_COLOUR_RETURN = data::weapon::proposed::AIM_DOT_DRAW_COLOUR_RETURN;
        PAIM_HUD_LEAD_RETURN = data::weapon::proposed::LEAD_ON_TARGET_IS_PLAYER_RETURN;
        PFIRE_MINDLESS_VTABLE = data::mindless_shoot_controller::global::VTABLE.rva;
        PFIRE_WEAPON_VTABLE = data::weapon::global::VTABLE.rva;
        PFIRE_CONTROLLER = data::weapon::SHOOT_CONTROLLER;
    }
    layouts {
        type paim_fns = Functions { point: point, class_of: class_of, macro_of: macro_of, distance: distance };
        type paim_lock_state = LockState { controller: controller, tick: tick, locked: locked };
        type paim_track_state = TrackState { tick: tick, slot: slot, target: target, zone: zone, ship: ship, own: own, at: at };
        type paim_edge_row = EdgeRow { tick: tick, slot: slot, gun: gun, off: off, origin: origin, at: at };
    }
    c_includes {
        "players/input/pilot_aim/c_kept.h";
    }
}
