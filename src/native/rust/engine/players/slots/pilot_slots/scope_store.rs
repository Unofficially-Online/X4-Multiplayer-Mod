//! The slot scope's store and answers: which slot a controller is, the vtable copies, the block swapped
//! with X4's universe player (the image regions of the scope classes, the virtual players' table order), its
//! hashes and first block, the global part and the answers taken at a scope's exit, the routes of slots
//! 6/7/10. The scope's state stays C (scope_state.h: the status row, the hooks and
//! the tests read them by name).
use core::ffi::c_void;

use x4::Address;
use x4::call::vtable_entry_of_live;
use x4::data::{player, player_controller};
use x4::facts::Global;
use x4::image;

use super::c_api::{self, PslotSlot};
use super::types::{PLAYER_SLOTS, RETIRED};

/// The input bank's floats from the input rotation on: 20 floats (C's literal bounds).
const BANK_FLOATS: u32 = 20 * 4;
/// FNV-1a 32's start (the bank's diagnostics hash, comparable between clients).
const FNV32_START: u32 = 2_166_136_261;
/// FNV-1a 32's prime.
const FNV32_PRIME: u32 = 16_777_619;
/// FNV-1a 64's start (the scope's hash over the live regions, vpl_fnv's chain).
const FNV64_START: u64 = 0xcbf2_9ce4_8422_2325;

/// The PlayerController's assist getter (vfunc 49): (this, which) -> the answer.
type AssistFn = extern "C" fn(*mut c_void, u8) -> u8;
/// The PlayerController's agent mode getter (vfunc 50).
type AgentModeFn = extern "C" fn(*mut c_void) -> u8;

/// One image region of the scope classes: its 9.00 RVA, its size, whether it is SIM (taken from the canonical
/// block at a first store).
#[derive(Clone, Copy)]
struct Region {
    /// The region's 9.00 RVA.
    offset: u32,
    /// Its bytes.
    size: u32,
    /// A SIM region (else DEVICE or LOCAL).
    sim: bool,
}

/// The scope classes' image regions, in the table's order.
fn regions() -> impl Iterator<Item = Region> {
    (0..c_api::region_count()).filter(|&i| c_api::region_in_scope(i) != 0).map(|i| Region {
        offset: c_api::region_offset(i),
        size: c_api::region_size(i),
        sim: c_api::region_sim(i) != 0,
    })
}

/// A global of X4's image from pilot native's base (C's X4B(pnat_base, rva)).
fn global_at(global: &Global) -> Address {
    image::address_in(c_api::native_base(), global.rva)
}

/// The frame's own thread: X4's UI thread (C's pslot_frame_thread).
pub fn frame_thread() -> bool {
    c_api::on_ui_thread() != 0
}

/// The running build's PlayerController vtable for a slot's private copy, else the vtable itself (C's
/// pslot_canonical_vtable).
pub fn canonical_vtable(vtable: usize) -> usize {
    if (2..=PLAYER_SLOTS).any(|k| c_api::slot_vtable_copy(k).value() == vtable) {
        return image::address_in(c_api::vtable_base(), player_controller::global::VTABLE.rva).value();
    }
    vtable
}

/// The vtable is one of the slots' private copies (C's pslot_vtable_is_copy).
pub fn vtable_is_copy(vtable: usize) -> bool {
    canonical_vtable(vtable) != vtable
}

/// The slot 2..N whose PlayerController this is, 0 none (C's pslot_of).
pub fn of(controller: *const c_void) -> u32 {
    if controller.is_null() {
        return 0;
    }
    (2..=PLAYER_SLOTS)
        .find(|&k| c_api::record_controller(c_api::slot_record(k).cast_const()).value() == controller.addr())
        .unwrap_or(0)
}

/// A controller left with its dying ship (pslot_retire): its scoped entries do nothing (C's
/// pslot_is_retired).
pub fn is_retired(controller: *const c_void) -> bool {
    !controller.is_null()
        && (2..=PLAYER_SLOTS)
            .any(|k| (0..RETIRED).any(|i| c_api::slot_retired(k, i).value() == controller.addr()))
}

/// Live <-> store over the scope classes' regions (table order): the bytes swapped, -1 when the store's
/// length does not match them (C's pslot_exchange).
pub fn exchange(store: Address, length: u32) -> i32 {
    let mut n = 0u32;
    for r in regions() {
        if n + r.size > length {
            return -1;
        }
        let at = image::address_in(c_api::native_base(), r.offset);
        for j in 0..r.size as usize {
            let kept = store.offset(n as usize + j);
            let t = at.offset(j).load_plain::<u8>();
            at.offset(j).store_plain(kept.load_plain::<u8>());
            kept.store_plain(t);
        }
        n += r.size;
    }
    if n == length { n as i32 } else { -1 }
}

/// Diagnostics: FNV of slot k's stored input bank floats, comparable between clients; 0 when the layout does
/// not hold them in one region (C's pslot_bank_fnv).
pub fn bank_fnv(s: *const PslotSlot) -> u32 {
    let floats = player_controller::global::INPUT_ROTATION.rva;
    let length = c_api::record_length(s);
    let mut n = 0u32;
    for r in regions() {
        if r.offset <= floats && r.offset + r.size >= floats + BANK_FLOATS && n + r.size <= length {
            let p = c_api::record_store(s).offset((n + (floats - r.offset)) as usize);
            return (0..BANK_FLOATS as usize).fold(FNV32_START, |h, j| {
                (h ^ u32::from(p.offset(j).load_plain::<u8>())).wrapping_mul(FNV32_PRIME)
            });
        }
        n += r.size;
    }
    0
}

