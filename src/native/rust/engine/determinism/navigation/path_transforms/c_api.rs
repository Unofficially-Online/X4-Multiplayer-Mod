//! What the C unit sees of path transforms while C code still reads it (tools/dev/rust_shell.py), the hooks X4
//! calls through the stubs, and the calls into X4 with raw pointers.
use core::ffi::c_void;

use crate::win_ffi::c_long;
use x4::c::{Volatile, c_char, c_int, c_uint, flag};
use x4::data::{
    class_id, component, navigation_agent, navigation_controller, pathing_manager, positional, thread_state,
};
use x4::hook::Code;
use x4::{Address, Row};

use super::calls_resolve::{
    call_from_x4, call_from_x4_common_ancestor, call_from_x4_frame, call_from_x4_part_pose,
    call_from_x4_space_box, call_from_x4_walk_obj, call_resolve,
};
use super::gates_count::{gate_find, gate_note, gates_sweep};
use super::original_view_write::{original_write, overlaps};
use super::sites_arm::{
    arm, avoid_walk_state, check, dock_rows_arm, owned, pinned, restore, site_state, window_set,
};
use super::state::STATE;
use super::status_write::{REF_TEXT, ref_text, row_find, row_text_write, status_write};
use super::transforms_compose::{Context, NativeFn, is_on};
use super::types::{
    AVOID_WALK_BYTES, AVOID_WALKS, CLASS_SECTOR, COMMON_ANCESTOR_RVA, Call, DEPTH, GATE_FORGET, GATES,
    GateCells, Matrix, Mode, Motion, Outcome, PART_POSE_RVA, PART_STATIC_POSE_OFF, PortableRef, REFCOUNT_OFF,
    REFSTATE_OFF, RING, ROWS_PER_TICK, RowCells, SITE_AVOID, SITE_COMMON_ANCESTOR, SITE_DOCK, SITE_FORMATION,
    SITE_PART_POSE, SITE_ROUTE, SITE_SPACE_BOX, SITE_TARGET_POINT, SITE_WALK_END_VEL, SITE_WALK_OBJ,
    SITE_WALK_VEL, SITES, SPACE_BOX_OFF, SPACE_BOX_RVA, STOP_REASON, WALK_OBJ_RVA,
};
use super::{chains_read, lua_export};
use crate::determinism::navigation::left_leader;

/// X4's hierarchy transform: (a, out[16], b, flag) -> result (C's ptf_hier_fn).
pub type HierFn = extern "C" fn(*mut c_void, *mut f32, *mut c_void, u64) -> *mut c_void;
/// X4's frame transform + velocity (`0x3df3f0`): (a, out[16], vel[8], b, flag, include_vel) (C's ptf_frame_fn).
pub type FrameFn = extern "C" fn(*mut c_void, *mut f32, *mut f32, *mut c_void, u8, u8);
/// X4's Space::ContainsPoint (`0x83b850`) / Box::Contains: (space_or_box, pos) -> bool byte (C's ptf_contains_fn).
pub type ContainsFn = extern "C" fn(*mut c_void, *const f32) -> i8;
/// X4's Component::GetPartLocalTransform (`0x74ccb0`): (comp, part) -> matrix ptr (C's ptf_part_pose_fn).
pub type PartPoseFn = extern "C" fn(*mut c_void, *const c_void) -> *const c_void;
/// X4's WalkToNextObject (`0xf231e0`): (comp, out, inc_self, stop_at) -> out (C's ptf_walk_obj_fn).
pub type WalkObjFn = extern "C" fn(*mut c_void, *mut *mut c_void, u8, *mut c_void) -> *mut *mut c_void;
/// X4's FindCommonAncestor (`0x3d8f90`): (a, out, b, inc_a, inc_b, stop_at) -> out (C's ptf_common_ancestor_fn).
pub type CommonAncestorFn =
    extern "C" fn(*mut c_void, *mut *mut c_void, *mut c_void, u8, u8, *mut c_void) -> *mut *mut c_void;
/// X4's GetTransformRelativeTo: (a, m[16], time, b, flag) (C's ptf_gtr_fn).
pub type GtrFn = extern "C" fn(*mut c_void, *mut f32, f64, *mut c_void, u8);
/// X4's live twin of FrameTransform (`0x3dc690`): (a, m[16], vel[8], time, b, flag, include_vel) (C's
/// ptf_live_motion_fn).
pub type LiveMotionFn = extern "C" fn(*mut c_void, *mut f32, *mut f32, f64, *mut c_void, u8, u8);
/// X4's pathing hierarchy walk: (m[16], velocity, &from, &to) (C's ptf_walk_fn).
pub type WalkFn = extern "C" fn(*mut f32, *mut c_void, *mut *mut c_void, *mut *mut c_void);
/// A test's stand-in for the hierarchy transform (None in the game).
pub type HierNative = Option<HierFn>;
/// A test's stand-in for GetTransformRelativeTo (None in the game).
pub type GtrNative = Option<GtrFn>;
/// A test's stand-in for the pathing walk (None in the game).
pub type WalkNative = Option<WalkFn>;
/// A test's bank index (C's `const uint32_t *`), NULL in the game.
pub type BankPointer = *const u32;
/// No test bank.
pub const NO_BANK: BankPointer = core::ptr::null();
/// The pinned argument setups and pass-time accesses (C's ptf_pins).
pub const PINS: usize = 24;

