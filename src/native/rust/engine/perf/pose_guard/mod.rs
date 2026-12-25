//! The player's pose map, guarded for every job pass of ours: the one owner of PlayerController::GetTransform's
//! entry (vtable slot 6; 9.00 0xd8a680, hotfix build 634655 0xd8a7a0 through the build map). X4's pose at a time of a
//! player's controller inserts into the controller's own time-keyed map and clears it after every miss, without a
//! lock: two of our job threads asking at once broke its node pool (u3bwv44s, the bank writer's walk; u3ort49, the
//! weapons' value-8 pre-pass through GetTransformRelativeTo, at the return of the insert 0xd8b153). The map is cleared
//! after every miss, so a pose taken ahead on the frame thread is never found by the jobs: pre-warming cannot work.
//!
//! Each pass that may reach a player's pose off the frame thread opens its own bit (`User`) around its jobs (frame
//! thread, open before the jobs, closed after the join); while any bit is open every ask takes `POSE_LOCK` for the
//! function alone (the frame thread's too, and any other thread's, X4's own included), the holder's own nested ask
//! passing. On the release line the one user is the bank writer's jobs (the bg line enrols more passes).
//!
//! Slots 2..N: a slot's vtable copy routes slot 6 to the PlayerController branch copy (pilot_slots' pslot_player6,
//! which resumes inside X4's body and so never passes the entry); `player_route` puts `slot_pose` in front of it once
//! the hook is in, so every player's pose map is behind the same lock.
//!
//! Fails closed: entry bytes not X4's (another hook in it) -> not installed; the bank writer keeps its per-call guard.
//! Installed once a game, frame thread, by the first pass that wants it; put back at the gate's stop.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::player_controller::proposed::function::GET_TRANSFORM;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, Row, gate, image, mem, os};

/// PlayerController::GetTransform: controller, out pose, time (third, float register), flag; no result (every
/// return path leaves the map clear's or a store's rax).
type GetTransform = extern "C" fn(usize, *mut u32, f64, usize);

/// A jump to our wrapper and a leaf trampoline.
type Page = CodePage<4096>;
/// The copied first instruction.
type Head = [u8; 5];
/// Distance from the wrapper jump to the trampoline.
const BACK: u32 = 16;
/// The first 16 bytes of 9.00's entry (the hotfix build's are the same: no reference in them); its first instruction
/// is a five-byte stack home store (own_ui's digest).
const ENTRY_DIGEST: &core::ffi::CStr = c"ab22ae73ac6a18dbeb57caf8b16bedaf3fecf79a5908120170f1ad7775cebb9c";

/// A pass of ours whose job threads may ask a player's pose (one bit each).
#[derive(Clone, Copy)]
#[repr(u32)]
pub(crate) enum User {
    /// The bank writer's jobs (PropagateCacheFlags walks).
    BankWriter = 0,
    /// The presentation window's job (GameRender on a helper, X4MP_PICTURE_WINDOW=4..=6).
    PictureWindow = 1,
    /// The weapons' and bullets' workers (perf/fight_guns).
    Weapons = 2,
    /// The threaded walk of the ships (X4MP_FIGHT_MOVE).
    FightMove = 3,
    /// X4's UI move on its helper (X4MP_PIPE_HUD), beside slots 7..9 or the walk of the player's camera.
    UiMove = 4,
}

/// Prepared once; the page is never rewritten after a call can reach it.
static HOOK: Cell<Option<Site>> = Cell::new(None);
/// 1 while our jump is in the entry.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// The install was tried (once a game; frame thread).
static TRIED: AtomicBool = AtomicBool::new(false);
/// The open users' bits.
static OPEN: AtomicU32 = AtomicU32::new(0);
/// Every user bit ever opened (row: who used the guard).
static SEEN: AtomicU32 = AtomicU32::new(0);
/// Leaf lock of every PlayerController pose-map user among our threads.
static POSE_LOCK: x4::sync::SrwLock = x4::sync::SrwLock::new();
/// Thread holding `POSE_LOCK` (0 = none): a holder's own nested ask does not take it again.
static HELD_BY: AtomicU32 = AtomicU32::new(0);
/// pilot_slots' PlayerController branch of slot 6 (0 = not routed through `slot_pose` yet).
static SLOT_BRANCH: AtomicUsize = AtomicUsize::new(0);
/// Pose asks made under `POSE_LOCK` by the hooks.
static ASKS: AtomicU64 = AtomicU64::new(0);
/// Of them, through `slot_pose` (a slot k controller's player branch).
static SLOT_ASKS: AtomicU64 = AtomicU64::new(0);
/// Time spent waiting for `POSE_LOCK` (hooks and `locked`), ns.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// Asks off the frame thread while no user is open (a pass not enrolled, or X4's own threads).
static FREE_OFF_FRAME: AtomicU64 = AtomicU64::new(0);

