//! A ship finds an abandoned one. X4's pilots look for one at each scan of their radar. A player's ship writes it into the
//! logbook, asks, watches over it or claims it, as its player has set; from the beginning it writes it down, no more. The
//! ships of one faction (READING of X4's factions: the Yaki) claim it at once, but for those X4's stories keep for themselves.
//! For a claim a marine leaves the crew, becomes the pilot of a pod, flies over, and is the found ship's pilot then, or goes
//! back into the crew when somebody was faster.
//! In an owned sector that script runs on the owner's PC alone. The pod was told, but not that the crew was one less, nor
//! that the ship had another owner and a pilot: a player had a new ship on one PC, and it was nobody's on the other.
//!
//! All of that is a dozen of X4's actions, each of which goes on with what the one before it gave: no script can wait there
//! for a record. So every PC has to run it, as it does a boarding (`boarded`). When the script of a ship that would claim or
//! ask looks in an owned sector for ships that may be claimed and this is one, X4 is told that it may not, and the owner
//! tells everybody which ship was found by whose (`records`). From that step on the sector is wanted by all: it is handed
//! over before all others and is nobody's. At the next scan there every pilot of it finds the ship on every PC, and X4's
//! script does the rest. The sector stays open for `WINDOW` steps, and then for as long as such a pod flies in it, at most
//! `LONGEST` from the record on.
//!
//! A ship that only writes it down goes on as it did: the logbook and the list of what was found are told (`player_news`,
//! `shared_tables`). One found ship opens its sector once for each faction that finds it: X4 writes down what a player's
//! ships have found and does not begin again either. When nobody of the faction looked while it was open, it is tried
//! `TRIES` times in all.
//!
//! While somebody joins and before a save all sectors are nobody's in any case, and what was wanted is forgotten: who joins
//! knows nothing of it.
//! Not covered: a pod that is still under way when somebody has joined and the sectors get their owners again; and a pod
//! that flies on into another owned sector. `sown_ti_alone` (`taken_in`) says when it came to that.
//! READING; no game has shown it.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{ai_script_context, component, controllable};
use x4::{Address, Cell, Row, gate, registry};

use super::commands::Runs;
use super::events::count;
use super::records::{self, Numbers};
use super::searched::FitsFn;
use super::trade::sites::{Site, original};
use super::wanted::{who, x4s};
use super::wishes::Asks;
use super::{PLAN, built, hangs, leave, local, people, pilot, stores, travel, values};
use crate::determinism::scripts::md::script_rng;
use crate::players::factions::faction_present;

/// What a ship does when it hears a signal, as its player or its faction has set: the ship, the hash of the signal's name.
/// The two functions X4's menus ask ask these; the menus' first one writes the answer into one text for all threads, and the
/// map asks it beside the step.
type AnswerFn = extern "C" fn(Address, *const u64) -> Address;
/// Whether it asks its player first.
type AsksFn = extern "C" fn(Address, *const u64) -> u8;

/// See `AnswerFn`
const ANSWER: u32 = 0x46_2b50;
/// and `AsksFn`.
const IS_ASKED: u32 = 0x46_2ce0;
/// They with the SHA-256 of their first 16 bytes; `trade::sites` looks at them.
pub(super) const CALLED: [(u32, &CStr); 2] = [
    (ANSWER, c"2a1a8df43ab2c4df187e3cabc6b8308568d496ef5ff6af5a65ef12bfa1032f62"),
    (IS_ASKED, c"fbf9fd831b6aef791f13d0270c76f97eda53b828a7602635548ba5a0e8d9b4f6"),
];
/// The signal of a found ship,
const SIGNAL: &[u8] = b"foundabandonedship";
/// and the answer that takes it.
const CLAIM: &[u8] = b"claim";
/// The answer's name in what X4 gives back.
const NAME: usize = 8;

