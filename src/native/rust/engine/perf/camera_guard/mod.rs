//! Camera movement-controller chain guard (`camera + 0x20`) for concurrent presentation jobs (GitHub #43).
//!
//! In stock X4, VBI slot 9 (`SFX_Base::Move` -> `component.get_camera_offset` -> `camera.get_offset` ->
//! `player.is_seated` -> `camera.has_animation_controller`) and VBI slot 10 (`GameRender::Move` ->
//! `Camera::Render`) run sequentially on `MoveWorker`. When `X4MP_PICTURE_WINDOW` or `X4MP_PICTURE` offloads
//! `GameRender::Move` onto a background helper thread, `Camera::Render` (`0x983160`) retires finished movement
//! controllers (such as an undock shake/animation controller ~2-3 s after undocking) by calling
//! `controller.detach_free(link, 1)` (`0x675f50`) BEFORE unlinking the node from `camera + 0x20` / `prev + 0x80`.
//! Concurrently, `MoveWorker` in `camera.has_animation_controller` (`0x70eaa0`) or `camera.get_offset`
//! (`0x97a300`) can read the same link, call `IsOfClass(6)`, and then reload a zeroed vtable pointer (`rax=0`)
//! at `call [rax + 0xa0]` (`0x70eae8`), crashing with `0xC0000005`.
//!
//! Two-layer defense:
//! 1. `age_player_camera()` proactively retires already-finished links on `g_Universe->player_camera + 0x20`
//!    synchronously on `MoveWorker` inside `early::freeze()` before launching the helper job.
//! 2. Four verified entry hooks (`has_animation_controller`, `get_offset`, `unlink_controller`, `render`)
//!    serialize chain walks and mutations behind a reentrant leaf lock (`CAMERA_LOCK`) whenever a helper job
//!    is active. Both `render_hook` and `unlink_controller_hook` unlink finished/target links from the chain
//!    BEFORE releasing `CAMERA_LOCK` and call `detach_free(link, 1)` OUTSIDE `CAMERA_LOCK`, so no concurrent
//!    reader can ever observe a freed controller and `CAMERA_LOCK` never invokes destructors/events while held
//!    (strict lock order: `events_lock` -> `CAMERA_LOCK` -> `pose_guard`).
//!
//! Fails closed: if any pin or prologue does not match X4's verified bytes, `ensure()` returns `false` and
//! `events_lock::ready_picture()` keeps the frame serial on `MoveWorker`.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{camera, camera_movement_controller as link_class, universe};
use x4::facts::Function;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::thread::{self, CONTROL};
use x4::{Address, Cell, Row, image, mem, os, pin_ok};

/// `camera.has_animation_controller` (`0x70eaa0`): `(player) -> bool`.
type HasAnimFn = extern "C" fn(usize) -> u8;
/// `camera.get_offset` (`0x97a300`): `(camera, out_posrot, time, zone)`.
type GetOffsetFn = extern "C" fn(usize, usize, f64, usize);
/// `camera.unlink_controller` (`0x9828a0`): `(camera, target) -> next_or_target`.
type UnlinkFn = extern "C" fn(usize, usize) -> usize;
/// `camera.render` (`0x983160`): `(camera)`.
type RenderFn = extern "C" fn(usize);
/// `camera_movement_controller.detach` (`0x675f50`): `(link, delete_flag) -> next`.
pub(crate) type DetachFn = extern "C" fn(Address, u8) -> Address;
/// `CameraMovementController::IsFinished` (vtable slot 54, `+0x1b0`): `(link) -> bool`.
type FinishedFn = extern "C" fn(Address) -> u8;

/// Executable near page holding all 4 wrapper jumps and trampolines (`4 * 64 = 256 <= 4096` bytes).
type Page = CodePage<4096>;
/// Stolen prologue buffer (at most 8 bytes, within one 16-byte CAS block).
type Head = [u8; 8];

/// Number of hooked entry sites.
const SITES: usize = 4;
/// Bitmask with all 4 sites installed.
const ALL_MASK: u32 = (1u32 << SITES) - 1;
/// Byte spacing between site slots on `Page`.
const STRIDE: u32 = 64;
/// Offset from wrapper jump to trampoline inside each slot.
const BACK: u32 = 16;
/// Tries to stop the other threads with none of them inside a head we replace, 1 ms apart.
const SWITCH_ATTEMPTS: u32 = 50;
/// A guard of the walks against a loop and nothing else: X4's own walks have none, and a long fight hangs shakes on
/// the camera by the hundred. A link not found is one that X4 believes gone while it still stands on the chain.
const MAX_LINKS: usize = 1 << 16;
/// Finished controllers taken off under the lock before they are freed outside it; then the next ones.
const RETIRED_AT_ONCE: usize = 64;

/// Site indices.
/// `HasAnimationController`.
const IDX_HAS_ANIM: usize = 0;
/// `GetOffset`.
const IDX_GET_OFFSET: usize = 1;
/// `UnlinkController`.
const IDX_UNLINK: usize = 2;
/// `Render`.
const IDX_RENDER: usize = 3;

/// Expected non-RIP-relative prologue bytes (identical on X4 9.00 `611726` and `634655`).
const HEAD_HAS_ANIM: &[u8] = &[0x40, 0x53, 0x48, 0x83, 0xec, 0x20]; // push rbx; sub rsp, 0x20
/// The same of `GetOffset`.
const HEAD_GET_OFFSET: &[u8] = &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x68, 0x18]; // mov rax, rsp; mov [rax+0x18], rbp
/// The same of `UnlinkController`.
const HEAD_UNLINK: &[u8] = &[0x40, 0x53, 0x48, 0x83, 0xec, 0x20]; // push rbx; sub rsp, 0x20
/// The same of `Render`.
const HEAD_RENDER: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x20]; // mov [rsp+0x20], rbx

/// Static descriptor for one hooked X4 function entry.
struct Spec {
    /// The function.
    func: &'static Function,
    /// The bytes it must begin with.
    expected_head: &'static [u8],
}

