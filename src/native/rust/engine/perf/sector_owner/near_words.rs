//! The words of X4's scripts that X4 answers from what is laid out near a player: the plan of a floor, what is in the
//! physics, how something moves. The PC that works a sector out has that, the others do not, and a story all PCs run would go
//! one way there and another way elsewhere. MEASURED in near94h-first: "can this room be walked in now" was yes on one PC and
//! no on the other at step 1,549; there a person set out, here the story waited for five seconds, and at 1,564 the worlds had
//! parted. One line of `WORDS` for each such word. What a script does with it, on every PC in the same step, goes by what the
//! owner of the sector told last (`ways`): all PCs ask, the owner's X4 answers and tells what is new, some steps later, and
//! looks at it again for a while without being asked. Until something is told all hear the `first` answer: the one that shows
//! least when it is wrong. A script's condition is not answered here: it waits for the owner's word as any other does
//! (`looks`, `truths`). X4's own evaluator gives the owner's answer, so a word needs no address of X4's.
//! THE STATE OF A DOCK (`.dockstate`): at rest, somebody comes in, somebody goes out. Only the owner's X4 lets ships land and
//! start, the others put a ship into its dock with the sector's turn. MEASURED, test-landings-0507a: twice in four worlds (step
//! 1,438 of the second, 2,400 of the third) the pilot of a ship that was landing was made, and X4's script asked whether the
//! ship lies still. The dock was at rest on one PC (1), and not on the other (6 and 2): he idled here and took the controls
//! there. First all hear that a dock is at rest: so it is for whoever lies in one, and seconds later for whoever comes in;
//! and when the ship starts its pilot is told so by itself. `sown_wd_docks` (so many times) is the same on every PC; `sown_wd_docks_own` (this PC's X4 says
//! otherwise) is each PC's own: above 0 on one of them, this was needed, and on the owner's it is how often all heard of a
//! landing too late. In a sector nobody owns each X4 answers for itself, for all docks there rest when it opens.
//! Not covered: a pilot made while his ship starts idles until it lands again (READING).
//! IN A SECTOR NOBODY OWNS the PC of the lowest slot answers in the owner's place (`ways::speaks`), for a ship that came out of an
//! owned one has its rooms in another state on each PC. `sown_wd_free` (asked there) is the same on every PC; `sown_wd_free_own`
//! (this PC's X4 says otherwise) is each PC's own, and `sown_wd_free_at` the key of the last such thing: above 0 on a PC that does
//! not speak, the worlds would have parted there.
//! THE PLAN OF A FLOOR is asked for by an action, too: the place on the floor under a point, for somebody a story puts there. It
//! is asked once, so an answer that is told comes too late, and only a PC with the plan can work it out. In a sector with an
//! owner nobody has a plan then, on the owner's PC neither: the stories go on as they do for a room nobody is near, and put the
//! person where they wanted it. What is lost: somebody in a player's sight who would have walked there is put there at once, as
//! it is in X4 for everybody who is not in the sector of the first player.
//! `sown_wd_floors` (so many times) is the same on every PC, `sown_wd_plans` (this PC had one) is not, and `sown_wd_bound` (it
//! would have named another one on the way to a place, see `ways`) neither: above 0 on one PC alone, each was needed.
//! `sown_wd_asked` is the same on every PC, and so is what was heard (`sown_wp_sum`). `sown_wd_own` is each PC's own: so many
//! times its X4 would have said something else. Above 0 on a PC that does not work the place out, this was needed and stands.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{blackboard, nav_mesh_cache, value};
use x4::{Address, Row, facts::Function};

use super::events::count;
use super::{Decides, answers, attention, books, decides, leave, local, records, told, ways};

/// X4 looks up the plan of the floor of what one can walk in; null: it has none.
pub(super) type PlanFn = extern "C" fn(Address) -> Address;
/// That.
const PLAN_OF: Function = nav_mesh_cache::proposed::function::WALKABLE_NAV_HELPER;
/// Where it stands (9.00).
pub(super) const PLAN: u32 = PLAN_OF.rva;

/// X4's types of numbers that are no integer: one of 32 bits, one of 64. A time is one of 64, too.
const SHORT: u32 = 4;
/// See `SHORT`.
const LONG: u32 = 7;
/// X4's type for yes and no and whole numbers.
const WHOLE: u32 = value::proposed::TYPE_INTEGER;
/// X4's type for the state of a dock, a whole number, too (0xcce1c0).
const DOCK_STATE: u32 = 0x35;
/// `dockstate`: X4's number of the property.
const DOCK: u32 = 0x13b;

/// A word of scripts.
pub(super) struct Word {
    /// X4's number of the property,
    pub(super) number: u32,
    /// the type of X4's answer: a number, see above,
    pub(super) kind: u32,
    /// what everybody hears until the owner has told it,
    pub(super) first: f64,
    /// and whether one PC answers for all in a sector nobody owns, too.
    pub(super) for_free: bool,
}

/// All of them.
pub(super) const WORDS: [Word; 2] = [
    // iscurrentlywalkable: the floor has a plan, and no part of the room moves. The story of the people asks it of each room
    // somebody is in, before it plans the way. Yes: as where nobody is near. A walk that cannot begin ends by itself after
    // some seconds.
    Word { number: 0x245, kind: WHOLE, first: 1.0, for_free: true },
    // It is at rest.
    Word { number: DOCK, kind: DOCK_STATE, first: books::RESTS as f64, for_free: false },
];

