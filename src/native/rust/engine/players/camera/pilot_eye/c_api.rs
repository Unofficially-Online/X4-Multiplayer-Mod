//! What the C unit sees of the pilot eye while C code still reads it (tools/dev/rust_shell.py), and the module's C
//! neighbours: pilot_slots' slot records and canonical player, pilot_present's scope (open flag, RNG hold),
//! pilot_foot_slots' walker and seat lookup, pilot_native's image base and game time, the kept stock vtable.
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{
    camera_movement_controller as link, component, container, first_person_controller as fpc, player,
    ui_anchor_controller as ui_anchor,
};
use x4::hook::Code;
use x4::{Address, CText, Row};

use super::state::STATE;
use super::types::{
    Block, CAMERA_ANCHOR, MOVEMENT, Pose, RIGID, SAME_ROTATION, SAME_TRANSLATION, VIEW_BLOCK,
};
use super::{anchor_rest, pose_compose, pose_live, scope_enter, scope_leave, seat_find, status_write};

/// X4's seat anchor (peye_seat_fn): (component, out PosRot, relative to, &control position) -> found.
pub type SeatFn = Option<extern "C" fn(*mut c_void, *mut f32, *mut c_void, *const c_int) -> u8>;
/// X4's first-person controller pose (peye_pose_fn): (this, out PosRot, time, overwrite).
pub type PoseFn = Option<extern "C" fn(*mut c_void, *mut f32, f64, u8)>;
/// The seat's own target lookup (C's `void *(*)(const pslot_slot *)`).
pub type TargetOf = Option<extern "C" fn(*const PslotSlot) -> *mut c_void>;
/// The pose slot's code as X4 calls it (the copy's slot).
type PoseHook = extern "C" fn(*mut c_void, *mut f32, f64, u8);

/// The bytes of one pose block (16 floats).
const POSE_BYTES: usize = 64;

/// A slot record of pilot_slots (C's `const pslot_slot *`), read through C.
#[derive(Clone, Copy)]
pub struct Slot(*const PslotSlot);

impl Slot {
    /// The slot's ship.
    pub fn ship(self) -> Address {
        slot_ship_c(self.0)
    }
    /// The slot's cockpit room.
    pub fn room(self) -> Address {
        slot_room_c(self.0)
    }
    /// The slot's player object.
    pub fn player(self) -> Address {
        slot_player_c(self.0)
    }
    /// The slot is seated.
    pub fn seated(self) -> bool {
        is(slot_seated_c(self.0))
    }
    /// Where the slot is: its room, or its ship without one (pslot_at).
    pub fn at(self) -> Address {
        slot_at_c(self.0)
    }
}

/// The state's first target lookup: the module's own (C's `= peye_seat_target`).
pub const fn seat_target_default() -> TargetOf {
    Some(c_functions::peye_seat_target)
}

/// pilot_native's base of X4's image (or a C test's stand-in).
pub fn pnat_base() -> Address {
    pnat_base_c()
}

/// pilot_slots' canonical player (slot 1's player object).
pub fn canonical_player() -> Address {
    p1_c()
}

/// Slot 1's ship.
pub fn canonical_ship() -> Address {
    ship1_c()
}

/// The presented slot's walking first-person controller, NULL when it does not walk.
pub fn walking_fpc() -> Address {
    walking_fpc_c()
}

/// pilot_foot (slot 1 on foot) is armed.
pub fn foot_armed() -> bool {
    is(foot_armed_c())
}

/// pilot_foot_slots is armed (its functions are X4's).
pub fn foot_slots_armed() -> bool {
    is(foot_slots_armed_c())
}

/// The foot slots' seat lookup for `s`: its two answers (C's `void *out[2]`).
pub fn seat_lookup(s: Slot) -> [Address; 2] {
    let mut out: [*mut c_void; 2] = [core::ptr::null_mut(); 2];
    let _ = seat_lookup_c(s.0, out.as_mut_ptr());
    [Address::new(out[0] as usize), Address::new(out[1] as usize)]
}