/// The hooked functions, in the order of the site indices.
const SPECS: [Spec; SITES] = [
    Spec { func: &camera::proposed::function::HAS_ANIMATION_CONTROLLER, expected_head: HEAD_HAS_ANIM },
    Spec { func: &camera::proposed::pin::GET_OFFSET, expected_head: HEAD_GET_OFFSET },
    Spec { func: &camera::proposed::function::UNLINK_CONTROLLER, expected_head: HEAD_UNLINK },
    Spec { func: &camera::proposed::function::RENDER, expected_head: HEAD_RENDER },
];

/// Pass enrolled in `camera_guard` (one bit each).
#[derive(Clone, Copy)]
#[repr(u32)]
pub(crate) enum User {
    /// Picture window / parked picture / UI helper active via `events_lock` or `picture::wait`.
    PictureWindow = 0,
}

/// Live and saved bytes of one hooked site.
#[derive(Clone, Copy)]
struct Site {
    /// Where it is, from the start of the image.
    rva: u32,
    /// Where it is in this process.
    at: Address,
    /// Bytes replaced.
    len: usize,
    /// X4's bytes.
    original: Head,
    /// Ours.
    jump: Head,
}

/// Prepared immutable near page, site table, and verified `detach_free` entry.
#[derive(Clone, Copy)]
struct Hooks {
    /// The page with the wrappers.
    page: Page,
    /// The sites, checked.
    sites: [Site; SITES],
    /// X4's function that takes a controller off.
    detach: DetachFn,
}

/// Prepared once; the page is never rewritten once any call can reach it.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// Published with `Release` immediately after `HOOKS.set(Some(_))` and BEFORE any `swap_block`, so
/// `restore_in_copy` / `unmask_bytes` / `unpatch_copy` never see an unmasked jump mid-install.
static PREPARED: AtomicBool = AtomicBool::new(false);
/// Bitmask of currently installed sites (`0` or `ALL_MASK`).
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Install attempted once per session (frame thread).
static TRIED: AtomicBool = AtomicBool::new(false);
/// Why the one attempt was refused (`cg_why`): 0 it was not, else one of the `REFUSED_*`.
static REFUSED: AtomicU32 = AtomicU32::new(0);
/// A pin, a prologue or the near page.
const REFUSED_PREPARE: u32 = 1;
/// The other threads could not be stopped, or one stood inside a head at every try.
const REFUSED_FREEZE: u32 = 2;
/// A jump did not go in, or was not there afterwards.
const REFUSED_JUMPS: u32 = 3;
/// Open user bitmask; non-zero while a concurrent presentation helper may run.
static OPEN: AtomicU32 = AtomicU32::new(0);
/// Every user bit ever opened.
static SEEN: AtomicU32 = AtomicU32::new(0);
/// Leaf SRW lock serializing `camera + 0x20` walks and unlinks while `OPEN != 0`.
static CAMERA_LOCK: x4::sync::SrwLock = x4::sync::SrwLock::new();
/// Thread ID currently holding `CAMERA_LOCK` (`0` = none) for reentrant calls (`get_offset` -> `has_anim`).
static HELD_BY: AtomicU32 = AtomicU32::new(0);
/// Guarded calls serialized under `CAMERA_LOCK`.
static ASKS: AtomicU64 = AtomicU64::new(0);
/// Finished camera controllers safely retired (pre-aged or aged in `render_hook`).
static AGED: AtomicU64 = AtomicU64::new(0);
/// Walks that `MAX_LINKS` ended before the chain did: 0, or a link may have stayed unseen.
static CUT: AtomicU64 = AtomicU64::new(0);
/// Time spent waiting for `CAMERA_LOCK`, ns.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);

/// Build site `i`'s 5-byte relative jump padded with `0xcc` up to `len`, if displacement fits `i32`.
fn build_jump(at: Address, page: Page, i: usize, len: usize, original: &Head) -> Option<Head> {
    let rel = patch::rel32(at, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut head = *original;
    head[..5].copy_from_slice(&patch::jump_bytes(rel));
    head[5..len].fill(0xcc);
    Some(head)
}

/// Wrapper function pointer for site `i`.
fn wrapper(i: usize) -> Option<Code> {
    match i {
        IDX_HAS_ANIM => Some(Code::of::<HasAnimFn>(has_anim_hook)),
        IDX_GET_OFFSET => Some(Code::of::<GetOffsetFn>(get_offset_hook)),
        IDX_UNLINK => Some(Code::of::<UnlinkFn>(unlink_controller_hook)),
        IDX_RENDER => Some(Code::of::<RenderFn>(render_hook)),
        _ => None,
    }
}

/// Verify all 4 entry pins + `detach_free` pin, allocate one near page, and emit jumps + trampolines.
fn prepare() -> Option<Hooks> {
    if !pin_ok(&link_class::proposed::pin::DETACH) {
        return None;
    }
    let detach = link_class::proposed::pin::DETACH.entry().as_c_fn::<DetachFn>()?;
    let mut originals = [[0u8; 8]; SITES];
    for (i, spec) in SPECS.iter().enumerate() {
        if !image::mapped(spec.func.rva) || !pin_ok(spec.func) {
            return None;
        }
        let at = spec.func.entry();
        if at.value() & 15 != 0 {
            return None;
        }
        let bytes = at.read::<[u8; 8]>()?;
        let len = spec.expected_head.len();
        if !(5..=8).contains(&len) || &bytes[..len] != spec.expected_head {
            return None;
        }
        originals[i][..len].copy_from_slice(&bytes[..len]);
    }
    let anchor = SPECS[IDX_RENDER].func;
    let page = Page::near(anchor, |page| {
        SPECS.iter().enumerate().all(|(i, spec)| {
            build_jump(spec.func.entry(), page, i, spec.expected_head.len(), &originals[i]).is_some()
        })
    })?;
    let mut sites = [Site { rva: 0, at: Address::NULL, len: 0, original: [0; 8], jump: [0; 8] }; SITES];
    for (i, spec) in SPECS.iter().enumerate() {
        let at = spec.func.entry();
        let len = spec.expected_head.len();
        sites[i] = Site {
            rva: spec.func.rva,
            at,
            len,
            original: originals[i],
            jump: build_jump(at, page, i, len, &originals[i])?,
        };
    }
    if !page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let offset = i as u32 * STRIDE;
            wrapper(i).is_some_and(|code| w.jump(offset, code))
                && w.trampoline(offset + BACK, &site.original[..site.len], site.at.offset(site.len))
        })
    }) {
        return None;
    }
    Some(Hooks { page, sites, detach })
}

