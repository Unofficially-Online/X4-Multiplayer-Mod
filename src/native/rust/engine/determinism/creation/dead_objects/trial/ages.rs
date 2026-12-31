//! How long X4 itself finds a dead object by its number, with X4MP_DEAD_OBJECTS=1, where nobody of ours holds it: so many
//! steps behind each death, is it still in X4's register? And how old the dead are when a script asks for them. The two
//! say what `found_for` has to be.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::super::{DEAD, doors, map};

/// So many steps behind a death it is looked for, when the step begins.
const STEPS: [u64; 6] = [1, 2, 3, 4, 8, 30];
/// The ages told apart when somebody asks: 0 = in the step of the death; the last one is this and all above.
const AGES: usize = 9;

/// The objects that died, and what died in them.
static DIED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Those of them that were found still, for each of `STEPS`.
static FOUND: [[AtomicU64; 2]; STEPS.len()] = [const { [const { AtomicU64::new(0) }; 2] }; STEPS.len()];
/// How often a script asked, for each of `AGES`.
static ASKED: [AtomicU64; AGES] = [const { AtomicU64::new(0) }; AGES];

/// A session begins.
pub(super) fn forget() {
    DIED.iter().chain(FOUND.as_flattened()).chain(&ASKED).for_each(|count| count.store(0, Relaxed));
}

/// Step `now` begins, and nobody of ours is let go yet.
pub(super) fn look(now: u64) {
    look_with(now, |id| !doors::named(map(), id).is_null());
}

/// See `look`; `is_found`: X4 finds this number.
fn look_with(now: u64, is_found: impl Fn(u64) -> bool) {
    for (step, found) in STEPS.iter().zip(&FOUND).filter(|(step, _)| **step <= now) {
        DEAD.each_of(now - step, |id, is_part| {
            if *step == STEPS[0] {
                DIED[usize::from(is_part)].fetch_add(1, Relaxed);
            }
            found[usize::from(is_part)].fetch_add(u64::from(is_found(id)), Relaxed);
        });
    }
}

/// A script asks in step `now` for the dead object `id`.
pub(super) fn asked(id: u64, now: u64) {
    let age = (1..AGES as u64)
        .find(|span| DEAD.is_fresh(id, now, *span))
        .map_or(AGES - 1, |span| span as usize - 1);
    ASKED[age].fetch_add(1, Relaxed);
}

/// `died=OBJECTS/PARTS`, `after1=` how many of them were found when the next step began, and so on; `asked=` how often a
/// script asked for one that had died in the same step, one step before, and so on.
pub(super) fn fields(row: &mut Row<'_>) {
    let mut all = |name: &str, counts: &[AtomicU64]| {
        row.append_text(name);
        for (nth, count) in counts.iter().enumerate() {
            row.append_text(if nth == 0 { "" } else { "/" }).append_u64(count.load(Relaxed));
        }
    };
    all(" died=", &DIED);
    for (name, found) in
        [" after1=", " after2=", " after3=", " after4=", " after8=", " after30="].into_iter().zip(&FOUND)
    {
        all(name, found);
    }
    all(" asked=", &ASKED);
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::string::String;

    use super::*;

    /// The row says who was found how long, and how old whoever was asked for was.
    #[test]
    fn the_row_tells_how_long() {
        forget();
        look_with(0, |_| true);
        ASKED[1].fetch_add(3, Relaxed);
        FOUND[5][1].fetch_add(4, Relaxed);
        let mut out = [0; 256];
        let mut row = Row::begin(&mut out);
        fields(&mut row);
        let length = row.len();
        let text = String::from_utf8(out[..length].to_vec()).expect("text");
        assert_eq!(
            text,
            " died=0/0 after1=0/0 after2=0/0 after3=0/0 after4=0/0 after8=0/0 after30=0/4 asked=0/3/0/0/0/0/0/0/0"
        );
    }
}
