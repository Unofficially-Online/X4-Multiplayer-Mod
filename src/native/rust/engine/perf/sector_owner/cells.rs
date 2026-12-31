//! The order in which the cells of rock fields are filled. X4 divides a field into cells, has those around its player's view,
//! and keeps the ones with something in them on one list. Whoever makes rocks goes along that list: our fill beside every player
//! (determinism/attention/region_camera), by which each kind of rock comes from the first cell that has one to make while the
//! other cells wait for a later step, and X4's search for the rocks of a miner (x4/scripts/region_spawn.h). A new cell goes to
//! the list's end, so the order tells which cell a player came near to first.
//! While all PCs have the same views that is the same everywhere. By the rule `near` a PC counts its own player's view alone as
//! long as nobody else is near. When two players met, one PC had had the cells around its player for long, and the other got
//! them all in that step: the same cells in another order. The two then made a rock of the same kind in other cells, or in
//! another step, with other dice for what hangs on it, and shared numbers were apart (MEASURED: docks07r-walk, steps 866 to
//! 870, and oh2-over-0507, 1,386).
//!
//! From now on, while sectors have owners, the list is put in order behind each of X4's passes over its cells, by what is the
//! same on every PC: the cluster, how big the cells are, and which cell it is. Every PC does so from the session's begin on.
//! What order it is matters to nobody: a kind of rock is made in cells of one size only, and where a rock lies, and which
//! rocks there are, its cell has said before.
//!
//! A CELL STANDS THERE ONCE, AND ONLY WITH SOMETHING IN IT. When a further player goes to another cluster, or is no longer
//! counted, X4 empties the store of that player's cells and leaves them on the list, for the list it empties with them is that
//! store's own, which is always empty (READING, 0xeeb530). When such a cell has something in it again X4 puts it on the list
//! once more, without a look whether it is there (0xee7290): from then on our fill goes to it twice in a step, on that PC.
//! By the rule `near` one PC sees players come and go whom the other one counts all the time. MEASURED: 25 cells without
//! anything in them, in each pass for some 70 and 100 steps (docks10-meet, 0510, from 740 on); and 359 cells a step on PC 1
//! where PC 2 had 347 with the same players in view (docks10-meet and docks09-meet, 1,460 to 1,880). That these twelve stood
//! there twice is INFERENCE. So behind each pass both kinds go.
//!
//! In `PERF_NEWER`: `sown_rc_turned`, how often the list was in another order, `sown_rc_most`, its longest, `sown_rc_empty`,
//! cells taken off it with nothing in them, and `sown_rc_twice`, those that stood there twice, are each PC's own numbers. MUST
//! STAY 0: `sown_rc_strange`, cells with something in them that no store has, which are put last, and `sown_rc_full`, passes
//! behind which it was left as it was, for it was too long, or there were too many sizes of cells.
//! Not covered: rocks that one PC had made around its own player before the other came.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{region_entry, region_store, region_store_level};
use x4::sync::X4Lock;
use x4::{Address, Row};

use super::events::count;
use crate::determinism::attention::region_camera::{holder, levels};

/// Cells on X4's list, at most: our fill takes no longer one either.
const MOST: usize = 1 << 13;
/// Sizes of cells in all stores together, at most: X4 has a handful in each, and there is a store for every player in view.
const SIZES: usize = 1 << 8;

static TURNED: AtomicU64 = AtomicU64::new(0);
static LONGEST: AtomicU64 = AtomicU64::new(0);
static STRANGE: AtomicU64 = AtomicU64::new(0);
static EMPTY: AtomicU64 = AtomicU64::new(0);
static TWICE: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);

/// Where a cell is: its cluster, how big it is, which one of those it is, and in which store. The last counts only if two
/// stores have the same cell, and then one of them is empty and not on the list.
type Place = (u64, i32, [i32; 3], usize);

/// The cells of one size in a store. They lie side by side in memory, each with its number at the beginning.
#[derive(Clone, Copy)]
pub(super) struct Level {
    begin: usize,
    end: usize,
    cluster: u64,
    size: i32,
    store: usize,
}

impl Level {
    /// None.
    pub(super) const NOTHING: Self = Self { begin: 0, end: 0, cluster: 0, size: 0, store: 0 };

