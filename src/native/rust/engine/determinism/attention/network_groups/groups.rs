//! The groups of one network, in memory laid out as X4's: what is over goes, the rest stands in one order.
use x4::crt::CBlock;
use x4::data::mass_traffic_object::proposed as network;
use x4::data::traffic_group::proposed as group;
use x4::data::traffic_quota::proposed as quota;
use x4::data::{r#macro, std_string};
use x4::{Address, lockstep};

use crate::perf::sector_owner::name_for_all;

/// A group as words, sorted by them: what it is, how far it is, the place it had, where it is.
pub(super) type Group = [u64; 4];

/// The two lists in the order in which X4 takes the groups of a network up when it switches it on (0x8aacb0).
const LISTS: [usize; 2] = [network::GROUPS_WAITING, network::GROUPS_USED];
/// An X4 vector's end, behind its first pointer.
const END: usize = 8;
/// Bytes of a pointer in it.
const WORD: usize = size_of::<Address>();
/// Quotas of one group that are looked at, at most,
const QUOTAS: usize = 64;
/// and letters of a name.
const LETTERS: usize = 96;
/// X4's hash of no text, and what it multiplies by.
const HASH: [u64; 2] = [0x811c_9dc5, 0x0100_0193];
/// A time that says always, or never.
pub(super) const ALWAYS: f64 = -1.0;

/// What a network's groups come to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sums {
    /// Groups there are,
    pub(super) groups: u64,
    /// taken away, for they were over,
    pub(super) over: u64,
    /// that stood elsewhere,
    pub(super) moved: u64,
    /// of jobs that had not always run.
    pub(super) begun: u64,
    /// Quotas of something without a name.
    pub(super) nameless: u64,
    /// Made of what the groups are, in their order,
    pub(super) names: u64,
    /// and of how far they are.
    pub(super) states: u64,
}

/// One number made of `all` and `more`.
pub(super) fn with(all: u64, more: u64) -> u64 {
    lockstep::mix(all ^ more)
}

/// X4's own hash of a name.
pub(super) fn hash(name: &[u8]) -> u64 {
    name.iter().fold(HASH[0], |all, &letter| all.wrapping_mul(HASH[1]) ^ i64::from(letter as i8) as u64)
}

/// The hash of the text X4 has at `text`; None: there is none, or it is no text.
pub(super) fn hash_at(text: Address) -> Option<u64> {
    let length = text.offset(std_string::SIZE).read::<usize>().filter(|own| (1..=LETTERS).contains(own))?;
    let room = text.offset(std_string::CAPACITY).read::<usize>().filter(|&room| room >= length)?;
    let is_here = room <= std_string::proposed::INLINE_CAPACITY as usize;
    let first = if is_here { text } else { text.read::<Address>().filter(|own| !own.is_null())? };
    let mut letters = [0; LETTERS];
    first.read_into(&mut letters[..length]).then(|| hash(&letters[..length]))
}