/// pilot_present's hold of the simulation's RNG word (the word saved into `word`).
pub fn rng_hold(word: &mut u64) -> Opaque {
    rng_hold_c(word)
}

/// pilot_present's RNG word back.
pub fn rng_back(rng: Opaque, word: u64) {
    rng_back_c(rng, word);
}

/// pilot_present's scope is open (interlocked read).
pub fn present_open() -> c_long {
    present_open_c()
}

/// X4's game time of this thread into `now`: true when it answered.
pub fn time_now(now: &mut f64) -> bool {
    is(time_c(now))
}

/// The stock vtable of X4's first-person controller (kept C: `peye_fpc_stock`).
pub fn stock() -> Address {
    stock_c()
}

/// The 9.00 RVA of an address, cut to 32 bits as C's `(unsigned)X4R(..)`.
pub fn rva_of(at: Address) -> u32 {
    rva_c(at)
}

/// X4's seat anchor is set (or a test's).
pub fn seat_set() -> bool {
    STATE.seat.get().is_some()
}

/// X4's controller pose is set (or a test's).
pub fn fpc_pose_set() -> bool {
    STATE.fpc_pose.get().is_some()
}

/// X4's seat anchor through the state's function into an aligned block: its answer (the guard is the caller's;
/// unset calls NULL as C's).
pub fn seat_call(component: Address, out: &mut Block, parent: Address, position: &c_int) -> u8 {
    let seat = STATE.seat.get().expect("peye_seat");
    seat(component.as_c().cast::<c_void>(), out.0.as_mut_ptr(), parent.as_c().cast::<c_void>(), position)
}

/// A target lookup is set.
pub fn target_of_set() -> bool {
    STATE.target_of.get().is_some()
}

/// The target lookup's answer for `s` (set: the caller checked).
pub fn target_of_call(s: Slot) -> Address {
    let target_of = STATE.target_of.get().expect("peye_target_of");
    Address::new(target_of(s.0) as usize)
}

/// X4's controller pose through the state's function: `this`, the out PosRot at `out`, time, overwrite.
pub fn fpc_pose_call(this: Address, out: Address, time: f64, overwrite: u8) {
    let pose = STATE.fpc_pose.get().expect("peye_fpc_pose");
    pose(this.as_c().cast::<c_void>(), out.as_c().cast::<f32>(), time, overwrite);
}

/// An aligned block of ours as X4's out PosRot.
pub fn block_out(block: &mut Block) -> Address {
    Address::new(block.0.as_mut_ptr() as usize)
}

/// X4's pose of `fpc` at `time` straight into our published block of `bank` (overwrite).
pub fn fpc_pose_into_block(fpc: Address, bank: u32, time: f64) {
    fpc_pose_call(fpc, block_address(bank), time, 1);
}

/// Our published block of `bank` (C's `peye_block[bank]`).
pub fn block_address(bank: u32) -> Address {
    Address::new(STATE.block.as_ptr() as usize + bank as usize * POSE_BYTES)
}

/// The anchor scene's block of `bank` (C's `peye_anchor_block[bank]`).
pub fn anchor_block_address(bank: u32) -> Address {
    Address::new(STATE.anchor_block.as_ptr() as usize + bank as usize * POSE_BYTES)
}

/// The vtable copy as a controller wears it: its first slot (C's `&peye_vt[1]`).
pub fn vt_copy() -> Address {
    Address::new(STATE.vt.as_ptr() as usize + size_of::<Opaque>())
}

/// A vtable word, read plain (C's `peye_fpc_stock[i]`).
pub fn slot_word(at: Address) -> Opaque {
    Opaque::of_value(at.load_plain::<usize>())
}

/// Our pose slot's code (C's `(void *)peye_pose`).
pub fn pose_hook() -> Opaque {
    Opaque::of_value(Code::of::<PoseHook>(c_functions::peye_pose).address().value())
}

/// A pose of the C caller's 16 floats.
fn pose_in(pose: *const f32) -> Pose {
    let mut out = [0.0f32; 16];
    out.copy_from_slice(refer_slice(pose, 16));
    out
}

