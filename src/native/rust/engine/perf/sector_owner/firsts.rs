//! What came, how often, in which step first, and which script was at it then: one part of a test's row. What never
//! comes needs no cure yet, and what comes first is the first suspect when two PCs part.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row};

/// Letters of a script's name that are kept.
pub(super) const NAME: usize = 32;
/// Shown in the row at most.
const SHOWN: usize = 32;

/// One of them.
struct First {
    /// X4's number for its word.
    number: AtomicU32,
    /// How often it came; 0: this place is free, and all behind it are.
    times: AtomicU32,
    /// The step it came first in,
    step: AtomicU64,
    /// and the script that was at it then; no letters: a mission.
    script: Cell<[u8; NAME]>,
}

/// Up to `N` of them, in the order they came first. Frame thread only.
pub(super) struct Firsts<const N: usize>([First; N]);

impl<const N: usize> Firsts<N> {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self(
            [const {
                First {
                    number: AtomicU32::new(0),
                    times: AtomicU32::new(0),
                    step: AtomicU64::new(0),
                    script: Cell::new([0; NAME]),
                }
            }; N],
        )
    }

    /// Another session begins.
    pub(super) fn forget(&self) {
        self.0.iter().for_each(|own| own.times.store(0, Relaxed));
    }

    /// `number` came in the step `tick`; `script` names who was at it. One more than there are places for is left out.
    pub(super) fn add(&self, number: u32, tick: u64, script: impl FnOnce() -> [u8; NAME]) {
        for own in &self.0 {
            let times = own.times.load(Relaxed);
            if times == 0 {
                own.number.store(number, Relaxed);
                own.step.store(tick, Relaxed);
                own.script.set(script());
            } else if own.number.load(Relaxed) != number {
                continue;
            }
            own.times.store(times.saturating_add(1), Relaxed);
            return;
        }
    }

    /// `count`: how many there are; `list`: each as `number:times@first step:script`, the earliest first.
    pub(super) fn show(&self, row: &mut Row<'_>, [count, list]: [&str; 2]) {
        let came = || self.0.iter().take_while(|own| own.times.load(Relaxed) != 0);
        row.uint(count, came().count() as u32);
        row.key(list);
        for (i, own) in came().take(SHOWN).enumerate() {
            let script = own.script.get();
            let letters = script.iter().position(|&letter| letter == 0).unwrap_or(NAME);
            if i > 0 {
                row.append_char(b'+');
            }
            row.append_hex(own.number.load(Relaxed)).append_char(b':').append_uint(own.times.load(Relaxed));
            row.append_char(b'@').append_u64(own.step.load(Relaxed));
            row.append_char(b':').append_chars(&script[..letters]);
        }
    }
}
