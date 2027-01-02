//! A PLAYER WHOSE LINE CARRIES LITTLE UP WORKS OUT THEIR OWN SURROUNDINGS AND NOTHING ELSE.
//! What a PC works out for all of them leaves it by its own upload, in every step, and every step waits for the slowest line.
//! MEASURED (three players on 0.29.9.5, player 7 behind a slow line that loses packets): each had about 50 of the 152 sectors. Of
//! the 66 turns player 7's PC told in that round one was about the sector its player was in. It sent 63 to 96 KB a second, its
//! answers went from 80 to between 300 and 800 ms, and it held everybody up in 48 of 60 seconds. MEASURED (two players, a busy
//! save): 5,328 of the 6,623 bytes one player sends in a step are pieces of its own sectors.
//!
//! So every PC says once in a round how much its line carries up (`records::LINE`), in the first step in which sectors may have
//! owners (600, `X4MP_SECTOR_OWNER`; nothing of the sharing runs earlier), ahead of whatever is dealt in it: the first sector
//! nobody is near gets its owner in 901 at the earliest (`travel::STAYS`). So early, because a PC's records leave in order and one
//! that names a piece holds up all behind it until every PC has that piece: a player's own surroundings have an owner from about
//! 620 on, and behind their first pieces a slow line might say it too late (row 643). That record alone writes the mark, in the
//! same step on every PC,
//! and all hold the same number against the same limit (`LEAST`), so all deal alike (`travel::deal`). No PC goes by its own
//! reading of a line, and nothing of this comes from the relay: one of an older release does as well.
//! - Who carries less than `LEAST` is dealt no sector that nobody is near. If such a PC takes one all the same, no PC gives it to
//!   them (`travel::taken`).
//! - What a player is alone near stays theirs, whatever their line carries.
//! - The sectors nobody is near go round among the others, as ever, be it only one.
//! - All carry little: nobody gets them, and every PC works them out, as in the first 900 steps of every round. All of them need
//!   some 2,300 kbit/s (worked out from those two games), and the best of slow lines would stand as full as this one did.
//! - Who does not know their line counts as good, as before: the host, wherever the game's relay runs, and whoever's relay does
//!   not answer.
//!
//! Nothing changes in the middle of a round. No such sector is dealt before everybody who plays has said it, but `WAITS` steps
//! behind the first step in which it could be said all are: a word that never comes must not end the sharing, and one that comes
//! later than that changes nothing in this round, on no PC (`is_late`). Behind a join all say it anew (`again`), for who joined
//! has not heard the words before.
//! The launcher measures the line while X4 loads (launcher/linetest.py), and the probe puts the number into this process
//! (`X4MP_LINE_KBIT`, each PC's own; a test sets it itself, and needs no narrow line).
//!
//! In `PERF_NOW`, the same on every PC: `sown_sl_said`, who has said it, and `sown_sl_slow`, who carries less than `LEAST`, both
//! bit slot - 1; `sown_sl_at`, the step of the last word; `sown_sl_refused`, clusters such a player took all the same and did not
//! get, goal 0; `sown_sl_late`, words that came too late, goal 0; `sown_sl_far`, sectors nobody is near that such a player has.
//! Each PC's own: `sown_sl_kbit`, what it said.
//! `X4MP_SLOW_LINES=0`, the host's: nobody says anything and all are dealt to, as before, for the red game.
//! NOT COVERED: who has a sector keeps it when their player flies on (`near::Due::Anyone`). So a player with a slow line who flies
//! far collects sectors again; `sown_sl_far` counts them, and a resync begins anew.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, net};

use super::plan::number;
use super::records::{self, Numbers};
use super::travel;
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// The switch: `0` deals to all, as before.
const SWITCH: &CStr = c"X4MP_SLOW_LINES";
/// What this PC's line carries up, in kbit/s; unset, 0 or no number: not known.
const LINE: &CStr = c"X4MP_LINE_KBIT";
/// Who carries less than so many kbit/s up gets no sector that nobody is near. MEASURED: with a share of them a player sends
/// some 1,300 kbit/s, without any 220; both in one place of a busy save, and the line has to carry a fight as well.
pub(super) const LEAST: u32 = 5_000;
/// Every PC says it in the first step from here on in which sectors may have owners: by now the probe has put the number in.
pub(super) const SAYS_AT: u64 = 500;
/// So many steps behind that one nobody waits for a word any longer: 900 as the sharing begins in 600.
pub(super) const WAITS: u64 = 300;

/// What each player has said, by the slot - 1: one more than the kbit/s, so 1: not known there; 0: nothing yet.
pub(super) type Said = [u32; PLAYERS_MAX];

/// See `Said`; the same on every PC.
static SAID: [AtomicU32; PLAYERS_MAX] = [const { AtomicU32::new(0) }; PLAYERS_MAX];
/// The first step in which it could be said; 0: there was none yet. The same on every PC.
static SINCE: AtomicU64 = AtomicU64::new(0);
/// This PC has said it.
static TOLD: AtomicBool = AtomicBool::new(false);
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// The step of the last word.
static AT: AtomicU64 = AtomicU64::new(0);
/// Words that came when nobody waited for them any longer.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Clusters such a player took and did not get.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// What this PC said.
static OWN: AtomicU32 = AtomicU32::new(0);

