//! HOW OFTEN THE PLACE OF A CURE WAS REACHED, for cures whose own counter is 0 in every game so far. MEASURED, 68 games of the
//! kits 0531 to 0536 and twelve recorded ones: such a 0 stood for "the case never came up" and for "the cure does not see it"
//! alike, and no log told which. So each such place counts here, BEFORE the cure asks whether this is its case. Above 0 here
//! and 0 there: the place was reached and the case was not, or the cure misses it. 0 here: no game has been there.
//!
//! They change nothing. `sown_rc_site`: a site every PC works out asked a ship, wherever that was (its cure: `builders`,
//! `sown_bv_asked`). `sown_rc_job`: somebody asked which sector a ship with a job counts for (`job_places`, `sown_jp_main`).
//! `sown_rc_orders`: orders in lists among the values this PC told as a sector's owner (`values`, `sown_vn_orders` on the
//! others). `sown_rc_signals`: a script was to hear of a signal to something in an owned sector, `sown_rc_commands`: of those
//! the ones inside a player's command (`clicks`, `sown_act_signals`). `sown_rc_bays`: a script every PC runs was to hear that a
//! bay was given or let go (`events`, `sown_ev_bays_alone`). `sown_rc_ore`: a script from outside asked for the holds of a
//! ship with ore only its owner knows of (`dug`, `sown_dg_hidden`). Each PC's own numbers.
//!
//! Three more of those cures have such a counter already: `sown_fg_looks` for a station's guns, `sown_hi_in` for a ship
//! followed into a highway, and `sown_cl_docks`, which acted in a recorded game.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::events::count;

/// The places, in the row's order.
#[derive(Clone, Copy)]
pub(super) enum Place {
    /// A site asks a ship.
    Site,
    /// The sector a ship of a job counts for.
    Job,
    /// An order in a list that is told.
    Orders,
    /// A signal to something in an owned sector,
    Signals,
    /// in a player's command.
    Commands,
    /// A bay is given or let go.
    Bays,
    /// The holds of a ship with ore nobody else knows of.
    Ore,
}

/// Their names in the row.
const NAMES: [&str; 7] = [
    "sown_rc_site",
    "sown_rc_job",
    "sown_rc_orders",
    "sown_rc_signals",
    "sown_rc_commands",
    "sown_rc_bays",
    "sown_rc_ore",
];
/// How often each was reached.
static REACHED: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

/// X4 is at `place` now.
#[inline]
pub(super) fn reached(place: Place) {
    count(&REACHED[place as usize]);
}

/// Another session begins.
pub(super) fn forget() {
    REACHED.iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, own) in NAMES.iter().zip(&REACHED) {
        row.u64(name, own.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    /// Each place has a number of its own, under its own name, and another session begins at none.
    #[test]
    fn each_place_counts_for_itself() {
        let written = || {
            let mut out = [0u8; 512];
            fields(&mut Row::begin(&mut out));
            let end = out.iter().position(|&own| own == 0).unwrap_or(out.len());
            std::string::String::from_utf8_lossy(&out[..end]).into_owned()
        };
        forget();
        reached(Place::Ore);
        reached(Place::Site);
        reached(Place::Ore);
        let row = written();
        assert!(row.contains("sown_rc_site=1 sown_rc_job=0"), "{row}");
        assert!(row.ends_with("sown_rc_bays=0 sown_rc_ore=2"), "{row}");
        forget();
        assert!(!written().contains("=1") && !written().contains("=2"));
    }
}