    /// The one at `level` of the store at `from`, the `store`th.
    pub(super) fn at(level: Address, from: Address, store: usize) -> Self {
        let word = |at: usize| level.offset(at).load_plain::<usize>();
        Self {
            begin: word(region_store_level::proposed::ENTRIES),
            end: word(region_store_level::proposed::ENTRIES_END),
            cluster: holder(from),
            size: level.offset(region_store_level::proposed::SIZE).load_plain::<i32>(),
            store,
        }
    }
}

/// Where the cell at `cell` is. None: no store has it.
fn place(all: &[Level], cell: usize) -> Option<Place> {
    let own = all.iter().find(|own| (own.begin..own.end).contains(&cell))?;
    Some((own.cluster, own.size, Address::new(cell).load_plain::<[i32; 3]>(), own.store))
}

/// Moves those of `list` that `stays` says to its begin, as they stand. How many there are.
pub(super) fn keep(list: &mut [usize], mut stays: impl FnMut(usize) -> bool) -> usize {
    let mut kept = 0;
    for at in 0..list.len() {
        let cell = list[at];
        if stays(cell) {
            list[kept] = cell;
            kept += 1;
        }
    }
    kept
}

/// Puts the list of X4's store `own` in order, each cell with something in it once. `all`: the cells of every store.
pub(super) fn arrange(own: Address, all: &[Level]) {
    let word = |at: usize| own.offset(at).load_plain::<usize>();
    let begin = word(region_store::proposed::ACTIVE_BEGIN);
    let length = word(region_store::proposed::ACTIVE_END).saturating_sub(begin) / size_of::<usize>();
    LONGEST.fetch_max(length as u64, Relaxed);
    if length > MOST {
        return count(&FULL);
    }
    let list = slice_mut(Address::new(begin).as_c().cast::<usize>(), length);
    let is_filled =
        |cell: usize| Address::new(cell).offset(region_entry::proposed::ZONE).load_plain::<usize>() != 0;
    let filled = keep(list, is_filled);
    EMPTY.fetch_add((length - filled) as u64, Relaxed);
    let list = &mut list[..filled];
    let key = |&cell: &usize| {
        let place = place(all, cell);
        (place.is_none(), place, cell)
    };
    STRANGE.fetch_add(list.iter().filter(|cell| key(cell).0).count() as u64, Relaxed);
    if !list.is_sorted_by_key(key) {
        list.sort_unstable_by_key(key);
        count(&TURNED);
    }
    let mut last = 0;
    let once = keep(list, |cell| core::mem::replace(&mut last, cell) != cell);
    TWICE.fetch_add((filled - once) as u64, Relaxed);
    if once < length {
        let end = begin + once * size_of::<usize>();
        own.offset(region_store::proposed::ACTIVE_END).store_plain::<usize>(end);
    }
}

/// Behind a pass of X4's over its cells, on the thread it does that on. `stores`: X4's own, which has the list, and that of
/// each further player in view, null when it is empty.
pub(crate) fn in_order(stores: impl Iterator<Item = Address>) {
    if !super::requested() {
        return;
    }
    let mut all = [Level::NOTHING; SIZES];
    let (mut own, mut length) = (Address::NULL, 0);
    for (at, store) in stores.enumerate().filter(|(_, store)| !store.is_null()) {
        if at == 0 {
            own = store;
        }
        for level in levels(store) {
            let Some(to) = all.get_mut(length) else {
                return count(&FULL);
            };
            *to = Level::at(level, store, at);
            length += 1;
        }
    }
    if !own.is_null() {
        X4Lock::at(own.offset(region_store::proposed::LOCK)).plain(|| arrange(own, &all[..length]));
    }
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rc_turned", TURNED.load(Relaxed));
    row.u64("sown_rc_most", LONGEST.load(Relaxed));
    row.u64("sown_rc_strange", STRANGE.load(Relaxed));
    row.u64("sown_rc_full", FULL.load(Relaxed));
    row.u64("sown_rc_empty", EMPTY.load(Relaxed));
    row.u64("sown_rc_twice", TWICE.load(Relaxed));
}

/// What C asks (determinism/attention/region_camera): the stores are side by side at `stores`.
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown cells_in_order(stores: Address, many: u32) = {
        let of = |at: usize| stores.offset(at * size_of::<usize>()).load_plain::<Address>();
        super::in_order((0..many as usize).map(of));
    } }
}
