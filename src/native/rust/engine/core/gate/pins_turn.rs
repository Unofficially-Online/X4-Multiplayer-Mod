//! Cut 3: the frame's pin checks in turns (X4MP_PIN_STRIDE=<N> or alt<N>, N 2..64; unset: 16; `=0` off), C's pins.h twin.
//! X4's code bytes do not change in a game. Inside the frame's checks (a `Scope`, the main thread only) a pin
//! that passed a full check answers true again for its next N-1 calls, then is checked in full. Each pin counts its
//! own calls, so whichever turn its module checks on, every pin is checked in full at least once in any N of its
//! calls; its first full pass is offset by its slot, which spreads one frame's full checks over N frames. A failed
//! pin is checked in full at every call; outside the frame's checks every call is full. The modules' failure flags
//! are not pins: they stay checked every frame. 'alt<N>' takes blocks of BLOCK checked frames off and on in turn,
//! off first (the control). Counters: pin_stride, pin_stride_full, pin_stride_skipped, pin_stride_gap (FRAME_TIMING).
use core::sync::atomic::Ordering::Relaxed;

use x4::{Address, Cell, os};

use super::state;

/// The turn table's slots (a power of two).
const SLOTS: usize = 1024;
/// The slots one key probes.
const PROBES: usize = 32;
/// Checked frames in one block of 'alt'.
pub const BLOCK: u64 = 300;
/// The largest stride.
pub const MAX: u32 = 64;
/// Default pin-check stride when `X4MP_PIN_STRIDE` is unset.
pub const DEFAULT_STRIDE: u32 = 16;

/// One pin's turn: its key (address, length, the caller's expected text's address) and counts.
pub struct Turn {
    /// The pin's address (0: a free slot).
    data: Cell<usize>,
    /// The address of the caller's expected text.
    expected: Cell<usize>,
    /// The pin's length.
    length: Cell<u32>,
    /// Calls still answered from the last full pass.
    left: Cell<u32>,
    /// Calls answered since the last full check.
    since: Cell<u32>,
    /// The last full check passed.
    passed: Cell<bool>,
}

impl Turn {
    /// A free slot.
    const fn empty() -> Turn {
        Turn {
            data: Cell::new(0),
            expected: Cell::new(0),
            length: Cell::new(0),
            left: Cell::new(0),
            since: Cell::new(0),
            passed: Cell::new(false),
        }
    }
}

/// The turn table (the main thread only, inside the frame's checks).
static TURNS: [Turn; SLOTS] = [const { Turn::empty() }; SLOTS];
/// The setting: N (0 off), alternate, read once.
static SETTING: Cell<u32> = Cell::new(0);
/// 'alt<N>': blocks off and on.
static ALTERNATE: Cell<bool> = Cell::new(false);
/// The setting was read.
static READ: Cell<bool> = Cell::new(false);
/// The thread inside the frame's checks; 0 outside.
static THREAD: Cell<u32> = Cell::new(0);

/// (N, alternate) from "8" or "alt8" (2..MAX); (0, false) for anything else.
pub fn parse(text: &[u8]) -> (u32, bool) {
    let (digits, alternate) = match text.strip_prefix(b"alt") {
        Some(rest) => (rest, true),
        None => (text, false),
    };
    if digits.is_empty() || digits.len() > 3 || !digits.iter().all(u8::is_ascii_digit) {
        return (0, false);
    }
    let n = digits.iter().fold(0u32, |n, &d| n * 10 + u32::from(d - b'0'));
    if (2..=MAX).contains(&n) { (n, alternate) } else { (0, false) }
}

/// The stride of the checked frame `calls` (gate_check_calls) under (n, alternate): off in the even blocks of alt.
pub fn stride_at(n: u32, alternate: bool, calls: u64) -> u32 {
    if alternate && (calls / BLOCK).is_multiple_of(2) { 0 } else { n }
}

/// Resolve the `X4MP_PIN_STRIDE` environment buffer (`n == 0` unset defaults to `(DEFAULT_STRIDE, false)`;
/// `"0"` or invalid text disables striding).
pub fn resolve(n: usize, text: &[u8]) -> (u32, bool) {
    if n == 0 {
        (DEFAULT_STRIDE, false)
    } else if n >= text.len() {
        (0, false)
    } else {
        parse(&text[..n])
    }
}

/// The frame's checks: open while it lives (on this thread), closed when dropped (any return).
pub struct Scope;

impl Scope {
    /// Opens the checks of the checked frame `calls`, reading the setting at the first one.
    pub fn open(calls: u64) -> Scope {
        if !READ.get() {
            let mut text = [0u8; 16];
            let n = crate::perf::switches::setting(c"X4MP_PIN_STRIDE", &mut text) as usize;
            let (stride, alternate) = resolve(n, &text);
            configure(stride, alternate);
        }
        let stride = stride_at(SETTING.get(), ALTERNATE.get(), calls);
        state::PIN_STRIDE.set(stride);
        THREAD.set(if stride != 0 { os::thread_id() } else { 0 });
        Scope
    }
}

impl Drop for Scope {
    /// Closes the frame-check pin-turn scope on the current thread.
    fn drop(&mut self) {
        THREAD.set(0);
    }
}

/// The setting as given (tests; the first Scope::open reads the environment otherwise).
pub fn configure(stride: u32, alternate: bool) {
    SETTING.set(stride);
    ALTERNATE.set(alternate);
    READ.set(true);
}