/// Asked by scripts every PC runs: the same on every PC.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Those this PC's X4 says otherwise.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Scripts all PCs run asked for the state of a dock: the same on every PC.
static DOCKS: AtomicU64 = AtomicU64::new(0);
/// Those this PC's X4 says otherwise.
static DOCKS_OWN: AtomicU64 = AtomicU64::new(0);
/// Asked in a sector nobody owns: the same on every PC.
static FREE: AtomicU64 = AtomicU64::new(0);
/// Those this PC's X4 says otherwise,
static FREE_OWN: AtomicU64 = AtomicU64::new(0);
/// and the key of the last thing it was.
static FREE_AT: AtomicU64 = AtomicU64::new(0);
/// A story asked for a place on a floor in a sector with an owner: the same on every PC.
static FLOORS: AtomicU64 = AtomicU64::new(0);
/// Those with a plan here.
static PLANS: AtomicU64 = AtomicU64::new(0);
/// This PC's X4 names another one on the way to a place than everybody hears.
static BOUND: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let counters = [&ASKED, &FLOORS, &FREE, &FREE_OWN, &FREE_AT, &DOCKS, &DOCKS_OWN];
    counters.iter().for_each(|own| own.store(0, Relaxed));
}

/// See `BOUND`.
pub(super) fn note_bound(is_other: bool) {
    BOUND.fetch_add(is_other.into(), Relaxed);
}

/// This PC has somebody near the live thing at `place`, a room or what one walks in, and no plan of its floor: whoever asks for a way
/// there hears that there is none.
pub(super) fn is_bare(place: Address) -> bool {
    attention::here(place) >= attention::NEARBY && PLAN_OF.as_c_fn::<PlanFn>()(place).is_null()
}

/// The plan of the floor of the live thing at `place`, a room or what one walks in, on this PC; None: it has none here.
pub(super) fn plan_of(place: Address) -> Option<Address> {
    Some(PLAN_OF.as_c_fn::<PlanFn>()(place)).filter(|own| !own.is_null())
}

/// An action of a script looks for a place on the floor of the live thing at `place`: the plan of that, or none.
pub(super) extern "C" fn on_plan(place: Address) -> Address {
    let own = PLAN_OF.as_c_fn::<PlanFn>()(place);
    if !told::is_outside()
        || !attention::is_on()
        || decides(local::sector_key(place.value())) == Decides::Everyone
    {
        return own;
    }
    if told::is_common() {
        count(&FLOORS);
        PLANS.fetch_add((!own.is_null()).into(), Relaxed);
    }
    Address::NULL
}

/// The property with X4's number `number` is one of `WORDS`.
pub(super) fn covers(number: u32) -> bool {
    WORDS.iter().any(|own| own.number == number)
}

/// The number that X4's value of type `kind` with the payload `held` is; None: it is no number.
pub(super) fn number_in(kind: u32, held: u64) -> Option<f64> {
    match kind {
        WHOLE | DOCK_STATE => Some((held as u32 as i32).into()),
        SHORT => Some(f32::from_bits(held as u32).into()),
        LONG | blackboard::proposed::VALUE_KIND_TIME => Some(f64::from_bits(held)),
        _ => None,
    }
}

/// X4's value of type `kind` for `number`, see `number_in`.
pub(super) fn value_of(kind: u32, number: f64) -> [u64; 2] {
    let held = match kind {
        WHOLE | DOCK_STATE => u64::from(number as i32 as u32),
        SHORT => u64::from((number as f32).to_bits()),
        _ => number.to_bits(),
    };
    [kind.into(), held]
}

/// What this PC's X4 says to the word `number` of the live thing at `object`; None: it has no number for it.
pub(super) fn here(object: Address, number: u32) -> Option<f64> {
    let [kind, held] = answers::plain(object, number)?;
    number_in(kind as u32, held)
}

/// A script at work asks for the word `number` of the live thing at `object`; `is_common`: every PC runs it. X4's value it
/// gets for that; None: X4 answers, for the thing has no such number, or nobody speaks for all where everybody works the place out.
pub(super) fn answer(object: Address, number: u32, is_common: bool) -> Option<[u64; 2]> {
    let word = WORDS.iter().find(|own| own.number == number)?;
    if !attention::is_on() {
        return None;
    }
    let sector = local::sector_key(object.value());
    let is_free = decides(sector) == Decides::Everyone;
    if is_free && !(word.for_free && is_common && records::first_there() != 0) {
        return None;
    }
    let here = here(object, number)?;
    let heard = ways::word(object, number, sector, is_common, word.first, here);
    if is_common {
        count(&ASKED);
        OWN.fetch_add(u64::from(heard != here), Relaxed);
        FREE.fetch_add(is_free.into(), Relaxed);
        if number == DOCK {
            count(&DOCKS);
            DOCKS_OWN.fetch_add(u64::from(heard != here), Relaxed);
        }
        if is_free && heard != here {
            count(&FREE_OWN);
            FREE_AT.store(leave::key_by_all(attention::runtime_of(object)).unwrap_or(0), Relaxed);
        }
    }
    Some(value_of(word.kind, heard))
}

/// Its part of the `PERF_NEWER` row: `_asked`, `_docks` and `_free` are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wd_asked", ASKED.load(Relaxed));
    row.u64("sown_wd_own", OWN.load(Relaxed));
    row.u64("sown_wd_docks", DOCKS.load(Relaxed));
    row.u64("sown_wd_docks_own", DOCKS_OWN.load(Relaxed));
    row.u64("sown_wd_free", FREE.load(Relaxed));
    row.u64("sown_wd_free_own", FREE_OWN.load(Relaxed));
    row.hex64("sown_wd_free_at", FREE_AT.load(Relaxed));
    row.u64("sown_wd_floors", FLOORS.load(Relaxed));
    row.u64("sown_wd_plans", PLANS.load(Relaxed));
    row.u64("sown_wd_bound", BOUND.load(Relaxed));
}
