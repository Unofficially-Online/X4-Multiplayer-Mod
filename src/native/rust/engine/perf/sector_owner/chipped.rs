//! WHAT A HIT BREAKS OFF A CRYSTAL. X4 throws at each hit whether a piece of the crystal comes off, long before it breaks
//! (0x518210), and has one function for what falls out of a thing (`fallen`). In a sector with an owner somebody mines on one PC
//! alone: the piece lay there alone, and no turn tells the others of a loose thing they never had.
//! MEASURED (mine2-0593, kit 0593, and before it mine2-0587 and mine2-0591): player 2 mined a crystal with 512 shots in a sector
//! of their own. Nine pieces that hits had broken off, made in 1,371 to 2,643, lay on player 2's PC alone to the end of the
//! game. The ten that fell when the crystal broke, in 2,673, were on both PCs, for that end is told. The sector waited for the nine
//! from 3,080 on and opened loud in 3,504. READING: whoever takes such a piece aboard behind that parts the game.
//!
//! WHAT IS DONE. The owner tells the rock, the zone it lies in and the list X4 would throw from (`records::CHIPPED`), and nothing
//! falls at once. The rock itself goes first, as before its end (`region_things::ends`): another PC may not have it. In the
//! record's step every PC, the owner too, has X4 throw, with the record's own random word and numbers all PCs share. So the
//! pieces are the same everywhere, by name and by what is in them, some steps later than the hit.
//! WHERE THEY LIE. X4 lays them beside the crystal, so the owner, who sees it, has them where X4 always has them. A PC whose rock has
//! no crystal lays them around the rock, which X4 does for a rock that is hit; the next turn puts them where the owner has them,
//! as all that drifts (session/own_snap/drifts_of.h). How long a piece stays X4 asks the crystal or the rock, and both say
//! the same (READING, slots 956 and 957).
//! HOW X4 IS ASKED. Its function takes the list from the thing that breaks, throws, and hands the pieces to that thing's own
//! function that lays them. A thing of ours stands there for the one call (`Stand`): it holds the list, and lays by X4's function
//! for the crystal, or for the rock. So X4 looks the list up, makes the pieces and lets them go by itself, and a PC that has not
//! even the rock takes the same numbers and the same words as the others.
//! What is hit on a PC that does not work the sector out breaks nothing off there: the owner's shots do.
//!
//! Rows in `PERF_NOW`, the same on every PC: `sown_bh_done`, records; `sown_bh_pieces` and `sown_bh_sum`, made of what the
//! pieces are and of their rocks. Each PC's own: `sown_bh_told`; `sown_bh_by_rock`, laid without the crystal; `sown_bh_elsewhere`, hits on a
//! PC that does not work the sector out; `sown_bh_others`, hits that let something fall out of anything else in a sector with an
//! owner: it lies on this PC alone, as before. Must stay 0: `sown_bh_untold`, pieces the others could not be told of, which
//! lie here alone; `sown_bh_lacked`, records whose rock this PC does not have: its pieces lie nowhere here.
//! Not covered: a node of ore on a rock (each PC has its own nodes), and a crystal that broke between the hit and the record: its
//! last pieces lie on another side of the rock, on every PC.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::data::r#macro::function::GET_DESTRUCTIBLE_DEFAULTS;
use x4::{Address, Row, gate, image, lockstep, mem};

use super::attention::runtime_of;
use super::events::count;
use super::records::{self, Numbers};
use super::wanted::x4s;
use super::{Decides, bays, crystals, drops, fallen, leave, region_things, stores, strewn};

/// X4 lays what fell out of a thing: the thing, X4's list of the pieces, whether they turn, two answers about how long they stay,
/// where they come from, and whether they come out of a hatch.
type LaysFn = extern "C" fn(Address, Address, u8, u8, u8, Address, u8);
/// X4 asks a thing whether it throws by a word of its own.
type HasWordFn = extern "C" fn(Address) -> u8;
/// What X4 says of all things of a macro that can break.
type DefaultsFn = extern "C" fn(Address) -> Address;

