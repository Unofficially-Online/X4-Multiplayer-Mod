//! Thread-local `PresBinding` table and Mode 1 (verify) / Mode 2 (active) read-hook dispatcher.
//! Uses a single-atomic-load fast path so `MoveWorker` pays negligible overhead outside helper scopes.
use core::ffi::c_void;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{Component, app, camera, component, faction, player, player_controller, universe};
use x4::hook::Code;
use x4::{Address, Cell, call, gate, image, mem, os, registry};

use crate::players::factions::faction_present;
use crate::players::slots::pilot_slots;

use super::sites::{
    self, IDX_ANCESTOR_TRANSFORM_CHECK, IDX_COMP_ANCESTOR_58, IDX_COMP_ANCESTOR_75, IDX_COMP_PARENT_CHECK,
    IDX_ENTITY_CONTROLLED_OR_PARENT, IDX_ENTITY_FORWARD_CONTROLLED, IDX_FPC_GET_POSE,
    IDX_GET_LOCAL_TRANSFORM, IDX_GET_PLAYER_ANCESTOR_6D33, IDX_GET_PLAYER_ANCESTOR_58,
    IDX_GET_PLAYER_CONTROLLED_SHIP, IDX_GET_PLAYER_SOFT_TARGET, IDX_GET_PLAYER_SOFT_TARGET_OBJ,
    IDX_IS_CAM_OR_PLAYER_SHIP, IDX_OWNED_BY_PLAYER_OR_SHIP, IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE,
    IDX_PLAYER_IS_SEATED, IDX_SHOULD_RENDER_FOR_PLAYER, IDX_WALKABLE_ROOM, IDX_WEAPON_AIM_INDICATOR, PoseFn,
    Raw4, Raw5, Raw7, RawTimed, SITES,
};

/// Maximum concurrent presentation helper threads bound at once (zero heap allocation).
pub(crate) const MAX_BINDING_THREADS: usize = 16;
/// Maximum parent-chain hops walked when checking camera-target ancestry (`0x7d4900`).
const MAX_ANCESTOR_HOPS: usize = 32;
/// Offset of camera anchor pointer inside `render_ctx` (`rdx + 0x90`).
const RENDER_CTX_CAMERA: usize = 0x90;
/// Offset of camera target-chain flag byte inside camera anchor (`+0x86c`).
const CAMERA_CHAIN_FLAG: usize = 0x86c;
/// Offset of camera target component pointer inside camera anchor (`+0x770`).
const CAMERA_TARGET_COMP: usize = 0x770;
/// Offset of `Component::parent` (`PRES_PARENT`, `+0x70`).
const COMPONENT_PARENT: usize = 0x70;
/// Offset of `Player::controlled_vector` (`PRES_VECTOR`, `+0x308`).
const PLAYER_VECTOR_BEGIN: usize = 0x308;
/// Offset of `Player::controlled_vector` end (`+0x310`).
const PLAYER_VECTOR_END: usize = 0x310;
/// Offset of `Player::control_position` (`PRES_POSITION`, `+0x6ab8`).
const PLAYER_CONTROL_POSITION: usize = 0x6ab8;
/// Offset of `Player::soft_target` (`PRES_TARGET`, `+0x6dd0`).
const PLAYER_SOFT_TARGET: usize = 0x6dd0;
/// Maximum vector entries scanned when checking if a player controls a ship.
const MAX_CONTROL_VECTOR_SCAN: usize = 16;
/// Offset of `jmp rel32` to `0x9fd770` inside `0x7d4900` (`IsCamOrPlayerShip`).
const EXT_SHOW_TAIL_JMP_OFF: usize = 0xaf;
/// Offset of `jmp rel32` to `0x9fd710` inside `0x3c9370` (`ShouldRenderForPlayer`).
const INT_SHOW_TAIL_JMP_OFF: usize = 0x7f;
/// Bit in `app::global::STATE_FLAGS` suppressing first-person own-ship visibility.
const APP_STATE_HIDE_OWN_BIT: u32 = 0x400;

/// Component vtable slot 708 (`OWNER`) signature returning the owning faction pointer.
type OwnerFn = extern "C" fn(*mut c_void) -> usize;

/// Immutable per-thread Client-`k` presentation snapshot served by all 26 read hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresBinding {
    /// Presented client slot (`1` host, `2..N` remote client).
    pub slot_id: u32,
    /// Canonical `slot 1` player object address (`pslot_p1`).
    pub p1_ptr: u64,
    /// Presented client slot `k` player object address (`pslots[k].player`).
    pub pk_ptr: u64,
    /// Presented client's authoritative room/parent component pointer (`pslot_at(s)`).
    pub parent_ptr: u64,
    /// Canonical `slot 1` room/parent component pointer at `freeze()` (`p1 + 0x70`, for `pilot_eye`).
    pub p1_room_ptr: u64,
    /// Presented client's seated ship pointer (`pslots[k].ship`, for `pilot_eye` key match).
    pub ship_ptr: u64,
    /// Active local player camera pointer (`[g_Universe + 0x3d0]`, for `pilot_eye` anchor & `pwcam`).
    pub camera_ptr: u64,
    /// Whether `parent_ptr` is a room (`!s->roomless || s->walk_room != NULL`, for view-bank attention).
    pub room_is: bool,
    /// Whether slot `k` is currently walking on foot (`s->walking != 0`, for `pilot_walk_camera`).
    pub slot_walking: bool,
    /// Presented client's control position tag (`PRES_POSITION`, `+0x6ab8`).
    pub control_position: u32,
    /// Snapshot of canonical `slot 1`'s control position tag captured at `freeze()`.
    pub p1_control_position: u32,
    /// Snapshot of `CONTROL_POSITION_NONE` standing sentinel captured at `freeze()`.
    pub standing_position: u32,
    /// Canonical `slot 1` occupied ship pointer (class `0x75`).
    pub p1_occupied_ship_ptr: u64,
    /// Presented client's own faction (`0`: it shares X4's player faction; `X4MP_V3_FACTION_PICTURE`).
    pub faction_ptr: u64,
    /// Whether `slot 1`'s occupied ship is owned by the local player faction (for `0x6defa0` isolation).
    pub p1_ship_player_owned: bool,
    /// Presented client's occupied ship pointer (class `0x75`).
    pub occupied_ship_ptr: u64,
    /// Presented client's controlled ship pointer (class `0x70`, `0` when on foot).
    pub controlled_ship_ptr: u64,
    /// Presented client's resolved soft-target component pointer (`0x9fccd0`).
    pub soft_target_ptr: u64,
    /// Presented client's resolved soft-target object pointer (class `0x49`, `0x9fcd70`).
    pub soft_target_obj_ptr: u64,
    /// Canonical `slot 1` class `0x54` ancestor pointer (for `0x3c9370` isolation).
    pub p1_ancestor_54_ptr: u64,
    /// Presented client's class `0x54` ancestor pointer.
    pub ancestor_54_ptr: u64,
    /// Presented client's class `0x58` ancestor pointer (`0x9f9680`, `0x51a930`).
    pub ancestor_58_ptr: u64,
    /// Presented client's class `0x6d`/`0x33` ancestor pointer (`0x9f7c20`).
    pub ancestor_6d33_ptr: u64,
    /// Pre-evaluated `Player::IsSeated()` result (`0xd7d2e0`) for this slot.
    pub is_seated: bool,
    /// Pre-evaluated exterior visibility predicate (`0x9fd770`) for this slot.
    pub show_own_exterior: bool,
    /// Pre-evaluated interior visibility predicate (`0x9fd710`) for this slot.
    pub show_own_interior: bool,
    /// Set 3.2 (`0x2f4b828`) flight-control flag gating `Weapon::AimIndicatorWanted` (`0x81bb50`).
    pub input_flight_control: u8,
    /// Client `k`'s autopilot target ship ID (`0x2f4b7d8` from `pslots[k].store`; `0` when autopilot is off).
    pub autopilot_target: u64,
    /// Pre-evaluated `Player::CanShowDockingGuidance` (`0x7304b0`) result captured on the frame thread (`0`/`1`).
    pub can_show_docking_guidance: u8,
    /// Client `k`'s displayed mission guidance record pointer (`entry + 0x420`, `0` when none; `0x775fe0`).
    pub guidance_record_ptr: u64,
}

