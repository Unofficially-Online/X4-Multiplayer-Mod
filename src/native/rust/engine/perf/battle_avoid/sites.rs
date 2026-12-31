//! Call-site hooks for `AvoidanceCacheRefresh` (`0xec78fa` in `Steering::Step` and `0xeb7d80` in
//! `Spline::Update`), private probe scratch vector (touching zero bytes on any X4 ship), X4 object
//! queries (radius, radar range, parent chain, ship size tier), and POD vector writer via `0xf236f0`.
//!
//! Leaves `0xeaf660` (`gravidar_shadow` / `path_transforms` whole-function pins) and `0xec92c0`
//! (`near_solver`) completely untouched. Installed lazily once at `boot_phase == 3`.
use core::sync::atomic::{
    AtomicU32,
    Ordering::{Acquire, Release},
};

use x4::data::{
    active_gravidar_unit, avoidance_cache, component, gravidar, ship, universe_id, universe_id_map,
};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::sync::X4Lock;
use x4::{Address, Cell, image};

use super::grid::MAX_ANCESTORS;
use super::math::{AvoidanceContact, Transform};

/// `AvoidanceCacheRefresh` (`611726: 0xeaf660`, `634655: 0xeaf780`).
const REFRESH_RVA: u32 = avoidance_cache::function::REFRESH.rva;
/// `std::vector<AvoidanceContact>::_Emplace_reallocate` (`611726: 0xf236f0`, `634655: 0xf23810`).
const GROW_FN: Function = Function::new(0x00f2_36f0, 0, c"", c"battle_avoid.vec_grow");
/// `std::vector<AvoidanceContact>::~vector` (`611726: 0x792ef0`, `634655: 0x793010`).
const VEC_FREE_FN: Function = Function::new(0x0079_2ef0, 0, c"", c"battle_avoid.vec_free");
/// `AvoidanceCacheRefresh` call sites: `Steering::Step` (`0xec78fa`) and `Spline::Update` (`0xeb7d80`).
static CALLS: [facts::Site; 2] = [
    facts::Site::new(0x00ec_78fa, &[], None, REFRESH_RVA, SiteKind::Call, 0),
    facts::Site::new(0x00eb_7d80, &[], None, REFRESH_RVA, SiteKind::Call, 0),
];
/// Stub page size.
const PAGE: usize = 4096;
/// Stride of one `AvoidanceContact` element (`0x80` = 128 B).
const CONTACT_BYTES: usize = size_of::<AvoidanceContact>();
/// `Component` vtable offset for avoidance bounding sphere getter (`0xeafffa`: `call [vt+0x1490] -> +0x20`).
const VTABLE_RADIUS_OFFSET: usize = 0x1490;
/// `Ship` vtable offset for `AvoidanceContact.is_special` flag (`0xeaffdf`: `call [vt+0x2160]`).
const VTABLE_SPECIAL_OFFSET: usize = 0x2160;
/// `ActiveGravidarUnit` offset of `CRITICAL_SECTION` (`+0x18`).
const UNIT_LOCK_OFFSET: usize = 0x18;
/// `ActiveGravidarUnit` offset of sector sensor-interference factor (`+0x44`, `f32` in `(0, 1]`).
const UNIT_FACTOR_OFFSET: usize = 0x44;
/// `ActiveGravidarUnit` offset of base radar range (`+0xc0`, `f32` in meters).
const UNIT_RANGE_OFFSET: usize = 0xc0;
/// `Gravidar` bucket lock stride (`0x28` B).
const BUCKET_LOCK_STRIDE: usize = 0x28;
/// Maximum parent hops inspected when collecting ancestors below `ctx_id`.
const MAX_PARENT_HOPS: usize = 8;

/// X4's `AvoidanceCacheRefresh(model, vec, time, ship_tf, min_size_tier, only_ships)`.
pub(super) type RefreshFn = extern "C" fn(usize, usize, usize, usize, i32, u8);
/// X4's `std::vector<AvoidanceContact>::_Emplace_reallocate(vec, where_ptr) -> slot`.
type GrowFn = extern "C" fn(usize, usize) -> usize;
/// X4's `std::vector<AvoidanceContact>::~vector(vec)`.
type VecFreeFn = extern "C" fn(usize);
/// X4's macro cast `0x328f30(macro_ptr) -> ShipMacro*`.
type ShipMacroFn = extern "C" fn(usize) -> usize;
/// X4's `UniverseIDMap::Find(map, runtime_id, flags) -> Component*`.
type IdFindFn = extern "C" fn(usize, u64, u32) -> usize;
/// X4's `Gravidar::FindUnit(gravidar, runtime_id) -> GravidarUnit*`.
type GravidarFindFn = extern "C" fn(usize, u64) -> usize;
/// Virtual bounds getter `[vtable + 0x1490](comp) -> bounds_ptr` (radius `f32` at `+0x20`).
type BoundsFn = extern "C" fn(usize) -> usize;
/// Virtual ship special flag `[vtable + 0x2160](ship) -> u8`.
type SpecialFn = extern "C" fn(usize) -> u8;

