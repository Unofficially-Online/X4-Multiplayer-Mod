//! The scripts that are to hear an event kept back (`events`), each list of them once. X4 hands one signal to the galaxy to
//! every mission script that waits for any signal to it, and the next signal to the same ones.
//! MEASURED (s69-long): 95,000 times a script was to hear one of 1,500 events within 2,200 steps, five words each, and the
//! store was full to nine tenths, as a sector's carry came round after 4,000 steps, not after 600.
//! Goal: how long an event waits for its sector's carry is no question of room.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::Cell;

/// Lists one after the other in `N` words: how many words follow, then those.
pub(super) struct Lists<const N: usize> {
    /// The lists.
    words: [Cell<u32>; N],
    /// Words in use.
    used: AtomicUsize,
    /// Where the list asked for last begins; 0, where the first one does, when that is no longer known.
    recent: AtomicUsize,
    /// Lists written down in the session.
    made: AtomicU64,
    /// Words in use at most.
    most: AtomicU64,
}

/// Two lists name the same scripts in the same order.
fn same(a: &[Cell<u32>], b: &[Cell<u32>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.get() == b.get())
}

impl<const N: usize> Lists<N> {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self {
            words: [const { Cell::new(0) }; N],
            used: AtomicUsize::new(0),
            recent: AtomicUsize::new(0),
            made: AtomicU64::new(0),
            most: AtomicU64::new(0),
        }
    }

    /// No event names one any longer.
    pub(super) fn clear(&self) {
        self.used.store(0, Relaxed);
        self.recent.store(0, Relaxed);
    }

    /// Lists written down in the session, and the words in use at most.
    pub(super) fn counts(&self) -> [u64; 2] {
        [&self.made, &self.most].map(|count| count.load(Relaxed))
    }

    /// The list at `place`; empty when none begins there.
    pub(super) fn at(&self, place: usize) -> &[Cell<u32>] {
        let used = self.words.get(..self.used.load(Relaxed)).unwrap_or_default();
        let own = used.get(place..).and_then(<[_]>::split_first);
        own.and_then(|(words, rest)| rest.get(..words.get() as usize)).unwrap_or_default()
    }

    /// Where the list `own` stands, written down when it is new; None: there is no room for it.
    pub(super) fn place(&self, own: &[Cell<u32>]) -> Option<usize> {
        let used = self.used.load(Relaxed);
        let is_own = |&place: &usize| place < used && same(self.at(place), own);
        let mut next = 0;
        let mut places = core::iter::from_fn(|| {
            let place = next;
            next += self.at(place).len() + 1;
            (place < used).then_some(place)
        });
        let known = Some(self.recent.load(Relaxed)).filter(is_own).or_else(|| places.find(is_own));
        let place = if let Some(place) = known {
            place
        } else {
            let (words, rest) = self.words.get(used..used + 1 + own.len())?.split_first()?;
            words.set(own.len() as u32);
            rest.iter().zip(own).for_each(|(to, word)| to.set(word.get()));
            self.used.store(used + 1 + own.len(), Relaxed);
            self.made.fetch_add(1, Relaxed);
            self.most.fetch_max((used + 1 + own.len()) as u64, Relaxed);
            used
        };
        self.recent.store(place, Relaxed);
        Some(place)
    }

    /// More than half of the words are in use: time to look for lists nobody names.
    pub(super) fn is_half_full(&self) -> bool {
        self.used.load(Relaxed) > N / 2
    }

    /// Only the lists stay whose place is `named`; one that moves to the front is `moved` from its place to another.
    pub(super) fn tidy(&self, named: impl Fn(usize) -> bool, moved: impl Fn(usize, usize)) {
        let used = self.used.load(Relaxed);
        let (mut from, mut to) = (0, 0);
        while from < used {
            let words = self.at(from).len() + 1;
            if named(from) {
                if to != from {
                    (0..words).for_each(|i| self.words[to + i].set(self.words[from + i].get()));
                    moved(from, to);
                }
                to += words;
            }
            from += words;
        }
        self.used.store(to, Relaxed);
        self.recent.store(0, Relaxed);
    }
}
