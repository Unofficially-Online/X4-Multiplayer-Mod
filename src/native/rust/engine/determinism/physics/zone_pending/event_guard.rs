//! Layer 1 + Layer 2 EventSystem UAF guard for `0x99c5ad` (`MassTrafficEventListener` CMD=2 off-`MoveWorker`
//! `FlushCommandQueue` -> `~EventListener` skip-unregistration UAF).
//!
//! - Layer 1 hooks `UniverseFrameUpdate`'s `BodyPass` call (`0x9fe427` / `0x9fe547`) and calls
//!   `EventSystem_FlushCommandQueue` immediately on `MoveWorker` after `BodyPass` returns, draining every
//!   `CMD=2` (`DELETE MassTrafficEventListener`, enqueued at `0x83eb20`) before any other thread can pop it.
//! - Layer 2 hooks `EventSystem_FlushCommandQueue` (`0x99abe0` / `0x99ad00`, 5-byte `48 8b c4 55 53` entry)
//!   so off-`MoveWorker` callers return early while `g_MoveWorker != NULL`, leaving queued commands for
//!   `MoveWorker` to drain safely and logging a rate-limited `EVENT_QUEUE_OFFTHREAD` diagnostic line.
use core::ffi::{CStr, c_void};
use core::ptr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::event_source::function::POST_EVENT;
use x4::data::event_system::function::FLUSH_COMMAND_QUEUE;
use x4::data::move_worker::global::INSTANCE as MOVE_WORKER;
use x4::data::physics_scene::global::{NAVIGATION_LOCK as NAV_LOCK, THIRD as NAV_SCENE};
use x4::data::universe::proposed::site::FRAME_UPDATE_CALL_PENDING_PASS_9FE427 as FRAME_CALL;
use x4::data::zone::proposed::function::PENDING_PHYSICS_PASS as BODY_PASS;
use x4::data::zone::site::STATIC_TEARDOWN_CALL_PENDING_BODY_PASS as TEARDOWN_CALL;
use x4::guard;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, mem, os};

use crate::core::gate::c_api::join_pool_step_c;
use crate::diagnostics::crash_note::note_aside;
use crate::perf::picture::events_lock;

/// Zero-argument `extern "C"` X4 routine (`BodyPass` `0x83e960` and `FlushCommandQueue` `0x99abe0`).
type VoidFn = extern "C" fn();
/// Near executable page holding our wrapper jumps and Layer 2's stolen-bytes trampoline.
type Page = CodePage<4096>;
/// Saved/patched 5-byte instruction buffer (stored in an 8-byte slot).
type PatchBytes = [u8; 8];

/// Spacing between site slots on `Page`.
const STRIDE: u32 = 64;
/// Offset from Layer 2's wrapper jump to its stolen-bytes trampoline.
const BACK: u32 = 16;
/// Bit 0: Layer 1 (`0x9fe427` `BodyPass` call site) installed.
const BIT_BODY_CALL: u32 = 1 << 0;
/// Bit 1: Layer 2 (`0x99abe0` `FlushCommandQueue` entry) installed.
const BIT_FLUSH_ENTRY: u32 = 1 << 1;
/// Bit 2: Layer 3 (`0x842030` / `0x842150` `Zone::StaticTeardown` `BodyPass` call site) installed.
const BIT_TEARDOWN_CALL: u32 = 1 << 2;
/// Total length of all 5-byte hooks (`call rel32` and `jmp rel32`).
const PATCH_LEN: usize = 5;
/// Maximum return frames recorded in an `EVENT_QUEUE_OFFTHREAD` diagnostic line.
const LOG_FRAMES: usize = 6;
/// Stack buffer capacity for formatting one `EVENT_QUEUE_OFFTHREAD` diagnostic line.
const LOG_BYTES: usize = 256;