/// Atomically CAS one site between X4's original bytes and our jump.
fn exchange(site: Site, bit: u32, install: bool) -> bool {
    let mask = INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.jump) } else { (site.jump, site.original) };
    if !patch::swap_block(Address::new(image::base() as usize), site.rva, &old[..site.len], &new[..site.len])
    {
        return false;
    }
    INSTALLED.store(mask ^ bit, Release);
    true
}

/// Whether `site` holds our jump NOW, by the raw bytes. Never by `Address::read`: that is the gate's `read_local`,
/// whose view (`fp_patch_view`, which asks `unpatch_copy` below) answers X4's own bytes where our jump is, so the
/// guard took its own jumps for missing. The site lies in X4's code, readable for the whole process.
fn holds_jump(site: &Site) -> bool {
    site.at.load_plain::<Head>()[..site.len] == site.jump[..site.len]
}

/// Restore every installed site in reverse order.
fn remove_all(hooks: Hooks) -> bool {
    hooks.sites.iter().enumerate().rev().fold(true, |ok, (i, site)| exchange(*site, 1 << i, false) && ok)
}

/// `rip` stands behind the first instruction of a head we replace: resumed there after the swap, it would run the
/// middle of our jump. At the head's first byte it runs the jump, behind the head X4's own code.
fn inside_head(site: &Site, rip: u64) -> bool {
    let at = site.at.value() as u64;
    rip > at && rip < at + site.len as u64
}

/// Every other thread stopped and none of them inside a head; None after `SWITCH_ATTEMPTS` tries (all resumed).
fn freeze_clear(hooks: &Hooks) -> Option<patch::Frozen> {
    for _ in 0..SWITCH_ATTEMPTS {
        let frozen = patch::freeze()?;
        let clear = frozen.threads().all(|(t, _)| {
            t.context(CONTROL).is_some_and(|c| !hooks.sites.iter().any(|site| inside_head(site, c.rip())))
        });
        if clear {
            return Some(frozen);
        }
        frozen.thaw();
        thread::sleep(1);
    }
    None
}

/// Frame thread, before a concurrent presentation job launches: install once, failing closed on any mismatch.
pub(crate) fn ensure() -> bool {
    if INSTALLED.load(Acquire) == ALL_MASK {
        return true;
    }
    if TRIED.swap(true, Relaxed) {
        return false;
    }
    let Some(hooks) = prepare() else {
        REFUSED.store(REFUSED_PREPARE, Relaxed);
        return false;
    };
    HOOKS.set(Some(hooks));
    PREPARED.store(true, Release);
    let Some(frozen) = freeze_clear(&hooks) else {
        REFUSED.store(REFUSED_FREEZE, Relaxed);
        return false;
    };
    let ok = hooks.sites.iter().enumerate().all(|(i, site)| exchange(*site, 1 << i, true))
        && hooks.sites.iter().all(holds_jump);
    if !ok {
        REFUSED.store(REFUSED_JUMPS, Relaxed);
        remove_all(hooks);
    }
    frozen.thaw();
    ok
}

/// The image test (`test_shared_image.h`, a private copy of X4's image): the guard goes in, every pin of the four
/// functions and of `detach` still reads as X4's while the jumps stand, and X4's bytes come back. 0 when all holds,
/// else the number of the first thing that did not. Everything is as before the call afterwards.
pub fn image_test() -> u32 {
    let ends = || {
        HOOKS.set(None);
        PREPARED.store(false, Release);
        TRIED.store(false, Relaxed);
        REFUSED.store(0, Relaxed);
    };
    if INSTALLED.load(Acquire) != 0 || PREPARED.load(Acquire) || TRIED.load(Relaxed) {
        return 1;
    }
    if !ensure() {
        let why = 10 + REFUSED.load(Relaxed);
        ends();
        return why;
    }
    let hooks = HOOKS.get().expect("camera_guard hooks");
    let mut failed = 0;
    if !hooks.sites.iter().all(holds_jump) {
        failed = 2;
    }
    for (i, site) in hooks.sites.iter().enumerate() {
        if !overlaps(site.at, site.len) {
            failed = 20 + i as u32;
        }
        if !pin_ok(SPECS[i].func) {
            failed = 30 + i as u32;
        }
    }
    if !pin_ok(&link_class::proposed::pin::DETACH) {
        failed = 3;
    }
    if !restore() || installed() {
        failed = 4;
    }
    let back = |site: &Site| site.at.load_plain::<Head>()[..site.len] == site.original[..site.len];
    if !hooks.sites.iter().all(back) || hooks.sites.iter().any(|site| overlaps(site.at, site.len)) {
        failed = 5;
    }
    ends();
    failed
}

/// True when all 4 camera-chain hooks are installed.
pub(crate) fn installed() -> bool {
    INSTALLED.load(Acquire) == ALL_MASK
}

/// Mark `user`'s concurrent window open or closed (frame thread).
pub(crate) fn open(user: User, on: bool) {
    let bit = 1u32 << user as u32;
    if on {
        SEEN.fetch_or(bit, Relaxed);
        OPEN.fetch_or(bit, AcqRel);
    } else {
        OPEN.fetch_and(!bit, AcqRel);
    }
}

/// True while any concurrent presentation user has opened the guard.
fn guarded() -> bool {
    OPEN.load(Acquire) != 0
}

