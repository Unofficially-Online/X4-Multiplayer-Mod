//! The two lists a player's controller keeps, guarded for every thread: where it is and how fast it is at a time.
//!
//! X4's PlayerController answers its pose (GetTransform 0xd8a680, slot 6) and its speed (GetVelocity 0xd8b3e0, slot 7)
//! out of two lists of its own, ordered by time (+0x2a0, +0x2e0), and puts every new answer in, without a lock. Both are
//! emptied by 0xe4d8b0 and 0x91ede0: the pose's at the end of every new answer, both in the ship's own update and where
//! the ship is put somewhere else. Two threads at once break them: one reads what the other has just emptied (the access
//! violation at 0xe7bcc0), or takes an entry that is not written yet, a wrong place, on one PC. That happened to the bank
//! writer's jobs (u3bwv44s) and the weapons' (u3ort49), and to players in 0.29.3: two helpers of the step's own pathing
//! walk asked for one player's ship (r23), and behind a stop X4's own threads beside the frame's sounds (r14).
//!
//! One leaf lock, NEVER OPEN: from the first step on every ask and every emptying of a player's list takes it, on any
//! thread, whoever works at that moment; the holder's own nested ask passes. It stays in X4 behind the gate's stop
//! (`after_stop`); X4's bytes come back at the start menu with the whole image (gate.unhook, session/image_restore.h),
//! before the next copy of the gate looks at them. A fault inside gives the lock back (`with_exclusive_finally`): the
//! pathing walk catches faults, and a lock left behind would hold every other thread for good.
//!
//! The passes of ours still say when they are out (`User`): `off_pass` counts the asks of other threads while none is,
//! which went without the lock until 0.29.3.1, and `off_pass_met` those of them that found another thread inside.
//!
//! Slots 2..N: a slot's vtable copy routes slots 6 and 7 to copies of the PlayerController branch (pilot_slots'
//! pslot_player6 / 7), which resume inside X4's bodies and so never pass the entries; `player_route` puts `slot_pose` and
//! `slot_speed` in front of them once the hooks are in.
//!
//! The emptying functions have strangers for callers too (the galaxy map, the traffic, the wares' import), one of them
//! inside a lock of X4's: those lists go straight on. A player's list is known by its controller, which has asked before
//! there was anything in the list (`KNOWN`); nothing is read behind a stranger's address.
//!
//! Fails closed: entry bytes not X4's (another hook there) -> none of the four goes in (`why`), and the bank writer keeps
//! its per-call guard. Our jumps are hidden from every later check of X4's bytes (`unpatch_copy`), as camera_guard's are.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::player_controller::{
    self,
    proposed::function::{GET_TRANSFORM, GET_VELOCITY, TRANSFORM_CACHE_CLEAR, VELOCITY_CACHE_CLEAR},
};
use x4::facts::Function;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::thread::{self, CONTROL};
use x4::{Address, Cell, Row, gate, image, os};

use super::pipe_path::early_player;

/// GetTransform and GetVelocity: controller, out, time (third, float register), flag; no result (every return path
/// leaves a store's rax).
type Ask = extern "C" fn(usize, *mut u32, f64, usize);
/// The emptying of a list: the list.
type Empty = extern "C" fn(usize);

/// Our four wrapper jumps and trampolines.
type Page = CodePage<4096>;
/// A replaced head, at most.
type Head = [u8; 8];

/// Site: the pose.
const POSE: usize = 0;
/// Site: the speed.
const SPEED: usize = 1;
/// Site: the poses' list is emptied.
const EMPTY_POSES: usize = 2;
/// Site: the speeds' list is emptied.
const EMPTY_SPEEDS: usize = 3;
/// How many sites.
const SITES: usize = 4;
/// Bytes a site has on the page.
const STRIDE: u32 = 64;
/// Distance from the wrapper jump to the trampoline.
const BACK: u32 = 16;
/// Tries to stop the other threads with none of them inside a head we replace, 1 ms apart.
const ATTEMPTS: u32 = 50;
/// Where a list keeps its first node: nothing there, nothing to empty (looked at in strangers' lists only).
const FIRST: usize = 8;
/// Looks at the holder before the lock itself is waited for: 10 to 60 us, by the processor.
const AWAKE: u32 = 2_000;

