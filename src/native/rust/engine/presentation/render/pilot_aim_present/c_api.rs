//! What the C unit sees of pilot aim present while C code still reads it (tools/dev/rust_shell.py), X4's functions
//! it calls through the table tests fill, and its C neighbours: pilot_aim's rules, pilot_stock's transforms and
//! ray, pilot_fire's guns and time, the slots, join's IKValue walk, render_rng's slot, the kept dot site (c_kept.h).
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::facts::Function;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{
    CONVERGED, DAMPING, DOFS_SEEN_BYTES, Gun, ITERATIONS, JOINTS, Joint, Last, PINS, RAY, SAMPLE_AGE_TICKS,
    STEP, Sample,
};
use super::{
    aim_resolve, dot_compute, joints_compute, joints_read, lua_export, module_arm, sample_compute,
    sample_latch, status_write, table_latch,
};

/// pilot_fire's guns per slot (PFIRE_GUNS).
pub const GUNS: usize = 16;
/// The session's player slots (PILOT_SLOTS).
pub const PILOT_SLOTS: u32 = 8;
/// pilot_aim's steer bit: the player aims by hand (PAIM_STEER_MANUAL).
pub const STEER_MANUAL: u8 = 2;
/// pilot_aim's steer bit: the aim assist is on (PAIM_STEER_ASSIST).
pub const STEER_ASSIST: u8 = 4;
/// The Lua status method's buffer (`char out[2048]`).
pub const STATUS_BYTES: usize = 2048;

/// C's paimp_value_fn: X4's IKValue value (this) -> the joint's value.
pub type ValueFn = Option<extern "C" fn(Opaque) -> f32>;
/// Tests: this client's own slot.
pub type OwnOverride = Option<extern "C" fn() -> c_uint>;
/// Tests: a gun's joints (C's `int (*)(paimp_gun *)`).
pub type CollectOverride = Option<extern "C" fn(*mut Gun) -> c_int>;

/// X4's functions the module calls (C's paimp_fns): filled at arming, or by a test.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// (gun, out): the muzzle frame in the gun's frame (0x81cb80).
    pub muzzle: Option<extern "C" fn(Opaque, *mut f32) -> *mut f32>,
    /// (gun, out, target, space): X4's lead of the gun on the target (0x815330).
    pub lead: Option<extern "C" fn(Opaque, *mut f32, Opaque, Opaque) -> *mut f32>,
    /// (gun, out point, space): the dot's place (0x81d700).
    pub place: Option<extern "C" fn(Opaque, *mut f32, Opaque)>,
    /// (object, out, time, space, flag): GetTransformRelativeTo (0x3db8a0).
    pub gtr: Option<extern "C" fn(Opaque, *mut f32, f64, Opaque, u8)>,
}

impl Functions {
    /// None filled.
    pub const NONE: Functions = Functions { muzzle: None, lead: None, place: None, gtr: None };

    /// The image's muzzle function.
    pub fn image_muzzle(function: &Function) -> Option<extern "C" fn(Opaque, *mut f32) -> *mut f32> {
        Some(function.as_c_fn())
    }

    /// The image's lead function.
    pub fn image_lead(
        function: &Function,
    ) -> Option<extern "C" fn(Opaque, *mut f32, Opaque, Opaque) -> *mut f32> {
        Some(function.as_c_fn())
    }

    /// The image's dot place.
    pub fn image_place(function: &Function) -> Option<extern "C" fn(Opaque, *mut f32, Opaque)> {
        Some(function.as_c_fn())
    }

    /// The image's GetTransformRelativeTo.
    pub fn image_gtr(function: &Function) -> Option<extern "C" fn(Opaque, *mut f32, f64, Opaque, u8)> {
        Some(function.as_c_fn())
    }
}

/// A 16-byte aligned float buffer X4's code writes (C's `_Alignas(16) float p[4]`).
#[repr(C, align(16))]
struct Aligned4([f32; 4]);

/// A 16-byte aligned frame X4's code writes (C's `_Alignas(16) float t[16]`).
#[repr(C, align(16))]
struct Aligned16([f32; 16]);

