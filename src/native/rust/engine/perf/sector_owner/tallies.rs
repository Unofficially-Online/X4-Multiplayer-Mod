//! What a mission's condition counts in a sector is the same on every PC. A script asks before it goes on whether there is a
//! station near a player's ship, or how many ships of a faction are in a sector. X4 goes through the place for that as for a
//! search of a script at work, and those give the same everywhere (MEASURED: 192,665 searches in 15 games, none unlike), for
//! they see each ship where it was told to be. A condition was no script at work: it saw what its own PC had, and nothing
//! made it wait, for it reads no property (`looks`).
//! Now it sees what such a search sees, and leaves out what only one PC has. So it need not wait, and no owner is asked.
//! Some keep what they counted, as a list or one of it, and X4 comes to the things of a sector that has an owner in another
//! order on each PC. So they stand in one order before the condition goes on, the one a script's `find_` gets (`find_order`).
//! Not here: what a script counts on a player's radar (`sights`).
//! Equal on every PC: `sown_ct_asked`, `_found` and `_sum`, which asks for the order too; the first above 0 says that this
//! stands. `sown_ct_full`: there was more than has room here, and it kept X4's order.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::component;
use x4::{Address, Cell, Row, gate, image, lockstep};

use super::events::count;
use super::{gives, leave, looks, searched, told};

/// X4's search behind a count, the same as for a script's `find_` (9.00).
pub(super) const SEARCH: u32 = 0xc5_c3c0;
/// What is looked for, the list to fill, the script as a value, and one mark.
pub(super) type SearchFn = extern "C" fn(Address, Address, Address, usize);

/// The most that one condition counts and that is put in order.
const ROOM: usize = 1 << 14;

/// One thing that was counted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Thing {
    /// Its portable key, which it stands by; `NAMELESS`: it has none, and stands behind the others
    pub(super) key: u64,
    /// by its runtime ID.
    pub(super) runtime: u64,
    /// Where it is on this PC.
    pub(super) object: usize,
}

impl Thing {
    /// No key.
    pub(super) const NAMELESS: u64 = u64::MAX;
    /// No thing.
    const NONE: Self = Self { key: Self::NAMELESS, runtime: Self::NAMELESS, object: 0 };

    /// The thing at `object`; null: X4 may have an empty place in its list.
    fn of(object: Address) -> Self {
        if object.is_null() {
            return Self::NONE;
        }
        let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        Self { key: gives::key_at(object).unwrap_or(Self::NAMELESS), runtime, object: object.value() }
    }
}

/// What the condition counted, while it is put in order.
static THINGS: [Cell<Thing>; ROOM] = [const { Cell::new(Thing::NONE) }; ROOM];
/// Counts of more than `ROOM`.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Counts for a condition, on every PC the same,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// what they came to
static FOUND: AtomicU64 = AtomicU64::new(0);
/// and one number made of what that was.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &FOUND, &SUM, &FULL].iter().for_each(|own| own.store(0, Relaxed));
}

/// X4 counts for a condition: `wished` is looked for, and `found` gets it.
pub(super) extern "C" fn on_count(wished: Address, found: Address, script: Address, more: usize) {
    let search = image::address(SEARCH).as_c_fn::<SearchFn>().expect("tallies: X4's search");
    if !looks::is_checking() {
        return search(wished, found, script, more);
    }
    told::for_every_pc(|| search(wished, found, script, more));
    searched::keep(found, 0, |object| {
        object.is_null() || {
            let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
            !looks::leaves_out(object, runtime, leave::key_by_all(runtime).unwrap_or(0))
        }
    });
    put_in_order(found);
}

/// See `on_count`: X4's list `found` in the order every PC has.
fn put_in_order(found: Address) {
    let [first, end] = found.load_plain::<[usize; 2]>();
    let many = (end - first) / 8;
    count(&ASKED);
    FOUND.fetch_add(many as u64, Relaxed);
    let mut all = 0;
    if many > ROOM {
        count(&FULL);
    } else {
        let places = (first..end).step_by(8).map(Address::new);
        for (to, at) in THINGS.iter().zip(places.clone()) {
            to.set(Thing::of(at.load_plain::<Address>()));
        }
        in_order(slice_mut(THINGS.as_ptr().cast::<Thing>().cast_mut(), many));
        for (own, at) in THINGS.iter().zip(places) {
            at.store_plain::<usize>(own.get().object);
        }
        all = one_number(THINGS[..many].iter().map(|own| own.get().key));
    }
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), many as u64, all, 0, 0), Relaxed);
}

/// `things` as they stand on every PC.
pub(super) fn in_order(things: &mut [Thing]) {
    things.sort_unstable_by_key(|own| (own.key, own.runtime));
}

/// One number made of `keys` in this order.
pub(super) fn one_number(keys: impl Iterator<Item = u64>) -> u64 {
    keys.fold(0, |all, key| lockstep::mix(all ^ key))
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ct_asked", ASKED.load(Relaxed));
    row.u64("sown_ct_found", FOUND.load(Relaxed));
    row.hex_u64("sown_ct_sum", SUM.load(Relaxed));
    row.u64("sown_ct_full", FULL.load(Relaxed));
}
