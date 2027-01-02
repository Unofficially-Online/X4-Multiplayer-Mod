//! HOW LONG A WORD OF WHAT HAPPENED WAITED ON ITS OWNER'S PC, at most, from the step it came in until it was told: after that
//! step as a rule (`happened`), otherwise with its sector's turn. Until it is told no script hears of it, on no PC: orders do not
//! run, a talk comes late, a player sits down and a captain flies off with them in the seat.
//! MEASURED (sit603-0595w24, row 611): PC 2 told nothing for 660 steps, 33 s, and no number of the log said so. It was found by
//! the stretches in which `sown_hp_sent` stood still, and a quiet sector has those as well.
//!
//! In `PERF_NEXT`, each PC's own: `sown_hp_waited`, the one that waited longest, `steps:keyword:scripts:step`: how long, X4's number
//! of the event, how many scripts hear it, and the step it came in. `sown_hp_waited_long`: so many waited `LONG` steps or more.
//! Goal for both: 0 or little; a word that has no room stands here with its keyword and its scripts once it has gone.
//! Not counted: what goes with a turn by rule (`happened::goes`), and what is still waiting when the log ends.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

/// From so many steps on a wait is a long one: two seconds of play.
const LONG: u32 = 60;

/// The longest wait: its steps, the keyword, the scripts, the step the word came in; behind them how many long ones there were.
pub(super) struct Waited([AtomicU64; 5]);

static ALL: Waited = Waited::new();

impl Waited {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self([const { AtomicU64::new(0) }; 5])
    }

    /// A word of `keyword` for `scripts` scripts came in the step `came` and goes in the step `now`.
    pub(super) fn add(&self, came: u32, now: u32, keyword: u32, scripts: usize) {
        let steps = now.saturating_sub(came);
        if steps >= LONG {
            self.0[4].fetch_add(1, Relaxed);
        }
        if u64::from(steps) > self.0[0].load(Relaxed) {
            let own = [steps.into(), keyword.into(), scripts as u64, came.into()];
            self.0.iter().zip(own).for_each(|(to, own)| to.store(own, Relaxed));
        }
    }

    /// The fields of the row.
    pub(super) fn show(&self, row: &mut Row<'_>) {
        row.key("sown_hp_waited").append_u64(self.0[0].load(Relaxed));
        row.append_char(b':').append_hex(self.0[1].load(Relaxed) as u32);
        row.append_char(b':').append_u64(self.0[2].load(Relaxed));
        row.append_char(b':').append_u64(self.0[3].load(Relaxed));
        row.u64("sown_hp_waited_long", self.0[4].load(Relaxed));
    }
}

/// See `Waited::add`.
pub(super) fn add(came: u32, now: u32, keyword: u32, scripts: usize) {
    ALL.add(came, now, keyword, scripts);
}

/// A session begins.
pub(super) fn forget() {
    ALL.0.iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    ALL.show(row);
}
