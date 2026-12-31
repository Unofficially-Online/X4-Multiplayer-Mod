//! A ZONE WITHOUT A NAME gets one on every PC in the step its sector gets an owner.
//! A ship in a sector with an owner is told in its zone, and that goes by its name. One that flies into a zone without a name
//! is told in none: the others took nothing in of where it flies, and it stayed in the zone it had there. MEASURED (hl53f-loop):
//! when player 1 got the sector 3c4 in 4,326 both PCs had a zone there that no row of the log names. While he owned it, and only
//! then, his PC's turns told ships in a zone without a name, 49 in all from 4,927 to 5,947 (`nameless=`; PC 2 none). When the
//! sector opened in 5,975 four ships flew in one on PC 1, and three of these were still in the zone 3ca on PC 2 (`O0` and `O3ca`
//! in the log); in 6,568 the game parted. That it was the same zone all the time is INFERENCE.
//! Which of X4's functions makes such a zone is not known. While nobody owns the sector it does no harm, and every PC has it.
//! So in the step the sector gets its owner every PC gives each of them the name of the place it lies at. Its number does not
//! matter, whichever list that is from.
//! THE NAME IS ONE OF THAT STEP, not of the one before: one PC alone may have such a zone (`local::has_no_name` leaves those of
//! the thread for regions without a name for that reason). What was made in the owner's first step he tells as new, with its
//! place (`zones::known_to_all`): a PC that has it by this name leaves it as it is, and one that lacks it makes it.
//!
//! `sown_un_named` counts them, and above 0 it says that the case has come and this stands. `sown_un_sum` is made of their names.
//! Where these are unlike on two PCs, one had a zone alone: no fault by itself. `sown_un_own`: those of them with a number of this
//! PC's own. Goal 0: `sown_un_none`, zones that could get no name. `sown_un_last` names the last: `step:sector:runtime ID
//! here:name`.
//! Not covered: a zone X4's thread for regions made before that step and that comes into the sector behind it
//! (`local::has_no_name`) has its name at the next owner only.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, zone};
use x4::{Address, Row, gate, lockstep};

use super::events::count;
use super::lasts::Lasts;
use super::{built, leave, local, put_down, share};
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;
use crate::determinism::creation::world_created;

/// The random word's domain of `SUM`, "X4LUNNAM".
const DOMAIN: u64 = 0x5834_4c55_4e4e_414d;

/// Zones that got their name,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// one number made of the names,
static SUM: AtomicU64 = AtomicU64::new(0);
/// those with a number of this PC's own,
static OWN: AtomicU64 = AtomicU64::new(0);
/// and those that could get none.
static NONE: AtomicU64 = AtomicU64::new(0);
/// The last with a name.
static LAST: Lasts<4, 4> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    [&NAMED, &SUM, &OWN, &NONE].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// Every PC, in the step the sector at `sector` gets its owner.
pub(super) fn closes(sector: Address) {
    let is_zone =
        |own: Address| own.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true);
    let runtime_of = |own: Address| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let (tick, key) = (gate::tick(), local::sector_key(sector.value()));
    let nameless = |&own: &Address| is_zone(own) && leave::key_by_all(runtime_of(own)).is_none();
    for own in built::children(sector).filter(nameless) {
        let runtime = runtime_of(own);
        let name = share::place_in(own, sector).map(|place| put_down::name_at(tick, key, place));
        match name.filter(|&name| world_created::adopt(runtime, name)) {
            Some(name) => {
                count(&NAMED);
                SUM.fetch_add(lockstep::seed(DOMAIN, tick, name, 0, 0, 0), Relaxed);
                OWN.fetch_add(is_own(runtime).into(), Relaxed);
                LAST.add([tick, key, runtime, name]);
            }
            None => count(&NONE),
        }
    }
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_un_named", NAMED.load(Relaxed));
    row.hex_u64("sown_un_sum", SUM.load(Relaxed));
    row.u64("sown_un_own", OWN.load(Relaxed));
    row.u64("sown_un_none", NONE.load(Relaxed));
    LAST.field(row, "sown_un_last");
}
