//! List 4 (Commit 4): `WalkableModule::vfunc695` (`0x80e440`) cached `0x28` (`DockingBay`) list.
//!
//! `WalkableModule::vfunc695` (`0x80e440` / 634655 `0x80e560`, shared by `WalkableModule`, `DockArea`,
//! `BuildModule`) scans `this + 0xa8` (`CHILDREN`) from bucket 2 (`min_buckets = 3`) for `0x28`
//! (`DockingBay`) with `[child + 0x68] == 0`, calls `child->vfunc695` forwarding `extra`, and tail-calls
//! `Positional::vfunc695` (`0x751dc0`) forwarding `extra`.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::data::cam_cull::function;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, image};

use super::cache::{self, MAX_ENTRIES, ParentCache, Pinned, SlotWriter};
use super::scan::{
    RenderWalkFn, WalkFrom, X4Walk, call_vfunc695, children_container, is_operational, pack_tagged,
    runtime_id, scan_class_into, scan_class_sink, unpack_tagged, x4_list,
};
use super::stats::{self, Metric};
use super::{COMPARE, FAST, SPOT_MASK, active_mode, current_step};

/// Code page holding our jump and 7-byte trampoline for `WalkableModule::vfunc695`.
type Page = CodePage<4096>;
/// Trampoline offset inside `PAGE`.
const BACK: u32 = 32;
/// First 7 bytes of `WalkableModule::vfunc695` (`0x80e440`): `mov rax, rsp; mov [rax+0x10], rbx`.
const HEAD: &[u8] = &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x10];

/// Entry fact for `WalkableModule::vfunc695` (`0x80e440` / 634655 `0x80e560`).
static ENTRY: facts::Site =
    facts::Site::new(function::WALKABLE_VFUNC695.rva, HEAD, None, 0, SiteKind::Entry, 0);
/// Patch site for `0x80e440`.
static SITE: Site = Site::new();
/// Executable jump/trampoline page.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// Cached running-image address of `Positional::vfunc695` (`0x751dc0` / 634655 `0x751ee0`).
static POS_VFUNC695: AtomicUsize = AtomicUsize::new(0);

/// Class ID of `U::DockingBay` (`0x28`).
const CLASS_DOCKING_BAY: i32 = 0x28;
/// Start bucket for `0x28` scans (`+0x40`, requires `>= 3` buckets).
const START_BUCKET: usize = 2;
/// Minimum bucket count required by `0x7bfbb0`.
const MIN_BUCKETS: usize = 3;
/// List ID for first-8-diff reporting.
const LIST_DOCKS: u32 = 5;

/// Cache of `WalkableModule` -> `0x28` `DockingBay` direct children (8,192 slots).
static DOCK_CACHE: ParentCache<8192> = ParentCache::new();

/// Fetch `0x80e440` trampoline.
#[inline(always)]
fn orig_fn() -> Option<RenderWalkFn> {
    PAGE.get()?.address_at(BACK)?.as_c_fn::<RenderWalkFn>()
}

/// Tail-call `Positional::vfunc695`.
#[inline(always)]
fn call_positional(this: usize, view: usize, children: u8, detail: f32, scale: f32, extra: usize) {
    if let Some(func) = Address::new(POS_VFUNC695.load(Relaxed)).as_c_fn::<RenderWalkFn>() {
        func(this, view, children, detail, scale, extra);
    }
}

/// X4's own iterator in `WalkableModule::vfunc695`.
static WALK: [X4Walk; 1] =
    [X4Walk { from: WalkFrom::Children, start: function::DOCK_ITER_START, next: function::DOCK_ITER_NEXT }];

/// Live unfiltered scan of `this + 0xa8` directly into a cache slot (zero stack buffer).
fn fill_docks(parent: Address, writer: &mut SlotWriter<'_>) -> bool {
    scan_class_sink(children_container(parent), START_BUCKET, MIN_BUCKETS, CLASS_DOCKING_BAY, 0, &mut |e| {
        writer.push(e)
    })
}

/// Live unfiltered scan of `this + 0xa8` for `0x28` docking bays (cold spot-check path only).
fn scan_docks_raw(parent: Address, out: &mut [u64; MAX_ENTRIES]) -> Option<usize> {
    let mut used = 0usize;
    let ok = scan_class_into(
        children_container(parent),
        START_BUCKET,
        MIN_BUCKETS,
        CLASS_DOCKING_BAY,
        0,
        out,
        &mut used,
    );
    ok.then_some(used)
}

