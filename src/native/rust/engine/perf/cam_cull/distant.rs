//! List 1 (Commit 1): `Station::vfunc694` (`0x7ff7f0`) and `Zone::vfunc694` (`0x842420`) distant caches.
//!
//! - `Station::vfunc694` (`0x7ff7f0` / 634655 `0x7ff910`): caches direct `0x73` (`Module`) children from
//!   `this + 0xa8` (bucket 0). Evaluates `[child + 0x68] == 0` live so module construction/wreck changes are
//!   reflected on the exact same frame without a `SetState` hook. Calls `child->vfunc693` (`children=0`)
//!   then tail-calls `this->vfunc693`.
//! - `Zone::vfunc694` (`0x842420` / 634655 `0x842540`): caches all 7 direct child scans over `this + 0xa8`
//!   in exact loop order packed as `(loop_idx << 56) | child_ptr`:
//!   0: `0x62` Station (`b>=2`), 1: `0x30` Gate (`b>=3`), 2: `0x36` HighwayEntryGate (`b>=6`),
//!   3: `0x37` HighwayExitGate (`b>=7`), 4: `0x02` AdSign (`b>=11`), 5: `0x04` Asteroid (`b>=8`, `extra=0`),
//!   6: `0x49` Object (`b>=20`, live `IsClassReal(0x24) && CanHaveOctree() == 1`).
//!   Evaluates `[child + 0x68] == 0` and Loop 6 `CanHaveOctree` live, calls `child->vfunc694`, then
//!   tail-calls `this->vfunc693`.
use x4::data::cam_cull::function;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, image};

use super::cache::{self, MAX_ENTRIES, ParentCache, Pinned, SlotWriter};
use super::scan::{
    RenderWalkFn, WalkFrom, X4Walk, call_vfunc693, call_vfunc694, can_have_octree, children_container,
    is_class_real, is_operational, pack_tagged, runtime_id, scan_class_into, scan_class_sink, unpack_tagged,
    x4_list,
};
use super::stats::{self, Metric};
use super::{COMPARE, FAST, SPOT_MASK, active_mode, current_step};

/// Code page holding jumps + trampolines for `Station::vfunc694` and `Zone::vfunc694`.
type Page = CodePage<4096>;
/// Stride per entry on `PAGE`.
const STRIDE: u32 = 64;
/// Trampoline offset inside each stride.
const BACK: u32 = 32;
/// Number of hooked functions in this module.
const HOOKS: usize = 2;

/// `Station::vfunc694` (`0x7ff7f0`) first 7 bytes: `mov rax, rsp; mov [rax+8], rbx`.
const STATION_HEAD: &[u8] = &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08];
/// `Zone::vfunc694` (`0x842420`) first 7 bytes: `mov rax, rsp; mov [rax+0x10], rbx`.
const ZONE_HEAD: &[u8] = &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x10];

/// Entry facts for `Station::vfunc694` and `Zone::vfunc694`.
static ENTRIES: [facts::Site; HOOKS] = [
    facts::Site::new(function::STATION_VFUNC694.rva, STATION_HEAD, None, 0, SiteKind::Entry, 0),
    facts::Site::new(function::ZONE_VFUNC694.rva, ZONE_HEAD, None, 0, SiteKind::Entry, 0),
];
/// Patch sites for `Station::vfunc694` and `Zone::vfunc694`.
static SITES: [Site; HOOKS] = [const { Site::new() }; HOOKS];
/// Executable jump/trampoline page.
static PAGE: Cell<Option<Page>> = Cell::new(None);

/// Class ID of `U::Module` (`Station::vfunc694`).
const CLASS_MODULE: i32 = 0x73;
/// Class ID of `U::Destructible` (`Zone::vfunc694` Loop 6 live filter).
const CLASS_DESTRUCTIBLE: i32 = 0x24;
/// Loop tag for `Asteroid` (passes `extra = 0`).
const ZONE_LOOP_ASTEROID: u8 = 5;
/// Loop tag for `Object` (requires live `IsClassReal(0x24) && CanHaveOctree() == 1`).
const ZONE_LOOP_OCTREE: u8 = 6;