impl PresBinding {
    /// Zeroed inactive placeholder binding.
    pub const EMPTY: Self = Self {
        slot_id: 0,
        p1_ptr: 0,
        pk_ptr: 0,
        parent_ptr: 0,
        p1_room_ptr: 0,
        ship_ptr: 0,
        camera_ptr: 0,
        room_is: false,
        slot_walking: false,
        control_position: 0,
        p1_control_position: 0,
        standing_position: 0,
        p1_occupied_ship_ptr: 0,
        faction_ptr: 0,
        p1_ship_player_owned: false,
        occupied_ship_ptr: 0,
        controlled_ship_ptr: 0,
        soft_target_ptr: 0,
        soft_target_obj_ptr: 0,
        p1_ancestor_54_ptr: 0,
        ancestor_54_ptr: 0,
        ancestor_58_ptr: 0,
        ancestor_6d33_ptr: 0,
        is_seated: false,
        show_own_exterior: true,
        show_own_interior: true,
        input_flight_control: 0,
        autopilot_target: 0,
        can_show_docking_guidance: 0,
        guidance_record_ptr: 0,
    };
}

/// One thread-keyed slot in the lock-free binding table.
struct BindingSlot {
    /// Owning OS thread ID (`0` when free).
    owner_tid: AtomicU32,
    /// `true` once `binding` is published for `owner_tid`.
    active: AtomicBool,
    /// Immutable presentation binding written only by `owner_tid`.
    binding: Cell<PresBinding>,
}

impl BindingSlot {
    /// Construct an empty binding slot at compile time.
    const fn new() -> Self {
        Self {
            owner_tid: AtomicU32::new(0),
            active: AtomicBool::new(false),
            binding: Cell::new(PresBinding::EMPTY),
        }
    }

    /// Release this slot back to the free pool; returns `true` if it was active.
    fn clear(&self) -> bool {
        let was_active = self.active.swap(false, AcqRel);
        self.binding.set(PresBinding::EMPTY);
        self.owner_tid.store(0, Release);
        was_active
    }
}

/// Fixed lock-free thread-keyed binding table with a single-load fast path when empty.
pub(super) struct BindingTable<const N: usize = MAX_BINDING_THREADS> {
    /// Per-thread slots.
    slots: [BindingSlot; N],
    /// Number of currently active bound threads (`0` triggers the 1-load bypass).
    active_count: AtomicU32,
}

impl<const N: usize> BindingTable<N> {
    /// Construct an empty binding table at compile time.
    pub(super) const fn new() -> Self {
        Self { slots: [const { BindingSlot::new() }; N], active_count: AtomicU32::new(0) }
    }

    /// Clear every binding slot and reset `active_count` to `0`.
    pub(super) fn reset(&self) {
        for slot in &self.slots {
            let _ = slot.clear();
        }
        self.active_count.store(0, Release);
    }

    /// Return `true` when at least one thread currently holds an active `PresBinding`.
    #[inline]
    pub(super) fn any_active(&self) -> bool {
        self.active_count.load(Acquire) != 0
    }

    /// Bind `binding` to explicit thread ID `tid`; returns `false` if `tid == 0` or full.
    pub(super) fn enter_for_tid(&self, tid: u32, binding: PresBinding) -> bool {
        if tid == 0 {
            return false;
        }
        for slot in &self.slots {
            if slot.owner_tid.load(Acquire) == tid {
                let was_active = slot.active.swap(false, AcqRel);
                slot.binding.set(binding);
                slot.active.store(true, Release);
                if !was_active {
                    self.active_count.fetch_add(1, AcqRel);
                }
                return true;
            }
        }
        for slot in &self.slots {
            if slot.owner_tid.compare_exchange(0, tid, AcqRel, Acquire).is_ok() {
                slot.binding.set(binding);
                slot.active.store(true, Release);
                self.active_count.fetch_add(1, AcqRel);
                return true;
            }
        }
        false
    }

    /// Clear the active `PresBinding` owned by explicit thread ID `tid`.
    pub(super) fn exit_for_tid(&self, tid: u32) -> bool {
        if tid == 0 {
            return false;
        }
        for slot in &self.slots {
            if slot.owner_tid.load(Acquire) == tid {
                if slot.clear() {
                    self.active_count.fetch_sub(1, AcqRel);
                }
                return true;
            }
        }
        false
    }

