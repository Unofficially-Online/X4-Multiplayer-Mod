//! List 2 (Commit 2): `Ship::vfunc695` (`0x7d4ab0`) and `Defensible::vfunc695` (`0x4d50f0`) weapon caches.
//!
//! Both functions scan `this + 0xa8` (`CHILDREN`) from bucket 5 (`min_buckets = 6`) for `0x6b` (`Weapon`)
//! with `[child + 0x68] == 0`, call `child->vfunc695`, then tail-call `Positional::vfunc695` (`0x751dc0`).
//! - `Ship::vfunc695` first checks whether `this` is the presented player's occupied `0x75` ship (using
//!   `pres_hooks::current().occupied_ship_ptr` for Client 2+, or walking `[g_Universe + 0x230]`'s parent
//!   chain for Client 1). For the 1 player ship it delegates to X4's trampoline (`pres_hooks` M0 intact);
//!   for all other ships it runs the cached `0x6b` list passing `extra = 0`.
//! - `Defensible::vfunc695` (`Defensible`, `Container`, `BuildStorage`, `Station`) runs the same cached
//!   `0x6b` list forwarding `extra`.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::data::cam_cull::function;
use x4::data::{component, universe};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, image};

use crate::perf::pres_hooks;

use super::cache::{self, MAX_ENTRIES, ParentCache, Pinned, SlotWriter};
use super::scan::{
    RenderWalkFn, WalkFrom, X4Walk, call_vfunc695, children_container, is_class_real, is_operational,
    pack_tagged, runtime_id, scan_class_into, scan_class_sink, unpack_tagged, x4_list,
};
use super::stats::{self, Metric};
use super::{COMPARE, FAST, SPOT_MASK, active_mode, current_step};

/// Code page holding jumps + trampolines for `Ship::vfunc695` and `Defensible::vfunc695`.
type Page = CodePage<4096>;
/// Stride per entry on `PAGE`.
const STRIDE: u32 = 64;
/// Trampoline offset inside each stride.
const BACK: u32 = 32;
/// Number of hooked functions in this module.
const HOOKS: usize = 2;

/// First 7 bytes of both `Ship::vfunc695` (`0x7d4ab0`) and `Defensible::vfunc695` (`0x4d50f0`):
/// `mov rax, rsp; mov [rax+0x10], rbx`.
const HEAD: &[u8] = &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x10];

/// Entry facts for `Ship::vfunc695` and `Defensible::vfunc695`.
static ENTRIES: [facts::Site; HOOKS] = [
    facts::Site::new(function::SHIP_VFUNC695.rva, HEAD, None, 0, SiteKind::Entry, 0),
    facts::Site::new(function::DEFENSIBLE_VFUNC695.rva, HEAD, None, 0, SiteKind::Entry, 0),
];
/// Patch sites for `Ship::vfunc695` and `Defensible::vfunc695`.
static SITES: [Site; HOOKS] = [const { Site::new() }; HOOKS];
/// Executable jump/trampoline page.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// Cached running-image address of `Positional::vfunc695` (`0x751dc0` / 634655 `0x751ee0`).
static POS_VFUNC695: AtomicUsize = AtomicUsize::new(0);

/// Class ID of `U::Weapon` (`0x6b`).
const CLASS_WEAPON: i32 = 0x6b;
/// Class ID of `U::Ship` (`0x75`) for player occupied-ship check.
const CLASS_SHIP: i32 = 0x75;
/// Start bucket for `0x6b` Weapon scans (`+0xa0`, requires `>= 6` buckets).
const START_BUCKET: usize = 5;
/// Minimum bucket count required by `0x5b2450`.
const MIN_BUCKETS: usize = 6;
/// Parent-chain hop bound for Client 1 player occupied-ship check.
const MAX_HOPS: usize = 32;
/// List ID for first-8-diff reporting.
const LIST_WEAPONS: u32 = 3;

/// Cache of `Ship`/`Defensible` -> `0x6b` `Weapon` direct children (16,384 slots).
static WEAPON_CACHE: ParentCache<16384> = ParentCache::new();

/// Fetch trampoline `idx` (`0` = Ship, `1` = Defensible).
#[inline(always)]
fn orig_fn(idx: u32) -> Option<RenderWalkFn> {
    let addr = PAGE.get()?.address_at(idx * STRIDE + BACK)?;
    addr.as_c_fn::<RenderWalkFn>()
}

