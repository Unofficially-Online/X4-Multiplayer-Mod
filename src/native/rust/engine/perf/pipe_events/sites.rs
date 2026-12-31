//! The hooked entries of X4's event system, all on one immutable page: a jump at each entry to our wrapper and a
//! trampoline with the stolen instructions. The first 16 bytes of every entry are the same on 9.00 and 634655.
//! FlushCommandQueue has another owner (zone_pending/event_guard), which asks `flush` first.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::event_source::function::POST_EVENT;
use x4::data::event_system::function::FLUSH_COMMAND_QUEUE;
use x4::data::move_worker::global::INSTANCE as MOVE_WORKER;
use x4::facts::CFn;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, Row, guard, image, mem, tls};

use super::queue::{self, Call, Kind};
use super::{apply, schedule, ui_delivery, wrong_thread};
use crate::perf::v3_events::touches;

/// PostEvent (source, event, time in the third register, immediate).
pub(super) type Post = extern "C" fn(usize, usize, f64, u8) -> usize;
/// PostEventDeferred (source, event, time).
pub(super) type Defer = extern "C" fn(usize, usize, f64);
/// DeliverEvent (source, event, time).
type Deliver = extern "C" fn(usize, usize, f64);
/// CancelPendingEvents (source, type, minimum time; the fourth register is only stored home).
pub(super) type Cancel = extern "C" fn(usize, usize, f64, f64) -> usize;
/// Up to four integer registers, passed through unchanged.
pub(super) type Raw = extern "C" fn(usize, usize, usize, usize) -> usize;
/// FlushCommandQueue.
type Flush = extern "C" fn();

/// The hooked entries, in page order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Site {
    /// PostEvent.
    Post,
    /// PostEventDeferred.
    Defer,
    /// The deferred cancel.
    DeferCancel,
    /// DeliverEvent.
    Deliver,
    /// CancelPendingEvents.
    Cancel,
    /// A component leaves the schedule.
    Unlink,
    /// The event source's destructor body.
    SourceEnd,
    /// The event listener's destructor body.
    ListenerEnd,
    /// The list of a source's listeners of a type (made when the third argument is 1).
    List,
    /// A listener appended to such a list.
    Append,
    /// A listener off one type's list.
    Remove,
    /// A listener off all lists of a source.
    Drop,
    /// A script listener.
    ScriptAdd,
    /// A listener off every source.
    Unregister,
    /// The listener's own note of a type cleared: X4's inlined removals end here.
    Forget,
    /// A component's last reference is gone.
    Release,
}

impl Site {
    /// Number of sites.
    pub(super) const COUNT: usize = 16;
    /// All, in page order.
    pub(super) const ALL: [Self; Self::COUNT] = [
        Self::Post,
        Self::Defer,
        Self::DeferCancel,
        Self::Deliver,
        Self::Cancel,
        Self::Unlink,
        Self::SourceEnd,
        Self::ListenerEnd,
        Self::List,
        Self::Append,
        Self::Remove,
        Self::Drop,
        Self::ScriptAdd,
        Self::Unregister,
        Self::Forget,
        Self::Release,
    ];

    /// Its name in rows.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Post => "post",
            Self::Defer => "defer",
            Self::DeferCancel => "defer_cancel",
            Self::Deliver => "deliver",
            Self::Cancel => "cancel",
            Self::Unlink => "unlink",
            Self::SourceEnd => "source_end",
            Self::ListenerEnd => "listener_end",
            Self::List => "list",
            Self::Append => "append",
            Self::Remove => "remove",
            Self::Drop => "drop",
            Self::ScriptAdd => "script_add",
            Self::Unregister => "unregister",
            Self::Forget => "forget",
            Self::Release => "release",
        }
    }
}

/// What is known of one entry: whole instructions without a relative operand are stolen.
struct Spec {
    /// 9.00 entry.
    rva: u32,
    /// Offset of the stolen instructions (9: behind X4's null or self test, which stays in place).
    offset: u32,
    /// Stolen bytes.
    len: usize,
    /// SHA-256 of the entry's first 16 bytes.
    digest: &'static core::ffi::CStr,
}

/// `mov [rsp+8], rbx; mov [rsp+10h], rbp; mov [rsp+18h], rsi`: both destructors begin alike.
const END_DIGEST: &core::ffi::CStr = c"fc65c25030149c1c535a802db8e2c93c9ce78afad90deb7f67f55c762476023e";