/// Steps the sector stays open: longer than any radar takes from one scan to the next, and long enough for a player who is
/// asked what the ship is to do.
pub(super) const WINDOW: u64 = 1800;
/// So many more each time a pod flies there at the end of them: the found ship's new pilot has something to do yet.
pub(super) const MORE: u64 = 300;
/// Steps from the record on after which the sector gets an owner in any case.
pub(super) const LONGEST: u64 = 9000;
/// How often a sector is opened for one ship and one faction when nobody of it looks there.
pub(super) const TRIES: u32 = 3;
/// Found ships at one time, at most. One more is found again when there is room.
const MOST: usize = 4;
/// Ships and factions that are remembered.
const FINDS: usize = 64;

/// The filter of X4's search: whether the ship is to be one that may be claimed.
const WISHED: usize = 0x40;
/// X4's number of the class of the smallest ships: drones and pods. Nobody claims one.
const SMALLEST: i32 = 0x5a;
/// `component::CREATION_MODE` of a wreck.
const WRECK: u32 = 1;
/// The faction of what is nobody's.
pub(super) const NOBODY: &[u8] = b"ownerless";
/// The macro of the pod X4's script sends.
const POD: &[u8] = b"ship_gen_xs_boardingpod_01_a_macro";

/// How long a sector stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stay {
    /// The step it ends in, if no pod flies then; 0: the sector still has an owner.
    ends: u64,
    /// The step it ends in anyway.
    last: u64,
}

impl Stay {
    /// The record is done in step `tick`.
    pub(super) const fn new(tick: u64) -> Self {
        Self { ends: 0, last: tick + LONGEST }
    }

    /// Whether it goes on after step `tick`; `is_open`: the sector has no owner; `flies`: a pod does, there. Asked only while
    /// it is open: in a sector with an owner a pod may be on one PC alone. When it got one again, by a record that was on its
    /// way, its time begins anew with the next opening.
    pub(super) fn goes_on(&mut self, tick: u64, is_open: bool, flies: impl FnOnce() -> bool) -> bool {
        if tick >= self.last {
            return false;
        }
        if !is_open {
            self.ends = 0;
        } else if self.ends == 0 {
            self.ends = tick + WINDOW;
        } else if tick >= self.ends {
            if !flies() {
                return false;
            }
            self.ends = tick + MORE;
        }
        true
    }
}

/// How often a sector was opened for a ship and a faction. The oldest is forgotten for a new one.
pub(super) struct Finds<const N: usize> {
    /// The ship's key and the faction's name, and how often.
    all: [Cell<([u64; 2], u32)>; N],
    /// The place of the next one.
    next: AtomicUsize,
}

impl<const N: usize> Finds<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new(([0; 2], 0)) }; N], next: AtomicUsize::new(0) }
    }

    /// The place of `what`.
    fn place(&self, what: [u64; 2]) -> Option<&Cell<([u64; 2], u32)>> {
        self.all.iter().find(|own| own.get().0 == what)
    }

    /// Its sector is opened once more.
    pub(super) fn opens(&self, what: [u64; 2]) {
        let own = self.place(what).unwrap_or_else(|| {
            let own = &self.all[self.next.fetch_add(1, Relaxed) % N];
            own.set((what, 0));
            own
        });
        own.set((what, own.get().1 + 1));
    }

    /// Somebody of the faction looked while it was open.
    pub(super) fn is_seen(&self, what: [u64; 2]) {
        if let Some(own) = self.place(what) {
            own.set((what, TRIES));
        }
    }

    /// The sector is not opened for it again.
    pub(super) fn is_over(&self, what: [u64; 2]) -> bool {
        self.place(what).is_some_and(|own| own.get().1 >= TRIES)
    }

    /// None any longer.
    fn clear(&self) {
        self.all.iter().for_each(|own| own.set(([0; 2], 0)));
        self.next.store(0, Relaxed);
    }
}

