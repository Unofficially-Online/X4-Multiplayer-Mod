//! A mission's or an offer's lasting name, for games with dynamic sector loading (X4MP_SPLIT_ATTENTION=2). There
//! each PC makes objects the others do not, so a cue made later has another runtime ID on every PC. What is the
//! same everywhere: which cue of which script it is, where it hangs under its root instance, who created that
//! instance, and when. Of several alike, the how-manieth of how many, in the order they were made.
//! A name fits one entry or none, and none when this PC has another number of them: a mission is never guessed.
use x4::data::cue;
use x4::lockstep::mix;

use super::types::REF;

/// Our bound on the parents from a cue up to its root instance (the join's CUE_DEPTH).
const PARENTS: u32 = 64;
/// Our bound on the creators from a root instance up to a static cue (the join's CUE_CREATORS).
const CREATORS: u32 = 8;
/// Our bound on a cue vector's entries (more: it is not read).
const VECTOR_MAX: usize = 1 << 20;
/// Entries of X4's offer or mission list that get a name (a busy save has under 200).
pub const LIST_MAX: usize = 1024;
/// Which of X4's two lists an entry is in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum List {
    /// The open offers.
    Offers,
    /// The accepted missions.
    Missions,
}

/// The memory a name is read from: X4's, or a test's.
pub struct World<'a> {
    /// A pointer-sized word, None when unreadable.
    pub word: &'a dyn Fn(usize) -> Option<usize>,
    /// A static cue's path key (determinism/scripts/md/cue_name), None when it has none.
    pub path: &'a dyn Fn(usize) -> Option<u64>,
    /// A key of a time as a save writes it (six digits): a joiner has no more of them, so a name uses no more.
    pub time: &'a dyn Fn(f64) -> u64,
    /// MD::Cue's vtable.
    pub vtable: usize,
}

/// An entry of a list: its cue's runtime ID on this PC and its place (`read_cue`; 0: unreadable, it has no name).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Entry {
    /// The runtime ID.
    pub id: u64,
    /// The place.
    pub place: u64,
}

/// A name as it travels: 8 and 4 bytes, the size of a cue reference.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Name {
    /// The place and the list.
    pub key: u64,
    /// Which one of the entries with this key, by the order they were made, and (from bit 16) how many there are.
    pub alike: u32,
}

impl Name {
    /// The name in a reference's bytes.
    pub fn from_reference(bytes: &[u8; REF]) -> Self {
        let (key, alike) = bytes.split_at(size_of::<u64>());
        Self {
            key: u64::from_le_bytes(key.try_into().unwrap_or_default()),
            alike: u32::from_le_bytes(alike.try_into().unwrap_or_default()),
        }
    }
}

/// The index of `item` in the pointer vector (begin, end) at `at`.
fn index_in(world: &World<'_>, at: usize, item: usize) -> Option<usize> {
    let begin = (world.word)(at)?;
    let end = (world.word)(at.wrapping_add(size_of::<usize>()))?;
    let bytes = end.checked_sub(begin)?;
    if bytes % size_of::<usize>() != 0 || bytes / size_of::<usize>() > VECTOR_MAX {
        return None;
    }
    (0..bytes / size_of::<usize>()).find(|i| (world.word)(begin + i * size_of::<usize>()) == Some(item))
}

/// The place of the cue at `at`: its script, its way up to its root instance, when that began and what made it. None
/// when anything on the way is unreadable.
pub fn read_cue(world: &World<'_>, at: usize) -> Option<u64> {
    place_of(world, at, 0)
}