/// The entries, in `Site` order.
const SPECS: [Spec; Site::COUNT] = [
    Spec {
        rva: 0x99a3f0,
        offset: 9,
        len: 5,
        digest: c"3f223922dae560834e6d8f9f3e0ba2dffd947442e7cfcda5ca7c438aa0136e31",
    },
    Spec {
        rva: 0x99a720,
        offset: 0,
        len: 5,
        digest: c"629e9c3f0e9fb642c395d0383b2dc974a06c2315bc6d19262f5987f09cb2924b",
    },
    Spec {
        rva: 0x99aa90,
        offset: 0,
        len: 5,
        digest: c"6ea8ff4f9ab9761922d5a370962b6431ed5aeacb6617fabef200da98e9978a8b",
    },
    Spec {
        rva: 0x99c470,
        offset: 0,
        len: 5,
        digest: c"b16240ea2149509856062f75a36f98562715d3fd0dfe39db8d6f57d86dbd6896",
    },
    Spec {
        rva: 0x99a870,
        offset: 0,
        len: 6,
        digest: c"09f79a145b70d98348600dd2f478890e9071347f51f9e9733358b2853dfe452f",
    },
    Spec {
        rva: 0x99a810,
        offset: 0,
        len: 6,
        digest: c"96118ee731e23e1a4c79f7cada2343a1cc08b0250946a05d76a97597ba504943",
    },
    Spec { rva: 0x998da0, offset: 0, len: 5, digest: END_DIGEST },
    Spec { rva: 0x9985a0, offset: 0, len: 5, digest: END_DIGEST },
    Spec {
        rva: 0x999ae0,
        offset: 0,
        len: 5,
        digest: c"6959b162e68769abd556aa823a7192284a6e2331b82e02b21314de5dc8ca5cc4",
    },
    Spec {
        rva: 0x999120,
        offset: 0,
        len: 5,
        digest: c"999613a54058636650275cfbe2cd0186abc9b7d10342bd8b34c55353a4c1441a",
    },
    Spec {
        rva: 0x999fb0,
        offset: 9,
        len: 5,
        digest: c"7c0359ff8e244015b3473d2c54c062b65558aea636550799e82f29ff13146b26",
    },
    Spec {
        rva: 0x999ef0,
        offset: 9,
        len: 7,
        digest: c"4333fb791fa10e3175c8b54d7a123e0e583991884e6a03c85dcfe3daa652a56e",
    },
    Spec {
        rva: 0xc9d0e0,
        offset: 9,
        len: 5,
        digest: c"83ec7c9244eb95ab59dafd4816336cda1f79b9095791d14612b95c422e2681fa",
    },
    Spec {
        rva: 0x998b20,
        offset: 0,
        len: 6,
        digest: c"493674b4fce18e62301e2d99cfe45c09d4c242ee475664b78aec959a49e60de1",
    },
    Spec {
        rva: 0x998970,
        offset: 9,
        len: 5,
        digest: c"dfa05c2283955807c089794f43937a1e9f63038782826b75de348a351e79a39a",
    },
    Spec {
        rva: 0x3d2e70,
        offset: 0,
        len: 5,
        digest: c"e83d15388f5f71ff5c0995d50c753902e03e272b3240210e2708dff37d120657",
    },
];

/// A jump to a wrapper and a trampoline per site.
type Page = CodePage<4096>;
/// Stolen or written bytes.
type Head = [u8; 8];
/// Spacing of the sites on the page.
const STRIDE: u32 = 64;
/// Distance from the wrapper's jump to the trampoline.
const BACK: u32 = 16;

/// One prepared site.
#[derive(Clone, Copy)]
struct Prepared {
    /// 9.00 address of the stolen instructions.
    rva: u32,
    /// Where they are in the running image.
    at: Address,
    /// Stolen bytes.
    len: usize,
    /// X4's bytes.
    original: Head,
    /// Our jump, `int3` behind it.
    jump: Head,
}

/// The page and what it leads to.
#[derive(Clone, Copy)]
struct Hooks {
    /// Near PostEvent; never rewritten once a call can reach it.
    page: Page,
    /// In `Site` order.
    sites: [Prepared; Site::COUNT],
}

/// Prepared once.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// `HOOKS` is there for any thread: `overlaps` and `unpatch_copy` ask this first.
static PREPARED: AtomicBool = AtomicBool::new(false);
/// One bit per site whose jump is in place.
static INSTALLED: AtomicU32 = AtomicU32::new(0);

/// Listener lists made for scopes: X4's callers get one of these instead of the source's own list.
const LISTS: usize = 8;
/// Listeners a scope's list copies (game e2: 1 list in 23 had more than 64).
const LISTENERS: usize = 1024;

/// What X4 keeps per listener type: the type, then a vector (begin, end, capacity) and a tree of keyed listeners.
#[repr(C)]
struct List {
    /// The type.
    event_type: AtomicU64,
    /// Begin, end, end of the storage.
    vector: [AtomicU64; 3],
    /// Keyed listeners.
    keyed: AtomicU64,
}