/// Dual-pinned 16-byte SHA-256 of `0x9fe427` (`UniverseFrameUpdate: call BodyPass`) on X4 9.00 (`611726`).
const DIGEST_BODY_CALL_900: &CStr = c"9fc33db8584c2bf4e2083eba66d4d0f25dbf2b0032bef01a9f8a527210487463";
/// Dual-pinned 16-byte SHA-256 of `0x9fe547` (`UniverseFrameUpdate: call BodyPass`) on X4 hotfix `634655`.
const DIGEST_BODY_CALL_634: &CStr = c"ffa3ac4b2ef41c52bd2fe54b649835a9b127f82368e81db7299e8bb9b200ad9c";
/// Dual-pinned 16-byte SHA-256 of `EventSystem_FlushCommandQueue` (`0x99abe0` / `0x99ad00`, identical on both).
const DIGEST_FLUSH_ENTRY: &CStr = c"fde6f3cb4e048dc491cd59585d5e025498f3857f9ed37c430758455d85f80879";

/// Prepared metadata for one 5-byte patch site.
#[derive(Clone, Copy)]
struct Site {
    /// 9.00 RVA passed to `patch::swap_block` (translated via `build_table.h` on `634655`).
    rva: u32,
    /// Mapped live address in the running X4 image.
    at: Address,
    /// Original 5 bytes at `at` (zero-padded to 8).
    original: PatchBytes,
    /// Replacement 5 bytes (`call rel32` for Layer 1/3, `jmp rel32` for Layer 2).
    patched: PatchBytes,
}

/// Prepared immutable near page, optional site descriptors, and direct X4 helper pointers.
#[derive(Clone, Copy)]
struct Hooks {
    /// Executable near page holding wrapper jumps and Layer 2's trampoline.
    page: Page,
    /// Layer 1 site (`0x9fe427`), present when its dual-build pin matched.
    body_call: Option<Site>,
    /// Layer 2 site (`0x99abe0`), present when its entry pin matched (e.g. not already taken by `own_ui`).
    flush_entry: Option<Site>,
    /// Layer 3 site (`0x842030` / `0x842150`), prevents `Zone::StaticTeardown` from orphaning nav `BodyRecord`s.
    teardown_call: Option<Site>,
    /// Direct `BodyPass` (`0x83e960` / `0x83ea80`) entry point.
    body_pass: VoidFn,
    /// Direct `EventSystem_FlushCommandQueue` (`0x99abe0` / `0x99ad00`) entry point.
    flush_queue: VoidFn,
}

/// Prepared once; the near page remains immutable while any thread may execute through it.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// Bitmask of currently installed guard layers (`BIT_BODY_CALL | BIT_FLUSH_ENTRY`).
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// True while `MoveWorker` is executing inside our Layer 1 `BodyPass` wrapper (`zpend_enter` sees this).
static IN_FRAME_BODY_PASS: AtomicBool = AtomicBool::new(false);
/// Total post-`BodyPass` `FlushCommandQueue` drains performed on `MoveWorker`.
static FLUSHES: AtomicU64 = AtomicU64::new(0);
/// Total off-`MoveWorker` `FlushCommandQueue` calls blocked while `g_MoveWorker != NULL`.
static OFFTHREAD: AtomicU64 = AtomicU64::new(0);

/// RAII guard keeping `IN_FRAME_BODY_PASS` strictly paired with `BodyPass` execution.
struct BodyPassScope;

impl BodyPassScope {
    /// Enter the frame `BodyPass` scope on `MoveWorker`.
    fn enter() -> Self {
        IN_FRAME_BODY_PASS.store(true, Release);
        Self
    }
}

impl Drop for BodyPassScope {
    /// Leave the frame `BodyPass` scope on return or unwind.
    fn drop(&mut self) {
        IN_FRAME_BODY_PASS.store(false, Release);
    }
}

/// Whether `[rva, rva + PATCH_LEN)` lies inside one aligned 16-byte atomic CAS block.
fn fits_one_block(rva: u32) -> bool {
    (rva.wrapping_add(PATCH_LEN as u32).wrapping_sub(1) & !15) == (rva & !15)
}

/// Pure thread-gate predicate for `EventSystem_FlushCommandQueue`: allow on `MoveWorker` or when inactive/booting.
fn flush_allowed(frame_tid: u32, current_tid: u32, move_worker_live: bool) -> bool {
    frame_tid == 0 || current_tid == frame_tid || !move_worker_live
}

/// Rate-limit predicate for `EVENT_QUEUE_OFFTHREAD` logs: first 4 hits only (never spam disk during play).
fn should_log_offthread(count: u64) -> bool {
    count <= 4
}