/// Live and saved bytes of the entry.
#[derive(Clone, Copy)]
struct Site {
    /// Near the entry.
    page: Page,
    /// The entry.
    at: Address,
    /// The original instruction.
    original: Head,
    /// Our jump to the page.
    jump: Head,
}

/// The wrapper jump, if its displacement fits.
fn jump(at: Address, page: Page) -> Option<Head> {
    let rel = patch::rel32(at, page.address_at(0)?);
    i32::try_from(rel).ok()?;
    Some(patch::jump_bytes(rel))
}

/// Verify the entry (still X4's own bytes: no other hook in it) and build the page.
fn prepare() -> Option<Site> {
    if !image::mapped(GET_TRANSFORM.rva) {
        return None;
    }
    let at = GET_TRANSFORM.entry();
    let bytes = at.read::<[u8; 16]>()?;
    if at.value() & 15 != 0 || !mem::hash_ok(&bytes, ENTRY_DIGEST) {
        return None;
    }
    let original: Head = bytes.get(..5)?.try_into().ok()?;
    let page = Page::near(&GET_TRANSFORM, |page| jump(at, page).is_some())?;
    let site = Site { page, at, original, jump: jump(at, page)? };
    let wrapper = Code::of::<GetTransform>(pose_hook);
    if !page.write(|w| w.jump(0, wrapper) && w.trampoline(BACK, &original, at.offset(original.len()))) {
        return None;
    }
    Some(site)
}

/// Frame thread, before a user's first jobs: install once. True = our hook is in the entry.
pub(crate) fn ensure() -> bool {
    if INSTALLED.load(Acquire) != 0 {
        return true;
    }
    if TRIED.swap(true, Relaxed) {
        return false;
    }
    let Some(site) = prepare() else { return false };
    HOOK.set(Some(site));
    let Some(frozen) = patch::freeze() else { return false };
    let ok = patch::swap_block(
        Address::new(image::base() as usize),
        GET_TRANSFORM.rva,
        &site.original,
        &site.jump,
    );
    frozen.thaw();
    if ok && site.at.read::<Head>() == Some(site.jump) {
        INSTALLED.store(1, Release);
        return true;
    }
    false
}

/// Our hook is in the entry.
pub(crate) fn installed() -> bool {
    INSTALLED.load(Acquire) != 0
}

/// `user`'s jobs start / ended (frame thread).
pub(crate) fn open(user: User, on: bool) {
    let bit = 1 << user as u32;
    if on {
        SEEN.fetch_or(bit, Relaxed);
        OPEN.fetch_or(bit, AcqRel);
    } else {
        OPEN.fetch_and(!bit, AcqRel);
    }
}

/// Frame thread: `body` (a pass that opens and joins its jobs) with `user`'s bit open, the hook installed first if it
/// can be.
pub(crate) fn during<R>(user: User, body: impl FnOnce() -> R) -> R {
    ensure();
    with_open(user, body)
}

/// `body` with `user`'s bit open. A fault that leaves `body` leaves the bit open: every ask then only takes the lock.
fn with_open<R>(user: User, body: impl FnOnce() -> R) -> R {
    open(user, true);
    let r = body();
    open(user, false);
    r
}

/// Does an ask now take the lock? Any user open.
fn guarded() -> bool {
    OPEN.load(Acquire) != 0
}

/// Run `body` holding `POSE_LOCK`, unless this thread already holds it.
pub(crate) fn locked<R>(body: impl FnOnce() -> R) -> R {
    let me = os::thread_id();
    if HELD_BY.load(Relaxed) == me {
        return body();
    }
    // X4MP_OWN_TRIM part 16: thousands of asks a step, hardly one waits: the clock only while another thread is in.
    let timed = HELD_BY.load(Relaxed) != 0 || !x4::own_trim::on(x4::own_trim::CLOCKS);
    let start = timed.then(os::now_ns);
    POSE_LOCK.with_exclusive(|| {
        if let Some(start) = start {
            WAIT_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        }
        HELD_BY.store(me, Relaxed);
        let r = body();
        HELD_BY.store(0, Relaxed);
        r
    })
}

/// X4's original code through the trampoline.
fn original() -> GetTransform {
    let site = HOOK.get().expect("pose_guard page");
    site.page.address_at(BACK).and_then(|a| a.as_c_fn::<GetTransform>()).expect("pose_guard trampoline")
}

/// One ask through `call`: X4's own code, one of our threads at a time while a user is open.
fn ask(call: GetTransform, controller: usize, out: *mut u32, time: f64, flag: usize) -> bool {
    if !guarded() {
        if !gate::on_frame_thread() {
            FREE_OFF_FRAME.fetch_add(1, Relaxed);
        }
        call(controller, out, time, flag);
        return false;
    }
    ASKS.fetch_add(1, Relaxed);
    locked(|| call(controller, out, time, flag));
    true
}

