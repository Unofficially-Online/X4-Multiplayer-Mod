//! Player 1's words that the pathing pass reads where they stand (inputs, flight words, the universe's player, the flight
//! assist): looked at before and after the scripts of every step, and at both ends of the pass. A script that changes
//! them must have waited for the pass (`pipe_path::before_scope`); one that did not is a writer nobody knew of, and the
//! pass beside it may have read either value.
//! Row: v3s_words the steps whose scripts changed one, v3s_words_open the steps in which one was changed before anything
//! had waited for the pass (seen at the step's first wait, or behind the scripts when nothing waited), v3s_words_which the
//! words changed, a bit each in `read`'s order: the same on every client. v3s_words_beside the passes that ended with
//! other words than they were released with: a clock decides whether it catches one, a scope left open too. Both this and
//! v3s_words_open must be 0, or the game proves nothing.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{options, player, player_controller, player_input, universe};
use x4::facts::Global;
use x4::{Address, Row, image};

/// How many words.
const WORDS: usize = 9;
/// Steps whose scripts changed one.
static CHANGED: AtomicU64 = AtomicU64::new(0);
/// Steps in which one was changed before the first wait for the pass.
static OPEN: AtomicU64 = AtomicU64::new(0);
/// The words changed.
static WHICH: AtomicU64 = AtomicU64::new(0);

/// The words when the running pass was released.
static RELEASED: [AtomicU64; WORDS] = [const { AtomicU64::new(0) }; WORDS];
/// Something of this step has waited for the pass: it is over (frame thread).
static HELD: AtomicBool = AtomicBool::new(false);
/// Passes that ended with other words.
static MOVED: AtomicU64 = AtomicU64::new(0);

/// The words before a step's scripts.
pub(super) struct Before([u64; WORDS]);

/// A byte of X4's image.
fn byte(of: &Global) -> u64 {
    image::read_global::<u8>(of).map_or(0, u64::from)
}

/// Four bytes of it, a float's bits.
fn four(of: &Global) -> u64 {
    image::read_global::<u32>(of).map_or(0, u64::from)
}

/// Autopilot, flight control, highway, throttle, forward, roll, the automatic roll option, the universe's player and
/// its flight assist (on, suspended, overridden).
fn read() -> [u64; WORDS] {
    let at = image::read_global::<Address>(&universe::global::INSTANCE)
        .filter(|world| !world.is_null())
        .and_then(|world| world.offset(universe::PLAYER.offset).read::<Address>())
        .unwrap_or(Address::NULL);
    let assist = if at.is_null() { None } else { at.offset(player::ASSIST_ACTIVITY).read::<[u8; 3]>() };
    [
        image::read_global::<u64>(&player::global::AUTOPILOT_SHIP_ID).unwrap_or(0),
        byte(&player_controller::global::INPUT_FLIGHT_CONTROL),
        byte(&player::global::ON_HIGHWAY),
        four(&player_input::global::THROTTLE_DESIRED),
        four(&player_input::global::LINEAR_Z),
        four(&player_input::global::ROLL),
        byte(&options::global::OPTION_AUTOROLL),
        at.value() as u64,
        assist.map_or(0, |[on, suspended, overridden]| {
            u64::from(u32::from_le_bytes([on, suspended, overridden, 0]))
        }),
    ]
}

/// The arm.
pub(super) fn arm() {
    for counter in [&CHANGED, &OPEN, &WHICH, &MOVED] {
        counter.store(0, Relaxed);
    }
}

/// Before the pass is released (frame thread).
pub(super) fn release() {
    for (kept, word) in RELEASED.iter().zip(read()) {
        kept.store(word, Relaxed);
    }
    HELD.store(false, Relaxed);
}

/// The words differ from those the pass was released with, a bit each.
fn since_release() -> u64 {
    changed(&core::array::from_fn(|n| RELEASED[n].load(Relaxed)), &read())
}

/// Something is about to wait for the pass (frame thread, `writers::hold`). At the step's first wait the words must be
/// those of the release: else a writer nobody knew of came before it.
pub(in super::super) fn held() {
    if !HELD.swap(true, Relaxed) {
        OPEN.fetch_add(u64::from(since_release() != 0), Relaxed);
    }
}

/// The pass is over (its own thread, before anything that waited for it goes on).
pub(in super::super) fn pass_over() {
    MOVED.fetch_add(u64::from(since_release() != 0), Relaxed);
}

/// Before the step's scripts (frame thread).
pub(super) fn before() -> Before {
    Before(read())
}

/// A bit for each word that differs.
fn changed(before: &[u64; WORDS], after: &[u64; WORDS]) -> u64 {
    before.iter().zip(after).enumerate().fold(0, |bits, (n, (was, is))| bits | u64::from(was != is) << n)
}

/// A step in which nothing had waited for the pass (`held` false) behind its scripts: did they change a word (`bits`), or
/// is one another than at the release (`since`: a writer between the release and the scripts counts too)?
fn open(held: bool, bits: u64, since: u64) -> bool {
    !held && (bits | since) != 0
}

/// After them.
pub(super) fn after(before: &Before) {
    let bits = changed(&before.0, &read());
    if bits != 0 {
        CHANGED.fetch_add(1, Relaxed);
        WHICH.fetch_or(bits, Relaxed);
    }
    OPEN.fetch_add(u64::from(open(HELD.load(Relaxed), bits, since_release())), Relaxed);
}

/// The v3s_words fields.
pub(super) fn fields(row: &mut Row<'_>) {
    for (key, value) in [
        ("v3s_words", &CHANGED),
        ("v3s_words_open", &OPEN),
        ("v3s_words_which", &WHICH),
        ("v3s_words_beside", &MOVED),
    ] {
        row.u64(key, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each word has its own bit; equal words have none.
    #[test]
    fn a_changed_word_sets_its_bit() {
        let was = [7; WORDS];
        let mut is = was;
        assert_eq!(changed(&was, &is), 0);
        is[0] = 0;
        is[WORDS - 1] = 8;
        assert_eq!(changed(&was, &is), 1 | 1 << (WORDS - 1));
    }

    /// A step without a wait counts a word changed by its scripts or before them; one that waited counted at the wait.
    #[test]
    fn a_step_without_a_wait_looks_back_to_the_release() {
        assert!(open(false, 1, 1));
        assert!(open(false, 0, 1));
        assert!(!open(false, 0, 0));
        assert!(!open(true, 1, 1));
    }
}
