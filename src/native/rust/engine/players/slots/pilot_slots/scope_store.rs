//! The slot scope's store and answers: which slot a controller is, the vtable copies, the block swapped
//! with X4's universe player (the image regions of the scope classes, the virtual players' table order), its
//! hashes and first block, the global part and the answers taken at a scope's exit, the routes of slots
//! 6/7/10. The scope's state stays C (scope_state.h: the status row, the hooks and
//! the tests read them by name).
use core::ffi::c_void;

use x4::Address;
use x4::call::vtable_entry_of_live;
use x4::data::{
    component, options, player, player_controller, player_input, x_lib_object::proposed as reference,
};
use x4::facts::Global;
use x4::mem::Plain;
use x4::{Cell, image, math};

use super::c_api::{self, PslotSlot};
use super::types::{PLAYER_SLOTS, RETIRED};
use crate::perf::pipe_hud;

/// The input bank's floats from the input rotation on: 20 floats (C's literal bounds).
const BANK_FLOATS: u32 = 20 * 4;
/// A roll input below this is none (X4's own bound).
const NO_INPUT: f32 = 0.0001;
/// FNV-1a 32's start (the bank's diagnostics hash, comparable between clients).
const FNV32_START: u32 = 2_166_136_261;
/// FNV-1a 32's prime.
const FNV32_PRIME: u32 = 16_777_619;
/// FNV-1a 64's start (the scope's hash over the live regions, vpl_fnv's chain).
const FNV64_START: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a 64's prime.
const FNV64_PRIME: u64 = 0x0100_0000_01b3;

/// The PlayerController's assist getter (vfunc 49): (this, which) -> the answer.
type AssistFn = extern "C" fn(*mut c_void, u8) -> u8;
/// The PlayerController's agent mode getter (vfunc 50).
type AgentModeFn = extern "C" fn(*mut c_void) -> u8;

/// One image region of the scope classes: its 9.00 RVA, its size, whether it is SIM (taken from the canonical
/// block at a first store), and whether it holds a refcounted component pointer (environment_zone).
#[derive(Clone, Copy)]
struct Region {
    /// The region's 9.00 RVA.
    offset: u32,
    /// Its bytes.
    size: u32,
    /// A SIM region (else DEVICE or LOCAL).
    sim: bool,
    /// A component SharedPtr (must never be aliased without AddRef).
    pointer: bool,
}

/// The scope classes' image regions, in the table's order.
fn regions() -> impl Iterator<Item = Region> {
    (0..c_api::region_count()).filter(|&i| c_api::region_in_scope(i) != 0).map(|i| Region {
        offset: c_api::region_offset(i),
        size: c_api::region_size(i),
        sim: c_api::region_sim(i) != 0,
        pointer: c_api::region_pointer(i) != 0,
    })
}

/// Bytes that stand side by side both in X4's image and in a slot's store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Run {
    /// Where X4 has them.
    at: Address,
    /// How many.
    size: usize,
}

/// More runs than X4's image has regions (they make 8).
const MOST_RUNS: usize = 40;
/// The scope classes' regions, joined: some forty scopes are opened in every step, and a scope goes over them four times.
static RUNS: [Cell<Run>; MOST_RUNS] = [const { Cell::new(Run { at: Address::NULL, size: 0 }) }; MOST_RUNS];
/// The image they were found in, how many there are, their bytes (the frame thread's; the table of regions never changes).
static FOUND: Cell<(Address, usize, usize)> = Cell::new((Address::NULL, 0, 0));

/// Regions in the store's order to runs, each to `put`; how many, and their bytes. What `put` has no room for is left out of
/// both: the bytes are then not a store's, and no scope opens.
fn join(regions: impl Iterator<Item = Run>, mut put: impl FnMut(usize, Run) -> bool) -> (usize, usize) {
    let (mut count, mut bytes) = (0, 0);
    let mut last: Option<Run> = None;
    for next in regions {
        let joined = last.filter(|run| run.at.offset(run.size) == next.at);
        let run = joined.map_or(next, |run| Run { size: run.size + next.size, ..run });
        let n = if joined.is_some() { count - 1 } else { count };
        if !put(n, run) {
            break;
        }
        (count, bytes, last) = (n + 1, bytes + next.size, Some(run));
    }
    (count, bytes)
}

