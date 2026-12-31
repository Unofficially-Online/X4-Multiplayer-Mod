//! A module of a station that a fight breaks stops: one that makes wares, one that melts scrap, and the slots of one that
//! builds. X4 stops it right where a shot takes the hull below its line, and lets it go on where somebody mends it
//! (READING: the two functions of the kind's table that a change of the hull calls). In a sector one PC works out for all
//! that is the owner's PC alone. The others get the hull as a number with its next turn, and nothing stops there: the station
//! went on making wares on one PC and not on the other, and did so when the sector was everybody's again, for no turn and no
//! hand-over says since when a module stands still. (READING. No game of ours had broken a module when this was written: in
//! near16-long and near17-long all that was told of modules were shares from 0.95 to 1, MEASURED.)
//!
//! So in a sector with an owner a change of the hull stops nothing and lets nothing go on (`on_change`), on no PC. The
//! owner's next record says which modules are broken, with the share they work with (`worn`), and in its step every PC stops
//! them or lets them go on, at the same time of the game. Who asks X4 in between whether such a module is whole hears what was
//! told (`on_whole`): whatever goes over a station's working modules, for its wares, its offers, what it is to have and what
//! it lacks; when its next build is due; a module that is finished; and a player or a script that lets one go on. When the
//! sector is everybody's again the hull is the same on every PC, and what it says holds from that step on (`settle`).
//! What a player sees of it, the smoke and the lights of a module that breaks, X4 does at once, as ever.
//! A module that makes wares and that a player or a script has stopped does not go on when it is mended, as in X4.
//!
//! `sown_id_broke`, `sown_id_whole`, `sown_id_stopped`, `sown_id_goes_on`, `sown_id_settled` and `sown_id_sum` are the same
//! on every PC, the first above 0 says that this stands. `sown_id_left` is each PC's own: what X4 would have stopped or let
//! go on at once.
//! Not covered: the other PCs see no smoke at a module that broke elsewhere; satellites, whose radar X4 switches off with it
//! (`radars` has what a sector's radars see).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate};

use super::built::{self, WHOLE, WholeFn};
use super::events::count;
use super::wanted::x4s;
use super::{Decides, decides, local, worn};

/// X4 stops a module, or a slot of one that builds, or lets it go on: the module or slot, the time of the game. One that
/// melts scrap asks for no time.
pub(super) type ChangeFn = extern "C" fn(Address, f64);

/// A module that makes wares: X4 stops it, and lets it go on.
pub(super) const MAKES: [u32; 2] = [0x76_4d30, 0x76_5020];
/// The same of one that melts scrap,
pub(super) const MELTS: [u32; 2] = [0x57_bb50, 0x57_bc10];
/// and of a slot of one that builds.
pub(super) const BUILDS: [u32; 2] = [0x38_d5e0, 0x38_d970];

/// X4's "it does not stand still".
const NONE: f64 = -0.9999;
/// A module that makes wares: since when it stands still,
const MAKER_SINCE: usize = 0x398;
/// and that a player or a script has stopped it, when its hull does not let it go on.
const MAKER_WAITS: usize = 0x3f4;
/// A module that melts scrap: it stands still.
const MELTER_STILL: usize = 0x3b8;
/// A slot: since when it stands still,
const SLOT_SINCE: usize = 0x260;
/// and that something else than its module holds it up.
const SLOT_WAITS: usize = 0x504;
/// Anything with a hull: it is held up for a while,
const HELD_UP: usize = 0x2d1;
/// since then.
const HELD_SINCE: usize = 0x2d8;

/// X4's class of any module.
const MODULE: i32 = 0x4d;

/// What stops when it is broken.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// A module that makes wares.
    Maker,
    /// One that melts scrap.
    Melter,
    /// One that builds: its slots do.
    Builder,
}

impl Kind {
    /// All.
    const ALL: [Self; 3] = [Self::Maker, Self::Melter, Self::Builder];

    /// X4's class of such a module that stands: what its own kind says yes to, and no other class of X4's.
    const fn class(self) -> i32 {
        match self {
            Self::Maker => 0x4f,
            Self::Melter => 0x4e,
            Self::Builder => built::MODULE,
        }
    }

    /// Of the live `object`; None: it does not stop, or is being built or a wreck.
    pub(super) fn of(object: Address) -> Option<Self> {
        let own = object.component().filter(|own| own.is_class(MODULE) == Some(true))?;
        Self::ALL.into_iter().find(|kind| own.is_class(kind.class()) == Some(true))
    }

    /// X4's two functions of it.
    const fn x4s(self) -> [u32; 2] {
        match self {
            Self::Maker => MAKES,
            Self::Melter => MELTS,
            Self::Builder => BUILDS,
        }
    }

