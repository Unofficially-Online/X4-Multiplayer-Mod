//! WHAT A TUG HAS ON ITS ROPE IN A SECTOR WITH AN OWNER IS SEEN WHERE IT WAS TOLD, like a ship (`told`).
//! A pilot's script puts a wreck on its tug's rope, at the sector's owner alone, and from then on the wreck goes there where the
//! tug goes, from zone to zone and through the sector's highways. The others hear of a rope only when the sector is handed over or the
//! tug crosses a border (own_snap/tows_of.h), and scripts of every PC saw a wreck as each PC had it, but for one of a ship that
//! was told while it lived.
//! MEASURED (row 564, fightin2-0595wt2-rope, both logs): the wreck 7753f lay in sector 367, PC 2's, since the start. In 6,274 the
//! tug 702cf took it in tow there, on PC 2 alone, and had it on a highway in 7,329. Another tug's pilot, 171c74, in a sector every PC
//! works out, was sent for the same wreck. In 7,343 his script asked for its zone and got another one on each PC; on PC 1 it went on
//! in 7,358, on PC 2 it waited, and from 7,444 the tug 171c6f flew otherwise. The worlds parted in 7,467.
//! THE CURE. Each of the owner's turns tells of a load on a rope what it tells of a ship: what it hangs on, where, how fast. It is told
//! on every PC in the same step, too, when its sector gets an owner, for then the world is the same, and when its tug brings it into
//! such a sector: where the tug is told to be then. The first turn behind the rope's end says so, and everybody sees the wreck as it
//! is again, for from there it drifts by a formula all PCs have.
//! BETWEEN THE ROPE'S BEGINNING AND THE NEXT TURN (up to half a minute) nobody else knows of it, and the owner's scripts of every
//! PC see the thing as the others have it: where its old mover would have it by now. X4 puts that away when the rope begins, so it
//! is written down before (`begins`, from flight/rope_state). For the others it is a thing of which nothing was told, so X4 answers
//! them from the thing itself: here it does the same from a stand-in, and nothing is counted of such a look.
//! AND A WAY TO A WRECK goes to a place every PC works out (`goals`), whether something was told of the wreck or not: X4 works the way
//! out from the thing itself, and no stand-in goes there.
//! The same on every PC: `sown_oi_told`, how often a load was told, and `sown_oi_sum`, of which, when and where. Each PC's own:
//! `sown_oi_waits`, ropes nothing was told of when they began, `sown_oi_seen`, looks at their loads until a turn told them, and
//! `sown_oi_still`, loads whose mover is none of the two that drift, so they stand where they were. Must stay 0: `sown_oi_lost`, ropes that
//! began on another thread or for which there was no room. `X4MP_ROPE_TOLD=0`: all as before, the same on every PC, for a counter-proof.
//! Not covered: a load a turn said was free while a player's own tug took it in tow in the steps until that turn was done, which
//! the other PCs see on the rope until the next one; a way to a cube of scrap while it waits for its turn; and a ship that flies after the wreck
//! itself while that is on a highway (`chased` is for ships).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, linear_deceleration_controller, linear_velocity_controller, positional};
use x4::{Address, Cell, Row, gate, image, lockstep, net, registry};

use super::events::count;
use super::told::{self, Flight};
use super::{Decides, decides, leave, local, pilot, tows};

/// The switch.
const SWITCH: &CStr = c"X4MP_ROPE_TOLD";
/// Loads at one time, at most.
const LOADS: usize = 256;
/// The words of a mover that drifts, to the last one X4's answers take.
const WORDS: usize = 22;
/// The movers whose answers take nothing but these and the time: at one speed, and slower and slower.
const DRIFTS: [u32; 2] =
    [linear_velocity_controller::global::VTABLE.rva, linear_deceleration_controller::global::VTABLE.rva];
/// `component::CREATION_MODE` of a wreck.
const WRECK: u32 = 1;

/// A mover as X4 had it, where X4 reads it with its aligned loads.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
pub(super) struct Mover(pub(super) [usize; WORDS]);

