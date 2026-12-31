//! X4MP_SHAKE_WORD (default `1`): the numbers X4 throws for a shake of the picture cost the simulation none.
//!
//! X4 throws a shake's angles, places and phases from the word of whatever makes the effect, and only while the camera
//! hangs on the player himself. In the outside view and in the target view it hangs on a ship, and X4 throws nothing.
//! So on the PC of a player who looks from outside the word stood elsewhere than on the others', and what is thrown
//! behind the shake in the same scope (the next parts of an explosion, what a wreck leaves) could fall differently.
//! Here the word is put back behind X4's call on every PC, wherever its player looks from.
//!
//! HEAD_OWN row, on every PC: `shake_word=on/asked/held`: effects that asked for a shake, and those that threw and had
//! the word put back (each PC's own number: it hangs on where its player looks from).
//! History: docs/native/history/pilot_walk_camera.md
use core::ffi::CStr;

use x4::{AtomicI64, Flag, Ordering, Row, gate, tls};

use crate::perf::switches;

/// The switch: every PC of a game has the host's value.
const SWITCH: &CStr = c"X4MP_SHAKE_WORD";

/// The word is put back.
static KEPT: Flag = Flag::new(true);
/// Effects that asked X4 for a shake.
static ASKED: AtomicI64 = AtomicI64::new(0);
/// Those that threw numbers for it.
static HELD: AtomicI64 = AtomicI64::new(0);

/// The switch is read (with the hook at X4's call, `p2_sensory`).
pub(super) fn arm() {
    let mut text = [0; 2];
    KEPT.set(!(switches::setting(SWITCH, &mut text) == 1 && text[0] == b'0'));
}

/// A new session: no effect asked yet.
pub(super) fn reset() {
    ASKED.store(0, Ordering::Relaxed);
    HELD.store(0, Ordering::Relaxed);
}

/// X4's `shake` of one effect, with this thread's word behind it as it was before it.
pub fn kept(shake: impl FnOnce()) {
    if !gate::active() {
        shake();
        return;
    }
    ASKED.fetch_add(1, Ordering::Relaxed);
    let is_thrown = if KEPT.is_set() {
        around(tls::random_word, |word| _ = tls::set_random_word(word), shake)
    } else {
        shake();
        false
    };
    if is_thrown {
        HELD.fetch_add(1, Ordering::Relaxed);
    }
}

/// `shake` between a look at the word and the word put back; whether it had moved.
fn around(read: impl Fn() -> Option<u64>, put: impl Fn(u64), shake: impl FnOnce()) -> bool {
    let before = read();
    shake();
    match before {
        Some(word) if read() != Some(word) => {
            put(word);
            true
        }
        _ => false,
    }
}

/// The HEAD_OWN row's part.
pub(super) fn status(row: &mut Row) {
    row.int("shake_word", i32::from(KEPT.is_set()));
    for counter in [&ASKED, &HELD] {
        row.append_text("/").append_i64(counter.load(Ordering::Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use super::around;

    /// One player in his cockpit (X4 throws six numbers), one who looks from outside (none): behind the shake both
    /// stand at the same word, and the first knows that it was put back.
    #[test]
    fn a_shake_leaves_the_word_where_it_was() {
        for (thrown, is_moved) in [(6, true), (0, false)] {
            let word = Cell::new(77_u64);
            let throws = || {
                for _ in 0..thrown {
                    word.set(word.get().wrapping_mul(0x5851_f42d_4c95_7f2d) + 1);
                }
            };
            assert_eq!(around(|| Some(word.get()), |old| word.set(old), throws), is_moved);
            assert_eq!(word.get(), 77);
        }
    }

    /// A thread without a word of X4's: the shake is made, and nothing is written.
    #[test]
    fn a_thread_without_a_word_is_left_alone() {
        let made = Cell::new(false);
        assert!(!around(|| None, |_| panic!("no word to put back"), || made.set(true)));
        assert!(made.get());
    }
}