/// The 7 sequential scans inside `Zone::vfunc694`: `(start_bucket, min_buckets, class_id)`.
const ZONE_LOOPS: [(usize, usize, i32); 7] = [
    (2, 3, 0x62),   // Loop 0: Station
    (3, 4, 0x30),   // Loop 1: Gate
    (6, 7, 0x36),   // Loop 2: HighwayEntryGate
    (7, 8, 0x37),   // Loop 3: HighwayExitGate
    (11, 12, 0x02), // Loop 4: AdSignObject
    (8, 9, 0x04),   // Loop 5: Asteroid (extra = 0)
    (20, 21, 0x49), // Loop 6: Object (live Destructible + CanHaveOctree)
];

/// X4's own iterator in `Station::vfunc694`.
static STATION_WALK: [X4Walk; 1] = [X4Walk {
    from: WalkFrom::Parent,
    start: function::STATION_ITER_START,
    next: function::STATION_ITER_NEXT,
}];
/// X4's own iterators in `Zone::vfunc694`, loop by loop.
static ZONE_WALKS: [X4Walk; 7] = [
    X4Walk { from: WalkFrom::Children, start: function::ZONE_ITER0_START, next: function::ZONE_ITER0_NEXT },
    X4Walk { from: WalkFrom::Children, start: function::ZONE_ITER1_START, next: function::ZONE_ITER1_NEXT },
    X4Walk { from: WalkFrom::Children, start: function::ZONE_ITER2_START, next: function::ZONE_ITER2_NEXT },
    X4Walk { from: WalkFrom::Children, start: function::ZONE_ITER3_START, next: function::ZONE_ITER3_NEXT },
    X4Walk { from: WalkFrom::Children, start: function::ZONE_ITER4_START, next: function::ZONE_ITER4_NEXT },
    X4Walk { from: WalkFrom::Children, start: function::ZONE_ITER5_START, next: function::ZONE_ITER5_NEXT },
    X4Walk { from: WalkFrom::Parent, start: function::ZONE_ITER6_START, next: function::ZONE_ITER6_NEXT },
];

/// Cache of `Station` -> `0x73` `Module` children (8,192 slots).
static STATION_CACHE: ParentCache<8192> = ParentCache::new();
/// Cache of `Zone` -> packed `(loop_idx << 56) | child` entries (4,096 slots).
static ZONE_CACHE: ParentCache<4096> = ParentCache::new();

/// List IDs for first-8-diff reporting.
const LIST_STATION: u32 = 1;
/// List ID for `Zone::vfunc694`.
const LIST_ZONE: u32 = 2;

/// Fetch trampoline `idx` (`0` = Station, `1` = Zone).
#[inline(always)]
fn orig_fn(idx: u32) -> Option<RenderWalkFn> {
    let addr = PAGE.get()?.address_at(idx * STRIDE + BACK)?;
    addr.as_c_fn::<RenderWalkFn>()
}

/// Live unfiltered scan of `Station + 0xa8` directly into a cache slot (zero stack buffer).
fn fill_station(station: Address, writer: &mut SlotWriter<'_>) -> bool {
    scan_class_sink(children_container(station), 0, 1, CLASS_MODULE, 0, &mut |entry| writer.push(entry))
}

/// Live unfiltered scan of `Station + 0xa8` for `0x73` modules (cold spot-check path only).
fn scan_station_raw(station: Address, out: &mut [u64; MAX_ENTRIES]) -> Option<usize> {
    let mut used = 0usize;
    let ok = scan_class_into(children_container(station), 0, 1, CLASS_MODULE, 0, out, &mut used);
    ok.then_some(used)
}

