//! List 3 (Commit 3): `Positional::vfunc695` (`0x751dc9`) cached `0x2a` (`EffectObject`) presence flag.
//!
//! `Positional::vfunc695` (`0x751dc0`) is tail-called by all 8 `vfunc695` overrides (`Ship`, `Defensible`,
//! `WalkableModule`, `Weapon`, `Cockpit`, `DockingBay`, `Engine`, `Player`) plus 93 concrete classes.
//! Its first 9 bytes are `test r8b, r8b; je 0x75214d` (`with_children == 0 -> return`), followed at
//! `0x751dc9` (634655 `0x751ee9`) by a clean 5-byte register-push prologue (`55 53 56 41 57`, zero
//! RIP-relative bytes, full C ABI entry state).
//!
//! Hooking `0x751dc9` lets X4 handle `with_children == 0` untouched across builds and lets us skip
//! scanning `this + 0xa0` (`ATTACHMENTS`) whenever a `Positional` has zero `0x2a` (`EffectObject`)
//! attachments (the vast majority of culled objects). Because `[EffectObject + 0x298]` is mutated without
//! `CHANGE_PARENT` by `EffectObject::ScheduleDelete` (`0xd79080`), we cache ONLY `0x2a` membership:
//! whenever `has_effects == true`, we immediately delegate to X4's trampoline so `[rbx + 0x298]` and
//! frustum culling are evaluated live on the exact same picture.
use x4::data::cam_cull::function;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, image};

use super::cache::{self, FlagCache};
use super::scan::{RenderWalkFn, attachments_container, container_has_class, runtime_id, x4_has_attachment};
use super::stats::{self, Metric};
use super::{COMPARE, FAST, SPOT_MASK, active_mode, current_step};

/// Code page holding our jump and 5-byte trampoline for `0x751dc9`.
type Page = CodePage<4096>;
/// Trampoline offset inside `PAGE`.
const BACK: u32 = 32;
/// Offset past `test r8b, r8b; je rel32` (9 bytes) inside `Positional::vfunc695`.
const BODY_OFFSET: u32 = 9;
/// First 5 bytes at `0x751dc9`: `push rbp; push rbx; push rsi; push r15`.
const BODY_HEAD: &[u8] = &[0x55, 0x53, 0x56, 0x41, 0x57];

/// Entry fact for `Positional::vfunc695 + 9` (`0x751dc9` / 634655 `0x751ee9`).
static ENTRY: facts::Site =
    facts::Site::new(function::POSITIONAL_VFUNC695.rva + BODY_OFFSET, BODY_HEAD, None, 0, SiteKind::Entry, 0);
/// Patch site for `0x751dc9`.
static SITE: Site = Site::new();
/// Executable jump/trampoline page.
static PAGE: Cell<Option<Page>> = Cell::new(None);

/// Class ID of `U::EffectObject` (`0x2a`).
const CLASS_EFFECT: i32 = 0x2a;
/// List ID for first-8-diff reporting.
const LIST_EFFECTS: u32 = 4;

/// Zero-heap presence cache: `this -> has_any_0x2a_attachment` (16,384 slots).
static EFFECT_CACHE: FlagCache<16384> = FlagCache::new();

/// Fetch `0x751dc9` trampoline.
#[inline(always)]
fn orig_fn() -> Option<RenderWalkFn> {
    PAGE.get()?.address_at(BACK)?.as_c_fn::<RenderWalkFn>()
}

/// Live check: does `this + 0xa0` (`ATTACHMENTS`) hold any `0x2a` `EffectObject`?
#[inline]
fn live_has_effect(obj: Address) -> bool {
    container_has_class(attachments_container(obj), 0, 1, CLASS_EFFECT)
}

