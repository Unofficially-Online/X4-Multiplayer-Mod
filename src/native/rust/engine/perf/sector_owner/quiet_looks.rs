//! X4 WRITES NO LINE FOR A LOOK THAT WE REFUSED. When X4 finds no property at the end of a look of a script's, it writes some four lines
//! into its log: which script, which look, what the object was. A condition that looks into a sector with an owner finds nothing on
//! any PC, for it is put off (`looks`), and so does our own look ahead of one (`answers`). No script went wrong there.
//! MEASURED (kit 0565, seen-0565-granted, both logs): 6,046 and 6,042 such errors; 0564's shipped64: 22,275 in 5,647 steps, 9.5 of the
//! 43.5 MB of its log. None with sharing off on the same kits. A true error of a script stands somewhere among them, unseen.
//!
//! READING (0xcec1a0): X4 asks one byte of the look whether it is to say so, after it found nothing and for that alone. A look
//! with `?` or `@` has 0 there: its author expected it. So a look we refuse becomes one of these, and the script gets what it got
//! before. To write the line X4 reads the same property once more; that goes, too, on every PC.
//!
//! A look of a script AT WORK stays loud: it can not be put off, a "gone" of ours could do harm there, and is worth a line.
//! In `PERF_FRESH`, each PC's own: `sown_ql_quiet`, looks X4 would have written lines about. Must be none: `sown_ql_odd`, looks whose
//! byte is neither 0 nor 1; they are let be, for then it is not the byte we know.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::property_path::proposed as property_path;
use x4::{Address, Row};

use super::events::count;

/// See the head: looks without a line,
static QUIET: AtomicU64 = AtomicU64::new(0);
/// and strange ones.
static ODD: AtomicU64 = AtomicU64::new(0);

/// What the byte says of a look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reports {
    /// X4 would write lines, and does not now.
    NoMore,
    /// It writes none.
    Never,
    /// It is not the byte we know.
    Odd,
}

/// We refused the look that stands at `way`: X4 writes no line about it.
pub(super) fn hush(way: Address) -> Reports {
    let at = way.offset(property_path::REPORTS);
    match at.load_plain::<u8>() {
        0 => Reports::Never,
        1 => {
            at.store_plain(0u8);
            count(&QUIET);
            Reports::NoMore
        }
        _ => {
            count(&ODD);
            Reports::Odd
        }
    }
}

/// Another world.
pub(super) fn forget() {
    [&QUIET, &ODD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ql_quiet", QUIET.load(Relaxed)).u64("sown_ql_odd", ODD.load(Relaxed));
}
