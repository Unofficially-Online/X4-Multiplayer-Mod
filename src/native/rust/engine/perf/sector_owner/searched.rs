//! Which ships of an owned sector a script's search of a space finds. X4 goes through what hangs on each zone, so it finds
//! no ship that is docked. The owner's PC has a ship land or start at once and the others in the next turn, so a search
//! that every PC makes found one ship more on one of them (MEASURED, four games: the same two ships in the same sweep of a
//! mod's script each time).
//!
//! For a script from outside a ship hangs on what was told (`hangs`), and here it is found there. X4 goes through the zone
//! as always; what was told to hang on something else goes out of its list again; and then X4 goes through a stand-in for
//! the zone, on which the ships hang that were told to and do not here. So X4 itself says of each of them whether it is
//! what the script looks for. The order does not count: the found ones are put in one before the script gets them.
//!
//! A search that asks whether a ship is docked (`docked`) looks at the ship itself for that, whatever list it goes through:
//! it is docked when it hangs on a bay. So a mission found other ships on each PC, chose another victim, and the PCs went
//! apart (MEASURED, jump-88, step 2,463: 34 ships here and 36 there). There, too, the ship hangs on what was told (`on_docked`).
//!
//! `sown_se_sum` is made of what the searches of the scripts that run on every PC found so, in no order: equal on all PCs,
//! or this does not do what it says. The same for the ships that were asked whether they are docked, with the answers:
//! `sown_se_docked` and `sown_se_docked_sum`; the first above 0 says that this stands. X4 asks a ship that hangs elsewhere here
//! than it was told to once too often, in the zone it does not count for: such an ask is in no number (`is_everybodys`).
//! Where the ships are and how they fly it asks in another order on each PC, too, so that is not noted at all while X4 goes
//! through a zone (`is_walking`); what it finds is (MEASURED, q89-first: a faction's patrol found the same ships on both PCs
//! in all eight of its searches, and asked 13 of them here and 14 there).
//!
//! A search can also ask what an object hangs in, however deep (`on_within`), or right on (`on_upon`): "not on a highway" is
//! asked so. X4 goes up from the ship itself, too, and a ship enters a highway on its owner's PC at once and on the others in
//! the next turn. MEASURED (near32-long, step 21,679): X4 looks for one of the company's ships that is on no highway, to put
//! a lock box near it, and chose by chance among 40 on one PC and among 41 on the other; only one PC went on to look for the
//! place. X4 now goes up from what was told. `sown_se_hangs` and `_sum` are the same on every PC, the first above 0 says that
//! this stands; `_otherwise` counts the ships that hung elsewhere here.
//! A SHIP ONLY ONE PC HAS IS IN NONE OF THESE NUMBERS (`is_lone`). X4 makes the small ships of its mass traffic, the police
//! among them, and the drones of a station beside a player on the PC of the sector's owner alone, and that PC keeps for its own
//! scripts where they hang. A search goes through them there, and no script that every PC runs gets one: they go out of its list
//! at the end (`looks::leaves_out`, `sown_lk_alone`). MEASURED (off179b-0586): in 2,930 a search of the zone 52abb found three
//! police ships of player 2's more on PC 2, `sown_se_all` and `_sum` were unlike from there on, and just these three were left
//! out of what the script got; how often scripts searched and what they saw was the same on both PCs to the last row, 4,400. In
//! 3,191 and 3,296 PC 1 asked 22 and 168 times more whether a ship is docked, each time of ships without a number all PCs share
//! (worked back out of `sown_se_docked_sum`). `sown_se_lone`: how often a search came to such a ship, each PC's own; above 0
//! says that this stands.
//! Not covered: a search for the docks of a station finds what lies in them here; what hangs on a ship, and a ship on another
//! ship, goes up from there as it is here; and a filter that counts the object itself in is left to X4 (`_with_itself`, no
//! script of X4's own was seen to ask so).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, guard, lockstep};