/// Another session begins.
pub(super) fn forget() {
    again();
    [&AT, &LATE, &REFUSED].into_iter().for_each(|own| own.store(0, Relaxed));
    OWN.store(0, Relaxed);
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// Every PC in the same step: nobody has said anything, and all say it anew.
pub(super) fn again() {
    SAID.iter().for_each(|said| said.store(0, Relaxed));
    SINCE.store(0, Relaxed);
    TOLD.store(false, Relaxed);
}

/// What this PC's line carries up, in kbit/s, by `text`; 0: not known.
pub(super) fn carries(text: Option<&[u8]>) -> u32 {
    text.and_then(number).map_or(0, |kbit| u32::try_from(kbit).unwrap_or(u32::MAX - 1).min(u32::MAX - 1))
}

/// Every PC after step `tick`, when sectors may have owners: this PC says what its line carries, once.
pub(super) fn step(tick: u64) {
    if !IS_ON.load(Relaxed) || tick < SAYS_AT {
        return;
    }
    if SINCE.load(Relaxed) == 0 {
        SINCE.store(tick, Relaxed);
    }
    if TOLD.load(Relaxed) || records::free() == 0 {
        return;
    }
    let mut text = [0u8; 16];
    let length = net::environment_variable(LINE, &mut text) as usize;
    let own = carries(text.get(..length));
    OWN.store(own, Relaxed);
    TOLD.store(records::tell(records::LINE, &[own.into(), 0, 0, 0, 0, 0, 0, 0]), Relaxed);
}

/// What a line that carries so many kbit/s is in `Said`.
pub(super) fn word(kbit: u64) -> u32 {
    u32::try_from(kbit).unwrap_or(u32::MAX).saturating_add(1)
}

/// In step `tick` nobody waits for a word any longer, when it could be said from step `since` on (0: not yet).
pub(super) const fn is_late(tick: u64, since: u64) -> bool {
    since != 0 && tick >= since + WAITS
}

/// The word of `slot`: every PC, in the same step.
pub(super) fn hears(slot: u32, _: u8, numbers: &Numbers) {
    if is_late(gate::tick(), SINCE.load(Relaxed)) {
        LATE.fetch_add(1, Relaxed);
        return; // the sectors go round already, and nothing of it changes in the middle of a round
    }
    if let Some(said) = slot.checked_sub(1).and_then(|at| SAID.get(at as usize)) {
        said.store(word(numbers[0]), Relaxed);
        AT.store(gate::tick(), Relaxed);
    }
}

/// Who has said something, bit slot - 1.
pub(super) fn heard(said: &Said) -> u32 {
    (0u32..).zip(said).fold(0, |all, (at, &word)| all | u32::from(word != 0) << at)
}

/// Who carries less than `LEAST` and knows it, bit slot - 1.
pub(super) fn slow(said: &Said) -> u32 {
    (0u32..).zip(said).fold(0, |all, (at, word)| all | u32::from((2..=LEAST).contains(word)) << at)
}

/// Who of the slots `there` (bit slot - 1) gets the sectors nobody is near, when they have `said` so much. 0: nobody does.
pub(super) fn takers(there: u32, said: &Said) -> u32 {
    there & !slow(said)
}

/// The same in step `tick`, when it could be said from step `since` on (0: not yet). 0 also while somebody has yet to say it.
pub(super) fn takers_at(tick: u64, since: u64, there: u32, said: &Said) -> u32 {
    let is_whole = since != 0 && there & !heard(said) == 0;
    if is_late(tick, since) || is_whole { takers(there, said) } else { 0 }
}

/// What all have said.
fn all() -> Said {
    core::array::from_fn(|at| SAID[at].load(Relaxed))
}

/// Who of the slots `there` is dealt the sectors nobody is near in step `tick`, bit slot - 1; 0: nobody, or not yet. The same on
/// every PC.
pub(super) fn may_take(tick: u64, there: u32) -> u32 {
    if IS_ON.load(Relaxed) { takers_at(tick, SINCE.load(Relaxed), there, &all()) } else { there }
}

/// A cluster nobody is near is told to be `slot`'s. True: that line does not carry it, so it stays nobody's, on every PC.
pub(super) fn refuses(slot: u32) -> bool {
    let bit = 1u32.checked_shl(slot.wrapping_sub(1)).unwrap_or(0);
    let is_refused = IS_ON.load(Relaxed) && slow(&all()) & bit != 0;
    REFUSED.fetch_add(is_refused.into(), Relaxed);
    is_refused
}

/// Its part of the `PERF_NOW` row: `PERF_NEXT` is nearly full.
pub(super) fn fields(row: &mut Row<'_>) {
    let said = all();
    row.uint("sown_sl_said", heard(&said)).uint("sown_sl_slow", slow(&said));
    row.u64("sown_sl_at", AT.load(Relaxed)).u64("sown_sl_late", LATE.load(Relaxed));
    row.u64("sown_sl_refused", REFUSED.load(Relaxed));
    row.u64("sown_sl_far", travel::far_of(slow(&said)) as u64).uint("sown_sl_kbit", OWN.load(Relaxed));
}
