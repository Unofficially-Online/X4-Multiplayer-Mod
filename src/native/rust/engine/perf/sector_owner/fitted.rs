//! Who flies a small ship of the traffic, with which skills, and what the ship carries. A picture's order names one of X4's
//! jobs; where a real ship is made of it, X4 fits the ship out by that job: it looks up what goes aboard (`on_choice`) and
//! puts it there (`on_fit`). Both throw from the job's own random word, which goes on with every ship that job makes, and
//! which starts as a number made of the job's name.
//!
//! Where a sector has an owner only that PC makes such ships there, so the word went on alone, for good. MEASURED
//! (docks17-start2): behind the opening of 2,589 both PCs made the same 17 ships in the same order, with other pilots in all
//! nine whose job has more than one kind; five steps later the first of the 17 flew elsewhere, and the worlds were apart to
//! the end. So in docks17-own1 (3,613) and docks17-start1 (3,545). In all three the PC that had made none of them began the
//! very row of pilots the other had given out up to 1,700 steps before.
//!
//! So in a session whose sectors have owners both throw from words made of the thread's own, as the ship's model does
//! (`pictures`). The thread's is laid for each such ship by the step, the zone and how many it had made in that step
//! (determinism/random/spawn_rng). The job's word stays as it is on every PC. Without owners X4 does as before.
//!
//! Highways fit their ships out by the same function, and those of a sector with an owner are its PC's alone, too.
//!
//! `sown_pi_fitted`: how many ships came that way, each PC's own. That it helps shows in `sown_aj_sum` (`all_jobs`): it is the
//! same on every PC to the end.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, image};

use super::events::count;
use super::pictures::{from_own, threads_word};

/// What makes these words others than the thread's and those of the models: the letters X4FITTED.
pub(super) const DOMAIN: u64 = 0x5834_4649_5454_4544;

/// What a job has for its ships, X4's empty frame, one it only hands on, and the address of the word it throws from. What
/// goes aboard.
pub(super) type ChoiceFn = extern "C" fn(Address, Address, Address, Address) -> Address;
/// X4 looks up what goes aboard a ship of a job.
pub(super) const CHOICE: u32 = 0xc8_2e70;
/// The same, where the ship's address stands, nothing, the empty frame, what goes aboard, a switch, the address of the word
/// it throws from, two switches more.
pub(super) type FitFn =
    extern "C" fn(Address, Address, Address, Address, Address, u8, Address, u32, u8) -> usize;
/// X4 puts it there, the pilot first.
pub(super) const FIT: u32 = 0xc8_2060;

/// How many ships were fitted out from a word of ours.
static FITTED: AtomicU64 = AtomicU64::new(0);

/// X4 has made a real ship for a job, whose own word is at `kept`, and looks up what goes aboard.
pub(super) extern "C" fn on_choice(from: Address, frame: Address, a: Address, kept: Address) -> Address {
    let x4s = image::address(CHOICE).as_c_fn::<ChoiceFn>().expect("fitted: X4's choice");
    from_own([DOMAIN, 1], threads_word(), kept, |at| x4s(from, frame, a, at))
}

/// It puts `chosen` aboard.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn on_fit(
    from: Address,
    ship: Address,
    nothing: Address,
    frame: Address,
    chosen: Address,
    a: u8,
    kept: Address,
    b: u32,
    c: u8,
) -> usize {
    let x4s = image::address(FIT).as_c_fn::<FitFn>().expect("fitted: X4's fitting");
    let word = threads_word();
    if word != 0 && !kept.is_null() {
        count(&FITTED);
    }
    from_own([DOMAIN, 2], word, kept, |at| x4s(from, ship, nothing, frame, chosen, a, at, b, c))
}

/// The part of the `PERF_HANDS` row.
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_pi_fitted", FITTED.load(Relaxed));
}