/// A hooked function of X4's: the 16 bytes it begins with (9.00's and 634655's are the same) and how many of them (whole
/// instructions, none that says where it stands) go to the trampoline.
struct Spec {
    /// The function.
    of: &'static Function,
    /// Its first bytes.
    begins: [u8; 16],
    /// Bytes replaced.
    stolen: usize,
}

/// The hooked functions, by site.
static SPECS: [Spec; SITES] = [
    Spec {
        of: &GET_TRANSFORM, // mov [rsp+20h], rbx
        begins: [
            0x48, 0x89, 0x5c, 0x24, 0x20, 0xf2, 0x0f, 0x11, 0x54, 0x24, 0x18, 0x55, 0x56, 0x41, 0x57, 0x48,
        ],
        stolen: 5,
    },
    Spec {
        of: &GET_VELOCITY, // mov [rsp+10h], rbx
        begins: [
            0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x6c, 0x24, 0x20, 0xf2, 0x0f, 0x11, 0x54, 0x24, 0x18,
        ],
        stolen: 5,
    },
    Spec {
        of: &TRANSFORM_CACHE_CLEAR, // push rdi; sub rsp, 20h; (cmp qword [rcx+8], 0)
        begins: [
            0x40, 0x57, 0x48, 0x83, 0xec, 0x20, 0x48, 0x83, 0x79, 0x08, 0x00, 0x48, 0x8b, 0xf9, 0x0f, 0x84,
        ],
        stolen: 6,
    },
    Spec {
        of: &VELOCITY_CACHE_CLEAR, // push rbx; sub rsp, 20h; (cmp qword [rcx+8], 0)
        begins: [
            0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x83, 0x79, 0x08, 0x00, 0x48, 0x8b, 0xd9, 0x0f, 0x84,
        ],
        stolen: 6,
    },
];

/// A pass of ours whose job threads may ask a player's pose or speed (one bit each).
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
    /// The next step's path pass and radar, beside the menus and the picture (X4MP_PATH_EARLY).
    Paths = 5,
    /// X4's traffic pass, beside the menus and the picture (X4MP_TRAFFIC_EARLY).
    Traffic = 6,
    /// A save's helpers, which write the sectors' text (X4MP_SAVE_LANES, x4/save_lanes).
    SaveLanes = 7,
}

/// Live and saved bytes of an entry.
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
    /// Our jump to the page.
    jump: Head,
}

/// The page and the four entries.
#[derive(Clone, Copy)]
struct Hooks {
    /// The page with the wrappers, near X4's code.
    page: Page,
    /// The entries.
    sites: [Site; SITES],
}

/// Prepared once; the page is never rewritten after a call can reach it.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// `HOOKS` may be read (set before the first jump goes in, so none is ever seen by a check of X4's bytes).
static PREPARED: AtomicBool = AtomicBool::new(false);
/// 1 while our four jumps are in.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// The install was tried (once a session; frame thread).
static TRIED: AtomicBool = AtomicBool::new(false);
/// Why it did not go in: 0 it did, or was not tried; 1 bytes or page, 2 the other threads, 3 a jump.
static WHY: AtomicU32 = AtomicU32::new(0);
/// X4's code behind each jump (0 until the hooks are in).
static BEHIND: [AtomicUsize; SITES] = [const { AtomicUsize::new(0) }; SITES];
/// The open users' bits.
static OPEN: AtomicU32 = AtomicU32::new(0);
/// Every user bit ever opened (row: who used the guard).
static SEEN: AtomicU32 = AtomicU32::new(0);
/// The gate's stop is behind us: X4 plays alone.
static STOPPED: AtomicBool = AtomicBool::new(false);
/// Leaf lock of both lists of every player's controller.
static LISTS: x4::sync::SrwLock = x4::sync::SrwLock::new();
/// Thread holding `LISTS` (0 = none): a holder's own nested ask does not take it again.
static HELD_BY: AtomicU32 = AtomicU32::new(0);
/// pilot_slots' PlayerController branches of slots 6 and 7 (0 = not routed through `slot_pose` / `slot_speed` yet).
static SLOT_BRANCH: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// Controllers that ever asked (0 = free place), and whether there were more: then every list counts as a player's.
static KNOWN: [AtomicUsize; 64] = [const { AtomicUsize::new(0) }; 64];
/// See `KNOWN`.
static KNOWN_FULL: AtomicBool = AtomicBool::new(false);

