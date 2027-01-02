//! What an owned sector does happens on one PC only, so nothing it draws from may be shared: a runtime ID given while its
//! Move, one of its scripts or an event of one of its objects runs comes from this PC's own list. The owner and the
//! other PCs ask the same question, so both leave the shared list alone.
//! By the rule 'near' a player's own place has an owner too, and near a player X4's thread for regions makes a zone for each
//! rock field's cell. It does so on that PC alone, beside the step (`beside`): the zone took a shared number there (MEASURED,
//! near90-first, step 776).
//! A MISSION SCRIPT RUNS ON EVERY PC, also when it hears of a death in an owned sector, which X4 hands it in the same step
//! everywhere (`events`). So what it makes then has the numbers and the name codes all PCs share, as what it makes on its own
//! clock. Before, each PC took them from its own part, and the thing was a stranger there for good: a hand-over passed its
//! orders by, and X4's script for mines and towers, which keeps its plans by its ships' name codes, had other ones on each PC.
//! MEASURED (the saves of both PCs of s89-save and hl89-off): five ships that script asked for when one of its own was lost,
//! made in one step with one seed, with another number, another name code and another order's number on each PC.
//! So with a ship's script outside that hears of such a death, READING: it gives its ship an order or sends out drones in the
//! same step on every PC. With a script open that script says whose work it is, by where its ship is (`script_owned`); the
//! event's source says it only for what X4 does by itself.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::{ai_script_context, component, container, sector, thread_state, zone};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, os, thread, tls};

use super::clock::{self, Part};
use super::{
    Decides, by_sector, decides, flies, late, leave, less, missing, news, numbers, owner_now, spent, starts,
    stock, touched, trade, whereto, zones,
};
use crate::determinism::creation::runtime_ids::level;
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;
use crate::determinism::creation::world_identity;
use crate::determinism::scripts::md::script_rng;
use crate::perf::fight_move::{batch, owned};

/// Parents from an object up to its sector, at most.
const PARENTS: usize = 16;
/// Script scopes looked at from the running one outwards.
const SCOPES: usize = 16;

/// The Move of an owned sector runs, or the owner's state is written into this PC's world.
static IN_SECTOR: AtomicBool = AtomicBool::new(false);
/// The object whose event X4 delivers now; 0: none.
static EVENT_SOURCE: AtomicUsize = AtomicUsize::new(0);
/// Runtime IDs given from this PC's own list for an owned sector.
static IDS: AtomicU64 = AtomicU64::new(0);
/// Runtime IDs of the shared list for what a script every PC runs made when it heard of something in an owned sector: the same
/// on every PC.
static HEARD_IDS: AtomicU64 = AtomicU64::new(0);
/// The thread beside the step's on which X4 makes something in a sector with an owner; 0: none.
static BESIDE: AtomicU32 = AtomicU32::new(0);
/// Runtime IDs given to that from this PC's own list. Each PC's own.
static BESIDE_IDS: AtomicU64 = AtomicU64::new(0);
/// Looks of an owned sector's work at containers elsewhere, which moved nothing there.
static PAST: AtomicU64 = AtomicU64::new(0);
/// The oldest wares such a look saw, in seconds of game time.
static PAST_AGE: Cell<f64> = Cell::new(0.0);
/// Such looks at containers whose wares nobody has asked for since the game was loaded.
static PAST_NEVER: AtomicU64 = AtomicU64::new(0);
/// The thread on which X4 works something out for this PC alone (`for_us`); 0: none.
static FOR_US: AtomicU32 = AtomicU32::new(0);
/// That is a try of a condition, for which a station's stock is to be of now (`stock::tried`).
static IS_TRY: AtomicBool = AtomicBool::new(false);
/// Looks for that at something X4 would have brought up to date.
static LOOKS_FOR_US: AtomicU64 = AtomicU64::new(0);
/// Zones made for ships of owned sectors.
static ZONES: AtomicU64 = AtomicU64::new(0);
/// Zones asked for in a sector another PC decides for, which are not made here.
static ZONES_LEFT: AtomicU64 = AtomicU64::new(0);

/// Objects made on every PC that their sector names, and not their zone: the same on every PC.
static NAMED: AtomicU64 = AtomicU64::new(0);

/// X4 delivers an event of `source` (0: the delivery is over); the source before, which the caller puts back.
pub(crate) fn event(source: usize) -> usize {
    spent::event(source);
    by_sector::event(source);
    EVENT_SOURCE.swap(source, Relaxed)
}

/// The object whose event X4 delivers now; 0: none.
pub(super) fn source() -> usize {
    EVENT_SOURCE.load(Relaxed)
}

/// What X4 makes from now on (`on`) has numbers of this PC's own, as in the Move of an owned sector, or no longer.
pub(super) fn carry(on: bool) {
    IN_SECTOR.store(on, Relaxed);
}

/// The records of the sectors' owners are done now, on every PC.
static IN_RECORDS: AtomicBool = AtomicBool::new(false);
/// What was joined then, with a number of this PC's own.
static JOINED: AtomicU64 = AtomicU64::new(0);

/// From now on (`on`) every PC does what the owners told, or no longer.
pub(super) fn records(on: bool) {
    IN_RECORDS.store(on, Relaxed);
}

/// See `IN_RECORDS`. It stands for the whole of it, also while a script hears what a record tells.
pub(super) fn in_records() -> bool {
    IN_RECORDS.load(Relaxed)
}

/// X4 joins two things while it does an owner's record: its number comes from this PC's own list. What a record makes is
/// the same on every PC, but whether X4 joins it to the ship it came from goes by the ship's bay, whose state no turn
/// tells (MEASURED, s70-new, step 1,905, and s70-fight, 1,961: a laser tower set out through a free bay on one PC, waiting
/// for the bay on the other, and two shared numbers more from then on). In the Move of an owned sector, where the one that
/// waited is joined later, it has such a number, too.
pub(crate) fn joins_by_record() -> bool {
    let joins = in_records() && gate::on_frame_thread();
    if joins {
        JOINED.fetch_add(1, Relaxed);
    }
    joins
}