    /// Return the active `PresBinding` bound to explicit thread ID `tid`, or `None`.
    pub(super) fn current_for_tid(&self, tid: u32) -> Option<PresBinding> {
        if tid == 0 || !self.any_active() {
            return None;
        }
        for slot in &self.slots {
            if slot.owner_tid.load(Acquire) == tid {
                return slot.active.load(Acquire).then(|| slot.binding.get());
            }
        }
        None
    }

    /// Bind `binding` to the calling OS thread.
    pub(super) fn enter(&self, binding: PresBinding) -> bool {
        self.enter_for_tid(os::thread_id(), binding)
    }

    /// Release the calling OS thread's active `PresBinding`.
    pub(super) fn exit(&self) -> bool {
        self.exit_for_tid(os::thread_id())
    }

    /// Return the calling OS thread's active `PresBinding`, using the 1-load fast path when idle.
    #[inline]
    pub(super) fn current(&self) -> Option<PresBinding> {
        if !self.any_active() {
            return None;
        }
        self.current_for_tid(os::thread_id())
    }
}

/// Global thread-keyed binding table shared by all 26 read hooks.
static BINDINGS: BindingTable = BindingTable::new();
/// Mode 2 active calls served from `PresBinding`, per function-entry site.
static SERVED: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Mode 2 active calls served across the 8 mid-function hooks.
static MID_SERVED: AtomicU64 = AtomicU64::new(0);
/// Mode 1 shadow-verify checks executed across all sites.
static VERIFY_CHECKED: AtomicU64 = AtomicU64::new(0);
/// Mode 1 shadow-verify disagreements across all sites.
static VERIFY_DIFFS: AtomicU64 = AtomicU64::new(0);
/// Mode 1 shadow-verify disagreements per site.
static SITE_DIFFS: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];

/// Enter a Client-`k` presentation scope on the calling thread.
pub(super) fn enter(binding: PresBinding) -> bool {
    BINDINGS.enter(binding)
}

/// Leave the active presentation scope on the calling thread.
pub(super) fn exit() -> bool {
    BINDINGS.exit()
}

/// The binding of the calling thread.
pub(super) fn current() -> Option<PresBinding> {
    BINDINGS.current()
}

/// Clear all active thread bindings and reset counters at gate stop.
pub(super) fn reset() {
    BINDINGS.reset();
    for counter in &SERVED {
        counter.store(0, Relaxed);
    }
    MID_SERVED.store(0, Relaxed);
    VERIFY_CHECKED.store(0, Relaxed);
    VERIFY_DIFFS.store(0, Relaxed);
    for counter in &SITE_DIFFS {
        counter.store(0, Relaxed);
    }
}

/// Return cumulative Mode 2 active hook interceptions across all 26 entry and mid-function sites.
pub(super) fn served_total() -> u64 {
    SERVED.iter().map(|c| c.load(Relaxed)).sum::<u64>() + MID_SERVED.load(Relaxed)
}

/// Walk `Component::parent` (`+0x70`) from `start` until a component matching `class_id` is found.
fn walk_ancestor_class(start: Address, class_id: i32) -> u64 {
    let mut cur = start;
    for _ in 0..MAX_ANCESTOR_HOPS {
        if cur.is_null() {
            return 0;
        }
        if Component::from_ptr(cur.as_c()).and_then(|c| c.is_class(class_id)) == Some(true) {
            return cur.value() as u64;
        }
        let Some(next) = cur.offset(COMPONENT_PARENT).read::<Address>() else {
            return 0;
        };
        cur = next;
    }
    0
}

/// Return `true` when `player`'s controlled-object vector (`+0x308..+0x310`) holds a non-null entry.
fn has_controlled_entry(player: Address) -> bool {
    let Some(begin) = player.offset(PLAYER_VECTOR_BEGIN).read::<u64>() else {
        return false;
    };
    let Some(end) = player.offset(PLAYER_VECTOR_END).read::<u64>() else {
        return false;
    };
    if begin == 0 || end <= begin {
        return false;
    }
    let count = ((end - begin) / 8).min(MAX_CONTROL_VECTOR_SCAN as u64);
    for i in 0..count {
        let Some(entry) = Address::new((begin + i * 8) as usize).read::<u64>() else {
            return false;
        };
        if entry != 0 {
            return true;
        }
    }
    false
}

/// Read a `Plain` value at `target` (9.00 RVA) from Client `slot`'s `pslots[slot].store`.
fn read_slot_store<T: mem::Plain>(record: *const pilot_slots::c_api::PslotSlot, target: u32) -> Option<T> {
    if record.is_null() || pilot_slots::c_api::record_seated(record) == 0 {
        return None;
    }
    let length = pilot_slots::c_api::record_length(record);
    let store = pilot_slots::c_api::record_store(record);
    let width = size_of::<T>() as u32;
    if store.is_null() || length == 0 {
        return None;
    }
    let mut offset = 0u32;
    for i in 0..pilot_slots::c_api::region_count() {
        if pilot_slots::c_api::region_in_scope(i) == 0 {
            continue;
        }
        let region_off = pilot_slots::c_api::region_offset(i);
        let region_size = pilot_slots::c_api::region_size(i);
        if region_off <= target
            && target.saturating_add(width) <= region_off.saturating_add(region_size)
            && offset.saturating_add(region_size) <= length
        {
            return store.offset((offset + (target - region_off)) as usize).read::<T>();
        }
        offset = offset.saturating_add(region_size);
    }
    None
}

/// Read Client `slot`'s per-slot `INPUT_FLIGHT_CONTROL` (`0x2f4b828`) byte from `pslots[slot].store`.
fn read_slot_flight_control(record: *const pilot_slots::c_api::PslotSlot) -> u8 {
    read_slot_store::<u8>(record, player_controller::global::INPUT_FLIGHT_CONTROL.rva).unwrap_or(0)
}

/// Read Client `slot`'s per-slot `AUTOPILOT_SHIP_ID` (`0x2f4b7d8`) word from `pslots[slot].store`.
fn read_slot_autopilot_target(record: *const pilot_slots::c_api::PslotSlot) -> u64 {
    read_slot_store::<u64>(record, player::global::AUTOPILOT_SHIP_ID.rva).unwrap_or(0)
}

