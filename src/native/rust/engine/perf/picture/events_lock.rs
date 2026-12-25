//! Shared event lock for X4MP_PICTURE=4, X4MP_PICTURE_WINDOW=4..=6, X4MP_UI_THREAD=4..=6, and X4MP_OWN_UI=2.
//! X4 delivers every event through one process-wide listener scratch stack and its depth word, with no lock:
//! two threads that post or deliver at once corrupt it. While either a picture job or a UI helper job is in
//! flight, every post, delivery, and hooked listener-table call takes one recursive lock on every thread.
//! Outside a job the hooks only test one atomic bitmask. Pose-map protection for X4MP_PICTURE_WINDOW=4..=6
//! routes through perf/pose_guard (the single owner of PlayerController::GetTransform).
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::event_source::function::{DELIVER_EVENT, POST_EVENT};
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::sync::Lock;
use x4::{Address, Cell, Row, image, mem, os, pin_ok};

use crate::perf::own_ui::listeners;
use crate::perf::{camera_guard, pipe_events, pose_guard};

/// X4's PostEvent arguments; its return register is preserved.
type Post = extern "C" fn(*mut u8, *mut u8, f64, u8) -> usize;
/// X4's DeliverEvent arguments.
type Deliver = extern "C" fn(Opaque, Opaque, f64);
/// A jump to our wrapper and a leaf trampoline per site.
type Page = CodePage<4096>;
/// Five bytes, one stack home store, without a relative operand or a change to the stack pointer.
type Head = [u8; 5];
/// PostEvent keeps the preceding null-event test and its branch where they are.
const POST_OFFSET: u32 = 9;
/// Site and counter index of the post.
const POST: usize = 0;
/// Delivery also runs inside PostEvent, hence the recursive lock.
const DELIVERY: usize = 1;
/// Active mask bit for a picture job (parked picture or presentation window).
const BIT_PICTURE: u32 = 1 << 0;
/// Active mask bit for a UI helper job (ui_thread).
const BIT_UI: u32 = 1 << 1;
/// Spacing between the two pairs of jumps on the page.
const STRIDE: u32 = 64;
/// Distance from the wrapper jump to the trampoline.
const BACK: u32 = 16;

/// Prepared once. No page is rewritten or freed after a callback can reach it.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// One bit per completed exchange, including a partial rollback.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Non-zero while any picture or UI helper job is in flight (BIT_PICTURE | BIT_UI).
static ACTIVE: AtomicU32 = AtomicU32::new(0);
/// Initialized during preparation, before either exchange.
static LOCK: Lock = Lock::new();
/// Guarded posts and deliveries.
static CALLS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Guarded calls made off the frame thread (on a helper).
static HELPER: AtomicU64 = AtomicU64::new(0);
/// Nanoseconds spent entering the lock, over all guarded calls.
static ENTER_NS: AtomicU64 = AtomicU64::new(0);
/// Refused installations (the launch then stays serial).
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// Live and saved bytes of one site.
#[derive(Clone, Copy)]
struct Site {
    /// Offset in the reference build plus the instruction offset.
    rva: u32,
    /// Mapped address of the instruction.
    at: Address,
    /// The original instruction.
    original: Head,
    /// Our jump to the page.
    jump: Head,
    /// Back into X4 after the copied instruction.
    resume: Address,
    /// The Rust wrapper.
    wrapper: Code,
}

/// Both sites share one immutable page.
#[derive(Clone, Copy)]
struct Hooks {
    /// Allocated near PostEvent.
    page: Page,
    /// In installation order.
    sites: [Site; 2],
}

/// Validate the live entry independently of the body pins.
fn head(at: Address, digest: &core::ffi::CStr, offset: usize) -> Option<Head> {
    let bytes = at.read::<[u8; 16]>()?;
    if at.value() & 15 != 0 || !mem::hash_ok(&bytes, digest) {
        return None;
    }
    bytes.get(offset..offset + 5)?.try_into().ok()
}

