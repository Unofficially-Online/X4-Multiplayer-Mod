//! List 5 (Commit 5): `Weapon_iter_0b` (`0x8688b0`) `0x0b` (`Bullet`) presence cache + `Component::Cleanup`
//! (`0x3d25b0`) ABA guard.
//!
//! `Weapon::vfunc695` (`0x81b960`) is SHA-256 pinned by `pilot_aim` and hooked by `pipe_walk`, so we never
//! touch `0x81b960`. Instead we hook its sole helper `Weapon_iter_0b` (`0x8688b0` / 634655 `0x8689d0`, sole
//! caller `0x81b99b`), which initializes the 40-byte iterator over `attachments + 8` (`bucket >= 2`,
//! `min_buckets = 3`, class `0x0b` `Bullet`).
//!
//! Because `0x8688b0` receives `attachments + 8` (a heap container with no `RUNTIME_ID` header), ABA on
//! freed-and-reused container memory is blocked by hooking `Component::Cleanup` (`0x3d25b0` / 634655
//! `0x3d26d0`) to invalidate `[self + 0xa0] + 8` BEFORE freeing `ATTACHMENTS`, in addition to invalidating
//! `[parent + 0xa0] + 8` on every `Component::ChangeParent`. When a weapon has no `0x0b` beam bullet (vast
//! majority), we zero the 40-byte `out_iter` and return; when firing a beam, we run X4's trampoline.
use x4::data::cam_cull::{COMP_ATTACHMENTS_OFFSET, function};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, image};

use super::cache::{self, FlagCache};
use super::scan::container_has_class;
use super::stats::{self, Metric};
use super::{COMPARE, FAST, SPOT_MASK, active_mode, current_step};

/// `Weapon_iter_0b(out_iter, attachments_inner) -> out_iter`.
type IterInitFn = extern "C" fn(usize, usize) -> usize;
/// `Component::Cleanup(this, ...)` (forwards up to 4 registers verbatim).
type CleanupFn = extern "C" fn(usize, usize, usize, usize) -> usize;
/// Code page holding jumps + trampolines for `Weapon_iter_0b` and `Component::Cleanup`.
type Page = CodePage<4096>;
/// Stride per entry on `PAGE`.
const STRIDE: u32 = 64;
/// Trampoline offset inside each stride.
const BACK: u32 = 32;
/// Number of hooked functions in this module.
const HOOKS: usize = 2;

/// First 5 bytes of `Weapon_iter_0b` (`0x8688b0`): `mov [rsp+8], rbx`.
const ITER_HEAD: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x08];
/// First 5 bytes of `Component::Cleanup` (`0x3d25b0`): `mov [rsp+0x18], rbx`.
const CLEANUP_HEAD: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x18];

/// Entry facts for `Weapon_iter_0b` and `Component::Cleanup`.
static ENTRIES: [facts::Site; HOOKS] = [
    facts::Site::new(function::WEAPON_ITER_0B.rva, ITER_HEAD, None, 0, SiteKind::Entry, 0),
    facts::Site::new(function::COMPONENT_CLEANUP.rva, CLEANUP_HEAD, None, 0, SiteKind::Entry, 0),
];
/// Patch sites for `Weapon_iter_0b` and `Component::Cleanup`.
static SITES: [Site; HOOKS] = [const { Site::new() }; HOOKS];
/// Executable jump/trampoline page.
static PAGE: Cell<Option<Page>> = Cell::new(None);

/// Class ID of `U::Bullet` (`0x0b`).
const CLASS_BULLET: i32 = 0x0b;
/// Start bucket for `0x0b` scans (`+0x40`, requires `>= 3` buckets).
const START_BUCKET: usize = 2;
/// Minimum bucket count required by `0x8688b0`.
const MIN_BUCKETS: usize = 3;
/// Number of 8-byte words in X4's 40-byte iterator output struct.
const ITER_WORDS: usize = 5;
/// List ID for first-8-diff reporting.
const LIST_BEAMS: u32 = 6;

/// Zero-heap presence cache: `attachments_inner -> has_any_0x0b_bullet` (8,192 slots).
static BEAM_CACHE: FlagCache<8192> = FlagCache::new();

/// Fetch `Weapon_iter_0b` trampoline.
#[inline(always)]
fn orig_iter() -> Option<IterInitFn> {
    PAGE.get()?.address_at(BACK)?.as_c_fn::<IterInitFn>()
}

/// Fetch `Component::Cleanup` trampoline.
#[inline(always)]
fn orig_cleanup() -> Option<CleanupFn> {
    PAGE.get()?.address_at(STRIDE + BACK)?.as_c_fn::<CleanupFn>()
}

/// Live check: does `attachments_inner` (`container + 8`) hold any `0x0b` bullet in buckets `>= 2`?
#[inline]
fn live_has_beam(attachments_inner: usize) -> bool {
    if attachments_inner < 8 {
        return false;
    }
    container_has_class(Address::new(attachments_inner - 8), START_BUCKET, MIN_BUCKETS, CLASS_BULLET)
}

/// Write an empty 40-byte iterator struct (`[out_iter..out_iter+0x28] = 0`).
#[inline(always)]
fn write_empty_iter(out_iter: usize) {
    let out = Address::new(out_iter);
    for i in 0..ITER_WORDS {
        out.offset(i * size_of::<u64>()).store_plain(0u64);
    }
}

