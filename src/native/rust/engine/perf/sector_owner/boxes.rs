//! HOW MUCH ROOM A STATION TAKES UP goes along when a sector's owner hands it over (session/own_snap/boxes_of.h, which has the
//! measurements of rows 186 and 198). X4 adds a station's boxes up from its parts anew whenever one comes, goes or breaks, and in
//! an owned sector that happens at the owner alone. A ship that comes near enough to be seen is pushed out of such a box.
//! `sown_bx_told`: boxes that came with the turns of others, six for a station, above 0 where a sector with a station changed
//! hands. `sown_bx_unlike`: those that were another here, the cure at work; with the last one's station (`sown_bx_last`) and by
//! how many millionths of a metre the worst was apart (`sown_bx_most_um`). `sown_bx_none`: told of a station that is not here, or
//! not in that sector. All of them each PC's own. The same on every PC is `boxes=` in the rows SECTOR_OWNER_SUMS.
//!
//! THE LINE `w` IN A TEST'S LOG (check=true) has each look of X4's for a free place for a ship that wakes, in a place every PC works
//! out: the ship's key; then `1/` where it stood and `2/` where X4 put it, the last bits of a number of each; then the boxes in its
//! way: where one stands, x and z in whole metres, 32 bits each, and behind it one byte for its place and one for its size and how
//! it is turned. So a reader sees which box is otherwise, and whether that is its place or its size.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Cell, Row, lockstep};

use super::{Decides, asks, decides, local};

/// The line's letter.
const LETTER: u8 = b'w';
/// Boxes of one look the line has room for, beside the ship's two places.
const MOST: usize = asks::LONG - 2;
/// The first numbers of a box say where it stands.
pub(crate) const PLACE: usize = 3;

/// See the head: `sown_bx_told`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_bx_unlike`,
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// `sown_bx_none`,
static NONE: AtomicU64 = AtomicU64::new(0);
/// `sown_bx_last`,
static LAST: AtomicU64 = AtomicU64::new(0);
/// `sown_bx_most_um`.
static MOST_UM: AtomicU64 = AtomicU64::new(0);

/// A look for the line is at work.
static IS_WATCHED: AtomicBool = AtomicBool::new(false);
/// The boxes it has seen, each with its name and number,
static SEEN: [Cell<(u64, u16)>; MOST] = [const { Cell::new((0, 0)) }; MOST];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &UNLIKE, &NONE, &LAST, &MOST_UM].into_iter().for_each(|own| own.store(0, Relaxed));
    IS_WATCHED.store(false, Relaxed);
}

/// A turn is in: `told` boxes came with it, `unlike` were others here, the last one that of the station `last`, and `none` had no
/// station here; `most`: how far apart the worst was.
fn taken(told: u64, unlike: u64, none: u64, last: u64, most: u64) {
    for (own, more) in [(&TOLD, told), (&UNLIKE, unlike), (&NONE, none)] {
        own.fetch_add(more, Relaxed);
    }
    if unlike != 0 {
        LAST.store(last, Relaxed);
        MOST_UM.fetch_max(most, Relaxed);
    }
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bx_told", TOLD.load(Relaxed)).u64("sown_bx_unlike", UNLIKE.load(Relaxed));
    row.u64("sown_bx_none", NONE.load(Relaxed)).hex_u64("sown_bx_last", LAST.load(Relaxed));
    row.u64("sown_bx_most_um", MOST_UM.load(Relaxed));
}

/// One number of all of `words`.
fn sum(words: impl Iterator<Item = u32>) -> u64 {
    words.fold(0, |sum, word| lockstep::mix(sum ^ u64::from(word)))
}

/// A box's name and number in the line, from its numbers as `place_boxes` puts them in order.
pub(super) fn named(mut numbers: impl Iterator<Item = u32>) -> (u64, u16) {
    let mut place = [0; PLACE];
    place.iter_mut().zip(&mut numbers).for_each(|(own, number)| *own = number);
    let metres = |bits: u32| u64::from(f32::from_bits(bits) as i32 as u32);
    let byte = |sum: u64| (sum & 0xff) as u16;
    (metres(place[0]) << 32 | metres(place[2]), byte(sum(place.into_iter())) << 8 | byte(sum(numbers)))
}

/// X4 begins to look for a place for the ship at `ship`, which wakes (`determinism/random/wake_spot`).
pub(crate) fn watch(ship: usize) {
    let is_wanted = asks::wanted() && decides(local::sector_key(ship)) == Decides::Everyone;
    IS_WATCHED.store(is_wanted, Relaxed);
    USED.store(0, Relaxed);
}

/// The line wants the boxes of the look at work.
pub(crate) fn is_watched() -> bool {
    IS_WATCHED.load(Relaxed)
}

/// A box of the look at work (`determinism/flight/place_boxes`), its numbers with the place first.
pub(crate) fn stands(numbers: impl Iterator<Item = u32>) {
    let used = USED.load(Relaxed);
    if let Some(place) = SEEN.get(used) {
        place.set(named(numbers));
        USED.store(used + 1, Relaxed);
    }
}

/// The look is over: the ship with this key stood at `from` and stands at `to`.
pub(crate) fn looked(key: u64, from: [u32; PLACE], to: [u32; PLACE]) {
    if !IS_WATCHED.swap(false, Relaxed) {
        return;
    }
    asks::of_things(LETTER, key, |give| {
        give(1, sum(from.into_iter()));
        give(2, sum(to.into_iter()));
        for own in SEEN.iter().take(USED.load(Relaxed)) {
            let (name, number) = own.get();
            give(name, number.into());
        }
    });
}

/// Behind a turn that was taken in (session/own_snap/boxes_of.h).
mod to_c {
    x4::c_api_function! {
        [] x4sown boxes_put(told: u64, unlike: u64, none: u64, last: u64, most: u64) =
            super::taken(told, unlike, none, last, most)
    }
}