/// Asks for a pose and for a speed; of both, through a slot's branch.
static ASKS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// See `ASKS`.
static SLOT_ASKS: AtomicU64 = AtomicU64::new(0);
/// Emptyings of a player's list that were not part of an ask.
static EMPTIED: AtomicU64 = AtomicU64::new(0);
/// Times the lock was taken while another thread had it, the time spent waiting for it, and the longest wait, ns.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// See `WAITS`.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// See `WAITS`.
static LONGEST_NS: AtomicU64 = AtomicU64::new(0);
/// Somebody is inside; and how often one came in beside another all the same: must stay 0.
static INSIDE: AtomicU32 = AtomicU32::new(0);
/// See `INSIDE`.
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// Asks off the frame thread while no pass of ours is out (X4's own threads, the pathing walk's helpers), and those of
/// them that found another thread inside: each of these could have ended X4 or read a wrong place.
static OFF_PASS: AtomicU64 = AtomicU64::new(0);
/// See `OFF_PASS`.
static OFF_PASS_MET: AtomicU64 = AtomicU64::new(0);
/// The same two behind the gate's stop, all threads.
static AFTER_ASKS: AtomicU64 = AtomicU64::new(0);
/// See `AFTER_ASKS`.
static AFTER_MET: AtomicU64 = AtomicU64::new(0);

/// Our jump at `at` to site `i` of the page, the rest of the head `int3`; None when it does not reach.
fn jump(at: Address, page: Page, i: usize, original: &Head) -> Option<Head> {
    let rel = patch::rel32(at, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut head = *original;
    head[..5].copy_from_slice(&patch::jump_bytes(rel));
    head[5..SPECS[i].stolen].fill(0xcc);
    Some(head)
}

/// Our wrapper of site `i`.
fn wrapper(i: usize) -> Code {
    match i {
        POSE => Code::of::<Ask>(pose_hook),
        SPEED => Code::of::<Ask>(speed_hook),
        EMPTY_POSES => Code::of::<Empty>(empty_poses_hook),
        _ => Code::of::<Empty>(empty_speeds_hook),
    }
}

/// Check the four entries (still X4's own bytes: no other hook in them) and build the page.
fn prepare() -> Option<Hooks> {
    let mut originals: [Head; SITES] = [[0; 8]; SITES];
    for (spec, original) in SPECS.iter().zip(&mut originals) {
        if !image::mapped(spec.of.rva) || spec.of.entry().value() & 15 != 0 {
            return None;
        }
        if spec.of.entry().read::<[u8; 16]>()? != spec.begins {
            return None;
        }
        original[..spec.stolen].copy_from_slice(&spec.begins[..spec.stolen]);
    }
    let page = Page::near(&GET_TRANSFORM, |page| {
        SPECS.iter().enumerate().all(|(i, spec)| jump(spec.of.entry(), page, i, &originals[i]).is_some())
    })?;
    let mut sites = [Site { rva: 0, at: Address::NULL, len: 0, original: [0; 8], jump: [0; 8] }; SITES];
    for (i, (spec, site)) in SPECS.iter().zip(&mut sites).enumerate() {
        let at = spec.of.entry();
        let jump = jump(at, page, i, &originals[i])?;
        *site = Site { rva: spec.of.rva, at, len: spec.stolen, original: originals[i], jump };
    }
    let written = page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let start = i as u32 * STRIDE;
            w.jump(start, wrapper(i))
                && w.trampoline(start + BACK, &site.original[..site.len], site.at.offset(site.len))
        })
    });
    written.then_some(Hooks { page, sites })
}

/// Whether `site` holds our jump now, by the raw bytes (`Address::read` answers X4's there, see `unpatch_copy`). The site
/// lies in X4's code, readable for the whole process.
fn holds_jump(site: &Site) -> bool {
    site.at.load_plain::<Head>()[..site.len] == site.jump[..site.len]
}

/// Swap a head, X4's for ours or back.
fn swap(site: &Site, install: bool) -> bool {
    let (old, new) = if install { (&site.original, &site.jump) } else { (&site.jump, &site.original) };
    patch::swap_block(Address::new(image::base() as usize), site.rva, &old[..site.len], &new[..site.len])
}