/// Gate controlled-ship resolution so an on-foot guest inside its own ship reports `0`.
pub(super) const fn resolve_controlled_ship(
    slot_walking: bool,
    has_controlled: bool,
    ship_ancestor_70: u64,
) -> u64 {
    if !slot_walking && has_controlled { ship_ancestor_70 } else { 0 }
}

/// Run `body` followed unconditionally by `cleanup` (SEH `__try/__finally` in DLL builds, `Drop` in unit tests).
#[cfg(not(test))]
fn run_finally<R: Default>(body: impl FnOnce() -> R, cleanup: impl FnOnce()) -> R {
    x4::guard::finally(body, cleanup)
}

/// Run `body` followed unconditionally by `cleanup` using RAII `Drop` when `cstubs` has no C SEH runtime.
#[cfg(test)]
fn run_finally<R: Default>(body: impl FnOnce() -> R, cleanup: impl FnOnce()) -> R {
    struct OnDrop<F: FnOnce()>(Option<F>);
    impl<F: FnOnce()> Drop for OnDrop<F> {
        fn drop(&mut self) {
            if let Some(f) = self.0.take() {
                f();
            }
        }
    }
    let _guard = OnDrop(Some(cleanup));
    body()
}

/// Pure core of frame-thread `0x7304b0` pre-evaluation, isolating Player 2 from Player 1's `0x2f4b7d8` autopilot.
pub(super) fn eval_docking_guidance_with_autopilot<F, R, W>(
    occupied_ship_ptr: u64,
    autopilot_target: u64,
    read_p1_autopilot: R,
    write_p1_autopilot: W,
    eval_x4: F,
) -> u8
where
    R: FnOnce() -> Option<u64>,
    W: Fn(u64),
    F: FnOnce() -> usize,
{
    if autopilot_target != 0 || occupied_ship_ptr == 0 {
        return 0;
    }
    let Some(p1_autopilot) = read_p1_autopilot() else {
        return 0;
    };
    let result = if p1_autopilot == 0 {
        eval_x4()
    } else {
        write_p1_autopilot(0);
        run_finally(eval_x4, || write_p1_autopilot(p1_autopilot))
    };
    u8::from((result & 0xff) != 0)
}

/// Pre-evaluate `Player::CanShowDockingGuidance` (`0x7304b0`) for Client `slot` on the frame thread.
fn capture_can_show_docking_guidance(
    pk: Address,
    occupied_ship_ptr: u64,
    autopilot_target: u64,
) -> u8 {
    let autopilot_rva = player::global::AUTOPILOT_SHIP_ID.rva;
    if !sites::all_installed() || !gate::on_frame_thread() || !image::mapped(autopilot_rva) {
        return 0;
    }
    let original = sites::original4(IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE);
    let autopilot_addr = image::address(autopilot_rva);
    eval_docking_guidance_with_autopilot(
        occupied_ship_ptr,
        autopilot_target,
        || autopilot_addr.read::<u64>(),
        |value| autopilot_addr.store_plain(value),
        || original(pk.value(), 0, 0, 0),
    )
}

/// X4's player faction (`0`: none yet).
fn player_faction() -> usize {
    image::read_global::<usize>(&faction::global::PLAYER_FACTION).unwrap_or(0)
}

/// `object`'s direct owner (`component::slot::OWNER`; `0`: none, or no component).
fn owner_of(object: u64) -> usize {
    let Some(comp) = Component::from_ptr(Address::new(object as usize).as_c()) else {
        return 0;
    };
    call::vtable_entry::<OwnerFn>(comp, component::slot::OWNER).map_or(0, |owner| owner(comp.ptr().cast()))
}

/// Evaluate whether `ship_ptr`'s direct owner matches `g_PlayerFaction`.
fn is_ship_player_owned(ship_ptr: u64) -> bool {
    let player = player_faction();
    player != 0 && owner_of(ship_ptr) == player
}

/// Client `slot`'s own faction when it is not X4's player faction, else `0`.
fn own_faction(slot: u32) -> u64 {
    if !faction_present::needs_scope(slot) {
        return 0;
    }
    faction_present::slot_faction(slot).value() as u64
}

/// `0x6defa0` ("the player's, or the ship it sits in") for a client with its own faction `own`, while X4's word holds
/// the simulation's `player`: X4's answer inside the presentation scope. None: neither owns it, X4 may answer.
pub(super) fn owned_by_company(own: usize, player: usize, owner: usize, occupied: bool) -> Option<usize> {
    if owner == own {
        Some(1)
    } else if occupied || owner == player {
        Some(usize::from(occupied))
    } else {
        None
    }
}

/// The company's answer to a predicate hook, before the shared ones (`None`: a shared company, or another question).
fn eval_company(i: usize, binding: &PresBinding, object: usize) -> Option<usize> {
    if binding.faction_ptr == 0 || i != IDX_OWNED_BY_PLAYER_OR_SHIP || object == 0 {
        return None;
    }
    let occupied = object as u64 == binding.occupied_ship_ptr;
    owned_by_company(binding.faction_ptr as usize, player_faction(), owner_of(object as u64), occupied)
}

/// Read the active player camera pointer (`[g_Universe + 0x3d0]`) and its mode (`+0x868`).
fn read_camera_and_mode() -> (Address, i32) {
    let Some(univ) = image::read_global::<Address>(&universe::global::INSTANCE) else {
        return (Address::NULL, 0);
    };
    if univ.is_null() {
        return (Address::NULL, 0);
    }
    let Some(cam) = univ.offset(universe::proposed::PLAYER_CAMERA).read::<Address>() else {
        return (Address::NULL, 0);
    };
    if cam.is_null() {
        return (Address::NULL, 0);
    }
    (cam, cam.offset(camera::MODE).read::<i32>().unwrap_or(0))
}

/// Follow `jmp rel32` + `cmp byte [rip+disp32], 0` from a hooked entry (`0x7d4900`/`0x3c9370`) to read its flag.
fn read_show_override_flag(site_idx: usize, tail_jmp_off: usize) -> bool {
    let rva = sites::SPECS[site_idx].rva;
    if !image::mapped(rva) {
        return false;
    }
    let entry = image::address(rva);
    let jmp = entry.offset(tail_jmp_off);
    if jmp.read::<u8>() != Some(0xe9) {
        return false;
    }
    let Some(rel) = jmp.offset(1).read::<i32>() else {
        return false;
    };
    let target = Address::new((jmp.value() + 5).wrapping_add_signed(rel as isize));
    if target.read::<u8>() != Some(0x80)
        || target.offset(1).read::<u8>() != Some(0x3d)
        || target.offset(6).read::<u8>() != Some(0x00)
    {
        return false;
    }
    let Some(disp) = target.offset(2).read::<i32>() else {
        return false;
    };
    let flag_addr = Address::new((target.value() + 7).wrapping_add_signed(disp as isize));
    flag_addr.read::<u8>().unwrap_or(0) != 0
}

