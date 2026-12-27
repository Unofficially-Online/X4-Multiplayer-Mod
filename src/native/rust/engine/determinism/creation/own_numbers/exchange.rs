//! The offers of a page 'Exchange wares', beside those of the applies. X4 keeps the offers' numbers and the pair they are
//! for in five words of the player's object; a page's question finds its own five there.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::{Address, Cell, guard, image, mem, os};

/// The first number, the end of them, the end of their room, and the two ships.
type Words = [usize; 5];
/// Where they stand in the player's object.
pub(super) const WORDS: usize = 0x8a5f8;

/// The pages' words, while no page asks.
static PAGES: Cell<Words> = Cell::new([0; 5]);
/// The thread in which a page asks now; 0: none.
static ASKING: AtomicU32 = AtomicU32::new(0);

/// X4 ends the offers of a list of their numbers, and the list is empty: what it does itself when it is asked for another
/// pair of ships.
const END: u32 = 0x89_4640;
/// SHA-256 of its first 16 bytes, 9.00 and 634655.
const END_DIGEST: &CStr = c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9";
/// See `END`.
type EndFn = extern "C" fn(Address);

/// The offers of the applies' last pair, in the words at `at`, end, and no pair is theirs. On the frame thread, between two
/// steps, on every PC the same: they are in no save. False: X4's code is not as known.
pub(super) fn end_applies(at: Address) -> bool {
    let [first, end, _, ship, partner] = at.load_plain::<Words>();
    if first == end && ship == 0 && partner == 0 {
        return true;
    }
    let is_known = image::mapped(END)
        && image::address(END).read::<[u8; 16]>().is_some_and(|bytes| mem::hash_ok(&bytes, END_DIGEST));
    let Some(end) = image::address(END).as_c_fn::<EndFn>().filter(|_| is_known) else {
        return false;
    };
    end(at);
    at.offset(size_of::<usize>() * 3).store_plain::<[usize; 2]>([0; 2]);
    true
}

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