/// Patched call sites.
static SITES: [Site; CALLS.len()] = [const { Site::new() }; CALLS.len()];
/// Near-jump stubs kept across sessions.
static STUBS: [Cell<Option<Stub<PAGE>>>; CALLS.len()] = [const { Cell::new(None) }; CALLS.len()];
/// 0 = untried, 1 = armed, 2 = refused.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// Private reusable `std::vector<AvoidanceContact>` `{begin, end, cap}` for single-threaded probe calls in
/// `on_pass_begin`. Using our own vector/time/transform guarantees zero writes to any X4 ship object.
static PROBE_VEC: Cell<[usize; 3]> = Cell::new([0; 3]);

/// Armed status (`0` untried, `1` armed, `2` refused).
#[inline]
pub(super) fn armed_state() -> u32 {
    ARMED.load(Acquire)
}

/// True when both call sites are owned by this module.
#[inline]
pub(super) fn armed() -> bool {
    ARMED.load(Acquire) == 1 && SITES.iter().all(Site::owned)
}

/// Install the two 5-byte `call` patches once at `boot_phase == 3`.
pub(super) fn arm() {
    if ARMED.load(Acquire) != 0 {
        return;
    }
    let taken = (0..CALLS.len()).all(install_one);
    if !taken {
        let _ = put_back();
    }
    ARMED.store(if taken { 1 } else { 2 }, Release);
}