/// Numbers of what is no thing of the world, from this PC's own list (`is_beside_the_world`): of ties, of what waits for an
/// animation, of shapes, of sensors, of what moves something, of the traffic's listeners, of the units that move a part of
/// a thing, and of scripts' groups. Each PC's own.
static BESIDE_THE_WORLD: [AtomicU64; BESIDE_KINDS] = [const { AtomicU64::new(0) }; BESIDE_KINDS];
/// So many kinds.
pub(crate) const BESIDE_KINDS: usize = 8;

/// X4 ties two things together (`kind` 0), something begins to wait for an animation (1), or X4 makes a shape for physics (2)
/// or a sensor (3), what moves something along its way (4), what listens for a zone's mass traffic (5), a unit that moves a
/// part of a thing (6), or a group for a script (7).
/// Whether it does goes by what is laid out here, so with sectors that have an owner none of them has a shared number, on any
/// PC and in any sector. Shapes had their own already on X4's other threads, and here where a sector moved. All of
/// them, not only those in owned sectors: a tie outlives its sector's owner. X4 goes by the order in which they were made, and
/// by no number of theirs (READING). A late joiner looks for a pilot's tie by its number (`connections_warps`): that needs
/// another name before somebody can join a game whose sectors have owners. Of a sensor our order of X4's events goes by the
/// number, behind time and kind (`event_order`), and leaves it out of the sum: those made in one order stand in one order.
pub(crate) fn is_beside_the_world(kind: usize) -> bool {
    let is_own = super::requested();
    BESIDE_THE_WORLD[kind].fetch_add(is_own.into(), Relaxed);
    is_own
}

/// The part of the `PERF_NEWER` row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_ids_ties", BESIDE_THE_WORLD[0].load(Relaxed));
    row.u64("sown_ids_waiters", BESIDE_THE_WORLD[1].load(Relaxed));
    row.u64("sown_ids_shapes", BESIDE_THE_WORLD[2].load(Relaxed));
    row.u64("sown_ids_sensors", BESIDE_THE_WORLD[3].load(Relaxed));
    row.u64("sown_ids_movers", BESIDE_THE_WORLD[4].load(Relaxed));
    row.u64("sown_ids_listeners", BESIDE_THE_WORLD[5].load(Relaxed));
    level::fields(row);
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ids_units", BESIDE_THE_WORLD[6].load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_ids_groups", BESIDE_THE_WORLD[7].load(Relaxed));
}

/// Calls into X4 that only some PCs make in a step (`by_some`), and what was asked for in them and while an owner's state
/// was written: runtime IDs and orders' numbers, both from this PC's own lists then, numbers of the mass traffic, which has
/// no own list, and how often X4's random word had moved and was put back.
static CALLS: AtomicU64 = AtomicU64::new(0);
/// See `CALLS`.
static ASKED: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// What stands before X4 is called where not every PC does it: its random word, and how much was asked for so far.
#[derive(Clone, Copy)]
pub(super) struct Before {
    /// Where the word is, and what stood there.
    word: (Address, u64),
    /// See `asked`.
    asked: [u64; 4],
}

/// What was asked for so far: runtime IDs, orders' numbers, the mass traffic's; and how often a script that every PC runs
/// heard what X4 raised in the step of a record that has own numbers. In `by_some` it hears it on some PCs alone.
fn asked() -> [u64; 4] {
    [IDS.load(Relaxed), numbers::taken(), numbers::of_traffic(), news::shared()]
}

impl Before {
    /// Now. None: this thread has no part of X4's, as in the unit tests.
    pub(super) fn now() -> Option<Self> {
        if cfg!(test) {
            return None;
        }
        let block = tls::x4_block();
        if block.is_null() {
            return None;
        }
        let word = block.offset(thread_state::RNG_STATE);
        Some(Self { word: (word, word.load_plain::<u64>()), asked: asked() })
    }

    /// The random word is as before again.
    pub(super) fn put_back(self) {
        let (word, before) = self.word;
        for (all, (now, before)) in ASKED.iter().zip(asked().into_iter().zip(self.asked)) {
            all.fetch_add(u64::from((now as u32).wrapping_sub(before as u32)), Relaxed);
        }
        ASKED[4].fetch_add(u64::from(word.load_plain::<u64>() != before), Relaxed);
        word.store_plain::<u64>(before);
    }
}

/// Every PC does `run` in this step, but what X4 draws in it hangs on what a script or an order here had come to: the random
/// word is as before afterwards. Its numbers stay everybody's: own ones would give one thing another number on each PC.
pub(super) fn luck_kept<R: Default>(run: impl FnOnce() -> R) -> R {
    let before = Before::now();
    guard::finally(run, || {
        if let Some(before) = before {
            before.put_back();
        }
    })
}

/// Only some PCs do `run` in this step, for it is wanted only where this world is otherwise: what X4 makes in it has numbers
/// of this PC's own, and its random word is as before afterwards. EVERY call into X4 that stands behind a look at this
/// world goes through here or `written`: a shared number taken on one PC alone parts the PCs for good.
pub(super) fn by_some<R: Default>(run: impl FnOnce() -> R) -> R {
    CALLS.fetch_add(1, Relaxed);
    let before = in_sector();
    carry(true);
    luck_kept(|| guard::finally(run, || carry(before)))
}

/// See `written`.
static WRITTEN: AtomicBool = AtomicBool::new(false);
/// What stood before the state was written (`written`).
static BEFORE: Cell<Option<Before>> = Cell::new(None);

/// The owner's state is written into this PC's world from now on (`on`), or no longer. A ship may be put into its dock by it
/// or into another zone, on the PCs that do not own it alone: whoever listens outside heard of it from the owner, when it
/// happened. So X4's random word is as before afterwards.
pub(super) fn written(on: bool) {
    let was = WRITTEN.swap(on, Relaxed);
    if on && !was {
        BEFORE.set(Before::now());
    } else if let Some(before) = BEFORE.get().filter(|_| was && !on) {
        before.put_back();
    }
    carry(on);
}