/// Pure own-ship exterior/interior visibility rule matching X4 (`0x9fd770`/`0x9fd710`) + F2/F3 external view.
pub(super) fn eval_show_own(
    flag_override: bool,
    camera_mode: i32,
    state_flags: u32,
    is_seated: bool,
) -> bool {
    if flag_override || camera_mode != 0 {
        return true;
    }
    (state_flags & APP_STATE_HIDE_OWN_BIT) == 0 && !is_seated
}

/// Capture an immutable Client-`slot` `PresBinding` on the frame thread without mutating `slot 1`.
pub(super) fn capture_binding(slot: u32) -> Option<PresBinding> {
    if slot < 2 || pilot_slots::c_api::slot_seated(slot) == 0 {
        return None;
    }
    let p1 = pilot_slots::c_api::canonical_player();
    let pk = pilot_slots::c_api::slot_player(slot);
    if p1.is_null() || pk.is_null() {
        return None;
    }
    let record = pilot_slots::c_api::slot_record(slot).cast_const();
    let at_room = if record.is_null() { Address::NULL } else { pilot_slots::c_api::record_at(record) };
    let parent_addr =
        if !at_room.is_null() { at_room } else { pk.offset(COMPONENT_PARENT).read::<Address>()? };
    let p1_parent = p1.offset(COMPONENT_PARENT).read::<Address>().unwrap_or(Address::NULL);

    let occupied_ship_ptr = walk_ancestor_class(parent_addr, 0x75);
    let p1_occupied_ship_ptr = walk_ancestor_class(p1_parent, 0x75);
    let p1_ship_player_owned = is_ship_player_owned(p1_occupied_ship_ptr);
    let ancestor_54_ptr = walk_ancestor_class(parent_addr, 0x54);
    let p1_ancestor_54_ptr = walk_ancestor_class(p1_parent, 0x54);
    let ancestor_58_ptr = walk_ancestor_class(parent_addr, 0x58);
    let ancestor_6d = walk_ancestor_class(parent_addr, 0x6d);
    let ancestor_6d33_ptr = if ancestor_6d != 0
        && Component::from_ptr(Address::new(ancestor_6d as usize).as_c()).and_then(|c| c.is_class(0x33))
            == Some(true)
    {
        ancestor_6d
    } else {
        0
    };
    let slot_walking = !record.is_null() && pilot_slots::c_api::record_walking(record) != 0;
    let controlled_ship_ptr = resolve_controlled_ship(
        slot_walking,
        has_controlled_entry(pk),
        if !slot_walking { walk_ancestor_class(parent_addr, 0x70) } else { 0 },
    );

    let target_id = pk.offset(PLAYER_SOFT_TARGET).read::<u64>().unwrap_or(0);
    let (soft_target_ptr, soft_target_obj_ptr) = if target_id != 0 {
        match registry::find(target_id) {
            Some(comp) => {
                let addr = comp.address();
                (addr.value() as u64, walk_ancestor_class(addr, 0x49))
            }
            None => (0, 0),
        }
    } else {
        (0, 0)
    };

    let standing_position = image::read_global::<u32>(&player::global::CONTROL_POSITION_NONE).unwrap_or(0);
    let control_position = pk.offset(PLAYER_CONTROL_POSITION).read::<u32>().unwrap_or(standing_position);
    let p1_control_position = p1.offset(PLAYER_CONTROL_POSITION).read::<u32>().unwrap_or(standing_position);
    let is_seated = control_position != standing_position;
    let (camera_addr, camera_mode) = read_camera_and_mode();
    let state_flags = image::read_global::<u32>(&app::global::STATE_FLAGS).unwrap_or(0);
    let ext_override = read_show_override_flag(IDX_IS_CAM_OR_PLAYER_SHIP, EXT_SHOW_TAIL_JMP_OFF);
    let int_override = read_show_override_flag(IDX_SHOULD_RENDER_FOR_PLAYER, INT_SHOW_TAIL_JMP_OFF);
    let show_own_exterior = eval_show_own(ext_override, camera_mode, state_flags, is_seated);
    let show_own_interior = eval_show_own(int_override, camera_mode, state_flags, is_seated);
    let input_flight_control = read_slot_flight_control(record);
    let autopilot_target = read_slot_autopilot_target(record);
    let can_show_docking_guidance =
        capture_can_show_docking_guidance(pk, occupied_ship_ptr, autopilot_target);
    let ship_ptr = if record.is_null() { 0 } else { pilot_slots::c_api::record_ship(record).value() as u64 };
    let room_is =
        pilot_slots::c_api::slot_roomless(slot) == 0 || !pilot_slots::c_api::slot_walk_room(slot).is_null();

    Some(PresBinding {
        slot_id: slot,
        p1_ptr: p1.value() as u64,
        pk_ptr: pk.value() as u64,
        parent_ptr: parent_addr.value() as u64,
        p1_room_ptr: p1_parent.value() as u64,
        ship_ptr,
        camera_ptr: camera_addr.value() as u64,
        room_is,
        slot_walking,
        control_position,
        p1_control_position,
        standing_position,
        p1_occupied_ship_ptr,
        faction_ptr: own_faction(slot),
        p1_ship_player_owned,
        occupied_ship_ptr,
        controlled_ship_ptr,
        soft_target_ptr,
        soft_target_obj_ptr,
        p1_ancestor_54_ptr,
        ancestor_54_ptr,
        ancestor_58_ptr,
        ancestor_6d33_ptr,
        is_seated,
        show_own_exterior,
        show_own_interior,
        input_flight_control,
        autopilot_target,
        can_show_docking_guidance,
        guidance_record_ptr: crate::players::missions::mission_owners::display_guidance_record(slot),
    })
}

/// Return cumulative Mode 1 shadow-verify comparisons executed (`prh_v_checked`).
pub(super) fn verify_checked() -> u64 {
    VERIFY_CHECKED.load(Relaxed)
}