/// An address as C's `void *`.
fn opaque(address: Address) -> Opaque {
    Opaque::of_value(address.value())
}

/// X4's value thunk in the running image (paimp_value_original at arming).
pub fn image_value_original(thunk: Address) -> ValueFn {
    thunk.as_c_fn()
}

/// X4's own IKValue value of `this` (paimp_value_original).
pub fn value_original(this: Address) -> f32 {
    STATE.value_original.get().expect("paimp_value_original")(opaque(this))
}

/// The muzzle frame of `gun` into `m`; false no function or no answer (C's `!paimp_fn.muzzle || !muzzle(..)`).
pub fn muzzle(gun: Address, m: &mut [f32; 16]) -> bool {
    match STATE.functions.get().muzzle {
        Some(muzzle) => !muzzle(opaque(gun), m.as_mut_ptr()).is_null(),
        None => false,
    }
}

/// X4's lead point of `gun` on `target` in `space` (an aligned zeroed buffer); None no function or no answer.
pub fn lead(gun: Address, target: Address, space: Opaque) -> Option<[f32; 4]> {
    let lead = STATE.functions.get().lead?;
    let mut point = Aligned4([0.0; 4]);
    if lead(opaque(gun), point.0.as_mut_ptr(), opaque(target), space).is_null() {
        return None;
    }
    Some(point.0)
}

/// X4's dot place into C's `out` (paimp_fn.place; called unchecked as C).
fn place_into(gun: Opaque, out: *mut f32, space: Opaque) {
    STATE.functions.get().place.expect("paimp_fn.place")(gun, out, space);
}

/// GetTransformRelativeTo of `gun` at `now` in `space` onto the identity (paimp_fn.gtr; checked by the caller).
pub fn gtr(gun: Address, now: f64, space: Opaque) -> [f32; 16] {
    let mut frame = Aligned16([0.0; 16]);
    identity(frame.0.as_mut_ptr());
    STATE.functions.get().gtr.expect("paimp_fn.gtr")(opaque(gun), frame.0.as_mut_ptr(), now, space, 0);
    frame.0
}

/// GetTransformRelativeTo is known (C's `paimp_fn.gtr` test).
pub fn has_gtr() -> bool {
    STATE.functions.get().gtr.is_some()
}

/// pilot_stock's transform of `object` in `space` onto the identity (pstk_identity, pstk_fn.transform(.., 0)).
pub fn transform(object: Address, space: Opaque) -> [f32; 16] {
    let mut frame = Aligned16([0.0; 16]);
    identity(frame.0.as_mut_ptr());
    stock_transform(object, frame.0.as_mut_ptr(), space);
    frame.0
}

/// pilot_stock's ray through the cursor for `player` in `ship`'s frame (an aligned zeroed buffer).
pub fn stock_ray(player: Address, ship: Address) -> [f32; 4] {
    let mut p = Aligned4([0.0; 4]);
    stock_ray_into(player, p.0.as_mut_ptr(), ship);
    p.0
}

/// pstk_apply(t, p, q) with q zeroed (C's `float q[4] = {0}`): the point in the frame.
pub fn apply(t: &[f32; 16], p: &[f32; 3]) -> [f32; 3] {
    let mut q = [0.0f32; 4];
    stock_apply(t.as_ptr(), p.as_ptr(), q.as_mut_ptr());
    [q[0], q[1], q[2]]
}

/// pilot_stock's cursor ray is known (pstk_fn.ray).
pub fn stock_has_ray() -> bool {
    is(stock_ray_set())
}

/// pilot_stock's transform is known (pstk_fn.transform).
pub fn stock_has_transform() -> bool {
    is(stock_transform_set())
}

/// pilot_stock's zone of a player is known (pstk_fn.zone).
pub fn stock_has_zone() -> bool {
    is(stock_zone_set())
}

/// pilot_aim's dot product of three floats (paim_dot: its order of additions).
pub fn dot(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    paim_dot(a.as_ptr(), b.as_ptr())
}