/// See `written`: no script hears what X4 raises.
pub(super) fn is_written() -> bool {
    WRITTEN.load(Relaxed)
}

/// The sector whose Move runs, by its portable key; 0: none.
static MOVING: AtomicU64 = AtomicU64::new(0);

/// See `MOVING`.
pub(super) fn moving() -> u64 {
    MOVING.load(Relaxed)
}

/// Ships, stations, guns and bullets of an owned sector that moved in the walk (`stays_in_walk`).
static STAYED: AtomicU64 = AtomicU64::new(0);

/// The Move of an owned sector runs on this thread. What it moves is not listed for the helpers (fight_move, fight_guns):
/// behind the walk nothing says any more whose work it is, so an object made there would take its ID from the list all PCs
/// share, on the owner's PC alone. Counted for each that would have been listed. A ship of it on a helper asks here at each of
/// its guns: that is no question for the gate, whose yes would make it wait for its turn, and nothing is written.
pub(crate) fn stays_in_walk() -> bool {
    let stays = stays(moving(), || gate::is_frame_thread() || batch::participating());
    if stays {
        STAYED.fetch_add(1, Relaxed);
    }
    stays
}

/// See `stays_in_walk`; `sector`: the owned one that moves (0: none).
fn stays(sector: u64, on_frame_thread: impl FnOnce() -> bool) -> bool {
    sector != 0 && on_frame_thread()
}

/// Run the Move of the owned sector `key`: X4's shared random word is as before afterwards, on every PC, also when X4 throws
/// (a mark left standing would take every later ID from this PC's own list). Its ships may move on helpers inside it
/// (`fight_move::owned`, X4MP_SECTOR_HELPERS), but not where other PCs fly the same steps: in a sector that flies on every PC,
/// or whose last turns the others make up for (`flies`). There all of them do as X4 does.
pub(crate) fn owned_move(key: u64, run: impl FnOnce()) {
    let block = tls::x4_block();
    let word = block.offset(x4::data::thread_state::RNG_STATE);
    let before = (!block.is_null()).then(|| word.load_plain::<u64>());
    IN_SECTOR.store(true, Relaxed);
    MOVING.store(key, Relaxed);
    clock::count(Part::Moves, || {
        guard::finally(
            || {
                if flies::is_so(key) || flies::closes(key) {
                    owned::left_alone(run);
                } else {
                    owned::sector_move(key, run);
                }
            },
            || {
                IN_SECTOR.store(false, Relaxed);
                MOVING.store(0, Relaxed);
                if let Some(before) = before {
                    word.store_plain::<u64>(before);
                }
            },
        );
    });
}

/// What X4 does now on this thread is an owned sector's work, or the owner's state is written into this PC's world: what
/// it takes from something all PCs share comes from this PC's own part.
pub(super) fn here() -> bool {
    super::requested()
        && gate::on_frame_thread()
        && gate::boot_phase() == 3
        && (IN_SECTOR.load(Relaxed)
            || late::sender().is_some()
            || starts::now()
            || owned(EVENT_SOURCE.load(Relaxed)) && is_x4s()
            || script_owned())
}

/// What X4 makes now has a number of this PC's own (`id_here`, which counts). Not where a script every PC runs hears of
/// something in an owned sector (`hears_of_owned`): that takes shared ones.
pub(super) fn is_own_now() -> bool {
    is_beside() || here()
}

/// How many scripts were open when X4 came to a thing by `of_thing`, and one more; 0: it is at none.
static AT_THING: AtomicUsize = AtomicUsize::new(0);

/// `run` makes what comes of the thing at `object` in a sector with an owner, whatever X4 is at: as if X4 had come there by an
/// event of the thing, so with numbers of this PC's own, also inside a script every PC runs. A script that begins in `run` has
/// its own way. Not every PC does it, so X4's random word is as before afterwards.
pub(super) fn of_thing<R: Default>(object: usize, run: impl FnOnce() -> R) -> R {
    let source = EVENT_SOURCE.swap(object, Relaxed);
    let at = AT_THING.swap(scripts_open() + 1, Relaxed);
    luck_kept(|| {
        guard::finally(run, || {
            EVENT_SOURCE.store(source, Relaxed);
            AT_THING.store(at, Relaxed);
        })
    })
}

/// How many scripts are open. None in the unit tests, which have no X4 to ask.
fn scripts_open() -> usize {
    if cfg!(test) { 0 } else { script_rng::scripts_open() }
}

/// See `AT_THING`.
pub(super) fn at_thing() -> usize {
    AT_THING.load(Relaxed)
}

/// What runs now is X4's work, and no script's.
fn is_x4s() -> bool {
    script_rng::running().is_none() || at_thing() != 0 && no_script_since(at_thing(), scripts_open())
}

/// With `open` scripts open: none has begun since X4 came to the thing (`at`, see `AT_THING`).
pub(super) const fn no_script_since(at: usize, open: usize) -> bool {
    at == open + 1
}

/// X4 starts a script for `object`: None when that is no owned sector's work, else whether it is known as that by what
/// runs now.
pub(super) fn whose_start(object: usize) -> Option<bool> {
    let known = here();
    let is_work =
        known || super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3 && owned(object);
    is_work.then_some(known)
}

/// What `make` makes in the sector at `sector`: on a thread beside the step's, and when that sector has an owner, it has
/// numbers from this PC's own list.
pub(super) fn beside<R: Default>(sector: usize, make: impl FnOnce() -> R) -> R {
    if begins_beside(sector) { guard::finally(make, ends_beside) } else { make() }
}

/// See `beside`; true: `ends_beside` is to follow. One of X4's makers may call the other: what is in it stays in it.
fn begins_beside(sector: usize) -> bool {
    let is_other = super::requested() && gate::boot_phase() == 3 && !gate::on_frame_thread();
    let begins = is_other && !is_beside() && decides(sector_key(sector)) != Decides::Everyone;
    if begins {
        opens_beside();
    }
    begins
}