/// Tail-call `Positional::vfunc695` (flows through Commit 3's hook if present).
#[inline(always)]
fn call_positional(this: usize, view: usize, children: u8, detail: f32, scale: f32, extra: usize) {
    if let Some(func) = Address::new(POS_VFUNC695.load(Relaxed)).as_c_fn::<RenderWalkFn>() {
        func(this, view, children, detail, scale, extra);
    }
}

/// True when `this` is the presented player's occupied `0x75` ship (`0x7d4ae1..0x7d4b3d`).
fn is_own_ship(this: usize) -> bool {
    if let Some(binding) = pres_hooks::current() {
        return binding.occupied_ship_ptr as usize == this;
    }
    let uni = image::load_global(&universe::global::INSTANCE);
    if uni.is_null() {
        return false;
    }
    let player = uni.offset(universe::PLAYER.offset).load_plain::<Address>();
    if player.is_null() {
        return false;
    }
    let mut cur = player.offset(component::PARENT.offset).load_plain::<Address>();
    for _ in 0..MAX_HOPS {
        if cur.is_null() {
            return false;
        }
        if is_class_real(cur, CLASS_SHIP) {
            return cur.value() == this;
        }
        cur = cur.offset(component::PARENT.offset).load_plain::<Address>();
    }
    false
}

/// X4's own iterator in both functions.
static WALK: [X4Walk; 1] = [X4Walk {
    from: WalkFrom::Children,
    start: function::WEAPON_ITER_START,
    next: function::WEAPON_ITER_NEXT,
}];

/// Live unfiltered scan of `this + 0xa8` directly into a cache slot (zero stack buffer).
fn fill_weapons(parent: Address, writer: &mut SlotWriter<'_>) -> bool {
    scan_class_sink(children_container(parent), START_BUCKET, MIN_BUCKETS, CLASS_WEAPON, 0, &mut |e| {
        writer.push(e)
    })
}

/// Live unfiltered scan of `this + 0xa8` for `0x6b` weapons (cold spot-check path only).
fn scan_weapons_raw(parent: Address, out: &mut [u64; MAX_ENTRIES]) -> Option<usize> {
    let mut used = 0usize;
    let ok = scan_class_into(
        children_container(parent),
        START_BUCKET,
        MIN_BUCKETS,
        CLASS_WEAPON,
        0,
        out,
        &mut used,
    );
    ok.then_some(used)
}