/// Hook at `Positional::vfunc695 + 9` (`0x751dc9`; `children` is already guaranteed non-zero).
extern "C" fn effects_hook(this: usize, view: usize, children: u8, detail: f32, scale: f32, extra: usize) {
    let Some(orig) = orig_fn() else { return };
    let mode = active_mode();
    if mode == 0 || this == 0 {
        orig(this, view, children, detail, scale, extra);
        return;
    }
    let seq = stats::inc(Metric::EfCalls);
    let obj = Address::new(this);
    let rid = runtime_id(obj);
    let (has_effect, hit) = match EFFECT_CACHE.read(this, rid) {
        Some(flag) => {
            let _ = stats::inc(Metric::EfHits);
            (flag, true)
        }
        None => (EFFECT_CACHE.build(this, rid, || live_has_effect(obj)), false),
    };

    if mode == COMPARE || (mode == FAST && hit && (seq & SPOT_MASK) == 0) {
        let live = live_has_effect(obj);
        // against X4's own walk: an effect it meets must be known (one that is not known would not be drawn)
        let x4_has = mode == COMPARE && x4_has_attachment(&function::EFFECT_ITER_START, obj) == Some(true);
        if has_effect != live || (x4_has && !has_effect) {
            let _ = stats::inc(Metric::EfDiffs);
            cache::record_diff(
                LIST_EFFECTS,
                rid,
                current_step(),
                0,
                usize::from(has_effect),
                usize::from(live || x4_has),
                u64::from(has_effect),
                u64::from(x4_has),
            );
            orig(this, view, children, detail, scale, extra);
            return;
        }
        if mode == COMPARE {
            orig(this, view, children, detail, scale, extra);
            return;
        }
    }

    if !has_effect {
        let _ = stats::inc(Metric::EfSkips);
        return;
    }
    orig(this, view, children, detail, scale, extra);
}

/// Aim `SITE` at `page`.
fn aim(page: Page) -> bool {
    SITE.aim_entry(&ENTRY, c"cam_cull_2a", page.address_at(0));
    SITE.aimed()
}

/// Allocate and populate `PAGE` for `0x751dc9`.
fn prepare() -> Option<Page> {
    if !image::mapped(ENTRY.rva) {
        return None;
    }
    let page = Page::near(&function::POSITIONAL_VFUNC695, aim)?;
    let target = Code::of::<RenderWalkFn>(effects_hook);
    let back = image::address(ENTRY.rva).offset(BODY_HEAD.len());
    let written = page.write(|writer| writer.jump(0, target) && writer.trampoline(BACK, BODY_HEAD, back));
    written.then_some(page)
}

/// Install or restore `SITE` under `patch::freeze()`.
fn swap(on: bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let ok = if on { SITE.installed() || SITE.install() } else { !SITE.installed() || SITE.restore() };
    frozen.thaw();
    ok
}

/// Arm `Positional::vfunc695 + 9`.
pub(super) fn arm() -> bool {
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    let ok = page.is_some() && swap(true);
    if !ok {
        let _ = swap(false);
    }
    ok
}

/// Restore `Positional::vfunc695 + 9`.
pub(super) fn restore() -> bool {
    swap(false)
}

/// Wait-free invalidation when `parent` gains or loses an attachment.
#[inline]
pub(super) fn invalidate(parent: usize) {
    EFFECT_CACHE.invalidate(parent);
}

/// Frame thread between steps: drain and drop crowded table only once zero helpers read it.
pub(super) fn trim_if_crowded() {
    cache::note_crowded_sweep(EFFECT_CACHE.try_sweep_crowded());
}

/// Frame thread between steps (Resync / save load / gate stop): clear all cached flags safely.
pub(super) fn forget() {
    let _ = EFFECT_CACHE.try_forget();
}

/// Emit `0x2a` counters into `PERF_ENGINE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("cc_ef_n", stats::total(Metric::EfCalls));
    row.u64("cc_ef_hit", stats::total(Metric::EfHits));
    row.u64("cc_ef_skip", stats::total(Metric::EfSkips));
    row.u64("cc_ef_diff", stats::total(Metric::EfDiffs));
}