/// Filter a pinned cache buffer by live `[child + 0x68] == 0` into `out`.
fn filter_station_pinned(list: &Pinned<'_>, out: &mut [u64; MAX_ENTRIES]) -> usize {
    let mut n = 0usize;
    for i in 0..list.len() {
        let Some((tag, child)) = list.child(i) else { continue };
        if is_operational(child) {
            out[n] = pack_tagged(tag, child.value());
            n += 1;
        }
    }
    n
}

/// Filter raw station entries by live `[child + 0x68] == 0`.
fn filter_station_live(raw: &[u64], out: &mut [u64; MAX_ENTRIES]) -> usize {
    let mut n = 0usize;
    for &entry in raw {
        let (_, ptr) = unpack_tagged(entry);
        if is_operational(Address::new(ptr)) {
            out[n] = entry;
            n += 1;
        }
    }
    n
}

/// Cold compare / spot-check verifier for `Station::vfunc694` (keeps 8 KB stack buffers off the hot path).
#[cold]
#[inline(never)]
fn verify_station(mode: u32, station: Address, rid: u64, list: &Pinned<'_>) -> bool {
    let mut cached_f = [0u64; MAX_ENTRIES];
    let c_len = filter_station_pinned(list, &mut cached_f);
    let mut live_f = [0u64; MAX_ENTRIES];
    let l_len = if mode == COMPARE {
        x4_list(&STATION_WALK, station, &mut live_f)
    } else {
        let mut live_raw = [0u64; MAX_ENTRIES];
        let lr = scan_station_raw(station, &mut live_raw);
        lr.map(|lr| filter_station_live(&live_raw[..lr], &mut live_f))
    };
    if let Some(l_len) = l_len
        && !list.changed()
        && !cache::verify_exact(LIST_STATION, rid, current_step(), &cached_f[..c_len], &live_f[..l_len])
    {
        let _ = stats::inc(Metric::StDiffs);
        return false;
    }
    true
}

/// Live unfiltered scan of `Zone + 0xa8` directly into a cache slot (zero stack buffer).
fn fill_zone(zone: Address, writer: &mut SlotWriter<'_>) -> bool {
    let container = children_container(zone);
    for (tag, &(start_b, min_b, class_id)) in ZONE_LOOPS.iter().enumerate() {
        if !scan_class_sink(container, start_b, min_b, class_id, tag as u8, &mut |e| writer.push(e)) {
            return false;
        }
    }
    true
}

/// Live unfiltered scan of `Zone + 0xa8` for all 7 loops in exact order (cold spot-check path only).
fn scan_zone_raw(zone: Address, out: &mut [u64; MAX_ENTRIES]) -> Option<usize> {
    let container = children_container(zone);
    let mut used = 0usize;
    for (tag, &(start_b, min_b, class_id)) in ZONE_LOOPS.iter().enumerate() {
        if !scan_class_into(container, start_b, min_b, class_id, tag as u8, out, &mut used) {
            return None;
        }
    }
    Some(used)
}

/// Filter a pinned zone buffer by live `[child + 0x68] == 0` and Loop 6 `CanHaveOctree`.
fn filter_zone_pinned(list: &Pinned<'_>, out: &mut [u64; MAX_ENTRIES]) -> usize {
    let mut n = 0usize;
    for i in 0..list.len() {
        let Some((tag, child)) = list.child(i) else { continue };
        if !is_operational(child) {
            continue;
        }
        if tag == ZONE_LOOP_OCTREE && !(is_class_real(child, CLASS_DESTRUCTIBLE) && can_have_octree(child)) {
            continue;
        }
        out[n] = pack_tagged(tag, child.value());
        n += 1;
    }
    n
}

/// Filter raw zone entries by live `[child + 0x68] == 0` and (for Loop 6) `Destructible && CanHaveOctree`.
fn filter_zone_live(raw: &[u64], out: &mut [u64; MAX_ENTRIES]) -> usize {
    let mut n = 0usize;
    for &entry in raw {
        let (tag, ptr) = unpack_tagged(entry);
        let child = Address::new(ptr);
        if !is_operational(child) {
            continue;
        }
        if tag == ZONE_LOOP_OCTREE && !(is_class_real(child, CLASS_DESTRUCTIBLE) && can_have_octree(child)) {
            continue;
        }
        out[n] = entry;
        n += 1;
    }
    n
}

