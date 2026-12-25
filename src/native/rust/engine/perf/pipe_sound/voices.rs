//! All voices of X4's sound manager in one number: verify compares it before and after the walk of the player's camera.
//! The manager keeps a tree of sound definitions, each with a tree of its voices.
use x4::Address;
use x4::data::{sound_instance, sound_manager, x4_map, x4_tree_node as node};

/// The voices' tree inside a definition's node: behind the two words of its key.
const INNER: usize = node::KEY + 2 * size_of::<usize>();
/// More nodes than X4 ever has: a walk this long is not one.
const MOST: u64 = 100_000;
/// FNV-1a 64: its offset basis and prime.
const FNV: (u64, u64) = (0xcbf2_9ce4_8422_2325, 0x0100_0000_01b3);

/// The voices at one moment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Seen {
    /// Voices.
    count: u64,
    /// Each one's address, emitter, state and flags, in the trees' order.
    digest: u64,
}

impl Seen {
    /// Voices.
    pub(super) fn count(self) -> u64 {
        self.count
    }

    /// One word more.
    fn add(&mut self, word: u64) {
        self.digest = (self.digest ^ word).wrapping_mul(FNV.1);
    }
}

/// The node behind `at` in key order (the header after the last).
fn next(at: Address) -> Address {
    let mut right = at.offset(node::RIGHT).load_plain::<Address>();
    if !right.is_null() {
        loop {
            let left = right.offset(node::LEFT).load_plain::<Address>();
            if left.is_null() {
                return right;
            }
            right = left;
        }
    }
    let mut at = at;
    loop {
        let parent = at.offset(node::PARENT).load_plain::<Address>();
        if parent.is_null() || parent.offset(node::LEFT).load_plain::<Address>() == at {
            return parent;
        }
        at = parent;
    }
}

/// `visit` for every node of the tree of `header`.
fn each(header: Address, steps: &mut u64, mut visit: impl FnMut(Address, &mut u64)) {
    let mut at = header.offset(x4_map::FIRST).load_plain::<Address>();
    while !at.is_null() && at != header && *steps < MOST {
        *steps += 1;
        visit(at, steps);
        at = next(at);
    }
}

/// All voices of `manager` now. MoveWorker, no update running.
pub(super) fn seen(manager: Address) -> Seen {
    let mut seen = Seen { count: 0, digest: FNV.0 };
    let mut steps = 0;
    each(manager.offset(sound_manager::proposed::VOICE_TREE), &mut steps, |definition, steps| {
        each(definition.offset(INNER), steps, |at, _| {
            let voice = at.offset(node::KEY).load_plain::<Address>();
            seen.count += 1;
            seen.add(voice.value() as u64);
            seen.add(voice.offset(sound_instance::EMITTER).load_plain::<usize>() as u64);
            seen.add(u64::from(voice.offset(sound_instance::proposed::STATE).load_plain::<u32>()));
            seen.add(u64::from(voice.offset(sound_instance::FLAGS).load_plain::<u32>()));
        });
    });
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words of one record of the fixture.
    const WORDS: usize = 0x40;

    /// A voice changes, a voice goes: two different numbers; nothing changed: the same.
    #[test]
    fn a_changed_voice_is_seen() {
        // 0 the manager (its tree at 0x90), 1 a definition with two voices' nodes (2, 3: 3 is 2's right child), 4, 5 voices.
        let mut memory = [[0u64; WORDS]; 6];
        let at = memory.each_mut().map(|record| Address::new(record.as_mut_ptr() as usize));
        let header = at[0].offset(sound_manager::proposed::VOICE_TREE);
        let inner = at[1].offset(INNER);
        let link = |from: Address, field: usize, to: Address| from.offset(field).store_plain(to);
        link(header, node::LEFT, at[1]);
        link(header, x4_map::FIRST, at[1]);
        link(at[1], node::PARENT, header);
        link(inner, node::LEFT, at[2]);
        link(inner, x4_map::FIRST, at[2]);
        link(at[2], node::PARENT, inner);
        link(at[2], node::RIGHT, at[3]);
        link(at[3], node::PARENT, at[2]);
        link(at[2], node::KEY, at[4]);
        link(at[3], node::KEY, at[5]);
        let first = seen(at[0]);
        assert_eq!((first.count(), seen(at[0])), (2, first));
        at[5].offset(sound_instance::proposed::STATE).store_plain(8u32);
        let playing = seen(at[0]);
        assert!(playing != first && playing.count() == 2);
        link(at[2], node::RIGHT, Address::NULL);
        assert_eq!(seen(at[0]).count(), 1);
    }
}
