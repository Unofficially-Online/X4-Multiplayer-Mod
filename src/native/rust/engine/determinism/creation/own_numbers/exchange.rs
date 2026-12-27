//! The offers of a page 'Exchange wares', beside those of the applies. X4 keeps the offers' numbers and the pair they are
//! for in five words of the player's object; a page's question finds its own five there.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::{Address, Cell, guard, os};

/// The first number, the end of them, the end of their room, and the two ships.
type Words = [usize; 5];
/// Where they stand in the player's object.
pub(super) const WORDS: usize = 0x8a5f8;

/// The pages' words, while no page asks.
static PAGES: Cell<Words> = Cell::new([0; 5]);
/// The thread in which a page asks now; 0: none.
static ASKING: AtomicU32 = AtomicU32::new(0);

/// This thread makes a page's offers.
pub(super) fn is_open() -> bool {
    let asking = ASKING.load(Relaxed);
    asking != 0 && asking == os::thread_id()
}

/// Run X4's function with the pages' words at `at`; the applies' are back afterwards, also when it throws.
pub(super) fn with_pages<R: Default>(at: Address, run: impl FnOnce() -> R) -> R {
    let applies = at.load_plain::<Words>();
    at.store_plain::<Words>(PAGES.get());
    ASKING.store(os::thread_id(), Relaxed);
    guard::finally(run, || {
        ASKING.store(0, Relaxed);
        PAGES.set(at.load_plain::<Words>());
        at.store_plain::<Words>(applies);
    })
}

/// The numbers of the pages' offers. None while a page asks: they are on their way.
pub(super) fn offers() -> impl Iterator<Item = u64> {
    let [first, end, ..] = PAGES.get();
    let count = if ASKING.load(Relaxed) == 0 { end.saturating_sub(first) / 8 } else { 0 };
    (0..count).map(move |i| Address::new(first + i * 8).load_plain::<u64>()).filter(|&number| number != 0)
}

/// The pages have no offers: X4's list of numbers is another one, or ends.
pub(super) fn forget() {
    if ASKING.load(Relaxed) == 0 {
        PAGES.set([0; 5]);
    }
}