/// The runs of the image that pilot native has, and their bytes.
fn runs() -> (impl Iterator<Item = Run>, usize) {
    let base = c_api::native_base();
    if FOUND.get().0 != base {
        let of_image =
            regions().map(|r| Run { at: image::address_in(base, r.offset), size: r.size as usize });
        let (count, bytes) = join(of_image, |n, run| RUNS.get(n).map(|cell| cell.set(run)).is_some());
        FOUND.set((base, count, bytes));
    }
    let (_, count, bytes) = FOUND.get();
    (RUNS.iter().take(count).map(Cell::get), bytes)
}

/// A run's bytes in the widest steps they have: `each` gets a place in the run and its width, 8, 4 or 1.
#[inline(always)]
fn steps(size: usize, mut each: impl FnMut(usize, usize)) {
    let mut at = 0;
    for width in [8, 4, 1] {
        while at + width <= size {
            each(at, width);
            at += width;
        }
    }
}

/// What stands at `live` and at `kept` changes places.
#[inline(always)]
fn swap<T: Plain>(live: Address, kept: Address) {
    let was = live.load_plain::<T>();
    live.store_plain(kept.load_plain::<T>());
    kept.store_plain(was);
}

/// A run and its place in a store change their bytes.
fn swap_run(run: Run, store: Address) {
    steps(run.size, |at, width| {
        let (live, kept) = (run.at.offset(at), store.offset(at));
        match width {
            8 => swap::<u64>(live, kept),
            4 => swap::<u32>(live, kept),
            _ => swap::<u8>(live, kept),
        }
    });
}

/// FNV-1a's step over a run, by words where it has them.
fn mark_run(mark: u64, run: Run) -> u64 {
    let mut mark = mark;
    steps(run.size, |at, width| {
        let live = run.at.offset(at);
        let word = match width {
            8 => live.load_plain::<u64>(),
            4 => u64::from(live.load_plain::<u32>()),
            _ => u64::from(live.load_plain::<u8>()),
        };
        mark = (mark ^ word).wrapping_mul(FNV64_PRIME);
    });
    mark
}

