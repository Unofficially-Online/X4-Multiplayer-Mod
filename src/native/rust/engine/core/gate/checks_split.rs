//! Cut 4: the frame's checks in turns (X4MP_CHECK_STRIDE=<N>, alt<N> or verify<N>, N 2..64; unset: 16; `=0` off), C's
//! check_split.h twin. On a step whose checks are strided out only the working rows of the two check blocks run,
//! in their order (checks_tick::work_only), so nothing simulated moves. The turn is the step number, equal on every
//! client. A failing check is noticed up to N-1 steps later. 'alt<N>' takes blocks of BLOCK steps off and on in
//! turn, off first (the control). 'verify<N>' checks every step in full and counts the steps N would have strided
//! out and the stops that fell on them (they would come later). The counters stay here (C's are FRAME_TIMING's).
use x4::Cell;

/// Steps in one block of 'alt'.
pub const BLOCK: u64 = 300;
/// The largest stride.
pub const MAX: u32 = 64;
/// Default check stride when `X4MP_CHECK_STRIDE` is unset.
pub const DEFAULT_STRIDE: u32 = 16;
/// Mode: every N-th step in full.
pub const PLAIN: u8 = 0;
/// Mode: blocks of BLOCK steps off (every step in full) and on in turn.
pub const ALT: u8 = 1;
/// Mode: every step in full, the steps N would have strided out counted.
pub const VERIFY: u8 = 2;

/// The setting: N (0 off).
static SETTING: Cell<u32> = Cell::new(0);
/// The setting's mode (PLAIN, ALT or VERIFY).
static MODE: Cell<u8> = Cell::new(PLAIN);
/// The setting was read.
static READ: Cell<bool> = Cell::new(false);
/// Verify: this step's checks would have been strided out.
static WOULD: Cell<bool> = Cell::new(false);
/// Inside this step's full checks.
static OPEN: Cell<bool> = Cell::new(false);
/// Calls in a row without full checks: N-1 at most, even if the step stands still.
static RUN: Cell<u32> = Cell::new(0);
/// Steps checked in full under the setting.
pub static FULL: Cell<u64> = Cell::new(0);
/// Steps that ran only the working rows.
pub static WORK: Cell<u64> = Cell::new(0);
/// Verify: steps checked in full that N would have strided out.
pub static SKIPPABLE: Cell<u64> = Cell::new(0);
/// Verify: stops inside such a step's checks.
pub static LATE: Cell<u64> = Cell::new(0);

/// (N, mode) from "8", "alt8" or "verify8" (2..MAX, at most 3 digits); (0, PLAIN) for anything else.
pub fn parse(text: &[u8]) -> (u32, u8) {
    let (digits, mode) = if let Some(rest) = text.strip_prefix(b"alt") {
        (rest, ALT)
    } else if let Some(rest) = text.strip_prefix(b"verify") {
        (rest, VERIFY)
    } else {
        (text, PLAIN)
    };
    if digits.is_empty() || digits.len() > 3 || !digits.iter().all(u8::is_ascii_digit) {
        return (0, PLAIN);
    }
    let n = digits.iter().fold(0u32, |n, &d| n * 10 + u32::from(d - b'0'));
    if (2..=MAX).contains(&n) { (n, mode) } else { (0, PLAIN) }
}

/// The setting as given (tests; the first `open` reads the environment otherwise); the counters from zero.
pub fn configure(stride: u32, mode: u8) {
    SETTING.set(stride);
    MODE.set(mode);
    READ.set(true);
    RUN.set(0);
    for counter in [&FULL, &WORK, &SKIPPABLE, &LATE] {
        counter.set(0);
    }
}

/// True: step's checks run in full; false: only the working rows. With the setting off always true (nothing
/// counted).
fn full_at(step: u64) -> bool {
    let n = u64::from(SETTING.get());
    WOULD.set(false);
    if n == 0 {
        return true;
    }
    let control = MODE.get() == ALT && (step / BLOCK).is_multiple_of(2);
    if control || step.is_multiple_of(n) || u64::from(RUN.get()) + 1 >= n {
        RUN.set(0);
        FULL.set(FULL.get().wrapping_add(1));
        return true;
    }
    RUN.set(RUN.get().wrapping_add(1));
    if MODE.get() == VERIFY {
        FULL.set(FULL.get().wrapping_add(1));
        SKIPPABLE.set(SKIPPABLE.get().wrapping_add(1));
        WOULD.set(true);
        return true;
    }
    WORK.set(WORK.get().wrapping_add(1));
    false
}