/// Run `body` holding `CAMERA_LOCK`, reentrantly if the current thread already holds it.
pub(crate) fn locked<R>(body: impl FnOnce() -> R) -> R {
    let me = os::thread_id();
    if HELD_BY.load(Relaxed) == me {
        return body();
    }
    let start = os::now_ns();
    CAMERA_LOCK.with_exclusive(|| {
        WAIT_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        HELD_BY.store(me, Relaxed);
        let result = body();
        HELD_BY.store(0, Relaxed);
        result
    })
}

/// Trampoline address for site `i`.
fn trampoline(i: usize) -> Address {
    HOOKS.get().expect("camera_guard page").page.address_at(i as u32 * STRIDE + BACK).expect("trampoline")
}

/// Guarded read of a `Plain` value (`x4c_read` in production; null-checked plain load in standalone `cargo test`
/// where `cstubs` panics on `x4c_read`).
#[inline]
fn read_guarded<T: x4::mem::Plain>(addr: Address) -> Option<T> {
    #[cfg(not(test))]
    {
        addr.read::<T>()
    }
    #[cfg(test)]
    {
        (!addr.is_null()).then(|| addr.load_plain::<T>())
    }
}

/// Unlink every finished movement controller (`IsFinished(link) != 0`) from `camera + 0x20` while holding
/// `CAMERA_LOCK`, then destroy/free every unlinked controller via `detach(link, 1)` OUTSIDE `CAMERA_LOCK`.
/// Returns the number of controllers retired.
pub(crate) fn age_chain_with(camera_at: Address, detach: DetachFn) -> u32 {
    if camera_at.is_null() {
        return 0;
    }
    let mut all = 0usize;
    loop {
        let mut retired = [Address::NULL; RETIRED_AT_ONCE];
        let count = locked(|| finished_off(camera_at, &mut retired));
        for &link in &retired[..count] {
            let _ = detach(link, 1);
        }
        all += count;
        if count < RETIRED_AT_ONCE {
            break; // not full: the walk came to its end
        }
    }
    if all != 0 {
        AGED.fetch_add(all as u64, Relaxed);
    }
    all as u32
}

/// Under `CAMERA_LOCK`: the finished controllers off the chain into `retired`, as many as it holds; how many.
fn finished_off(camera_at: Address, retired: &mut [Address; RETIRED_AT_ONCE]) -> usize {
    let mut count = 0usize;
    let mut slot_ptr = camera_at.offset(camera::MOVEMENT_CONTROLLER);
    for _ in 0..MAX_LINKS {
        let Some(link) = read_guarded::<Address>(slot_ptr) else {
            return count;
        };
        if link.is_null() || count == retired.len() {
            return count;
        }
        let Some(next) = read_guarded::<Address>(link.offset(link_class::proposed::NEXT)) else {
            return count;
        };
        let Some(vtable) = read_guarded::<Address>(link).filter(|vt| !vt.is_null()) else {
            return count;
        };
        let Some(finished_fn) = read_guarded::<Address>(vtable.offset(link_class::slot::FINISHED.offset()))
            .and_then(|a| a.as_c_fn::<FinishedFn>())
        else {
            return count;
        };
        if finished_fn(link) != 0 {
            // Re-verify the slot still points at `link` before unlinking it ahead of destruction.
            if read_guarded::<Address>(slot_ptr) != Some(link) {
                return count;
            }
            slot_ptr.store_plain(next);
            retired[count] = link;
            count += 1;
            continue;
        }
        slot_ptr = link.offset(link_class::proposed::NEXT);
    }
    CUT.fetch_add(1, Relaxed);
    count
}

/// Unlink `target` from `camera + 0x20` while holding `CAMERA_LOCK`, then destroy/free `target` via
/// `detach(target, 1)` OUTSIDE `CAMERA_LOCK`. Mirrors X4's `camera.unlink_controller` (`0x9828a0`) return
/// semantics: `0` when `target` is null, `next` when unlinked, `target` when not found on the chain.
pub(crate) fn unlink_controller_with(camera_at: Address, target: Address, detach: DetachFn) -> Address {
    if target.is_null() {
        return Address::NULL;
    }
    if camera_at.is_null() {
        return target;
    }
    let unlinked_next = locked(|| {
        let mut slot_ptr = camera_at.offset(camera::MOVEMENT_CONTROLLER);
        for _ in 0..MAX_LINKS {
            let link = read_guarded::<Address>(slot_ptr)?;
            if link.is_null() {
                return None;
            }
            let next = read_guarded::<Address>(link.offset(link_class::proposed::NEXT))?;
            if link == target {
                slot_ptr.store_plain(next);
                return Some(next);
            }
            slot_ptr = link.offset(link_class::proposed::NEXT);
        }
        CUT.fetch_add(1, Relaxed);
        None
    });
    match unlinked_next {
        Some(next) => {
            let _ = detach(target, 1);
            next
        }
        None => target,
    }
}

/// Proactively retire finished movement controllers on `g_Universe->player_camera + 0x20` synchronously on
/// `MoveWorker` before dispatching a Picture Window job (Layer 1 defense).
pub(crate) fn age_player_camera() -> u32 {
    let detach = match HOOKS.get() {
        Some(hooks) => hooks.detach,
        None => {
            if !pin_ok(&link_class::proposed::pin::DETACH) {
                return 0;
            }
            let Some(f) = link_class::proposed::pin::DETACH.entry().as_c_fn::<DetachFn>() else {
                return 0;
            };
            f
        }
    };
    let Some(univ) = image::read_global::<Address>(&universe::global::INSTANCE) else {
        return 0;
    };
    if univ.is_null() {
        return 0;
    }
    let Some(cam) = univ.offset(universe::proposed::PLAYER_CAMERA).read::<Address>() else {
        return 0;
    };
    if cam.is_null() {
        return 0;
    }
    age_chain_with(cam, detach)
}

/// Entry wrapper for `camera.has_animation_controller` (`0x70eaa0`).
extern "C" fn has_anim_hook(player: usize) -> u8 {
    let original = trampoline(IDX_HAS_ANIM).as_c_fn::<HasAnimFn>().expect("has_anim trampoline");
    if !guarded() {
        return original(player);
    }
    ASKS.fetch_add(1, Relaxed);
    locked(|| original(player))
}