/// Whether X4's global `g_MoveWorker` pointer (`0x38f4ee8` / `0x38f4ee0`) is non-null.
fn move_worker_live() -> bool {
    image::read_global::<usize>(&MOVE_WORKER).unwrap_or(0) != 0
}

/// Return Layer 2's stolen-bytes trampoline for `EventSystem_FlushCommandQueue`, if prepared.
#[inline]
fn flush_trampoline() -> Option<VoidFn> {
    let hooks = HOOKS.get()?;
    let _ = hooks.flush_entry?;
    hooks.page.address_at(STRIDE + BACK)?.as_c_fn()
}

/// Every call of X4's flush comes through our entry (Layer 2 is in).
pub(crate) fn flush_is_ours() -> bool {
    INSTALLED.load(Acquire) & BIT_FLUSH_ENTRY != 0 && flush_trampoline().is_some()
}

/// The flush changes X4's listener tables: under the event lock while a picture or UI helper job is in flight.
#[inline]
fn locked(flush: VoidFn) {
    events_lock::guarded(|| flush());
}

/// Execute `EventSystem_FlushCommandQueue` directly on `MoveWorker` (via Layer 2 trampoline if installed).
#[inline]
fn flush_direct(hooks: Hooks) {
    if INSTALLED.load(Acquire) & BIT_FLUSH_ENTRY != 0
        && let Some(trampoline) = flush_trampoline()
    {
        locked(trampoline);
    } else {
        locked(hooks.flush_queue);
    }
}

/// Format and append a rate-limited `EVENT_QUEUE_OFFTHREAD` diagnostic line to `x4lan-crash.txt` and the log.
fn log_offthread(count: u64) {
    let mut frames = [ptr::null_mut::<c_void>(); LOG_FRAMES];
    let nframes = os::capture_rtl(1, &mut frames);
    let base = image::base() as usize;
    let mut buf = [0u8; LOG_BYTES];
    let mut row = Row::begin(&mut buf);
    row.append_text("[X4LAN] NATIVE_GATE EVENT_QUEUE_OFFTHREAD tick=")
        .append_u64(gate::tick())
        .append_text(" tid=")
        .append_uint(os::thread_id())
        .append_text(" count=")
        .append_u64(count)
        .append_text(" frames=");
    if nframes == 0 {
        row.append_text("-");
    } else {
        for (idx, &ptr) in frames[..nframes].iter().enumerate() {
            if idx != 0 {
                row.append_text(",");
            }
            let addr = ptr as usize;
            if image::contains(ptr.cast::<u8>()) && addr >= base {
                row.append_hex((addr - base) as u32);
            } else {
                row.append_hex_u64(addr as u64);
            }
        }
    }
    row.append_text("\r\n");
    let len = row.len();
    if len > 0 && len < LOG_BYTES {
        note_aside::write(&buf[..len]);
    }
}

/// Layer 1 wrapper for `UniverseFrameUpdate`'s `BodyPass` call (`0x9fe427` / `0x9fe547`).
extern "C" fn body_pass_hook() {
    let Some(hooks) = HOOKS.get() else {
        return;
    };
    {
        let _scope = BodyPassScope::enter();
        (hooks.body_pass)();
    }
    flush_direct(hooks);
    FLUSHES.fetch_add(1, Relaxed);
    join_pool_step_c(); // hot join, step T-1: the asteroids X4 keeps are destroyed, with the queue empty
}

/// Layer 2 detour for `EventSystem_FlushCommandQueue` (`0x99abe0` / `0x99ad00`).
extern "C" fn flush_command_queue_hook() {
    let Some(trampoline) = flush_trampoline() else {
        return;
    };
    if crate::perf::pipe_events::flush(trampoline) {
        return;
    }
    if flush_allowed(gate::move_thread(), os::thread_id(), move_worker_live()) {
        locked(trampoline);
        return;
    }
    let n = OFFTHREAD.fetch_add(1, Relaxed).wrapping_add(1);
    if should_log_offthread(n) {
        log_offthread(n);
    }
}