/// See `LaysFn`: a crystal's own, and what a rock's own begins with.
const LAYS: u32 = 0x52_4140;
/// The SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const LAYS_DIGEST: &CStr = c"7217b6b81ad70c14e137378ce0e71a1ed760165a9550c7f668a2c8ebfceb622b";
/// In what `DefaultsFn` says: the name of the list X4 throws from at a hit.
const AT_A_HIT: usize = 0x500;
/// X4's number of an empty name.
const NO_NAME: u64 = 0x811c_9dc5;
/// What X4 lets things fall for (`fallen`): a thing ends, so its own list counts,
const ENDS: u32 = 1;
/// or it was hit.
pub(super) const HIT: u32 = 2;
/// Records that must have room behind the one that is told.
const SPARE: usize = 8;
/// Bytes of a place in a list of objects.
const PLACE: usize = size_of::<usize>();
/// The random word's domain of `SUM`, "X4LCHIPD".
const DOMAIN: u64 = 0x5834_4c43_4849_5044;

/// What X4 calls of the thing that breaks, by its place in the table of its functions.
#[repr(C)]
pub(super) struct Table {
    /// X4 calls none of these there.
    not_called: [usize; 959],
    /// Slot 959: no, it throws by the word of the step.
    pub(super) has_word: HasWordFn,
    /// Slot 960.
    pub(super) lays: LaysFn,
}

/// A thing out of which something falls, for one call of X4's. X4 reads of it what has a name here, and nothing else.
#[repr(C)]
pub(super) struct Stand {
    /// Its functions.
    pub(super) table: &'static Table,
    /// X4 does not look there.
    not_read: [u64; 0x58],
    /// The name of the list, where a thing has one of its own.
    pub(super) list: u64,
    /// Whether something may fall.
    pub(super) may_fall: u64,
    /// The thing in whose stead it stands; null: this PC has none.
    of: Address,
    /// The name of the rock.
    rock: u64,
}

/// See `Table`.
pub(super) static TABLE: Table = Table { not_called: [0; 959], has_word, lays };

/// Told by this PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Pieces this PC could tell nobody of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Hits on a PC that does not work the sector out.
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// Hits on anything but a crystal.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// Records done: the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// their pieces,
static PIECES: AtomicU64 = AtomicU64::new(0);
/// and one number of those.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Records done here without the crystal,
static BY_ROCK: AtomicU64 = AtomicU64::new(0);
/// and without the rock.
static LACKED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &UNTOLD, &ELSEWHERE, &OTHERS, &DONE, &PIECES, &SUM, &BY_ROCK, &LACKED]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// X4's function is the known one.
pub(super) fn prepared() -> bool {
    image::mapped(LAYS) && mem::hash_ok_at(image::address(LAYS).as_c().cast_const(), 16, LAYS_DIGEST)
}

/// What happens at a hit that breaks something off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Falls {
    /// X4's own way.
    AsX4s,
    /// Every PC is told.
    Told,
    /// Nothing: the owner's shots break things off.
    Nothing,
}

/// See `Falls`: `who` works the sector out, and whether it `is_crystals`.
pub(super) const fn falls(who: Decides, is_crystals: bool) -> Falls {
    match (who, is_crystals) {
        (Decides::Everyone, _) | (_, false) => Falls::AsX4s,
        (Decides::Here, true) => Falls::Told,
        (Decides::Elsewhere, true) => Falls::Nothing,
    }
}

/// The rock the live crystal `victim` is on.
fn rock_of(victim: Address) -> Option<Address> {
    let rock = victim.offset(component::PARENT.offset).load_plain::<Address>();
    Some(rock).filter(|&rock| crystals::is_one(victim) && !rock.is_null() && region_things::is_rock(rock))
}

/// The name of the list X4 throws from when the live `victim` is hit.
fn list_of(victim: Address) -> Option<u64> {
    let own = victim.offset(component::MACRO).load_plain::<Address>();
    let defaults = GET_DESTRUCTIBLE_DEFAULTS.as_c_fn::<DefaultsFn>()(own);
    Some(defaults.offset(AT_A_HIT).load_plain::<u64>()).filter(|&list| list != NO_NAME && list != 0)
}