/// Return cumulative Mode 1 shadow-verify disagreements recorded (`prh_v_diffs`).
pub(super) fn verify_diffs() -> u64 {
    VERIFY_DIFFS.load(Relaxed)
}

/// Record one Mode 1 shadow-verify comparison for site `i`.
pub(super) fn record_verify(i: usize, matched: bool) {
    VERIFY_CHECKED.fetch_add(1, Relaxed);
    if !matched {
        VERIFY_DIFFS.fetch_add(1, Relaxed);
        if let Some(slot) = SITE_DIFFS.get(i) {
            slot.fetch_add(1, Relaxed);
        }
    }
}

/// Write a 64-bit component pointer into an X4 `[out]` pointer slot safely (no-op if `out == 0`).
fn write_out_ptr(out: usize, value: u64) -> Option<usize> {
    if out == 0 {
        return None;
    }
    Address::new(out).store_plain(value);
    Some(out)
}

/// Read the 64-bit component pointer stored by X4 in an `[out]` pointer slot.
fn read_out_ptr(out: usize) -> Option<u64> {
    if out == 0 {
        return None;
    }
    Address::new(out).read::<u64>()
}

/// Evaluate `0x7d4900`'s camera target-chain prefix check using guarded reads.
fn camera_chain_allows(render_ctx: usize, component: usize) -> Option<bool> {
    if render_ctx == 0 {
        return None;
    }
    let camera = Address::new(render_ctx).offset(RENDER_CTX_CAMERA).read::<Address>()?;
    if camera.is_null() {
        return None;
    }
    let flags = camera.offset(CAMERA_CHAIN_FLAG).read::<u8>()?;
    if flags & 1 == 0 {
        return Some(true);
    }
    if component == 0 {
        return Some(false);
    }
    let mut cur = camera.offset(CAMERA_TARGET_COMP).read::<Address>()?;
    for _ in 0..MAX_ANCESTOR_HOPS {
        if cur.is_null() {
            return Some(false);
        }
        if cur.value() == component {
            return Some(true);
        }
        cur = cur.offset(COMPONENT_PARENT).read::<Address>()?;
    }
    Some(false)
}

/// Pure out-pointer answer for Universe-singleton and player-ancestor getters (`Some(ptr)` when handled).
pub(super) fn eval_out_ptr(i: usize, binding: &PresBinding, arg_rcx: usize) -> Option<u64> {
    match i {
        IDX_GET_PLAYER_CONTROLLED_SHIP => Some(binding.controlled_ship_ptr),
        IDX_GET_PLAYER_SOFT_TARGET => Some(binding.soft_target_ptr),
        IDX_GET_PLAYER_SOFT_TARGET_OBJ => Some(binding.soft_target_obj_ptr),
        IDX_GET_PLAYER_ANCESTOR_58 => Some(binding.ancestor_58_ptr),
        IDX_GET_PLAYER_ANCESTOR_6D33 => Some(binding.ancestor_6d33_ptr),
        IDX_COMP_ANCESTOR_75 if arg_rcx != 0 && arg_rcx as u64 == binding.p1_ptr => {
            Some(binding.occupied_ship_ptr)
        }
        IDX_COMP_ANCESTOR_58 if arg_rcx != 0 && arg_rcx as u64 == binding.p1_ptr => {
            Some(binding.ancestor_58_ptr)
        }
        _ => None,
    }
}

/// Pure boolean/u8 answer for direct predicate hooks (`Some(val)` when answerable without X4 fallback).
pub(super) fn eval_predicate(
    i: usize,
    binding: &PresBinding,
    arg_rcx: usize,
    cam_allows: Option<bool>,
) -> Option<usize> {
    match i {
        IDX_PLAYER_IS_SEATED => Some(usize::from(binding.is_seated)),
        IDX_IS_CAM_OR_PLAYER_SHIP => {
            let allows = cam_allows?;
            if !allows {
                return Some(0);
            }
            if arg_rcx != 0 && arg_rcx as u64 == binding.occupied_ship_ptr {
                Some(usize::from(binding.show_own_exterior))
            } else {
                Some(1)
            }
        }
        IDX_OWNED_BY_PLAYER_OR_SHIP => {
            if arg_rcx == 0 {
                return Some(0);
            }
            if arg_rcx as u64 == binding.occupied_ship_ptr {
                return Some(1);
            }
            if binding.p1_occupied_ship_ptr != binding.occupied_ship_ptr
                && arg_rcx as u64 == binding.p1_occupied_ship_ptr
            {
                return Some(usize::from(binding.p1_ship_player_owned));
            }
            None
        }
        IDX_SHOULD_RENDER_FOR_PLAYER => {
            if arg_rcx != 0 && arg_rcx as u64 == binding.ancestor_54_ptr {
                Some(usize::from(binding.show_own_interior))
            } else {
                None
            }
        }
        IDX_WEAPON_AIM_INDICATOR if binding.input_flight_control == 0 => Some(0),
        IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE
            if arg_rcx != 0
                && (arg_rcx as u64 == binding.p1_ptr || arg_rcx as u64 == binding.pk_ptr) =>
        {
            Some(usize::from(binding.autopilot_target == 0 && binding.can_show_docking_guidance != 0))
        }
        _ => None,
    }
}

/// Substitute `rcx = pk_ptr` for component-argument hooks called with `slot 1`'s canonical player object.
pub(super) fn redirect_player_rcx(i: usize, binding: &PresBinding, arg_rcx: usize) -> Option<usize> {
    match i {
        IDX_ENTITY_FORWARD_CONTROLLED
        | IDX_ENTITY_CONTROLLED_OR_PARENT
        | IDX_WALKABLE_ROOM
        | IDX_COMP_PARENT_CHECK
        | IDX_GET_LOCAL_TRANSFORM
        | IDX_ANCESTOR_TRANSFORM_CHECK
            if binding.pk_ptr != 0 && arg_rcx != 0 && arg_rcx as u64 == binding.p1_ptr =>
        {
            Some(binding.pk_ptr as usize)
        }
        _ => None,
    }
}

/// Pure Mode 2 player-pointer redirect for mid-function hooks (`M0..M3`, `M6`, `M7`).
pub(super) fn eval_mid_player_or(binding: &PresBinding, current: usize) -> usize {
    if current != 0 && current as u64 == binding.p1_ptr && binding.pk_ptr != 0 {
        binding.pk_ptr as usize
    } else {
        current
    }
}

