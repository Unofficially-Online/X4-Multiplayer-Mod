//! The models' octrees a joiner can not make.
//!
//! X4 keeps a model's octree for good: its invalidation takes the octrees under an object's own ID out of its maps, not
//! the one all ships of the model share, while our record of the object goes. The package names octrees by records. So
//! a joiner never got such a one: it missed it where the session found it, asked for it and gave it a number, and from
//! that step on the two counted differently (0.29.1 and 0.29.2's kits, 25 Dec: a late join parted within ten steps).
//! And a joiner works a model's octree out from the lowest of the model's recorded objects, the session has it from the
//! lowest of those that asked first.
//! So at the boundary after T, before the package is made, every client of the session takes out of X4's maps the
//! models' octrees that a joiner would not make alike, with the parts and the records they had. Whoever looks next
//! misses it on every PC, in the same step, and it is asked for like a new one. An octree with a request still open
//! stays. The joiner runs the same walk behind its first join's wait (join_extras) for what no record names.
use x4::data::{nav_octree_cache, x4_pooled_tree, x4_tree_node};
use x4::{Address, os, thread};

use super::c_api::{self as c, Array, Take};
use super::types::{AGREED, FREE, KEY_NONE, NEVER, NOCT_RECORDS};
use super::{
    apart_track, builds_track, join_adopt, models_track, records_apply, requests_read, snapshots_capture,
    snapshots_track, visibility_apply,
};

/// Models' octrees read at most, both flags together.
const TREES: usize = 8192;
/// Records there can be (records_apply::insert).
const HOLDERS: usize = NOCT_RECORDS * 3 / 4;

/// How long the walk waits at most for an octree whose request is gone.
const STALE_MS: u64 = 2000;
/// The counts' places beside those of `Leave`: records forgotten with the octrees.
const RECORDS: usize = 3;
/// Records there.
const HELD: usize = 4;
/// Models forgotten whose octree was not there.
const NO_OCTREE: usize = 5;

/// A record with what its object is.
#[repr(C)]
#[derive(Clone, Copy)]
struct Holder {
    /// Its runtime ID and the flag.
    key: u64,
    /// The object's first macro and the flag; 0: none.
    model: u64,
    /// The object's portable key.
    portable: u64,
    /// Its class; KEY_NONE: no name.
    class: u32,
    /// A request is open.
    live: u32,
}
x4::plain_struct!(Holder { key, model, portable, class, live });

/// One octree in X4's maps by model.
#[repr(C)]
#[derive(Clone, Copy)]
struct Tree {
    /// The first macro and the flag.
    model: u64,
    /// The octree.
    octree: Address,
}
x4::plain_struct!(Tree { model, octree });

/// What is to be done with a model's octree. The numbers are the places in the counts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leave {
    /// A joiner makes it alike.
    Kept = 0,
    /// No record names it.
    Lost = 1,
    /// A joiner would take another object's parts.
    Others = 2,
    /// A request for it is open: it stays.
    Open = 6,
}

/// The records there are. Under the lock.
fn collect(out: Array<Holder>) -> usize {
    let mut n = 0;
    for i in 0..NOCT_RECORDS {
        let record = c::entry(&c::records, i).get();
        if record.state != FREE && n < HOLDERS {
            let live = u32::from(record.live());
            out.set(n, Holder { key: record.key, model: 0, portable: 0, class: KEY_NONE, live });
            n += 1;
        }
    }
    n
}

/// Their objects' models and portable names. Outside the lock: X4 looks the objects up.
fn name(out: Array<Holder>, n: usize) {
    for i in 0..n {
        let mut item = out.get(i);
        let object = c::object_for(item.key >> 1);
        if !object.is_null() {
            let root = models_track::root(object);
            snapshots_capture::release(object);
            item.model = root.map_or(0, |root| root | item.key & 1);
        }
        item.portable = c::world_key(item.key >> 1, &mut item.class);
        out.set(i, item);
    }
}

/// X4's map of the octrees by model for one flag.
fn map(cache: Address, flag: u64) -> Address {
    cache.offset(if flag == 0 { nav_octree_cache::BY_ROOT } else { nav_octree_cache::BY_ROOT_FLAG1 })
}

/// Add the map's octrees to the list. The caller holds the maps' lock. None: a node could not be read.
fn trees(cache: Address, flag: u64, out: Array<Tree>, n: &mut usize) -> Option<()> {
    let map = map(cache, flag);
    let count = c::count(map.offset(x4_pooled_tree::COUNT))?;
    let mut node = Address::new(c::count(map.offset(x4_pooled_tree::FIRST))? as usize);
    if count > (TREES - *n) as u64 {
        return None;
    }
    for _ in 0..count {
        if node.is_null() || node == map {
            return None;
        }
        let root = c::count(node.offset(x4_tree_node::KEY))?;
        let octree = Address::new(c::count(node.offset(x4_tree_node::VALUE))? as usize);
        out.set(*n, Tree { model: root | flag, octree });
        *n += 1;
        node = requests_read::successor(node)?;
    }
    Some(())
}