/// pilot_aim's cone test on the point `q` (paim_cone).
pub fn cone(
    slot: u32,
    q: &[f32; 3],
    target: Address,
    gun: Address,
    space: Opaque,
    cone: f32,
    cosine: &mut f32,
) -> bool {
    is(paim_cone(slot, q.as_ptr(), target, gun, space, cone, cosine))
}

/// pilot_aim's lock configuration (paim_config).
pub fn config(cone: &mut f32, min_distance: &mut f32) -> bool {
    is(paim_config(cone, min_distance))
}

/// pilot_aim's lock rule (paim_lock_ok).
pub fn lock_ok(target: Address, gun: Address, min_distance: f32) -> bool {
    is(paim_lock_ok(target, gun, min_distance))
}

/// pilot_aim's aim assist target of `gun` (paim_assist_target; `ranged`: in the gun's range).
pub fn assist_target(slot: u32, gun: Address, ranged: bool) -> Address {
    paim_assist_target(slot, gun, flag(ranged))
}

/// pilot_aim's quiet switch: its rules move no simulation counter while set (paim_quiet).
pub fn set_quiet(on: bool) {
    set_paim_quiet(flag(on));
}

/// pilot_fire's gun `i` of `slot`: its object and whether it is another player's.
pub fn fire_gun(slot: u32, i: u32) -> (Address, bool) {
    (fire_gun_object(slot, i), fire_gun_foreign(slot, i) != 0)
}

/// pilot_fire's frame time (pfire_now).
pub fn fire_now(now: &mut f64) -> bool {
    is(fire_now_into(now))
}

/// The value slot swapped to ours (`on`) or back to X4's thunk, compare-and-swap (C's pnat_swap8 calls).
pub fn swap_value_slot(slot: Address, on: bool) -> bool {
    is(swap8_value_slot(slot, flag(on)))
}

/// The dot's call retargeted to our stub (`on`) or back (the kept C paimp_dot_site).
pub fn dot_site(on: bool) -> bool {
    is(dot_site_c(flag(on)))
}

/// The pinned row `i` holds X4's bytes (C's hash_ok over paimp_pins_list in types.h).
pub fn pin_holds(i: usize) -> bool {
    is(pin_row_holds(i as c_uint))
}

/// GetTransformRelativeTo's first 0x40 bytes as gate_sweep pins them (C's hash_ok with GSW_GTR_SHA).
pub fn gtr_pin_holds() -> bool {
    is(gtr_pin_row_holds())
}

/// Gun `g` of the table through a test's collect override: Some(answer) when one is set (C passes the entry).
pub fn collect_by_override(g: usize) -> Option<bool> {
    let collect = STATE.collect_override.get()?;
    let entry = STATE.guns.as_ptr().cast::<Gun>().wrapping_add(g);
    Some(is(collect(entry)))
}

/// The table index of a C pointer into paimp_guns (tests pass `&paimp_guns[i]`; nothing else reaches here).
fn gun_index(g: *mut Gun) -> usize {
    let base = STATE.guns.as_ptr().cast::<Gun>() as usize;
    let at = g as usize;
    assert!(at >= base && (at - base).is_multiple_of(size_of::<Gun>()), "paimp_gun outside paimp_guns");
    let index = (at - base) / size_of::<Gun>();
    assert!(index < GUNS, "paimp_gun outside paimp_guns");
    index
}