/// What a thing was like when it was taken in tow.
#[derive(Clone, Copy)]
pub(super) struct Load {
    /// Its runtime ID,
    pub(super) runtime: u64,
    /// the key of its sector,
    pub(super) sector: u64,
    /// how it lay,
    pub(super) flight: Flight,
    /// what moved it; None: it stood, or stands for us.
    pub(super) mover: Option<Mover>,
}

/// Loads, in no order.
pub(super) struct Loads<const N: usize> {
    /// Those in use first.
    all: [Cell<Option<Load>>; N],
    /// How many.
    used: AtomicUsize,
}

impl<const N: usize> Loads<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new(None) }; N], used: AtomicUsize::new(0) }
    }

    /// Those in use.
    fn used(&self) -> &[Cell<Option<Load>>] {
        &self.all[..self.used.load(Relaxed).min(N)]
    }

    /// That of the thing `runtime`.
    pub(super) fn of(&self, runtime: u64) -> Option<Load> {
        self.used().iter().filter_map(Cell::get).find(|own| own.runtime == runtime)
    }

    /// `load` is the one of its thing from now on. False: there is no room.
    pub(super) fn add(&self, load: Load) -> bool {
        self.stay(|own| own.runtime != load.runtime);
        let at = self.used.load(Relaxed);
        let Some(place) = self.all.get(at) else { return false };
        place.set(Some(load));
        self.used.store(at + 1, Relaxed);
        true
    }

    /// Only those `stays` says yes to are left.
    pub(super) fn stay(&self, stays: impl Fn(&Load) -> bool) {
        let mut kept = 0;
        for at in 0..self.used().len() {
            let own = self.all[at].get();
            if own.as_ref().is_some_and(&stays) {
                self.all[kept].set(own);
                kept += 1;
            }
        }
        self.used.store(kept, Relaxed);
    }
}

/// Those this PC alone has on a rope, of which nothing was told, as the others have them still: a second rope before the next
/// turn changes nothing for them.
static WAITING: Loads<LOADS> = Loads::new();
/// Each as it was when its last rope began, until a turn tells of it.
static LATEST: Loads<LOADS> = Loads::new();
/// The switch says so.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// Something was told that is neither a ship nor the wreck of one: a cube of scrap.
static OTHERS: AtomicBool = AtomicBool::new(false);
/// See the head: `sown_oi_told`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_oi_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_oi_waits`,
static WAITS: AtomicU64 = AtomicU64::new(0);
/// `sown_oi_seen`,
static SEEN: AtomicU64 = AtomicU64::new(0);
/// `sown_oi_still`
static STILL: AtomicU64 = AtomicU64::new(0);
/// and `sown_oi_lost`.
static LOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&WAITING, &LATEST].into_iter().for_each(|all| all.stay(|_| false));
    OTHERS.store(false, Relaxed);
    [&TOLD, &SUM, &WAITS, &SEEN, &STILL, &LOST].into_iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// The thing at `own`, which is no ship, hangs on a tug's rope, and loads are told.
pub(super) fn is_load(own: Address) -> bool {
    IS_ON.load(Relaxed) && tows::is_on_a_rope(own)
}

/// Something else than what is left of a ship may have been told, too.
pub(super) fn has_others() -> bool {
    OTHERS.load(Relaxed)
}

/// X4 gives the live `thing` another mover now, for a rope begins or ends (flight/rope_state); it still has the old one.
pub(crate) fn begins(thing: Address) {
    if !super::requested() || !IS_ON.load(Relaxed) || !told::is_on() {
        return;
    }
    if !gate::on_frame_thread() {
        return count(&LOST);
    }
    let sector = local::sector_key(thing.value());
    if decides(sector) == Decides::Everyone || tows::is_on_a_rope(thing) || pilot::is_ship(thing) {
        return;
    }
    let runtime = told::runtime_of(thing);
    let Some(flight) = told::flight_of(thing).filter(|_| leave::key_told(runtime).is_some()) else {
        return; // it is in no space, or nobody else has it
    };
    let mover = mover_of(thing);
    if mover.is_none() && flight.speed != [0.0; 8] {
        count(&STILL);
    }
    let load = Load { runtime, sector, flight, mover };
    if !LATEST.add(load) {
        count(&LOST);
    }
    wait(thing, load);
}