/// Layer 3 wrapper for `Zone::StaticTeardown`'s `BodyPass` call (`0x842030` / `0x842150`):
/// temporarily clears `g_PhysicsSceneNavigation` (`THIRD`) under `NAVIGATION_LOCK` while `BodyPass` drains
/// `g_PendingNavBodySet`, preventing `CreateNavBody` (`0x8410f0`) from re-inserting an orphaned `BodyRecord`
/// into `g_NavBodyMap` after Step 3 already cleared it (fixes `0xbeb5a` NULL+0x610 crash on resync reload).
extern "C" fn teardown_body_pass_hook() {
    let Some(hooks) = HOOKS.get() else {
        return;
    };
    if !image::mapped(NAV_SCENE.rva) || !image::mapped(NAV_LOCK.rva) {
        (hooks.body_pass)();
        return;
    }
    let scene_slot = image::address(NAV_SCENE.rva);
    let lock = X4Lock::at(image::address(NAV_LOCK.rva));
    let mut saved = 0usize;
    lock.plain(|| {
        saved = scene_slot.load_plain::<usize>();
        scene_slot.store_plain::<usize>(0);
    });
    guard::finally(
        || (hooks.body_pass)(),
        || {
            lock.plain(|| {
                if scene_slot.load_plain::<usize>() == 0 {
                    scene_slot.store_plain::<usize>(saved);
                }
            });
        },
    );
}

/// Build the 5-byte replacement instruction (`call rel32` for Layer 1/3, `jmp rel32` for Layer 2).
fn build_patch(
    at: Address,
    page: Page,
    slot: u32,
    is_call: bool,
    original: &PatchBytes,
) -> Option<PatchBytes> {
    let rel = patch::rel32(at, page.address_at(slot * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut bytes = *original;
    let insn = if is_call { patch::call_bytes(rel) } else { patch::jump_bytes(rel) };
    bytes[..PATCH_LEN].copy_from_slice(&insn);
    Some(bytes)
}

/// Verify pins for Layer 1 (`0x9fe427`), Layer 2 (`0x99abe0`), and Layer 3 (`0x842030`), allocate page, emit stubs.
fn prepare() -> Option<Hooks> {
    if !image::mapped(POST_EVENT.rva)
        || !image::mapped(BODY_PASS.rva)
        || !image::mapped(FLUSH_COMMAND_QUEUE.rva)
        || !image::mapped(MOVE_WORKER.rva)
    {
        return None;
    }
    let body_at = image::mapped(FRAME_CALL.rva).then(|| image::address(FRAME_CALL.rva));
    let flush_at = image::address(FLUSH_COMMAND_QUEUE.rva);
    let teardown_at = image::mapped(TEARDOWN_CALL.rva).then(|| image::address(TEARDOWN_CALL.rva));

    let mut body_orig = None;
    if let Some(at) = body_at
        && fits_one_block(FRAME_CALL.rva)
        && fits_one_block(image::rva(FRAME_CALL.rva) as u32)
        && let Some(bytes) = at.read::<[u8; 16]>()
        && bytes[0] == 0xe8
        && (mem::hash_ok(&bytes, DIGEST_BODY_CALL_900) || mem::hash_ok(&bytes, DIGEST_BODY_CALL_634))
    {
        let mut orig = [0u8; 8];
        orig[..PATCH_LEN].copy_from_slice(&bytes[..PATCH_LEN]);
        body_orig = Some((at, orig));
    }

    let mut flush_orig = None;
    if FLUSH_COMMAND_QUEUE.rva & 15 == 0
        && image::rva(FLUSH_COMMAND_QUEUE.rva) & 15 == 0
        && let Some(bytes) = flush_at.read::<[u8; 16]>()
        && mem::hash_ok(&bytes, DIGEST_FLUSH_ENTRY)
    {
        let mut orig = [0u8; 8];
        orig[..PATCH_LEN].copy_from_slice(&bytes[..PATCH_LEN]);
        flush_orig = Some((flush_at, orig));
    }

    let mut teardown_orig = None;
    if let Some(at) = teardown_at
        && image::mapped(NAV_SCENE.rva)
        && image::mapped(NAV_LOCK.rva)
        && fits_one_block(TEARDOWN_CALL.rva)
        && fits_one_block(image::rva(TEARDOWN_CALL.rva) as u32)
        && let Some(bytes) = at.read::<[u8; 8]>()
        && bytes[0] == 0xe8
        && image::rel(
            TEARDOWN_CALL.rva + PATCH_LEN as u32,
            i32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]),
        ) == BODY_PASS.rva
    {
        let mut orig = [0u8; 8];
        orig[..PATCH_LEN].copy_from_slice(&bytes[..PATCH_LEN]);
        teardown_orig = Some((at, orig));
    }

    if body_orig.is_none() && flush_orig.is_none() && teardown_orig.is_none() {
        return None;
    }

    let page = Page::near(&POST_EVENT, |page| {
        let ok0 = body_orig.is_none_or(|(at, orig)| build_patch(at, page, 0, true, &orig).is_some());
        let ok1 = flush_orig.is_none_or(|(at, orig)| build_patch(at, page, 1, false, &orig).is_some());
        let ok2 = teardown_orig.is_none_or(|(at, orig)| build_patch(at, page, 2, true, &orig).is_some());
        ok0 && ok1 && ok2
    })?;

    let body_call = body_orig.and_then(|(at, original)| {
        Some(Site { rva: FRAME_CALL.rva, at, original, patched: build_patch(at, page, 0, true, &original)? })
    });
    let flush_entry = flush_orig.and_then(|(at, original)| {
        Some(Site {
            rva: FLUSH_COMMAND_QUEUE.rva,
            at,
            original,
            patched: build_patch(at, page, 1, false, &original)?,
        })
    });
    let teardown_call = teardown_orig.and_then(|(at, original)| {
        Some(Site {
            rva: TEARDOWN_CALL.rva,
            at,
            original,
            patched: build_patch(at, page, 2, true, &original)?,
        })
    });

    let body_code = Code::from_c(body_pass_hook as VoidFn as *const c_void)?;
    let flush_code = Code::from_c(flush_command_queue_hook as VoidFn as *const c_void)?;
    let teardown_code = Code::from_c(teardown_body_pass_hook as VoidFn as *const c_void)?;
    let written = page.write(|w| {
        let ok0 = body_call.is_none() || w.jump(0, body_code);
        let ok1 = flush_entry.is_none_or(|site| {
            w.jump(STRIDE, flush_code)
                && w.trampoline(STRIDE + BACK, &site.original[..PATCH_LEN], site.at.offset(PATCH_LEN))
        });
        let ok2 = teardown_call.is_none() || w.jump(2 * STRIDE, teardown_code);
        ok0 && ok1 && ok2
    });
    if !written {
        return None;
    }

    Some(Hooks {
        page,
        body_call,
        flush_entry,
        teardown_call,
        body_pass: BODY_PASS.as_c_fn(),
        flush_queue: FLUSH_COMMAND_QUEUE.as_c_fn(),
    })
}