/// Every PC is to break something off the crystal on the live `rock` from X4's list with the name `list`. False: they can not be
/// told.
fn tells(rock: Address, list: u64) -> bool {
    let place = drops::told_place(rock, true);
    let Some(name) = leave::key_by_all(runtime_of(rock)).filter(|_| bays::is_zone(place)) else {
        return false;
    };
    if records::free() <= SPARE || region_things::ends(rock) == Some(false) {
        return false;
    }
    records::tell(records::CHIPPED, &[name, place, list, 0, 0, 0, 0, 0])
}

/// On the frame thread: a hit is to break something off the live `victim` in a sector `who` works out, not everybody. True: that is
/// done here; false: X4 goes on.
pub(super) fn hit(victim: Address, who: Decides) -> bool {
    let what = rock_of(victim).zip(list_of(victim));
    match (falls(who, what.is_some()), what) {
        (Falls::Told, Some((rock, list))) => {
            let is_told = tells(rock, list);
            count(if is_told { &TOLD } else { &UNTOLD });
            is_told
        }
        (Falls::Nothing, _) => {
            count(&ELSEWHERE);
            true
        }
        _ => {
            count(&OTHERS);
            false
        }
    }
}

/// See `Table`.
extern "C" fn has_word(_: Address) -> u8 {
    0
}

/// See `Table`: X4 has thrown the `pieces` for our `stand`.
extern "C" fn lays(
    stand: Address,
    pieces: Address,
    turns: u8,
    stays: u8,
    is_looked: u8,
    from: Address,
    hatch: u8,
) {
    let of = stand.offset(core::mem::offset_of!(Stand, of)).load_plain::<Address>();
    let rock = stand.offset(core::mem::offset_of!(Stand, rock)).load_plain::<u64>();
    if !of.is_null() {
        x4s::<LaysFn>(LAYS)(of, pieces, turns, stays, is_looked, from, hatch);
    }
    let [first, end] = pieces.load_plain::<[usize; 2]>();
    let mut sum = SUM.load(Relaxed);
    for at in (first..end).step_by(PLACE).map(Address::new) {
        let piece = at.load_plain::<Address>();
        if piece.is_null() {
            continue;
        }
        count(&PIECES);
        let kind = stores::name_of(piece.offset(component::MACRO).load_plain::<Address>()).unwrap_or(0);
        sum = lockstep::seed(sum ^ DOMAIN, gate::tick(), rock, kind, PIECES.load(Relaxed), 0);
    }
    SUM.store(sum, Relaxed);
}

/// Something of the list with the name `list` falls out of the thing `of` this PC has, for the rock with the name `rock`.
pub(super) fn stand(of: Address, list: u64, rock: u64) -> Stand {
    Stand { table: &TABLE, not_read: [0; 0x58], list, may_fall: 1, of, rock }
}

/// Every PC, in the record's step.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let &[name, place, list, ..] = numbers;
    count(&DONE);
    let rock = leave::here(name).filter(|&rock| strewn::lies(rock));
    if rock.is_some() {
        drops::into_place(name, place);
    }
    let crystal = rock.and_then(crystals::on);
    match (rock, crystal) {
        (None, _) => count(&LACKED),
        (_, None) => count(&BY_ROCK),
        _ => {}
    }
    let stand = stand(crystal.or(rock).unwrap_or(Address::NULL), list, name);
    let at = Address::new((&raw const stand).expose_provenance());
    fallen::x4s(at, ENDS, Address::NULL, 1);
}

/// The part of the `PERF_NOW` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bh_told", TOLD.load(Relaxed));
    row.u64("sown_bh_untold", UNTOLD.load(Relaxed));
    row.u64("sown_bh_elsewhere", ELSEWHERE.load(Relaxed));
    row.u64("sown_bh_others", OTHERS.load(Relaxed));
    row.u64("sown_bh_done", DONE.load(Relaxed));
    row.u64("sown_bh_pieces", PIECES.load(Relaxed));
    row.hex_u64("sown_bh_sum", SUM.load(Relaxed));
    row.u64("sown_bh_by_rock", BY_ROCK.load(Relaxed));
    row.u64("sown_bh_lacked", LACKED.load(Relaxed));
}