/// The pin's turn inside the frame's checks; None outside them, with the stride off, or with no free slot.
pub fn turn_of(data: Address, length: u32, expected: usize) -> Option<&'static Turn> {
    let thread = THREAD.get();
    if thread == 0 || os::thread_id() != thread {
        return None;
    }
    let key = data.value();
    // The address is mixed before the XOR: an address and its expected text's address that share low bits would
    // otherwise cancel them, and many pins would meet in one probe run (as C's pin_turn_of).
    let x = ((key as u64).wrapping_mul(0xff51_afd7_ed55_8ccd) ^ (u64::from(length) << 48) ^ expected as u64)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mut slot = (x >> 54) as usize & (SLOTS - 1);
    for _ in 0..PROBES {
        let turn = &TURNS[slot];
        if turn.data.get() == 0 {
            turn.data.set(key);
            turn.length.set(length);
            turn.expected.set(expected);
            return Some(turn);
        }
        if turn.data.get() == key && turn.length.get() == length && turn.expected.get() == expected {
            return Some(turn);
        }
        slot = (slot + 1) & (SLOTS - 1);
    }
    None
}

/// True when the pin answers from its last full pass (counted); false when it is due a full check.
pub fn answered(turn: &Turn) -> bool {
    if !turn.passed.get() || turn.left.get() == 0 {
        return false;
    }
    turn.left.set(turn.left.get() - 1);
    turn.since.set(turn.since.get() + 1);
    state::PIN_STRIDE_SKIPPED.fetch_add(1, Relaxed);
    true
}

/// A full check of the pin ended with `ok`: its gap is counted, its next full check is due in N calls (the first
/// one's offset by its slot).
pub fn checked(turn: &Turn, ok: bool) {
    state::PIN_STRIDE_FULL.fetch_add(1, Relaxed);
    let gap = i64::from(turn.since.get()) + 1;
    if turn.passed.get() && gap > state::PIN_STRIDE_GAP.load(Relaxed) {
        state::PIN_STRIDE_GAP.store(gap, Relaxed);
    }
    let stride = state::PIN_STRIDE.get().max(1);
    let slot = (turn as *const Turn as usize - TURNS.as_ptr() as usize) / core::mem::size_of::<Turn>();
    let left = if !ok {
        0
    } else if turn.passed.get() {
        stride - 1
    } else {
        slot as u32 % stride
    };
    turn.left.set(left);
    turn.passed.set(ok);
    turn.since.set(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies `parse` accepts only valid N and altN stride strings, and `resolve` defaults unset to 16.
    #[test]
    fn parse_takes_n_and_alt_n_only() {
        assert_eq!(parse(b"8"), (8, false));
        assert_eq!(parse(b"alt8"), (8, true));
        assert_eq!(parse(b"64"), (64, false));
        for bad in [&b""[..], b"1", b"0", b"65", b"alt", b"alt1", b"8x", b"x8", b"-8", b"0008"] {
            assert_eq!(parse(bad), (0, false), "{bad:?}");
        }
        assert_eq!(resolve(0, &[0u8; 16]), (DEFAULT_STRIDE, false));
        assert_eq!(resolve(1, b"0\0\0\0"), (0, false));
        assert_eq!(resolve(2, b"16\0\0"), (16, false));
        assert_eq!(resolve(4, b"alt8\0\0"), (8, true));
        assert_eq!(resolve(16, &[b'8'; 16]), (0, false));
    }

    /// Verifies alternating mode starts off and toggles per block.
    #[test]
    fn alt_is_off_first_then_on_in_blocks() {
        assert_eq!(stride_at(8, true, 0), 0);
        assert_eq!(stride_at(8, true, BLOCK - 1), 0);
        assert_eq!(stride_at(8, true, BLOCK), 8);
        assert_eq!(stride_at(8, true, 2 * BLOCK), 0);
        assert_eq!(stride_at(8, false, 0), 8);
        assert_eq!(stride_at(0, false, 5), 0);
    }

    /// Verifies 160 pins under stride 8 each run within 8 calls and catch byte changes.
    /// Uses a plain byte array as the synthetic pin target.
    #[test]
    fn every_pin_runs_within_the_stride_and_a_change_is_caught() {
        const PINS: usize = 160;
        const N: u32 = 8;
        static BYTES: [u8; PINS] = [0; PINS];
        configure(N, false);
        let base = BYTES.as_ptr() as usize;
        let mut good = [true; PINS];
        let mut last_full = [0u64; PINS];
        let mut caught_after: Option<u64> = None;
        let (full0, skipped0) =
            (state::PIN_STRIDE_FULL.load(Relaxed), state::PIN_STRIDE_SKIPPED.load(Relaxed));
        for frame in 1..=400u64 {
            if frame == 200 {
                good[77] = false; // the pin's bytes changed
            }
            let _scope = Scope::open(frame);
            for (pin, last) in last_full.iter_mut().enumerate() {
                let turn = turn_of(Address::new(base + pin), 4, 0x1000 + pin).expect("a free slot");
                if answered(turn) {
                    assert!(frame - *last < u64::from(N), "pin {pin} skipped too long at frame {frame}");
                    continue;
                }
                *last = frame;
                checked(turn, good[pin]);
                if !good[pin] && caught_after.is_none() {
                    caught_after = Some(frame - 200);
                }
            }
        }
        assert!(
            state::PIN_STRIDE_GAP.load(Relaxed) <= i64::from(N) && state::PIN_STRIDE_GAP.load(Relaxed) > 1
        );
        let caught = caught_after.expect("the changed pin was caught");
        assert!(caught < u64::from(N), "caught {caught} frames late");
        let full = state::PIN_STRIDE_FULL.load(Relaxed) - full0;
        let skipped = state::PIN_STRIDE_SKIPPED.load(Relaxed) - skipped0;
        assert_eq!(full + skipped, 400 * PINS as i64);
        assert!(full < 400 * PINS as i64 / 6, "full {full}: not about 1 in {N}");
        // Outside the frame's checks every call is full.
        assert!(turn_of(Address::new(base), 4, 0x1000).is_none());
    }
}