/// Atomically swap one site between its original and patched 5 bytes.
fn exchange(site: Site, bit: u32, install: bool) -> bool {
    let mask = INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.patched) } else { (site.patched, site.original) };
    if !patch::swap_block(
        Address::new(image::base() as usize),
        site.rva,
        &old[..PATCH_LEN],
        &new[..PATCH_LEN],
    ) {
        return false;
    }
    INSTALLED.store(mask ^ bit, Release);
    true
}

/// Install Layer 1 (`BodyPass` post-flush), Layer 2 (`FlushCommandQueue` guard), and Layer 3 (teardown guard).
pub(super) fn install() -> bool {
    let hooks = match HOOKS.get() {
        Some(hooks) => hooks,
        None => {
            let Some(hooks) = prepare() else {
                return false;
            };
            HOOKS.set(Some(hooks));
            hooks
        }
    };
    let want = (if hooks.body_call.is_some() { BIT_BODY_CALL } else { 0 })
        | (if hooks.flush_entry.is_some() { BIT_FLUSH_ENTRY } else { 0 })
        | (if hooks.teardown_call.is_some() { BIT_TEARDOWN_CALL } else { 0 });
    if want == 0 {
        return false;
    }
    if INSTALLED.load(Acquire) & want == want {
        return true;
    }
    let Some(frozen) = patch::freeze() else {
        return false;
    };
    if let Some(site) = hooks.flush_entry {
        let _ = exchange(site, BIT_FLUSH_ENTRY, true);
    }
    if let Some(site) = hooks.body_call {
        let _ = exchange(site, BIT_BODY_CALL, true);
    }
    if let Some(site) = hooks.teardown_call {
        let _ = exchange(site, BIT_TEARDOWN_CALL, true);
    }
    frozen.thaw();
    INSTALLED.load(Acquire) & want == want
}