/// A scope's list with its storage.
#[repr(C, align(16))]
struct Copied {
    /// What X4 sees.
    list: List,
    /// The listeners.
    listeners: [AtomicU64; LISTENERS],
}

/// Each scope's lists, reused in turn (X4 uses a list at once and keeps no pointer to it).
static COPIES: [[Copied; LISTS]; queue::SLOTS] = [const {
    [const {
        Copied {
            list: List {
                event_type: AtomicU64::new(0),
                vector: [const { AtomicU64::new(0) }; 3],
                keyed: AtomicU64::new(0),
            },
            listeners: [const { AtomicU64::new(0) }; LISTENERS],
        }
    }; LISTS]
}; queue::SLOTS];
/// The next list of each scope.
static TURN: [AtomicU32; queue::SLOTS] = [const { AtomicU32::new(0) }; queue::SLOTS];

/// Calls of the main thread and others that took the lock because a scope was open.
static LOCKED: AtomicU64 = AtomicU64::new(0);
/// Deliveries made by a scope (must stay 0: its posts are queued).
static DELIVERED: AtomicU64 = AtomicU64::new(0);
/// Lists handed to scopes.
static LISTED: AtomicU64 = AtomicU64::new(0);
/// Lists with more listeners than a copy holds: the scope read X4's own (must stay 0).
static LONG: AtomicU64 = AtomicU64::new(0);
/// Flushes a scope asked for and did not get.
static FLUSH_HELD: AtomicU64 = AtomicU64::new(0);
/// Listeners / sources destroyed by a scope, unregistered under the lock with the MoveWorker's identity.
static ENDED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Of them, those X4 itself would have left in its lists (they still had registrations or pending events).
static WOULD_LEAK: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Sources with events waiting destroyed by a scope.
static SCHEDULED: AtomicU64 = AtomicU64::new(0);
/// The same off the main thread outside every scope: X4 left them behind (the crash class; nothing of ours).
static LEAKED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Sources destroyed on the main thread with events pending, and those whose schedule entry was not where X4
/// looks for it (key drift: the entry stays behind).
static MAIN_ENDED: AtomicU64 = AtomicU64::new(0);
/// Key drift found there.
static DRIFTED: AtomicU64 = AtomicU64::new(0);

/// X4's running thread object in its per-thread block; its destructors compare it with the MoveWorker's.
const THREAD: usize = 0x320;
/// The MoveWorker's thread object inside it.
const WORKER_THREAD: usize = 0x18;
/// A listener's list of sources it is registered with.
const REGISTRATIONS: usize = 0x10;
/// A source's own queue.
const PENDING: usize = 0x20;
/// A source's listener lists.
const LISTS_OF_SOURCE: usize = 0x28;

/// The wrapper jump of site `i` for an instruction at `at`, padded with `int3`.
fn jump(at: Address, page: Page, i: usize, len: usize, original: &Head) -> Option<Head> {
    let rel = patch::rel32(at, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut head = *original;
    head[..5].copy_from_slice(&patch::jump_bytes(rel));
    head[5..len].fill(0xcc);
    Some(head)
}

/// Check every entry and build the page; None = this build or another owner refuses.
fn prepare() -> Option<Hooks> {
    if !image::mapped(FLUSH_COMMAND_QUEUE.rva) || !image::mapped(MOVE_WORKER.rva) {
        return None;
    }
    let mut originals = [[0u8; 8]; Site::COUNT];
    for (original, spec) in originals.iter_mut().zip(&SPECS) {
        if !image::mapped(spec.rva) || image::address(spec.rva).value() & 15 != 0 {
            return None;
        }
        let bytes = image::address(spec.rva).read::<[u8; 16]>()?;
        if !mem::hash_ok(&bytes, spec.digest) {
            return None;
        }
        let from = spec.offset as usize;
        original[..spec.len].copy_from_slice(bytes.get(from..from + spec.len)?);
    }
    let at = |i: usize| image::address(SPECS[i].rva).offset(SPECS[i].offset as usize);
    let page = Page::near(&POST_EVENT, |page| {
        (0..Site::COUNT).all(|i| jump(at(i), page, i, SPECS[i].len, &originals[i]).is_some())
    })?;
    let mut sites =
        [Prepared { rva: 0, at: Address::NULL, len: 0, original: [0; 8], jump: [0; 8] }; Site::COUNT];
    for (i, site) in sites.iter_mut().enumerate() {
        let spec = &SPECS[i];
        let jump = jump(at(i), page, i, spec.len, &originals[i])?;
        *site =
            Prepared { rva: spec.rva + spec.offset, at: at(i), len: spec.len, original: originals[i], jump };
    }
    let written = page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let offset = i as u32 * STRIDE;
            w.jump(offset, wrapper(Site::ALL[i]))
                && w.trampoline(offset + BACK, &site.original[..site.len], at(i).offset(site.len))
        })
    });
    written.then_some(Hooks { page, sites })
}