/// The wrapper jump, if its displacement fits.
fn jump(at: Address, page: Page, offset: u32) -> Option<Head> {
    let rel = patch::rel32(at, page.address_at(offset)?);
    i32::try_from(rel).ok()?;
    Some(patch::jump_bytes(rel))
}

/// The two verified heads (PostEvent after its null-event test, DeliverEvent's entry) and their page.
fn prepare() -> Option<Hooks> {
    if !image::mapped(POST_EVENT.rva) || !image::mapped(DELIVER_EVENT.rva) {
        return None;
    }
    let post = POST_EVENT.entry();
    let deliver = DELIVER_EVENT.entry();
    let body = c"b605dc6a10b27c1d26b2ecd6f30d8e7c93641c56162a89c9c995eee83d3447f5";
    if !pin_ok(&POST_EVENT) || !mem::hash_ok_at(deliver.as_c(), 0x1d3, body) {
        return None;
    }
    let p = c"3f223922dae560834e6d8f9f3e0ba2dffd947442e7cfcda5ca7c438aa0136e31";
    let d = c"b16240ea2149509856062f75a36f98562715d3fd0dfe39db8d6f57d86dbd6896";
    let first = head(post, p, POST_OFFSET as usize)?;
    let second = head(deliver, d, 0)?;
    let at = post.offset(POST_OFFSET as usize);
    let page =
        Page::near(&POST_EVENT, |page| jump(at, page, 0).is_some() && jump(deliver, page, STRIDE).is_some())?;
    let sites = [
        Site {
            rva: POST_EVENT.rva + POST_OFFSET,
            at,
            original: first,
            jump: jump(at, page, 0)?,
            resume: at.offset(first.len()),
            wrapper: Code::of::<Post>(post_hook),
        },
        Site {
            rva: DELIVER_EVENT.rva,
            at: deliver,
            original: second,
            jump: jump(deliver, page, STRIDE)?,
            resume: deliver.offset(second.len()),
            wrapper: Code::of::<Deliver>(delivery_hook),
        },
    ];
    if !page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let offset = i as u32 * STRIDE;
            w.jump(offset, site.wrapper) && w.trampoline(offset + BACK, &site.original, site.resume)
        })
    }) {
        return None;
    }
    LOCK.init();
    Some(Hooks { page, sites })
}

/// A published page still leads to us and back to the original continuation.
fn intact(hooks: Hooks, mask: u32) -> bool {
    hooks.sites.iter().enumerate().all(|(i, site)| {
        let offset = i as u32 * STRIDE;
        let expected = if mask & (1 << i) != 0 { site.jump } else { site.original };
        let Some(back) = Code::from_c(site.resume.as_c().cast()) else { return false };
        site.at.read::<Head>() == Some(expected)
            && hooks.page.holds_jump(offset, site.wrapper)
            && hooks.page.holds(offset + BACK, &site.original)
            && hooks.page.holds_jump(offset + BACK + site.original.len() as u32, back)
    })
}

/// Exchange only an owned instruction.
fn exchange(hooks: Hooks, index: usize, install: bool) -> bool {
    let site = hooks.sites[index];
    let bit = 1 << index;
    let mask = INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.jump) } else { (site.jump, site.original) };
    if !patch::swap_block(Address::new(image::base() as usize), site.rva, &old, &new) {
        return false;
    }
    INSTALLED.store(mask ^ bit, Release);
    true
}

/// Both sites back, the delivery first.
fn remove(hooks: Hooks) -> bool {
    let delivery = exchange(hooks, DELIVERY, false);
    exchange(hooks, POST, false) && delivery
}

/// Post, delivery and the listener tables ours and intact. Called on the frame thread before a guarded launch.
pub(crate) fn ready() -> bool {
    if pipe_events::requested() {
        // One owner per entry: its hooks take the one event lock for our jobs too (set_bit).
        return pipe_events::ensure();
    }
    events_ready() && listeners::ready()
}

