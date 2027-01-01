//! A PAIR OF THINGS THAT PASS THROUGH EACH OTHER ENDS WITH EITHER OF THEM (row 486; `passes` says what X4's two lists are).
//! READING: X4 knows a thing there by the low 25 bits of its runtime ID, and none of the seven callers of what takes a pair out
//! (0xb8f20) is the end of a thing. Each missile puts one or two in when it is shot. So they stay, and whatever is made with a freed
//! number flies through what the one before it did not touch. While players are apart each PC gives freed numbers out by itself
//! (runtime_ids/recycle_apart.h): another thing comes into such a pair on each PC, and flies through a ship on one of them alone.
//! INFERENCE: this can be how a missile bursts at a ship on one PC and flies past it on the other (row 438). No game has shown it
//! yet: `passes` is there to do that. AGAINST it for row 434: its missile was shot 1,908 steps behind the load of its world, and
//! a shared number waits longer.
//!
//! So every `EVERY` steps each PC takes out of both lists, with X4's own call, the pairs with a number that nothing has now.
//! THE PCs NEED NOT AGREE ON IT: such a pair does nothing until its number is given out again, and before that comes a look on
//! each PC: a shared number waits four rounds of 600 steps (runtime_ids/recycle.h), and one of this PC's own goes to the end of
//! its list. What X4 takes out itself later is not there, and its call does nothing then.
//! WHAT IS OTHERWISE THAN IN X4: nothing flies any longer through what only an earlier thing with its number was to pass.
//! Not covered: a pair X4 has on one PC alone between two things that are both there (of a ship in a dock: `dock_pairs`).
//!
//! `sown_pq_ended`: pairs taken out, each PC's own. `sown_pq_looks`: looks, the same on every PC: that it stands.
//! `sown_pq_us`: the longest look in microseconds, `sown_pq_most`: the most pairs one took out. In a world that was played long
//! before the first look takes many at once.
//! `X4MP_PAIRS_END=0`, the same on every PC: the pairs stay, as X4 has it, and `sown_pq_ended` is how many would have gone at each
//! look, added up.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, image, mem, net, os};

use super::events::count;
use super::wanted::x4s;
use super::{passes, pieces};

/// X4 takes the pair of two numbers out of the list at the last address, under the lock of what has it.
type TakeFn = extern "C" fn(Address, u32, u32, Address);
/// `TakeFn`, and the SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const TAKE: (u32, &CStr) = (0xb_8f20, c"66da6433f9f78613b5f2b59f99876f1f4389a710741c0017b5a3c3017c707767");
/// From one look to the next, in steps: far fewer than a shared number waits.
const EVERY: u64 = 256;
/// The step of the first: not one of those in which most other things are looked at.
const FIRST: u64 = 37;
/// The switch.
const SWITCH: &CStr = c"X4MP_PAIRS_END";

/// The pairs go.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the head.
static LOOKS: AtomicU64 = AtomicU64::new(0);
static ENDED: AtomicU64 = AtomicU64::new(0);
static US: AtomicU64 = AtomicU64::new(0);
static MOST: AtomicU64 = AtomicU64::new(0);

/// X4's function is the known one. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    image::mapped(TAKE.0) && mem::hash_ok_at(image::address(TAKE.0).as_c().cast_const(), 16, TAKE.1)
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    [&LOOKS, &ENDED, &US, &MOST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_pq_looks", LOOKS.load(Relaxed)).u64("sown_pq_ended", ENDED.load(Relaxed));
    row.u64("sown_pq_us", US.load(Relaxed)).u64("sown_pq_most", MOST.load(Relaxed));
}

/// In step `tick` it looks.
pub(super) const fn is_due(tick: u64) -> bool {
    tick % EVERY == FIRST
}

/// Every PC after step `tick`, on the frame thread: see the head.
pub(super) fn go(tick: u64) {
    if !is_due(tick) {
        return;
    }
    count(&LOOKS);
    let from = os::performance_counter();
    let takes = IS_ON.load(Relaxed).then(|| x4s::<TakeFn>(TAKE.0));
    let ended = passes::each_over(|settings, list, [one, other]| {
        if let Some(takes) = takes {
            takes(settings, one, other, list);
        }
    });
    ENDED.fetch_add(ended, Relaxed);
    MOST.fetch_max(ended, Relaxed);
    US.fetch_max(pieces::us_since(from), Relaxed);
}