/// Every other thread stopped and none of them behind the first instruction of a head we replace (resumed there it would
/// run the middle of our jump); None after `ATTEMPTS` tries (all go on).
fn freeze_clear(hooks: &Hooks) -> Option<patch::Frozen> {
    let inside = |rip: u64| {
        hooks.sites.iter().any(|site| {
            let at = site.at.value() as u64;
            rip > at && rip < at + site.len as u64
        })
    };
    for _ in 0..ATTEMPTS {
        let frozen = patch::freeze()?;
        if frozen.threads().all(|(t, _)| t.context(CONTROL).is_some_and(|c| !inside(c.rip()))) {
            return Some(frozen);
        }
        frozen.thaw();
        thread::sleep(1);
    }
    None
}

/// Every step's begin, frame thread: a session plays. The first one puts the hooks in; so does a second session in the
/// same copy of the gate, when the start menu has put X4's bytes back since (the same page serves again).
pub(crate) fn step_begin() {
    if STOPPED.swap(false, Relaxed) && HOOKS.get().is_some_and(|h| !h.sites.iter().all(holds_jump)) {
        INSTALLED.store(0, Release);
        TRIED.store(false, Relaxed);
    }
    ensure();
}

/// Frame thread: install, one try a session. True = our hooks are in.
pub(crate) fn ensure() -> bool {
    if installed() {
        return true;
    }
    if TRIED.swap(true, Relaxed) {
        return false;
    }
    let Some(hooks) = HOOKS.get().or_else(prepare) else {
        WHY.store(1, Relaxed);
        return false;
    };
    for (i, behind) in BEHIND.iter().enumerate() {
        let at = hooks.page.address_at(i as u32 * STRIDE + BACK).map_or(0, |a| a.value());
        behind.store(at, Release);
    }
    HOOKS.set(Some(hooks));
    PREPARED.store(true, Release);
    let Some(frozen) = freeze_clear(&hooks) else {
        WHY.store(2, Relaxed);
        return false;
    };
    let ok = hooks.sites.iter().all(|site| swap(site, true)) && hooks.sites.iter().all(holds_jump);
    if ok {
        INSTALLED.store(1, Release);
    } else {
        WHY.store(3, Relaxed);
        take_out(&hooks);
    }
    frozen.thaw();
    ok
}

/// X4's bytes back wherever a jump of ours stands.
fn take_out(hooks: &Hooks) -> bool {
    hooks.sites.iter().fold(true, |ok, site| (!holds_jump(site) || swap(site, false)) && ok)
}

/// Our hooks are in the entries.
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

/// Frame thread: `body` (a pass that opens and joins its jobs) with `user`'s bit open, the hooks installed first if they
/// can be.
pub(crate) fn during<R>(user: User, body: impl FnOnce() -> R) -> R {
    ensure();
    open(user, true);
    let r = body();
    open(user, false);
    r
}

/// A moment awake while another thread is inside: it is done in about a microsecond. Wine's lock sleeps at the first
/// touch, and to be woken takes a hundred times as long; Windows' own looks a few times first. Then the lock as ever.
fn awake() {
    for _ in 0..AWAKE {
        if HELD_BY.load(Relaxed) == 0 {
            return;
        }
        thread::yield_processor();
    }
}

/// The saver's thread: a save's helpers want to begin (true: the lock is in, they may), or have ended.
pub fn save_lanes(begin: bool) -> bool {
    let go = begin && installed();
    open(User::SaveLanes, go);
    go
}

/// Another thread is inside.
fn another_inside() -> bool {
    let holder = HELD_BY.load(Relaxed);
    holder != 0 && holder != os::thread_id()
}

/// Run `body` holding the lock of both lists, unless this thread already holds it. A fault that leaves `body` gives it
/// back on its way.
pub(crate) fn locked<R: Default>(body: impl FnOnce() -> R) -> R {
    let me = os::thread_id();
    let holder = HELD_BY.load(Relaxed);
    if holder == me {
        return body();
    }
    // X4MP_OWN_TRIM part 16: thousands of asks a step, hardly one waits: the clock only while another thread is in.
    let timed = holder != 0 || !x4::own_trim::on(x4::own_trim::CLOCKS);
    let start = timed.then(os::now_ns);
    if holder != 0 {
        awake();
    }
    LISTS.with_exclusive_finally(
        || {
            if let Some(start) = start {
                let waited = os::now_ns().saturating_sub(start);
                WAIT_NS.fetch_add(waited, Relaxed);
                LONGEST_NS.fetch_max(waited, Relaxed);
            }
            if holder != 0 {
                WAITS.fetch_add(1, Relaxed);
            }
            HELD_BY.store(me, Relaxed);
            if INSIDE.fetch_add(1, AcqRel) != 0 {
                BESIDE.fetch_add(1, Relaxed);
            }
            body()
        },
        || {
            INSIDE.fetch_sub(1, AcqRel);
            HELD_BY.store(0, Relaxed);
        },
    )
}