/// X4's call (or the test's) on the call's arguments: its result.
pub fn hier_call(native: HierFn, call: &Call) -> Address {
    let result = native(call.a.as_c().cast(), call.out.as_c().cast(), call.b.as_c().cast(), call.flag);
    Address::new(result as usize)
}

/// X4's 6-arg FrameTransform (`0x3df3f0`) on the call's original arguments.
pub fn frame_call(native: FrameFn, call: &Call, vel: Address, include_vel: u8) {
    native(
        call.a.as_c().cast(),
        call.out.as_c().cast(),
        vel.as_c().cast(),
        call.b.as_c().cast(),
        call.flag as u8,
        include_vel,
    );
}

/// GetTransformRelativeTo of `a` in `b`'s frame at `time` into `m` with `flag=0`.
pub fn gtr_call(gtr: GtrFn, a: Address, m: &mut Matrix, time: f64, b: Address) {
    gtr(a.as_c().cast(), m.as_mut_ptr(), time, b.as_c().cast(), 0);
}

/// GetTransformRelativeTo of `a` in `b`'s frame at `time` into `m` with explicit `flag`.
pub fn gtr_call_flag(gtr: GtrFn, a: Address, m: &mut Matrix, time: f64, b: Address, flag_arg: u8) {
    gtr(a.as_c().cast(), m.as_mut_ptr(), time, b.as_c().cast(), flag_arg);
}

/// X4's live transform and velocity (`0x3dc690`) of `a` in `b`'s frame at `time`: every link's pose and motion is
/// put onto what `m` and `motion` hold.
pub fn live_motion_call(
    a: Address,
    m: &mut Matrix,
    motion: &mut Motion,
    time: f64,
    b: Address,
    include_vel: u8,
) {
    let live = x4::image::address(component::function::GET_TRANSFORM_AND_VELOCITY_RELATIVE_TO.rva)
        .as_c_fn::<LiveMotionFn>()
        .expect("GetTransformAndVelocityRelativeTo");
    live(a.as_c().cast(), m.as_mut_ptr(), motion.0.as_mut_ptr(), time, b.as_c().cast(), 0, include_vel);
}

/// X4's Space::ContainsPoint_ViewCache (`0x83b850`) on raw addresses.
pub fn contains_call(func: ContainsFn, space: Address, pos: Address) -> i8 {
    func(space.as_c().cast(), pos.as_c().cast())
}

/// Space bounding box `Contains` vtable call with a stack-aligned local point.
pub fn contains_local(func: ContainsFn, box_addr: Address, local: &[f32; 4]) -> i8 {
    func(box_addr.as_c().cast(), local.as_ptr())
}

/// X4's Component::GetPartLocalTransform (`0x74ccb0`).
pub fn part_pose_call(func: PartPoseFn, comp: Address, part: Address) -> Address {
    Address::new(func(comp.as_c().cast(), part.as_c().cast()) as usize)
}

/// X4's WalkToNextObject_ViewCache (`0xf231e0`).
pub fn walk_obj_call(
    func: WalkObjFn,
    comp: Address,
    out: Address,
    inc_self: u8,
    stop_at: Address,
) -> Address {
    Address::new(func(comp.as_c().cast(), out.as_c().cast(), inc_self, stop_at.as_c().cast()) as usize)
}

/// X4's FindCommonAncestor_ViewCache (`0x3d8f90`).
pub fn common_ancestor_call(
    func: CommonAncestorFn,
    a: Address,
    out: Address,
    b: Address,
    inc_a: u8,
    inc_b: u8,
    stop_at: Address,
) -> Address {
    Address::new(func(
        a.as_c().cast(),
        out.as_c().cast(),
        b.as_c().cast(),
        inc_a,
        inc_b,
        stop_at.as_c().cast(),
    ) as usize)
}

/// X4's pathing walk (or the test's) from `a` up to `b`, composing into `m`.
pub fn walk_call(walk: WalkFn, m: &mut Matrix, a: Address, b: Address) {
    let mut from: *mut c_void = a.as_c().cast();
    let mut to: *mut c_void = b.as_c().cast();
    walk(m.as_mut_ptr(), core::ptr::null_mut(), &mut from, &mut to);
}

/// The pathing walk: the test's stand-in, else X4's.
pub fn walk_function() -> WalkFn {
    STATE.tests.walk_native.get().unwrap_or_else(|| {
        x4::image::address(navigation_agent::proposed::function::PATHING_HIERARCHY_WALK.rva)
            .as_c_fn::<WalkFn>()
            .expect("the pathing walk")
    })
}

/// The hierarchy transform: the test's stand-in, else X4's.
pub fn hier_function() -> HierFn {
    STATE.tests.hier_native.get().unwrap_or_else(|| {
        x4::image::address(component::proposed::function::GET_WORLD_TRANSFORM.rva)
            .as_c_fn::<HierFn>()
            .expect("the hierarchy transform")
    })
}