/// Patch call site `n` to jump to `super::refresh_hook`.
fn install_one(n: usize) -> bool {
    let (site, fact) = (&SITES[n], &CALLS[n]);
    if site.installed() {
        return true;
    }
    let code = Code::of(super::refresh_hook as RefreshFn);
    site.aim_call(fact, c"battle_avoid", None);
    let stub = STUBS[n].get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    STUBS[n].set(Some(stub));
    site.aim_call(fact, c"battle_avoid", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// Restore both call sites.
fn put_back() -> bool {
    SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back)
}

/// Release the X4-heap buffer inside `PROBE_VEC` via X4's own `0x792ef0` vector destructor.
fn free_probe_vec() {
    let header = PROBE_VEC.get();
    if header[0] != 0 {
        let free = VEC_FREE_FN.as_c_fn::<VecFreeFn>();
        free(PROBE_VEC.as_ptr() as usize);
    }
}

/// Restore call sites and release our private probe buffer at gate teardown.
pub(super) fn restore() -> bool {
    ARMED.store(0, Release);
    free_probe_vec();
    put_back()
}

/// Call unmodified X4 `AvoidanceCacheRefresh` (`0xeaf660` / `634655: 0xeaf780`).
#[inline]
pub(super) fn call_original(
    model: usize,
    vec_addr: usize,
    time_addr: usize,
    ship_tf_addr: usize,
    min_tier: i32,
    only_ships: u8,
) {
    let f = avoidance_cache::function::REFRESH.as_c_fn::<RefreshFn>();
    f(model, vec_addr, time_addr, ship_tf_addr, min_tier, only_ships);
}

/// Call unmodified X4 `AvoidanceCacheRefresh` on `model` into our private `PROBE_VEC` with stack-local
/// `time = -1.0` and 16-byte-aligned `tf`, touching ZERO bytes of `model`, its vector, or its timestamp.
pub(super) fn probe_refresh(model: usize, tf: &Transform) -> usize {
    let mut probe_time = -1.0_f64;
    let vec_addr = PROBE_VEC.as_ptr() as usize;
    let time_addr = core::ptr::from_mut(&mut probe_time) as usize;
    let tf_addr = core::ptr::from_ref(tf) as usize;
    call_original(model, vec_addr, time_addr, tf_addr, 0, 0);
    vec_addr
}

/// Look up a live `Component*` from `runtime_id` via X4's `UniverseIDMap::Find(MAP, id, 4)`.
pub(super) fn find_component(runtime_id: u64) -> Address {
    if runtime_id == 0 {
        return Address::NULL;
    }
    let map = image::load_value::<usize>(&universe_id::global::MAP);
    if map == 0 {
        return Address::NULL;
    }
    let find = universe_id_map::function::FIND.as_c_fn::<IdFindFn>();
    let raw = find(map, runtime_id, universe_id_map::proposed::FIND_COMPONENT_FLAG);
    if raw == 0 {
        return Address::NULL;
    }
    let comp = Address::new(raw);
    if comp.offset(component::LIFECYCLE).read::<u8>().unwrap_or(2) != 0 {
        return Address::NULL;
    }
    comp
}

/// Collect up to `MAX_ANCESTORS` parent runtime IDs of `comp` strictly below `ctx_id`.
/// Matches X4's `0x3d8bf0(contact, ship)` so a carrier or station skips everything part of or docked at it.
pub(super) fn collect_ancestors(comp: Address, ctx_id: u64) -> [u64; MAX_ANCESTORS] {
    let mut out = [0u64; MAX_ANCESTORS];
    if comp.is_null() {
        return out;
    }
    let mut cur = comp;
    let mut n = 0usize;
    for _ in 0..MAX_PARENT_HOPS {
        let Some(parent_raw) = cur.offset(component::PARENT.offset).read::<usize>() else { break };
        if parent_raw == 0 {
            break;
        }
        let parent = Address::new(parent_raw);
        let Some(pid) = parent.offset(component::RUNTIME_ID.offset).read::<u64>() else { break };
        if pid == 0 || pid == ctx_id {
            break;
        }
        if n < MAX_ANCESTORS {
            out[n] = pid;
            n += 1;
        }
        cur = parent;
    }
    out
}

/// Read a component's exact X4 avoidance bounding radius via `[vtable + 0x1490] -> +0x20` (`0xeafffa`).
pub(super) fn component_radius(comp: Address) -> f32 {
    if comp.is_null() {
        return 0.0;
    }
    let Some(vt) = comp.read::<usize>() else { return 0.0 };
    if vt == 0 {
        return 0.0;
    }
    let Some(fn_addr) = Address::new(vt).offset(VTABLE_RADIUS_OFFSET).read::<usize>() else { return 0.0 };
    let Some(getter) = Address::new(fn_addr).as_c_fn::<BoundsFn>() else { return 0.0 };
    let bounds = getter(comp.value());
    if bounds == 0 {
        return 0.0;
    }
    let r = Address::new(bounds).offset(0x20).read::<f32>().unwrap_or(0.0);
    if r.is_finite() && r > 0.0 { r } else { 0.0 }
}

/// Read a ship's exact `AvoidanceContact.is_special` flag via `[vtable + 0x2160]` (`0xeaffdf`).
pub(super) fn ship_is_special(ship_comp: Address) -> u8 {
    if ship_comp.is_null() {
        return 0;
    }
    let Some(vt) = ship_comp.read::<usize>() else { return 0 };
    if vt == 0 {
        return 0;
    }
    let Some(fn_addr) = Address::new(vt).offset(VTABLE_SPECIAL_OFFSET).read::<usize>() else { return 0 };
    let Some(getter) = Address::new(fn_addr).as_c_fn::<SpecialFn>() else { return 0 };
    u8::from(getter(ship_comp.value()) != 0)
}

/// Read a ship's effective Gravidar radar range (`range * sensor_factor`) from its `ActiveGravidarUnit`,
/// returning `0.0` if the unit is missing, passive, or has not scanned yet (`last_scan_time < 0.0`).
///
/// Acquires `bucket_lock` then `unit + 0x18` in the exact same lock order as X4 `0xeaf84e..0xeaf8da`.
pub(super) fn probe_radar_range(ship_id: u64) -> f32 {
    if ship_id == 0 {
        return 0.0;
    }
    let mgr = image::load_value::<usize>(&gravidar::global::INSTANCE);
    if mgr == 0 {
        return 0.0;
    }
    let bucket = (ship_id as usize) & 0xff;
    let bucket_lock = Address::new(mgr).offset(gravidar::BUCKET_LOCKS + bucket * BUCKET_LOCK_STRIDE);
    let active_vt = image::address(active_gravidar_unit::global::VTABLE.rva).value();
    let find_unit = gravidar::function::FIND_UNIT.as_c_fn::<GravidarFindFn>();

    X4Lock::at(bucket_lock).plain(|| {
        let unit_raw = find_unit(mgr, ship_id);
        if unit_raw == 0 {
            return 0.0;
        }
        let unit = Address::new(unit_raw);
        if unit.read::<usize>() != Some(active_vt) {
            return 0.0;
        }
        X4Lock::at(unit.offset(UNIT_LOCK_OFFSET)).plain(|| {
            let last_scan = unit.offset(active_gravidar_unit::LAST_SCAN_TIME).load_plain::<f64>();
            if !last_scan.is_finite() || last_scan < 0.0 {
                return 0.0;
            }
            let range = unit.offset(UNIT_RANGE_OFFSET).load_plain::<f32>();
            let factor = unit.offset(UNIT_FACTOR_OFFSET).load_plain::<f32>();
            if range.is_finite() && range > 0.0 && factor.is_finite() && factor > 0.0 {
                range * factor.min(1.0)
            } else {
                0.0
            }
        })
    })
}

/// Write `contacts` into X4's `std::vector<AvoidanceContact>` at `vec_addr`.
///
/// Capacity independence: if X4's buffer capacity is `< contacts.len()`, calls X4's own `_Emplace_reallocate`
/// (`0xf236f0`) so the buffer grows on X4's allocator (`0x973a0`) without ever changing control flow or
/// diverging between a fresh joiner (`cap == 0`) and a long-running host (`cap > 0`).
/// Ownership: `AvoidanceContact` is 100% POD (verified from `0xec46e4`, `0xeafc00`, `0x792ef0`, `0xf236f0`),
/// so clearing `end = begin` and overwriting slots leaks zero references and frees cleanly under X4.
pub(super) fn write_contacts(vec_addr: usize, contacts: &[AvoidanceContact]) {
    let vec = Address::new(vec_addr);
    let begin = vec.load_plain::<usize>();
    let mut cap = vec.offset(16).load_plain::<usize>();
    // Reset length to 0 (pure POD: identical to X4's `mov [r14+8], r12` at 0xeafc00).
    vec.offset(8).store_plain(begin);
    if contacts.is_empty() {
        return;
    }
    let need_bytes = contacts.len() * CONTACT_BYTES;
    if begin == 0 || cap.saturating_sub(begin) < need_bytes {
        let grow = GROW_FN.as_c_fn::<GrowFn>();
        // Emplace via X4's own `_Emplace_reallocate` until capacity covers `contacts.len()`.
        for &c in contacts {
            let end = vec.offset(8).load_plain::<usize>();
            cap = vec.offset(16).load_plain::<usize>();
            let slot = if end < cap {
                vec.offset(8).store_plain(end + CONTACT_BYTES);
                end
            } else {
                grow(vec_addr, end)
            };
            if slot == 0 {
                return;
            }
            Address::new(slot).store_plain(c);
        }
        return;
    }
    for (i, &c) in contacts.iter().enumerate() {
        Address::new(begin + i * CONTACT_BYTES).store_plain(c);
    }
    vec.offset(8).store_plain(begin + need_bytes);
}

/// The list X4 holds in the vector at `vec_addr`; the thread that works on this ship alone has it.
pub(super) fn contacts<'a>(vec_addr: usize) -> &'a mut [AvoidanceContact] {
    let begin = Address::new(vec_addr).load_plain::<Address>();
    x4::ffi::slice_mut(begin.as_c().cast::<AvoidanceContact>(), vec_len(vec_addr))
}

/// Number of `AvoidanceContact` entries currently stored in X4's vector at `vec_addr`.
#[inline]
pub(super) fn vec_len(vec_addr: usize) -> usize {
    let vec = Address::new(vec_addr);
    let begin = vec.load_plain::<usize>();
    let end = vec.offset(8).load_plain::<usize>();
    if begin == 0 || end < begin { 0 } else { (end - begin) / CONTACT_BYTES }
}

/// Unwrap `[ship + component::MACRO]` to `ShipMacro*` via X4's `0x328f30` and read size tier at `+0x1428`.
pub(super) fn ship_size_tier(macro_raw: usize) -> i32 {
    if macro_raw == 0 {
        return 0;
    }
    let cast = ship::proposed::function::MACRO_DATA.as_c_fn::<ShipMacroFn>();
    let ship_macro = cast(macro_raw);
    if ship_macro == 0 {
        return 0;
    }
    Address::new(ship_macro).offset(0x1428).read::<i32>().unwrap_or(0)
}

/// Read the `i`-th `AvoidanceContact` from X4's vector at `vec_addr`.
#[inline]
pub(super) fn vec_get(vec_addr: usize, i: usize) -> AvoidanceContact {
    let begin = Address::new(vec_addr).load_plain::<usize>();
    Address::new(begin + i * CONTACT_BYTES).load_plain::<AvoidanceContact>()
}
