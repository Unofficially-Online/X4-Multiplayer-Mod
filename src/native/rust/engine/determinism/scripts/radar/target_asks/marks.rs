//! Up to which step both PCs were alike: running sums, kept in memory at every `EVERY`th step.
//!
//! A parting is told when a ship has moved elsewhere, and what led to it may lie minutes before. So each kind of row adds
//! to a sum of its own, and a desync writes how the sums stood. The step from which a sum is another one on the two PCs is
//! where to look. That of the orders can part by one PC's own picture code: there a difference that comes once and stays
//! is no fault by itself.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate};

/// Of the answers.
pub(super) const TOLD: usize = 0;
/// Of the orders.
pub(super) const ORDERS: usize = 1;
/// How many sums there are.
const KINDS: usize = 2;
/// A mark each so many steps.
const EVERY: u64 = 16;
/// So many are kept: some 16,000 steps.
const MARKS: u64 = 1024;
/// So many stand in one row.
const IN_ROW: u64 = 32;
/// How a sum goes on.
const PRIME: u64 = 0x100_0000_01b3;

/// The sums (any thread).
static SUMS: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// The marks: their step and the sums' lower halves; the mark of step `s` at `s / EVERY % MARKS` (frame thread).
static KEPT: [Cell<(u64, [u32; KINDS])>; MARKS as usize] =
    [const { Cell::new((0, [0; KINDS])) }; MARKS as usize];
/// The newest mark's step (frame thread).
static NEWEST: Cell<u64> = Cell::new(0);

/// A new session.
pub(super) fn forget() {
    SUMS.iter().for_each(|sum| sum.store(0, Relaxed));
    KEPT.iter().for_each(|mark| mark.set((0, [0; KINDS])));
    NEWEST.set(0);
}

/// `values` of something in step `tick` go into the sum `kind`, whatever their sequence.
pub(super) fn add(kind: usize, tick: u64, values: &[u64]) {
    SUMS[kind].fetch_add(mixed(tick, values), Relaxed);
}

/// `values` behind `seed`, in one number.
pub(super) fn mixed(seed: u64, values: &[u64]) -> u64 {
    let sum = values
        .iter()
        .fold(seed.wrapping_mul(PRIME), |sum, value| (sum ^ value).wrapping_mul(PRIME).rotate_left(23));
    sum ^ sum >> 32
}

/// A step begins (frame thread): how the sums stand after all steps before it.
pub(super) fn step_begin() {
    let tick = gate::tick();
    if tick != 0 && tick.is_multiple_of(EVERY) {
        mark(tick);
    }
}

/// The mark of step `tick`.
fn mark(tick: u64) {
    KEPT[(tick / EVERY % MARKS) as usize].set((tick, SUMS.each_ref().map(|sum| sum.load(Relaxed) as u32)));
    NEWEST.set(tick);
}

/// Row `n` (from 1, the newest marks first): `tick=` the step of its first mark, `every=`, then the marks up to the
/// newest one of the row, `-` where there is none. False: there are no more.
pub(super) fn write(n: u64, row: &mut Row<'_>) -> bool {
    let newest = NEWEST.get() / EVERY;
    if n == 0 || n > MARKS / IN_ROW || newest == 0 || (n - 1) * IN_ROW >= newest {
        return false;
    }
    let last = newest - (n - 1) * IN_ROW;
    let first = last.saturating_sub(IN_ROW - 1).max(1);
    row.u64("tick", first * EVERY).u64("every", EVERY).key("sums");
    for at in first..=last {
        let (tick, sums) = KEPT[(at % MARKS) as usize].get();
        if tick != at * EVERY {
            row.append_text("-,");
            continue;
        }
        for (kind, sum) in sums.into_iter().enumerate() {
            row.append_text(if kind == 0 { "" } else { "/" }).append_hex(sum);
        }
        row.append_text(",");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sum does not care for the sequence inside it, and knows the step, each value and its place.
    #[test]
    fn a_sum_knows_its_values() {
        assert_ne!(mixed(1, &[2, 3]), mixed(1, &[3, 2]));
        assert_ne!(mixed(1, &[2]), mixed(2, &[2]));
        assert_ne!(mixed(1, &[2, 1 << 63]), mixed(1, &[2, 0]));
    }

    /// The newest marks come first, a row never holds an older session's or a skipped step's, and there is an end.
    #[test]
    fn marks_are_written_newest_first() {
        let holds = |n: u64, parts: &[&[u8]]| {
            let mut out = [0u8; 1024];
            let is_there = write(n, &mut Row::begin(&mut out));
            let has = |part: &&[u8]| out.windows(part.len()).any(|at| at == *part);
            is_there.then(|| (parts.iter().all(has), out.iter().filter(|&&byte| byte == b',').count()))
        };
        forget();
        assert_eq!(holds(1, &[]), None);
        (1..=40).filter(|&at| at != 39).for_each(|at| mark(at * EVERY));
        assert_eq!(holds(1, &[b"tick=144 every=16 sums=", b",-,"]), Some((true, IN_ROW as usize)));
        assert_eq!(holds(2, &[b"tick=16 every=16 "]), Some((true, 8)));
        assert_eq!(holds(3, &[]), None);
        (41..=MARKS + 40).for_each(|at| mark(at * EVERY));
        assert!(holds(MARKS / IN_ROW, &[]).is_some());
        assert_eq!(holds(MARKS / IN_ROW + 1, &[]), None);
        forget();
    }
}
