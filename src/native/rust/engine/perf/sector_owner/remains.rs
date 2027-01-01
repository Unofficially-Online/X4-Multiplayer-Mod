//! WHAT IS LEFT OF WHO DIED BY A RECORD ends on every PC in one step.
//! X4 keeps a dead thing, and its number, as long as anybody holds it: scripts still find it and can ask whose it was. It hands a
//! ship that blows up to its explosion (READING, 0x516ae0), and an explosion is made only where a player looks on. MEASURED
//! (near52f-shots, kit 0552f): 28 ships that were made in the game went on both PCs, 25 of them one step behind their own parts. The
//! three others were shot beside player 1: there they went 28, 246 and 312 steps behind them, and one step on PC 2. (That it is the
//! explosion which holds them is INFERENCE.) The owner tells the scripts of such a kill 15 to 31 steps later. For the ship of 6,913
//! that was in 6,931: X4's script that counts the kills found it on PC 1 alone and took a shared number there, and the PCs parted
//! in 6,932. The two others died where nothing asked in between.
//! So every PC holds whoever dies by a record, from the record's step on (`holds`), and all let go in the same later step (`HELD`).
//! The scripts that hear of the kill find the victim on every PC then, as in X4 beside a player, and it counts everywhere.
//! OUR OWN CODE DOES NOT SEE THEM (`x4::registry::find`, session/join's `join_object`): to it a dead thing is gone `HIDDEN` steps
//! behind its record, as it was on every PC but the one that looked on, and now on that one, too: a record that names it is done on
//! all or on none. (INFERENCE, share-audit: shipped52f-a parted in 3,373 by one that was done on one PC, a new leader for a drone that
//! had died 11 steps before.) A turn that was told before the death would lay a dead ship into its zone otherwise. Only an event
//! that is handed on names it still (`events::here`).
//! All are let go before a save for somebody who joins, for whoever joins has none of them, and when the session ends.
//! NOBODY ELSE MAY TAKE THEM OUT OF X4's REGISTER MEANWHILE, for we look for them by their number when we let go. MEASURED (0558 and 0560,
//! where a cure of row 133 did so one step behind every death; it is out again): no event found its dead (`sown_rl_heard` 0), we let
//! go of nobody, a dead attacker's key was forgotten in another step on each PC, and from 3,229 to 3,282 its hits counted on one alone.
//! THERE IS ROOM FOR EVERYBODY, AND THOSE ALL PCs HAVE HAVE A PART OF THEIR OWN. MEASURED (kit 0562, 512 places): in row153-0562-seta
//! 1,589 died in the 600 steps before 1,700, both lists were full from 1,280 on, and by 1,400 six told events had found their dead on
//! PC 2 alone (`sown_rl_heard` 307 and 313); in r164-green-0562 what PC 1 alone had left no place for 183 on that PC and none was
//! missing on the other. So nobody's own dead take a place of the others now, and if the room for those should ever go out it does
//! in the same step on every PC.
//!
//! In `PERF_YOUNG`: `sown_rl_held`, those all PCs have, as their owner knows, and `sown_rl_sum`, made of them and their steps: the
//! same on every PC. `sown_rl_heard`: how often a told event named one, the same too; above 0 this was needed and stands. Each PC's
//! own: `sown_rl_own`, those the others may lack. Goal 0: `sown_rl_full`: there was no room for
//! one all PCs have, the same on every PC; `sown_rl_own_full`: for one of the others; and `sown_rl_lost`: those that were not found
//! any more when we wanted to let go, so somebody took them out of the register. `sown_rl_most`: so many were held at one time, each
//! PC's own; above 512 this room was needed.
//! A LOOK, NO FAULT BY ITSELF: `sown_rl_late`, each PC's own, those X4 still had one step after we let go of them, for something
//! else held them longer than `HELD`. MEASURED (78 games of the kits up to 0595u2, all logs, each up to its parting): above 0 in
//! 37, 1 to 19 of 179 to 7,043 that were held; unlike on the PCs in 19 of these, and 12 of the 19 stayed in step to their end. What
//! holds them no log says (INFERENCE: the longer explosion of something large, beside a player). A script that asks for such a one
//! later than `HELD` finds it on that PC alone, and so does our own code then. Where PCs part over a dead one, look here first.
//! A wreck X4 leaves is not late: it is not dead to X4 and lies there on every PC (`wrecks`). MEASURED (near54f-shots-dead, 0554f,
//! both PCs): as long as they were counted, `sown_rl_late` was `sown_wr_done` of 600 steps before, to within two, in every row read.
//! Not covered: a death told for a later time (`leave::dies_later`), and the ships that go down aboard another one
//! (`aboard::settle`): they go as before. Who dies on one PC alone. And a death in a sector everybody works out: there no record says
//! so, and all PCs have the same explosions (MEASURED in the same game: none went in two steps).
use core::ffi::c_void;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::{component, x_lib_object};
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;