/// Filter a pinned docking-bay buffer by live `[child + 0x68] == 0`.
fn filter_docks_pinned(list: &Pinned<'_>, out: &mut [u64; MAX_ENTRIES]) -> usize {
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

/// Filter raw docking-bay entries by live `[child + 0x68] == 0`.
fn filter_docks_live(raw: &[u64], out: &mut [u64; MAX_ENTRIES]) -> usize {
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

/// Cold compare / spot-check verifier (keeps 8 KB stack buffers off the hot path).
#[cold]
#[inline(never)]
fn verify_docks(mode: u32, parent: Address, rid: u64, list: &Pinned<'_>) -> bool {
    let mut cached_f = [0u64; MAX_ENTRIES];
    let c_len = filter_docks_pinned(list, &mut cached_f);
    let mut live_f = [0u64; MAX_ENTRIES];
    let l_len = if mode == COMPARE {
        x4_list(&WALK, parent, &mut live_f)
    } else {
        let mut live_raw = [0u64; MAX_ENTRIES];
        let lr = scan_docks_raw(parent, &mut live_raw);
        lr.map(|lr| filter_docks_live(&live_raw[..lr], &mut live_f))
    };
    if let Some(l_len) = l_len
        && !list.changed()
        && !cache::verify_exact(LIST_DOCKS, rid, current_step(), &cached_f[..c_len], &live_f[..l_len])
    {
        let _ = stats::inc(Metric::DkDiffs);
        return false;
    }
    true
}

/// Hook on `0x80e440`.
extern "C" fn walkable_hook(this: usize, view: usize, children: u8, detail: f32, scale: f32, extra: usize) {
    let Some(orig) = orig_fn() else { return };
    let mode = active_mode();
    if mode == 0 || this == 0 {
        orig(this, view, children, detail, scale, extra);
        return;
    }
    let seq = stats::inc(Metric::DkCalls);
    let parent = Address::new(this);
    let rid = runtime_id(parent);
    let run = |list: &Pinned<'_>, hit: bool| -> bool {
        if (mode == COMPARE || (mode == FAST && hit && (seq & SPOT_MASK) == 0))
            && (!verify_docks(mode, parent, rid, list) || mode == COMPARE)
        {
            orig(this, view, children, detail, scale, extra);
            return true;
        }
        for i in 0..list.len() {
            let Some((_, child)) = list.child(i) else { continue };
            if is_operational(child) {
                call_vfunc695(child, view, children, detail, scale, extra);
            }
        }
        call_positional(this, view, children, detail, scale, extra);
        true
    };
    let done = match DOCK_CACHE.with_read(this, rid, |list| {
        let _ = stats::inc(Metric::DkHits);
        run(list, true)
    }) {
        Some(ok) => ok,
        None => DOCK_CACHE
            .build_and_visit(this, rid, |w| fill_docks(parent, w), |list| run(list, false))
            .unwrap_or(false),
    };
    if !done {
        orig(this, view, children, detail, scale, extra);
    }
}

/// Aim `SITE` at `page`.
fn aim(page: Page) -> bool {
    SITE.aim_entry(&ENTRY, c"cam_cull_28", page.address_at(0));
    SITE.aimed()
}

/// Allocate and populate `PAGE` for `WalkableModule::vfunc695`.
fn prepare() -> Option<Page> {
    if !image::mapped(ENTRY.rva) || !image::mapped(function::POSITIONAL_VFUNC695.rva) {
        return None;
    }
    POS_VFUNC695.store(image::address(function::POSITIONAL_VFUNC695.rva).value(), Relaxed);
    let page = Page::near(&function::WALKABLE_VFUNC695, aim)?;
    let target = Code::of::<RenderWalkFn>(walkable_hook);
    let back = image::address(ENTRY.rva).offset(HEAD.len());
    let written = page.write(|writer| writer.jump(0, target) && writer.trampoline(BACK, HEAD, back));
    written.then_some(page)
}

/// Install or restore `SITE` under `patch::freeze()`.
fn swap(on: bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let ok = if on { SITE.installed() || SITE.install() } else { !SITE.installed() || SITE.restore() };
    frozen.thaw();
    ok
}

/// Arm `WalkableModule::vfunc695`.
pub(super) fn arm() -> bool {
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    let ok = page.is_some() && swap(true);
    if !ok {
        let _ = swap(false);
    }
    ok
}

/// Restore `WalkableModule::vfunc695`.
pub(super) fn restore() -> bool {
    swap(false)
}

/// Wait-free invalidation when `parent` gains or loses a direct child.
#[inline]
pub(super) fn invalidate(parent: usize) {
    DOCK_CACHE.invalidate(parent);
}

/// Frame thread between steps: drain and drop crowded table only once zero helpers read it.
pub(super) fn trim_if_crowded() {
    cache::note_crowded_sweep(DOCK_CACHE.try_sweep_crowded());
}

/// Frame thread between steps (Resync / save load / gate stop): clear all cached lists safely.
pub(super) fn forget() {
    let _ = DOCK_CACHE.try_forget();
}

/// Emit `0x28` counters into `PERF_ENGINE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("cc_dk_n", stats::total(Metric::DkCalls));
    row.u64("cc_dk_hit", stats::total(Metric::DkHits));
    row.u64("cc_dk_diff", stats::total(Metric::DkDiffs));
}
