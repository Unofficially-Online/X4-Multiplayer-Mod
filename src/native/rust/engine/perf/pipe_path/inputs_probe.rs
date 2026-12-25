//! The input probe (X4MP_OWN_PROBE=1 with X4MP_PIPE_PATH; rows only): which bytes of a ship's own objects change
//! between the pass's layout, when Move has not begun, and the ship's update? The agent, its flight model and the
//! front of its component are kept, word by word, before the layout is announced, and compared right before the
//! ship's update. The read bank of every agent is compared once more at the join. A word that changed was written by
//! Move, by the frame thread's stamps or by another ship's update: with the switch at 1 only the last two are left, so
//! the words that 2 names and 1 does not are Move's, and the pass may read them before or after the write.
//! PATH_STAMP row: ip_agent, ip_model, ip_ship before an update and ip_bank at the join, each a list of
//! offset:times:first tick; ip_steps the passes kept.
use core::sync::atomic::{
    AtomicBool, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::{navigation_agent, navigation_controller, pathing_agent, pathing_state};
use x4::{Address, Row, gate, image};

use crate::determinism::navigation::path_parallel::writes_probe;

/// Ships kept in one pass.
pub(crate) const SHIPS: usize = 1024;
/// Words of an agent.
pub(crate) const AGENT: usize = 0xf80 / 8;
/// Words of a flight model.
pub(crate) const MODEL: usize = 0x310 / 8;
/// Words of a component's front.
pub(crate) const SHIP: usize = 0x330 / 8;
/// Words of a pathing-state bank.
const BANK: usize = pathing_state::BANK_SIZE as usize / 8;
/// Words shown of one part in a row.
const SHOWN: usize = 24;
/// The agent's flight model.
pub(crate) const AGENT_MODEL: usize = 0xf10;

/// One kept part of every ship: valid, then its words.
pub(crate) struct Part<const N: usize> {
    /// The object's address when it was kept (0: not kept).
    from: [AtomicU64; SHIPS],
    /// Its words.
    words: [[AtomicU64; N]; SHIPS],
    /// Every word: how often it had changed, and the first tick + 1.
    changed: [[AtomicU64; 2]; N],
}

impl<const N: usize> Part<N> {
    /// Nothing kept.
    pub(crate) const fn new() -> Self {
        Self {
            from: [const { AtomicU64::new(0) }; SHIPS],
            words: [const { [const { AtomicU64::new(0) }; N] }; SHIPS],
            changed: [const { [const { AtomicU64::new(0) }; 2] }; N],
        }
    }

    /// Keep the object at `from` as ship `i`'s.
    pub(crate) fn keep(&self, i: usize, from: Address) {
        self.keep_words(i, from, from.read::<[u64; N]>());
    }

    /// Keep `words`, read at `from` (None: unreadable), as ship `i`'s.
    fn keep_words(&self, i: usize, from: Address, words: Option<[u64; N]>) {
        self.from[i].store(if words.is_some() { from.value() as u64 } else { 0 }, Relaxed);
        for (place, word) in self.words[i].iter().zip(words.iter().flatten()) {
            place.store(*word, Relaxed);
        }
    }

    /// Count the words of ship `i` that are not what was kept; an object replaced since then counts as word 0.
    pub(crate) fn compare(&self, i: usize, now: Address, tick: u64) {
        let from = self.from[i].load(Relaxed);
        if from == 0 {
            return;
        }
        if from != now.value() as u64 {
            self.count(0, tick);
            return;
        }
        if let Some(words) = now.read::<[u64; N]>() {
            self.compare_words(i, &words, tick);
        }
    }

    /// Ship `i`'s object is not the kept one any more, or is dead memory (another virtual table).
    pub(crate) fn replaced(&self, i: usize, now: Address) -> bool {
        let table = now.read::<u64>();
        self.from[i].load(Relaxed) != now.value() as u64 || table != Some(self.words[i][0].load(Relaxed))
    }

    /// Count the words of ship `i` that are not what was kept.
    fn compare_words(&self, i: usize, words: &[u64; N], tick: u64) {
        for (n, (was, is)) in self.words[i].iter().zip(words).enumerate() {
            if was.load(Relaxed) != *is {
                self.count(n, tick);
            }
        }
    }

    /// Word `n` had changed.
    fn count(&self, n: usize, tick: u64) {
        self.changed[n][0].fetch_add(1, Relaxed);
        let _ = self.changed[n][1].compare_exchange(0, tick + 1, Relaxed, Relaxed);
    }

    /// The changed words: offset:times:first tick, the most frequent words first.
    pub(crate) fn list(&self, row: &mut Row<'_>, key: &'static str) {
        row.key(key);
        let (mut below, mut shown) = (u64::MAX, 0);
        while shown < SHOWN {
            let next = self.changed.iter().map(|c| c[0].load(Relaxed)).filter(|&c| c != 0 && c < below).max();
            let Some(times) = next else { break };
            below = times;
            for (n, word) in self.changed.iter().enumerate() {
                if word[0].load(Relaxed) == times && shown < SHOWN {
                    row.append_hex_u64_digits(n as u64 * 8, 3).append_text(":");
                    row.append_u64(times).append_text(":");
                    row.append_u64(word[1].load(Relaxed).wrapping_sub(1)).append_text(",");
                    shown += 1;
                }
            }
        }
        if shown == 0 {
            row.append_text("-");
        }
    }
}

/// The probe is on (the arm).
static ENABLED: AtomicBool = AtomicBool::new(false);
/// The agents.
static AGENTS: Part<AGENT> = Part::new();
/// Their flight models.
static MODELS: Part<MODEL> = Part::new();
/// Their components' fronts.
static OBJECTS: Part<SHIP> = Part::new();
/// Their read banks, compared at the join.
static BANKS: Part<BANK> = Part::new();
/// Passes kept.
static STEPS: AtomicU64 = AtomicU64::new(0);

/// The arm.
pub(super) fn arm(on: bool) {
    let mut value = [0; 4];
    let asked = super::switches::setting(c"X4MP_OWN_PROBE", &mut value) == 1 && value[0] == b'1';
    ENABLED.store(on && asked, Release);
}

/// The agent's read bank.
fn read_bank(agent: Address) -> Address {
    let bank = image::address(navigation_controller::proposed::global::BANK_READ.rva).load_plain::<u32>() & 1;
    agent.offset(pathing_agent::proposed::STATE_SLOTS + bank as usize * pathing_state::BANK_SIZE as usize)
}

/// The object an agent's field points to.
pub(crate) fn at(agent: Address, field: usize) -> Address {
    agent.offset(field).read::<Address>().unwrap_or(Address::NULL)
}

/// The pathing thread, the tasks laid out and Move not begun: every ship's objects.
pub(crate) fn keep() {
    if !ENABLED.load(Relaxed) || !super::keeping() {
        return;
    }
    let mut i = 0;
    writes_probe::each_agent(|agent| {
        if i < SHIPS {
            AGENTS.keep(i, agent);
            MODELS.keep(i, at(agent, AGENT_MODEL));
            OBJECTS.keep(i, at(agent, navigation_agent::COMPONENT));
            BANKS.keep(i, read_bank(agent));
        }
        i += 1;
    });
    STEPS.fetch_add(1, Release);
}

/// A worker, right before task `i`'s update.
#[inline]
pub(crate) fn before_update(i: u32, agent: usize) {
    if !ENABLED.load(Relaxed) || i as usize >= SHIPS {
        return;
    }
    let (i, agent) = (i as usize, Address::new(agent));
    let tick = gate::tick();
    AGENTS.compare(i, agent, tick);
    MODELS.compare(i, at(agent, AGENT_MODEL), tick);
    OBJECTS.compare(i, at(agent, navigation_agent::COMPONENT), tick);
}

/// The frame thread at the join, the banks not swapped.
pub(super) fn at_join() {
    if !ENABLED.load(Relaxed) || STEPS.load(Acquire) == 0 {
        return;
    }
    let mut i = 0;
    writes_probe::each_agent(|agent| {
        if i < SHIPS {
            BANKS.compare(i, read_bank(agent), gate::tick());
        }
        i += 1;
    });
}

/// The lists.
pub(crate) fn status(row: &mut Row<'_>) {
    if !ENABLED.load(Relaxed) {
        return;
    }
    row.u64("ip_steps", STEPS.load(Relaxed));
    AGENTS.list(row, "ip_agent");
    MODELS.list(row, "ip_model");
    OBJECTS.list(row, "ip_ship");
    BANKS.list(row, "ip_bank");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A changed word is counted at its place, with the first tick; a replaced object at word 0.
    #[test]
    fn a_changed_word_names_its_place() {
        static PART: Part<4> = Part::new();
        PART.keep_words(5, Address::new(0x1000), Some([1, 2, 3, 4]));
        PART.compare_words(5, &[1, 2, 3, 4], 7);
        assert!(PART.changed.iter().all(|c| c[0].load(Relaxed) == 0));
        PART.compare_words(5, &[1, 2, 9, 4], 7);
        PART.compare_words(5, &[1, 2, 9, 4], 8);
        assert_eq!([0, 1].map(|n| PART.changed[2][n].load(Relaxed)), [2, 8]);
        PART.compare(5, Address::new(0x2000), 9);
        assert_eq!([0, 1].map(|n| PART.changed[0][n].load(Relaxed)), [1, 10]);
    }
}