/// Resolve the `X4MP_CHECK_STRIDE` environment buffer (`n == 0` unset defaults to `(DEFAULT_STRIDE, PLAIN)`;
/// `"0"` or invalid text disables striding).
pub fn resolve(n: usize, text: &[u8]) -> (u32, u8) {
    if n == 0 {
        (DEFAULT_STRIDE, PLAIN)
    } else if n >= text.len() {
        (0, PLAIN)
    } else {
        parse(&text[..n])
    }
}

/// The step's checks begin: the setting read at the first step; true when they run in full.
pub fn open(step: u64) -> bool {
    if !READ.get() {
        let mut text = [0u8; 16];
        let n = crate::perf::switches::setting(c"X4MP_CHECK_STRIDE", &mut text) as usize;
        let (stride, mode) = resolve(n, &text);
        configure(stride, mode);
    }
    let full = full_at(step);
    OPEN.set(full);
    full
}

/// The step's checks are over (passed, or strided out).
pub fn close() {
    OPEN.set(false);
    WOULD.set(false);
}

/// The stop: one inside a verify step's checks that N would have strided out is counted (it would come later).
pub fn stop() {
    if OPEN.get() && WOULD.get() {
        LATE.set(LATE.get().wrapping_add(1));
    }
    close();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The setting's forms; anything else is off, and unset defaults to 16.
    #[test]
    fn parse_takes_n_alt_n_and_verify_n_only() {
        assert_eq!(parse(b"8"), (8, PLAIN));
        assert_eq!(parse(b"alt16"), (16, ALT));
        assert_eq!(parse(b"verify8"), (8, VERIFY));
        assert_eq!(parse(b"64"), (64, PLAIN));
        for bad in [&b""[..], b"1", b"65", b"0008", b"8x", b"alt", b"verify", b"alt1", b"-8", b"off"] {
            assert_eq!(parse(bad), (0, PLAIN), "{bad:?}");
        }
        assert_eq!(resolve(0, &[0u8; 16]), (DEFAULT_STRIDE, PLAIN));
        assert_eq!(resolve(1, b"0\0\0\0"), (0, PLAIN));
        assert_eq!(resolve(5, b"alt16\0"), (16, ALT));
        assert_eq!(resolve(7, b"verify8\0"), (8, VERIFY));
        assert_eq!(resolve(16, &[b'8'; 16]), (0, PLAIN));
    }

    /// Plain 8, alt8 and verify8 over the steps as C's test_check_split; one test (the state is shared).
    #[test]
    fn turns_plain_alt_and_verify() {
        configure(0, PLAIN);
        assert!((0..50u64).all(open));
        assert_eq!((FULL.get(), WORK.get()), (0, 0));
        configure(8, PLAIN);
        for step in 0..800u64 {
            assert_eq!(open(step), step.is_multiple_of(8));
            close();
        }
        assert_eq!((FULL.get(), WORK.get(), SKIPPABLE.get()), (100, 700, 0));
        for call in 0..16u64 {
            // the step number stands still: in full every 8th call
            assert_eq!(open(805), call.is_multiple_of(8));
            close();
        }
        assert_eq!((FULL.get(), WORK.get()), (102, 714));
        configure(8, ALT);
        for step in 0..1200u64 {
            let control = (step / BLOCK).is_multiple_of(2);
            assert_eq!(open(step), control || step.is_multiple_of(8));
            close();
        }
        assert_eq!((FULL.get(), WORK.get()), (674, 526));
        configure(8, VERIFY);
        for step in 0..80u64 {
            assert!(open(step));
            if step == 13 || step == 16 {
                stop(); // a stop inside the checks: late only off the turn (13)
            } else {
                close();
            }
        }
        assert_eq!((FULL.get(), WORK.get(), SKIPPABLE.get(), LATE.get()), (80, 0, 70, 1));
        stop(); // outside the checks: not counted
        assert_eq!(LATE.get(), 1);
        configure(0, PLAIN);
    }
}
