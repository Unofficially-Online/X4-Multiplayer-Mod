//! WHAT WAITS FOR A SECTOR SOMEBODY PLAYS IN DOES NOT GO BY A TURN (row 498). A mission script's condition that looks into a sector
//! with an owner is put off: to the owner's word (`truths`), else to the sector's turn, when it is the same everywhere (`looks`).
//! A place nobody is in stands still for its turn. By the rule `near` a player's own place has an owner, too, and flies on while
//! its turns are read and told, and no owner writes one back into his own world there. It has turns only before its hand-over,
//! and each let go all that waited, as of a place that had stood still.
//! MEASURED (volley438b-0595u, both logs): in 1,505 an engine of player 1's ship was hit in a fight in a sector of PC 1, and both
//! PCs put the script off that asks whether it still works. In 1,516 the first turn for the hand-over let 843 checks go. It was of
//! some 65 steps before: it put the ship's copy on PC 2 back to a shield of 254,459, and PC 1's own ship had 190,215 and went on
//! losing. The script went on upon PC 1 alone, looked for somebody of the crew to say it, and took 31 shared numbers; the game
//! parted in 1,517. 18 words of the owner came behind that turn and found nobody waiting. That the engine was broken in the one
//! world and whole in the other is INFERENCE: no row has it.
//!
//! So there a turn answers nothing, nor does a record of its hand-over behind which the place flies on until it is found equal (one
//! that opens it in the same step, as before a save, does): what waits goes on waiting for the owner's word, as in all the time before, or goes when the place opens and every PC
//! has the same. What an event of such a turn asks is put off in the same way. What nobody can answer is given up after 10 to 20 s,
//! as ever in a place somebody plays in (`sown_yn_in_vain`).
//! `sown_kw_turns`: so many times that was so; above 0 says that this stands. `sown_kw_kept`: checks that waited then. Both are the
//! same on every PC. `X4MP_PLAYED_WAITS=0`, the same on every PC: they go as before and are counted all the same.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, net};

use super::events::count;
use super::looks::{self, Same};
use super::turns;

/// The switch.
const SWITCH: &CStr = c"X4MP_PLAYED_WAITS";

/// What waits there goes on waiting.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the head.
static TURNS: AtomicU64 = AtomicU64::new(0);
static KEPT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    [&TURNS, &KEPT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Both the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_kw_turns", TURNS.load(Relaxed)).u64("sown_kw_kept", KEPT.load(Relaxed));
}

/// Every PC in the same step, behind a turn of the sector `key` or the first record of its hand-over: what is the same everywhere
/// now. `has_come`: it was its owner's turn.
pub(super) fn behind(key: u64, has_come: bool) -> Same {
    let is_played = has_come && turns::is_played(key);
    if is_played {
        count(&TURNS);
        KEPT.fetch_add(looks::waiting_for(key), Relaxed);
    }
    same(key, has_come, is_played && IS_ON.load(Relaxed))
}

/// See `behind`; `flies_on`: somebody plays there.
pub(super) fn same(key: u64, has_come: bool, flies_on: bool) -> Same {
    if has_come && !flies_on { Same::One(key) } else { Same::None }
}