/// A sector that is open, or is to be, for a found ship.
#[derive(Clone, Copy)]
struct Open {
    /// The sector's key.
    sector: u64,
    /// The ship's key and the name of the faction that found it.
    what: [u64; 2],
    /// The ship's runtime ID here.
    ship: u64,
    /// How long.
    stay: Stay,
}

/// What the owners' scripts found: told.
static ASKS: Asks = Asks::new();
/// See `Open`.
static OPEN: [Cell<Option<Open>>; MOST] = [const { Cell::new(None) }; MOST];
/// See `Finds`.
static FINDS_SO_FAR: Finds<FINDS> = Finds::new();

/// Looks of this PC's scripts that were not to find such a ship.
static HIDDEN: AtomicU64 = AtomicU64::new(0);
/// They were about one that no other PC knows.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Somebody of the faction looked while the sector was open: the same on every PC.
static SEEN: AtomicU64 = AtomicU64::new(0);
/// Steps in which a sector was open for that, or was to be: the same on every PC.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// Sectors a pod kept open to the last step: the same on every PC.
static CUT: AtomicU64 = AtomicU64::new(0);
/// The records, and who looked: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    close();
    FINDS_SO_FAR.clear();
    SUM.store(0, Relaxed);
}

/// No sector is kept open any longer.
fn close() {
    OPEN.iter().for_each(|own| own.set(None));
}

/// X4 asks for a search whether the object at `object` may be claimed, as `filter` wishes it.
pub(super) extern "C" fn on_capturable(filter: Address, object: usize) -> u8 {
    let fits = original::<FitsFn>(Site::Capturable)(filter, object);
    let ship = Address::new(object);
    if fits == 0
        || filter.offset(WISHED).load_plain::<u8>() == 0
        || !gate::on_frame_thread()
        || !is_found(ship)
    {
        return fits;
    }
    match who() {
        Runs::Here if PLAN.is_far() && may_claim() => {
            tell(ship);
            count(&HIDDEN);
            0
        }
        Runs::Everyone => {
            note(ship);
            fits
        }
        _ => fits,
    }
}

/// The object at `ship` is a ship that is nobody's and has nobody aboard: X4's script begins with such a one.
fn is_found(ship: Address) -> bool {
    let is_small = || ship.component().and_then(|own| own.is_class(SMALLEST)) != Some(false);
    pilot::is_ship(ship)
        && !is_small()
        && ship.offset(component::CREATION_MODE).load_plain::<u32>() != WRECK
        && faction_at(ship).is_none_or(|name| name == values::hash(NOBODY))
        && pilot::of(ship).is_none()
        && people::aboard(ship.offset(controllable::proposed::PEOPLE)).next().is_none()
}

/// The name of the faction the object at `object` belongs to.
fn faction_at(object: Address) -> Option<u64> {
    let own = faction_present::owner_of(Opaque::of_value(object.value()));
    Some(own).filter(|own| !own.is_null()).and_then(values::name_hash)
}

/// The name of the faction of the pilot whose script runs.
fn finder() -> Option<u64> {
    let context = script_rng::open_ai_contexts().next()?;
    let entity = Address::new(context).offset(ai_script_context::ENTITY).read::<Address>()?;
    if entity.is_null() { None } else { faction_at(entity) }
}

/// The ship whose pilot's script runs claims what it finds, or asks its player.
fn may_claim() -> bool {
    let entity = script_rng::open_ai_contexts()
        .next()
        .and_then(|context| Address::new(context).offset(ai_script_context::ENTITY).read::<Address>());
    entity.and_then(hangs::ship_over).is_some_and(|ship| {
        let signal = values::hash(SIGNAL);
        let answer = values::letters(x4s::<AnswerFn>(ANSWER)(ship, &raw const signal), NAME);
        answer.is_some_and(|own| own.bytes() == CLAIM)
            || x4s::<AsksFn>(IS_ASKED)(ship, &raw const signal) != 0
    })
}