/// This thread is in `beside`. X4 has one such thread, for regions; a second one waits.
fn opens_beside() {
    let own = os::thread_id();
    while BESIDE.compare_exchange(0, own, Acquire, Relaxed).is_err() {
        thread::yield_processor();
    }
}

/// It is no longer.
fn ends_beside() {
    BESIDE.store(0, Release);
}

/// Zones made for a ship outside X4's pathing pass with numbers of this PC's own (`begins_outside`),
static OUTSIDE: AtomicU64 = AtomicU64::new(0);
/// and how many of them left X4's one waiting place at once.
static OUTSIDE_LEFT: AtomicU64 = AtomicU64::new(0);
/// How many numbers of its own this PC had taken when that began: X4 lets one such request in at a time.
static OUTSIDE_FROM: AtomicU64 = AtomicU64::new(0);

/// X4 may make a zone in the sector at `sector` for a ship that asks outside the pathing pass: one that came through a gate begins
/// its flight anew there, and asks in its own Move. Every PC asks in the same step, but in a sector with an owner each has the zones
/// it was told of, so one may find a zone and another make one: that has numbers from this PC's own list, whatever thread it is.
/// MEASURED (row 405, ten-0571-10-gate-away, 12,678): one shared number on one PC alone, and the game parted. 0: nothing to do;
/// else `ends_outside` is to follow with this.
fn begins_outside(sector: usize) -> i32 {
    if begins_beside(sector) {
        OUTSIDE_FROM.store(BESIDE_IDS.load(Relaxed), Relaxed);
        return 1;
    }
    let is_step = super::requested() && gate::boot_phase() == 3 && gate::on_frame_thread();
    if !is_step || decides(sector_key(sector)) == Decides::Everyone {
        return 0;
    }
    OUTSIDE_FROM.store(IDS.load(Relaxed), Relaxed);
    if here() {
        return 3; // it has such numbers anyway
    }
    super::carry(true);
    2
}

/// See `begins_outside`, which answered `way`.
fn ends_outside(way: i32) {
    let now = match way {
        1 => {
            let now = BESIDE_IDS.load(Relaxed);
            ends_beside();
            now
        }
        2 | 3 => {
            if way == 2 {
                super::carry(false);
            }
            IDS.load(Relaxed)
        }
        _ => return,
    };
    OUTSIDE.fetch_add(u64::from(now != OUTSIDE_FROM.load(Relaxed)), Relaxed);
}

/// The part of the `PERF_SINCE` row. Each PC's own: `sown_zu_made`, zones made for a ship outside the pathing pass in a sector with
/// an owner, with numbers of this PC's own: above 0 on one PC says that `begins_outside` was needed and stands; `sown_zu_left`, how
/// many such requests did not wait in X4's one place.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_zu_made", OUTSIDE.load(Relaxed));
    row.u64("sown_zu_left", OUTSIDE_LEFT.load(Relaxed));
    row.u64("sown_zn_apart", APARTS.load(Relaxed)).u64("sown_zn_spared", SPARED.load(Relaxed));
    row.u64("sown_zn_shared", SHARED.load(Relaxed)).hex64("sown_zn_shared_sum", SHARED_SUM.load(Relaxed));
}

/// Whether this thread is in `beside`.
fn is_beside() -> bool {
    let thread = BESIDE.load(Relaxed);
    thread != 0 && thread == os::thread_id()
}

/// A runtime ID asked for now belongs to an owned sector, or to a zone that has its own from this PC's list.
pub(crate) fn id_here() -> bool {
    if is_beside() {
        BESIDE_IDS.fetch_add(1, Relaxed);
        return true;
    }
    let here = here();
    if here {
        IDS.fetch_add(1, Relaxed);
    } else if hears_of_owned() {
        HEARD_IDS.fetch_add(1, Relaxed);
    }
    let is_own = here || joins_own_zone();
    if !is_own {
        touched::takes_shared();
    }
    is_own
}

/// X4 delivers an event of something in an owned sector to a script every PC runs, which makes something now.
fn hears_of_owned() -> bool {
    super::requested()
        && gate::on_frame_thread()
        && gate::boot_phase() == 3
        && owned(EVENT_SOURCE.load(Relaxed))
        && script_rng::running().is_some()
}

/// In X4's event of a sector about a zone: the zone.
const EVENT_ZONE: usize = 0x18;
/// What a zone took from this PC's own list when it joined its sector, for its first number was from there.
static ZONES_JOINED: AtomicU64 = AtomicU64::new(0); // counts IDs: a zone may take several

/// X4 makes a zone in two halves: the zone, and by an event of its sector (0x784fe0) what joins it to the sector and to the
/// zones around it, one number and two more for each of those. In between the sector may have been handed over, and the
/// second half took shared numbers on the PC that had begun it alone (READING; nobody saw it yet). When it comes is another
/// step on each PC, so that does not decide: the second half takes from the list the first one took from.
fn joins_own_zone() -> bool {
    let is_work = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || late::event() == 0 || sector_of(source()).map(Address::value) != Some(source()) {
        return false;
    }
    let is_zone =
        |&own: &Address| own.read::<usize>() == Some(image::address(zone::global::VTABLE.rva).value());
    let about = Address::new(late::event()).offset(EVENT_ZONE).read::<usize>().map(Address::new);
    let runtime =
        about.filter(is_zone).and_then(|own| own.offset(component::RUNTIME_ID.offset).read::<u64>());
    let joins = runtime.is_some_and(is_own);
    if joins {
        ZONES_JOINED.fetch_add(1, Relaxed);
    }
    joins
}

