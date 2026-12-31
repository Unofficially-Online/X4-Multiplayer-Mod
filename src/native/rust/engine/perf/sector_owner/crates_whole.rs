//! Crates that do something to the ship or the player who takes them: ammunition, what fills a shield, data, blueprints. (Those
//! with wares: `loot`.) X4 does it in the moment of the touch: what is in a crate of ammunition goes into the ship's stores,
//! a shield fills up, and a blueprint or what somebody finds out goes to the player whose ship it is (READING, 0x3cd040,
//! 0x3cc2a0, 0x3d0800, 0x3cf6c0). In a sector with an owner the touch is on its owner's PC, and on another one only where the
//! ship's copy happens to fly into the crate, too. What a player knows lies in no sector, so no turn brings it. No game has
//! shown it: found by reading behind row 314, where a copy took a crate of wares.
//!
//! So nobody takes such a crate at the touch. The owner's PC tells which ship takes which crate, and for which player X4 asked,
//! and in the record's step every PC, the owner's too, has X4 do it: the same comes of it everywhere. Until then the crate is
//! marked as taken on the owner's PC, so X4 does not ask again. A copy that touches one takes nothing (`sown_lo_copies`), and
//! neither does a ship, or of a crate, that has no name yet.
//!
//! A CRATE LAID UNDER AN OWNER HAS A NAME ONCE A TURN HAS TOLD IT (`leave::key_told`). It keeps a number of each PC's own for good,
//! and by its number alone (`leave::key_of`) it is a stranger for as long as it lies there. MEASURED, crates2-0592 (row 314):
//! the six crates of ammunition and shields that lay there before the sector had an owner were taken by 2,420; those laid behind it
//! were touched 3,157 times by 4,889 and nobody ever got one. `sown_wc_nameless` counts touches of a ship or a crate the others have
//! not been told of yet, each PC's own: X4 asks again at the next touch. `sown_wc_unsent`, no room among the records, is to be 0.
//!
//! A PC THAT LACKS THE CRATE SAYS SO, as one that lacks the ship does (`lacks`): no turn makes a crate, so one that was told of may
//! not be there, and then the others would give the player a blueprint that the player lacks here, and nobody heard of it. Whoever has
//! done the record counts it as lost (`sown_lo_missing`), and the game is out of step. Where nobody has the crate any longer nobody
//! has done it, and nothing is lost. A crate that X4 has ended and still finds is none (`lacks::is_over`): how long X4 does
//! is each PC's own. The PC that told the record says so as well, for no turn takes from the others what a crate gave.
//! (share-audit found it by reading, 31 December.)
//! THAT HOLDS FOR DATA AND BLUEPRINTS ALONE. A shield comes right with the owner's next turn, and ammunition when the ship leaves the
//! sector or the sector is handed over (`stores`), so before all PCs work the ship out again (READING): a game must not stop for
//! everybody because a fighter took a crate of shells. So the record says which it is (`FOR_GOOD`), for who lacks the crate can not
//! know, and `sown_wc_lacked` counts such crates of ammunition and shields, on the PC that lacked one, above 0 a LOOK. `_done`, `_void`
//! and `_sum` are unlike then, too.
//!
//! X4 does not end every crate that is taken: a ship with too little room takes a part of the ammunition and leaves the rest
//! (0x3cd040), and of data only the ship X4's player flies takes any (0x3d0800). A mark that stayed on such a crate would stay on
//! the owner's PC alone: nobody could have it there, and somebody could elsewhere. So every PC takes the mark away first
//! (`go`), and X4's own end of a crate sets it again. (share-audit found it by reading, 30 December.)
//!
//! WHOSE IT IS: X4 asks for its own player at such a crate, so without a scope at the touch data and blueprints go to player 1's side,
//! here and in a sector everybody works out. From row 330's cure on `pilot_collect` opens the scope of who flies the ship, and his
//! company's, for these crates too; then the record names his slot, and its step opens the same two (`go`). READING: that slot's scope
//! brings what the player knows already, so the company alone changes places there. `as_its` would exchange what he knows once more, and
//! the blueprint would go to player 1's list.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{collectable, component};
use x4::{Address, Row, gate, guard};

use super::events::count;
use super::loot::{self, TakeFn};
use super::records::{self, Numbers};
use super::trade::sites::{Site, original};
use super::wanted::as_its;
use super::{Decides, built, lacks, leave, lone, scans};
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::players::missions::mission_owners::name::{enter_company, leave_company};

/// What a record of `loot` has for its kind when it is about such a crate: neither wares nor X4's word for some money.
pub(super) const WHOLE: u64 = 1 << 32;
/// A crate somebody has taken: X4 lets nobody take it again.
const IS_TAKEN: usize = 0x410;
/// Which number of a record says whether no turn brings what the crate gives: 1, or 0.
const FOR_GOOD: usize = 4;
/// Where X4 takes such a crate.
const SITES: [Site; 4] = [Site::TakenAmmo, Site::TakenShield, Site::TakenData, Site::TakenBlueprints];