/// `controller` has asked: its lists are a player's from here on.
fn remember(controller: usize) {
    for place in &KNOWN {
        let known = match place.load(Acquire) {
            0 => place.compare_exchange(0, controller, AcqRel, Acquire).err().unwrap_or(controller),
            known => known,
        };
        if known == controller {
            return;
        }
    }
    KNOWN_FULL.store(true, Release);
}

/// The list at `list`, `offset` into its owner, is one of a controller that has asked.
fn players(list: usize, offset: usize) -> bool {
    KNOWN_FULL.load(Acquire)
        || KNOWN.iter().map(|place| place.load(Acquire)).take_while(|&c| c != 0).any(|c| c + offset == list)
}

/// X4's code behind the jump of site `i`.
fn behind(i: usize) -> Address {
    Address::new(BEHIND[i].load(Acquire))
}

/// One ask through `call`, X4's own code: one thread at a time.
fn ask(which: usize, call: Ask, controller: usize, out: *mut u32, time: f64, flag: usize) {
    ASKS[which].fetch_add(1, Relaxed);
    if STOPPED.load(Relaxed) {
        AFTER_ASKS.fetch_add(1, Relaxed);
        AFTER_MET.fetch_add(u64::from(another_inside()), Relaxed);
    } else if OPEN.load(Relaxed) == 0 && (cfg!(test) || !gate::on_frame_thread()) {
        OFF_PASS.fetch_add(1, Relaxed);
        OFF_PASS_MET.fetch_add(u64::from(another_inside()), Relaxed);
    }
    remember(controller);
    locked(|| call(controller, out, time, flag));
}

/// One emptying of the list at `list` (`offset` into its owner) through X4's own code.
fn empty(which: usize, list: usize, offset: usize) {
    let call = behind(which).as_c_fn::<Empty>();
    if players(list, offset) {
        // Also when it looks empty: an ask that is inside may be about to put its answer in, and a speed put in behind
        // the emptying would stay there, an old one, for whoever asks for the same time next.
        if HELD_BY.load(Relaxed) != os::thread_id() {
            EMPTIED.fetch_add(1, Relaxed);
        }
        return locked(|| call.expect("pose_guard emptying")(list));
    }
    // X4's function does nothing either for a list without a first node.
    if Address::new(list + FIRST).load_plain::<usize>() != 0 {
        call.expect("pose_guard emptying")(list);
    }
}

/// Call X4's original GetTransform through the trampoline (used by own_ui prefetch on the frame thread).
pub(crate) fn call_original(controller: usize, out: *mut u32, time: f64, flag: usize) {
    if let Some(call) = behind(POSE).as_c_fn::<Ask>().filter(|_| installed()) {
        remember(controller);
        locked(|| call(controller, out, time, flag));
    }
}

/// The pose's entry (player 1's controller, and every slot's while its scope is live).
extern "C" fn pose_hook(controller: usize, out: *mut u32, time: f64, flag: usize) {
    if let Some(kept) = early_player::answer(early_player::Ask::Pose, controller) {
        return ask(POSE, kept, controller, out, time, flag);
    }
    if crate::perf::own_ui::try_serve(controller, out, time, flag) {
        return;
    }
    let start = crate::perf::own_ui::frame_start();
    let call = behind(POSE).as_c_fn::<Ask>().expect("pose_guard pose");
    ask(POSE, call, controller, out, time, flag);
    crate::perf::own_ui::observe_frame(controller, out, time, flag, start);
}

/// This thread holds the lock now. Whoever does must not wait for a thread that may ask, too.
pub(crate) fn held_here() -> bool {
    HELD_BY.load(Relaxed) == os::thread_id()
}

/// The speed an early pass is told of player 1's ship (`early_player`, not through the entry): the same list.
pub(crate) fn kept_speed(kept: Ask, controller: usize, out: *mut u32, time: f64, flag: usize) {
    ask(SPEED, kept, controller, out, time, flag);
}

/// The speed's entry, likewise.
extern "C" fn speed_hook(controller: usize, out: *mut u32, time: f64, flag: usize) {
    let call = behind(SPEED).as_c_fn::<Ask>().expect("pose_guard speed");
    ask(SPEED, call, controller, out, time, flag);
}