/// A script of a sector of this PC's found `ship`.
fn tell(ship: Address) {
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let Some((key, finder)) = leave::key_told(runtime).zip(finder()) else {
        return count(&NAMELESS);
    };
    let what = [key, finder];
    let is_told = OPEN.iter().filter_map(Cell::get).any(|own| own.what == what);
    if !is_told && !FINDS_SO_FAR.is_over(what) {
        ASKS.ask(records::FOUND, Some([key, finder, local::sector_key(ship.value()), 0]));
    }
}

/// A script every PC runs found `ship`: when its sector is open for that, and for that faction, it has served.
fn note(ship: Address) {
    if OPEN.iter().all(|own| own.get().is_none()) {
        return;
    }
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let Some(finder) = finder() else { return };
    let is_it = |own: &Open| own.ship == runtime && own.what[1] == finder && !FINDS_SO_FAR.is_over(own.what);
    if let Some(own) = OPEN.iter().filter_map(Cell::get).find(is_it) {
        FINDS_SO_FAR.is_seen(own.what);
        count(&SEEN);
        SUM.store(built::more(SUM.load(Relaxed), own.what[0], finder, gate::tick()), Relaxed);
    }
}

/// Every PC, in the record's step: the sector of that ship is to be everybody's.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |&[key, finder, sector, ..]| {
        let what = [key, finder];
        let place = OPEN.iter().find(|own| own.get().is_none());
        let Some(place) = place.filter(|_| PLAN.place_of(sector).is_some()) else {
            return false;
        };
        if OPEN.iter().filter_map(Cell::get).all(|own| own.what != what) {
            place.set(Some(Open {
                sector,
                what,
                ship: leave::runtime_of(key),
                stay: Stay::new(gate::tick()),
            }));
            FINDS_SO_FAR.opens(what);
        }
        SUM.store(built::more(SUM.load(Relaxed), key, finder, sector), Relaxed);
        true
    });
}

/// Every PC after each step: which sectors stay open.
pub(super) fn look() {
    if travel::is_closed() {
        return close();
    }
    let tick = gate::tick();
    for place in &OPEN {
        let Some(mut own) = place.get() else { continue };
        let is_open = PLAN.owner_of(own.sector, |_| false) == 0;
        let goes_on = own.stay.goes_on(tick, is_open, || has_pod(own.sector));
        CUT.fetch_add(u64::from(!goes_on && tick >= own.stay.last), Relaxed);
        count(&STEPS);
        place.set(goes_on.then_some(own));
    }
}

/// A pod as X4's script sends one flies in the sector with the key `sector`.
fn has_pod(sector: u64) -> bool {
    let Some((map, pod)) = registry::map().zip(stores::macro_of(values::hash(POD))) else {
        return false;
    };
    let mut is_there = false;
    registry::each_live(map, |own| {
        let own = Address::of(own);
        let is_pod = || own.offset(component::MACRO).load_plain::<Address>() == pod;
        is_there = is_there || is_pod() && local::sector_key(own.value()) == sector;
    });
    is_there
}

/// The sectors that are to be everybody's now.
pub(super) fn sectors() -> impl Iterator<Item = u64> {
    OPEN.iter().filter_map(Cell::get).map(|own| own.sector)
}

/// The part of the `PERF_MORE` row. `sown_fo_done`, `_void`, `_seen`, `_steps`, `_cut` and `_sum` are the same on every PC,
/// `_unsent` and `_apart` 0.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_fo_done", &ASKS.done),
        ("sown_fo_void", &ASKS.void),
        ("sown_fo_seen", &SEEN),
        ("sown_fo_steps", &STEPS),
        ("sown_fo_cut", &CUT),
        ("sown_fo_told", &ASKS.told),
        ("sown_fo_hidden", &HIDDEN),
        ("sown_fo_nameless", &NAMELESS),
        ("sown_fo_unsent", &ASKS.unsent),
        ("sown_fo_apart", &ASKS.apart),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex64("sown_fo_sum", SUM.load(Relaxed));
}