/// Exchange one site's bytes; a site that does not hold what we expect is refused.
fn exchange(site: Prepared, bit: u32, install: bool) -> bool {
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

/// Every site back.
fn remove_all(hooks: Hooks) -> bool {
    hooks.sites.iter().enumerate().rev().fold(true, |ok, (i, site)| exchange(*site, 1 << i, false) && ok)
}

/// All sites or none (main thread, nothing of ours in flight).
pub(super) fn install() -> bool {
    if HOOKS.get().is_none() {
        HOOKS.set(prepare());
    }
    let Some(hooks) = HOOKS.get() else { return false };
    PREPARED.store(true, Release);
    let Some(frozen) = patch::freeze() else { return false };
    let ok = hooks.sites.iter().enumerate().all(|(i, site)| exchange(*site, 1 << i, true));
    if !ok {
        remove_all(hooks);
    }
    frozen.thaw();
    ok
}

/// Every site back. True when none is left.
pub(super) fn restore() -> bool {
    if INSTALLED.load(Acquire) == 0 {
        return true;
    }
    let Some(hooks) = HOOKS.get() else { return false };
    let Some(frozen) = patch::freeze() else { return false };
    let ok = remove_all(hooks);
    frozen.thaw();
    ok
}

/// The sites in place, one bit each.
pub(super) fn installed() -> u32 {
    INSTALLED.load(Relaxed)
}

/// The site's raw bytes are exactly our jump.
fn holds_jump(site: &Prepared) -> bool {
    site.at.load_plain::<Head>()[..site.len] == site.jump[..site.len]
}

/// The bytes of `site` inside `[source, source + bytes)`: the first one's place in the site, the first one's place
/// in the range, their number.
fn shared(site: &Prepared, source: Address, bytes: usize) -> Option<(usize, usize, usize)> {
    let (at, from) = (site.at.value(), source.value());
    let lo = at.max(from);
    let hi = at.saturating_add(site.len).min(from.saturating_add(bytes));
    (lo < hi).then(|| (lo - at, lo - from, hi - lo))
}

/// One of our jumps stands inside `[source, source + bytes)`. For `core::gate::originals_restore`: a pin of a
/// function we enter reads X4's own bytes there (0.29.1's candidates: `pilot_death` found our jump under its pins of
/// PostEvent and PostEventDeferred and left MD's events of players 2..N off).
pub fn overlaps(source: Address, bytes: usize) -> bool {
    PREPARED.load(Acquire)
        && HOOKS.get().is_some_and(|hooks| {
            hooks.sites.iter().any(|site| shared(site, source, bytes).is_some() && holds_jump(site))
        })
}

/// Our jumps undone in `copy`, the bytes read at `source`. Only the exact bytes of our jump: a write of anybody else
/// stays visible.
pub fn unpatch_copy(source: Address, copy: &mut [u8]) {
    if !PREPARED.load(Acquire) {
        return;
    }
    let Some(hooks) = HOOKS.get() else { return };
    for site in &hooks.sites {
        let Some((from, to, len)) = shared(site, source, copy.len()) else { continue };
        if copy[to..to + len] == site.jump[from..from + len] {
            copy[to..to + len].copy_from_slice(&site.original[from..from + len]);
        }
    }
}

/// The image test (a private copy of X4's image): `on` puts every site in, else every site back. 0 when all holds,
/// else the number of the first thing that did not.
pub fn image_test(on: bool) -> u32 {
    if on {
        if INSTALLED.load(Acquire) != 0 || HOOKS.get().is_some() {
            return 1;
        }
        if !install() {
            return 2;
        }
        let hooks = HOOKS.get().expect("pipe_events page");
        for (i, site) in hooks.sites.iter().enumerate() {
            if !holds_jump(site) || !overlaps(site.at, 1) || overlaps(site.at.offset(site.len), 1) {
                return 10 + i as u32;
            }
            let mut copy = site.at.load_plain::<Head>();
            unpatch_copy(site.at, &mut copy);
            if copy[..site.len] != site.original[..site.len] {
                return 30 + i as u32;
            }
        }
        return 0;
    }
    let Some(hooks) = HOOKS.get() else { return 3 };
    let back = restore()
        && hooks.sites.iter().all(|site| {
            site.at.load_plain::<Head>()[..site.len] == site.original[..site.len]
                && !overlaps(site.at, site.len)
        });
    PREPARED.store(false, Release);
    HOOKS.set(None);
    hooks.page.free();
    if back { 0 } else { 4 }
}

/// X4's own routine behind a site.
pub(super) fn original<F: CFn>(site: Site) -> F {
    let hooks = HOOKS.get().expect("pipe_events page");
    let at = hooks.page.address_at(site as u32 * STRIDE + BACK);
    at.and_then(Address::as_c_fn::<F>).expect("pipe_events trampoline")
}

/// X4 applies its pending commands now (main thread).
pub(super) fn flush_now() {
    FLUSH_COMMAND_QUEUE.as_c_fn::<Flush>()();
}

/// Asked by the owner of FlushCommandQueue's entry before its own rule. True: done here. A scope never applies
/// X4's pending commands (the main thread does, at its next event call); the MoveWorker does it under the lock.
/// While the path pass is out nobody does (`pass_out`).
pub(crate) fn flush(original: extern "C" fn()) -> bool {
    if super::pass_holds() {
        return true;
    }
    if !super::owns() || !super::contended() {
        return false;
    }
    if queue::mine().is_some() {
        FLUSH_HELD.fetch_add(1, Relaxed);
        return true;
    }
    if !super::on_main() {
        return false;
    }
    super::locked(|| original());
    true
}

/// What a hook does with this call.
enum Route {
    /// It waits in this scope's queue.
    Queue(usize),
    /// It runs now, inside this scope, under the lock.
    Scope,
    /// It runs now; `true`: through the entry form (proof drive 1).
    Direct(bool),
}

/// The caller's route.
fn route(site: Site) -> Route {
    match queue::mine() {
        Some(slot) if super::mode() >= 2 => Route::Queue(slot),
        Some(_) => Route::Scope,
        None => {
            if super::asserting() {
                wrong_thread::site(site);
            }
            Route::Direct(super::drive() == 1 && super::on_main())
        }
    }
}

/// X4's routine, under the lock while a scope is open.
fn plain<T: Copy + Default>(body: impl FnOnce() -> T) -> T {
    if super::contended() {
        LOCKED.fetch_add(1, Relaxed);
    }
    super::locked(body)
}

/// `call` into `slot`'s queue. When that is full, `run` at once and outside the scope: X4's routines then work on X4's
/// own lists, and the calls they make of our entries run through. Inside it they would get a copy of the list, and a
/// removal (it calls the listener's side) would come back here without end.
fn queued(slot: usize, call: &Call, run: impl FnOnce() -> usize) -> usize {
    if queue::record(slot, call) {
        return 0;
    }
    queue::leave();
    guard::finally(|| plain(run), || queue::enter(slot))
}

/// A call that has no answer: queued, passed through the entry form, or run. `call` reads the arguments.
fn hand_over(site: Site, call: impl Fn() -> Call, run: impl Fn() -> usize) -> usize {
    match route(site) {
        Route::Queue(slot) => queued(slot, &call(), run),
        Route::Scope => {
            // Verify: remembered, and X4's call runs as before.
            if let Some(slot) = queue::mine() {
                queue::record(slot, &call());
            }
            plain(run)
        }
        Route::Direct(true) => {
            apply::through(&call());
            0
        }
        Route::Direct(false) => plain(run),
    }
}

/// PostEvent.
extern "C" fn on_post(source: usize, event: usize, time: f64, immediate: u8) -> usize {
    touches::posts(source);
    hand_over(
        Site::Post,
        || Call::new(Kind::Post, source, apply::event_type(event)).event(event, time, immediate != 0),
        || original::<Post>(Site::Post)(source, event, time, immediate),
    )
}

/// PostEventDeferred: thread-safe in X4, but its order would be the threads'.
extern "C" fn on_defer(source: usize, event: usize, time: f64) {
    touches::posts(source);
    let run = || original::<Defer>(Site::Defer)(source, event, time);
    if event == 0 || queue::mine().is_none() {
        // Legal from every thread: never reported.
        return run();
    }
    hand_over(
        Site::Defer,
        || Call::new(Kind::Defer, source, apply::event_type(event)).event(event, time, false),
        || {
            run();
            0
        },
    );
}

/// The deferred cancel, as `on_defer`.
extern "C" fn on_defer_cancel(source: usize, kind: usize, c: usize, d: usize) -> usize {
    touches::cancels(source);
    let run = || original::<Raw>(Site::DeferCancel)(source, kind, c, d);
    if queue::mine().is_none() {
        return run();
    }
    hand_over(Site::DeferCancel, || Call::new(Kind::DeferCancel, source, kind as u32), run)
}

/// DeliverEvent.
extern "C" fn on_deliver(source: usize, event: usize, time: f64) {
    if queue::mine().is_some() {
        DELIVERED.fetch_add(1, Relaxed);
    } else if super::asserting() {
        wrong_thread::site(Site::Deliver);
    }
    if super::ui_out() && queue::mine().is_none() && super::on_main() {
        let kind = apply::event_type(event) as usize;
        ui_delivery::before(plain(|| original::<Raw>(Site::List)(source, kind, 0, 0)));
    }
    plain(|| original::<Deliver>(Site::Deliver)(source, event, time));
}

/// CancelPendingEvents.
extern "C" fn on_cancel(source: usize, kind: usize, time: f64, home: f64) -> usize {
    touches::cancels(source);
    hand_over(
        Site::Cancel,
        || Call { time, ..Call::new(Kind::Cancel, source, kind as u32) },
        || original::<Cancel>(Site::Cancel)(source, kind, time, home),
    )
}

/// A component leaves the schedule.
extern "C" fn on_unlink(source: usize, b: usize, c: usize, d: usize) -> usize {
    touches::cancels(source);
    hand_over(
        Site::Unlink,
        || Call::new(Kind::Unlink, source, 0),
        || original::<Raw>(Site::Unlink)(source, b, c, d),
    )
}

/// A word of a live X4 object.
fn field(object: usize, offset: usize) -> usize {
    Address::new(object).offset(offset).load_plain::<usize>()
}

/// A vector behind a pointer field of a live object holds something.
fn holds(object: usize, offset: usize) -> bool {
    let vector = field(object, offset);
    vector != 0 && field(vector, 0) != field(vector, 8)
}

/// What X4's destructor of a listener (0) or a source (1) has to take out of its lists.
fn registered(object: usize, which: usize) -> bool {
    if which == 0 {
        return holds(object, REGISTRATIONS);
    }
    holds(object, LISTS_OF_SOURCE) || pending(object)
}

/// A source has events waiting, so it is in the schedule.
fn pending(source: usize) -> bool {
    let queue = field(source, PENDING);
    queue != 0 && field(queue, 0x28) != 0
}

/// `body` with the MoveWorker's thread object in this thread's block (that thread waits, or the event lock is held).
pub(crate) fn as_move_worker<R: Default>(body: impl FnOnce() -> R) -> R {
    let block = tls::x4_block();
    let worker = image::load_global(&MOVE_WORKER).value();
    if block.is_null() || worker == 0 {
        return body();
    }
    let place = block.offset(THREAD);
    let own = place.load_plain::<usize>();
    place.store_plain::<usize>(worker + WORKER_THREAD);
    guard::finally(body, || place.store_plain::<usize>(own))
}

/// A listener's or source's destructor body. X4 takes the object out of its lists only when the MoveWorker runs
/// it; on any other thread it leaves them pointing at the freed object.
fn end(site: Site, which: usize, object: usize, run: impl FnOnce() -> usize) -> usize {
    if let Some(slot) = queue::mine() {
        ENDED[which].fetch_add(1, Relaxed);
        if registered(object, which) {
            WOULD_LEAK[which].fetch_add(1, Relaxed);
            // X4's due-event pass collects from the schedule outside our lock: a lane must not end such a source.
            SCHEDULED.fetch_add(u64::from(which == 1 && pending(object)), Relaxed);
        }
        // The body's own calls of our entries must run now: the object is gone at the apply point.
        queue::leave();
        return guard::finally(|| super::locked(|| as_move_worker(run)), || queue::enter(slot));
    }
    if super::on_main() {
        if which == 1 && super::mode() & 1 != 0 && registered(object, 1) {
            MAIN_ENDED.fetch_add(1, Relaxed);
            if !schedule::keyed_as_expected(object) {
                DRIFTED.fetch_add(1, Relaxed);
            }
        }
    } else if registered(object, which) {
        LEAKED[which].fetch_add(1, Relaxed);
        if super::asserting() {
            wrong_thread::site(site);
        }
    }
    plain(run)
}

/// The source's destructor body (it ends in the listener's).
extern "C" fn on_source_end(source: usize, b: usize, c: usize, d: usize) -> usize {
    end(Site::SourceEnd, 1, source, || original::<Raw>(Site::SourceEnd)(source, b, c, d))
}

/// The listener's destructor body.
extern "C" fn on_listener_end(listener: usize, b: usize, c: usize, d: usize) -> usize {
    end(Site::ListenerEnd, 0, listener, || original::<Raw>(Site::ListenerEnd)(listener, b, c, d))
}

/// A list of a scope's own with the listeners of `list` (0: none): X4's callers read it, append to it through
/// `on_append` or take a listener out of it in place, and X4's own list stays as it is.
fn copied(slot: usize, event_type: usize, list: usize) -> usize {
    let turn = TURN[slot].fetch_add(1, Relaxed) as usize % LISTS;
    let copy = &COPIES[slot][turn];
    let mut count = 0;
    if list != 0 {
        let (begin, end) = (field(list, 8), field(list, 0x10));
        count = end.saturating_sub(begin) / 8;
        if count > LISTENERS {
            LONG.fetch_add(1, Relaxed);
            return list;
        }
        for (i, listener) in copy.listeners[..count].iter().enumerate() {
            listener.store(field(begin, i * 8) as u64, Relaxed);
        }
        copy.list.keyed.store(field(list, 0x20) as u64, Relaxed);
    } else {
        copy.list.keyed.store(0, Relaxed);
    }
    copy.list.event_type.store(event_type as u32 as u64, Relaxed);
    let begin = copy.listeners.as_ptr() as u64;
    copy.list.vector[0].store(begin, Relaxed);
    copy.list.vector[1].store(begin + count as u64 * 8, Relaxed);
    copy.list.vector[2].store(begin + LISTENERS as u64 * 8, Relaxed);
    LISTED.fetch_add(1, Relaxed);
    core::ptr::from_ref(&copy.list) as usize
}

/// The listeners of a type. A scope never makes a list in X4's table and never gets a pointer into it.
extern "C" fn on_list(source: usize, kind: usize, make: usize, d: usize) -> usize {
    let list = original::<Raw>(Site::List);
    if let Some(slot) = queue::mine()
        && super::mode() >= 2
    {
        return super::locked(|| {
            let found = list(source, kind, 0, d);
            if found == 0 && make & 0xff == 0 { 0 } else { copied(slot, kind, found) }
        });
    }
    if make & 0xff != 0 && super::asserting() && queue::mine().is_none() {
        wrong_thread::site(Site::List);
    }
    plain(|| list(source, kind, make, d))
}

/// A listener appended to a list from `on_list`. With a full queue `list` is still the scope's copy, so the source's own
/// is asked for: an append to the copy tells the listener of a registration no source knows. X4's "off every source"
/// (0x998b20) never ends on such an entry, and the listener's end reads the source after it has gone.
extern "C" fn on_append(list: usize, source: usize, listener: usize, d: usize) -> usize {
    let append = || original::<Raw>(Site::Append)(list, source, listener, d);
    if matches!(route(Site::Append), Route::Direct(_)) {
        // The list is X4's own: a second lookup would change nothing.
        return plain(append);
    }
    let event_type = Address::new(list).load_plain::<u32>();
    hand_over(
        Site::Append,
        || Call::new(Kind::Add, source, event_type).listener(listener),
        || apply::add(source, event_type as usize, listener),
    )
}

/// A listener off one type's list.
extern "C" fn on_remove(source: usize, listener: usize, kind: usize, d: usize) -> usize {
    hand_over(
        Site::Remove,
        || Call::new(Kind::Remove, source, kind as u32).listener(listener),
        || original::<Raw>(Site::Remove)(source, listener, kind, d),
    )
}

/// A listener off all lists of a source.
extern "C" fn on_drop(source: usize, listener: usize, c: usize, d: usize) -> usize {
    hand_over(
        Site::Drop,
        || Call::new(Kind::Drop, source, 0).listener(listener),
        || original::<Raw>(Site::Drop)(source, listener, c, d),
    )
}

/// A script listener.
extern "C" fn on_script_add(source: usize, listener: usize, kind: usize, d: usize) -> usize {
    hand_over(
        Site::ScriptAdd,
        || Call::new(Kind::ScriptAdd, source, kind as u32).listener(listener),
        || original::<Raw>(Site::ScriptAdd)(source, listener, kind, d),
    )
}

/// A listener off every source.
extern "C" fn on_unregister(listener: usize, b: usize, c: usize, d: usize) -> usize {
    hand_over(
        Site::Unregister,
        || Call::new(Kind::Unregister, listener, 0),
        || original::<Raw>(Site::Unregister)(listener, b, c, d),
    )
}

/// X4's inlined removal of a type: it takes the listener out of the list it got (a scope's: the copy) and calls
/// this for the listener's side. In a scope the whole removal is queued, or with a full queue done at once: the
/// listener's side alone would leave the listener in the source's list for good.
extern "C" fn on_forget(listener: usize, source: usize, kind: usize, d: usize) -> usize {
    let run = || original::<Raw>(Site::Forget)(listener, source, kind, d);
    if matches!(route(Site::Forget), Route::Direct(_)) {
        return plain(run);
    }
    let whole = || {
        if super::mode() < 2 { run() } else { original::<Raw>(Site::Remove)(source, listener, kind, 0) }
    };
    hand_over(Site::Forget, || Call::new(Kind::Remove, source, kind as u32).listener(listener), whole)
}

/// A component's last reference is gone: X4 takes its ID back and lists it for destruction, both in the
/// threads' order. A scope's releases wait for the apply point. The object cannot come back: X4 marked it dead.
extern "C" fn on_release(interface: usize, b: usize, c: usize, d: usize) -> usize {
    let run = || original::<Raw>(Site::Release)(interface, b, c, d);
    if queue::mine().is_none() {
        // Legal from every thread: never reported.
        return run();
    }
    if super::mode() == 1 {
        return run();
    }
    hand_over(Site::Release, || Call::new(Kind::Release, interface, 0), run)
}

/// The wrapper of a site.
fn wrapper(site: Site) -> Code {
    match site {
        Site::Post => Code::of::<Post>(on_post),
        Site::Defer => Code::of::<Defer>(on_defer),
        Site::DeferCancel => Code::of::<Raw>(on_defer_cancel),
        Site::Deliver => Code::of::<Deliver>(on_deliver),
        Site::Cancel => Code::of::<Cancel>(on_cancel),
        Site::Unlink => Code::of::<Raw>(on_unlink),
        Site::SourceEnd => Code::of::<Raw>(on_source_end),
        Site::ListenerEnd => Code::of::<Raw>(on_listener_end),
        Site::List => Code::of::<Raw>(on_list),
        Site::Append => Code::of::<Raw>(on_append),
        Site::Remove => Code::of::<Raw>(on_remove),
        Site::Drop => Code::of::<Raw>(on_drop),
        Site::ScriptAdd => Code::of::<Raw>(on_script_add),
        Site::Unregister => Code::of::<Raw>(on_unregister),
        Site::Forget => Code::of::<Raw>(on_forget),
        Site::Release => Code::of::<Raw>(on_release),
    }
}

/// Counters.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("pev_locked", LOCKED.load(Relaxed));
    row.u64("pev_delivered", DELIVERED.load(Relaxed));
    row.u64("pev_lists", LISTED.load(Relaxed));
    row.u64("pev_long", LONG.load(Relaxed));
    row.u64("pev_flush_held", FLUSH_HELD.load(Relaxed));
    for (which, names) in [
        ["pev_end_listener", "pev_end_listener_saved", "pev_end_listener_leaked"],
        ["pev_end_source", "pev_end_source_saved", "pev_end_source_leaked"],
    ]
    .iter()
    .enumerate()
    {
        for (name, count) in names.iter().zip([&ENDED[which], &WOULD_LEAK[which], &LEAKED[which]]) {
            row.u64(name, count.load(Relaxed));
        }
    }
    row.u64("pev_end_scheduled", SCHEDULED.load(Relaxed));
    row.u64("pev_main_end", MAIN_ENDED.load(Relaxed));
    row.u64("pev_drift", DRIFTED.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A range takes exactly its part of a site, from either side.
    #[test]
    fn a_range_shares_its_part_of_a_site() {
        let site =
            Prepared { rva: 0x1000, at: Address::new(0x14_1000), len: 5, original: [0; 8], jump: [0; 8] };
        let part = |from: usize, bytes| shared(&site, Address::new(from), bytes);
        assert_eq!(part(0x14_0ff0, 0x327), Some((0, 0x10, 5)));
        assert_eq!(part(0x14_1003, 8), Some((3, 0, 2)));
        assert_eq!(part(0x14_0ffe, 4), Some((0, 2, 2)));
        assert_eq!(part(0x14_0ff0, 0x10), None);
        assert_eq!(part(0x14_1005, 4), None);
        assert_eq!(part(0x14_1000, 0), None);
    }

    /// Page order is `Site` order; every stolen run lies in its entry's first 16 bytes and takes the jump.
    #[test]
    fn specs_fit_one_block() {
        for (i, site) in Site::ALL.into_iter().enumerate() {
            assert_eq!(site as usize, i);
            let spec = &SPECS[i];
            assert_eq!(spec.rva & 15, 0, "{}", site.name());
            assert!((5..=8).contains(&spec.len) && spec.offset as usize + spec.len <= 16, "{}", site.name());
            assert_eq!(spec.digest.to_bytes().len(), 64);
        }
        assert!(Site::COUNT as u32 * STRIDE <= 4096);
        assert_eq!(SPECS[Site::Post as usize].rva, POST_EVENT.rva);
    }

    /// X4 reads a list's type at 0, its vector at 8 and 0x10, its keyed listeners at 0x20.
    #[test]
    fn a_copied_list_looks_like_x4s() {
        let at = copied(3, 0x1da, 0);
        assert_eq!(Address::new(at).load_plain::<u32>(), 0x1da);
        assert_eq!(field(at, 8), field(at, 0x10));
        assert_eq!(field(at, 0x18) - field(at, 8), LISTENERS * 8);
        assert_eq!(field(at, 0x20), 0);
        let source = [7usize, 9, 11];
        let begin = source.as_ptr() as usize;
        let list = [0x20usize, begin, begin + 24, begin + 24, 0];
        let at = copied(3, 0x20, list.as_ptr() as usize);
        let begin = field(at, 8);
        assert_eq!((field(at, 0x10) - begin) / 8, 3);
        assert_eq!([field(begin, 0), field(begin, 8), field(begin, 16)], source);
    }
}