/// The C caller's 16 floats written.
fn pose_write(out: *mut f32, pose: &Pose) {
    slice_mut(out, 16).copy_from_slice(pose);
}

/// peye_delta_from: D into the caller's block, 1 when it moves the eye.
fn delta_from_c(s1: *const f32, sk: *const f32, d: *mut f32) -> c_int {
    let mut delta = [0.0f32; 16];
    let moves = pose_compose::delta_from(&pose_in(s1), &pose_in(sk), &mut delta);
    pose_write(d, &delta);
    flag(moves)
}

/// peye_status: the fragment continues the present row and answers status_end.
fn status(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::continue_c(out, capacity);
    status_write::status(&mut row);
    row.end()
}

x4::c_api! {
    module "players/camera/pilot_eye" prefix x4peye;
    state {
        peye_delta: [f32; 16] = STATE.delta;
        peye_block: [[f32; 16]; 2] = STATE.block;
        peye_seat_pose: [f32; 16] = STATE.seat_pose;
        peye_anchor_block: [[f32; 16]; 2] = STATE.anchor_block;
        peye_seat: Option<extern "C" fn(*mut c_void, *mut f32, *mut c_void, *const c_int) -> u8> = STATE.seat;
        peye_fpc_pose: Option<extern "C" fn(*mut c_void, *mut f32, f64, u8)> = STATE.fpc_pose;
        peye_vt: [Opaque; 50] = STATE.vt;
        peye_target_of: Option<extern "C" fn(*const PslotSlot) -> *mut c_void> = STATE.target_of;
        peye_on: c_int = STATE.on;
        peye_vt_ready: c_int = STATE.vt_ready;
        peye_live: c_int = STATE.live;
        peye_published: c_int = STATE.published;
        peye_seat_mode: c_int = STATE.seat_mode;
        peye_walk_fpc: Address = STATE.walk_fpc;
        peye_bank: c_uint = STATE.bank;
        peye_stage: CText = STATE.stage;
        peye_own_seat: c_int = STATE.own_seat;
        peye_key: [Address; 4] = STATE.key;
        peye_ctl: Address = STATE.ctl;
        peye_main_bank: c_uint = STATE.main_bank;
        peye_main_published: c_int = STATE.main_published;
        peye_main_scopes: Volatile<i64> = STATE.main_scopes;
        peye_updates: Volatile<i64> = STATE.updates;
        peye_scopes: Volatile<i64> = STATE.scopes;
        peye_poses: Volatile<i64> = STATE.poses;
        peye_lost: Volatile<i64> = STATE.lost;
        peye_other: Volatile<i64> = STATE.other;
        peye_other_vtable: c_uint = STATE.other_vtable;
        peye_target_seats: Volatile<i64> = STATE.target_seats;
        peye_walk_rooms: Volatile<i64> = STATE.walk_rooms;
        peye_walk_stale: Volatile<i64> = STATE.walk_stale;
        peye_anchor_published: c_uint = STATE.anchor_published;
        peye_anchor_scopes: Volatile<i64> = STATE.anchor_scopes;
    }
    functions {
        fn peye_compose(child: *const f32, parent: *const f32, out: *mut f32) =
            pose_write(out, &pose_compose::compose(&pose_in(child), &pose_in(parent)));
        fn peye_identity(m: *mut f32) = pose_write(m, &pose_compose::identity());
        fn peye_rigid(s: *const f32) -> c_int = flag(pose_compose::rigid(&pose_in(s)));
        fn peye_delta_from(s1: *const f32, sk: *const f32, d: *mut f32) -> c_int = delta_from_c(s1, sk, d);
        fn peye_seat_target(s: *const PslotSlot) -> *mut c_void =
            seat_find::seat_target(Slot(s)).as_c().cast::<c_void>();
        fn peye_update(s: *const PslotSlot) -> c_int = flag(seat_find::update(Slot(s)));
        fn peye_enter(p1: Address, view: Address, bank: c_uint, s: *const PslotSlot, room1: Address) =
            scope_enter::enter(p1, view, bank, Slot(s), room1);
        fn peye_enter_main(view: Address, bank: c_uint) = scope_enter::enter_main(view, bank);
        fn peye_anchor_enter(p1: Address, camera: Address) = anchor_rest::enter(p1, camera);
        fn peye_anchor_leave() = anchor_rest::leave();
        fn peye_leave() = scope_leave::leave();
        #[hook] fn peye_pose(this: *mut c_void, out: *mut f32, time: f64, overwrite: u8) =
            pose_live::pose(Address::new(this as usize), Address::new(out as usize), time, overwrite);
        fn peye_reset() = status_write::reset();
        fn peye_status(out: *mut c_char, capacity: usize) -> c_int = status(out, capacity);
    }
    imports {
        fn pnat_base_c() -> Address = "pnat_base";
        fn p1_c() -> Address = "pslot_p1";
        fn ship1_c() -> Address = "pilot_slots[0].object";
        fn walking_fpc_c() -> Address = "pfslot_walking_fpc(pres_slot)";
        fn foot_armed_c() -> c_int = "pfoot_armed";
        fn foot_slots_armed_c() -> c_int = "pfslot_armed";
        fn seat_lookup_c(s: *const PslotSlot, out: *mut *mut c_void) -> Address =
            "pfslot_seat_lookup((pslot_slot *)s, out)";
        fn rng_hold_c(word: &mut u64) -> Opaque = "pres_rng_hold(word)";
        fn rng_back_c(rng: Opaque, word: u64) = "pres_rng_back(rng, word)";
        fn present_open_c() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn time_c(now: &mut f64) -> c_int = "pnat_fn.time(now)";
        fn slot_ship_c(s: *const PslotSlot) -> Address = "s->ship";
        fn slot_room_c(s: *const PslotSlot) -> Address = "s->room";
        fn slot_player_c(s: *const PslotSlot) -> Address = "s->player";
        fn slot_seated_c(s: *const PslotSlot) -> c_int = "s->seated";
        fn slot_at_c(s: *const PslotSlot) -> Address = "pslot_at(s)";
        fn stock_c() -> Address = "(unsigned char *)peye_fpc_stock";
        fn rva_c(at: Address) -> c_uint = "(unsigned)(X4R((uintptr_t)at))";
    }
    constants {
        PEYE_SEAT = component::proposed::pin::SEAT_UI_ANCHOR.rva;
        PEYE_SEAT_SIZE = component::proposed::pin::SEAT_UI_ANCHOR.size;
        PEYE_FPC_VTABLE = fpc::global::VTABLE.rva;
        PEYE_FPC_SLOTS = fpc::proposed::VTABLE_SLOT_COUNT;
        PEYE_FPC_POSE = fpc::function::POSE_AT_TIME_ON_CAMERA_BASE_OR_WALKING_WITH_BOB_AND_FLOOR.rva;
        PEYE_FPC_POSE_SIZE = fpc::pin::POSE_AT_TIME_ON_CAMERA_BASE_OR_WALKING_WITH_BOB_AND_FLOOR_WHOLE.size;
        PEYE_POSE_SLOT = link::proposed::slot::POSE.0;
        PEYE_MOVEMENT = MOVEMENT;
        PEYE_VIEW_BLOCK = VIEW_BLOCK;
        PEYE_POSITION = player::CONTROL_POSITION;
        PEYE_POSITION_NONE = player::global::CONTROL_POSITION_NONE.rva;
        PEYE_SAME_TRANSLATION = SAME_TRANSLATION;
        PEYE_SAME_ROTATION = SAME_ROTATION;
        PEYE_RIGID = RIGID;
        PEYE_UI_ANCHOR_VTABLE = ui_anchor::global::VTABLE.rva;
        PEYE_CAMERA_ANCHOR = CAMERA_ANCHOR;
        PRES_PARENT = component::PARENT.offset;
        PRES_VIEW_CACHE = component::VIEW_CACHE;
        PRES_VIEW_STRIDE = component::VIEW_CACHE_STRIDE;
        PSLOT_ROOM = container::ROOM;
    }
    opaque {
        type pslot_slot = PslotSlot;
    }
}