/// `read_cue` with the creators walked so far.
fn place_of(world: &World<'_>, at: usize, creators: u32) -> Option<u64> {
    if (world.word)(at)? != world.vtable {
        return None;
    }
    let definition = (world.word)(at + cue::DEFINITION).filter(|&d| d != 0)?;
    let script = (world.path)(definition)?;
    if definition == at {
        return Some(mix(script) | 1); // a static cue: there is one
    }
    let root = (world.word)(at + cue::ROOT).filter(|&r| r != 0)?;
    let (mut path, mut level, mut levels) = (0u64, at, 0u32);
    while level != root {
        levels += 1;
        let parent = (world.word)(level + cue::PARENT).filter(|&p| p != 0 && levels <= PARENTS)?;
        let slot = index_in(world, parent + cue::SUB_CUES, level)?;
        path = mix(path ^ (slot as u64 + 1));
        level = parent;
    }
    let creator = (world.word)(root + cue::CREATOR).filter(|&c| c != 0)?;
    index_in(world, creator + cue::CREATED_INSTANCES, root)?; // it lives: its list still holds this instance
    if creators == CREATORS {
        return None;
    }
    let maker = place_of(world, creator, creators + 1)?;
    let born = (world.time)(f64::from_bits((world.word)(root + cue::ACTIVATION)? as u64));
    Some(mix(mix(mix(script ^ path) ^ born) ^ maker) | 1)
}

/// A place in one of the lists, as names carry it.
pub fn key_of(list: List, place: u64) -> u64 {
    mix(place ^ if list == List::Offers { 0x5e } else { 0xa1 })
}

/// The name of entry `at` of a list.
pub fn name_of(list: List, entries: &[Entry], at: usize) -> Option<Name> {
    let own = *entries.get(at)?;
    if own.place == 0 {
        return None;
    }
    let (mut count, mut before) = (0u32, 0u32);
    for entry in entries.iter().filter(|e| e.place == own.place) {
        count += 1;
        before += u32::from(entry.id < own.id);
    }
    Some(Name { key: key_of(list, own.place), alike: before | count << 16 })
}