/// Restore Layer 1 / Layer 2 sites cleanly under `patch::freeze()`.
/// Layer 3 (`BIT_TEARDOWN_CALL`) is intentionally kept armed across `STOP` because `Zone::StaticTeardown`
/// runs afterwards during `AGAIN menu_now quit_module=true`; `imr_unhook()` restores it at the start menu.
pub(super) fn restore() {
    let mask = INSTALLED.load(Acquire) & (BIT_BODY_CALL | BIT_FLUSH_ENTRY);
    if mask == 0 {
        return;
    }
    let Some(hooks) = HOOKS.get() else {
        return;
    };
    let Some(frozen) = patch::freeze() else {
        return;
    };
    if mask & BIT_BODY_CALL != 0
        && let Some(site) = hooks.body_call
    {
        let _ = exchange(site, BIT_BODY_CALL, false);
    }
    if mask & BIT_FLUSH_ENTRY != 0
        && let Some(site) = hooks.flush_entry
    {
        let _ = exchange(site, BIT_FLUSH_ENTRY, false);
    }
    frozen.thaw();
}

/// True while `MoveWorker` is executing inside our Layer 1 `BodyPass` call wrapper.
#[inline]
pub(super) fn in_frame_body_pass() -> bool {
    IN_FRAME_BODY_PASS.load(Acquire)
}

/// Current bitmask of installed guard layers (bit 0 = post-`BodyPass` flush, bit 1 = `FlushCommandQueue` guard).
#[inline]
pub(super) fn installed_mask() -> u32 {
    INSTALLED.load(Acquire)
}

/// Total post-`BodyPass` flushes executed on `MoveWorker`.
#[inline]
pub(super) fn flush_count() -> u64 {
    FLUSHES.load(Relaxed)
}

/// Total off-`MoveWorker` `FlushCommandQueue` calls blocked while `g_MoveWorker != NULL`.
#[inline]
pub(super) fn offthread_count() -> u64 {
    OFFTHREAD.load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verify Layer 2's thread predicate allows `MoveWorker`, boot (`frame_tid == 0`), and teardown (`!live`),
    /// while blocking every off-`MoveWorker` caller once `g_MoveWorker` is live.
    #[test]
    fn flush_allowed_blocks_only_offthread_when_move_worker_live() {
        assert!(flush_allowed(100, 100, true));
        assert!(!flush_allowed(100, 200, true));
        assert!(flush_allowed(100, 200, false));
        assert!(flush_allowed(0, 200, true));
    }

    /// Verify `EVENT_QUEUE_OFFTHREAD` log rate-limiting captures only the first 4 hits (zero ongoing disk spam).
    #[test]
    fn offthread_log_rate_limit() {
        for n in 1..=4 {
            assert!(should_log_offthread(n), "expected log at hit {n}");
        }
        assert!(!should_log_offthread(5));
        assert!(!should_log_offthread(64));
        assert!(!should_log_offthread(128));
    }

    /// Verify both dual-pinned RVAs fit strictly inside a single aligned 16-byte CAS block on `611726` & `634655`.
    #[test]
    fn pinned_sites_fit_single_cas_block_and_digests_valid() {
        assert!(fits_one_block(0x9fe427));
        assert!(fits_one_block(0x9fe547));
        assert!(fits_one_block(0x99abe0));
        assert!(fits_one_block(0x99ad00));
        assert_eq!(0x99abe0 & 15, 0);
        assert_eq!(0x99ad00 & 15, 0);
        assert_eq!(DIGEST_BODY_CALL_900.to_bytes().len(), 64);
        assert_eq!(DIGEST_BODY_CALL_634.to_bytes().len(), 64);
        assert_eq!(DIGEST_FLUSH_ENTRY.to_bytes().len(), 64);
    }

    /// Verify `BodyPassScope` RAII guard sets and clears `in_frame_body_pass()`.
    #[test]
    fn body_pass_scope_sets_and_clears_flag() {
        assert!(!in_frame_body_pass());
        {
            let _g = BodyPassScope::enter();
            assert!(in_frame_body_pass());
        }
        assert!(!in_frame_body_pass());
    }
}