/// One byte of slot k's stored bank by its RVA; None when slot k has no seat or the layout does not hold it
/// (C's pslot_bank_u8).
pub fn bank_u8(slot: u32, rva: u32) -> Option<u8> {
    if !(2..=PLAYER_SLOTS).contains(&slot) {
        return None;
    }
    let s = c_api::slot_record(slot).cast_const();
    if c_api::record_seated(s) == 0 {
        return None;
    }
    let length = c_api::record_length(s);
    let mut n = 0u32;
    for r in regions() {
        if r.offset <= rva && rva < r.offset + r.size && n + r.size <= length {
            return Some(c_api::record_store(s).offset((n + (rva - r.offset)) as usize).load_plain::<u8>());
        }
        n += r.size;
    }
    None
}

/// Slot k's own player P_k, NULL outside 2..N (C's pslot_own_player).
pub fn own_player(slot: u32) -> Address {
    if (2..=PLAYER_SLOTS).contains(&slot) { c_api::slot_player(slot) } else { Address::NULL }
}

/// FNV-1a 64 over the live scope regions (C's pslot_hash).
pub fn hash() -> u64 {
    regions().fold(FNV64_START, |h, r| {
        c_api::fnv(image::address_in(c_api::native_base(), r.offset).as_c(), r.size as usize, h)
    })
}

/// Slot k's first block (C's pslot_store_init): SIM from the canonical block, DEVICE zero, LOCAL fixed (the
/// controls started and the contexts requested at 1); its length, 0 when the regions do not fit the block.
pub fn store_init(store: Address) -> u32 {
    let started = player_controller::global::INPUT_CONTROLS_STARTED.rva;
    let requested = player_controller::global::INPUT_CONTEXTS_REQUESTED.rva;
    let mut n = 0u32;
    for r in regions() {
        if n + r.size > c_api::block_max() {
            return 0;
        }
        let from = image::address_in(c_api::native_base(), r.offset);
        for j in 0..r.size as usize {
            let byte = if r.sim { from.offset(j).load_plain::<u8>() } else { 0 };
            store.offset(n as usize + j).store_plain(byte);
        }
        if r.offset == started || r.offset == requested {
            store.offset(n as usize).store_plain(1u8);
        }
        n += r.size;
    }
    n
}

/// The controller's assist getter (vfunc 49) with `which`.
fn assist(controller: *mut c_void, which: u8) -> u8 {
    vtable_entry_of_live::<AssistFn>(controller, player_controller::slot::ASSIST)(controller, which)
}

/// The global part of X4's player branch test (its own controller test stays live): autopilot, or no flight
/// control with assist outside a highway; read in the scope that owns the globals (C's pslot_global_part).
pub fn global_part(controller: *mut c_void) -> bool {
    if global_at(&player::global::AUTOPILOT_SHIP_ID).load_plain::<u64>() != 0 {
        return true;
    }
    global_at(&player_controller::global::INPUT_FLIGHT_CONTROL).load_plain::<u8>() == 0
        && assist(controller, 0) != 0
        && global_at(&player::global::ON_HIGHWAY).load_plain::<u8>() == 0
}

/// The same parts as bits (status s<k>=): a slot whose answer differs between clients names its part (C's
/// pslot_global_parts).
pub fn global_parts(controller: *mut c_void) -> u32 {
    u32::from(global_at(&player::global::AUTOPILOT_SHIP_ID).load_plain::<u64>() != 0)
        | u32::from(global_at(&player_controller::global::INPUT_FLIGHT_CONTROL).load_plain::<u8>() != 0) << 1
        | u32::from(assist(controller, 0) != 0) << 2
        | u32::from(global_at(&player::global::ON_HIGHWAY).load_plain::<u8>() != 0) << 3
}

/// Slot k's answers for readers outside its scope: the stock getters run in the scope that owns the state,
/// at its exit, each kept as it comes (C's pslot_take_answers).
pub fn take_answers(s: *const PslotSlot) {
    let controller = c_api::record_controller(s).as_c().cast::<c_void>();
    c_api::record_assist_set(s, 0, assist(controller, 0));
    c_api::record_assist_set(s, 1, assist(controller, 1));
    let agent_mode = vtable_entry_of_live::<AgentModeFn>(controller, player_controller::slot::AGENT_MODE);
    let agent = agent_mode(controller);
    c_api::record_agent_mode_set(s, agent);
    let no_highway = global_at(&player::global::ON_HIGHWAY).load_plain::<u8>() == 0;
    c_api::record_no_highway_set(s, u8::from(no_highway));
    let throttle = global_at(&player_controller::global::CONTROLS_THROTTLE_SMOOTHED).load_plain::<f32>();
    c_api::record_throttle_set(s, throttle);
}

/// Slots 6/7/10 of the slot's vtable copy: X4's own while live, else the agent's or the player's branch by
/// the last exit's global part (C's pslot_set_routes).
pub fn set_routes(s: *const PslotSlot, live: bool) {
    // (the doc, continued) Slot 6's player branch resumes inside X4's pose function past its entry: once
    // perf::pose_guard holds that entry, the branch goes through the guard too (the same pose-map lock).
    for i in 0..3 {
        let to = if live {
            c_api::fn_original(i)
        } else if c_api::record_authority(s) != 0 {
            c_api::fn_agent(i)
        } else {
            crate::perf::pose_guard::player_route(i, c_api::fn_player(i))
        };
        c_api::record_route_exchange(s, i, to);
    }
}
