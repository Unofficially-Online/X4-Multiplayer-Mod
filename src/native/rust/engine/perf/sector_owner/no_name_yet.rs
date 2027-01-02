//! WHOSE PILOT HAS NO NAME YET THROWS DICE THAT HANG ON HOW MANY SUCH THERE ARE IN THE STEP (row 642). In the step somebody is
//! made they have no key all PCs know, and X4 begins their first script in that very step. So these scripts are numbered
//! together, step by step and script by script, and the number is in their dice (`script_rng`). Where sectors have owners one PC
//! makes people no other makes in that step: its own sector's. They were numbered with the rest, and everybody's next one got
//! another number there. MEASURED (the public server, 1 January, round 20270101-220934, the lists of scripts' runs and of timers
//! of both PCs): in 2,560 a station's guard drone was made in a sector of everybody's. Its pilot threw how long he waits, as the
//! first of the step on the server, 39.866598 s, and as the second on one player's PC, 25.216995 s. He began to wait in 4,760, as
//! somebody came near, and was done in 6,252 on that PC and not on the others: he flew to another ship, and the worlds parted in
//! 6,254, 3,694 steps behind the throw. The server's timer less 39.866598 s is the time of step 4,760 to a millionth of a second.
//! That the one before him was of that PC's own sector is INFERENCE: the list leaves those rows out, and the number was taken.
//!
//! So the nameless whose script not every PC runs are numbered apart, with dice of their own. Everybody's are numbered as if
//! there were no others. Nothing is sent, and nothing else changes: who has a name is numbered by it, as ever.
//!
//! WHOSE THEY ARE SAYS THE RUNTIME ID, NOT THE SECTOR ALONE. MEASURED (born642-0595wsp9h, 1 January, both logs, the sum of each row
//! taken apart into its scripts, 22 of 23 unlike rows): with the sector alone, one script of each ship made in an owned sector was
//! still numbered with everybody's, in two steps, 13 to 25 apart: as the owner made the ship and as the other PC heard of it. It was
//! the first handler of `orders.base` each time, which begins before the ship lies in a sector (READING: no sector counts as
//! everybody's). That handler threw no dice in any of 65 lists, so no harm of it is known. What one PC makes alone has an ID of that
//! PC's own from the start (`local::context_is_own`), and so has somebody made for one player's eyes in a sector of everybody's.
//!
//! In `PERF_NEXT`: `sown_nl_all`, everybody's nameless scripts, and `sown_nl_sum`, made of which, when and their numbers: both
//! are the same on every PC; unlike, somebody throws other dice from there on, which may show minutes later. `sown_nl_own`,
//! those numbered apart, each PC's own: above 0 this stands. `sown_nl_homeless`, those of them only the runtime ID told of.
//! `sown_nl_beside`, everybody's in a step in which one of this PC's own came before: each of them may have been this fault, also
//! with the switch off.
//! `X4MP_NAMELESS_APART=0`, the same on every PC: all are numbered together, as before, for the red game. `X4MP_TEST_NAMELESS=1`,
//! for a test only: on player 2's PC one of its own is numbered ahead of each of everybody's, as if it had been made just before.
//! `sown_nl_test`: how often.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, lockstep, net};

use super::events::count;
use super::{Decides, decides, dice, local};
use crate::determinism::attention::view_points;

/// See the head.
const SWITCH: &CStr = c"X4MP_NAMELESS_APART";
/// See the head.
const TEST: &CStr = c"X4MP_TEST_NAMELESS";
/// Whose PC a test is for.
const TESTED_SLOT: u32 = 2;
/// The sum's domain, "X4UNNAMD".
const DOMAIN: u64 = 0x5834_554e_4e41_4d44;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `TEST`.
static IS_TEST: AtomicBool = AtomicBool::new(false);
/// Everybody's,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and one number made of them, in no order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those of this PC alone,
static OWN: AtomicU64 = AtomicU64::new(0);
/// those of them the sector said nothing of,
static HOMELESS: AtomicU64 = AtomicU64::new(0);
/// and the last step that had one.
static OWN_AT: AtomicU64 = AtomicU64::new(0);
/// Everybody's in such a step, behind it.
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// Those a test made up.
static TESTED: AtomicU64 = AtomicU64::new(0);

/// How the script of somebody without a name is numbered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Numbered {
    /// With all others.
    Together,
    /// With those of this PC alone.
    Apart,
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
    let length = net::environment_variable(TEST, &mut text) as usize;
    IS_TEST.store(text.get(..length) == Some(b"1"), Relaxed);
    [&ALL, &SUM, &OWN, &HOMELESS, &OWN_AT, &BESIDE, &TESTED].iter().for_each(|own| own.store(0, Relaxed));
}

/// Somebody who is no one's of everybody's (`is_own`) is numbered so, with the switch as `is_on` says.
pub(super) const fn how(is_own: bool, is_on: bool) -> Numbered {
    if is_own && is_on { Numbered::Apart } else { Numbered::Together }
}

/// On the frame thread: the script `context` of somebody without a name begins, `script` says which and where. `number` numbers one,
/// so or so, in this step: the number it gets, and how.
pub(crate) fn numbered(context: usize, script: u64, number: impl Fn(Numbered) -> u64) -> (u64, Numbered) {
    if !dice::are_laid() {
        return (number(Numbered::Together), Numbered::Together);
    }
    let is_on = IS_ON.load(Relaxed);
    let tick = gate::tick();
    let is_placed = decides(local::context_sector(context)) != Decides::Everyone;
    let is_own = is_placed || local::context_is_own(context);
    let how = how(is_own, is_on);
    if is_own {
        count(&OWN);
        HOMELESS.fetch_add((!is_placed).into(), Relaxed);
        OWN_AT.store(tick, Relaxed);
        return (number(how), how);
    }
    if IS_TEST.load(Relaxed) && view_points::local_slot_now() == TESTED_SLOT {
        number(self::how(true, is_on));
        count(&TESTED);
    }
    let own = number(how);
    count(&ALL);
    SUM.fetch_add(lockstep::seed(DOMAIN, tick, script, own, 0, 0), Relaxed);
    BESIDE.fetch_add((OWN_AT.load(Relaxed) == tick).into(), Relaxed);
    (own, how)
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_nl_all", ALL.load(Relaxed)).hex_u64("sown_nl_sum", SUM.load(Relaxed));
    row.u64("sown_nl_own", OWN.load(Relaxed)).u64("sown_nl_homeless", HOMELESS.load(Relaxed));
    row.u64("sown_nl_beside", BESIDE.load(Relaxed));
    row.u64("sown_nl_test", TESTED.load(Relaxed));
}