/// The thing at `thing` lies for this PC's scripts of every PC as `load` says, when nothing is told of it and it does not wait already.
fn wait(thing: Address, load: Load) {
    if !told::waits(load.runtime, load.sector, load.flight) {
        return;
    }
    notes(thing);
    count(&WAITS);
    if !WAITING.add(load) {
        count(&LOST);
    }
}

/// The thing at `thing` is told: when it is no wreck, `told` has to look at more than wrecks.
fn notes(thing: Address) {
    if thing.offset(component::CREATION_MODE).load_plain::<u32>() != WRECK {
        OTHERS.store(true, Relaxed);
    }
}

/// What moves the live `thing`, when it drifts.
fn mover_of(thing: Address) -> Option<Mover> {
    let mover = thing.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    let words = mover.read::<[usize; WORDS]>().filter(|_| !mover.is_null())?;
    DRIFTS.iter().any(|&own| image::address(own).value() == words[0]).then_some(Mover(words))
}

/// How the thing `runtime` lies for the scripts of every PC while this one alone has it on a rope: where it would be without.
/// None: nothing is otherwise here.
pub(super) fn without_rope(runtime: u64) -> Option<Flight> {
    let own = WAITING.of(runtime)?;
    count(&SEEN);
    let now =
        |mover: &Mover| told::moved_by(core::ptr::from_ref(mover).expose_provenance(), own.flight.parent);
    Some(own.mover.as_ref().map_or(own.flight, now))
}

/// This PC alone has the thing `runtime` on a rope so far.
pub(super) fn is_waiting(runtime: u64) -> bool {
    WAITING.of(runtime).is_some()
}

/// The object at `object`, or when this PC alone has it on a rope so far a stand-in that hangs where the others have it.
pub(super) fn as_others(object: usize) -> usize {
    if WAITING.used().is_empty() || object == 0 {
        return object;
    }
    let own = Address::new(object);
    let load = WAITING.of(told::runtime_of(own));
    let hung = load.and_then(|load| registry::find(load.flight.parent)).map(Address::of);
    hung.map_or(object, |hung| told::hang(own, hung))
}

/// The live `thing` is the wreck of a ship, and loads are told: the way to it is for every PC to work out.
pub(super) fn is_wreck(thing: Address) -> bool {
    IS_ON.load(Relaxed) && !pilot::is_ship(thing) && pilot::is_or_was_ship(thing)
}

/// Every PC in the same step: the load at `thing` is told; `mark` is a number made of it and of how it flies.
pub(super) fn is_told(thing: Address, mark: u64) {
    goes(told::runtime_of(thing));
    notes(thing);
    count(&TOLD);
    SUM.fetch_add(lockstep::mix(mark ^ gate::tick()), Relaxed);
}

/// The thing `runtime` is seen otherwise from now on than the list has it.
pub(super) fn goes(runtime: u64) {
    [&WAITING, &LATEST].into_iter().for_each(|all| all.stay(|own| own.runtime != runtime));
}

/// Every PC in the same step: a turn says that the thing at `thing` in the sector `sector` is seen as it is from now on. Its owner can have
/// taken it in tow since that turn was read.
pub(super) fn is_free(thing: Address, sector: u64) {
    let runtime = told::runtime_of(thing);
    let since = LATEST.of(runtime).filter(|own| own.sector == sector);
    goes(runtime);
    if let Some(own) = since.filter(|_| decides(sector) == Decides::Here && tows::is_on_a_rope(thing)) {
        _ = LATEST.add(own); // it had its room
        wait(thing, own);
    }
}

/// Nothing is told of the sector `sector` any longer, or all of it begins anew.
pub(super) fn ends(sector: u64) {
    [&WAITING, &LATEST].into_iter().for_each(|all| all.stay(|own| own.sector != sector));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_oi_told", TOLD.load(Relaxed)).hex64("sown_oi_sum", SUM.load(Relaxed));
    row.u64("sown_oi_waits", WAITS.load(Relaxed)).u64("sown_oi_seen", SEEN.load(Relaxed));
    row.u64("sown_oi_still", STILL.load(Relaxed)).u64("sown_oi_lost", LOST.load(Relaxed));
}