/// Hook on `Weapon_iter_0b` (`0x8688b0`).
extern "C" fn iter_hook(out_iter: usize, attachments_inner: usize) -> usize {
    let Some(orig) = orig_iter() else { return out_iter };
    let mode = active_mode();
    if mode == 0 || out_iter == 0 || attachments_inner < 8 {
        return orig(out_iter, attachments_inner);
    }
    let seq = stats::inc(Metric::BmCalls);
    let (has_beam, hit) = match BEAM_CACHE.read(attachments_inner, 0) {
        Some(flag) => {
            let _ = stats::inc(Metric::BmHits);
            (flag, true)
        }
        None => (BEAM_CACHE.build(attachments_inner, 0, || live_has_beam(attachments_inner)), false),
    };

    if mode == COMPARE || (mode == FAST && hit && (seq & SPOT_MASK) == 0) {
        let live = live_has_beam(attachments_inner);
        let mismatch = has_beam != live;
        if mode == COMPARE {
            let ret = orig(out_iter, attachments_inner);
            let x4_has = Address::new(out_iter).load_plain::<usize>() != 0;
            if mismatch || (!has_beam && x4_has) {
                let _ = stats::inc(Metric::BmDiffs);
                cache::record_diff(
                    LIST_BEAMS,
                    attachments_inner as u64,
                    current_step(),
                    0,
                    usize::from(has_beam),
                    usize::from(live || x4_has),
                    u64::from(has_beam),
                    u64::from(x4_has),
                );
            }
            return ret;
        }
        if mismatch {
            let _ = stats::inc(Metric::BmDiffs);
            cache::record_diff(
                LIST_BEAMS,
                attachments_inner as u64,
                current_step(),
                0,
                usize::from(has_beam),
                usize::from(live),
                u64::from(has_beam),
                u64::from(live),
            );
            return orig(out_iter, attachments_inner);
        }
    }

    if !has_beam {
        let _ = stats::inc(Metric::BmSkips);
        write_empty_iter(out_iter);
        return out_iter;
    }
    orig(out_iter, attachments_inner)
}

/// Hook on `Component::Cleanup` (`0x3d25b0`): evict `[this + 0xa0] + 8` before X4 frees `ATTACHMENTS`.
extern "C" fn cleanup_hook(this: usize, b: usize, c: usize, d: usize) -> usize {
    let Some(orig) = orig_cleanup() else { return 0 };
    let att_inner = if this != 0 {
        Address::new(this)
            .offset(COMP_ATTACHMENTS_OFFSET as usize)
            .read::<Address>()
            .filter(|a| !a.is_null())
            .map_or(0, |a| a.offset(8).value())
    } else {
        0
    };
    if att_inner != 0 {
        BEAM_CACHE.invalidate(att_inner);
    }
    let ret = orig(this, b, c, d);
    if att_inner != 0 {
        BEAM_CACHE.invalidate(att_inner);
    }
    ret
}

/// Aim both entry sites at `page`.
fn aim(page: Page) -> bool {
    (0..HOOKS).all(|i| {
        SITES[i].aim_entry(&ENTRIES[i], c"cam_cull_0b", page.address_at(i as u32 * STRIDE));
        SITES[i].aimed()
    })
}

/// Allocate and populate `PAGE` for `Weapon_iter_0b` and `Component::Cleanup`.
fn prepare() -> Option<Page> {
    if !ENTRIES.iter().all(|e| image::mapped(e.rva)) {
        return None;
    }
    let page = Page::near(&function::WEAPON_ITER_0B, aim)?;
    let codes = [Code::of::<IterInitFn>(iter_hook), Code::of::<CleanupFn>(cleanup_hook)];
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

/// Arm `Weapon_iter_0b` and `Component::Cleanup`.
pub(super) fn arm() -> bool {
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    let ok = page.is_some() && swap(true);
    if !ok {
        let _ = swap(false);
    }
    ok
}

/// Restore `Weapon_iter_0b` and `Component::Cleanup`.
pub(super) fn restore() -> bool {
    swap(false)
}

/// Wait-free invalidation of `parent`'s `ATTACHMENTS` inner container pointer (`[parent + 0xa0] + 8`).
#[inline]
pub(super) fn invalidate_parent(parent: Address) {
    if let Some(att) = parent.offset(COMP_ATTACHMENTS_OFFSET as usize).read::<Address>()
        && !att.is_null()
    {
        BEAM_CACHE.invalidate(att.offset(8).value());
    }
}

/// Frame thread between steps: drain and drop crowded table only once zero helpers read it.
pub(super) fn trim_if_crowded() {
    cache::note_crowded_sweep(BEAM_CACHE.try_sweep_crowded());
}

/// Frame thread between steps (Resync / save load / gate stop): clear all cached flags safely.
pub(super) fn forget() {
    let _ = BEAM_CACHE.try_forget();
}

/// Emit `0x0b` counters into `PERF_ENGINE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("cc_bm_n", stats::total(Metric::BmCalls));
    row.u64("cc_bm_hit", stats::total(Metric::BmHits));
    row.u64("cc_bm_skip", stats::total(Metric::BmSkips));
    row.u64("cc_bm_diff", stats::total(Metric::BmDiffs));
}