/// Cold compare / spot-check verifier for `Zone::vfunc694` (keeps 8 KB stack buffers off the hot path).
#[cold]
#[inline(never)]
fn verify_zone(mode: u32, zone: Address, rid: u64, list: &Pinned<'_>) -> bool {
    let mut cached_f = [0u64; MAX_ENTRIES];
    let c_len = filter_zone_pinned(list, &mut cached_f);
    let mut live_f = [0u64; MAX_ENTRIES];
    let l_len = if mode == COMPARE {
        x4_list(&ZONE_WALKS, zone, &mut live_f)
    } else {
        let mut live_raw = [0u64; MAX_ENTRIES];
        let lr = scan_zone_raw(zone, &mut live_raw);
        lr.map(|lr| filter_zone_live(&live_raw[..lr], &mut live_f))
    };
    if let Some(l_len) = l_len
        && !list.changed()
        && !cache::verify_exact(LIST_ZONE, rid, current_step(), &cached_f[..c_len], &live_f[..l_len])
    {
        let _ = stats::inc(Metric::ZnDiffs);
        return false;
    }
    true
}

/// Hook on `Station::vfunc694` (`0x7ff7f0`).
extern "C" fn station_hook(this: usize, view: usize, children: u8, detail: f32, scale: f32, extra: usize) {
    let Some(orig) = orig_fn(0) else { return };
    let mode = active_mode();
    if mode == 0 || this == 0 {
        orig(this, view, children, detail, scale, extra);
        return;
    }
    let seq = stats::inc(Metric::StCalls);
    let station = Address::new(this);
    let rid = runtime_id(station);
    let run = |list: &Pinned<'_>, hit: bool| -> bool {
        if (mode == COMPARE || (mode == FAST && hit && (seq & SPOT_MASK) == 0))
            && (!verify_station(mode, station, rid, list) || mode == COMPARE)
        {
            orig(this, view, children, detail, scale, extra);
            return true;
        }
        for i in 0..list.len() {
            let Some((_, child)) = list.child(i) else { continue };
            if is_operational(child) {
                call_vfunc693(child, view, 0, detail, scale, extra);
            }
        }
        call_vfunc693(station, view, children, detail, scale, extra);
        true
    };
    let done = match STATION_CACHE.with_read(this, rid, |list| {
        let _ = stats::inc(Metric::StHits);
        run(list, true)
    }) {
        Some(ok) => ok,
        None => STATION_CACHE
            .build_and_visit(this, rid, |w| fill_station(station, w), |list| run(list, false))
            .unwrap_or(false),
    };
    if !done {
        orig(this, view, children, detail, scale, extra);
    }
}

/// Hook on `Zone::vfunc694` (`0x842420`).
extern "C" fn zone_hook(this: usize, view: usize, with_children: u8, detail: f32, scale: f32, extra: usize) {
    let Some(orig) = orig_fn(1) else { return };
    let mode = active_mode();
    if mode == 0 || this == 0 {
        orig(this, view, with_children, detail, scale, extra);
        return;
    }
    let seq = stats::inc(Metric::ZnCalls);
    let zone = Address::new(this);
    let rid = runtime_id(zone);
    let run = |list: &Pinned<'_>, hit: bool| -> bool {
        if (mode == COMPARE || (mode == FAST && hit && (seq & SPOT_MASK) == 0))
            && (!verify_zone(mode, zone, rid, list) || mode == COMPARE)
        {
            orig(this, view, with_children, detail, scale, extra);
            return true;
        }
        for i in 0..list.len() {
            let Some((tag, child)) = list.child(i) else { continue };
            if !is_operational(child) {
                continue;
            }
            if tag == ZONE_LOOP_OCTREE
                && !(is_class_real(child, CLASS_DESTRUCTIBLE) && can_have_octree(child))
            {
                continue;
            }
            let child_extra = if tag == ZONE_LOOP_ASTEROID { 0 } else { extra };
            call_vfunc694(child, view, with_children, detail, scale, child_extra);
        }
        call_vfunc693(zone, view, with_children, detail, scale, extra);
        true
    };
    let done = match ZONE_CACHE.with_read(this, rid, |list| {
        let _ = stats::inc(Metric::ZnHits);
        run(list, true)
    }) {
        Some(ok) => ok,
        None => ZONE_CACHE
            .build_and_visit(this, rid, |w| fill_zone(zone, w), |list| run(list, false))
            .unwrap_or(false),
    };
    if !done {
        orig(this, view, with_children, detail, scale, extra);
    }
}

