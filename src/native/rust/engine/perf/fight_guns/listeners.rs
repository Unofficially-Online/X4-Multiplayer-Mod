//! Listener removals held back on the workers. A gun with several targets forgets the dead and the escaped ones while it
//! aims and stops listening to them; many guns listen to the same ship, so the removal in the ship's table waits for
//! the main thread. The ship is held (X4's own counted handle) until then: the gun lets go of it at once.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::component;
use x4::{Address, Cell, Row};

use super::guns::game;
use super::x4_needs as n;

/// X4's RemoveListener(source, listener, event).
pub(super) type Remove = extern "C" fn(usize, usize, u32);

/// Removals a step can hold back.
const CAP: usize = 65536;

/// One removal.
#[derive(Clone, Copy)]
struct Removal {
    /// The gun (its place in the step's order), and which entry of the list this is: a gun's own order.
    by: (u32, u32),
    /// What the gun listened to, held.
    source: usize,
    /// Its controller.
    listener: usize,
    /// The event.
    event: u32,
}

/// The step's removals.
static LIST: Cell<[Removal; CAP]> =
    Cell::new([Removal { by: (0, 0), source: 0, listener: 0, event: 0 }; CAP]);
/// How many.
static COUNT: AtomicU32 = AtomicU32::new(0);
/// Past CAP: one worker at a time in X4's function (what is left of a table does not depend on the order).
static ALONE: AtomicU32 = AtomicU32::new(0);
/// Removals given on the main thread, and past CAP.
static GIVEN: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// One reference more, as X4 takes it.
fn hold(source: Address) {
    source.offset(component::REFERENCE_STATE).compare_exchange_i32(1, 2);
    source.offset(component::REFERENCE_COUNT).increment_i32();
}

/// One reference less, as X4 drops it: the last one of a dead component frees it.
fn release(source: Address) {
    if source.offset(component::REFERENCE_COUNT).decrement_i32() == 0
        && source.offset(component::REFERENCE_STATE).compare_exchange_i32(2, 3) == 2
    {
        let counted = source.offset(n::COUNTED);
        let last = counted.load_plain::<Address>().load_plain::<Address>();
        last.as_c_fn::<extern "C" fn(usize)>().expect("OnLastRelease")(counted.value());
    }
}

/// A worker's gun `i` stops listening.
pub(super) fn hold_back(i: usize, source: usize, listener: usize, event: u32) {
    let k = COUNT.fetch_add(1, Relaxed);
    if k as usize >= CAP {
        while ALONE.swap(1, Acquire) != 0 {
            core::hint::spin_loop();
        }
        game::<Remove>(n::REMOVE_LISTENER)(source, listener, event);
        ALONE.store(0, Release);
        return;
    }
    hold(Address::new(source));
    LIST.set_at(k as usize, Removal { by: (i as u32, k), source, listener, event });
}

/// Main thread, the workers done: every removal, in the guns' order.
pub(super) fn give() {
    let count = COUNT.swap(0, Acquire) as usize;
    if count == 0 {
        return;
    }
    let kept = count.min(CAP);
    LIST.with_mut(|list| list[..kept].sort_unstable_by_key(|removal| removal.by));
    for k in 0..kept {
        let Removal { source, listener, event, .. } = LIST.at(k);
        game::<Remove>(n::REMOVE_LISTENER)(source, listener, event);
        release(Address::new(source));
    }
    GIVEN[0].fetch_add(kept as u64, Relaxed);
    GIVEN[1].fetch_add((count - kept) as u64, Relaxed);
}

/// Fields fg_unlisten*.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("fg_unlisten", GIVEN[0].load(Relaxed));
    row.u64("fg_unlisten_full", GIVEN[1].load(Relaxed));
}