/// What the quota at `at` is of, the same on every PC, and whether that is a job. 0: it has no name.
fn thing(at: Address) -> (u64, bool) {
    let word = at.offset(quota::THING).read::<u64>().unwrap_or(0);
    if word != 0 && hash_at(at.offset(quota::NAME)) == Some(word) {
        return (word, true);
    }
    let name = (word != 0).then(|| hash_at(Address::new(word as usize).offset(r#macro::NAME))).flatten();
    (name.unwrap_or(0), false)
}

/// The two ends of X4's vector at `list`.
fn ends(list: Address) -> [usize; 2] {
    let [first, end] = list.read::<[usize; 2]>().unwrap_or([0; 2]);
    [first, end.max(first)]
}

/// The pointers in X4's vector at `list`.
fn pointers(list: Address) -> impl Iterator<Item = Address> {
    let [first, end] = ends(list);
    (first..end).step_by(WORD).map(|at| Address::new(at).load_plain::<Address>())
}

/// The quotas of the group at `own`.
fn quotas(own: Address) -> impl Iterator<Item = Address> {
    pointers(own.offset(group::QUOTAS)).take(QUOTAS).filter(|at| !at.is_null())
}

/// The group at `at`, the `was`th, and how much of it has no name: its quotas, and the places it is between, which
/// go by what every PC calls them (their runtime IDs differ where a sector had an owner).
pub(super) fn read(at: Address, was: usize) -> (Group, u64) {
    let word = |offset: usize| at.offset(offset).read::<u64>().unwrap_or(0);
    let byte = |offset: usize| u64::from(at.offset(offset).read::<u8>().unwrap_or(0));
    let [mut name, mut state, mut nameless] = [0; 3];
    for own in quotas(at) {
        let [many, used] = own.offset(quota::MANY).read::<[u64; 2]>().unwrap_or([0; 2]);
        let what = thing(own).0;
        nameless += u64::from(what == 0);
        name = with(with(name, what), many);
        state = with(state, used);
    }
    let kinds = u64::from(at.offset(group::KINDS).read::<u16>().unwrap_or(0));
    let mut place = |offset: usize| {
        let own = name_for_all(word(offset));
        nameless += u64::from(own.is_none());
        own.unwrap_or(0)
    };
    let what = [place(group::FROM), place(group::TO), place(group::WHOSE), kinds];
    let how = [word(group::BEGINS), word(group::ENDS), byte(group::GOES), byte(group::LAUNCHED)];
    let name = what.into_iter().fold(name, with);
    ([name, how.into_iter().fold(state, with), was as u64, at.value() as u64], nameless)
}

/// Those `is_gone` takes come off the `list`; how many.
fn sweep(list: Address, is_gone: &mut impl FnMut(Address) -> bool) -> u64 {
    let [first, end] = ends(list);
    let mut free = first;
    for at in (first..end).step_by(WORD) {
        let own = Address::new(at).load_plain::<Address>();
        if !is_gone(own) {
            Address::new(free).store_plain(own);
            free += WORD;
        }
    }
    list.offset(END).store_plain(free);
    ((end - free) / WORD) as u64
}

/// A group of jobs has always run. True: it had not.
fn runs_always(own: Address) -> bool {
    let begins = own.offset(group::BEGINS);
    let is_later = begins.load_plain::<f64>() >= 0.0 && quotas(own).any(|at| thing(at).1);
    if is_later {
        begins.store_plain(ALWAYS);
    }
    is_later
}

/// The groups at `first`, as many as `all`, stand there in their order from now on.
fn order(first: usize, all: &mut [Group]) -> Sums {
    let place = |i: usize| Address::new(first + i * WORD);
    let mut sums = Sums { groups: all.len() as u64, ..Sums::default() };
    for (i, own) in all.iter_mut().enumerate() {
        let at = place(i).load_plain::<Address>();
        sums.begun += u64::from(runs_always(at));
        let (group, nameless) = read(at, i);
        *own = group;
        sums.nameless += nameless;
    }
    all.sort_unstable();
    for (i, own) in all.iter().enumerate() {
        sums.moved += u64::from(own[2] != i as u64);
        place(i).store_plain(Address::new(own[3] as usize));
        sums.names = with(sums.names, own[0]);
        sums.states = with(sums.states, own[1]);
    }
    sums
}

/// The groups of the network at `own`, which is off: what `is_gone` takes goes, all others wait to be taken
/// up, in one order. `insert` is X4's: a vector, the place in it, the first pointer to put there, their end.
/// None: there is no room.
pub(super) fn settle(
    own: Address,
    mut is_gone: impl FnMut(Address) -> bool,
    insert: impl FnOnce(Address, Address, Address, Address),
) -> Option<Sums> {
    let [waiting, used] = LISTS.map(|list| own.offset(list));
    let over = sweep(waiting, &mut is_gone) + sweep(used, &mut is_gone);
    let [first, end] = ends(used);
    if first != end {
        insert(waiting, Address::new(ends(waiting)[1]), Address::new(first), Address::new(end));
        used.offset(END).store_plain(first);
    }
    let [first, end] = ends(waiting);
    let count = (end - first) / WORD;
    if count == 0 {
        return Some(Sums { over, ..Sums::default() });
    }
    let room = CBlock::<Group>::allocate(count)?;
    let sums = room.with_mut(|all| order(first, &mut all[..count]));
    room.free();
    Some(Sums { over, ..sums })
}

/// The groups of the network at `own` as X4 would take them up, each shown to `see`; nothing is changed.
pub(super) fn look(own: Address, mut see: impl FnMut(&Group, Address)) -> Sums {
    let mut sums = Sums::default();
    for (i, at) in LISTS.into_iter().flat_map(|list| pointers(own.offset(list))).enumerate() {
        let (group, nameless) = read(at, i);
        see(&group, at);
        sums.groups += 1;
        sums.nameless += nameless;
        sums.names = with(sums.names, group[0]);
        sums.states = with(sums.states, group[1]);
    }
    sums
}

/// How many pictures the group at `at` wants, and how many of them are through.
pub(super) fn numbers(at: Address) -> [u64; 2] {
    quotas(at).fold([0; 2], |[many, used], own| {
        let [more, through] = own.offset(quota::MANY).read::<[u64; 2]>().unwrap_or([0; 2]);
        [many.saturating_add(more), used.saturating_add(through)]
    })
}