use super::events::count;
use super::hangs::parent_of;
use super::trade::sites::{self, Site};
use super::{Decides, decides, gives, hangs, leave, local, on_ropes, pilot, told};

/// X4 goes through a zone: it, the list to fill, what the script looks for.
pub(super) type WalkFn = extern "C" fn(Address, Address, Address);
/// X4's filter for whether an object is docked, and an object. Whether that is as the script looks for it.
pub(super) type FitsFn = extern "C" fn(Address, usize) -> u8;

/// The entries: for ships, for ships by their real class, and for any object.
const SITES: [Site; 3] = [Site::Ships, Site::RealShips, Site::Objects];
/// In a space: what hangs on it. That is all those three look at.
const CHILDREN: usize = 0xa8;
/// Things a stand-in has at most; with more there is another one after it.
const MOST: usize = 128;

/// Ships that were found where they were told to hang, but do not here,
static ADDED: AtomicU64 = AtomicU64::new(0);
/// and those that hang where they were not told to.
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);
/// Ships such a search found that nothing was told of: another PC may not have them.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Those a search came to that only this PC has: they are in no number of everybody's.
static LONE: AtomicU64 = AtomicU64::new(0);
/// Every PC: the ships of owned sectors that scripts found which all of them run,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and one number made of them.
static SUM: AtomicU64 = AtomicU64::new(0);
/// What searches asked of the ships of owned sectors.
struct Asked {
    /// Every PC: how many ships were asked,
    times: AtomicU64,
    /// and one number made of them and the answers.
    sum: AtomicU64,
    /// Those that hang on something else here than they were told to.
    otherwise: AtomicU64,
}

impl Asked {
    const fn new() -> Self {
        Self { times: AtomicU64::new(0), sum: AtomicU64::new(0), otherwise: AtomicU64::new(0) }
    }

    /// The answer of X4's filter at `site` for the object at `object`, a ship by what was told of it.
    fn of(&self, site: Site, filter: Address, object: usize) -> u8 {
        let fits = sites::original::<FitsFn>(site);
        let own = if object != 0 && told::is_outside() { hangs::in_search(object) } else { None };
        let Some(own) = own else {
            return fits(filter, object);
        };
        let answer = fits(filter, own);
        self.otherwise.fetch_add(u64::from(own != object), Relaxed);
        if told::is_common() && is_everybodys(Address::new(object)) && !is_waiting(Address::new(object)) {
            let key = gives::key_at(Address::new(object)).unwrap_or(0);
            self.sum.fetch_add(lockstep::seed(0, gate::tick(), key, u64::from(answer), 0, 0), Relaxed);
            count(&self.times);
        }
        answer
    }
}

/// Whether they are docked,
static DOCKED: Asked = Asked::new();
/// and what they hang in or on.
static HANGS: Asked = Asked::new();
/// Ships that hang elsewhere here, asked by a filter that counts the object itself in: X4's own answer.
static WITH_ITSELF: AtomicU64 = AtomicU64::new(0);
/// In X4's filter for what an object hangs in: whether the object itself counts, too (a byte).
const COUNTS_ITSELF: usize = 0x40;

/// How X4 comes to the things it looks at now.
#[derive(Clone, Copy, Debug)]
pub(super) enum Way {
    /// Not through a zone, or for no script from outside.
    Other,
    /// They hang on a zone here,
    Here,
    /// or were told to and do not (`stand_in`).
    Told,
}

/// See `Way`.
static WAY: Cell<Way> = Cell::new(Way::Other);

/// X4 comes to things this way while `walk` runs.
pub(super) fn by(way: Way, walk: impl FnOnce()) {
    let before = WAY.get();
    WAY.set(way);
    guard::finally(walk, || WAY.set(before));
}

/// X4 goes through a zone for a search of a script from outside.
pub(super) fn is_walking() -> bool {
    !matches!(WAY.get(), Way::Other)
}