/// So many steps all PCs hold one, 10 s: about twice the longest explosion seen (312), and no longer, for a script that asks whether
/// it exists hears yes so long, as it does in X4 beside a player (READING). Most of X4's fighting scripts ask whether their target is
/// operational instead.
pub(super) const HELD: u64 = 600;
/// So many steps behind its record our own code finds one no longer. MEASURED (near52f-shots): on the PC that did not look on a ship's
/// number was gone in this step.
const HIDDEN: u64 = 2;
/// Held at one time, at most.
const ROOM: usize = registry::KEPT_MAX;

/// One that is held.
#[derive(Clone, Copy)]
struct Remains {
    /// Its runtime ID; 0: a free place.
    runtime: u64,
    /// The step of its record.
    since: u64,
    /// All PCs have it, as its owner knows.
    all_have: bool,
}

impl Remains {
    /// A free place.
    const NONE: Self = Self { runtime: 0, since: 0, all_have: false };
}

/// Those that are held, `N` at most.
pub(super) struct Held<const N: usize> {
    all: [Cell<Remains>; N],
    /// The places from this one on are free.
    top: Cell<usize>,
    /// How many are held that all PCs have,
    shared: Cell<usize>,
    /// and how many of the others.
    own: Cell<usize>,
}

/// What `Held::add` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Added {
    /// It is held from now on.
    New,
    /// It was already, and its time begins anew: a wreck that was shot to pieces.
    Anew,
    /// There is no room in its part.
    Full,
}

impl<const N: usize> Held<N> {
    /// So many of those that not all PCs have, at most; all the rest is for the others.
    const OWN_MOST: usize = N / 4;

    /// None.
    pub(super) const fn new() -> Self {
        let all = [const { Cell::new(Remains::NONE) }; N];
        Self { all, top: Cell::new(0), shared: Cell::new(0), own: Cell::new(0) }
    }

    /// How many are held.
    pub(super) fn count(&self) -> usize {
        self.shared.get() + self.own.get()
    }

    /// How many are held of its part, and how many can be.
    const fn part(&self, all_have: bool) -> (&Cell<usize>, usize) {
        if all_have { (&self.shared, N - Self::OWN_MOST) } else { (&self.own, Self::OWN_MOST) }
    }

    /// The one with the runtime ID `runtime`, never 0, is held from step `tick` on. `all_have` it, or it was held as such a one.
    pub(super) fn add(&self, runtime: u64, tick: u64, all_have: bool) -> Added {
        let known = &self.all[..self.top.get()];
        let of = |whose: u64| known.iter().position(|at| at.get().runtime == whose);
        let old = of(runtime);
        let was = old.map(|at| self.all[at].get());
        let all_have = all_have || was.is_some_and(|was| was.all_have);
        if was.is_none_or(|was| was.all_have != all_have) {
            let (used, most) = self.part(all_have);
            if used.get() >= most {
                return Added::Full;
            }
            used.set(used.get() + 1);
            if was.is_some() {
                self.own.set(self.own.get() - 1); // it was only this PC's until now
            }
        }
        // The two parts are as many as there are places, so one is free.
        let at = old.or_else(|| of(0)).unwrap_or(known.len());
        self.all[at].set(Remains { runtime, since: tick, all_have });
        self.top.set(self.top.get().max(at + 1));
        if old.is_some() { Added::Anew } else { Added::New }
    }

    /// In step `tick` those go that were held long enough, or all of them: each is handed to `goes`.
    pub(super) fn end(&self, tick: u64, are_all: bool, mut goes: impl FnMut(u64)) {
        let is_over = |own: Remains| own.runtime != 0 && (are_all || tick >= own.since + HELD);
        for at in self.all[..self.top.get()].iter().filter(|at| is_over(at.get())) {
            let gone = at.get();
            at.set(Remains::NONE);
            let (used, _) = self.part(gone.all_have);
            used.set(used.get() - 1);
            goes(gone.runtime);
        }
        if self.count() == 0 {
            self.top.set(0);
        }
    }
}

/// Those of this session.
static ALL: Held<ROOM> = Held::new();
/// See `sown_rl_most`.
static MOST: AtomicU64 = AtomicU64::new(0);
/// Those let go in the step before, the first 64, to see whether X4 has them still.
static WENT: [Cell<u64>; 64] = [const { Cell::new(0) }; 64];

