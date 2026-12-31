//! The one owner of the galaxy's Move entry (the root of the serial walk that moves every zone's objects, once a step
//! on the MoveWorker). Two lanes meet here: fight-move registers a walker (its threaded walk in place of X4's), and
//! fight-guns a pair around it (weapons and bullets are listed in the walk and worked off after it). Neither swaps the
//! entry itself, neither needs the other: without a walker X4's own walk runs inside the pair, without a pair the
//! walker runs alone. Off (nothing registered) the entry is X4's.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::{component, galaxy, positional};
use x4::{Address, Cell, Row, gate, guard, image, patch};

use super::fight_move;

/// X4's Move of a component (the galaxy's entry holds Positional::Move).
pub(crate) type Move = extern "C" fn(Opaque);
/// A walk in place of X4's: the galaxy and X4's own Move. It returns when every helper of it has ended.
pub(crate) type Walker = fn(Opaque, Move);

/// The registered walk (none: X4's).
static WALKER: Cell<Option<Walker>> = Cell::new(None);
/// The pair around the walk.
type Pair = (fn(), fn());
/// Called on the frame thread before / after the walk (after: every helper of the walk has ended).
static AROUND: Cell<Option<Pair>> = Cell::new(None);
/// 1 while our hook is in the entry.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// 1 while the frame thread is inside the walk.
static INSIDE: AtomicU32 = AtomicU32::new(0);
/// Walks run through the hook.
static WALKS: AtomicU64 = AtomicU64::new(0);
/// Installs refused: the entry held something else.
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// The galaxy's Move entry in the running build.
fn entry() -> Address {
    image::address(galaxy::global::VTABLE.rva).offset(component::slot::MOVE.offset())
}

/// Our hook's address.
fn hook() -> Address {
    Address::new(galaxy_move as *const () as usize)
}

/// Frame thread, between two steps: take the entry from X4's Positional::Move. True: ours (now or before).
fn install() -> bool {
    if INSTALLED.load(Acquire) != 0 {
        return true;
    }
    if !patch::swap_entry(entry(), positional::function::MOVE.entry(), hook()) {
        REFUSED.fetch_add(1, Relaxed);
        return false;
    }
    INSTALLED.store(1, Release);
    true
}

/// Register (or, with None, take back) the walk in place of X4's. Frame thread, outside the walk.
#[allow(dead_code)] // fight-move's lane calls it
pub(crate) fn set_walker(walker: Option<Walker>) -> bool {
    if INSIDE.load(Relaxed) != 0 || (walker.is_some() && !install()) {
        return false;
    }
    WALKER.set(walker);
    true
}

/// Register (or, with None, take back) the pair around the walk. Frame thread, outside the walk.
pub(crate) fn set_around(pair: Option<Pair>) -> bool {
    if INSIDE.load(Relaxed) != 0 || (pair.is_some() && !install()) {
        return false;
    }
    AROUND.set(pair);
    true
}

/// The galaxy's Move: before, the walk, after. Anything but the admitted step's outermost call is X4's alone.
extern "C" fn galaxy_move(this: Opaque) {
    let original = positional::function::MOVE.as_c_fn::<Move>();
    if !gate::active() || gate::boot_phase() != 3 || !gate::on_frame_thread() || INSIDE.swap(1, Relaxed) != 0
    {
        return original(this);
    }
    WALKS.fetch_add(1, Relaxed);
    guard::finally(
        || {
            let around = AROUND.get();
            if let Some((before, _)) = around {
                before();
            }
            match WALKER.get() {
                Some(walker) => walker(this, original),
                None => original(this),
            }
            if let Some((_, after)) = around {
                after();
            }
            fight_move::bullets::run();
        },
        || INSIDE.store(0, Relaxed),
    );
}

/// The gate's stop: X4's word back when it is still ours.
pub(crate) fn restore() -> bool {
    if INSTALLED.load(Acquire) == 0 {
        return true;
    }
    if !patch::swap_entry(entry(), hook(), positional::function::MOVE.entry()) {
        return false;
    }
    INSTALLED.store(0, Release);
    WALKER.set(None);
    AROUND.set(None);
    true
}

/// Whether the step's walk runs (its helpers may ask too: they end before it does).
#[inline]
pub(crate) fn inside() -> bool {
    INSIDE.load(Relaxed) != 0
}

/// Fields wr_* (nothing while the entry was never asked for).
pub(crate) fn fields(row: &mut Row<'_>) {
    if INSTALLED.load(Relaxed) == 0 && REFUSED.load(Relaxed) == 0 {
        return;
    }
    row.u64("wr_walks", WALKS.load(Relaxed));
    row.u64("wr_walker", u64::from(WALKER.get().is_some()));
    row.u64("wr_around", u64::from(AROUND.get().is_some()));
    row.u64("wr_refused", REFUSED.load(Relaxed));
}