    /// The live `part`, a module or a slot of it, stands still; and nothing but its hull keeps it from going on.
    fn stands_still(self, part: Address) -> [bool; 2] {
        let since = |at: usize| part.offset(at).load_plain::<f64>() > NONE;
        let is_free = |at: usize| part.offset(at).load_plain::<u8>() == 0;
        match self {
            Self::Maker => [since(MAKER_SINCE), is_free(MAKER_WAITS)],
            Self::Melter => [!is_free(MELTER_STILL), true],
            Self::Builder => [since(SLOT_SINCE), is_free(SLOT_WAITS)],
        }
    }
}

/// What X4 does with a part of a module.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Then {
    /// It stops,
    Stops,
    /// or goes on.
    GoesOn,
}

/// What is to be done with a part of a module that `is_broken`, or no longer; None: nothing. `still`: `Kind::stands_still`.
pub(super) const fn then(is_broken: bool, still: [bool; 2]) -> Option<Then> {
    match (is_broken, still) {
        (true, [false, _]) => Some(Then::Stops),
        (false, [true, true]) => Some(Then::GoesOn),
        _ => None,
    }
}

/// Modules every PC was told to be broken, or found so at an opening: the same on every PC.
static BROKE: AtomicU64 = AtomicU64::new(0);
/// And those that are whole again.
static WHOLE_AGAIN: AtomicU64 = AtomicU64::new(0);
/// Modules and slots that stopped with that,
static STOPPED: AtomicU64 = AtomicU64::new(0);
/// or went on.
static GOES_ON: AtomicU64 = AtomicU64::new(0);
/// Of those modules the ones an opening found otherwise than told.
static SETTLED: AtomicU64 = AtomicU64::new(0);
/// All that with its steps, as one number: the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// What X4 would have stopped or let go on at once in a sector with an owner: this PC's own.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Questions whether a module there is whole that X4 would have answered otherwise: this PC's own.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SUM.store(0, Relaxed);
}

/// The live `module` is held up for a while: X4 calls it broken, whatever its hull.
fn is_held_up(module: Address) -> bool {
    module.offset(HELD_UP).load_plain::<u8>() != 0 && module.offset(HELD_SINCE).load_plain::<f64>() > NONE
}

/// The live `module` is one that works or would, but for its hull on this PC.
pub(super) fn is_broken(module: Address) -> bool {
    built::stands(module) && !is_held_up(module) && x4s::<WholeFn>(WHOLE)(module) == 0
}

/// X4 asks whether the live `object` is whole, a module or anything else a station has.
pub(super) extern "C" fn on_whole(object: Address) -> u8 {
    let own = x4s::<WholeFn>(WHOLE)(object);
    if !super::requested() || !worn::is_module(object) {
        return own;
    }
    let sector = local::sector_key(object.value());
    if decides(sector) == Decides::Everyone {
        return own;
    }
    let told = !is_held_up(object) && !worn::is_told_broken(object, sector);
    if told != (own != 0) {
        count(&OTHERWISE);
    }
    told.into()
}

/// The hull of the module of `part` has passed its line, and X4 is about to do to it at `now` what its function at `AT` does.
pub(super) extern "C" fn on_change<const AT: u32>(part: Address, now: f64) {
    if decides(local::sector_key(part.value())) == Decides::Everyone {
        return x4s::<ChangeFn>(AT)(part, now);
    }
    count(&LEFT);
}

/// Every PC in the same step: the live `module` `is_broken` from now on, or no longer.
pub(super) fn changes(module: Address, key: u64, is_broken: bool) {
    let Some((kind, now)) = Kind::of(module).zip(built::now()) else { return };
    count(if is_broken { &BROKE } else { &WHOLE_AGAIN });
    SUM.store(built::more(SUM.load(Relaxed), key, is_broken.into(), gate::tick()), Relaxed);
    let change = |part: Address| {
        let Some(what) = then(is_broken, kind.stands_still(part)) else { return };
        let [stops, goes_on] = kind.x4s();
        let (own, counter) = match what {
            Then::Stops => (stops, &STOPPED),
            Then::GoesOn => (goes_on, &GOES_ON),
        };
        x4s::<ChangeFn>(own)(part, now);
        count(counter);
    };
    if kind == Kind::Builder {
        built::slots_in(module).for_each(change);
    } else {
        change(module);
    }
}

/// Every PC, in the step the sector of the live `module`, which has the portable key `key`, becomes everybody's: its hull
/// says from now on whether it `is_broken`, and that is not what was told.
pub(super) fn settles(module: Address, key: u64, is_broken: bool) {
    count(&SETTLED);
    changes(module, key, is_broken);
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_id_broke", BROKE.load(Relaxed));
    row.u64("sown_id_whole", WHOLE_AGAIN.load(Relaxed));
    row.u64("sown_id_stopped", STOPPED.load(Relaxed));
    row.u64("sown_id_goes_on", GOES_ON.load(Relaxed));
    row.u64("sown_id_settled", SETTLED.load(Relaxed));
    row.hex_u64("sown_id_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row: this PC's own.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_id_left", LEFT.load(Relaxed));
    row.u64("sown_id_otherwise", OTHERWISE.load(Relaxed));
}