/// See `sown_rl_held`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_rl_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_rl_heard`,
static HEARD: AtomicU64 = AtomicU64::new(0);
/// `sown_rl_own`,
static OWN: AtomicU64 = AtomicU64::new(0);
/// `sown_rl_late`,
static LATE: AtomicU64 = AtomicU64::new(0);
/// `sown_rl_full`,
static FULL: AtomicU64 = AtomicU64::new(0);
/// `sown_rl_own_full`,
static OWN_FULL: AtomicU64 = AtomicU64::new(0);
/// and `sown_rl_lost`.
static LOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins. What was held went when the last one stopped (`let_go`); after a stop on another thread X4 keeps those,
/// and the list only forgets them.
pub(super) fn forget() {
    ALL.end(0, true, registry::keeps_no_more);
    WENT.iter().for_each(|own| own.set(0));
    let all = [&TOLD, &SUM, &HEARD, &OWN, &LATE, &FULL, &OWN_FULL, &LOST, &MOST];
    all.iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC, in the step of the record that kills the live `victim` with the key `key`: it is held. `all_have` it, as its owner
/// knows. X4 kills it one step later.
pub(super) fn holds(victim: Address, key: u64, all_have: bool) {
    let runtime = victim.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    let tick = gate::tick();
    let added = if runtime == 0 { Added::Full } else { ALL.add(runtime, tick, all_have) };
    if added == Added::Full {
        return count(if all_have { &FULL } else { &OWN_FULL });
    }
    registry::keeps(runtime, tick + HIDDEN); // it has as many places as `ALL`, and the same ones in them
    if added == Added::New {
        MOST.fetch_max(ALL.count() as u64, Relaxed);
        victim.offset(component::REFERENCE_STATE).compare_exchange_i32(1, 2);
        victim.offset(component::REFERENCE_COUNT).increment_i32();
    }
    if all_have {
        count(&TOLD);
        SUM.store(lockstep::mix(SUM.load(Relaxed) ^ key ^ tick), Relaxed);
    } else {
        count(&OWN);
    }
}

/// What X4 calls when nobody holds a thing any longer.
type LastFn = extern "C" fn(*mut c_void);

/// The one with the runtime ID `runtime` is held no longer. When nobody else holds it X4 ends it in this very call.
fn lets_go(runtime: u64) {
    let object = registry::find_kept_too(runtime).map(Address::of);
    registry::keeps_no_more(runtime);
    let Some(object) = object else {
        return count(&LOST);
    };
    if object.offset(component::REFERENCE_COUNT).decrement_i32() == 0
        && object.offset(component::REFERENCE_STATE).compare_exchange_i32(2, 3) == 2
    {
        let own: *mut c_void = object.offset(x_lib_object::proposed::XLIB_REFERENCE_INTERFACE).as_c().cast();
        vtable_entry_of_live::<LastFn>(own, x_lib_object::proposed::slot::REFERENCE_INTERFACE_RELEASE)(own);
    }
}

/// Every PC after step `tick`, between two steps: those go whose time is up, and all when somebody `joins`.
pub(super) fn step(tick: u64, joins: bool) {
    for own in WENT.iter().filter(|own| own.get() != 0) {
        let is_late = registry::find(own.get()).is_some_and(|own| registry::is_dead(Address::of(own)));
        LATE.fetch_add(is_late.into(), Relaxed);
        own.set(0);
    }
    if ALL.count() == 0 {
        return;
    }
    let mut free = WENT.iter();
    ALL.end(tick, joins, |runtime| {
        super::travel::between_steps(|| lets_go(runtime));
        if let Some(own) = free.next() {
            own.set(runtime);
        }
    });
}

/// The session stops and X4's world still stands: nobody is held any longer.
pub(super) fn let_go() {
    ALL.end(0, true, lets_go);
}

/// A told event names the one with the runtime ID `runtime`, which our own code does not find: it is dead and held.
pub(super) fn is_named(runtime: u64) -> bool {
    let is_held = registry::is_kept(runtime) && registry::find_kept_too(runtime).is_some();
    HEARD.fetch_add(is_held.into(), Relaxed);
    is_held
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_rl_held", TOLD.load(Relaxed));
    row.hex64("sown_rl_sum", SUM.load(Relaxed));
    row.u64("sown_rl_heard", HEARD.load(Relaxed));
    row.u64("sown_rl_own", OWN.load(Relaxed));
    row.u64("sown_rl_late", LATE.load(Relaxed));
    row.u64("sown_rl_full", FULL.load(Relaxed));
    row.u64("sown_rl_own_full", OWN_FULL.load(Relaxed));
    row.u64("sown_rl_most", MOST.load(Relaxed));
    row.u64("sown_rl_lost", LOST.load(Relaxed));
}