/// X4's 6-arg FrameTransform (`0x3df3f0`).
pub fn frame_function() -> FrameFn {
    x4::image::address(component::proposed::function::FRAME_TRANSFORM.rva)
        .as_c_fn::<FrameFn>()
        .expect("FrameTransform")
}

/// X4's Space::ContainsPoint_ViewCache (`0x83b850`).
pub fn space_box_function() -> ContainsFn {
    x4::image::address(SPACE_BOX_RVA).as_c_fn::<ContainsFn>().expect("Space::ContainsPoint_ViewCache")
}

/// X4's Component::GetPartLocalTransform (`0x74ccb0`).
pub fn part_pose_function() -> PartPoseFn {
    x4::image::address(PART_POSE_RVA).as_c_fn::<PartPoseFn>().expect("Component::GetPartLocalTransform")
}

/// X4's WalkToNextObject_ViewCache (`0xf231e0`).
pub fn walk_obj_function() -> WalkObjFn {
    x4::image::address(WALK_OBJ_RVA).as_c_fn::<WalkObjFn>().expect("WalkToNextObject_ViewCache")
}

/// X4's FindCommonAncestor_ViewCache (`0x3d8f90`).
pub fn common_ancestor_function() -> CommonAncestorFn {
    x4::image::address(COMMON_ANCESTOR_RVA)
        .as_c_fn::<CommonAncestorFn>()
        .expect("FindCommonAncestor_ViewCache")
}

/// GetTransformRelativeTo: the test's stand-in, else X4's.
pub fn gtr_function() -> GtrFn {
    STATE.tests.gtr_native.get().unwrap_or_else(|| {
        x4::image::address(component::function::TRANSFORM_RELATIVE_TO.rva)
            .as_c_fn::<GtrFn>()
            .expect("GetTransformRelativeTo")
    })
}

/// X4's IsClass answer for `link` (the entry read by `Component::is_class_fn`), called as C calls it.
pub fn is_class_call(is_class: x4::call::IsClassByte, link: Address, class_id: u32) -> u8 {
    is_class(link.as_c().cast(), class_id as c_int)
}

/// The test's published bank index, None in the game.
pub fn test_bank() -> Option<u32> {
    x4::c::Word::from_c(STATE.tests.bank.get().cast_mut()).map(x4::c::Word::get)
}

/// The test's pathing read bank, None in the game.
pub fn test_read_bank() -> Option<u32> {
    x4::c::Word::from_c(STATE.tests.read_bank.get().cast_mut()).map(x4::c::Word::get)
}

/// World identity's class "none".
pub fn world_key_none() -> u32 {
    world_key_none_c()
}

/// The portable key of a runtime ID (world_identity.h); writes the class.
pub fn world_identity_key(runtime: u64, klass: &mut u32) -> u64 {
    world_identity_key_c(runtime, klass)
}

/// pilot_slots' canonical form of a controller vtable.
pub fn canonical_vtable(vtable: usize) -> usize {
    canonical_vtable_c(vtable)
}

/// The Agent whose update this thread runs (agent.h), NULL none.
pub fn agent_current() -> Address {
    agent_current_c()
}

/// The steering model whose update this thread runs (flight.h), NULL none.
pub fn flight_current_model() -> Address {
    flight_current_model_c()
}

/// The steering update's slot record (flight.h), NULL none.
pub fn flight_current_slot() -> Address {
    flight_current_slot_c()
}

/// This thread's depth inside dock sites' walks (C's thread-local the tests read).
pub fn dock_depth() -> u32 {
    dock_depth_c()
}

/// Set this thread's depth inside dock sites' walks.
pub fn dock_depth_set(depth: u32) {
    let _ = dock_depth_set_c(depth);
}

/// This thread's pathing class (core/gate.c).
pub fn thread_class() -> u32 {
    thread_class_c()
}

/// The pathing class of a joined pass's job.
pub fn pass_class() -> u32 {
    pass_class_c()
}

/// The serial pathing join is installed.
pub fn path_installed() -> bool {
    path_installed_c() != 0
}