/// Aim both entry sites at `page`.
fn aim(page: Page) -> bool {
    (0..HOOKS).all(|i| {
        SITES[i].aim_entry(&ENTRIES[i], c"cam_cull_694", page.address_at(i as u32 * STRIDE));
        SITES[i].aimed()
    })
}

/// Allocate and populate `PAGE` for `Station::vfunc694` and `Zone::vfunc694`.
fn prepare() -> Option<Page> {
    if !ENTRIES.iter().all(|e| image::mapped(e.rva)) {
        return None;
    }
    let page = Page::near(&function::STATION_VFUNC694, aim)?;
    let codes = [Code::of::<RenderWalkFn>(station_hook), Code::of::<RenderWalkFn>(zone_hook)];
    let written = page.write(|writer| {
        codes.into_iter().zip(&ENTRIES).enumerate().all(|(i, (code, entry))| {
            let (start, head) = (i as u32 * STRIDE, entry.original());
            writer.jump(start, code)
                && writer.trampoline(start + BACK, head, image::address(entry.rva).offset(head.len()))
        })
    });
    written.then_some(page)
}

/// Install or restore both sites under `patch::freeze()`.
fn swap(on: bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let ok = SITES.iter().fold(true, |ok, site| {
        let done = if on { site.installed() || site.install() } else { !site.installed() || site.restore() };
        done && ok
    });
    frozen.thaw();
    ok
}

/// Arm `Station::vfunc694` and `Zone::vfunc694`.
pub(super) fn arm() -> bool {
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    let ok = page.is_some() && swap(true);
    if !ok {
        let _ = swap(false);
    }
    ok
}

/// Restore `Station::vfunc694` and `Zone::vfunc694`.
pub(super) fn restore() -> bool {
    swap(false)
}

/// Wait-free invalidation when `parent` gains or loses a direct child.
#[inline]
pub(super) fn invalidate(parent: usize) {
    STATION_CACHE.invalidate(parent);
    ZONE_CACHE.invalidate(parent);
}

/// Frame thread between steps: drain and drop crowded tables only once zero helpers read them.
pub(super) fn trim_if_crowded() {
    cache::note_crowded_sweep(STATION_CACHE.try_sweep_crowded());
    cache::note_crowded_sweep(ZONE_CACHE.try_sweep_crowded());
}

/// Frame thread between steps (Resync / save load / gate stop): clear all cached lists safely.
pub(super) fn forget() {
    let _ = STATION_CACHE.try_forget();
    let _ = ZONE_CACHE.try_forget();
}

/// Emit `0x7ff7f0`/`0x842420` counters into `PERF_ENGINE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("cc_st_n", stats::total(Metric::StCalls));
    row.u64("cc_st_hit", stats::total(Metric::StHits));
    row.u64("cc_st_diff", stats::total(Metric::StDiffs));
    row.u64("cc_zn_n", stats::total(Metric::ZnCalls));
    row.u64("cc_zn_hit", stats::total(Metric::ZnHits));
    row.u64("cc_zn_diff", stats::total(Metric::ZnDiffs));
}