/// Pure Mode 2 player-pointer redirect for `M17` (`0x5365d5`): `0` when on foot, else `pk_ptr`.
pub(super) fn eval_mid_player_if_controlled(binding: &PresBinding, current: usize) -> usize {
    if current != 0 && current as u64 == binding.p1_ptr {
        if binding.controlled_ship_ptr == 0 {
            0
        } else if binding.pk_ptr != 0 {
            binding.pk_ptr as usize
        } else {
            current
        }
    } else {
        current
    }
}

/// Pure Mode 2 parent-pointer redirect for mid-function site `M4` (`0x3c9465`).
pub(super) fn eval_mid_parent_or(binding: &PresBinding, current: usize) -> Option<usize> {
    if current != 0 && current as u64 == binding.p1_ptr { Some(binding.parent_ptr as usize) } else { None }
}

/// Pure Mode 2 control-position comparator for mid-function site `M5` (`0x77a335`).
pub(super) fn eval_mid_standing_cmp(
    binding: &PresBinding,
    player: usize,
    standing_pos: u32,
    p1_pos: u32,
) -> u32 {
    if player != 0 && player as u64 == binding.p1_ptr {
        if binding.control_position == standing_pos { p1_pos } else { p1_pos ^ 1 }
    } else {
        standing_pos
    }
}

/// Mid-function helper called by `StubBytes::saving` on `M0..M3`, `M6`, `M7`: redirects `p1` to `pk`.
pub(super) extern "C" fn mid_player_or_hook(current: usize) -> usize {
    let Some(binding) = BINDINGS.current() else {
        return current;
    };
    if super::mode_now() != 2 {
        return current;
    }
    let next = eval_mid_player_or(&binding, current);
    if next != current {
        MID_SERVED.fetch_add(1, Relaxed);
    }
    next
}

/// Mid-function helper called by `StubBytes::saving` on `M4` (`0x3c9465`): serves Client 2's `parent_ptr`.
pub(super) extern "C" fn mid_player_parent_or_hook(current: usize) -> usize {
    if let Some(binding) = BINDINGS.current()
        && super::mode_now() == 2
        && let Some(parent) = eval_mid_parent_or(&binding, current)
    {
        MID_SERVED.fetch_add(1, Relaxed);
        return parent;
    }
    if current == 0 {
        return 0;
    }
    Address::new(current).offset(COMPONENT_PARENT).read::<u64>().unwrap_or(0) as usize
}

/// Mid-function helper called by `StubBytes::saving` on `M5` (`0x77a335`): uses frozen `PresBinding` (no TOCTOU).
pub(super) extern "C" fn mid_standing_pos_cmp_hook(player_addr: usize) -> usize {
    if let Some(binding) = BINDINGS.current()
        && super::mode_now() == 2
        && player_addr != 0
        && player_addr as u64 == binding.p1_ptr
    {
        MID_SERVED.fetch_add(1, Relaxed);
        return eval_mid_standing_cmp(
            &binding,
            player_addr,
            binding.standing_position,
            binding.p1_control_position,
        ) as usize;
    }
    image::read_global::<u32>(&player::global::CONTROL_POSITION_NONE).unwrap_or(0) as usize
}

/// Mid-function helper called by `StubBytes::saving` on `M12` (`0x775fe0`): returns Client 2's guidance record.
pub(super) extern "C" fn mid_active_guidance_hook(_unused: usize) -> usize {
    if let Some(binding) = BINDINGS.current()
        && super::mode_now() == 2
    {
        MID_SERVED.fetch_add(1, Relaxed);
        return binding.guidance_record_ptr as usize;
    }
    crate::players::missions::mission_owners::active_guidance_record() as usize
}

/// Mid-function helper called by `StubBytes::saving` on `M17` (`0x5365d5`): redirects `p1` to `0` (on foot) or `pk`.
pub(super) extern "C" fn mid_player_if_controlled_hook(current: usize) -> usize {
    let Some(binding) = BINDINGS.current() else {
        return current;
    };
    if super::mode_now() != 2 {
        return current;
    }
    let next = eval_mid_player_if_controlled(&binding, current);
    if next != current {
        MID_SERVED.fetch_add(1, Relaxed);
    }
    next
}

/// Dispatch one 4-argument hook call in Mode 1 (verify) or Mode 2 (active).
fn through4(i: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let original = sites::original4(i);
    let Some(binding) = BINDINGS.current() else {
        return original(a, b, c, d);
    };
    let mode = super::mode_now();
    if mode == 1 {
        let actual = original(a, b, c, d);
        if let Some(expected_ptr) = eval_out_ptr(i, &binding, a) {
            if let Some(got_ptr) = read_out_ptr(b) {
                record_verify(i, got_ptr == expected_ptr);
            }
        } else {
            let cam = (i == IDX_IS_CAM_OR_PLAYER_SHIP).then(|| camera_chain_allows(b, a)).flatten();
            if let Some(expected_val) = eval_predicate(i, &binding, a, cam) {
                record_verify(i, (actual & 0xff) == (expected_val & 0xff));
            }
        }
        return actual;
    }
    if mode != 2 {
        return original(a, b, c, d);
    }
    if let Some(ptr) = eval_out_ptr(i, &binding, a)
        && let Some(out) = write_out_ptr(b, ptr)
    {
        SERVED[i].fetch_add(1, Relaxed);
        return out;
    }
    let cam = (i == IDX_IS_CAM_OR_PLAYER_SHIP).then(|| camera_chain_allows(b, a)).flatten();
    if let Some(val) = eval_company(i, &binding, a).or_else(|| eval_predicate(i, &binding, a, cam)) {
        SERVED[i].fetch_add(1, Relaxed);
        return val;
    }
    if let Some(pk) = redirect_player_rcx(i, &binding, a) {
        SERVED[i].fetch_add(1, Relaxed);
        return original(pk, b, c, d);
    }
    original(a, b, c, d)
}

/// Dispatch the 5-argument hook (`0x55b2d0`) preserving the caller's 5th stack argument verbatim.
fn through5(i: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    let original = sites::original5(i);
    let Some(binding) = BINDINGS.current() else {
        return original(a, b, c, d, e);
    };
    if super::mode_now() == 2
        && let Some(pk) = redirect_player_rcx(i, &binding, a)
    {
        SERVED[i].fetch_add(1, Relaxed);
        return original(pk, b, c, d, e);
    }
    original(a, b, c, d, e)
}