/// A number for the live bytes of the scope classes: another one when any of them has changed. Only ever compared with
/// itself, at a scope's two ends (`hash` is the one that C's tests know, a byte at a time).
pub(super) fn mark() -> u64 {
    runs().0.fold(FNV64_START, mark_run)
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
/// length does not match them, then nothing is (C's pslot_exchange).
pub fn exchange(store: Address, length: u32) -> i32 {
    let (runs, bytes) = runs();
    if bytes != length as usize {
        return -1;
    }
    runs.fold(0, |n, run| {
        swap_run(run, store.offset(n));
        n + run.size
    }) as i32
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

/// Where a slot's store keeps `bytes` of the image by their RVA, None when no region of the layout holds
/// them (C's pslot_stored).
fn stored(s: *const PslotSlot, rva: u32, bytes: u32) -> Option<Address> {
    let length = c_api::record_length(s);
    let mut n = 0u32;
    for r in regions() {
        if r.offset <= rva && rva + bytes <= r.offset + r.size && n + r.size <= length {
            return Some(c_api::record_store(s).offset((n + (rva - r.offset)) as usize));
        }
        n += r.size;
    }
    None
}

/// Slot k's record while it is seated.
fn seated(slot: u32) -> Option<*const PslotSlot> {
    let s = (2..=PLAYER_SLOTS).contains(&slot).then(|| c_api::slot_record(slot).cast_const())?;
    (c_api::record_seated(s) != 0).then_some(s)
}

/// One byte of slot k's stored bank by its RVA; None when slot k has no seat or the layout does not hold it
/// (C's pslot_bank_u8).
pub fn bank_u8(slot: u32, rva: u32) -> Option<u8> {
    Some(stored(seated(slot)?, rva, 1)?.load_plain::<u8>())
}

/// Every player's words are where they belong, slot 1's in X4's place and the others' in their stores: no scope is open, and no other
/// player's picture is being made. A UI move on the helper has such a picture's scope open over the same bytes, which this thread
/// does not see (`presentation_open` is each thread's own): it is over after this, as it is for `scope::enter`.
fn all_are_home() -> bool {
    if c_api::presentation_open() == 0 {
        pipe_hud::join_now();
    }
    c_api::scope_slot() == 0 && c_api::presentation_open() == 0
}

/// What a slot's store has in one region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stored {
    /// A number of its bytes,
    Number(u64),
    /// or the component it points to, null: none.
    Component(Address),
}

/// Outside every scope: the regions that the simulation has of slot `slot`, in the table's order, to `note`. Slot 1's are X4's own,
/// which are live there. Nothing: slot k has no seat, or not `all_are_home`.
pub(crate) fn sim_regions(slot: u32, mut note: impl FnMut(Stored)) {
    let s = seated(slot);
    if slot != 1 && s.is_none() || !all_are_home() {
        return;
    }
    let mut n = 0;
    for r in regions() {
        let at = match s {
            Some(s) if n + r.size > c_api::record_length(s) => return,
            Some(s) => c_api::record_store(s).offset(n as usize),
            None => image::address_in(c_api::native_base(), r.offset),
        };
        if r.sim && r.pointer {
            note(Stored::Component(at.load_plain::<Address>()));
        } else if r.sim {
            note(Stored::Number(c_api::fnv(at.as_c(), r.size as usize, FNV64_START)));
        }
        n += r.size;
    }
}

/// How far slot k's throttle is open (its setpoint), None when no controller of its flies a ship (C's
/// pslot_throttle).
pub fn throttle(slot: u32) -> Option<f32> {
    let s = seated(slot).filter(|&s| !c_api::record_controller(s).is_null())?;
    Some(stored(s, player_input::global::THROTTLE_SETPOINT.rva, 4)?.load_plain::<f32>())
}

/// Slot k's throttle opened as far as it was at the save, as X4's constructor does for its own player at a load
/// (0xd83de0): the setpoint, and the bound byte 0, else the next update takes the setpoint from the ship's speed
/// (C's pslot_throttle_open).
pub fn throttle_open(slot: u32, setpoint: f32) -> bool {
    let s = c_api::slot_record(slot).cast_const();
    let at = stored(s, player_input::global::THROTTLE_SETPOINT.rva, 4);
    let bound = stored(s, player_controller::global::BANK_BOUND.rva, 1);
    let (false, Some(at), Some(bound)) = (c_api::record_controller(s).is_null(), at, bound) else {
        return false;
    };
    at.store_plain(setpoint);
    bound.store_plain(0u8);
    true
}

/// How far a player has the throttle open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Throttle {
    /// As the player wants it, from -1 to 1,
    pub(crate) wanted: f32,
    /// how far their ship has followed (X4 opens it bit by bit),
    pub(crate) followed: f32,
    /// and whether X4 has it for a full stop.
    pub(crate) stops: bool,
}

/// Where slot k's throttle stands, outside every scope: as it is wanted, as it was followed, and the full stop. Slot 1's are X4's
/// own, which are live there. None: slot k has no seat or flies nothing, or not `all_are_home`.
fn throttle_words(slot: u32) -> Option<[Address; 3]> {
    let words = [
        &player_input::global::THROTTLE_SETPOINT,
        &player_controller::global::CONTROLS_THROTTLE_SMOOTHED,
        &player_controller::global::INPUT_FULL_STOP,
    ];
    if !all_are_home() {
        return None;
    }
    if slot == 1 {
        return Some(words.map(global_at));
    }
    let s = seated(slot).filter(|&s| !c_api::record_controller(s).is_null())?;
    let [wanted, followed, stops] = [(0, 4), (1, 4), (2, 1)].map(|(at, size)| stored(s, words[at].rva, size));
    Some([wanted?, followed?, stops?])
}

