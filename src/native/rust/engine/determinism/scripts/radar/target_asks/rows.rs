//! The last rows of a kind, kept in memory: any thread adds one, a desync writes them.
use core::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

/// One row.
struct Kept<const WORDS: usize> {
    /// Its number from 1 on, once the rest stands.
    ready: AtomicU64,
    /// The rest.
    words: [AtomicU64; WORDS],
}

/// The last `ROWS` rows of `WORDS` numbers each; row `n` (from 1) is at `(n - 1) % ROWS`.
pub(super) struct Rows<const WORDS: usize, const ROWS: usize> {
    /// How many there were in this session.
    given: AtomicU64,
    /// The rows.
    kept: [Kept<WORDS>; ROWS],
}

impl<const WORDS: usize, const ROWS: usize> Rows<WORDS, ROWS> {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self {
            given: AtomicU64::new(0),
            kept: [const { Kept { ready: AtomicU64::new(0), words: [const { AtomicU64::new(0) }; WORDS] } };
                ROWS],
        }
    }

    /// A new session.
    pub(super) fn forget(&self) {
        self.kept.iter().for_each(|kept| kept.ready.store(0, Relaxed));
        self.given.store(0, Relaxed);
    }

    /// The number of the newest row.
    pub(super) fn given(&self) -> u64 {
        self.given.load(Relaxed)
    }

    /// One more row (any thread).
    pub(super) fn keep(&self, words: [u64; WORDS]) {
        let n = self.given.fetch_add(1, Relaxed);
        let kept = self.at(n + 1);
        kept.ready.store(0, Relaxed);
        kept.words.iter().zip(words).for_each(|(at, word)| at.store(word, Relaxed));
        kept.ready.store(n + 1, Release);
    }

    /// Where row `n` is, or was.
    fn at(&self, n: u64) -> &Kept<WORDS> {
        &self.kept[((n - 1) % ROWS as u64) as usize]
    }

    /// The numbers of row `n` (from 1); None: there is none, another thread still writes it, or it is no longer kept.
    pub(super) fn words(&self, n: u64) -> Option<&[AtomicU64; WORDS]> {
        if n == 0 {
            return None;
        }
        let kept = self.at(n);
        (kept.ready.load(Acquire) == n).then_some(&kept.words)
    }

    /// `words`, read.
    pub(super) fn read(&self, n: u64) -> Option<[u64; WORDS]> {
        self.words(n).map(|words| words.each_ref().map(|word| word.load(Relaxed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row is read while it is kept.
    #[test]
    fn the_last_rows_are_kept() {
        static ROWS: Rows<2, 3> = Rows::new();
        assert_eq!(ROWS.read(1), None);
        (1..=4).for_each(|n| ROWS.keep([n, n * 10]));
        assert_eq!(ROWS.given(), 4);
        assert_eq!([0, 1, 2, 4, 5].map(|n| ROWS.read(n)), [None, None, Some([2, 20]), Some([4, 40]), None]);
        ROWS.forget();
        assert_eq!((ROWS.given(), ROWS.read(4)), (0, None));
    }
}