/// The emptying of a list of poses.
extern "C" fn empty_poses_hook(list: usize) {
    empty(EMPTY_POSES, list, player_controller::TRANSFORM_CACHE);
}

/// The emptying of a list of speeds.
extern "C" fn empty_speeds_hook(list: usize) {
    empty(EMPTY_SPEEDS, list, player_controller::proposed::VELOCITY_CACHE);
}

/// A slot k controller's PlayerController branch of slot 6 (pilot_slots' route outside its scope).
extern "C" fn slot_pose(controller: usize, out: *mut u32, time: f64, flag: usize) {
    slot_ask(POSE, controller, out, time, flag);
}

/// The same of slot 7.
extern "C" fn slot_speed(controller: usize, out: *mut u32, time: f64, flag: usize) {
    slot_ask(SPEED, controller, out, time, flag);
}

/// An ask through a slot's branch.
fn slot_ask(which: usize, controller: usize, out: *mut u32, time: f64, flag: usize) {
    let branch = Address::new(SLOT_BRANCH[which].load(Acquire));
    SLOT_ASKS.fetch_add(1, Relaxed);
    let call = branch.as_c_fn::<Ask>().expect("pose_guard slot branch");
    ask(which, call, controller, out, time, flag);
}

/// pilot_slots' route `i` (6 / 7 / 10 as 0 / 1 / 2) to its PlayerController branch `branch`: slots 6 and 7 go through the
/// lock once the hooks are in (frame thread; routes are written again at every scope exit), slot 10 has no list.
pub(crate) fn player_route(i: u32, branch: Address) -> Address {
    let ours: Ask = match i {
        0 => slot_pose,
        1 => slot_speed,
        _ => return branch,
    };
    if branch.is_null() || !installed() {
        return branch;
    }
    SLOT_BRANCH[i as usize].store(branch.value(), Release);
    Code::of::<Ask>(ours).address()
}

/// The gate's stop (frame thread, every job pass joined): the hooks stay, X4's own threads run beside the frame again.
pub(crate) fn after_stop() {
    STOPPED.store(true, Relaxed);
}

/// A jump of ours stands inside the `bytes` at `source`.
pub fn overlaps(source: Address, bytes: usize) -> bool {
    let Some(hooks) = PREPARED.load(Acquire).then(|| HOOKS.get()).flatten() else { return false };
    let (from, to) = (source.value(), source.value().saturating_add(bytes));
    hooks.sites.iter().any(|s| s.at.value() < to && s.at.value() + s.len > from && holds_jump(s))
}

/// Undo our jumps inside `copy`, which holds bytes read at `source`, so that every later check of X4's bytes finds X4's.
/// Only whole matches of our own bytes: a stranger's patch stays visible.
pub fn unpatch_copy(source: Address, copy: &mut [u8]) {
    let Some(hooks) = PREPARED.load(Acquire).then(|| HOOKS.get()).flatten() else { return };
    let (from, to) = (source.value(), source.value().saturating_add(copy.len()));
    for site in &hooks.sites {
        let at = site.at.value();
        let (lo, hi) = (at.max(from), (at + site.len).min(to));
        if lo < hi && copy[lo - from..hi - from] == site.jump[lo - at..hi - at] {
            copy[lo - from..hi - from].copy_from_slice(&site.original[lo - at..hi - at]);
        }
    }
}

/// The hooks' numbers for a user's own row fields: installed, asks, wait ns.
pub(crate) fn numbers() -> (bool, u64, u64) {
    let asks = ASKS[POSE].load(Relaxed) + ASKS[SPEED].load(Relaxed);
    (installed(), asks, WAIT_NS.load(Relaxed))
}

/// Fields pg_* (row BACKGROUND), once a user opened or the hooks were tried.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !TRIED.load(Relaxed) && SEEN.load(Relaxed) == 0 {
        return;
    }
    row.u64("pg_hooked", u64::from(installed()));
    row.u64("pg_users", u64::from(SEEN.load(Relaxed)));
    row.u64("pg_asks", numbers().1);
    row.u64("pg_slot_asks", SLOT_ASKS.load(Relaxed));
    row.u64("pg_wait_ns", WAIT_NS.load(Relaxed));
    row.u64("pg_open_asks", BESIDE.load(Relaxed));
}

