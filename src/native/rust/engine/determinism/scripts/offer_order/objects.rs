//! Objects as keys, where sectors have owners.
//!
//! X4's tables have such keys in the order of the runtime IDs. What an owned sector made has another runtime ID on
//! every PC (`sector_owner`), so a script that every PC runs would go through its ships another way on each of them. Here
//! a list of nothing but objects gets the order of the keys all PCs share, both for `$table.keys.list` and, before X4
//! sorts it by the values, for `$table.keys.sorted`. `$table.keys.{$n}`, for which X4 makes no list but walks the
//! table's tree, finds the n-th of the same order. An object without such a key stands behind all others, by this PC's
//! own runtime ID: counted, for that is the hole this leaves.
//! Not here: `$table.keys.first`, `.last` and `.random`; no script of X4 asks a table of objects made in play for one.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{universe_id, universe_id_map, value};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::{Address, Row, gate, image, lockstep, os, pin_ok};

use super::{Call, FIRST, KEY, Value, behind, is_everybodys, is_in_step, list, requested};
use crate::determinism::creation::world_identity;
use crate::perf::sector_owner;

/// X4 goes on with a list it made, with what the script asks of it: the answer, the list. False: no such thing.
type GoesOn = extern "C" fn(usize, usize) -> u8;
/// X4 takes a place in a table's tree some keys further: the place, how many.
type Further = extern "C" fn(usize, i32);
/// X4's look for an object: where it keeps them all, the ID, the kind of ID. Null: there is none.
type FindFn = extern "C" fn(Address, u64, u32) -> Address;
/// The kind of a runtime ID.
const RUNTIME: u32 = 4;

/// Where that stands.
const GOES_ON: u32 = 0x00d1_3330;
/// Its call for a table's keys, listed or sorted.
static LISTED: facts::Site = facts::Site::new(0x00ca_79e4, &[], None, GOES_ON, SiteKind::Call, 0);
/// That call, ours.
static CALL: Call = Call::new(&LISTED);
/// Where `Further` stands.
const FURTHER: u32 = 0x00d3_2000;
/// Its only call, from the first key of a table to the n-th.
static COUNTED: facts::Site = facts::Site::new(0x00ca_7b32, &[], None, FURTHER, SiteKind::Call, 0);
/// That call, ours.
static NTH: Call = Call::new(&COUNTED);

/// The type of a script value that is an object; its payload is the runtime ID.
const OBJECT: i32 = value::TYPE_COMPONENT as i32;
/// Objects that are put in order at once. In a longer list each is looked up whenever it is compared; in a longer table
/// the n-th key stays X4's.
const ROOM: usize = 512;

/// The list X4 has just sorted by its values; 0: none. The frame thread's alone.
static SORTED: AtomicUsize = AtomicUsize::new(0);

/// The table last asked for its n-th key: its nodes in our order,
static LINED: [AtomicUsize; ROOM] = [const { AtomicUsize::new(0) }; ROOM];
/// what it was made of (`walk`),
static LINED_OF: AtomicU64 = AtomicU64::new(0);
/// and in which step.
static LINED_IN: AtomicU64 = AtomicU64::new(0);

/// Lists of objects that every PC makes.
static LISTS: AtomicU64 = AtomicU64::new(0);
/// N-th keys every PC asked a table of objects for.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Tables with too many objects for that.
static OVER: AtomicU64 = AtomicU64::new(0);
/// The objects in the lists.
static KEYS: AtomicU64 = AtomicU64::new(0);
/// Those without a shared key, in the lists and found as the n-th.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Those without one that X4 no longer knows: a script may keep such keys for a while.
static GONE: AtomicU64 = AtomicU64::new(0);
/// The shared keys of all these, in our order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The same, in the order of this PC's runtime IDs.
static X4: AtomicU64 = AtomicU64::new(0);
/// Lists and n-th keys that the scripts of owned sectors asked for, which only their owner's PC does.
static OWN: AtomicU64 = AtomicU64::new(0);
/// The longest list.
static MOST: AtomicU64 = AtomicU64::new(0);
/// The nanoseconds all of it took, together, and the longest.
static TOOK: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// One key: behind all others when it has no shared one, that shared one, the runtime ID.
type Key = (bool, u64, u64);

/// The key of `runtime`, whose shared one comes from `key_of`.
fn key(runtime: u64, key_of: impl Fn(u64) -> u64) -> Key {
    let shared = key_of(runtime);
    (shared == 0 && runtime != 0, shared, runtime)
}

/// X4 still knows the object `runtime`.
fn lives(runtime: u64) -> bool {
    let all = image::load_global(&universe_id::global::MAP);
    let find = universe_id_map::function::FIND.as_c_fn::<FindFn>();
    !all.is_null() && !find(all, runtime, RUNTIME).is_null()
}

