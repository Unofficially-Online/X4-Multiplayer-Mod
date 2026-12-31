//! A TAG IN A SCRIPT'S VALUE GOES FROM PC TO PC BY ITS NAME (row 454).
//! X4 keeps a tag (`tag.dock_s`) as a number: the place of its name in one table for tags, control positions and groups of
//! shields.
//! A PC puts a name there when it meets it for the first time, so the same tag may have another number on each. Until kit
//! 0592 the number went as it is, as if it were one of X4's fixed words: where the tables differ the others took another tag, and
//! in a number the PCs compare the same tag was unlike.
//! MEASURED (ring12-places-0591, rows SLOT_WALK): 1,495 names on each of three PCs, in another order on PC 1 from step 5,000 at the
//! latest. READING (share-audit): 0xcc3180 shows such a value out of that table, and 0xcce9a0 looks the name up when a save is
//! loaded. NOT KNOWN: whether a tag that was told ever had another number here; the lines say it.
//!
//! So its letters are told, and here X4's own look-up says the number (0x124d00). That one puts in a name it does not have yet, as
//! for a script that says one, and the hash alone could not do that: a name only the owner has met is the very case.
//! `sown_vn_tags`: tags taken from what was told, above 0 says that this stands; `sown_vn_tags_new`: those whose name this PC had
//! not met; `sown_vn_tags_lost`, goal 0: tags whose name could not be read, "nothing" for the others. Each PC's own.
//! In the log of a test (check=true) `g`, the hash of the name and its number here, once for each name told or taken: the same
//! name with another number on two PCs is a tag that went wrong before.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::control_position_names::proposed::{BEGIN, END, function::NUMBER_OF};
use x4::data::{control_post, player};
use x4::{Address, Cell, Row, image};

use super::asks;
use super::events::count;
use super::values::{self, Letters};

/// X4's own: the number of the name with these letters, `[where, how many]`, in the table, which gets it if it has it not.
type NumberFn = extern "C" fn(Address, *mut u32, *const [usize; 2]) -> *mut u32;

/// Bytes of a std::string.
const NAME: usize = 0x20;
/// The letter of the lines,
const LETTER: u8 = b'g';
/// and how many names have one, at most.
const NAMES: usize = 1 << 8;

/// The hashes of the names that have a line.
static SHOWN: [Cell<u64>; NAMES] = [const { Cell::new(0) }; NAMES];

/// See the head.
static TAKEN: AtomicU64 = AtomicU64::new(0);
static MET: AtomicU64 = AtomicU64::new(0);
static LOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TAKEN, &MET, &LOST].into_iter().for_each(|own| own.store(0, Relaxed));
    SHOWN.iter().for_each(|own| own.set(0));
}

/// Its part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_vn_tags", TAKEN.load(Relaxed)).u64("sown_vn_tags_new", MET.load(Relaxed));
    row.u64("sown_vn_tags_lost", LOST.load(Relaxed));
}

/// X4's table of names; None: there is none, as in a unit test.
fn table() -> Option<Address> {
    let own = Some(&control_post::global::POSITION_NAMES).filter(|own| image::mapped(own.rva));
    own.map(image::load_global).filter(|own| !own.is_null())
}

/// The name of the tag with this PC's `number`, to be told; None: it can not be read.
pub(super) fn name(number: u32) -> Option<Letters> {
    let none = || image::address(player::global::CONTROL_POSITION_NONE.rva).load_plain::<u32>();
    let name = table().and_then(|own| name_in(own, none(), number));
    match &name {
        Some(name) => tell(name.bytes(), number),
        None => count(&LOST),
    }
    name
}

/// This PC's number of the tag with this name, as it was told; None: X4 has no such table.
pub(super) fn number(name: &[u8]) -> Option<u32> {
    let own = table()?;
    let before = many(own);
    let mut number = 0;
    NUMBER_OF.as_c_fn::<NumberFn>()(own, &mut number, &[name.as_ptr() as usize, name.len()]);
    count(&TAKEN);
    MET.fetch_add(u64::from(many(own) != before), Relaxed);
    tell(name, number);
    Some(number)
}

/// How many names there are in the table `own`.
fn many(own: Address) -> usize {
    let [first, last] = [BEGIN, END].map(|at| own.offset(at).load_plain::<usize>());
    last.wrapping_sub(first) / NAME
}

/// The name number `number` in the table `own`; `none` is X4's number for no name at all, which is told as one without letters.
pub(super) fn name_in(own: Address, none: u32, number: u32) -> Option<Letters> {
    if number == none {
        return Some(Letters::none());
    }
    let first = own.offset(BEGIN).load_plain::<Address>();
    let at = Some(number as usize).filter(|&at| at < many(own))?;
    values::letters(first.offset(at * NAME), 0)
}

/// The line of a name, at its first time.
fn tell(name: &[u8], number: u32) {
    let hash = values::hash(name);
    if asks::wanted() && is_first(&SHOWN, hash) {
        asks::of_ship(LETTER, hash, 1, number.into(), 0);
    }
}

/// `hash` was not among `those`, and is now; without room it counts as one that was.
pub(super) fn is_first(those: &[Cell<u64>], hash: u64) -> bool {
    let place = those.iter().find(|own| own.get() == hash || own.get() == 0).filter(|own| own.get() == 0);
    if let Some(own) = place {
        own.set(hash);
    }
    place.is_some()
}