/// The row PLAYER_LISTS (gate.path_parallel_status('lists')).
pub(crate) fn status(row: &mut Row<'_>) {
    row.u64("lists", u64::from(installed()));
    row.u64("why", u64::from(WHY.load(Relaxed)));
    row.u64("poses", ASKS[POSE].load(Relaxed));
    row.u64("speeds", ASKS[SPEED].load(Relaxed));
    row.u64("of_slots", SLOT_ASKS.load(Relaxed));
    row.u64("emptied", EMPTIED.load(Relaxed));
    row.u64("waits", WAITS.load(Relaxed));
    row.u64("wait_ns", WAIT_NS.load(Relaxed));
    row.u64("longest_ns", LONGEST_NS.load(Relaxed));
    row.u64("beside", BESIDE.load(Relaxed));
    row.u64("off_pass", OFF_PASS.load(Relaxed));
    row.u64("off_pass_met", OFF_PASS_MET.load(Relaxed));
    row.u64("controllers", KNOWN.iter().filter(|place| place.load(Relaxed) != 0).count() as u64);
    row.u64("stopped", u64::from(STOPPED.load(Relaxed)));
    row.u64("after_asks", AFTER_ASKS.load(Relaxed));
    row.u64("after_met", AFTER_MET.load(Relaxed));
}