/// Records this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// No room among the records: nobody takes it, and X4 asks again at another touch.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// The same for a ship or a crate the others have not been told of yet.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC;
static DONE: AtomicU64 = AtomicU64::new(0);
/// of a ship or a crate that is not here: the same on every PC, too.
static VOID: AtomicU64 = AtomicU64::new(0);
/// Made of every record done: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Crates of ammunition and shields this PC lacked, though it has the ship.
static LACKED: AtomicU64 = AtomicU64::new(0);

/// No turn brings what a crate of the kind `kind` of `SITES` gives.
pub(super) const fn is_for_good(kind: usize) -> bool {
    matches!(SITES[kind], Site::TakenData | Site::TakenBlueprints)
}

/// The numbers of a record: the ship, the crate and its kind in `SITES`, for the player in which slot, told in step `tick`.
pub(super) const fn numbers(ship: u64, (own, kind): (u64, usize), slot: u32, tick: u64) -> Numbers {
    let mut all = loot::numbers(ship, own, slot as u64, WHOLE, tick);
    all[FOR_GOOD] = is_for_good(kind) as u64;
    all
}

/// This PC has the ship of the record and not the crate. True: every PC must hear of it.
pub(super) fn must_tell(numbers: &Numbers) -> bool {
    let must = numbers[FOR_GOOD] != 0;
    LACKED.fetch_add((!must).into(), Relaxed);
    must
}

/// The slot of the player `x4s`, whom X4 has as its own at the moment, by who sits in each slot (`player_in`): 1 but in another
/// slot's scope.
pub(super) fn slot_of(x4s: Address, player_in: impl Fn(u32) -> Address) -> u32 {
    (2..=PLAYERS_MAX as u32).find(|&slot| !x4s.is_null() && player_in(slot) == x4s).unwrap_or(1)
}

/// The name of `object` for what this PC tells now, however it was made (see the page).
fn name_at(object: Address) -> Option<u64> {
    object.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_told)
}

/// See `loot::TakeFn`, for the kind `KIND` of `SITES`.
pub(super) extern "C" fn on_take<const KIND: usize>(own: Address, ship: Address) {
    match loot::taker(ship) {
        Decides::Everyone => original::<TakeFn>(SITES[KIND])(own, ship),
        Decides::Elsewhere => loot::note_copy(),
        Decides::Here => {
            let Some((ship, key)) = name_at(ship).zip(name_at(own)) else {
                return count(&NAMELESS);
            };
            let slot = slot_of(scans::x4s_player(), scans::player_in);
            let is_told = records::free() > loot::SPARE
                && records::tell(records::LOOT, &numbers(ship, (key, KIND), slot, gate::tick()));
            if is_told {
                own.offset(IS_TAKEN).store_plain::<u8>(1);
            }
            count(if is_told { &TOLD } else { &UNSENT });
        }
    }
}

/// Every PC, in the record's step: `ship`, None when it is not here, takes the crate. False: the crate is not here.
pub(super) fn go(ship: Option<Address>, numbers: &Numbers) -> bool {
    let [key, own, slot, ..] = *numbers;
    let is_there = |own: &Address| lone::is_crate(*own) && !lacks::is_over(*own);
    let Some(own) = leave::here(own).filter(is_there) else {
        count(&VOID);
        return false;
    };
    // On every PC, whatever comes now: the crate may live on (see the page).
    own.offset(IS_TAKEN).store_plain::<u8>(0);
    let Some(ship) = ship else {
        count(&VOID);
        return true;
    };
    SUM.store(built::more(SUM.load(Relaxed), key ^ numbers[1], slot, WHOLE), Relaxed);
    let take = || loot::of_its_kind::<TakeFn>(own, collectable::slot::TAKE.offset())(own, ship);
    match slot as u32 {
        whose @ 2.. => scans::in_scope(scans::player_in(whose), || in_company(whose, take)),
        _ => as_its(ship, take),
    }
    count(&DONE);
    true
}

/// `run` with the company of the player in slot `slot` as that of X4's player, inside that slot's scope (see the page).
fn in_company(slot: u32, run: impl FnOnce()) {
    let is_in = enter_company(slot);
    guard::finally(run, || {
        if is_in {
            leave_company(slot);
        }
    });
}

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &UNSENT, &NAMELESS, &DONE, &VOID, &SUM, &LACKED]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wc_told", TOLD.load(Relaxed));
    row.u64("sown_wc_unsent", UNSENT.load(Relaxed));
    row.u64("sown_wc_done", DONE.load(Relaxed));
    row.u64("sown_wc_void", VOID.load(Relaxed));
    row.hex_u64("sown_wc_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_wc_nameless", NAMELESS.load(Relaxed)).u64("sown_wc_lacked", LACKED.load(Relaxed));
}