/// `body` has X4 work out something for this PC alone, wherever the thing is and whatever runs: it moves nothing, for no
/// other PC asks. `is_try`: it is a condition's.
pub(super) fn for_us<R: Default>(is_try: bool, body: impl FnOnce() -> R) -> R {
    let before = (FOR_US.swap(os::thread_id(), Relaxed), IS_TRY.swap(is_try, Relaxed));
    guard::finally(body, || {
        FOR_US.store(before.0, Relaxed);
        IS_TRY.store(before.1, Relaxed);
    })
}

/// X4 is about to bring something at `container` up to date for a look. True: it does not, for the look is for this PC
/// alone (`for_us`).
pub(crate) fn looks_for_us(container: Address) -> bool {
    let thread = FOR_US.load(Relaxed);
    if thread == 0 || thread != os::thread_id() {
        return false;
    }
    LOOKS_FOR_US.fetch_add(1, Relaxed);
    if IS_TRY.load(Relaxed) && stock::is_common(container) {
        stock::tried(container.value(), note_age(container));
    }
    true
}

/// Something looks at `container`, and X4 is about to bring its wares, units or builds up to date for that. True: it does
/// not. An owned sector's work looks, on this PC alone: the look would move what a station makes and offers on this PC
/// only (`stock`). What looks sees what is known since the last time. So it is where this PC does such work after its owner
/// (`missing::holds`).
pub(crate) fn looks_past(container: usize) -> bool {
    if !here() {
        return false;
    }
    if !passes(leave::is_as_is(), trade::muted()) {
        return missing::holds(Address::new(container));
    }
    let there = decides(sector_key(container));
    let past = stock::stays(container, there);
    if past {
        PAST.fetch_add(1, Relaxed);
        let age = note_age(Address::new(container));
        if there == Decides::Here {
            stock::looked(container, age);
        }
    }
    past
}

/// How long ago the wares of `container` were last brought up to date: what the look sees is that old. None: never.
fn note_age(container: Address) -> Option<f64> {
    let last = container.offset(container::LAST_UPDATE_TIME).read::<f64>();
    let now = tls::x4_block().offset(thread_state::GAME_TIME).read::<f64>();
    let Some((last, now)) = last.zip(now).filter(|&(last, _)| last >= 0.0) else {
        PAST_NEVER.fetch_add(1, Relaxed);
        return None;
    };
    if now - last > PAST_AGE.get() {
        PAST_AGE.set(now - last);
    }
    Some(now - last)
}

/// Whether such a look is one PC's alone. What every PC does in the same step (`as_is`) is not. The scripts of a pilot whose
/// ship left an owned sector end on every PC too, but the owner ends them as its own work: where the others do it
/// (`muted`), it is no common work either.
pub(super) fn passes(as_is: bool, muted: bool) -> bool {
    muted || !as_is
}

/// The Move of an owned sector runs, or a script of one of its ships or stations.
pub(super) fn works() -> bool {
    MOVING.load(Relaxed) != 0 || script_owned()
}

/// What runs now runs on one PC alone, or on each for itself: an owned sector's work that not every PC does as it is.
/// Not known here: the cues of a player's own course, which run on that player's PC alone, with owners or without.
pub(crate) fn is_ones_own() -> bool {
    works() || here() && !leave::is_everybodys()
}

/// What runs is an owned sector's work, but no script: whether it is this PC's, which tells what every PC is to do. None: it
/// is not, every PC does the same now, or the owner's state is written into this PC's world.
pub(super) fn alone() -> Option<bool> {
    if !here() || leave::is_as_is() || stock::renews() {
        return None;
    }
    let source = source();
    let sector = if owned(source) { Some(sector_key(source)) } else { late::sender() };
    sector.map(|key| decides(key) == Decides::Here).or_else(|| (MOVING.load(Relaxed) != 0).then_some(true))
}

/// Whose zone a ship in `sector` asks for: every PC's, this PC's alone, or another's.
fn zone_of(sector: usize) -> Decides {
    let key = sector_key(sector);
    let whose = decides(key);
    if whose != Decides::Everyone && !flies::may_make_zones(key) {
        return Decides::Elsewhere;
    }
    if whose == Decides::Elsewhere {
        ZONES_LEFT.fetch_add(1, Relaxed);
    }
    whose
}

/// X4 makes a zone for a ship of an owned sector now (`on`), or no longer: its numbers are this PC's own.
fn makes_zone(on: bool) {
    super::carry(on);
    if on {
        ZONES.fetch_add(1, Relaxed);
    }
}

/// X4's thread for regions has made the zone with the runtime ID `zone` in the sector with the runtime ID `sector`: it gets no
/// name. One every PC has made joins a sector with an owner in another step on each PC, and two steps would be two names.
/// One that only this PC has (`beside`) needs a name while this PC is the owner: by it the others are told of the zone, and
/// of what flies into it. Behind a hand-over it gets none, for no other PC would give it one.
fn has_no_name(sector: u64, zone: u64) -> bool {
    let lies = decides(world_identity::saved_key(sector));
    let has_none = gets_no_name(lies, is_own(zone), leave::key_of(zone).is_some());
    if lies == Decides::Here && !has_none {
        zones::rocks(zone);
    }
    if has_none {
        whereto::is_left_unnamed(zone);
    }
    has_none
}

/// See `has_no_name`: who `lies` decides for, whether only this PC has the zone (`is_alone`), and whether it `has` a name.
const fn gets_no_name(lies: Decides, is_alone: bool, has: bool) -> bool {
    match lies {
        Decides::Here => !is_alone || has,
        Decides::Everyone => is_alone,
        Decides::Elsewhere => true,
    }
}

/// What C asks (determinism/navigation/tempzone_order/c_kept_slot.h, c_kept_record.h).
mod to_c {
    use super::Decides;