/// The entry of a list with this name; None when there is none, or another number of its kind here.
pub fn find(list: List, entries: &[Entry], name: Name) -> Option<u64> {
    (0..entries.len()).find(|&at| name_of(list, entries, at) == Some(name)).map(|at| entries[at].id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUE: usize = 0x240;
    const VTABLE: usize = 0x2c7_5170;

    /// A small MD world: cues at CUE-sized places, their vectors behind them.
    struct Script {
        words: [usize; 4096],
        next: usize,
    }

    impl Script {
        fn new() -> Self {
            Self { words: [0; 4096], next: 0x4000 }
        }
        fn set(&mut self, at: usize, value: usize) {
            self.words[at / 8] = value;
        }
        /// A pointer vector's three words at `at` and its items.
        fn list(&mut self, at: usize, items: &[usize]) {
            let begin = self.next;
            for (i, &item) in items.iter().enumerate() {
                self.set(begin + 8 * i, item);
            }
            self.next += 8 * items.len();
            let end = self.next;
            self.set(at, begin);
            self.set(at + 8, end);
        }
        fn fixed(&mut self, at: usize) {
            self.set(at, VTABLE);
            self.set(at + cue::DEFINITION, at);
        }
        /// An instance of `definition` under `root` (its own parent), made by `creator` at `born`.
        fn made(&mut self, at: usize, definition: usize, root: usize, creator: usize, born: f64) {
            self.set(at, VTABLE);
            self.set(at + cue::DEFINITION, definition);
            self.set(at + cue::ROOT, root);
            self.set(at + cue::PARENT, if at == root { 0 } else { root });
            self.set(at + cue::CREATOR, creator);
            self.set(at + cue::ACTIVATION, born.to_bits() as usize);
        }
        fn read(&self, at: usize) -> Option<u64> {
            let word = |at: usize| self.words.get(at / 8).copied();
            let path = |at: usize| Some(0x9000 + at as u64);
            // the six digits, here by arithmetic: X4's CRT writes them in the game (names_find)
            let time = |time: f64| (time * if time < 1e4 { 100.0 } else { 1.0 } + 0.5) as u64;
            read_cue(&World { word: &word, path: &path, time: &time, vtable: VTABLE }, at)
        }
    }

    /// The manager (static) made one mission's root; the offer's cue is its second sub-cue. Extra instances the other
    /// PC made before it (`extra`) change neither its place nor its birth.
    fn offer(base: usize, extra: usize, born: f64) -> u64 {
        let mut s = Script::new();
        let (manager, library, offer_def) = (CUE, 2 * CUE, 3 * CUE);
        let (root, first, second) = (base, base + CUE, base + 2 * CUE);
        s.fixed(manager);
        s.fixed(library);
        s.fixed(offer_def);
        s.made(root, library, root, manager, born);
        s.made(second, offer_def, root, 0, 0.0);
        s.list(root + cue::SUB_CUES, &[first, second]);
        let mut made = [0usize; 8];
        for (i, m) in made.iter_mut().enumerate().take(extra) {
            *m = 0x10_0000 + i;
        }
        made[extra] = root;
        s.list(manager + cue::CREATED_INSTANCES, &made[..=extra]);
        s.read(second).expect("the offer's cue")
    }

    /// Another address, another number of instances before it: the same place on both PCs; another time, another place.
    #[test]
    fn a_cue_has_the_same_place_on_every_pc() {
        assert_eq!(offer(0x1000, 0, 5390.32), offer(0x1800, 5, 5390.32));
        assert_ne!(offer(0x1000, 0, 5390.32), offer(0x1000, 0, 5391.82));
    }

    /// A joiner's time comes from the save's six digits: 123456.35 is 123456 there, and the place stays.
    #[test]
    fn a_joiner_with_a_saves_time_has_the_same_place() {
        assert_eq!(offer(0x1000, 0, 123_456.35), offer(0x1000, 0, 123_456.0));
        assert_ne!(offer(0x1000, 0, 123_456.35), offer(0x1000, 0, 123_457.0));
    }

    /// A creator whose list no longer holds the instance, or a cue of another kind, gives no name.
    #[test]
    fn a_broken_chain_has_no_place() {
        let mut s = Script::new();
        s.fixed(CUE);
        s.fixed(2 * CUE);
        s.made(0x1000, 2 * CUE, 0x1000, CUE, 1.0);
        s.list(CUE + cue::CREATED_INSTANCES, &[]);
        assert_eq!(s.read(0x1000), None);
        s.set(0x1000, VTABLE + 8);
        assert_eq!(s.read(0x1000), None);
    }

    fn entry(id: u64, place: u64) -> Entry {
        Entry { id, place }
    }

    /// The two PCs of the red game: other IDs, eleven more offers on the second. Every offer both have is found under
    /// the other PC's name with this PC's own ID, and one only the second PC has is found nowhere on the first.
    #[test]
    fn an_offer_is_found_by_its_name_not_its_id() {
        let one = [entry(2_099_967, 71), entry(2_099_000, 72), entry(2_098_000, 73)];
        let two = [entry(2_225_000, 72), entry(2_226_000, 90), entry(2_231_000, 73), entry(2_231_808, 71)];
        for (at, own) in one.iter().enumerate() {
            let name = name_of(List::Offers, &one, at).expect("a name");
            let there = two.iter().find(|e| e.place == own.place).expect("the other PC's").id;
            assert_eq!(find(List::Offers, &two, name), Some(there));
            assert_eq!(find(List::Offers, &one, name), Some(own.id));
            assert_eq!(find(List::Missions, &two, name), None);
        }
        let alone = name_of(List::Offers, &two, 1).expect("a name");
        assert_eq!(find(List::Offers, &one, alone), None);
    }

    /// Alike offers of one step go by the order they were made; with another number of them on the other PC none is
    /// taken for another.
    #[test]
    fn alike_offers_keep_their_order_and_never_swap() {
        let one = [entry(12, 7), entry(10, 7), entry(11, 7)];
        let two = [entry(30, 7), entry(31, 7), entry(35, 7)];
        let second = name_of(List::Offers, &one, 2).expect("a name");
        assert_eq!(second.alike, 1 | 3 << 16);
        assert_eq!(find(List::Offers, &two, second), Some(31));
        assert_eq!(find(List::Offers, &two[..2], second), None);
    }

    /// An entry without a place has no name and is nobody's.
    #[test]
    fn an_unreadable_entry_has_no_name() {
        let list = [entry(5, 0)];
        assert_eq!(name_of(List::Offers, &list, 0), None);
        assert_eq!(find(List::Offers, &list, Name::default()), None);
    }
}