/// Both event sites.
fn events_ready() -> bool {
    let mask = INSTALLED.load(Acquire);
    if mask == 3 {
        return HOOKS.get().is_some_and(|hooks| intact(hooks, mask));
    }
    if mask != 0 {
        return false;
    }
    let hooks = match HOOKS.get() {
        Some(hooks) => hooks,
        None => {
            let Some(hooks) = prepare() else {
                REFUSED.fetch_add(1, Relaxed);
                return false;
            };
            HOOKS.set(Some(hooks));
            hooks
        }
    };
    if !intact(hooks, 0) {
        REFUSED.fetch_add(1, Relaxed);
        return false;
    }
    let Some(frozen) = patch::freeze() else {
        REFUSED.fetch_add(1, Relaxed);
        return false;
    };
    let ok = exchange(hooks, POST, true) && exchange(hooks, DELIVERY, true) && intact(hooks, 3);
    if !ok {
        remove(hooks);
        REFUSED.fetch_add(1, Relaxed);
    }
    frozen.thaw();
    ok
}

/// Picture launch readiness: event sites ready, camera_guard installed (GitHub #43), plus pose_guard installed
/// when window modes 4..=6 want it.
pub(crate) fn ready_picture() -> bool {
    if !ready() {
        return false;
    }
    if !camera_guard::ensure() {
        REFUSED.fetch_add(1, Relaxed);
        return false;
    }
    if crate::perf::background::window::pose_guard() && !pose_guard::ensure() {
        REFUSED.fetch_add(1, Relaxed);
        return false;
    }
    true
}

/// Set or clear an active bit in the shared mask and return the resulting mask.
fn set_bit(bit: u32, on: bool) -> u32 {
    let next = if on {
        ACTIVE.fetch_or(bit, AcqRel) | bit
    } else {
        ACTIVE.fetch_and(!bit, AcqRel) & !bit
    };
    if pipe_events::owns() {
        pipe_events::others(next != 0);
    }
    next
}

/// True when any active helper bit requires `pose_guard` serialization for `PlayerController::GetTransform`.
fn wants_pose_guard(active_mask: u32, window_guarded: bool) -> bool {
    (active_mask & BIT_UI) != 0 || ((active_mask & BIT_PICTURE) != 0 && window_guarded)
}

/// Synchronize `pose_guard::User::PictureWindow` and `camera_guard::User::PictureWindow` with the combined
/// picture + UI helper active mask.
fn sync_pose_guard(active_mask: u32) {
    camera_guard::open(camera_guard::User::PictureWindow, active_mask != 0);
    pose_guard::open(
        pose_guard::User::PictureWindow,
        wants_pose_guard(active_mask, crate::perf::background::window::pose_guard()),
    );
}

/// Contention on for the life of one picture job (also opens pose_guard in window modes 4..=6).
pub(crate) fn arm_picture(on: bool) {
    let next = set_bit(BIT_PICTURE, on);
    sync_pose_guard(next);
}

/// Contention on for the life of one UI helper job (also keeps pose_guard open for `own_ui` helper misses).
pub(crate) fn arm_ui(on: bool) {
    let next = set_bit(BIT_UI, on);
    sync_pose_guard(next);
}

/// Clear a bit and restore both event hooks once no user remains active.
fn restore_bit(bit: u32) -> bool {
    let remaining = set_bit(bit, false);
    sync_pose_guard(remaining);
    if remaining != 0 {
        return true;
    }
    let tables = listeners::remove();
    if INSTALLED.load(Acquire) == 0 {
        return tables;
    }
    let Some(hooks) = HOOKS.get() else { return false };
    let Some(frozen) = patch::freeze() else { return false };
    let ok = remove(hooks) && tables;
    frozen.thaw();
    ok
}

/// Restore at the picture stage's end.
pub(super) fn restore() -> bool {
    restore_bit(BIT_PICTURE)
}

/// Restore at the UI helper's end.
pub(crate) fn restore_ui() -> bool {
    restore_bit(BIT_UI)
}