/// The Lua status method's text: `out[0] = 0`, the row, srow_done; the length cut to the buffer (C's clamp).
pub fn status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = row_length(pointer, STATUS_BYTES, status_write::status);
    let n = srow_done(CText::of(c"pilot_aim_present_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n.min(STATUS_BYTES as c_int - 1)).unwrap_or(0)
}

x4::c_api! {
    module "presentation/render/pilot_aim_present" prefix x4paimp;
    state {
        paimp_fn: Functions = STATE.functions;
        paimp_guns: [Gun; 16] = STATE.guns;
        paimp_gun_count: c_uint = STATE.gun_count;
        paimp_active: Volatile<c_int> = STATE.active;
        paimp_armed: c_int = STATE.armed;
        paimp_why: CText = STATE.why;
        paimp_value_original: Option<extern "C" fn(Opaque) -> f32> = STATE.value_original;
        paimp_sample: Sample = STATE.sample;
        paimp_refreshed: u64 = STATE.refreshed;
        paimp_shown: u64 = STATE.shown;
        paimp_clamped: u64 = STATE.clamped;
        paimp_dots: u64 = STATE.dots;
        paimp_dots_refused: u64 = STATE.dots_refused;
        paimp_dot_sum: f64 = STATE.dot_sum;
        paimp_dot_max: f64 = STATE.dot_max;
        paimp_last: Last = STATE.last;
        paimp_dofs_seen: [c_char; 160] = STATE.dofs_seen;
        paimp_own_override: Option<extern "C" fn() -> c_uint> = STATE.own_override;
        paimp_collect_override: Option<extern "C" fn(*mut Gun) -> c_int> = STATE.collect_override;
    }
    functions {
        fn paimp_note_sample(slot: c_uint, aim: *const f32, steer: u8) = {
            let aim = refer_slice(aim, 3);
            sample_latch::note_sample(slot, [aim[0], aim[1], aim[2]], steer)
        };
        fn paimp_fresh() -> c_int = flag(sample_latch::fresh());
        fn paimp_refresh(slot: c_uint) = sample_compute::refresh(slot);
        fn paimp_aim_now(slot: c_uint, gun: Address, space: Opaque, point: *mut f32, locked: *mut c_int) -> c_int = {
            assert!(!locked.is_null(), "paimp_aim_now locked");
            let mut is_locked = false;
            let aiming = if point.is_null() {
                aim_resolve::aim_now(slot, gun, space, None, &mut is_locked)
            } else {
                let out = slice_mut(point, 3);
                let mut at = [out[0], out[1], out[2]];
                let aiming = aim_resolve::aim_now(slot, gun, space, Some(&mut at), &mut is_locked);
                out.copy_from_slice(&at);
                aiming
            };
            put(locked, flag(is_locked));
            flag(aiming)
        };
        fn paimp_locked_answer(controller: Opaque, from: usize, answered: *mut c_int) -> u8 = {
            assert!(!answered.is_null(), "paimp_locked_answer answered");
            let mut was = false;
            let answer = aim_resolve::locked_answer(controller, from, &mut was);
            put(answered, flag(was));
            answer
        };
        fn paimp_value_answer(this: Opaque) -> f32 = joints_read::value_answer(Address::new(this.value()));
        #[hook] fn paimp_value_get(this: Opaque) -> f32 = joints_read::value_answer(Address::new(this.value()));
        #[hook] fn paimp_collect_one(ctx: *mut c_void, group: u16, joint: u16, at: Address) = {
            let _ = ctx;
            joints_read::collect_one(group, joint, at)
        };
        fn paimp_fk(g: *mut Gun, v: *const f32, m: *mut f32) -> c_int = {
            let index = gun_index(g);
            let count = (STATE.guns.at(index).count as usize).min(JOINTS);
            let mut values = [0.0f32; JOINTS];
            values[..count].copy_from_slice(refer_slice(v, count));
            let mut frame = [0.0f32; 16];
            let ok = joints_compute::fk(index, &values, &mut frame);
            slice_mut(m, 16).copy_from_slice(&frame);
            flag(ok)
        };
        fn paimp_residual(m: *const f32, aim: *const f32, r: *mut f32) -> c_int = {
            let frame: [f32; 16] = core::array::from_fn(|i| refer_slice(m, 16)[i]);
            let at: [f32; 3] = core::array::from_fn(|i| refer_slice(aim, 3)[i]);
            let out = slice_mut(r, 2);
            let mut residual = [out[0], out[1]];
            let ok = joints_compute::residual(&frame, &at, &mut residual);
            out.copy_from_slice(&residual);
            flag(ok)
        };
        fn paimp_ik(g: *mut Gun, aim: *const f32) -> c_int = {
            let at: [f32; 3] = core::array::from_fn(|i| refer_slice(aim, 3)[i]);
            flag(joints_compute::ik(gun_index(g), &at))
        };
        fn paimp_enter() -> c_int = flag(table_latch::enter());
        fn paimp_leave(entered: c_int) = table_latch::leave(is(entered));
        #[hook] fn paimp_dot(gun: Opaque, out: *mut f32, space: Opaque) = {
            place_into(gun, out, space);
            if !out.is_null() {
                let at = slice_mut(out, 3);
                let mut point = [at[0], at[1], at[2]];
                if dot_compute::carry(Address::new(gun.value()), &mut point, space) {
                    at.copy_from_slice(&point);
                }
            }
        };
        fn paimp_restore() = module_arm::restore();
        fn paimp_status(out: *mut c_char, capacity: usize) -> c_int = row_length(out, capacity, status_write::status);
    }
    lua {
        lua_pilot_aim_present = lua_export::pilot_aim_present;
        lua_pilot_aim_present_status = lua_export::pilot_aim_present_status;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn paim_own_slot() -> c_uint = "paim_own_slot()";
        fn paim_script_on() -> c_int = "paim_script_on";
        fn paim_armed() -> c_int = "paim_armed";
        fn set_paim_quiet(on: c_int) = "(void)(paim_quiet = on)";
        fn paim_dot(a: *const f32, b: *const f32) -> f32 = "paim_dot(a, b)";
        fn paim_config(cone: &mut f32, min_distance: &mut f32) -> c_int = "paim_config(cone, min_distance)";
        fn paim_cone(
            slot: c_uint, q: *const f32, target: Address, gun: Address, space: Opaque, cone: f32, cosine: &mut f32
        ) -> c_int = "paim_cone(slot, q, target, gun, space, cone, cosine)";
        fn paim_lock_ok(target: Address, gun: Address, min_distance: f32) -> c_int =
            "paim_lock_ok(target, gun, min_distance)";
        fn paim_assist_target(slot: c_uint, gun: Address, ranged: c_int) -> Address =
            "paim_assist_target(slot, gun, ranged)";
        fn own_gun(controller: Opaque) -> Address = "paim_own_gun(controller)";
        fn slot_ship(slot: c_uint) -> Address = "(slot >= 1 && slot <= PILOT_SLOTS ? pilot_slots[slot - 1].object : NULL)";
        fn slot_player(slot: c_uint) -> Address = "(unsigned char *)uirep_slot_player(slot)";
        fn stock_ray_set() -> c_int = "(pstk_fn.ray != NULL)";
        fn stock_transform_set() -> c_int = "(pstk_fn.transform != NULL)";
        fn stock_zone_set() -> c_int = "(pstk_fn.zone != NULL)";
        fn stock_ray_into(player: Address, p: *mut f32, ship: Address) = "pstk_fn.ray(player, p, ship, 0)";
        fn stock_transform(object: Address, t: *mut f32, space: Opaque) = "pstk_fn.transform(object, t, space, 0)";
        fn player_zone(player: Address) -> Opaque = "pstk_fn.zone(player)";
        fn identity(t: *mut f32) = "pstk_identity(t)";
        fn stock_apply(t: *const f32, p: *const f32, out: *mut f32) = "pstk_apply(t, p, out)";
        fn pstk_focused() -> c_int = "pstk_focused()";
        fn fire_leased(slot: c_uint) -> c_uint = "pfire_slots[slot - 1].leased";
        fn fire_count(slot: c_uint) -> c_uint = "pfire_slots[slot - 1].count";
        fn fire_gun_object(slot: c_uint, i: c_uint) -> Address = "pfire_slots[slot - 1].guns[i].object";
        fn fire_gun_foreign(slot: c_uint, i: c_uint) -> c_int = "pfire_slots[slot - 1].guns[i].foreign";
        fn fire_now_into(now: &mut f64) -> c_int = "pfire_now(now)";
        fn render_in_slot() -> c_long = "InterlockedCompareExchange(&render_rng_in_slot, 0, 0)";
        fn ui_thread() -> u32 = "ui_thread";
        fn stats_issued() -> u64 = "stats.issued";
        fn ikv_walk(gun: Address) -> c_int = "join_ikv_walk(gun, paimp_collect_one, NULL)";
        fn pin_row_holds(i: c_uint) -> c_int =
            "hash_ok(X4P(paimp_pins_list[i].rva), paimp_pins_list[i].size, paimp_pins_list[i].sha)";
        fn gtr_pin_row_holds() -> c_int = "hash_ok(X4P(PAIMP_GTR), 0x40u, GSW_GTR_SHA)";
        fn swap8_value_slot(slot: Address, on: c_int) -> c_int =
            "pnat_swap8(slot, on ? (void *)(X4P(PAIMP_VALUE_THUNK)) : (void *)paimp_value_get, on ? (void *)paimp_value_get : (void *)(X4P(PAIMP_VALUE_THUNK)), 1)";
        fn dot_installed() -> c_int = "paimp_dot_installed";
        fn dot_site_c(on: c_int) -> c_int = "paimp_dot_site(on)";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        PAIMP_JOINTS = JOINTS;
        PAIMP_SAMPLE_AGE = SAMPLE_AGE_TICKS;
        PAIMP_ITERATIONS = ITERATIONS;
        PAIMP_STEP = STEP;
        PAIMP_DAMPING = DAMPING;
        PAIMP_CONVERGED = CONVERGED;
        PAIMP_RAY = RAY;
        PFIRE_GUNS = GUNS;
        PILOT_SLOTS = PILOT_SLOTS;
        PAIM_STEER_MANUAL = STEER_MANUAL;
        PAIM_STEER_ASSIST = STEER_ASSIST;
        PAIMP_VALUE_VTABLE = x4::data::ik_value::global::VTABLE.rva;
        PAIMP_VALUE_SLOT = x4::data::ik_value::proposed::slot::VALUE.offset();
        PAIMP_VALUE_THUNK = x4::data::ik_value::proposed::rva::GET_THUNK;
        PAIMP_VALUE_AT = x4::data::ik_joint::proposed::VALUE_BASE;
        PAIMP_VBT_OFFSET = x4::data::ik_value::global::VBTABLE_OFFSET.rva;
        PAIMP_MUZZLE = x4::data::weapon::function::GET_LAUNCH_TRANSFORM.rva;
        PAIMP_LEAD = x4::data::weapon::proposed::function::LEAD_ON_TARGET.rva;
        PAIMP_DOT_PLACE = x4::data::weapon::proposed::function::AIM_DOT_PLACE.rva;
        PAIMP_GTR = x4::data::component::function::TRANSFORM_RELATIVE_TO.rva;
        PAIMP_STATE_RETURN = x4::data::ffi::proposed::GET_AIM_ASSIST_STATE_LOCK_RETURN;
        PAIMP_DEF = x4::data::component::DEFINITION;
        PAIMP_CHAINS = x4::data::component_definition::proposed::IK_CHAINS;
        PAIMP_DOFS = x4::data::ik_joint_definition::proposed::DOFS;
        PAIMP_NO_CHAINS = x4::data::component_definition::global::IK_EMPTY_CHAINS.rva;
        PAIMP_NO_DOFS = x4::data::ik_joint_definition::global::EMPTY_DOFS.rva;
    }
    layouts {
        type paimp_joint = Joint { at: at, value: value, sim: sim, lo: lo, hi: hi, type: r#type };
        type paimp_gun = Gun { gun: gun, count: count, shown: shown, locked: locked, j: j };
        type paimp_fns = Functions { muzzle: muzzle, lead: lead, place: place, gtr: gtr };
        type paimp_sample_record = Sample {
            tick: tick, point: point, now: now, ray: ray, steer: steer, valid: valid, ray_ok: ray_ok
        };
        type paimp_last_record = Last { tick: tick, count: count, locked: locked, shown: shown, sim: sim };
    }
    c_includes {
        "presentation/render/pilot_aim_present/c_kept.h";
    }
}

/// The dofs text's capacity matches C's (a compile-time check of the state's array).
const _: () = assert!(DOFS_SEEN_BYTES == 160 && PINS == 6 && GUNS == 16);