    x4::c_api_function! { [] x4sown zone_whose(sector: usize) -> i32 = match super::zone_of(sector) {
        Decides::Everyone => 0,
        Decides::Here => 1,
        Decides::Elsewhere => 2,
    } }
    x4::c_api_function! { [] x4sown zone_making(on: i32) = super::makes_zone(on != 0) }
    x4::c_api_function! { [] x4sown zone_beside(sector: usize) -> i32 = i32::from(super::begins_beside(sector)) }
    x4::c_api_function! { [] x4sown zone_beside_ends() = super::ends_beside() }
    x4::c_api_function! { [] x4sown zone_outside(sector: usize) -> i32 = super::begins_outside(sector) }
    x4::c_api_function! { [] x4sown zone_outside_ends(way: i32) = super::ends_outside(way) }
    x4::c_api_function! { [] x4sown zone_outside_left() = {
        super::OUTSIDE_LEFT.fetch_add(1, super::Relaxed);
    } }
    // Where the zone lies, for the radar's order (`zone_place`); 0: sectors have no owners.
    x4::c_api_function! { [] x4sown zone_place(runtime: u64) -> u64 =
    crate::perf::sector_owner::zone_place(runtime).unwrap_or(0) }
    x4::c_api_function! { [] x4sown zone_unnamed(sector: u64, zone: u64) -> i32 =
    i32::from(super::has_no_name(sector, zone)) }
    // The session stops (core/gate/finish.h).
    x4::c_api_function! { [] x4sown world_ends() = crate::perf::sector_owner::world_ends() }
    // The same stop, its last call.
    x4::c_api_function! { [] x4sown behind_the_end() = crate::perf::sector_owner::stopped::behind_the_end() }
}

/// The Move of an owned sector runs, or the owner's state is written into this PC's world.
pub(super) fn in_sector() -> bool {
    IN_SECTOR.load(Relaxed)
}

/// The save's key of the sector the source of the event X4 delivers now lies in; 0: none.
pub(super) fn source_sector() -> u64 {
    sector_key(EVENT_SOURCE.load(Relaxed))
}

/// The running script, or one that called it, belongs to an object in an owned sector.
fn script_owned() -> bool {
    script_rng::open_ai_contexts().take(SCOPES).any(|context| {
        Address::new(context).offset(ai_script_context::ENTITY).read::<usize>().is_some_and(owned)
    })
}

/// The save's key of the sector the ship or station of the script `context` lies in; 0: none.
pub(super) fn context_sector(context: usize) -> u64 {
    Address::new(context).offset(ai_script_context::ENTITY).read::<usize>().map_or(0, sector_key)
}

/// The ship or station of the script `context` has a runtime ID of this PC's own: no other PC makes it in that step. It says so also
/// as long as the thing lies in no sector yet.
pub(super) fn context_is_own(context: usize) -> bool {
    let thing = Address::new(context).offset(ai_script_context::ENTITY).read::<usize>();
    let runtime = thing.and_then(|own| Address::new(own).offset(component::RUNTIME_ID.offset).read::<u64>());
    runtime.is_some_and(is_own)
}

/// The object whose script runs now, or called the one that runs, when this PC decides for the sector it is in.
pub(super) fn own_script() -> Option<usize> {
    script_of(Decides::Here)
}

/// A script runs now, or called the one that runs, whose sector another PC decides for.
pub(super) fn is_still_script() -> bool {
    script_of(Decides::Elsewhere).is_some()
}

/// See `own_script`, for a sector that `who` decides for.
fn script_of(who: Decides) -> Option<usize> {
    if !gate::on_frame_thread() {
        return None;
    }
    script_rng::open_ai_contexts()
        .take(SCOPES)
        .filter_map(|context| Address::new(context).offset(ai_script_context::ENTITY).read::<usize>())
        .find(|&entity| decides(sector_key(entity)) == who)
}

/// The Move of an owned sector runs, and no event is delivered in it.
pub(super) fn in_move() -> bool {
    in_sector() && gate::on_frame_thread() && EVENT_SOURCE.load(Relaxed) == 0
}

/// Who says that an order of the ship at `ship` is over. X4 takes an order that is done away when no script and no Move runs
/// any more, so only the ship's sector tells whose it was.
pub(super) fn whose_order(ship: Address) -> Decides {
    let is_work = super::requested() && gate::active() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if is_work && !leave::is_as_is() { decides(sector_key(ship.value())) } else { Decides::Everyone }
}

/// The object at `object` lies in a sector that has an owner in the step running now.
pub(super) fn owned(object: usize) -> bool {
    owner_now(sector_key(object)) != 0
}

/// The save's key of the sector the object at `object` lies in; 0: none, as for the few sectors X4 makes at every load,
/// which can have no owner. The table of the created keys is not asked: the caller may hold its lock
/// (determinism/creation/world_created, its rows).
pub(crate) fn sector_key(object: usize) -> u64 {
    let by_parts = || {
        let runtime = up(object).and_then(|own| own.offset(component::RUNTIME_ID.offset).read::<u64>());
        runtime.unwrap_or(0)
    };
    match less::answer(less::Part::Climb, || climb(object).map_or(0, |(_, runtime)| runtime), by_parts) {
        0 => 0,
        runtime => world_identity::saved_key(runtime),
    }
}

/// The key by which every PC knows the sector the object at `object` lies in: the save's, or that of one X4 made as it loaded a save
/// without it, which the plan does not have (`near`). 0: it lies in none, as on a super highway.
pub(super) fn any_sector_key(object: usize) -> u64 {
    let made = || {
        let runtime = sector_of(object)?.offset(component::RUNTIME_ID.offset).read::<u64>()?;
        leave::key_by_all(runtime)
    };
    Some(sector_key(object)).filter(|&key| key != 0).or_else(made).unwrap_or(0)
}

/// The sector the object at `object` lies in.
pub(super) fn sector_of(object: usize) -> Option<Address> {
    less::answer(less::Part::Climb, || climb(object).map(|(own, _)| own), || up(object))
}

/// Of an object in the universe's tree: X4's functions, its runtime ID and, last, its parent.
const HEAD: usize = component::PARENT.offset / 8 + 1;
/// Where X4's functions of a sector are; 0: not asked yet, or not there.
static SECTORS: AtomicUsize = AtomicUsize::new(0);

