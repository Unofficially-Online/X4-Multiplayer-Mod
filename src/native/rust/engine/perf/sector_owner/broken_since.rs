//! A ROCK THAT BROKE FOR ALL WHILE THE WORD OF ITS END WAS ON ITS WAY is not made again for that word (row 581).
//! Whoever works a sector out tells the end of a rock some steps ahead, and the rock itself goes first, for another PC may have put it
//! back into its field: who lacks it makes it (`region_things::ends`, `go`). When the sector opens in those steps everybody shoots
//! there, and such a rock is hit already: it breaks on every PC in the same step, by X4 itself. Then the word comes. The PC that told
//! it has the rock no longer and does nothing (`sown_rg_gone`). Each of the others made it anew, and the word of its end broke
//! that one as well: its pieces lay there twice.
//! MEASURED (yardbox-0595w16-on, both logs): bdb48 was player 2's until 4,871. In 4,873 the rock ffffff9143a2d4ea broke into the same nine
//! things on both PCs. Behind it came one word of a thing out of a region; player 2's PC, which had told it, had that thing no longer,
//! player 1's made one (`sown_rg_made` 9 to 10), and in 4,882 a rock with the same name broke there alone, with nine things more and nine
//! numbers all PCs share: the game parted. That the word was about this rock is INFERENCE.
//!
//! So every PC notes which rocks broke in a sector that is everybody's, and when. A word that was told in that step or before it
//! makes none of them again.
//! In `PERF_NEXT`, each PC's own: `sown_bz_noted`, rocks noted, and `sown_bz_held`, words that made no rock for that: above 0 the case
//! was there and this stands. `X4MP_BROKEN_SINCE=0`: as before, for a counter-proof. The same on every PC.
//! Not covered: a rock that was on some PCs alone as its sector opened.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, net};

use super::attention::runtime_of;
use super::events::count;
use super::{leave, region_things};

/// The switch.
const SWITCH: &CStr = c"X4MP_BROKEN_SINCE";
/// Rocks that broke last, at most: a word is some ten steps on its way.
const LAST: usize = 1 << 7;

/// Names and steps, the newest in the place of the oldest.
pub(super) struct Broken<const N: usize> {
    /// They; a name 0: none.
    all: [Cell<(u64, u64)>; N],
    /// How many were noted.
    many: AtomicUsize,
}

impl<const N: usize> Broken<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0)) }; N], many: AtomicUsize::new(0) }
    }

    /// The rock `name` broke in step `tick`.
    pub(super) fn add(&self, name: u64, tick: u64) {
        self.all[self.many.fetch_add(1, Relaxed) % N].set((name, tick));
    }

    /// It broke in step `told` or behind it.
    pub(super) fn has_since(&self, name: u64, told: u64) -> bool {
        name != 0 && self.all.iter().map(Cell::get).any(|own| own.0 == name && own.1 >= told)
    }

    /// Another session begins.
    fn forget(&self) {
        self.all.iter().for_each(|own| own.set((0, 0)));
        self.many.store(0, Relaxed);
    }
}

/// The rocks that broke for all.
static BROKEN: Broken<LAST> = Broken::new();
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the head.
static NOTED: AtomicU64 = AtomicU64::new(0);
static HELD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    BROKEN.forget();
    [&NOTED, &HELD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bz_noted", NOTED.load(Relaxed)).u64("sown_bz_held", HELD.load(Relaxed));
}

/// Something falls out of the live `thing` in a sector that is everybody's, on every PC in this step.
pub(super) fn notes(thing: Address) {
    if !region_things::is_rock(thing) {
        return;
    }
    if let Some(name) = leave::key_by_all(runtime_of(thing)) {
        BROKEN.add(name, gate::tick());
        count(&NOTED);
    }
}

/// A word told in step `told` is about the rock `name`, which is not here: it broke for all since, and is not to be made for it.
pub(super) fn holds(name: u64, told: u64) -> bool {
    let is_held = IS_ON.load(Relaxed) && BROKEN.has_since(name, told);
    HELD.fetch_add(is_held.into(), Relaxed);
    is_held
}