/// The pathing options.
pub fn path_options() -> u32 {
    path_options_c()
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// view_points' 4-byte compare-and-swap of X4's code at `rva` (outside the patch registry).
pub fn view_cas_bytes(rva: u32, expected: &[u8; 4], value: &[u8; 4]) -> bool {
    view_cas_bytes_c(rva, expected, value) != 0
}

/// view_points' compare-and-swap of an inline walk hop patch of `n` bytes at `rva`.
pub fn view_cas_bytes_avoid_walk(
    rva: u32,
    expected: &[u8; AVOID_WALK_BYTES],
    value: &[u8; AVOID_WALK_BYTES],
    n: u32,
) -> bool {
    view_cas_bytes_avoid_walk_c(rva, expected, value, n) != 0
}

/// The pathing walk's pin.
pub fn walk_pinned() -> bool {
    walk_pinned_c() != 0
}

/// The live transform and velocity is X4's studied one.
pub fn live_motion_pinned() -> bool {
    live_motion_pinned_c() != 0
}

/// Pin `i` of C's ptf_pins table.
pub fn pin_holds(i: usize) -> bool {
    pin_holds_c(i as c_uint) != 0
}

/// The call X4 made at site `site`.
fn hook_call(site: u32, a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    let call = Call {
        site,
        a: Address::new(a as usize),
        out: Address::new(out as usize),
        b: Address::new(b as usize),
        flag,
    };
    call_from_x4(&call).as_c().cast()
}

/// Hook of site 0 (walk).
extern "C" fn ptf_hook0(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(0, a, out, b, flag)
}

/// Hook of site 1 (walk_end).
extern "C" fn ptf_hook1(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(1, a, out, b, flag)
}

/// Hook of site 2 (point_space).
extern "C" fn ptf_hook2(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(2, a, out, b, flag)
}

/// Hook of site 3 (agent_space).
extern "C" fn ptf_hook3(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(3, a, out, b, flag)
}

/// Hook of site 4 (formation).
extern "C" fn ptf_hook4(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(4, a, out, b, flag)
}

/// Hook of site 5 (route).
extern "C" fn ptf_hook5(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(5, a, out, b, flag)
}

/// Hook of site 6 (route_obstacle).
extern "C" fn ptf_hook6(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(6, a, out, b, flag)
}

/// Hook of site 7 (dock_point).
extern "C" fn ptf_hook7(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(7, a, out, b, flag)
}

/// Hook of site 8 (dock_frame).
extern "C" fn ptf_hook8(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(8, a, out, b, flag)
}

/// Hook of site 9 (dock_path_base).
extern "C" fn ptf_hook9(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(9, a, out, b, flag)
}

/// Hook of site 10 (dock_path).
extern "C" fn ptf_hook10(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(10, a, out, b, flag)
}

/// Hook of site 11 (undock_path).
extern "C" fn ptf_hook11(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(11, a, out, b, flag)
}

/// Hook of site 12 (dock_setup).
extern "C" fn ptf_hook12(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(12, a, out, b, flag)
}

/// Hook of site 13 (dock_step).
extern "C" fn ptf_hook13(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(13, a, out, b, flag)
}

/// Hook of site 14 (big_fight).
extern "C" fn ptf_hook14(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(14, a, out, b, flag)
}

/// Shared body for 6-arg `0x3df3f0` hooks (sites 15..18).
fn hook_call_frame(
    site: u32,
    a: *mut c_void,
    out: *mut f32,
    vel: *mut f32,
    b: *mut c_void,
    flag: u8,
    include_vel: u8,
) {
    let call = Call {
        site,
        a: Address::new(a as usize),
        out: Address::new(out as usize),
        b: Address::new(b as usize),
        flag: u64::from(flag),
    };
    let _ = call_from_x4_frame(&call, Address::new(vel as usize), include_vel);
}

/// Hook of site 15 (chase: 6-arg `0x3df3f0`, velocity output unused by ChaseBehaviour).
extern "C" fn ptf_hook15(
    a: *mut c_void,
    out: *mut f32,
    vel: *mut f32,
    b: *mut c_void,
    flag: u8,
    include_vel: u8,
) {
    hook_call_frame(15, a, out, vel, b, flag, include_vel);
}

/// Hook of site 16 (avoid_fast: AvoidanceCacheRefresh fast-path `0x3df3f0`).
extern "C" fn ptf_hook16(
    a: *mut c_void,
    out: *mut f32,
    vel: *mut f32,
    b: *mut c_void,
    flag: u8,
    include_vel: u8,
) {
    hook_call_frame(16, a, out, vel, b, flag, include_vel);
}

/// Hook of site 17 (avoid_agent: AvoidanceCacheRefresh rebuild agent-neighbor `0x3df3f0`).
extern "C" fn ptf_hook17(
    a: *mut c_void,
    out: *mut f32,
    vel: *mut f32,
    b: *mut c_void,
    flag: u8,
    include_vel: u8,
) {
    hook_call_frame(17, a, out, vel, b, flag, include_vel);
}

/// Hook of site 18 (avoid_neighbor: AvoidanceCacheRefresh rebuild non-agent Gravidar neighbor `0x3df3f0`).
extern "C" fn ptf_hook18(
    a: *mut c_void,
    out: *mut f32,
    vel: *mut f32,
    b: *mut c_void,
    flag: u8,
    include_vel: u8,
) {
    hook_call_frame(18, a, out, vel, b, flag, include_vel);
}

/// Hook of site 19 (target_point: TargetPoint::GetTransformInSpace `0x3dde10`).
extern "C" fn ptf_hook19(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(19, a, out, b, flag)
}

/// Hook of site 20 (walk_vel: PTF_WALK `0x3df3f0` velocity transform).
extern "C" fn ptf_hook20(
    a: *mut c_void,
    out: *mut f32,
    vel: *mut f32,
    b: *mut c_void,
    flag: u8,
    include_vel: u8,
) {
    hook_call_frame(20, a, out, vel, b, flag, include_vel);
}

/// Hook of site 21 (walk_end_vel: PTF_WALK end `0x3df3f0` velocity transform).
extern "C" fn ptf_hook21(
    a: *mut c_void,
    out: *mut f32,
    vel: *mut f32,
    b: *mut c_void,
    flag: u8,
    include_vel: u8,
) {
    hook_call_frame(21, a, out, vel, b, flag, include_vel);
}

/// Hook of site 22 (space_box: Agent::Update `0x83b850`).
extern "C" fn ptf_hook22(space: *mut c_void, pos: *const f32) -> i8 {
    call_from_x4_space_box(22, Address::new(space as usize), Address::new(pos as usize))
}

/// Hook of site 23 (part_pose: Component::GetPartLocalTransform `0x74ccb0`).
extern "C" fn ptf_hook23(comp: *mut c_void, part: *const c_void) -> *const c_void {
    call_from_x4_part_pose(23, Address::new(comp as usize), Address::new(part as usize)).as_c().cast()
}

/// Hook of site 24 (walk_next_obj: PTF_WALK `0xf231e0`).
extern "C" fn ptf_hook24(
    comp: *mut c_void,
    out: *mut *mut c_void,
    inc_self: u8,
    stop_at: *mut c_void,
) -> *mut *mut c_void {
    call_from_x4_walk_obj(
        24,
        Address::new(comp as usize),
        Address::new(out as usize),
        inc_self,
        Address::new(stop_at as usize),
    )
    .as_c()
    .cast()
}

/// Hook of site 25 (walk_next_obj_2: PTF_WALK `0xf231e0`).
extern "C" fn ptf_hook25(
    comp: *mut c_void,
    out: *mut *mut c_void,
    inc_self: u8,
    stop_at: *mut c_void,
) -> *mut *mut c_void {
    call_from_x4_walk_obj(
        25,
        Address::new(comp as usize),
        Address::new(out as usize),
        inc_self,
        Address::new(stop_at as usize),
    )
    .as_c()
    .cast()
}

/// Hook of site 26 (fca_between: Agent::GetTransformBetween `0x3d8f90`).
extern "C" fn ptf_hook26(
    a: *mut c_void,
    out: *mut *mut c_void,
    b: *mut c_void,
    inc_a: u8,
    inc_b: u8,
    stop_at: *mut c_void,
) -> *mut *mut c_void {
    call_from_x4_common_ancestor(
        26,
        Address::new(a as usize),
        Address::new(out as usize),
        Address::new(b as usize),
        inc_a,
        inc_b,
        Address::new(stop_at as usize),
    )
    .as_c()
    .cast()
}

/// Hook of site 27 (fca_transform: Agent::GetTransform `0x3d8f90`).
extern "C" fn ptf_hook27(
    a: *mut c_void,
    out: *mut *mut c_void,
    b: *mut c_void,
    inc_a: u8,
    inc_b: u8,
    stop_at: *mut c_void,
) -> *mut *mut c_void {
    call_from_x4_common_ancestor(
        27,
        Address::new(a as usize),
        Address::new(out as usize),
        Address::new(b as usize),
        inc_a,
        inc_b,
        Address::new(stop_at as usize),
    )
    .as_c()
    .cast()
}

/// Hook of site 28 (fca_space: Agent::OnSpaceChanged `0x3d8f90`).
extern "C" fn ptf_hook28(
    a: *mut c_void,
    out: *mut *mut c_void,
    b: *mut c_void,
    inc_a: u8,
    inc_b: u8,
    stop_at: *mut c_void,
) -> *mut *mut c_void {
    call_from_x4_common_ancestor(
        28,
        Address::new(a as usize),
        Address::new(out as usize),
        Address::new(b as usize),
        inc_a,
        inc_b,
        Address::new(stop_at as usize),
    )
    .as_c()
    .cast()
}

/// Hook of site 29 (wave_part: the part a region's wave runs from, `0x74ccb0`).
extern "C" fn ptf_hook29(comp: *mut c_void, part: *const c_void) -> *const c_void {
    call_from_x4_part_pose(29, Address::new(comp as usize), Address::new(part as usize)).as_c().cast()
}
// X4 holds the wave's speed in xmm2 across this call and divides the distance by it: its own function writes no xmm.
x4::keeping_entry!(ptf_entry29, ptf_hook29);
/// Hook of site 30 (let_go: the reference setter's `0x3df3f0`): X4's answer, then the simulation's (`left_leader`).
extern "C" fn ptf_hook30(
    a: *mut c_void,
    out: *mut f32,
    vel: *mut f32,
    b: *mut c_void,
    flag: u8,
    include_vel: u8,
) {
    hook_call_frame(30, a, out, vel, b, flag, include_vel);
    let [reference, space] = [a, b].map(|object| Address::new(object as usize));
    let [place, speed] = [out, vel].map(|floats| Address::new(floats as usize));
    left_leader::left_place(reference, place, speed, space);
}

/// The hook of site `i` (C's ptf_hook: the last one for any other index).
pub fn hook_code(i: usize) -> Code {
    let hook: HierFn = match i {
        0 => ptf_hook0,
        1 => ptf_hook1,
        2 => ptf_hook2,
        3 => ptf_hook3,
        4 => ptf_hook4,
        5 => ptf_hook5,
        6 => ptf_hook6,
        7 => ptf_hook7,
        8 => ptf_hook8,
        9 => ptf_hook9,
        10 => ptf_hook10,
        11 => ptf_hook11,
        12 => ptf_hook12,
        13 => ptf_hook13,
        14 => ptf_hook14,
        15 => return Code::of::<FrameFn>(ptf_hook15),
        16 => return Code::of::<FrameFn>(ptf_hook16),
        17 => return Code::of::<FrameFn>(ptf_hook17),
        18 => return Code::of::<FrameFn>(ptf_hook18),
        19 => ptf_hook19,
        20 => return Code::of::<FrameFn>(ptf_hook20),
        21 => return Code::of::<FrameFn>(ptf_hook21),
        22 => return Code::of::<ContainsFn>(ptf_hook22),
        23 => return Code::of::<PartPoseFn>(ptf_hook23),
        24 => return Code::of::<WalkObjFn>(ptf_hook24),
        25 => return Code::of::<WalkObjFn>(ptf_hook25),
        26 => return Code::of::<CommonAncestorFn>(ptf_hook26),
        27 => return Code::of::<CommonAncestorFn>(ptf_hook27),
        28 => return Code::of::<CommonAncestorFn>(ptf_hook28),
        29 => return Code::of::<unsafe extern "C" fn()>(ptf_entry29),
        _ => return Code::of::<FrameFn>(ptf_hook30),
    };
    Code::of::<HierFn>(hook)
}

/// C's ptf_call_using: one call with the context a C test gives.
#[allow(clippy::too_many_arguments)]
fn call_using(
    site: c_uint,
    a: *mut c_void,
    out: *mut f32,
    b: *mut c_void,
    flag: u64,
    class: c_uint,
    tls: *const u8,
    native: HierNative,
    gtr: GtrNative,
    manager: *const u8,
) -> *mut c_void {
    let call = Call {
        site,
        a: Address::new(a as usize),
        out: Address::new(out as usize),
        b: Address::new(b as usize),
        flag,
    };
    let context = Context {
        class,
        tls: Address::new(tls as usize),
        native: NativeFn::Hier(native.expect("ptf_call_using: native")),
        gtr: gtr.expect("ptf_call_using: gtr"),
        manager: Address::new(manager as usize),
    };
    call_resolve(&call, &context).as_c().cast()
}

/// C's ptf_gate_find: the entry of a ship, NULL none.
fn gate_entry(ship: *const u8) -> *mut GateCells {
    let Some(table) = STATE.gates.table.get() else {
        return core::ptr::null_mut();
    };
    match gate_find(&table, Address::new(ship as usize)) {
        Some(i) => table.as_ptr().wrapping_add(i),
        None => core::ptr::null_mut(),
    }
}

/// C's ptf_row_text: the row of an index into `out`, the caller's buffer untouched when there is none.
fn row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let Some(slot) = row_find(index) else {
        return 0;
    };
    let mut row = Row::begin_c(out, capacity);
    row_text_write(index, slot, &mut row)
}