/// The image test (`test_shared_image.h`, a private copy of X4's image): the hooks go in, X4's bytes still read as X4's
/// while the jumps stand, a fault inside the lock gives it back, and X4's bytes come back. 0 when all holds, else the
/// number of the first thing that did not. Everything is as before the call afterwards.
pub fn image_test() -> u32 {
    use x4::guard::{self, Filter};
    let ends = |failed: u32| {
        INSTALLED.store(0, Release);
        PREPARED.store(false, Release);
        HOOKS.set(None);
        TRIED.store(false, Relaxed);
        WHY.store(0, Relaxed);
        failed
    };
    if installed() || TRIED.load(Relaxed) {
        return 1;
    }
    if !ensure() {
        return ends(10 + WHY.load(Relaxed));
    }
    let hooks = HOOKS.get().expect("pose_guard hooks");
    for (i, (site, spec)) in hooks.sites.iter().zip(&SPECS).enumerate() {
        if !holds_jump(site) || !overlaps(site.at, 1) {
            return ends(20 + i as u32);
        }
        if site.at.read::<[u8; 16]>() != Some(spec.begins) {
            return ends(30 + i as u32);
        }
    }
    // The same page for a second session behind the start menu, which puts X4's bytes back by itself.
    after_stop();
    let gone = take_out(&hooks);
    step_begin();
    if !gone || !installed() || STOPPED.load(Relaxed) || !hooks.sites.iter().all(holds_jump) {
        return ends(35);
    }
    // A fault through the lock: caught outside, and the lock is free again (left, the second call would wait for good).
    let fault = guard::catch(Filter::Any, || locked(|| guard::raise(0xe04d_504c)));
    if fault.is_ok() || HELD_BY.load(Relaxed) != 0 || INSIDE.load(Relaxed) != 0 || locked(|| 7) != 7 {
        return ends(40);
    }
    if !take_out(&hooks) || hooks.sites.iter().any(|site| overlaps(site.at, site.len)) {
        return ends(50);
    }
    let back = |site: &Site| site.at.load_plain::<Head>()[..site.len] == site.original[..site.len];
    let clean = hooks.sites.iter().all(back);
    ends(if clean { 0 } else { 51 })
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    /// A holder's nested ask passes.
    #[test]
    fn locked_is_reentrant_for_its_holder() {
        // The walk's per-call guard holds the lock while X4's code asks the pose through the hook: the nested ask
        // must pass, not wait for itself.
        assert_eq!(locked(|| locked(|| 5)), 5);
        assert_ne!(HELD_BY.load(Relaxed), os::thread_id()); // another test may hold it
    }

    /// Opening, closing and the bits ever seen.
    #[test]
    fn users_open_and_close_their_own_bit() {
        open(User::BankWriter, true);
        assert_eq!(OPEN.load(Relaxed) & 1, 1);
        open(User::BankWriter, false);
        assert_eq!(OPEN.load(Relaxed) & 1, 0);
        assert_eq!(SEEN.load(Relaxed) & 1, 1);
    }

    /// No helper of a save begins without the lock.
    #[test]
    fn save_lanes_wait_for_the_lock() {
        assert!(!installed() && !save_lanes(true));
        assert!(!save_lanes(false));
        assert_eq!(OPEN.load(Relaxed) & (1 << User::SaveLanes as u32), 0);
    }

    /// Routes stay X4's branch until the hooks are in.
    #[test]
    fn slot_route_unchanged_without_the_hook() {
        let branch = Address::new(0x1000);
        assert_eq!(player_route(0, branch), branch);
        assert_eq!(player_route(1, branch), branch);
        assert_eq!(player_route(2, branch), branch);
        assert_eq!(player_route(0, Address::NULL), Address::NULL);
    }

    /// Threads inside X4's stand-in, and whether two ever were.
    static IN_X4: AtomicU32 = AtomicU32::new(0);
    static TWO: AtomicBool = AtomicBool::new(false);

    /// X4's work on a list, which two threads must never do at once.
    fn alone() {
        if IN_X4.fetch_add(1, AcqRel) != 0 {
            TWO.store(true, Release);
        }
        for _ in 0..200 {
            core::hint::spin_loop();
        }
        IN_X4.fetch_sub(1, AcqRel);
    }

    /// Stands in for X4's GetTransform and GetVelocity.
    extern "C" fn answers(_controller: usize, _out: *mut u32, _time: f64, _flag: usize) {
        alone();
    }

    /// Stands in for X4's emptying.
    extern "C" fn empties(_list: usize) {
        alone();
    }

    /// Two helpers of the pathing walk and the frame's ship update on one controller, NO pass of ours out: one at a time
    /// (0.29.3 let them in together, which ended a player's X4).
    #[test]
    fn no_two_threads_in_a_players_lists() {
        // A controller: the lists' first nodes are set, so that every emptying has something to do.
        let controller = [1usize; 0x400 / 8];
        let at = controller.as_ptr() as usize;
        for site in [EMPTY_POSES, EMPTY_SPEEDS] {
            BEHIND[site].store(empties as extern "C" fn(usize) as usize, Release);
        }
        let before = (ASKS[POSE].load(Relaxed), ASKS[SPEED].load(Relaxed), EMPTIED.load(Relaxed));
        ask(POSE, answers, at, core::ptr::null_mut(), 0.0, 0);
        std::thread::scope(|s| {
            for which in [POSE, SPEED] {
                s.spawn(move || {
                    for _ in 0..2000 {
                        ask(which, answers, at, core::ptr::null_mut(), 0.0, 0);
                    }
                });
            }
            s.spawn(move || {
                for _ in 0..1000 {
                    empty_poses_hook(at + player_controller::TRANSFORM_CACHE);
                    empty_speeds_hook(at + player_controller::proposed::VELOCITY_CACHE);
                }
            });
        });
        assert!(!TWO.load(Acquire));
        assert_eq!(BESIDE.load(Relaxed), 0);
        assert!(ASKS[POSE].load(Relaxed) >= before.0 + 2001 && ASKS[SPEED].load(Relaxed) >= before.1 + 2000);
        assert_eq!(EMPTIED.load(Relaxed), before.2 + 2000);
    }

    /// A stranger's list goes straight on, one without a first node is left alone, a controller is remembered once.
    #[test]
    fn a_strangers_list_takes_no_lock() {
        let stranger = 0x7777_0000usize;
        assert!(!players(stranger + 0x2a0, 0x2a0));
        remember(stranger);
        remember(stranger);
        assert!(players(stranger + 0x2a0, 0x2a0) && players(stranger + 0x2e0, 0x2e0));
        assert!(!players(stranger + 0x2e0, 0x2a0));
        assert_eq!(KNOWN.iter().filter(|place| place.load(Relaxed) == stranger).count(), 1);
        let list = [0usize; 8];
        empty_poses_hook(list.as_ptr() as usize); // nothing in it: X4's code is not asked for
    }

    /// The replaced heads are whole instructions of the bytes looked for.
    #[test]
    fn heads_are_whole_instructions() {
        for spec in &SPECS {
            assert!((5..=8).contains(&spec.stolen));
            // `sub rsp, imm8` ends the six byte heads, `mov [rsp+disp8], rbx` is the five byte one.
            let end = &spec.begins[..spec.stolen];
            assert!(end.ends_with(&[0x48, 0x83, 0xec, 0x20]) || end.starts_with(&[0x48, 0x89, 0x5c, 0x24]));
        }
    }
}