/// The trampoline that runs X4's original code.
fn original(index: usize) -> Address {
    HOOKS.get().expect("ui event page").page.address_at(index as u32 * STRIDE + BACK).expect("offset")
}

/// Run a post or delivery under the lock while any job is in flight.
fn serialize<T: Copy + Default>(index: usize, body: impl FnOnce() -> T) -> T {
    if ACTIVE.load(Acquire) == 0 {
        return body();
    }
    CALLS[index].fetch_add(1, Relaxed);
    if !crate::presentation::ui::replay::ui_replay::ui_thread::on_move_thread() {
        HELPER.fetch_add(1, Relaxed);
    }
    let start = os::now_ns();
    LOCK.with(|| {
        ENTER_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        body()
    })
}

/// Run a listener-table call or the command queue's flush under the same recursive lock while any job is in flight.
/// Outside a job: one atomic load. Answers the call's return value and whether the lock was taken.
pub(crate) fn guarded<T: Copy + Default>(body: impl FnOnce() -> T) -> (T, bool) {
    if pipe_events::owns() {
        return pipe_events::guarded(body);
    }
    if ACTIVE.load(Acquire) == 0 {
        return (body(), false);
    }
    let start = os::now_ns();
    let value = LOCK.with(|| {
        ENTER_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        body()
    });
    (value, true)
}

/// X4 still owns the queue, the listener calls and the releases.
extern "C" fn post_hook(source: *mut u8, event: *mut u8, time: f64, immediate: u8) -> usize {
    let post = original(POST).as_c_fn::<Post>().expect("post");
    serialize(POST, || post(source, event, time, immediate))
}

/// Also covers deliveries outside the immediate post path.
extern "C" fn delivery_hook(source: Opaque, event: Opaque, time: f64) {
    let deliver = original(DELIVERY).as_c_fn::<Deliver>().expect("delivery");
    serialize(DELIVERY, || deliver(source, event, time));
}

/// Appended to the picture's fields: the camera guard's own always (it is asked for whoever owns the
/// events' lock), the lock's once an install was tried.
pub(crate) fn fields(row: &mut Row<'_>) {
    camera_guard::fields(row);
    if INSTALLED.load(Relaxed) == 0 && REFUSED.load(Relaxed) == 0 && HOOKS.get().is_none() {
        return;
    }
    row.u64("uit_ev_sites", u64::from(INSTALLED.load(Relaxed)));
    row.u64("uit_ev_posts", CALLS[POST].load(Relaxed));
    row.u64("uit_ev_deliveries", CALLS[DELIVERY].load(Relaxed));
    row.u64("uit_ev_helper", HELPER.load(Relaxed));
    row.u64("uit_ev_enter_ns", ENTER_NS.load(Relaxed));
    row.u64("uit_ev_refused", REFUSED.load(Relaxed));
    listeners::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent picture and UI bits never disarm each other prematurely and keep pose_guard open as needed.
    #[test]
    fn active_bits_are_independent() {
        ACTIVE.store(0, Release);
        assert_eq!(set_bit(BIT_PICTURE, true), BIT_PICTURE);
        assert!(!wants_pose_guard(BIT_PICTURE, false));
        assert!(wants_pose_guard(BIT_PICTURE, true));
        assert_eq!(set_bit(BIT_UI, true), BIT_PICTURE | BIT_UI);
        assert!(wants_pose_guard(BIT_PICTURE | BIT_UI, false));
        assert_eq!(ACTIVE.load(Acquire), BIT_PICTURE | BIT_UI);
        assert_eq!(set_bit(BIT_PICTURE, false), BIT_UI);
        assert!(wants_pose_guard(BIT_UI, false));
        assert_eq!(ACTIVE.load(Acquire), BIT_UI);
        assert_eq!(set_bit(BIT_UI, false), 0);
        assert!(!wants_pose_guard(0, true));
        assert_eq!(ACTIVE.load(Acquire), 0);
    }
}