/// See `sector_of`, with its runtime ID: each object on the way is read once.
fn climb(object: usize) -> Option<(Address, u64)> {
    let mut sectors = SECTORS.load(Relaxed);
    if sectors == 0 {
        if object == 0 || !image::mapped(sector::global::VTABLE.rva) {
            return None;
        }
        sectors = image::address(sector::global::VTABLE.rva).value();
        SECTORS.store(sectors, Relaxed);
    }
    climb_to(object, sectors, |at| at.read())
}

/// The way up from `object` to the first with the functions `sectors`, and its runtime ID; `read` reads an object.
fn climb_to(
    object: usize,
    sectors: usize,
    read: impl Fn(Address) -> Option<[usize; HEAD]>,
) -> Option<(Address, u64)> {
    let mut at = Address::new(object);
    for _ in 0..PARENTS {
        if at.is_null() {
            return None;
        }
        let head = read(at)?;
        if head[0] == sectors {
            return Some((at, head[component::RUNTIME_ID.offset / 8] as u64));
        }
        at = Address::new(head[HEAD - 1]);
    }
    None
}

/// See `sector_of`: word by word.
fn up(object: usize) -> Option<Address> {
    if object == 0 || !image::mapped(sector::global::VTABLE.rva) {
        return None;
    }
    let sector = image::address(sector::global::VTABLE.rva).value();
    let mut at = Address::new(object);
    for _ in 0..PARENTS {
        if at.is_null() {
            return None;
        }
        if at.read::<usize>() == Some(sector) {
            return Some(at);
        }
        at = Address::new(at.offset(component::PARENT.offset).read::<usize>().unwrap_or(0));
    }
    None
}

/// Whether the object at `object` lies in its sector with nothing but a zone between.
pub(super) fn is_loose(object: usize) -> bool {
    let up = |own: usize| Address::new(own).offset(component::PARENT.offset).read::<usize>();
    let zone = up(object).filter(|&zone| zone != 0);
    zone.is_some_and(|zone| {
        up(zone).is_some_and(|sector| sector_of(zone).map(Address::value) == Some(sector))
    })
}

/// Whether the sector, and not the zone, names what X4 has just made: every PC has made it (`is_own`: this PC alone), it lies
/// in the sector with nothing but a zone between (`is_loose`), and the sector has an `owner` (0: none).
pub(super) const fn is_named_by_sector(owner: u32, is_own: bool, is_loose: bool) -> bool {
    owner != 0 && !is_own && is_loose
}

/// The key of the sector that names the object at `object`, which X4 made in this step with the runtime ID `runtime`, in the
/// place of the zone it lies in. None: its zone names it.
///
/// X4 makes some things on every PC in the same step also where a sector has an owner: the crates of a ship that is
/// destroyed or throws out its wares, the ships of its jobs. It makes them where the ship or the job is, and in a sector
/// that stands still that is another zone than at its owner (`ZONES_LEFT`). A created object has its name from its parent,
/// so the same crate had two names. MEASURED in m68q-host (0468): 3 crates of step 1,129, 11 things of step 1,555 and
/// three more, one PC missing by the owner's names what it had itself by others, turn after turn: nothing the owner told
/// of them was taken in, and they went into the hand-over so.
/// What this PC alone makes there keeps its zone's name, and so takes none of the sector's numbers in a row.
pub(crate) fn named_by(object: usize, runtime: u64) -> Option<u64> {
    if !super::requested() {
        return None;
    }
    let sector = sector_of(object)?;
    let key = sector_key(sector.value());
    is_named_by_sector(owner_now(key), is_own(runtime), is_loose(object)).then(|| {
        NAMED.fetch_add(1, Relaxed);
        key
    })
}

/// Things of this PC's own without a named place (`named_apart`),
static APARTS: AtomicU64 = AtomicU64::new(0);
/// and things every PC made that would have had another number behind one of them (`spares`).
static SPARED: AtomicU64 = AtomicU64::new(0);
/// Things every PC made that got a name (`has_name`),
static SHARED: AtomicU64 = AtomicU64::new(0);
/// and a sum of these names, in no order.
static SHARED_SUM: AtomicU64 = AtomicU64::new(0);
/// In the place of a parent's ID: what this PC alone made there. Below it the sector's key.
const APART: u64 = 1 << 56;
/// Mixed into `SHARED_SUM`.
const NAMES: u64 = 0x5834_4e41_4d45_5331;

/// See `named_apart`: no other parent has such an ID, for none was made in this step's ways or stands in a save.
const fn apart(sector: u64) -> u64 {
    APART | sector & (APART - 1)
}

/// What stands for the parent of the object at `object`, runtime ID `runtime`, whose place has no name. None: every PC made it.
///
/// THINGS OF ONE KIND WITHOUT A NAMED PLACE STOOD IN ONE ROW, WHOEVER MADE THEM. A thing has its name from the step, its parent,
/// its kind and its number among those. Where nobody can name the parent, a zone X4 made beside the step, that was the same for
/// all sectors. MEASURED (row 415, loop401-0583-green, three logs): in 9,992 player 2's PC made two small ships of one kind, its
/// own in a sector it owns and everybody's. Its own came first and took the name everybody's ship had on the other PCs. When it
/// ended (10,065) all three PCs ended a ship of that name, two of them the wrong one (that the word of it did so is INFERENCE),
/// X4 made another for that one's picture, and the PCs parted. In three of the five such steps of that game the names were
/// swapped so. Now this PC's own have rows of their own, one for each sector.
///
/// `sown_zn_apart`: such things, each PC's own number. `sown_zn_spared`, each PC's own, too: above 0 says that this was needed,
/// for there one of its own came before one of everybody's. `sown_zn_shared`, `_sum`: the names of all that every PC made, the
/// same on every PC, or two things have one name from that step on.
/// Not covered: two PCs that each make one of the same kind alone in the same step with no sector above it.
pub(crate) fn named_apart(object: usize, runtime: u64) -> Option<u64> {
    if !super::requested() || !is_own(runtime) {
        return None;
    }
    APARTS.fetch_add(1, Relaxed);
    Some(apart(sector_of(object).map_or(0, |sector| sector_key(sector.value()))))
}