/// Call X4's original GetTransform through the trampoline (used by own_ui prefetch on the frame thread).
pub(crate) fn call_original(controller: usize, out: *mut u32, time: f64, flag: usize) {
    if installed() {
        original()(controller, out, time, flag);
    }
}

/// The entry's pose ask (player 1's controller, and every slot's while its scope is live).
extern "C" fn pose_hook(controller: usize, out: *mut u32, time: f64, flag: usize) {
    if crate::perf::own_ui::try_serve(controller, out, time, flag) {
        return;
    }
    let start = crate::perf::own_ui::frame_start();
    ask(original(), controller, out, time, flag);
    crate::perf::own_ui::observe_frame(controller, out, time, flag, start);
}

/// A slot k controller's PlayerController branch (pilot_slots' route of slot 6 outside its scope).
extern "C" fn slot_pose(controller: usize, out: *mut u32, time: f64, flag: usize) {
    let branch =
        Address::new(SLOT_BRANCH.load(Acquire)).as_c_fn::<GetTransform>().expect("pose_guard slot branch");
    if ask(branch, controller, out, time, flag) {
        SLOT_ASKS.fetch_add(1, Relaxed);
    }
}

/// pilot_slots' route `i` (6 / 7 / 10 as 0 / 1 / 2) to its PlayerController branch `branch`: slot 6's goes through
/// `slot_pose` once the hook is in (frame thread; routes are written again at every scope exit), others unchanged.
pub(crate) fn player_route(i: u32, branch: Address) -> Address {
    if i != 0 || branch.is_null() || !installed() {
        return branch;
    }
    SLOT_BRANCH.store(branch.value(), Release);
    Code::of::<GetTransform>(slot_pose).address()
}

/// Put X4's entry back (the gate's stop, frame thread). The page stays (an ask may still be in it); no new install
/// in this game.
pub(crate) fn restore() -> bool {
    let Some(site) = HOOK.get() else { return true };
    if INSTALLED.load(Acquire) == 0 {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let ok = patch::swap_block(
        Address::new(image::base() as usize),
        GET_TRANSFORM.rva,
        &site.jump,
        &site.original,
    );
    frozen.thaw();
    if ok {
        INSTALLED.store(0, Release);
    }
    ok
}

/// The hook's numbers for a user's own row fields: installed, asks under the lock, wait ns.
pub(crate) fn numbers() -> (bool, u64, u64) {
    (installed(), ASKS.load(Relaxed), WAIT_NS.load(Relaxed))
}

/// Fields pg_* (row OWN-MOTION), once a user opened or the hook was tried.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !TRIED.load(Relaxed) && SEEN.load(Relaxed) == 0 {
        return;
    }
    row.u64("pg_hooked", u64::from(installed()));
    row.u64("pg_users", u64::from(SEEN.load(Relaxed)));
    row.u64("pg_asks", ASKS.load(Relaxed));
    row.u64("pg_slot_asks", SLOT_ASKS.load(Relaxed));
    row.u64("pg_wait_ns", WAIT_NS.load(Relaxed));
    row.u64("pg_free_off_frame", FREE_OFF_FRAME.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A holder's nested ask passes.
    #[test]
    fn locked_is_reentrant_for_its_holder() {
        // The walk's per-call guard holds the lock while X4's code asks the pose through the hook: the nested ask
        // must pass, not wait for itself.
        assert_eq!(locked(|| locked(|| 5)), 5);
        assert_eq!(HELD_BY.load(Relaxed), 0);
    }

    /// `user`'s bit is open now.
    fn is_open(user: User) -> bool {
        OPEN.load(Acquire) & (1 << user as u32) != 0
    }

    /// The bit is open inside the pass only.
    #[test]
    fn with_open_opens_guards_and_closes_its_bit() {
        // The bit is open (and every ask guarded) inside the pass only; a second open of the same user is the same
        // bit; the user is remembered for the row.
        let inside = with_open(User::BankWriter, || is_open(User::BankWriter) && guarded());
        assert!(inside);
        assert!(!is_open(User::BankWriter));
        open(User::BankWriter, true);
        open(User::BankWriter, true);
        open(User::BankWriter, false);
        assert!(!is_open(User::BankWriter));
        assert_eq!(SEEN.load(Relaxed) & 1, 1);
    }

    /// Routes stay X4's branch until the hook is in.
    #[test]
    fn slot_route_unchanged_without_the_hook() {
        // pilot_slots' routes stay X4's branch copy until the hook is in, and routes 7 / 10 always do.
        let branch = Address::new(0x1000);
        assert_eq!(player_route(0, branch), branch);
        assert_eq!(player_route(1, branch), branch);
        assert_eq!(player_route(2, Address::NULL), Address::NULL);
    }
}