/// Slot k's throttle, see `throttle_words`.
pub(crate) fn throttle_now(slot: u32) -> Option<Throttle> {
    let [wanted, followed, stops] = throttle_words(slot)?;
    let [wanted, followed] = [wanted, followed].map(|at| at.load_plain::<f32>());
    Some(Throttle { wanted, followed, stops: stops.load_plain::<u8>() != 0 })
}

/// What X4 has written down of slot k's player, outside every scope: the ship that flies on its autopilot (a runtime ID; 0: none),
/// and how far the throttle is open, bit by bit. A seat that flies nothing has them, too. Else None as `throttle_words`.
pub(crate) fn pilot_words(slot: u32) -> Option<(u64, u32)> {
    if !all_are_home() {
        return None;
    }
    let (ship, throttle) = (&player::global::AUTOPILOT_SHIP_ID, &player_input::global::THROTTLE_SETPOINT);
    let [ship, throttle] = if slot == 1 {
        [ship, throttle].map(global_at)
    } else {
        let s = seated(slot)?;
        [stored(s, ship.rva, 8)?, stored(s, throttle.rva, 4)?]
    };
    Some((ship.load_plain::<u64>(), throttle.load_plain::<u32>()))
}

/// It becomes `own`, for the readers outside the slot's scope as well (`take_answers`).
pub(crate) fn put_throttle(slot: u32, own: Throttle) {
    let Some([wanted, followed, stops]) = throttle_words(slot) else { return };
    wanted.store_plain(own.wanted);
    followed.store_plain(own.followed);
    stops.store_plain(u8::from(own.stops));
    if let Some(s) = seated(slot) {
        c_api::record_throttle_set(s, own.followed);
    }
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

/// Release one owned XLib::SharedPtr<U::Component> reference (matches X4's 0xd8e126 / 0xd84a08 sequence).
/// Guarded reads skip synthetic/unmapped addresses in unit tests.
fn release_component_ref(object: Address) {
    release_component_ref_with(object, |a| a.read::<i32>(), |a| a.read::<Address>());
}

/// Testable core of `release_component_ref` with injectable guarded readers.
fn release_component_ref_with(
    object: Address,
    read_i32: impl Fn(Address) -> Option<i32>,
    read_addr: impl Fn(Address) -> Option<Address>,
) {
    if object.is_null() {
        return;
    }
    let Some(refs) = read_i32(object.offset(component::REFERENCE_COUNT)) else {
        return;
    };
    let Some(state) = read_i32(object.offset(component::REFERENCE_STATE)) else {
        return;
    };
    if refs <= 0 || state != 2 {
        return;
    }
    if object.offset(component::REFERENCE_COUNT).decrement_i32() != 0
        || object.offset(component::REFERENCE_STATE).compare_exchange_i32(2, 3) != 2
    {
        return;
    }
    let interface = object.offset(reference::XLIB_REFERENCE_INTERFACE);
    let Some(vtable) = read_addr(interface).filter(|v| !v.is_null()) else {
        return;
    };
    let Some(entry) = read_addr(vtable.offset(reference::slot::REFERENCE_INTERFACE_RELEASE.offset()))
        .filter(|e| !e.is_null())
    else {
        return;
    };
    type ReleaseFn = extern "C" fn(*mut c_void);
    if let Some(release) = entry.as_c_fn::<ReleaseFn>() {
        release(interface.value() as *mut c_void);
    }
}

/// Release and zero every owned pointer region (environment_zone) in `store` before overwriting or ending a seat
/// (C's pslot_store_release_pointers).
pub fn release_pointers(store: Address, length: u32) {
    if store.is_null() || length == 0 {
        return;
    }
    let mut n = 0u32;
    for r in regions() {
        if n + r.size > length {
            return;
        }
        if r.pointer && r.size == 8 {
            let slot = store.offset(n as usize);
            let object = slot.load_plain::<Address>();
            slot.store_plain(Address::NULL);
            release_component_ref(object);
        }
        n += r.size;
    }
}

/// Zero every pointer region and its paired environment flags in `store` without dereferencing (defensive clear
/// after copying `first`, and post-teardown cleanup in `drop_player`).
pub fn zero_pointers(store: Address, length: u32) {
    if store.is_null() || length == 0 {
        return;
    }
    let environment = player::global::ON_HIGHWAY.rva;
    let mut n = 0u32;
    for r in regions() {
        if n + r.size > length {
            return;
        }
        if r.pointer || r.offset == environment {
            for j in 0..r.size as usize {
                store.offset(n as usize + j).store_plain(0u8);
            }
        }
        n += r.size;
    }
}

/// Slot k's first block (C's pslot_store_init): SIM from the canonical block (except environment and its
/// refcounted environment_zone pointer, which start zeroed so UpdateEnvironment populates and addrefs slot k's own
/// zone without aliasing slot 1's SharedPtr), DEVICE zero, LOCAL fixed (the controls started and the contexts
/// requested at 1); its length, 0 when the regions do not fit the block.
pub fn store_init(store: Address) -> u32 {
    let started = player_controller::global::INPUT_CONTROLS_STARTED.rva;
    let requested = player_controller::global::INPUT_CONTEXTS_REQUESTED.rva;
    let environment = player::global::ON_HIGHWAY.rva;
    let mut n = 0u32;
    for r in regions() {
        if n + r.size > c_api::block_max() {
            return 0;
        }
        let copy_sim = r.sim && !r.pointer && r.offset != environment;
        let from = image::address_in(c_api::native_base(), r.offset);
        for j in 0..r.size as usize {
            let byte = if copy_sim { from.offset(j).load_plain::<u8>() } else { 0 };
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

/// Whether X4's autopilot of its own player rolls level (0xed09f0): the option, no roll input, the roll assist; read in
/// the scope that owns the globals.
pub fn rolls_level(controller: *mut c_void) -> bool {
    global_at(&options::global::OPTION_AUTOROLL).load_plain::<u8>() != 0
        && math::fabsf(global_at(&player_input::global::ROLL).load_plain::<f32>()) < NO_INPUT
        && assist(controller, 1) != 0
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

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// Regions side by side are one run, a gap begins the next; what has no room is no part of the bytes.
    #[test]
    fn regions_side_by_side_are_one_run() {
        let region = |at, size| Run { at: Address::new(at), size };
        let all = [region(0x100, 8), region(0x108, 1), region(0x109, 3), region(0x80, 4), region(0x84, 2)];
        let mut runs = [region(0, 0); 2];
        let mut put = |n: usize, run| runs.get_mut(n).map(|at| *at = run).is_some();
        assert_eq!(join(all.into_iter(), &mut put), (2, 18));
        assert_eq!(join([region(0x10, 1), region(0x20, 1), region(0x30, 1)].into_iter(), &mut put), (2, 2));
        assert_eq!(join(all.into_iter(), &mut put), (2, 18));
        assert_eq!(runs, [region(0x100, 12), region(0x80, 6)]);
    }

    /// Every length and every place of a run changes its bytes with the store's and gets them back; each of its bytes has a
    /// part in the mark.
    #[test]
    fn a_run_changes_places_with_its_store_to_the_last_byte() {
        for (start, size) in (0..9).flat_map(|start| (0..30).map(move |size| (start, size))) {
            let mut live: [u8; 48] = core::array::from_fn(|n| n as u8);
            let mut kept: [u8; 48] = core::array::from_fn(|n| 100 + n as u8);
            let (was_live, was_kept) = (live, kept);
            let run = Run { at: Address::new(live.as_mut_ptr() as usize + start), size };
            let store = Address::new(kept.as_mut_ptr() as usize + 3);
            let mark = mark_run(FNV64_START, run);
            swap_run(run, store);
            for n in 0..48 {
                let inside = (start..start + size).contains(&n);
                let now = Address::new(live.as_ptr() as usize + n).load_plain::<u8>();
                assert_eq!(now, if inside { was_kept[n - start + 3] } else { was_live[n] });
            }
            swap_run(run, store);
            assert_eq!(mark_run(FNV64_START, run), mark);
            for n in 0..size {
                swap::<u8>(run.at.offset(n), store);
                assert_ne!(mark_run(FNV64_START, run), mark);
                swap::<u8>(run.at.offset(n), store);
            }
            let now = |bytes: &[u8; 48], n| Address::new(bytes.as_ptr() as usize + n).load_plain::<u8>();
            assert!((0..48).all(|n| now(&live, n) == was_live[n] && now(&kept, n) == was_kept[n]));
        }
    }

    static RELEASED: AtomicUsize = AtomicUsize::new(0);
    static LAST_IFACE: AtomicUsize = AtomicUsize::new(0);

    extern "C" fn fake_release(iface: *mut c_void) {
        RELEASED.fetch_add(1, Ordering::SeqCst);
        LAST_IFACE.store(iface as usize, Ordering::SeqCst);
    }

    #[repr(C, align(16))]
    struct FakeZone {
        raw: [u8; 0x80],
    }

    #[test]
    fn release_component_ref_respects_xlib_refcount_and_state() {
        let vt: [usize; 1] = [fake_release as *const () as usize];
        let mut z = FakeZone { raw: [0; 0x80] };
        let base = Address::new(z.raw.as_mut_ptr() as usize);
        base.offset(reference::XLIB_REFERENCE_INTERFACE).store_plain(vt.as_ptr() as usize);
        base.offset(component::REFERENCE_COUNT).store_plain(2i32);
        base.offset(component::REFERENCE_STATE).store_plain(2i32);

        RELEASED.store(0, Ordering::SeqCst);
        LAST_IFACE.store(0, Ordering::SeqCst);

        let read_i32 = |a: Address| Some(a.load_plain::<i32>());
        let read_addr = |a: Address| Some(a.load_plain::<Address>());

        // Null is a no-op.
        release_component_ref_with(Address::NULL, read_i32, read_addr);
        assert_eq!(RELEASED.load(Ordering::SeqCst), 0);

        // Unreadable pointer is a safe no-op.
        release_component_ref_with(base, |_| None, |_| None);
        assert_eq!(base.offset(component::REFERENCE_COUNT).load_plain::<i32>(), 2);
        assert_eq!(RELEASED.load(Ordering::SeqCst), 0);

        // refs 2 -> 1: decrements count, keeps state 2, does not invoke ReleaseList push.
        release_component_ref_with(base, read_i32, read_addr);
        assert_eq!(base.offset(component::REFERENCE_COUNT).load_plain::<i32>(), 1);
        assert_eq!(base.offset(component::REFERENCE_STATE).load_plain::<i32>(), 2);
        assert_eq!(RELEASED.load(Ordering::SeqCst), 0);

        // refs 1 -> 0: decrements to 0, transitions state 2 -> 3, calls vtable[0](obj + 0x38).
        release_component_ref_with(base, read_i32, read_addr);
        assert_eq!(base.offset(component::REFERENCE_COUNT).load_plain::<i32>(), 0);
        assert_eq!(base.offset(component::REFERENCE_STATE).load_plain::<i32>(), 3);
        assert_eq!(RELEASED.load(Ordering::SeqCst), 1);
        assert_eq!(
            LAST_IFACE.load(Ordering::SeqCst),
            base.offset(reference::XLIB_REFERENCE_INTERFACE).value()
        );

        // Already state 3 (queued on ReleaseList): second release is a no-op.
        release_component_ref_with(base, read_i32, read_addr);
        assert_eq!(base.offset(component::REFERENCE_COUNT).load_plain::<i32>(), 0);
        assert_eq!(base.offset(component::REFERENCE_STATE).load_plain::<i32>(), 3);
        assert_eq!(RELEASED.load(Ordering::SeqCst), 1);
    }
}