/// C's ptf_ref_text into `out` (char[40]).
fn ref_text_c(out: *mut c_char, r: PortableRef) {
    let mut text = [0u8; REF_TEXT];
    let n = ref_text(r, &mut text);
    let room = x4::c::slice_mut(out.cast::<u8>(), REF_TEXT);
    room[..n].copy_from_slice(&text[..n]);
    room[n] = 0;
}

x4::c_api! {
    module "determinism/navigation/path_transforms" prefix x4ptf;
    state {
        ptf_walk_native: Option<extern "C" fn(*mut f32, *mut c_void, *mut *mut c_void, *mut *mut c_void)> =
            STATE.tests.walk_native;
        ptf_hier_native: Option<extern "C" fn(*mut c_void, *mut f32, *mut c_void, u64) -> *mut c_void> =
            STATE.tests.hier_native;
        ptf_gtr_native: Option<extern "C" fn(*mut c_void, *mut f32, f64, *mut c_void, u8)> = STATE.tests.gtr_native;
        ptf_test_tls: Address = STATE.tests.tls;
        ptf_test_bank: *const u32 = STATE.tests.bank;
        ptf_test_read_bank: *const u32 = STATE.tests.read_bank;
        ptf_mode: c_int = STATE.mode;
        ptf_installed: c_int = STATE.installed;
        ptf_restored: c_int = STATE.restored;
        ptf_done: c_uint = STATE.done;
        ptf_avoid_walks_done: c_uint = STATE.avoid_walks_done;
        ptf_active: Volatile<c_long> = STATE.active;
        ptf_page: *mut u8 = STATE.page;
        ptf_stage: *const c_char = STATE.stage;
        ptf_site_calls: [Volatile<i64>; 31] = STATE.counts.site_calls;
        ptf_outside: Volatile<i64> = STATE.counts.outside;
        ptf_trivial: Volatile<i64> = STATE.counts.trivial;
        ptf_spaces: Volatile<i64> = STATE.counts.spaces;
        ptf_diverted: Volatile<i64> = STATE.counts.diverted;
        ptf_objects: Volatile<i64> = STATE.counts.objects;
        ptf_nav: Volatile<i64> = STATE.counts.nav;
        ptf_not_ancestor: Volatile<i64> = STATE.counts.not_ancestor;
        ptf_differs: Volatile<i64> = STATE.counts.differs;
        ptf_failures: Volatile<i64> = STATE.counts.failures;
        ptf_rows: Volatile<i64> = STATE.counts.rows;
        ptf_dropped: Volatile<i64> = STATE.counts.dropped;
        ptf_tick_rows: Volatile<i64> = STATE.counts.tick_rows;
        ptf_dock_agents: Volatile<i64> = STATE.counts.dock_agents;
        ptf_siblings: Volatile<i64> = STATE.counts.siblings;
        ptf_parent_calls: Volatile<i64> = STATE.counts.parent_calls;
        ptf_parent_differs: Volatile<i64> = STATE.counts.parent_differs;
        ptf_last_time: f64 = STATE.last_time;
        ptf_window_from: u64 = STATE.rows.window_from;
        ptf_window_to: u64 = STATE.rows.window_to;
        ptf_window_all: c_int = STATE.rows.window_all;
        ptf_ring: *mut RowCells = STATE.ring;
        ptf_dock_rows: c_int = STATE.rows.dock_rows;
        ptf_gate_count: c_uint = STATE.gates.count;
    }
    functions {
        fn ptf_on() -> c_int = flag(is_on());
        fn ptf_arm(mode: c_int) -> c_int = flag(arm(Mode(mode)));
        fn ptf_window(from: u64, to: u64) -> c_int = flag(window_set(from, to));
        fn ptf_dock_rows_arm() -> c_int = flag(dock_rows_arm());
        fn ptf_restore() = restore();
        fn ptf_check() -> c_int = flag(check());
        fn ptf_owned() -> c_int = flag(owned());
        fn ptf_pinned() -> c_int = flag(pinned());
        fn ptf_site_state(i: c_uint) -> c_int = site_state(i as usize).to_c();
        fn ptf_avoid_walk_state(i: c_uint) -> c_int = avoid_walk_state(i as usize).to_c();
        fn ptf_call_using(site: c_uint, a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64, cls: c_uint,
            tls: *const u8, native: Option<extern "C" fn(*mut c_void, *mut f32, *mut c_void, u64) -> *mut c_void>,
            gtr: Option<extern "C" fn(*mut c_void, *mut f32, f64, *mut c_void, u8)>, manager: *const u8)
            -> *mut c_void = call_using(site, a, out, b, flag, cls, tls, native, gtr, manager);
        fn ptf_gate_note(model: *const u8, time: f64, cheap: u8) =
            gate_note(Address::new(model as usize), time, cheap != 0);
        fn ptf_gate_sweep(now: u64) = gates_sweep(now);
        fn ptf_gate_find(ship: *const u8) -> *mut GateCells = gate_entry(ship);
        fn ptf_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(overlaps(Address::new(source as usize), bytes));
        fn ptf_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            original_write(Address::new(source as usize), bytes, x4::c::slice_mut(copy.cast::<u8>(), bytes));
        fn ptf_ref(component: *const u8) -> PortableRef = chains_read::ref_read(Address::new(component as usize));
        fn ptf_ref_text(out: *mut c_char, r: PortableRef) = ref_text_c(out, r);
        fn ptf_row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int = row_text(index, out, capacity);
        fn ptf_status(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = Row::begin_c(out, capacity);
            status_write(&mut row)
        };
    }
    lua {
        lua_path_transforms = lua_export::path_transforms;
        lua_path_transforms_status = lua_export::path_transforms_status;
        lua_path_transforms_dock_rows = lua_export::path_transforms_dock_rows;
        lua_path_transforms_rows_all = lua_export::path_transforms_rows_all;
        lua_path_transforms_row = lua_export::path_transforms_row;
    }
    imports {
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn world_key_none_c() -> c_uint = "WORLD_KEY_NONE";
        fn canonical_vtable_c(vtable: usize) -> usize = "pslot_canonical_vtable(vtable)";
        fn agent_current_c() -> Address = "agent_current";
        fn flight_current_model_c() -> Address = "flight_current_model";
        fn flight_current_slot_c() -> Address = "flight_current_slot";
        fn dock_depth_c() -> c_uint = "ptf_dock_depth";
        fn dock_depth_set_c(depth: c_uint) -> c_uint = "(ptf_dock_depth = depth)";
        fn thread_class_c() -> c_uint = "path_thread_class()";
        fn pass_class_c() -> c_uint = "PATH_THREAD_PASS";
        fn path_installed_c() -> c_int = "path_installed";
        fn path_options_c() -> c_uint = "path_options";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn view_cas_bytes_c(rva: c_uint, expected: &[u8; 4], value: &[u8; 4]) -> c_int =
            "view_cas_bytes(rva, *expected, *value, 4)";
        fn view_cas_bytes_avoid_walk_c(rva: c_uint, expected: &[u8; 12], value: &[u8; 12], n: c_uint) -> c_int =
            "view_cas_bytes(rva, *expected, *value, n)";
        fn walk_pinned_c() -> c_int = "hash_ok(X4P(PTF_WALK), PTF_WALK_SIZE, PTF_WALK_SHA)";
        fn live_motion_pinned_c() -> c_int =
            "hash_ok(X4P(PTF_LIVE_MOTION), PTF_LIVE_MOTION_SIZE, PTF_LIVE_MOTION_SHA)";
        fn pin_holds_c(i: c_uint) -> c_int = "hash_ok(X4P(ptf_pins[i].rva), ptf_pins[i].size, ptf_pins[i].sha)";
    }
    constants {
        PTF_DEPTH = DEPTH;
        PTF_SITES = SITES;
        PTF_SITE_ROUTE = SITE_ROUTE;
        PTF_SITE_DOCK = SITE_DOCK;
        PTF_SITE_AVOID = SITE_AVOID;
        PTF_SITE_TARGET_POINT = SITE_TARGET_POINT;
        PTF_SITE_WALK_VEL = SITE_WALK_VEL;
        PTF_SITE_WALK_END_VEL = SITE_WALK_END_VEL;
        PTF_SITE_SPACE_BOX = SITE_SPACE_BOX;
        PTF_SITE_PART_POSE = SITE_PART_POSE;
        PTF_SITE_WALK_OBJ = SITE_WALK_OBJ;
        PTF_SITE_COMMON_ANCESTOR = SITE_COMMON_ANCESTOR;
        PTF_AVOID_WALKS = AVOID_WALKS;
        PTF_AVOID_WALK_SIZE = AVOID_WALK_BYTES;
        PTF_SITE_FORMATION = SITE_FORMATION;
        PTF_SPACE_BOX = SPACE_BOX_RVA;
        PTF_PART_POSE = PART_POSE_RVA;
        PTF_WALK_OBJ = WALK_OBJ_RVA;
        PTF_COMMON_ANCESTOR = COMMON_ANCESTOR_RVA;
        PTF_CLASS_SECTOR = CLASS_SECTOR;
        PTF_SPACE_BOX_OFF = SPACE_BOX_OFF;
        PTF_PART_STATIC_POSE = PART_STATIC_POSE_OFF;
        PTF_REFCOUNT_OFF = REFCOUNT_OFF;
        PTF_REFSTATE_OFF = REFSTATE_OFF;
        PTF_RING = RING;
        PTF_ROWS_PER_TICK = ROWS_PER_TICK;
        PTF_STOP_REASON = STOP_REASON;
        PTF_GATES = GATES;
        PTF_GATE_FORGET = GATE_FORGET;
        PTF_OFF = Mode::OFF.0;
        PTF_SIM = Mode::SIM.0;
        PTF_OBSERVE = Mode::OBSERVE.0;
        PTF_ALL = Mode::ALL.0;
        PTF_ALL_OUTSIDE = Mode::ALL_OUTSIDE.0;
        PTF_OUT_OUTSIDE = Outcome::OUTSIDE.0;
        PTF_OUT_TRIVIAL = Outcome::TRIVIAL.0;
        PTF_OUT_NAV = Outcome::NAV.0;
        PTF_OUT_NOT_ANCESTOR = Outcome::NOT_ANCESTOR.0;
        PTF_OUT_SPACES = Outcome::SPACES.0;
        PTF_OUT_FAILURE = Outcome::FAILURE.0;
        PTF_OUT_OBSERVE = Outcome::OBSERVE.0;
        PTF_OUT_DIVERTED = Outcome::DIVERTED.0;
        PTF_HIER = component::proposed::function::GET_WORLD_TRANSFORM.rva;
        PTF_HIER_SIZE = component::proposed::function::GET_WORLD_TRANSFORM.size;
        PTF_GTR = component::function::TRANSFORM_RELATIVE_TO.rva;
        PTF_GTR_SIZE = component::proposed::pin::TRANSFORM_RELATIVE_TO_WHOLE.size;
        PTF_LIVE_MOTION = component::function::GET_TRANSFORM_AND_VELOCITY_RELATIVE_TO.rva;
        PTF_WALK = navigation_agent::proposed::function::PATHING_HIERARCHY_WALK.rva;
        PTF_MANAGER = pathing_manager::global::INSTANCE.rva;
        PTF_PASS_TIME = pathing_manager::PASS_TIME;
        PTF_NAV_VTABLE = navigation_controller::global::VTABLE.rva;
        PTF_TLS_VIEW = thread_state::VIEW_SELECTOR;
        PTF_PARENT = component::PARENT.offset;
        PTF_CONTROLLER = positional::MOVEMENT_CONTROLLER;
        PTF_CLASS_OBJECT = class_id::proposed::OBJECT;
        PTF_PUBLISHED_BANK = component::global::VIEW_CACHE_INDEX.rva;
        PTF_PUBLISHED_PARENT = component::VIEW_CACHE;
        PTF_BANK_INDEX = pathing_manager::global::STATE_BUFFER_INDEX_READ.rva;
    }
    layouts {
        type ptf_ref_t = PortableRef { key: key, klass: klass, depth: depth };
        type ptf_row_t = RowCells {
            ready: ready, tick: tick, site: site, mode: mode, differs: differs, object: object, a: a, b: b, obj: obj,
            ctrl_vt: ctrl_vt, time: time, sim: sim, native: native, win: win, ship: ship, dock: dock
        };
        type ptf_gate_t = GateCells { ship: ship, id: id, seen: seen, full: full, cheap: cheap, tuple: tuple };
    }
}