/// See `SPARED`.
pub(crate) fn spares() {
    SPARED.fetch_add(1, Relaxed);
}

/// What has the runtime ID `runtime` got the name `name` in this step.
pub(crate) fn has_name(runtime: u64, name: u64) {
    if super::requested() && !is_own(runtime) {
        SHARED.fetch_add(1, Relaxed);
        SHARED_SUM.fetch_add(lockstep::seed(NAMES, runtime, name, 0, 0, 0), Relaxed);
    }
}

/// Another session begins.
pub(super) fn forget() {
    [&APARTS, &SPARED, &SHARED, &SHARED_SUM].into_iter().for_each(|counter| counter.store(0, Relaxed));
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_lk_for_us", LOOKS_FOR_US.load(Relaxed));
    row.u64("sown_ids_beside", BESIDE_IDS.load(Relaxed));
    row.u64("sown_ids_heard", HEARD_IDS.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ids", IDS.load(Relaxed));
    row.u64("sown_ids_joined", JOINED.load(Relaxed));
    row.u64("sown_ids_zones", ZONES_JOINED.load(Relaxed));
    row.u64("sown_ids_stayed", STAYED.load(Relaxed));
    row.u64("sown_zn_named", NAMED.load(Relaxed));
    row.u64("sown_lk_past", PAST.load(Relaxed));
    // Seconds with one decimal, out of whole numbers: C writes the others, and a unit test has no C.
    let tenths = x4::float::to_u64_c(PAST_AGE.get() * 10.0);
    row.key("sown_lk_age_max").append_u64(tenths / 10).append_text(".").append_u64(tenths % 10);
    row.u64("sown_lk_never", PAST_NEVER.load(Relaxed));
    row.u64("sown_zn_made", ZONES.load(Relaxed));
    row.u64("sown_zn_left", ZONES_LEFT.load(Relaxed));
}

/// The part of the `PERF_LAST` row.
pub(super) fn last_fields(row: &mut Row<'_>) {
    row.u64("sown_oc_calls", CALLS.load(Relaxed));
    let names = ["sown_oc_ids", "sown_oc_orders", "sown_oc_traffic", "sown_oc_heard", "sown_oc_luck"];
    names.into_iter().zip(&ASKED).for_each(|(name, value)| {
        row.u64(name, value.load(Relaxed));
    });
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    /// What stands for a place without a name is no ID of X4's, of a save's or of ours, and each sector has its own.
    #[test]
    fn a_place_without_a_name_is_told_by_its_sector() {
        assert_ne!(apart(0), 0);
        assert_ne!(apart(0), 1);
        assert_ne!(apart(0x375), apart(0xb62));
        assert_ne!(apart(0x375), 0x375);
        assert_eq!(apart(u64::MAX) >> 57, 0, "it is no created ID");
    }

    /// The way up ends at the first sector, at none, at what cannot be read, and in a ring; no object is read twice.
    #[test]
    fn the_way_up_reads_each_once() {
        const SECTOR: usize = 0x5ec;
        let reads = core::cell::Cell::new(0);
        let to = |object: usize, parents: &[usize], sector: usize| {
            reads.set(0);
            climb_to(object, SECTOR, |at| {
                reads.set(reads.get() + 1);
                let mut head = [0; HEAD];
                head[0] = if at.value() == sector { SECTOR } else { 7 };
                head[component::RUNTIME_ID.offset / 8] = at.value() + 0x100;
                head[HEAD - 1] = *parents.get(at.value() - 1)?;
                Some(head)
            })
        };
        assert_eq!(to(1, &[2, 3, 4, 0], 3), Some((Address::new(3), 0x103)));
        assert_eq!(reads.get(), 3);
        assert_eq!(to(3, &[2, 3, 4, 0], 3), Some((Address::new(3), 0x103)));
        assert_eq!((to(1, &[2, 3, 0], 9), reads.get()), (None, 3));
        assert_eq!((to(1, &[2, 9], 9), reads.get()), (None, 3));
        assert_eq!((to(1, &[2, 1], 9), reads.get()), (None, PARENTS));
        assert_eq!((to(0, &[], 9), reads.get()), (None, 0));
    }

    /// What a thread beside the step's makes in an owned sector is known by the thread, only while it makes it.
    #[test]
    fn numbers_beside_the_step_are_the_makers() {
        assert!(!is_beside());
        opens_beside();
        assert!(is_beside() && id_here());
        beside(0, || assert!(is_beside(), "one maker calls the other"));
        assert!(is_beside());
        std::thread::scope(|scope| {
            assert!(!scope.spawn(is_beside).join().unwrap_or(true));
        });
        ends_beside();
        assert!(!is_beside());
    }

    /// A rock field's zone has a name only where all PCs give it one in the same step, or its owner alone made it and tells it.
    #[test]
    fn a_zone_beside_the_step_is_named_by_its_owner() {
        let of = |lies, is_alone, has| !gets_no_name(lies, is_alone, has);
        assert_eq!(
            [(false, false), (true, false), (true, true)].map(|(a, h)| of(Decides::Here, a, h)),
            [false, true, false]
        );
        assert!(of(Decides::Everyone, false, false) && !of(Decides::Everyone, true, false));
        assert!(!of(Decides::Elsewhere, true, false) && !of(Decides::Elsewhere, false, false));
    }

    /// A ship of an owned sector is kept off the helpers; without sharing nobody asks which thread it is.
    #[test]
    fn an_owned_sectors_ships_stay_in_the_walk() {
        assert!(stays(7, || true));
        assert!(!stays(7, || false));
        assert!(!stays(0, || unreachable!()));
        assert!(!stays_in_walk());
        assert_eq!(STAYED.load(Relaxed), 0);
    }
}