/// Entry wrapper for `camera.get_offset` (`0x97a300`).
extern "C" fn get_offset_hook(camera_at: usize, out: usize, time: f64, zone: usize) {
    let original = trampoline(IDX_GET_OFFSET).as_c_fn::<GetOffsetFn>().expect("get_offset trampoline");
    if !guarded() {
        original(camera_at, out, time, zone);
        return;
    }
    ASKS.fetch_add(1, Relaxed);
    locked(|| original(camera_at, out, time, zone));
}

/// Entry wrapper for `camera.unlink_controller` (`0x9828a0`).
extern "C" fn unlink_controller_hook(camera_at: usize, target: usize) -> usize {
    if !guarded() {
        let original = trampoline(IDX_UNLINK).as_c_fn::<UnlinkFn>().expect("unlink trampoline");
        return original(camera_at, target);
    }
    ASKS.fetch_add(1, Relaxed);
    let detach = HOOKS.get().expect("camera_guard hooks").detach;
    unlink_controller_with(Address::new(camera_at), Address::new(target), detach).value()
}

/// Entry wrapper for `camera.render` (`0x983160`).
/// While a helper window is open, safely retires finished controllers under `CAMERA_LOCK` (unlink before
/// destroy) BEFORE invoking X4's `Camera::Render`, so X4's own loop finds zero finished links to free.
extern "C" fn render_hook(camera_at: usize) {
    if guarded() {
        ASKS.fetch_add(1, Relaxed);
        let detach = HOOKS.get().expect("camera_guard hooks").detach;
        let _ = age_chain_with(Address::new(camera_at), detach);
    }
    let original = trampoline(IDX_RENDER).as_c_fn::<RenderFn>().expect("render trampoline");
    original(camera_at);
}

/// Restore any installed `camera_guard` entry jump that falls within `[rva, rva + bytes.len())`
/// into `bytes` so another module's periodic pin hash (e.g. `region_camera::sites::pins_check`)
/// sees X4's original prologue bytes rather than our jump. Checks exact `site.jump` bytes against
/// `PREPARED` so both mid-install/mid-restore windows are handled without masking foreign writes.
pub(crate) fn restore_in_copy(rva: u32, bytes: &mut [u8]) {
    if !PREPARED.load(Acquire) {
        return;
    }
    let Some(hooks) = HOOKS.get() else {
        return;
    };
    let len = bytes.len();
    for site in hooks.sites.iter() {
        if site.rva < rva {
            continue;
        }
        let off = (site.rva - rva) as usize;
        if off.saturating_add(site.len) <= len && bytes[off..off + site.len] == site.jump[..site.len] {
            bytes[off..off + site.len].copy_from_slice(&site.original[..site.len]);
        }
    }
}

/// True when any prepared `camera_guard` entry jump currently in X4's image overlaps `[source, source + bytes)`.
/// Used by `core::gate::originals_restore` so every `read_local` / `hash_ok` sees X4's original bytes.
pub fn overlaps(source: Address, bytes: usize) -> bool {
    if bytes == 0 || !PREPARED.load(Acquire) {
        return false;
    }
    let Some(hooks) = HOOKS.get() else {
        return false;
    };
    let s = source.value();
    let s_end = s.saturating_add(bytes);
    for site in hooks.sites.iter() {
        let p = site.at.value();
        let p_end = p.saturating_add(site.len);
        if p < s_end && p_end > s && holds_jump(site) {
            return true;
        }
    }
    false
}

/// Undo any live `camera_guard` entry jump inside `copy` (which holds bytes read from `source`).
/// Only replaces exact matches of our jump bytes so foreign patches remain visible.
pub fn unpatch_copy(source: Address, copy: &mut [u8]) {
    if copy.is_empty() || !PREPARED.load(Acquire) {
        return;
    }
    let Some(hooks) = HOOKS.get() else {
        return;
    };
    let s = source.value();
    let s_end = s.saturating_add(copy.len());
    for site in hooks.sites.iter() {
        let p = site.at.value();
        let p_end = p.saturating_add(site.len);
        if p >= s_end || p_end <= s {
            continue;
        }
        let lo = p.max(s);
        let hi = p_end.min(s_end);
        let copy_off = lo - s;
        let site_off = lo - p;
        let n = hi - lo;
        if copy[copy_off..copy_off + n] == site.jump[site_off..site_off + n] {
            copy[copy_off..copy_off + n].copy_from_slice(&site.original[site_off..site_off + n]);
        }
    }
}

/// Copy `size` bytes from `rva` in `base` into `out` with any installed `camera_guard` jump restored to X4's
/// original prologue bytes. Returns `Some(size)` when `rva` is one of our prepared sites and holds our jump
/// (or is currently marked installed), else `None`.
pub(crate) fn unmask_bytes(base: Address, rva: u32, size: u32, out: &mut [u8]) -> Option<usize> {
    if !PREPARED.load(Acquire) || base.value() != image::base() as usize {
        return None;
    }
    let hooks = HOOKS.get()?;
    let (idx, site) = hooks.sites.iter().enumerate().find(|(_, s)| s.rva == rva)?;
    let len = size as usize;
    if len < site.len || len > out.len() {
        return None;
    }
    let src = image::address(rva);
    if !mem::read_bytes(src.as_c(), &mut out[..len]) {
        return None;
    }
    if out[..site.len] == site.jump[..site.len] {
        out[..site.len].copy_from_slice(&site.original[..site.len]);
        return Some(len);
    }
    if INSTALLED.load(Acquire) & (1u32 << idx) != 0 {
        return Some(len);
    }
    None
}

/// Unmask our entry jumps for a `Function` pin check (e.g. `render_rng::pins_verify`).
pub(crate) fn pin_view(base: Address, pin: &'static Function) -> Option<bool> {
    let mut copy = [0u8; 0x400];
    let len = unmask_bytes(base, pin.rva, pin.size, &mut copy)?;
    Some(mem::hash_ok(&copy[..len], pin.sha()))
}