/// Filter a pinned weapon buffer by live `[child + 0x68] == 0`.
fn filter_weapons_pinned(list: &Pinned<'_>, out: &mut [u64; MAX_ENTRIES]) -> usize {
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

/// Filter raw weapon entries by live `[child + 0x68] == 0`.
fn filter_weapons_live(raw: &[u64], out: &mut [u64; MAX_ENTRIES]) -> usize {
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
fn verify_weapons(mode: u32, parent: Address, rid: u64, list: &Pinned<'_>) -> bool {
    let mut cached_f = [0u64; MAX_ENTRIES];
    let c_len = filter_weapons_pinned(list, &mut cached_f);
    let mut live_f = [0u64; MAX_ENTRIES];
    let l_len = if mode == COMPARE {
        x4_list(&WALK, parent, &mut live_f)
    } else {
        let mut live_raw = [0u64; MAX_ENTRIES];
        let lr = scan_weapons_raw(parent, &mut live_raw);
        lr.map(|lr| filter_weapons_live(&live_raw[..lr], &mut live_f))
    };
    if let Some(l_len) = l_len
        && !list.changed()
        && !cache::verify_exact(LIST_WEAPONS, rid, current_step(), &cached_f[..c_len], &live_f[..l_len])
    {
        let _ = stats::inc(Metric::WpDiffs);
        return false;
    }
    true
}

/// Shared fast/compare path for `0x7d4ab0` (`pass_extra = 0`) and `0x4d50f0` (`pass_extra = extra`).
#[inline]
#[allow(clippy::too_many_arguments)]
fn run_weapons(
    orig: RenderWalkFn,
    this: usize,
    view: usize,
    children: u8,
    detail: f32,
    scale: f32,
    orig_extra: usize,
    pass_extra: usize,
) {
    let seq = stats::inc(Metric::WpCalls);
    let parent = Address::new(this);
    let rid = runtime_id(parent);
    let mode = active_mode();
    let run = |list: &Pinned<'_>, hit: bool| -> bool {
        if (mode == COMPARE || (mode == FAST && hit && (seq & SPOT_MASK) == 0))
            && (!verify_weapons(mode, parent, rid, list) || mode == COMPARE)
        {
            orig(this, view, children, detail, scale, orig_extra);
            return true;
        }
        for i in 0..list.len() {
            let Some((_, child)) = list.child(i) else { continue };
            if is_operational(child) {
                call_vfunc695(child, view, children, detail, scale, pass_extra);
            }
        }
        call_positional(this, view, children, detail, scale, pass_extra);
        true
    };
    let done = match WEAPON_CACHE.with_read(this, rid, |list| {
        let _ = stats::inc(Metric::WpHits);
        run(list, true)
    }) {
        Some(ok) => ok,
        None => WEAPON_CACHE
            .build_and_visit(this, rid, |w| fill_weapons(parent, w), |list| run(list, false))
            .unwrap_or(false),
    };
    if !done {
        orig(this, view, children, detail, scale, orig_extra);
    }
}

/// Hook on `Ship::vfunc695` (`0x7d4ab0`).
extern "C" fn ship_hook(this: usize, view: usize, children: u8, detail: f32, scale: f32, extra: usize) {
    let Some(orig) = orig_fn(0) else { return };
    if active_mode() == 0 || this == 0 || is_own_ship(this) {
        orig(this, view, children, detail, scale, extra);
        return;
    }
    run_weapons(orig, this, view, children, detail, scale, extra, 0);
}

/// Hook on `Defensible::vfunc695` (`0x4d50f0`).
extern "C" fn defensible_hook(this: usize, view: usize, children: u8, detail: f32, scale: f32, extra: usize) {
    let Some(orig) = orig_fn(1) else { return };
    if active_mode() == 0 || this == 0 {
        orig(this, view, children, detail, scale, extra);
        return;
    }
    run_weapons(orig, this, view, children, detail, scale, extra, extra);
}

/// Aim both entry sites at `page`.
fn aim(page: Page) -> bool {
    (0..HOOKS).all(|i| {
        SITES[i].aim_entry(&ENTRIES[i], c"cam_cull_6b", page.address_at(i as u32 * STRIDE));
        SITES[i].aimed()
    })
}

/// Allocate and populate `PAGE` for `Ship::vfunc695` and `Defensible::vfunc695`.
fn prepare() -> Option<Page> {
    let mapped = image::mapped(function::POSITIONAL_VFUNC695.rva)
        && image::mapped(universe::global::INSTANCE.rva)
        && ENTRIES.iter().all(|e| image::mapped(e.rva));
    if !mapped {
        return None;
    }
    POS_VFUNC695.store(image::address(function::POSITIONAL_VFUNC695.rva).value(), Relaxed);
    let page = Page::near(&function::SHIP_VFUNC695, aim)?;
    let codes = [Code::of::<RenderWalkFn>(ship_hook), Code::of::<RenderWalkFn>(defensible_hook)];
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

/// Arm `Ship::vfunc695` and `Defensible::vfunc695`.
pub(super) fn arm() -> bool {
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    let ok = page.is_some() && swap(true);
    if !ok {
        let _ = swap(false);
    }
    ok
}

/// Restore `Ship::vfunc695` and `Defensible::vfunc695`.
pub(super) fn restore() -> bool {
    swap(false)
}

/// Wait-free invalidation when `parent` gains or loses a direct child.
#[inline]
pub(super) fn invalidate(parent: usize) {
    WEAPON_CACHE.invalidate(parent);
}

/// Frame thread between steps: drain and drop crowded table only once zero helpers read it.
pub(super) fn trim_if_crowded() {
    cache::note_crowded_sweep(WEAPON_CACHE.try_sweep_crowded());
}

/// Frame thread between steps (Resync / save load / gate stop): clear all cached lists safely.
pub(super) fn forget() {
    let _ = WEAPON_CACHE.try_forget();
}

/// Emit `0x6b` counters into `PERF_ENGINE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("cc_wp_n", stats::total(Metric::WpCalls));
    row.u64("cc_wp_hit", stats::total(Metric::WpHits));
    row.u64("cc_wp_diff", stats::total(Metric::WpDiffs));
}