/// Dispatch the timed hook (`0x7461c0`): the time goes on in `xmm2`, where X4's movement controllers read it.
pub(super) fn through_timed(
    original: RawTimed,
    i: usize,
    a: usize,
    b: usize,
    time: f64,
    d: usize,
    e: usize,
) -> usize {
    let Some(binding) = BINDINGS.current() else {
        return original(a, b, time, d, e);
    };
    if super::mode_now() == 2
        && let Some(pk) = redirect_player_rcx(i, &binding, a)
    {
        SERVED[i].fetch_add(1, Relaxed);
        return original(pk, b, time, d, e);
    }
    original(a, b, time, d, e)
}

/// Dispatch the 7-argument hook (`0x3d8cd0`) redirecting `rcx` or `r8` when matching `slot 1`'s player.
pub(super) fn through7(original: Raw7, i: usize, args: [usize; 7]) -> usize {
    let [a, b, c, d, e, f, g] = args;
    let Some(binding) = BINDINGS.current() else {
        return original(a, b, c, d, e, f, g);
    };
    if super::mode_now() == 2 && binding.pk_ptr != 0 {
        let next_a = redirect_player_rcx(i, &binding, a).unwrap_or(a);
        let next_c = redirect_player_rcx(i, &binding, c).unwrap_or(c);
        if next_a != a || next_c != c {
            SERVED[i].fetch_add(1, Relaxed);
            return original(next_a, b, next_c, d, e, f, g);
        }
    }
    original(a, b, c, d, e, f, g)
}

/// Generate one `extern "C"` wrapper per `Raw4` site plus the `Raw5`, `RawTimed` and `Raw7` wrappers.
macro_rules! wrappers4 {
    ($($name:ident = $i:path;)*) => {
        $(
            /// Entry wrapper for `PresContext` site `$i`.
            extern "C" fn $name(a: usize, b: usize, c: usize, d: usize) -> usize {
                through4($i, a, b, c, d)
            }
        )*

        /// Entry wrapper for 5-argument site `0x55b2d0` (`Entity::ForwardControlled`).
        extern "C" fn entity_forward_controlled_hook(
            a: usize,
            b: usize,
            c: usize,
            d: usize,
            e: usize,
        ) -> usize {
            through5(IDX_ENTITY_FORWARD_CONTROLLED, a, b, c, d, e)
        }

        /// Entry wrapper for timed site `0x7461c0` (`Positional::GetLocalTransform`).
        extern "C" fn get_local_transform_hook(
            a: usize,
            b: usize,
            time: f64,
            d: usize,
            e: usize,
        ) -> usize {
            let original = sites::original_timed(IDX_GET_LOCAL_TRANSFORM);
            through_timed(original, IDX_GET_LOCAL_TRANSFORM, a, b, time, d, e)
        }

        /// Entry wrapper for 7-argument site `0x3d8cd0` (`Component::AncestorTransformCheck`).
        extern "C" fn ancestor_transform_check_hook(
            a: usize,
            b: usize,
            c: usize,
            d: usize,
            e: usize,
            f: usize,
            g: usize,
        ) -> usize {
            let original = sites::original7(IDX_ANCESTOR_TRANSFORM_CHECK);
            through7(original, IDX_ANCESTOR_TRANSFORM_CHECK, [a, b, c, d, e, f, g])
        }

        /// Entry wrapper for `FirstPersonController::GetPose` (`0xd81ec0`, vtable-free helper `pilot_eye`).
        extern "C" fn fpc_pose_hook(this: usize, out: usize, time: f64, overwrite: u8) {
            let original = sites::original_fpc_pose();
            if crate::players::camera::pilot_eye::try_helper_pose(original, this, out, time, overwrite) {
                SERVED[IDX_FPC_GET_POSE].fetch_add(1, Relaxed);
                return;
            }
            original(this, out, time, overwrite);
        }

        /// Return the typed `Code` pointer for site `i` in `SPECS` order.
        pub(super) fn wrapper(i: usize) -> Option<Code> {
            match i {
                IDX_ENTITY_FORWARD_CONTROLLED => Some(Code::of::<Raw5>(entity_forward_controlled_hook)),
                IDX_GET_LOCAL_TRANSFORM => Some(Code::of::<RawTimed>(get_local_transform_hook)),
                IDX_ANCESTOR_TRANSFORM_CHECK => Some(Code::of::<Raw7>(ancestor_transform_check_hook)),
                IDX_FPC_GET_POSE => Some(Code::of::<PoseFn>(fpc_pose_hook)),
                $($i => Some(Code::of::<Raw4>($name)),)*
                _ => None,
            }
        }
    };
}

wrappers4! {
    is_cam_or_player_ship_hook = IDX_IS_CAM_OR_PLAYER_SHIP;
    get_player_controlled_ship_hook = IDX_GET_PLAYER_CONTROLLED_SHIP;
    owned_by_player_or_ship_hook = IDX_OWNED_BY_PLAYER_OR_SHIP;
    get_player_soft_target_hook = IDX_GET_PLAYER_SOFT_TARGET;
    get_player_soft_target_obj_hook = IDX_GET_PLAYER_SOFT_TARGET_OBJ;
    should_render_for_player_hook = IDX_SHOULD_RENDER_FOR_PLAYER;
    player_is_seated_hook = IDX_PLAYER_IS_SEATED;
    entity_controlled_or_parent_hook = IDX_ENTITY_CONTROLLED_OR_PARENT;
    weapon_aim_indicator_hook = IDX_WEAPON_AIM_INDICATOR;
    walkable_room_hook = IDX_WALKABLE_ROOM;
    comp_parent_check_hook = IDX_COMP_PARENT_CHECK;
    get_player_ancestor_58_hook = IDX_GET_PLAYER_ANCESTOR_58;
    comp_ancestor_75_hook = IDX_COMP_ANCESTOR_75;
    comp_ancestor_58_hook = IDX_COMP_ANCESTOR_58;
    get_player_ancestor_6d33_hook = IDX_GET_PLAYER_ANCESTOR_6D33;
    player_can_show_docking_guidance_hook = IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE;
}