/// What a list of objects showed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Seen {
    /// Objects without a shared key: those X4 knows, and those that are gone.
    nameless: [u64; 2],
    /// The shared keys as X4 had listed them, and as we do.
    sums: [u64; 2],
}

/// Puts the objects `keys` in the order all PCs share when `ours`, and says what they are.
fn in_order(
    keys: &mut [Value],
    ours: bool,
    key_of: impl Fn(u64) -> u64 + Copy,
    lives: impl Fn(u64) -> bool,
) -> Seen {
    let mut nameless = [0; 2];
    for it in keys.iter().filter(|it| key(it.payload, key_of).0) {
        nameless[usize::from(!lives(it.payload))] += 1;
    }
    let mut room = [(false, 0, 0); ROOM];
    let Some(known) = room.get_mut(..keys.len()) else {
        if ours {
            keys.sort_unstable_by_key(|it| key(it.payload, key_of));
        }
        return Seen { nameless, sums: [0; 2] };
    };
    for (known, it) in known.iter_mut().zip(keys.iter()) {
        *known = key(it.payload, key_of);
    }
    let sum = |keys: &[Key]| keys.iter().fold(0, |sum, key| lockstep::mix(sum ^ key.1));
    let as_x4 = sum(known);
    known.sort_unstable();
    if ours {
        for (it, key) in keys.iter_mut().zip(known.iter()) {
            it.payload = key.2;
        }
    }
    Seen { nameless, sums: [as_x4, sum(known)] }
}

/// Our jumps stand in both calls, or need not.
pub(super) fn arm() -> bool {
    let owner = c"offer_order";
    !sector_owner::requested()
        || pin_ok(&universe_id_map::function::FIND)
            && CALL.take(owner, Code::of(goes_on as GoesOn))
            && NTH.take(owner, Code::of(nth as Further))
}

/// They still do.
pub(super) fn owned() -> bool {
    !sector_owner::requested() || CALL.owned() && NTH.owned()
}

/// X4's calls as they were; false: one did not go back.
pub(super) fn put_back() -> bool {
    CALL.put_back() & NTH.put_back()
}

/// X4 is about to sort the list `keys` by its values.
pub(super) fn sorts(keys: &mut [Value]) {
    if sector_owner::requested() && is_in_step() {
        SORTED.store(keys.as_ptr() as usize, Relaxed);
        orders(keys);
    }
}

/// `keys` in our order, when they are objects.
fn orders(keys: &mut [Value]) {
    if keys.len() < 2 || !keys.iter().all(|key| key.kind == OBJECT) {
        return;
    }
    let began = os::now_ns();
    let seen = in_order(keys, requested() == 1, world_identity::portable_key, lives);
    if is_everybodys() {
        LISTS.fetch_add(1, Relaxed);
        KEYS.fetch_add(keys.len() as u64, Relaxed);
        for (all, nameless) in [&NAMELESS, &GONE].into_iter().zip(seen.nameless) {
            all.fetch_add(nameless, Relaxed);
        }
        for (all, sum) in [&X4, &SUM].into_iter().zip(seen.sums) {
            all.store(lockstep::mix(all.load(Relaxed) ^ sum), Relaxed);
        }
    } else {
        OWN.fetch_add(1, Relaxed);
    }
    MOST.fetch_max(keys.len() as u64, Relaxed);
    took(began);
}

/// What began at `began` is done.
fn took(began: u64) {
    let took = os::now_ns() - began;
    TOOK[0].fetch_add(took, Relaxed);
    TOOK[1].fetch_max(took, Relaxed);
}

/// Goes through the tree whose first node is `first` and shows each node and its object to `each`. How many there are and
/// what they are, in one number; None: other keys than objects.
fn walk(first: Address, mut each: impl FnMut(usize, Address, u64)) -> Option<(usize, u64)> {
    let (mut node, mut count, mut sum) = (first, 0, 1);
    loop {
        let key = node.offset(KEY).load_plain::<Value>();
        if key.kind != OBJECT {
            break;
        }
        each(count, node, key.payload);
        sum = lockstep::mix(lockstep::mix(sum ^ node.value() as u64) ^ key.payload);
        count += 1;
        node = behind(node);
    }
    // the tree itself keeps its first node where a node has its key's type: no object's
    (count != 0 && node.offset(FIRST).load_plain::<Address>() == first).then_some((count, sum))
}