/// Restore all installed hooks at gate stop (frame thread).
pub(crate) fn restore() -> bool {
    OPEN.store(0, Release);
    let Some(hooks) = HOOKS.get() else {
        return true;
    };
    if INSTALLED.load(Acquire) == 0 {
        return true;
    }
    let Some(frozen) = patch::freeze() else {
        return false;
    };
    let ok = remove_all(hooks);
    frozen.thaw();
    ok
}

/// Telemetry fields `cg_*` appended when the guard was tried or used.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !TRIED.load(Relaxed) && SEEN.load(Relaxed) == 0 && AGED.load(Relaxed) == 0 {
        return;
    }
    row.u64("cg_hooked", u64::from(installed()));
    row.u64("cg_why", u64::from(REFUSED.load(Relaxed)));
    row.u64("cg_asks", ASKS.load(Relaxed));
    row.u64("cg_aged", AGED.load(Relaxed));
    row.u64("cg_cut", CUT.load(Relaxed));
    row.u64("cg_wait_ns", WAIT_NS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use core::sync::atomic::AtomicUsize;

    const FINISHED_OFF: usize = 0x88;

    static TEST_SERIAL: x4::sync::SrwLock = x4::sync::SrwLock::new();
    static DETACH_COUNT: AtomicUsize = AtomicUsize::new(0);
    static DETACH_SAW_UNLINKED: AtomicBool = AtomicBool::new(true);
    static DETACH_CAM_PTR: AtomicUsize = AtomicUsize::new(0);

    fn addr_of_slice(buf: &mut [u8]) -> Address {
        Address::new(buf.as_mut_ptr() as usize)
    }

    fn init_controller(buf: &mut [u8], vtable: usize, next: Address, finished: bool) -> Address {
        buf.fill(0);
        let a = addr_of_slice(buf);
        a.store_plain(vtable);
        a.offset(link_class::proposed::NEXT).store_plain(next);
        a.offset(FINISHED_OFF).store_plain(u8::from(finished));
        a
    }

    extern "C" fn fake_is_finished(link: Address) -> u8 {
        link.offset(FINISHED_OFF).load_plain::<u8>()
    }

    extern "C" fn fake_detach(link: Address, free: u8) -> Address {
        assert_eq!(free, 1);
        // Verify `link` was ALREADY unlinked from the camera chain BEFORE `detach` runs!
        let cam_addr = DETACH_CAM_PTR.load(Acquire);
        if cam_addr != 0 {
            let mut cur = Address::new(cam_addr).offset(camera::MOVEMENT_CONTROLLER).load_plain::<Address>();
            while !cur.is_null() {
                if cur == link {
                    DETACH_SAW_UNLINKED.store(false, Release);
                }
                cur = cur.offset(link_class::proposed::NEXT).load_plain::<Address>();
            }
        }
        // Simulate X4's deleting destructor / heap free zeroing the vtable pointer at [link + 0]!
        let next = link.offset(link_class::proposed::NEXT).load_plain::<Address>();
        link.store_plain(0usize);
        DETACH_COUNT.fetch_add(1, Relaxed);
        next
    }

    fn make_vtable() -> [usize; 60] {
        let mut vt = [0usize; 60];
        vt[link_class::slot::FINISHED.0 as usize] = fake_is_finished as *const () as usize;
        vt
    }

    #[test]
    fn locked_is_reentrant_for_holder() {
        assert_eq!(locked(|| locked(|| 42)), 42);
        assert_eq!(HELD_BY.load(Relaxed), 0);
    }

    /// Reproduces the Issue #43 undock chain layout: UIAnchor (live) -> UndockShake (finished) -> CockpitHead (live).
    /// Verifies `age_chain_with` unlinks the finished node BEFORE `detach` zeroes its vtable and preserves live nodes.
    #[test]
    fn age_chain_unlinks_finished_before_detach_zeroes_vtable() {
        TEST_SERIAL.with_exclusive(|| {
            let vt = make_vtable();
            let vt_ptr = vt.as_ptr() as usize;
            let mut head_buf = [0u8; 0xa0];
            let mut shake_buf = [0u8; 0xa0];
            let mut anchor_buf = [0u8; 0xa0];
            let mut cam_buf = [0u8; 0x40];

            let head_addr = init_controller(&mut head_buf, vt_ptr, Address::NULL, false);
            let shake_addr = init_controller(&mut shake_buf, vt_ptr, head_addr, true);
            let anchor_addr = init_controller(&mut anchor_buf, vt_ptr, shake_addr, false);
            let cam_addr = addr_of_slice(&mut cam_buf);
            cam_addr.offset(camera::MOVEMENT_CONTROLLER).store_plain(anchor_addr);

            DETACH_COUNT.store(0, Relaxed);
            DETACH_SAW_UNLINKED.store(true, Release);
            DETACH_CAM_PTR.store(cam_addr.value(), Release);

            let aged = age_chain_with(cam_addr, fake_detach);
            assert_eq!(aged, 1);
            assert_eq!(DETACH_COUNT.load(Relaxed), 1);
            assert!(
                DETACH_SAW_UNLINKED.load(Acquire),
                "node must be unlinked before detach destroys/frees it"
            );
            assert_eq!(shake_addr.load_plain::<usize>(), 0, "simulated free zeroes vtable");
            assert_eq!(cam_addr.offset(camera::MOVEMENT_CONTROLLER).load_plain::<Address>(), anchor_addr);
            assert_eq!(anchor_addr.offset(link_class::proposed::NEXT).load_plain::<Address>(), head_addr);
            assert_eq!(head_addr.offset(link_class::proposed::NEXT).load_plain::<Address>(), Address::NULL);

            // Second pass finds zero finished nodes.
            assert_eq!(age_chain_with(cam_addr, fake_detach), 0);
            DETACH_CAM_PTR.store(0, Release);
        });
    }

    /// A node with a NULL vtable on the chain stops cleanly without faulting.
    #[test]
    fn age_chain_handles_null_vtable_safely() {
        let mut corrupt_buf = [0u8; 0xa0];
        let mut cam_buf = [0u8; 0x40];
        let corrupt_addr = init_controller(&mut corrupt_buf, 0, Address::NULL, true);
        let cam_addr = addr_of_slice(&mut cam_buf);
        cam_addr.offset(camera::MOVEMENT_CONTROLLER).store_plain(corrupt_addr);
        assert_eq!(age_chain_with(cam_addr, fake_detach), 0);
    }

    /// `unlink_controller_with` handles head, middle, missing, and null targets, unlinking before `detach`.
    #[test]
    fn unlink_controller_unlinks_before_detach() {
        TEST_SERIAL.with_exclusive(|| {
            let vt = make_vtable();
            let vt_ptr = vt.as_ptr() as usize;
            let mut c2_buf = [0u8; 0xa0];
            let mut c1_buf = [0u8; 0xa0];
            let mut cam_buf = [0u8; 0x40];

            let c2_addr = init_controller(&mut c2_buf, vt_ptr, Address::NULL, false);
            let c1_addr = init_controller(&mut c1_buf, vt_ptr, c2_addr, false);
            let cam_addr = addr_of_slice(&mut cam_buf);
            cam_addr.offset(camera::MOVEMENT_CONTROLLER).store_plain(c1_addr);

            DETACH_COUNT.store(0, Relaxed);
            DETACH_SAW_UNLINKED.store(true, Release);
            DETACH_CAM_PTR.store(cam_addr.value(), Release);

            // Null target -> NULL, no detach.
            assert!(unlink_controller_with(cam_addr, Address::NULL, fake_detach).is_null());
            // Missing target -> returns target unchanged, no detach.
            let bogus = Address::new(0x12340);
            assert_eq!(unlink_controller_with(cam_addr, bogus, fake_detach), bogus);
            assert_eq!(DETACH_COUNT.load(Relaxed), 0);

            // Unlink head (c1) -> returns c2, chain now starts at c2.
            assert_eq!(unlink_controller_with(cam_addr, c1_addr, fake_detach), c2_addr);
            assert!(DETACH_SAW_UNLINKED.load(Acquire));
            assert_eq!(cam_addr.offset(camera::MOVEMENT_CONTROLLER).load_plain::<Address>(), c2_addr);
            assert_eq!(c1_addr.load_plain::<usize>(), 0);

            // Unlink remaining node (c2) -> returns NULL, chain is empty.
            assert!(unlink_controller_with(cam_addr, c2_addr, fake_detach).is_null());
            assert!(DETACH_SAW_UNLINKED.load(Acquire));
            assert_eq!(cam_addr.offset(camera::MOVEMENT_CONTROLLER).load_plain::<Address>(), Address::NULL);
            assert_eq!(c2_addr.load_plain::<usize>(), 0);
            DETACH_CAM_PTR.store(0, Release);
        });
    }

    /// The chain of a long fight (26 Dec, a players' game: about 170 links): the head stands behind the shakes and is found, and
    /// every finished shake goes in one call, however many there are.
    #[test]
    fn a_long_fights_chain_is_walked_to_its_end() {
        TEST_SERIAL.with_exclusive(|| {
            let vt = make_vtable();
            let vt_ptr = vt.as_ptr() as usize;
            for shakes in [63usize, 64, 65, 170, 1000] {
                let mut bufs = std::vec![[0u8; 0xa0]; shakes + 1];
                let mut cam_buf = [0u8; 0x40];
                let cam_addr = addr_of_slice(&mut cam_buf);
                let head = init_controller(&mut bufs[shakes], vt_ptr, Address::NULL, false);
                let mut first = head;
                for i in (0..shakes).rev() {
                    // Every tenth shake still runs.
                    first = init_controller(&mut bufs[i], vt_ptr, first, i % 10 != 0);
                }
                cam_addr.offset(camera::MOVEMENT_CONTROLLER).store_plain(first);
                DETACH_COUNT.store(0, Relaxed);
                DETACH_SAW_UNLINKED.store(true, Release);
                DETACH_CAM_PTR.store(cam_addr.value(), Release);

                assert!(unlink_controller_with(cam_addr, head, fake_detach).is_null(), "{shakes} shakes");
                assert_eq!(DETACH_COUNT.load(Relaxed), 1);
                let running = shakes.div_ceil(10);
                assert_eq!(
                    age_chain_with(cam_addr, fake_detach) as usize,
                    shakes - running,
                    "{shakes} shakes"
                );
                assert!(DETACH_SAW_UNLINKED.load(Acquire));
                let mut left = 0;
                let mut link = cam_addr.offset(camera::MOVEMENT_CONTROLLER).load_plain::<Address>();
                while !link.is_null() {
                    assert_eq!(link.offset(FINISHED_OFF).load_plain::<u8>(), 0);
                    left += 1;
                    link = link.offset(link_class::proposed::NEXT).load_plain::<Address>();
                }
                assert_eq!(left, running);
                DETACH_CAM_PTR.store(0, Release);
            }
        });
    }

    static STRESS_CAM: AtomicUsize = AtomicUsize::new(0);
    static STRESS_VT: AtomicUsize = AtomicUsize::new(0);
    static STRESS_STOP: AtomicBool = AtomicBool::new(false);
    static STRESS_BAD: AtomicUsize = AtomicUsize::new(0);
    static STRESS_WALKS: AtomicUsize = AtomicUsize::new(0);

    extern "system" fn stress_reader(_arg: Address) -> u32 {
        let cam_addr = Address::new(STRESS_CAM.load(Acquire));
        let expected_vt = STRESS_VT.load(Acquire);
        while !STRESS_STOP.load(Acquire) {
            locked(|| {
                let mut cur = cam_addr.offset(camera::MOVEMENT_CONTROLLER).load_plain::<Address>();
                while !cur.is_null() {
                    let v1 = cur.load_plain::<usize>();
                    core::hint::spin_loop();
                    let v2 = cur.load_plain::<usize>();
                    if v1 != expected_vt || v2 != expected_vt {
                        STRESS_BAD.fetch_add(1, Relaxed);
                    }
                    cur = cur.offset(link_class::proposed::NEXT).load_plain::<Address>();
                }
            });
            STRESS_WALKS.fetch_add(1, Relaxed);
        }
        0
    }

    extern "C" fn stress_detach(link: Address, _free: u8) -> Address {
        let next = link.offset(link_class::proposed::NEXT).load_plain::<Address>();
        link.store_plain(0usize);
        next
    }

    /// Concurrent reader (`has_animation_controller` pattern: read vtable twice per node under `locked`) vs
    /// concurrent writer (`age_chain_with`: unlink under `locked`, then zero vtable outside `locked`).
    /// Must observe zero NULL vtables across 2,000 concurrent retirement cycles.
    #[test]
    fn concurrent_walk_and_age_never_observes_zeroed_vtable() {
        let vt = make_vtable();
        let vt_ptr = vt.as_ptr() as usize;
        let mut cam_buf = [0u8; 0x40];
        let cam_addr = addr_of_slice(&mut cam_buf);
        STRESS_CAM.store(cam_addr.value(), Release);
        STRESS_VT.store(vt_ptr, Release);
        STRESS_STOP.store(false, Release);
        STRESS_BAD.store(0, Release);
        STRESS_WALKS.store(0, Release);

        let reader = x4::thread::start(0, stress_reader, Address::NULL, 0).expect("spawn reader thread");
        // A busy PC may give the reader no turn before the rounds are over: they start with its first walk.
        while STRESS_WALKS.load(Acquire) == 0 {
            x4::thread::yield_now();
        }
        let mut node_buf = [0u8; 0xa0];
        for _ in 0..2000 {
            let node_addr = init_controller(&mut node_buf, vt_ptr, Address::NULL, true);
            locked(|| {
                cam_addr.offset(camera::MOVEMENT_CONTROLLER).store_plain(node_addr);
            });
            let aged = age_chain_with(cam_addr, stress_detach);
            assert_eq!(aged, 1);
            assert_eq!(node_addr.load_plain::<usize>(), 0);
        }
        STRESS_STOP.store(true, Release);
        assert_eq!(reader.wait(x4::thread::WAIT_FOREVER), x4::thread::WAIT_SIGNALLED);
        reader.close();
        assert_eq!(STRESS_BAD.load(Acquire), 0, "reader saw zeroed vtable (Issue #43 race)");
        assert!(STRESS_WALKS.load(Acquire) > 0);
    }

    /// `restore_in_copy` and `unpatch_copy` unmask exact jump bytes even while `INSTALLED == 0`
    /// (mid-install window), leave untouched originals alone, and never mask foreign writes.
    #[test]
    fn restore_in_copy_and_unpatch_copy_match_exact_jump_bytes() {
        TEST_SERIAL.with_exclusive(|| {
            let saved_hooks = HOOKS.get();
            let saved_prepared = PREPARED.load(Acquire);
            let saved_installed = INSTALLED.load(Acquire);

            let orig: Head = [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x68, 0x18, 0x00];
            let jump: Head = [0xe9, 0x11, 0x22, 0x33, 0x44, 0xcc, 0xcc, 0x00];
            let mut fake_page_mem = [0u8; 4096];
            let fake_page = Page::from_c(fake_page_mem.as_mut_ptr()).expect("fake page");
            let site_at = Address::new(0x14097_a300);
            let empty_site = Site { rva: 0, at: Address::NULL, len: 0, original: [0; 8], jump: [0; 8] };
            let mut sites = [empty_site; SITES];
            sites[IDX_GET_OFFSET] = Site { rva: 0x97_a300, at: site_at, len: 7, original: orig, jump };
            HOOKS.set(Some(Hooks { page: fake_page, sites, detach: stress_detach }));
            INSTALLED.store(0, Release);
            PREPARED.store(true, Release);

            // 1. Mid-install (INSTALLED == 0, PREPARED == true): exact jump bytes are unmasked.
            let mut buf = [0x90u8; 32];
            buf[0..7].copy_from_slice(&jump[..7]);
            restore_in_copy(0x97_a300, &mut buf);
            assert_eq!(&buf[0..7], &orig[..7]);

            // 2. Foreign bytes at the same RVA are NOT masked.
            let foreign = [0xe9, 0xaa, 0xbb, 0xcc, 0xdd, 0x90, 0x90];
            buf[0..7].copy_from_slice(&foreign);
            restore_in_copy(0x97_a300, &mut buf);
            assert_eq!(&buf[0..7], &foreign);

            // 3. Partial overlap via `unpatch_copy` restores the overlapping slice of our jump.
            let mut partial = [0x90u8; 16];
            partial[4..11].copy_from_slice(&jump[..7]);
            unpatch_copy(Address::new(site_at.value() - 4), &mut partial);
            assert_eq!(&partial[4..11], &orig[..7]);

            // 4. Our jump in place is found by the raw bytes (the gate's read shows X4's there); X4's own are not.
            let mut code = [0x90u8; 32];
            code[8..16].copy_from_slice(&jump);
            sites[IDX_GET_OFFSET].at = addr_of_slice(&mut code).offset(8);
            let at = sites[IDX_GET_OFFSET].at;
            HOOKS.set(Some(Hooks { page: fake_page, sites, detach: stress_detach }));
            assert!(holds_jump(&sites[IDX_GET_OFFSET]));
            assert!(overlaps(at, 1) && overlaps(at.offset(6), 4));
            assert!(!overlaps(at.offset(7), 4));
            at.store_plain::<Head>(orig);
            assert!(!holds_jump(&sites[IDX_GET_OFFSET]) && !overlaps(at, 7));

            // 5. A stopped thread may stand at a head's first byte or behind the head, never in between.
            let site = sites[IDX_GET_OFFSET];
            let head = site.at.value() as u64;
            assert!(!inside_head(&site, head) && !inside_head(&site, head + 7));
            assert!((1..7).all(|n| inside_head(&site, head + n)));

            // Restore test globals.
            PREPARED.store(saved_prepared, Release);
            INSTALLED.store(saved_installed, Release);
            HOOKS.set(saved_hooks);
        });
    }
}
