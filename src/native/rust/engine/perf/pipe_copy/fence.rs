//! Dead components: X4 takes a destroyed component out of its registry at once and frees its memory at one place a step,
//! the drain UniverseFrameUpdate calls after movement, events and scripts and before physics and the pose publish.
//! A helper that reads component memory has to be out before that call. Nothing of X4's order changes: with nothing
//! waiting there, or nobody reading, the call goes on at once.
use core::sync::atomic::{
    AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, image};

use super::{scene, wall};

/// UniverseFrameUpdate's call of the drain.
static DRAIN: Fact = Fact::new(0x9f_e422, &[], None, 0x98_ada0, SiteKind::Call, 0);
/// The drain's loads of the dead components waiting: `mov rsi,[list]` (a node: next, previous, the component),
/// `mov rbx,[their count]`.
const WAITING: [(u32, [u8; 3]); 2] = [(0x98_adf5, [0x48, 0x8b, 0x35]), (0x98_ae08, [0x48, 0x8b, 0x1d])];
/// Where the two lie, found by `install`.
static WAITING_AT: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// A node's component.
const COMPONENT: usize = 0x10;

/// The drain.
type Drain = extern "C" fn() -> usize;

/// Our call site.
static SITE: Site = Site::new();
/// The jump to our function; kept across sessions.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// The driver's wait for its job (`extern "C" fn()`), 0 none.
static JOIN: AtomicUsize = AtomicUsize::new(0);

/// Drains with dead components waiting.
pub(super) static DRAINS: AtomicU64 = AtomicU64::new(0);
/// Components they freed.
pub(super) static FREED: AtomicU64 = AtomicU64::new(0);
/// Drains that found a job or a reader at work.
pub(super) static BESIDE: AtomicU64 = AtomicU64::new(0);
/// Drains that had to join the job: the player's own ship or room was among the dead.
pub(super) static JOINS: AtomicU64 = AtomicU64::new(0);
/// Time waited for readers.
pub(super) static WAIT_NS: AtomicU64 = AtomicU64::new(0);

/// The driver's wait: called on the main thread inside `wall::lend`, once more after the job ended is harmless.
pub(crate) fn join_with(join: extern "C" fn()) {
    JOIN.store(Code::of(join).address().value(), Release);
}

/// The player is inside one of the dead components (the only component memory a job reads by itself: the scene pass
/// walks from the player to the room).
fn holds_player(first: Address, count: u64) -> bool {
    let player = scene::player_parent();
    let mut node = first;
    (0..count).any(|_| {
        node = node.load_plain::<Address>();
        let dead = node.offset(COMPONENT).load_plain::<Address>();
        scene::parents(player).any(|at| at == dead)
    })
}

/// The main thread needs what the running job holds: the job ends first, the world lent to it.
pub(super) fn join() {
    if let Some(join) = Address::new(JOIN.load(Acquire)).as_c_fn::<extern "C" fn()>() {
        wall::lend(|| join());
    }
}

/// X4 frees its dead components.
extern "C" fn drain() -> usize {
    let count = Address::new(WAITING_AT[1].load(Relaxed)).load_plain::<u64>();
    if count != 0 {
        DRAINS.fetch_add(1, Relaxed);
        FREED.fetch_add(count, Relaxed);
        let waited = wall::readers_out();
        WAIT_NS.fetch_add(waited, Relaxed);
        let busy = wall::busy();
        BESIDE.fetch_add(u64::from(busy || waited != 0), Relaxed);
        if busy && holds_player(Address::new(WAITING_AT[0].load(Relaxed)).load_plain::<Address>(), count) {
            JOINS.fetch_add(1, Relaxed);
            join();
        }
    }
    image::address(DRAIN.target).as_c_fn::<Drain>().map_or(0, |run| run())
}

/// The call is ours.
pub(super) fn install() -> bool {
    for (place, load) in WAITING_AT.iter().zip(WAITING) {
        let Some(at) = scene::global(load) else { return false };
        place.store(at.value(), Relaxed);
    }
    scene::take_call(&SITE, &STUB, &DRAIN, Code::of(drain as Drain))
}

/// X4's call back.
pub(super) fn restore() -> bool {
    !SITE.installed() || SITE.restore()
}