/// The nodes of the tree whose first is `first` stand in `LINED` in `step`, by the keys all PCs share, for what `walk`
/// said they are; false: too many.
fn line_up(first: Address, (count, sum): (usize, u64), step: u64, key_of: impl Fn(u64) -> u64) -> bool {
    if count > ROOM {
        return false;
    }
    if LINED_OF.load(Relaxed) == sum && LINED_IN.load(Relaxed) == step {
        return true;
    }
    let mut room = [((false, 0, 0), 0); ROOM];
    walk(first, |at, node, object| room[at] = (key(object, &key_of), node.value()));
    room[..count].sort_unstable();
    for (place, (_, node)) in LINED.iter().zip(&room[..count]) {
        place.store(*node, Relaxed);
    }
    LINED_OF.store(sum, Relaxed);
    LINED_IN.store(step, Relaxed);
    true
}

/// The node with the n-th key of the tree whose first node is `first`, in `step`, and the object X4 would have found.
/// None: no objects, or too many.
fn find(first: Address, n: usize, step: u64, key_of: impl Fn(u64) -> u64) -> Option<(Address, u64)> {
    let mut x4s = 0;
    let tree = walk(first, |at, _, object| {
        if at == n {
            x4s = object;
        }
    })?;
    if n >= tree.0 {
        return None;
    }
    if !line_up(first, tree, step, key_of) {
        OVER.fetch_add(1, Relaxed);
        return None;
    }
    Some((Address::new(LINED[n].load(Relaxed)), x4s))
}

/// In the place of X4's call: from the first key at `place` to the one `n` further, in our order.
extern "C" fn nth(place: usize, n: i32) {
    let at = Address::new(place);
    let found = || {
        let began = os::now_ns();
        let first = at.load_plain::<Address>();
        let (node, x4s) = find(first, n.try_into().ok()?, gate::tick(), world_identity::portable_key)?;
        let ours = node.offset(KEY).load_plain::<Value>().payload;
        if is_everybodys() {
            ASKED.fetch_add(1, Relaxed);
            for (all, object) in [(&X4, x4s), (&SUM, ours)] {
                let shared = world_identity::portable_key(object);
                all.store(lockstep::mix(all.load(Relaxed) ^ shared), Relaxed);
            }
            if key(ours, world_identity::portable_key).0 {
                let all = if lives(ours) { &NAMELESS } else { &GONE };
                all.fetch_add(1, Relaxed);
            }
        } else {
            OWN.fetch_add(1, Relaxed);
        }
        took(began);
        (requested() == 1).then_some(node)
    };
    if let Some(node) = is_in_step().then(found).flatten() {
        at.store_plain(node);
    } else if let Some(x4s) = image::address(FURTHER).as_c_fn::<Further>() {
        x4s(place, n);
    }
}

/// In the place of X4's call: a list that was not sorted goes into our order.
extern "C" fn goes_on(answer: usize, vector: usize) -> u8 {
    if is_in_step() {
        let [begin, end] = Address::new(vector).load_plain::<[usize; 2]>();
        if SORTED.swap(0, Relaxed) != begin {
            orders(list(begin, end.saturating_sub(begin) / size_of::<Value>()));
        }
    }
    image::address(GOES_ON).as_c_fn::<GoesOn>().map_or(0, |x4s| x4s(answer, vector))
}

/// The counts begin anew with the next session.
pub(super) fn forget() {
    let counts = [&LISTS, &ASKED, &OVER, &KEYS, &NAMELESS, &GONE, &SUM, &X4, &OWN, &MOST, &LINED_OF];
    for count in counts.into_iter().chain(&TOOK) {
        count.store(0, Relaxed);
    }
    SORTED.store(0, Relaxed);
}