/// Only this PC has the live `ship`, or each PC has it under a number of its own: no script every PC runs gets it in the end
/// (`looks::leaves_out`).
fn is_lone(ship: Address) -> bool {
    leave::only_here(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// This PC alone has the live `thing` on a rope: for the others nothing is told of it, and they count nothing (`on_ropes`).
fn is_waiting(thing: Address) -> bool {
    on_ropes::is_waiting(thing.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// Every PC's search asks the live `object`, of a sector with an owner, here and now: it is no ship that only this PC has, or
/// comes to this way.
pub(super) fn is_everybodys(object: Address) -> bool {
    if !told::is_or_was_ship(object) {
        return true;
    }
    let is_lone = is_lone(object);
    LONE.fetch_add(is_lone.into(), Relaxed);
    let is_told = || told::parent_id(object, local::sector_key(object.value())).is_some();
    comes_to_all(WAY.get(), is_lone, || told::hangs_as_told(object), is_told)
}

/// Every PC's search comes to a ship this `way`. `is_lone`: only this PC has it; `as_told`: it hangs where it was told to;
/// `is_told`: something was told of it.
pub(super) fn comes_to_all(
    way: Way,
    is_lone: bool,
    as_told: impl FnOnce() -> bool,
    is_told: impl FnOnce() -> bool,
) -> bool {
    !is_lone
        && match way {
            Way::Told => true,
            Way::Here => as_told(),
            Way::Other => is_told(),
        }
}

/// Another session begins.
pub(super) fn forget() {
    [&ALL, &SUM, &DOCKED.times, &DOCKED.sum, &HANGS.times, &HANGS.sum]
        .iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// What hangs on a space, as X4 knows it: a word of its own, where the lists by the kind of the connection begin and end, the
/// end of their room, and how many are in them. The second kind is the first those three look at.
type Children = [usize; 5];
/// One list: where it begins and ends, the end of its room, and how many are in it.
type List = [usize; 4];

/// The address of `own`.
fn at<T>(own: &T) -> usize {
    core::ptr::from_ref(own).expose_provenance()
}

/// Have `walk` go through a stand-in for a zone on which `ships` hang.
pub(super) fn stand_in(ships: &[Address], walk: impl FnOnce(Address)) {
    let first = ships.as_ptr().expose_provenance();
    let end = first + size_of_val(ships);
    let lists: [List; 2] = [[first, first, first, 0], [first, end, end, ships.len()]];
    let begin = at(&lists);
    let over = begin + size_of_val(&lists);
    let children: Children = [0, begin, over, over, ships.len()];
    let mut zone = [0usize; CHILDREN / 8 + 1];
    zone[CHILDREN / 8] = at(&children);
    walk(Address::new(at(&zone)));
}

/// Have `walk` go through stand-ins on which all of `things` hang, `MOST` of them on each.
pub(super) fn stand_ins(mut things: impl Iterator<Item = Address>, mut walk: impl FnMut(Address)) {
    let mut own = [Address::NULL; MOST];
    loop {
        let mut next = 0;
        for (to, thing) in own.iter_mut().zip(&mut things) {
            *to = thing;
            next += 1;
        }
        if next == 0 {
            return;
        }
        stand_in(&own[..next], &mut walk);
    }
}

/// X4's list at `found` keeps only those from `from` on that `stays` says yes to. How many went.
pub(super) fn keep(found: Address, from: usize, stays: impl Fn(Address) -> bool) -> usize {
    let [first, end] = found.load_plain::<[usize; 2]>();
    let mut to = first + from * 8;
    for own in (to..end).step_by(8) {
        let object = Address::new(own).load_plain::<Address>();
        if stays(object) {
            Address::new(to).store_plain(object);
            to += 8;
        }
    }
    found.offset(8).store_plain(to);
    (end - to) / 8
}

/// How many X4's list at `found` has.
pub(super) fn length(found: Address) -> usize {
    let [first, end] = found.load_plain::<[usize; 2]>();
    (end - first) / 8
}

/// X4 goes through `zone` for a script's search and puts what is `wished` for into its list `found`.
pub(super) extern "C" fn on_walk<const N: usize>(zone: Address, found: Address, wished: Address) {
    let walk = sites::original::<WalkFn>(SITES[N]);
    let before = length(found);
    if !told::is_outside() || zone.is_null() {
        return walk(zone, found, wished);
    }
    by(Way::Here, || walk(zone, found, wished));
    let sector = local::sector_key(zone.value());
    if decides(sector) == Decides::Everyone {
        return;
    }
    let own = zone.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let is_told_here = |ship: Address| told::parent_id(ship, sector).is_none_or(|parent| parent == own);
    LEFT_OUT.fetch_add(keep(found, before, is_told_here) as u64, Relaxed);
    let here = length(found);
    let others = told::ships_on(zone, sector).filter(|&ship| parent_of(ship) != zone);
    stand_ins(others, |zone| by(Way::Told, || walk(zone, found, wished)));
    ADDED.fetch_add((length(found) - here) as u64, Relaxed);
    if told::is_common() {
        note(zone, sector, found, before);
    }
}

/// Every PC finds these of the ships that were told: what is in X4's list at `found` from `before` on.
fn note(zone: Address, sector: u64, found: Address, before: usize) {
    let first = found.load_plain::<Address>();
    let place = gives::key_at(zone).unwrap_or(0);
    for i in before..length(found) {
        let ship = first.offset(i * 8).load_plain::<Address>();
        if is_waiting(ship) {
            continue;
        }
        if is_lone(ship) {
            count(&LONE);
        } else if told::parent_id(ship, sector).is_some() {
            let key = gives::key_at(ship).unwrap_or(0);
            SUM.fetch_add(lockstep::seed(0, gate::tick(), place, key, 0, 0), Relaxed);
            count(&ALL);
        } else if pilot::is_ship(ship) {
            count(&UNTOLD);
        }
    }
}

/// X4 asks for a search whether the object at `object` is docked as `filter` wishes it.
pub(super) extern "C" fn on_docked(filter: Address, object: usize) -> u8 {
    DOCKED.of(Site::Docked, filter, object)
}

/// Whether it hangs in something `filter` looks for, however deep,
pub(super) extern "C" fn on_within(filter: Address, object: usize) -> u8 {
    if filter.offset(COUNTS_ITSELF).load_plain::<u8>() == 0 {
        return HANGS.of(Site::Within, filter, object);
    }
    let is_elsewhere = |own: usize| own != object;
    if object != 0 && told::is_outside() && hangs::in_search(object).is_some_and(is_elsewhere) {
        count(&WITH_ITSELF);
    }
    sites::original::<FitsFn>(Site::Within)(filter, object)
}

/// or right on it.
pub(super) extern "C" fn on_upon(filter: Address, object: usize) -> u8 {
    HANGS.of(Site::Upon, filter, object)
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_se_docked", DOCKED.times.load(Relaxed));
    row.hex_u64("sown_se_docked_sum", DOCKED.sum.load(Relaxed));
    row.u64("sown_se_docked_otherwise", DOCKED.otherwise.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_se_hangs", HANGS.times.load(Relaxed));
    row.hex_u64("sown_se_hangs_sum", HANGS.sum.load(Relaxed));
    row.u64("sown_se_hangs_otherwise", HANGS.otherwise.load(Relaxed));
    row.u64("sown_se_with_itself", WITH_ITSELF.load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_se_lone", LONE.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_se_all", &ALL),
        ("sown_se_added", &ADDED),
        ("sown_se_left_out", &LEFT_OUT),
        ("sown_se_untold", &UNTOLD),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_se_sum", SUM.load(Relaxed));
}
