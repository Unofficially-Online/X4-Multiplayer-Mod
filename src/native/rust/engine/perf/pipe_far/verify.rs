//! X4MP_PIPE_FAR=1: a ship the skip would leave out is updated all the same and compared byte for byte.
use x4::{Address, Ordering::Relaxed, gate};

use super::COUNTERS;

/// X4's Agent, in words (CreateAgent allocates 0xf90 bytes).
const WORDS: usize = 0xf90 / 8;

/// `update` run on `agent`, whose commands go to the list whose size is at `list_size`; every byte it changes counts.
pub(crate) fn run<R>(agent: usize, list_size: Address, update: impl FnOnce() -> R) -> R {
    let at = Address::new(agent);
    let before = at.load_plain::<[u64; WORDS]>();
    let commands = list_size.load_plain::<u64>();
    let result = update();
    COUNTERS.checked.fetch_add(1, Relaxed);
    let after = at.load_plain::<[u64; WORDS]>();
    let changed = before.iter().zip(&after).position(|(x, y)| x != y);
    if changed.is_some() || list_size.load_plain::<u64>() != commands {
        if COUNTERS.wrong.fetch_add(1, Relaxed) == 0 {
            COUNTERS.wrong_tick.store(gate::tick(), Relaxed);
        }
        COUNTERS.wrong_at.store(changed.map_or(u32::MAX, |word| word as u32 * 8), Relaxed);
    }
    result
}