/// The status row's fields, where sectors have owners. Alike on every PC, for they count what every PC does: the lists
/// of objects (`ob_lists`), the objects in them (`ob_keys`), the n-th keys asked for (`ob_nth`), what had no shared key
/// (`ob_nameless`, to be 0; `ob_gone`, those X4 no longer knows) and all of them in our order (`ob_sum`). `ob_x4` is the
/// same by this PC's runtime IDs: unlike with a like `ob_sum` = without us two PCs would have gone through them another
/// way. A PC's own: what owned sectors' scripts asked for, tables too long for the n-th key, the longest list, what one
/// of them cost in nanoseconds (mean:longest).
pub(super) fn fields(row: &mut Row<'_>) {
    if !sector_owner::requested() {
        return;
    }
    let counts = [
        ("ob_lists", &LISTS),
        ("ob_keys", &KEYS),
        ("ob_nth", &ASKED),
        ("ob_nameless", &NAMELESS),
        ("ob_gone", &GONE),
        ("ob_own", &OWN),
        ("ob_over", &OVER),
        ("ob_most", &MOST),
    ];
    for (name, count) in counts {
        row.u64(name, count.load(Relaxed));
    }
    row.hex64("ob_sum", SUM.load(Relaxed));
    row.hex64("ob_x4", X4.load(Relaxed));
    let [took, longest] = [0, 1].map(|at: usize| TOOK[at].load(Relaxed));
    let lists = LISTS.load(Relaxed) + ASKED.load(Relaxed) + OWN.load(Relaxed);
    row.u64("ob_ns", took / lists.max(1)).append_text(":").append_u64(longest);
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::super::{ABOVE, LEFT, RIGHT};
    use super::*;

    /// Words of a node.
    const NODE_WORDS: usize = (KEY + size_of::<Value>()) / 8;

    /// The n-th key is the n-th in the shared order, whatever X4's tree looks like, and other keys are left to X4.
    #[test]
    fn the_nth_key_is_the_same_everywhere() {
        // node 2 above 1 and 3; node 0 is the tree itself
        let mut nodes = [[0u64; NODE_WORDS]; 4];
        let place = |nodes: &[[u64; NODE_WORDS]; 4], n: usize| nodes[n].as_ptr() as u64;
        for (n, above, left, right) in [(2, 0, 1, 3), (1, 2, 0, 0), (3, 2, 0, 0)] {
            let below = |n: usize| if n == 0 { 0 } else { place(&nodes, n) };
            let words = [place(&nodes, above), below(left), below(right)];
            for (at, word) in [ABOVE, LEFT, RIGHT].into_iter().zip(words) {
                nodes[n][at / 8] = word;
            }
            nodes[n][KEY / 8] = OBJECT as u64;
            nodes[n][KEY / 8 + 1] = 100 + n as u64;
        }
        let (root, first) = (place(&nodes, 2), place(&nodes, 1));
        nodes[0][LEFT / 8] = root;
        nodes[0][FIRST / 8] = first;
        let first = Address::new(first as usize);
        let shared = |id: u64| [0, 30, 10, 20][(id - 100) as usize];
        let found = [0, 1, 2].map(|n| {
            let (node, x4s) = find(first, n, 5, shared).unwrap();
            (node.offset(KEY).load_plain::<Value>().payload, x4s)
        });
        assert_eq!(found, [(102, 101), (103, 102), (101, 103)]);
        assert!(find(first, 3, 5, shared).is_none());
        // the same table in a later step, when the objects have got other shared keys
        let (node, _) = find(first, 0, 6, |id| id).unwrap();
        assert_eq!(node.offset(KEY).load_plain::<Value>().payload, 101);
        nodes[3][KEY / 8] = 2;
        assert!(find(first, 0, 7, shared).is_none(), "a key that is no object");
    }

    /// The objects with the runtime IDs `ids`.
    fn objects(ids: &[u64]) -> Vec<Value> {
        ids.iter().map(|&payload| Value { kind: OBJECT, pad: 0, payload }).collect()
    }

    /// The shared keys on a PC whose own runtime IDs begin at `own`: the third object has none, nor the fourth.
    fn key_at(own: u64) -> impl Fn(u64) -> u64 + Copy {
        move |id| if id < own { id } else { [900, 20, 0, 0][(id - own) as usize] }
    }

    /// Two PCs with other runtime IDs go through the same objects in the same order.
    #[test]
    fn objects_stand_by_what_all_pcs_know() {
        let shown = |ids: &[u64], own: u64| {
            let mut keys = objects(ids);
            let seen = in_order(&mut keys, true, key_at(own), |id| id != own + 3);
            (keys.iter().map(|it| key_at(own)(it.payload)).collect::<Vec<u64>>(), seen)
        };
        let (here, seen_here) = shown(&[50, 1000, 1001, 1002, 1003], 1000);
        let (there, seen_there) = shown(&[50, 2000, 2001, 2002, 2003], 2000);
        assert_eq!(here, [20, 50, 900, 0, 0]);
        assert_eq!((here, seen_here), (there, seen_there));
        assert_eq!(seen_here.nameless, [1, 1]);
        assert_ne!(seen_here.sums[0], seen_here.sums[1]);
    }

    /// Switched off, the list stays as X4 made it, and is counted; a longer one is put in order all the same.
    #[test]
    fn a_list_stays_or_is_long() {
        let mut keys = objects(&[50, 1001, 40]);
        let seen = in_order(&mut keys, false, key_at(1000), |_| true);
        assert_eq!(keys.iter().map(|it| it.payload).collect::<Vec<u64>>(), [50, 1001, 40]);
        assert_ne!(seen.sums[0], seen.sums[1]);
        let ids: Vec<u64> = (1..=ROOM as u64 + 1).rev().collect();
        let mut long = objects(&ids);
        assert_eq!(in_order(&mut long, true, |id| id, |_| true).nameless, [0; 2]);
        assert!(long.is_sorted_by_key(|it| it.payload));
    }

    /// No object at all is none without a key.
    #[test]
    fn nothing_is_not_nameless() {
        assert_eq!(in_order(&mut objects(&[0, 7]), true, |id| id, |_| true).nameless, [0; 2]);
    }
}