/// Whether a joiner would work the model's octree out from the object it is from here. Under the lock.
fn judge(model: u64, holders: Array<Holder>, n: usize) -> Leave {
    let mut lowest = None;
    for item in (0..n).map(|i| holders.get(i)).filter(|item| item.model == model) {
        if item.live != 0 {
            return Leave::Open;
        }
        let name = (item.class, item.portable);
        if item.class != KEY_NONE && lowest.is_none_or(|low| name < low) {
            lowest = Some(name);
        }
    }
    match lowest {
        None => Leave::Lost,
        Some(low) if models_track::origin(model) == Some(low) => Leave::Kept,
        Some(_) => Leave::Others,
    }
}

/// Forget the octree and what our tables have of its model. Under the lock.
fn forget(tree: Tree, holders: Array<Holder>, n: usize, counts: Array<u64>) {
    visibility_apply::show(tree.octree, NEVER); // no key: its address may be another octree's soon
    models_track::forget(tree.model);
    for item in (0..n).map(|i| holders.get(i)).filter(|item| item.model == tree.model) {
        if let Some(slot) = records_apply::find(item.key) {
            c::erase_record(slot);
            counts.increment(RECORDS);
            snapshots_track::drop_key(item.key); // its parts are taken anew with its next request
        }
    }
}

/// The builder thread works an octree out whose request is gone.
fn stale_build() -> bool {
    c::held() != 0
        && c::deferred() == 0
        && !records_apply::find(c::held_id().wrapping_mul(2) | u64::from(c::held_flag() & 1))
            .is_some_and(|slot| slot.get().live())
}

/// Such an octree comes into the maps when it is finished, on one PC before the walk and on another behind it: it is
/// waited for, a build's time.
fn stale_wait() {
    let start = os::tick_count64();
    while c::locked(stale_build) && os::tick_count64().wrapping_sub(start) < STALE_MS {
        thread::sleep(1);
    }
}

/// A model whose request went before its octree was there: this PC knows its parts, one that had worked the octree out
/// has just forgotten them. Under the lock.
fn forget_bare(list: Array<Tree>, there: usize, holders: Array<Holder>, n: usize, counts: Array<u64>) {
    models_track::each_from_last(|model| {
        if !(0..there).any(|t| list.get(t).model == model) && judge(model, holders, n) == Leave::Lost {
            models_track::forget(model);
            counts.increment(NO_OCTREE);
        }
    });
}

/// The whole walk over lists the caller made. The joiner takes out only what no record names: the session has the others.
fn run(
    take: Take,
    cache: Address,
    joiner: bool,
    holders: Array<Holder>,
    list: Array<Tree>,
    counts: Array<u64>,
) -> bool {
    stale_wait();
    let n = c::locked(|| collect(holders));
    name(holders, n);
    let mut there = 0;
    let lock = cache.offset(nav_octree_cache::MAPS_LOCK);
    let read = x4::sync::X4Lock::at(lock).plain(|| {
        trees(cache, 0, list, &mut there).is_some() && trees(cache, 1, list, &mut there).is_some()
    });
    counts.set(0, there as u64);
    counts.set(HELD, n as u64);
    if !read {
        return false;
    }
    for t in 0..there {
        let tree = list.get(t);
        let leave = c::locked(|| judge(tree.model, holders, n));
        if leave == Leave::Kept {
            continue;
        }
        counts.increment(leave as usize);
        if leave == Leave::Open || (joiner && leave == Leave::Others) {
            continue;
        }
        c::take_out(take, cache, map(cache, tree.model & 1), tree.model & !1);
        c::locked(|| forget(tree, holders, n, counts));
    }
    c::locked(|| forget_bare(list, there, holders, n, counts));
    true
}

/// Main thread, the MoveWorker parked. counts: 0 models' octrees there, the others by `Leave` and the places above.
/// False: nothing done, or the maps could not be read.
pub fn leave(take: Take, cache: Address, joiner: bool, counts: Array<u64>) -> bool {
    for i in 0..counts.count() {
        counts.set(i, 0);
    }
    if c::installed() == 0
        || c::lock_ready() == 0
        || c::mode() != AGREED
        || apart_track::on()
        || builds_track::old_way()
        || cache.is_null()
    {
        return false;
    }
    let (holders, list) = (Array::zeroed(HOLDERS), Array::zeroed(TREES));
    let done = match (holders, list) {
        (Some(holders), Some(list)) => run(take, cache, joiner, holders, list, counts),
        _ => false,
    };
    if let Some(array) = holders {
        array.free();
    }
    if let Some(array) = list {
        array.free();
    }
    done
}

/// The same with X4's own function on X4's own cache.
pub fn leave_here(counts: Array<u64>) -> bool {
    leave(c::native_take(), join_adopt::cache().unwrap_or(Address::NULL), false, counts)
}
