//! Who knows an object. X4 keeps it in the object and in the save: a station the player's scout has found has a name on
//! the map from then on. What finds it in an owned sector works on the owner's PC alone, so the player whose scout it was
//! went on seeing "unknown", and when such a ship flew out later, what a mission's script hears at a discovery came on the
//! PCs that did not know it yet, and not on the owner's.
//! So in a sector with an owner an object becomes known by a record only (`records`): X4's setter does nothing on the
//! owner's PC and the owner tells it; on the other PCs it does nothing at all, for they get that record. In the record's
//! step X4's setter does it on every PC, the owner's too, and all scripts hear of it then. X4 has one setter for objects,
//! one for spaces and one for people, and a script's own action, which lets everybody know.
//! What a player's radar finds becomes known on X4's main thread, at a step's start and in its event pass. Every PC's
//! radar looks at all sectors, but in an owned one the ships fly right on the owner's PC only, so there the owner's
//! radar counts alone: nothing can be told on that thread, the find waits (`Finds`) for the owner's next message.
//! A ship that has just left such a sector, and all that lies in one whose owner has just gone, is still the old owner's to
//! find for some seconds (`Recent`). In 5 of 23 first worlds PC 1, which was not the owner, knew one to four things before
//! the owner's record (MEASURED, `sown_kn_known`; s78-offers from step 2,660). By the code (READ, not seen in a game) that is
//! each PC's own list of what its radars have seen: a thing one PC saw at a wrong place is new there in another step than
//! elsewhere. So after those seconds every PC's radar takes it for a thing it has never seen, in the same step.
//! So is what X4's own work finds there, as when a player's surroundings are raised (`fate_of`). MEASURED (s1-0550h-06-battle-gate):
//! a sector of player 1's opened in 2,247. PC 1 had found the ship 974cf there just before, and its record came in 2,255; PC 2 had
//! it raised at the opening and knew it 8 steps too soon, `sown_kn_known` 1 there and the sum another one to the end.
//! `sown_kn_late_work`, each PC's own: finds of X4's own work that were the old owner's; above 0 says that this stands.
//! AND WHOEVER KNOWS IT ALREADY LEARNS OF IT WITH THE OTHERS, whatever way that was (`go`, `takes_back`), or its scripts alone hear
//! nothing in the record's step. MEASURED (try53f-walk): in 2,052 PC 2 knew eleven loose pieces of a field before their records
//! came, PC 1 none, and nothing was taken back: that was done only where the teller had known the thing. In s3-0553h-24-gate-ap
//! two in 3,675 and 3,676. `sown_kn_sooner`: known here before the record, each PC's own. Some things stay known when they are taken
//! back (8007f79a125cdc57 there in 3,512): what belongs to somebody they know, and so does everybody what is known to all (READING
//! of 0x4b73b0). They count in `sown_kn_known`, there on both PCs alike. What a ship has reserved belongs to its faction on
//! this PC some steps before it does on the others: so a record is done with a thing as the others have it
//! (`reserved::as_others`).
//! What only the owner has is known there at once, and the others learn of it when they have it, too (`STRANGE`). A thing that
//! was made under an owner never gets a number all PCs share (`leave::key_by_all`): they have it when a turn of its sector has
//! told it, or when that sector is the owner's no longer. Of 833 finds of one PC 254 were such things or had no name yet
//! (MEASURED, s79b-long), and nobody was told of them.
//! X4 forgets, too: what becomes a wreck and is on no radar of the player's then is unknown again (`U::Object`, slot 9). Each
//! PC asks its own radars that, and in an owned sector they do not see the same: a ship was known to the player on one PC
//! and not on the owner's, whose radar found the wreck later as something new. So there that is the owner's to say as well
//! (`forgets`), in a record like any other, and X4's setter does it on every PC in the record's step.
//! A ROCK IS NO MISS. Each PC makes the rocks of a field for its own player's view, so the finder's PC may have one that another
//! lacks, and there the record finds nothing. MEASURED (ore-0595u2-a, both logs to 41,240, in step): a rock in 19,663 on one PC and
//! one in 32,919 on the other, and as the sum is a chain it was unlike from the first one on and said nothing any more. The record
//! brings the class, the same on every PC: of a rock the sum says only that it was told (`said_of`), and `sown_kn_rocks`, each PC's
//! own, counts those that were not here. So `sown_kn_missing` above 0 and a `sown_kn_sum` unlike are faults again. The one script
//! that hears of every discovery does nothing with a rock (READING, share-audit).
//! Not covered: that a wreck is known to all no longer (slot 756), which only a script had let everybody know.
use core::sync::atomic::{
    AtomicBool, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::component::slot::{IS_KNOWN_TO, SET_KNOWN};
use x4::data::script_ask::proposed::function::{COMPONENT, FLAG};
use x4::data::set_known_action::proposed as action;
use x4::data::{asteroid, component, faction, faction_tree_node};
use x4::facts::{CFn, Slot};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, os, registry, require};

use super::commands::{Runs, runs};
use super::events::{self, count};
use super::pieces::us_since;
use super::records::{self, Numbers};
use super::trade::sites::{self, Site};
use super::{Decides, decides, leave, local, region_things, reserved, trade, turns, values};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::md::script_rng::{self, Running};
use crate::players::factions::faction_present;

/// X4's setter: the object, the faction, whether it knows it from now on.
pub(super) type LearnFn = extern "C" fn(Address, Address, u8);
/// The object is known to all, or not.
type LearnAllFn = extern "C" fn(Address, u8);
/// The faction knows the object.
type KnowsFn = extern "C" fn(Address, Address) -> u8;
/// X4's question which object an expression names: the expression, where the answer goes, the frame and two more.
pub(super) type AskFn = extern "C" fn(usize, Address, usize, usize, usize) -> usize;
/// Its question for yes or no, and what counts without an expression.
type FlagFn = extern "C" fn(Address, usize, u32) -> u8;

/// The setter that lets everybody know: `SET_KNOWN` and it stand together in every class.
const SET_KNOWN_TO_ALL: Slot = Slot(756);
/// In a record in the place of a faction: everybody.
pub(super) const ALL: u64 = 1;
/// Discoveries on their way at one time, at most: a ship that comes out of a gate finds some dozens.
const OPEN: usize = 256;
/// Things only this PC has that somebody here knows, at most. MEASURED (near12-jump): player 2 found 264 within 60
/// steps, nearly all rocks, when they came into a field. There was room for 256, and of 11 the others would never have learned.
/// And in r143-gate-hand-0562 player 2 flew into a field of salvage: 1,024 waited from about 12,900 on and for 8,000 steps, and
/// for 115 more there was no room. A round over all of them takes 256 steps, as it did with 1,024.
const WAITING_MOST: usize = 4096;
/// So many of them are looked at in one step, whether the others have them by now: most wait until somebody comes there.
const LOOKS: usize = 64;
/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// Finds of the radar that wait for a message, at most: a scout that arrives somewhere finds some dozens in one step.
const FINDS: usize = 1024;
/// Things and sectors that have left their owner a moment ago, at most: some fifty ships cross in `STAYS` steps.
const RECENT_MAX: usize = 256;
/// So many steps they stay their old owner's to find: every radar has looked again by then.
const STAYS: u64 = 150;
/// In a record: its owner knew it before it had a name all PCs know.
const KNEW: u64 = 1;
/// In a record: nobody knows it any longer.
const FORGETS: u64 = 2;
/// So many steps are between two looks at what had no such name.
const NAMED_EVERY: u64 = 4;
/// Sectors one pass over all that was seen does for, at most.
const AT_ONCE: usize = 32;
/// Things that became known without a record of their own and are remembered, at most: the radars alone found 2,331 in a
/// game of 8,480 steps (MEASURED, s79b-long).
const HEARD_MAX: usize = 8192;
/// Discoveries that are named in the log, at most (`Named`).
const NAMED_MAX: usize = 4;
/// The random word's domain of `SUM`, "X4LKNOWN".
const DOMAIN: u64 = 0x5834_4c4b_4e4f_574e;

/// What was told and is not done yet: the object's key, whom it becomes known to.
pub(super) struct Opens<const N: usize> {
    /// The first `count` are in use.
    all: [Cell<[u64; 2]>; N],
    /// How many.
    count: AtomicUsize,
}

impl<const N: usize> Opens<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new([0; 2]) }; N], count: AtomicUsize::new(0) }
    }

    /// Where `own` stands.
    fn place(&self, own: [u64; 2]) -> Option<usize> {
        self.all[..self.count.load(Relaxed)].iter().position(|other| other.get() == own)
    }

    /// `own` is on its way.
    pub(super) fn has(&self, own: [u64; 2]) -> bool {
        self.place(own).is_some()
    }

    /// `own` is on its way from now on; false: there is no room. Then it may be told twice, which changes nothing.
    pub(super) fn add(&self, own: [u64; 2]) -> bool {
        let count = self.count.load(Relaxed);
        let free = self.all.get(count);
        if let Some(free) = free {
            free.set(own);
            self.count.store(count + 1, Relaxed);
        }
        free.is_some()
    }

    /// `own` is done.
    pub(super) fn remove(&self, own: [u64; 2]) {
        if let Some(at) = self.place(own) {
            let last = self.count.load(Relaxed) - 1;
            self.all[at].set(self.all[last].get());
            self.count.store(last, Relaxed);
        }
    }

    /// The one at `place`; None: there are not so many.
    pub(super) fn at(&self, place: usize) -> Option<[u64; 2]> {
        self.all[..self.count.load(Relaxed)].get(place).map(Cell::get)
    }

    /// None.
    pub(super) fn clear(&self) {
        self.count.store(0, Relaxed);
    }

    /// How many there are.
    pub(super) fn many(&self) -> u64 {
        self.count.load(Relaxed) as u64
    }
}

/// How somebody comes to know a thing without a record of its own. Each way has a count and a sum (`sown_kn_ways`, in this
/// order): where the PCs have another one, one of them learned more that way. MEASURED before this was counted: PC 1 knew
/// a2524, a ship of cluster_32, in s82-long and in s84-long, and its owner PC 2 did not, though the radars of both had
/// found as many things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Way {
    /// A radar finds it in a sector nobody owns.
    Radar = 1,
    /// X4's own work of every PC does it.
    Step = 2,
    /// A mission's script does.
    Mission = 3,
    /// It comes with a record, or with what every PC does alike.
    Record = 4,
    /// Only this PC has the thing, or it could not be told. Never the same on two PCs.
    Alone = 5,
    /// X4 takes it back: they do not know it any longer.
    Back = 6,
}

impl Way {
    /// How many ways there are.
    const COUNT: usize = 6;
    /// Their letters in the log; the first one: none.
    const LETTERS: [u8; Self::COUNT + 1] = *b"-rsmcab";
    /// The bits one takes in a word of `Heard`,
    const BITS: u32 = 3;
    /// all set.
    const MASK: u64 = (1 << Self::BITS) - 1;
}

/// What became known without a record of its own: the thing's runtime ID, whom to, and the step with the way in its last
/// bits. The oldest ones go.
pub(super) struct Heard<const N: usize> {
    /// They.
    all: [Cell<[u64; 3]>; N],
    /// How many there have been.
    count: AtomicUsize,
}

impl<const N: usize> Heard<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new([0; 3]) }; N], count: AtomicUsize::new(0) }
    }

    /// `whom` knows `runtime` since the step `tick`, or knows it no longer.
    pub(super) fn add(&self, runtime: u64, whom: u64, tick: u64, way: Way) {
        let place = self.count.fetch_add(1, Relaxed) % N;
        self.all[place].set([runtime, whom, tick << Way::BITS | way as u64]);
    }

    /// The step and the way of the last one of `runtime`, of `whom` or of anybody; 0: there is none.
    pub(super) fn last(&self, runtime: u64, whom: Option<u64>) -> u64 {
        let of_it = self.all.iter().map(Cell::get).filter(|own| own[0] == runtime);
        of_it.filter(|own| whom.is_none_or(|whom| own[1] == whom)).map(|own| own[2]).max().unwrap_or(0)
    }

    /// None.
    fn clear(&self) {
        self.all.iter().for_each(|own| own.set([0; 3]));
        self.count.store(0, Relaxed);
    }
}

/// The first discoveries of a kind that should not be: the key, whom to, the step, and what `HEARD` has last of both and
/// of the thing alone.
struct Named([Cell<[u64; 5]>; NAMED_MAX]);

impl Named {
    /// None.
    const fn new() -> Self {
        Self([const { Cell::new([0; 5]) }; NAMED_MAX])
    }

    /// One more, while there is room.
    fn add(&self, key: u64, whom: u64, runtime: u64) {
        if let Some(free) = self.0.iter().find(|own| own.get()[0] == 0) {
            free.set([key, whom, gate::tick(), HEARD.last(runtime, Some(whom)), HEARD.last(runtime, None)]);
        }
    }

    /// The part of the row, only when there is one: `key:whom@step:way and step:way and step`.
    fn show(&self, row: &mut Row<'_>, name: &str) {
        for (i, own) in self.0.iter().map(Cell::get).take_while(|own| own[0] != 0).enumerate() {
            if i == 0 {
                row.key(name);
            } else {
                row.append_char(b'+');
            }
            let [key, whom, tick, last, last_of_any] = own;
            row.append_hex_u64(key).append_char(b':').append_hex_u64(whom & 0xffff);
            row.append_char(b'@').append_u64(tick);
            for word in [last, last_of_any] {
                let way = (word & Way::MASK) as usize;
                row.append_char(b':').append_char(Way::LETTERS.get(way).copied().unwrap_or(b'?'));
                row.append_u64(word >> Way::BITS);
            }
        }
    }
}

/// Things and sectors that have left their owner a moment ago, the oldest first, the same on every PC. The records' step
/// adds, X4's main thread looks and takes; the two never run at one time.
pub(super) struct Recent<const N: usize> {
    /// The first `count` are in use: the runtime ID, whose it was, since which step it is not.
    all: [Cell<[u64; 3]>; N],
    /// How many.
    count: AtomicUsize,
}

impl<const N: usize> Recent<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new([0; 3]) }; N], count: AtomicUsize::new(0) }
    }

    /// They.
    fn used(&self) -> &[Cell<[u64; 3]>] {
        &self.all[..self.count.load(Relaxed)]
    }

    /// The one at `place` goes.
    fn remove(&self, place: usize) {
        let last = self.used().len() - 1;
        for to in place..last {
            self.all[to].set(self.all[to + 1].get());
        }
        self.count.store(last, Relaxed);
    }

    /// `runtime` was `slot`'s until step `now`. The oldest one when it had to go for it.
    pub(super) fn add(&self, runtime: u64, slot: u32, now: u64) -> Option<u64> {
        if let Some(place) = self.used().iter().position(|own| own.get()[0] == runtime) {
            self.remove(place);
        }
        let oldest = if self.used().len() == N { self.take(u64::MAX) } else { None };
        let count = self.used().len();
        self.all[count].set([runtime, slot.into(), now]);
        self.count.store(count + 1, Relaxed);
        oldest
    }

    /// Whose the first of `runtimes` that is among them was; None: none is.
    pub(super) fn owner(&self, runtimes: [u64; 2]) -> Option<u32> {
        let of = |runtime: u64| self.used().iter().map(Cell::get).find(|own| own[0] == runtime);
        let [_, slot, _] = runtimes.into_iter().filter(|&runtime| runtime != 0).find_map(of)?;
        u32::try_from(slot).ok()
    }

    /// The oldest one, which goes, when it has been there since step `before` or longer.
    pub(super) fn take(&self, before: u64) -> Option<u64> {
        let [runtime, _, since] = self.used().first()?.get();
        (since <= before).then(|| {
            self.remove(0);
            runtime
        })
    }

    /// None.
    fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// What the radar found in this PC's sectors since its last message: the object's runtime ID, the faction's name, or what
/// else goes with it (`scans`). X4's main thread adds, the frame thread takes.
pub(super) struct Finds<const N: usize> {
    /// A ring; the ID is written last and is 0 in an empty place.
    all: [[AtomicU64; 2]; N],
    /// Finds ever added,
    added: AtomicUsize,
    /// and taken.
    taken: AtomicUsize,
}

impl<const N: usize> Finds<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            all: [const { [const { AtomicU64::new(0) }; 2] }; N],
            added: AtomicUsize::new(0),
            taken: AtomicUsize::new(0),
        }
    }

    /// One more; false: there is no room, or the object has no ID yet.
    pub(super) fn add(&self, runtime: u64, faction: u64) -> bool {
        if runtime == 0 {
            return false;
        }
        let room = |added: usize| (added - self.taken.load(Acquire) < N).then_some(added + 1);
        let Ok(at) = self.added.fetch_update(AcqRel, Acquire, room) else {
            return false;
        };
        let [id, name] = &self.all[at % N];
        name.store(faction, Relaxed);
        id.store(runtime, Release);
        true
    }

    /// The oldest one, which goes; None: there is none.
    pub(super) fn take(&self) -> Option<(u64, u64)> {
        let at = self.taken.load(Relaxed);
        let [id, name] = &self.all[at % N];
        let runtime = id.load(Acquire);
        if runtime == 0 {
            return None;
        }
        let faction = name.load(Relaxed);
        id.store(0, Relaxed);
        self.taken.store(at + 1, Release);
        Some((runtime, faction))
    }
}

/// This PC's.
static ON_ITS_WAY: Opens<OPEN> = Opens::new();
/// This PC's.
static FOUND: Finds<FINDS> = Finds::new();
/// This PC's: what X4 would have forgotten.
static LOSES: Finds<FINDS> = Finds::new();
/// Of these, what is told and not done yet: the object's runtime ID, who forgets it.
static LOSING: Opens<OPEN> = Opens::new();
/// What this PC knew when nobody else had it: the object's runtime ID, whom it is known to.
static STRANGE: Opens<WAITING_MOST> = Opens::new();
/// Where the next step's looks at them begin.
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// Every PC's.
static RECENT: Recent<RECENT_MAX> = Recent::new();
/// This PC's.
static HEARD: Heard<HEARD_MAX> = Heard::new();
/// How many came each way, and the sum of them: equal on all PCs, but for `Way::Alone`.
static WAYS: [(AtomicU64, AtomicU64); Way::COUNT] =
    [const { (AtomicU64::new(0), AtomicU64::new(0)) }; Way::COUNT];
/// Of `KNOWN` and `SOONER` the first ones.
static EARLY: Named = Named::new();
/// Told though `HEARD` has it as known to them: this PC has forgotten it. The first ones,
static AGAIN_FOUND: Named = Named::new();
/// and how many.
static LOST: AtomicU64 = AtomicU64::new(0);
/// X4's setter runs on this PC alone (`learn_here`).
static BY_ITSELF: AtomicBool = AtomicBool::new(false);

/// Discoveries this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Asked for again while the first was on its way.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Left to the owner of the sector.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Of a thing only this PC has: known here at once.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Of these, those told when all PCs had them,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for: the others never learn of them. Must stay 0.
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// Told, at once or later, of a thing that was made under an owner.
static BY_KEY: AtomicU64 = AtomicU64::new(0);
/// Finds of a thing that has left its owner a moment ago: this PC's to tell, or left to the old owner.
static LATE: AtomicU64 = AtomicU64::new(0);
/// The same of what X4's own work finds.
static LATE_WORK: AtomicU64 = AtomicU64::new(0);
/// Things and sectors every radar looks at anew, the same on every PC.
static ANEW: AtomicU64 = AtomicU64::new(0);
/// Passes over all that was seen for sectors that came due, and the longest one in microseconds.
static PASSES: AtomicU64 = AtomicU64::new(0);
/// See `PASSES`.
static PASS_US: AtomicU64 = AtomicU64::new(0);
/// No room among the records, or a faction without a name: known here alone.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Asked for on X4's main thread: what the radar found.
static OTHER_THREAD: AtomicU64 = AtomicU64::new(0);
/// Of these, those in this PC's sectors, which wait for its message.
static RADAR: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC;
static DONE: AtomicU64 = AtomicU64::new(0);
/// of these, those that were known already here,
static KNOWN: AtomicU64 = AtomicU64::new(0);
/// those of a thing that was only its owner's when they came to know it, and that this PC knew all the same, each PC's own,
static SOONER: AtomicU64 = AtomicU64::new(0);
/// and those whose object or faction is not here.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// The first of these: its key, its class (`class_of`), the step. A zone that X4's pathing pass made on one PC alone is
/// taken away again and may stand here; anything else is a fault.
static MISSED: Cell<[u64; 3]> = Cell::new([0; 3]);
/// Rocks that are not here, which are not among `MISSING`: each PC's own.
static ROCKS: AtomicU64 = AtomicU64::new(0);
/// What this PC told to be forgotten,
static LOSES_TOLD: AtomicU64 = AtomicU64::new(0);
/// what it left to the owner of the sector,
static LOSES_LEFT: AtomicU64 = AtomicU64::new(0);
/// and the records of this done, the same on every PC.
static LOSES_DONE: AtomicU64 = AtomicU64::new(0);
/// Of these, each PC's own: the thing is not here any longer. X4 forgets what was shot down when it leaves its space, and one PC
/// may have let go of it a moment before. MEASURED (near32-shots, ceiling-even-0549f): a wreck of the start save, once a game.
static LOSES_GONE: AtomicU64 = AtomicU64::new(0);
/// Made of every record done and of whether it was new: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    ON_ITS_WAY.clear();
    while FOUND.take().is_some() || LOSES.take().is_some() {}
    LOSING.clear();
    STRANGE.clear();
    NEXT.store(0, Relaxed);
    RECENT.clear();
    HEARD.clear();
    for (count, sum) in &WAYS {
        count.store(0, Relaxed);
        sum.store(0, Relaxed);
    }
    for list in [&EARLY, &AGAIN_FOUND] {
        list.0.iter().for_each(|own| own.set([0; 5]));
    }
    MISSED.set([0; 3]);
    SUM.store(0, Relaxed);
}

/// What this calls by its name is what we know.
pub(super) fn known() -> bool {
    [&COMPONENT, &FLAG].into_iter().all(require::pin_ok)
}

/// What becomes of a discovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fate {
    /// X4 does it at once.
    X4s,
    /// This PC tells it.
    Told,
    /// The owner of the sector does.
    Left,
}

/// The fate of a discovery `whose` work makes, of an object that `lies` there. What works for all PCs finds something in
/// an owned sector on all of them in the same step, but there only the owner's word counts.
pub(super) fn fate(whose: Decides, lies: Decides) -> Fate {
    match (whose, lies) {
        (Decides::Here, _) | (Decides::Everyone, Decides::Here) => Fate::Told,
        (Decides::Elsewhere, _) | (Decides::Everyone, Decides::Elsewhere) => Fate::Left,
        (Decides::Everyone, Decides::Everyone) => Fate::X4s,
    }
}

/// Whom a radar's find is left to in a sector nobody owns: whose the thing or its sector was a moment ago (`before`), if it
/// was anybody's; `own` is this PC's slot.
pub(super) const fn finder(before: Option<u32>, own: u32) -> Decides {
    match before {
        None => Decides::Everyone,
        Some(slot) if slot == own => Decides::Here,
        Some(_) => Decides::Elsewhere,
    }
}

/// The same for what X4's own work of every PC finds. What was the sector of somebody who is not there any more is everybody's:
/// no radar finds a sector a player comes into.
pub(super) const fn finder_of_work(before: Option<u32>, own: u32) -> Decides {
    match before {
        Some(0) => Decides::Everyone,
        _ => finder(before, own),
    }
}

/// Every PC in the same step: the thing or the sector with the runtime ID `runtime` was the work of `slot` until now; 0: of
/// somebody who is not there any more.
pub(super) fn leaves(runtime: u64, slot: u32) {
    let mut oldest = RECENT.add(runtime, slot, gate::tick());
    look_anew(|| oldest.take());
}

/// X4's main thread, before a step and after what the radars had found up to then became known.
pub(crate) fn step_begin() {
    let before = gate::tick().saturating_sub(STAYS);
    look_anew(|| RECENT.take(before));
}

/// Every PC that plays, in the same step, right before a save for somebody who joins: that PC begins with nothing its radars
/// have seen and with nothing that has just left its owner, so all begin so.
pub(super) fn everybody() {
    count(&ANEW);
    RECENT.clear();
    faction_present::look_anew(|_| true);
}

/// From now on what `next` gives counts as never seen by a radar on every PC, or all that lies in it when it is a sector.
/// All that was ever seen is gone through once for all sectors: when a player leaves, theirs come due in one step.
fn look_anew(mut next: impl FnMut() -> Option<u64>) {
    let sector_with = |runtime: u64| {
        let own = registry::find(runtime).map(Address::of)?;
        Some((own, local::sector_of(own.value())?))
    };
    let mut sectors = [Address::NULL; AT_ONCE];
    loop {
        let mut due = 0;
        while due < AT_ONCE {
            let Some(runtime) = next() else {
                break;
            };
            count(&ANEW);
            match sector_with(runtime) {
                Some((own, sector)) if own == sector => {
                    sectors[due] = sector;
                    due += 1;
                }
                Some(_) => faction_present::look_anew_at(runtime),
                None => {}
            }
        }
        if due == 0 {
            return;
        }
        let from = os::performance_counter();
        faction_present::look_anew(|seen| {
            sector_with(seen).is_some_and(|(_, lies)| sectors[..due].contains(&lies))
        });
        count(&PASSES);
        PASS_US.fetch_max(us_since(from), Relaxed);
    }
}

/// Whose work runs now; None: a mission's script, which every PC runs.
pub(super) fn whose() -> Option<Decides> {
    if trade::muted() || leave::is_again() {
        return Some(Decides::Elsewhere);
    }
    match script_rng::running() {
        Some(Running::Mission(_)) => None,
        Some(Running::Ship(context)) => Some(events::of_script(context).0),
        None if local::in_sector() => Some(Decides::Here),
        None => Some(Decides::Everyone),
    }
}

/// What names the class of `object` in the log, the same on every PC: where its table lies in X4 9.00.
pub(super) fn class_of(object: Address) -> u64 {
    image::rva900_of(object.load_plain::<Address>()) as u64
}

/// The function of `object` in the slot `slot` of its class.
fn of_class<F: CFn>(object: Address, slot: Slot) -> Option<F> {
    object.load_plain::<Address>().offset(slot.offset()).load_plain::<Address>().as_c_fn::<F>()
}

/// `faction` knows `object`.
pub(super) fn knows(object: Address, faction: Address) -> bool {
    of_class::<KnowsFn>(object, IS_KNOWN_TO).is_some_and(|knows| knows(object, faction) != 0)
}

/// The faction X4 calls the player's.
fn players() -> Address {
    image::load_global(&faction::global::PLAYER_FACTION)
}

/// The faction whose name has this hash.
pub(super) fn named(name: u64) -> Option<Address> {
    let [_, factions] = (values::Maker::of_x4(leave::runtime_of).tables)();
    values::entry(factions, name).map(|node| node.offset(faction_tree_node::proposed::FACTION))
}

/// The runtime ID of `object`.
fn runtime(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// All PCs have a thing that was made under an owner and lies in a sector which `lies` there; None: in no sector. While that
/// is this PC's own they have what `is_told`. In any other sector they have all but what X4 made there on this PC alone
/// (`is_lone`).
pub(super) fn all_have(
    lies: Option<Decides>,
    is_told: impl FnOnce() -> bool,
    is_lone: impl FnOnce() -> bool,
) -> bool {
    match lies {
        None => false,
        Some(Decides::Here) => is_told(),
        Some(Decides::Everyone | Decides::Elsewhere) => !is_lone(),
    }
}

/// The key of `object`, when all PCs have it or will have it before what this PC tells now, and whether it was made under an
/// owner; None: only this PC has it.
pub(super) fn key_for_all(object: Address) -> Option<(u64, bool)> {
    let runtime = runtime(object);
    if let Some(key) = leave::key_of(runtime) {
        return Some((key, false));
    }
    let key = leave::key_by_all(runtime)?;
    let sector = local::sector_key(object.value());
    let lies = local::sector_of(object.value()).map(|_| decides(sector));
    let is_lone = || region_things::is_lone(object, key);
    all_have(lies, || turns::others_have(sector, key), is_lone).then_some((key, true))
}

/// Tell that `object` becomes known to `whom`; true: X4 does nothing now.
fn tell(object: Address, whom: u64) -> bool {
    let Some((key, by_key)) = key_for_all(object) else {
        count(&STRANGERS);
        let own = [runtime(object), whom];
        if !STRANGE.has(own) && !STRANGE.add(own) {
            count(&UNNAMED);
        }
        return false;
    };
    if ON_ITS_WAY.has([key, whom]) {
        count(&AGAIN);
        return true;
    }
    if records::free() <= SPARE
        || !records::tell(records::KNOWN, &[key, whom, 0, class_of(object), 0, 0, 0, 0])
    {
        count(&UNSENT);
        return false;
    }
    ON_ITS_WAY.add([key, whom]);
    count(&TOLD);
    let own = runtime(object);
    let last = HEARD.last(own, Some(whom));
    if last != 0 && last & Way::MASK != Way::Back as u64 {
        count(&LOST);
        AGAIN_FOUND.add(key, whom, own);
    }
    BY_KEY.fetch_add(by_key.into(), Relaxed);
    true
}

/// `faction` is to know `object`. True: X4 does nothing now.
fn is_held(object: Address, faction: Address) -> bool {
    if !super::requested() || gate::boot_phase() != 3 || leave::is_everybodys() {
        return false;
    }
    if object.is_null() || faction.is_null() {
        return false;
    }
    if !gate::on_frame_thread() {
        count(&OTHER_THREAD);
        return is_radars(object, faction);
    }
    let Some(whose) = whose() else {
        return false;
    };
    if knows(object, faction) && !is_losing(object, faction) {
        return false; // X4 changes nothing either
    }
    match fate_of(whose, object) {
        Fate::X4s => false,
        Fate::Left => {
            count(&LEFT);
            true
        }
        Fate::Told => match values::name_hash(faction) {
            Some(name) => tell(object, name),
            None => {
                count(&UNSENT);
                false
            }
        },
    }
}

/// Whose `object` was a moment ago, or its sector (`RECENT`), when it is nobody's now; `late` counts those.
fn before(object: Address, late: &AtomicU64) -> Option<u32> {
    let sector = local::sector_of(object.value());
    let before = RECENT.owner([runtime(object), sector.map_or(0, runtime)]);
    if before.is_some() {
        count(late);
    }
    before
}

/// Whose radars count for `object`: its sector's owner's, or a moment ago they were (`RECENT`).
fn sees(object: Address) -> Decides {
    match decides(local::sector_key(object.value())) {
        Decides::Everyone => finder(before(object, &LATE), view_points::local_slot_now()),
        lies => lies,
    }
}

/// The fate of a discovery of `object` that `whose` work makes on the frame thread, no radar's.
fn fate_of(whose: Decides, object: Address) -> Fate {
    let lies = match (whose, decides(local::sector_key(object.value()))) {
        (Decides::Everyone, Decides::Everyone) => {
            finder_of_work(before(object, &LATE_WORK), view_points::local_slot_now())
        }
        (_, lies) => lies,
    };
    fate(whose, lies)
}

/// X4's main thread: `faction` finds `object`. True: X4 does nothing now.
fn is_radars(object: Address, faction: Address) -> bool {
    let fate = fate(Decides::Everyone, sees(object));
    if knows(object, faction) && !is_losing(object, faction) {
        return false;
    }
    if fate == Fate::X4s {
        return false;
    }
    if fate == Fate::Left {
        count(&LEFT);
        return true;
    }
    let waits = values::name_hash(faction).is_some_and(|name| FOUND.add(runtime(object), name));
    count(if waits { &RADAR } else { &UNSENT });
    waits
}

/// `faction` is about to forget `object`, by a record of this PC that is not done yet.
fn is_losing(object: Address, faction: Address) -> bool {
    LOSING.count.load(Relaxed) != 0
        && values::name_hash(faction).is_some_and(|name| LOSING.has([runtime(object), name]))
}

/// `faction` is to know `object` no longer. True: X4 does nothing now, for the owner of the sector tells it.
fn forgets(object: Address, faction: Address) -> bool {
    if !super::requested() || gate::boot_phase() != 3 || leave::is_everybodys() {
        return false;
    }
    if object.is_null() || faction.is_null() || !knows(object, faction) {
        return false;
    }
    match fate(Decides::Everyone, sees(object)) {
        Fate::X4s => false,
        Fate::Left => {
            count(&LOSES_LEFT);
            true
        }
        Fate::Told => {
            let waits = values::name_hash(faction).is_some_and(|name| LOSES.add(runtime(object), name));
            if !waits {
                count(&UNSENT);
            }
            waits
        }
    }
}

/// The frame thread, before this PC's message: tell what X4 would have forgotten.
fn tell_losses() {
    while records::free() > SPARE {
        let Some((runtime, name)) = LOSES.take() else {
            return;
        };
        let object = registry::find(runtime).map(Address::of);
        let Some((object, faction)) = object.zip(named(name)) else {
            continue; // gone meanwhile
        };
        if !knows(object, faction) {
            continue;
        }
        let told = key_for_all(object).is_some_and(|(key, _)| {
            records::tell(records::KNOWN, &[key, name, FORGETS, class_of(object), 0, 0, 0, 0])
        });
        if told {
            count(&LOSES_TOLD);
            LOSING.add([runtime, name]);
        } else {
            learn_here(object, faction, 0); // nobody else has it, or the others have not heard that it is known
            STRANGE.remove([runtime, name]);
        }
    }
}

/// The frame thread, before this PC's message: tell what its radar found. Also what lies in no sector of this PC any
/// more: when it was found the other PCs left it to this one. What the records have no room for waits for a later step:
/// known here alone it would part the PCs.
pub(super) fn tell_finds() {
    if gate::tick().is_multiple_of(NAMED_EVERY) {
        tell_named();
    }
    tell_losses();
    while records::free() > SPARE {
        let Some((runtime, name)) = FOUND.take() else {
            return;
        };
        let object = registry::find(runtime).map(Address::of);
        let Some((object, faction)) = object.zip(named(name)) else {
            continue; // gone meanwhile
        };
        if (!knows(object, faction) || is_losing(object, faction)) && !tell(object, name) {
            learn_here(object, faction, 1);
        }
    }
}

/// What nobody else had when it became known here and all have since is told: the others were made theirs by a record that
/// stands before this one.
fn tell_named() {
    let (mut place, looks) = looks(STRANGE.count.load(Relaxed), NEXT.load(Relaxed));
    for _ in 0..looks {
        let Some([runtime, whom]) = STRANGE.at(place) else { break };
        let object = registry::find(runtime).map(Address::of);
        let key = object.map(key_for_all);
        if key == Some(None) {
            place += 1; // still nobody else's
            continue;
        }
        if let Some((object, (key, by_key))) = object.zip(key.flatten()) {
            let numbers = [key, whom, KNEW, class_of(object), 0, 0, 0, 0];
            let told = records::free() > SPARE && records::tell(records::KNOWN, &numbers);
            if !told {
                break;
            }
            count(&NAMED);
            BY_KEY.fetch_add(by_key.into(), Relaxed);
        }
        STRANGE.remove([runtime, whom]); // the last one stands at its place now
    }
    NEXT.store(place, Relaxed);
}

/// Where this step's looks at `count` things begin and how many they are at most: all, or `LOOKS` from `next` on.
pub(super) const fn looks(count: usize, next: usize) -> (usize, usize) {
    if count <= LOOKS {
        (0, count)
    } else if next < count {
        (next, LOOKS)
    } else {
        (0, LOOKS)
    }
}

/// What somebody gets to know while `run` runs counts as this PC's alone (`Way::Alone`): its owner's PC has done the same
/// thing some steps ago, when nobody else had it.
pub(super) fn by_itself<R: Default>(run: impl FnOnce() -> R) -> R {
    let before = BY_ITSELF.swap(true, Relaxed);
    guard::finally(run, || BY_ITSELF.store(before, Relaxed))
}

/// X4's setter of `object`'s class, on this PC alone: `on` as there.
fn learn_here(object: Address, faction: Address, on: u8) {
    if let Some(learn) = of_class::<LearnFn>(object, SET_KNOWN) {
        leave::as_is(true);
        BY_ITSELF.store(true, Relaxed);
        guard::finally(
            || learn(object, faction, on),
            || {
                BY_ITSELF.store(false, Relaxed);
                leave::as_is(false);
            },
        );
    }
}

/// X4's setter runs now: `faction` is to know `object`, or no longer. Keep and count how that comes, when it changes
/// anything.
fn hear(object: Address, faction: Address, on: bool) {
    if !super::requested() || gate::boot_phase() != 3 || object.is_null() || faction.is_null() {
        return;
    }
    let is_everybodys = leave::is_everybodys();
    if knows(object, faction) == on || !on && is_everybodys {
        return; // what a record takes back it gives again at once, or it counts it itself (`go`)
    }
    let way = if !on {
        Way::Back
    } else if BY_ITSELF.load(Relaxed) {
        Way::Alone
    } else if is_everybodys {
        Way::Record
    } else if !gate::on_frame_thread() {
        Way::Radar
    } else {
        match whose().map(|whose| fate_of(whose, object)) {
            None => Way::Mission,
            Some(Fate::X4s) => Way::Step,
            Some(_) => Way::Alone,
        }
    };
    heard(object, values::name_hash(faction).unwrap_or(0), way);
}

/// Count that `whom` knows `object`, or no longer, this `way`.
fn heard(object: Address, whom: u64, way: Way) {
    let (runtime, tick) = (runtime(object), gate::tick());
    HEARD.add(runtime, whom, tick, way);
    let (count_of_way, sum) = &WAYS[way as usize - 1];
    count(count_of_way);
    let own = if leave::only_here(runtime) { 0 } else { runtime };
    sum.fetch_add(lockstep::seed(DOMAIN, tick, own, whom, way as u64, 0), Relaxed); // in any order the same
}

/// X4's setter of the class at the entry `ENTRY`.
fn on_learn<const ENTRY: usize>(object: Address, faction: Address, on: u8) {
    let is_held = if on == 0 { forgets(object, faction) } else { is_held(object, faction) };
    if !is_held {
        hear(object, faction, on != 0);
        let entry = [Site::KnownObject, Site::KnownSpace, Site::KnownPerson][ENTRY];
        sites::original::<LearnFn>(entry)(object, faction, on);
    }
}

/// A faction is to know an object,
pub(super) extern "C" fn on_object(object: Address, faction: Address, on: u8) {
    on_learn::<0>(object, faction, on);
}

/// a space
pub(super) extern "C" fn on_space(space: Address, faction: Address, on: u8) {
    on_learn::<1>(space, faction, on);
}

/// or a person.
pub(super) extern "C" fn on_person(person: Address, faction: Address, on: u8) {
    on_learn::<2>(person, faction, on);
}

/// X4's action of a script asks for the object that everybody is to know: it finds none when that is told.
pub(super) extern "C" fn on_asked(
    expression: usize,
    to: Address,
    frame: usize,
    more: usize,
    last: usize,
) -> usize {
    let answer = COMPONENT.as_c_fn::<AskFn>()(expression, to, frame, more, last);
    let object = to.load_plain::<Address>();
    if super::requested() && !object.is_null() && is_scripts(expression, frame, object) {
        to.store_plain::<Address>(Address::NULL);
    }
    answer
}

/// The script's object is told, or left to its owner, or known already: X4 does nothing.
fn is_scripts(expression: usize, frame: usize, object: Address) -> bool {
    match runs() {
        Runs::Everyone => false,
        Runs::Elsewhere => {
            count(&LEFT);
            true
        }
        Runs::Here => {
            let own = Address::new(expression - action::OBJECT);
            let on = FLAG.as_c_fn::<FlagFn>()(own.offset(action::KNOWN), frame, 0) != 0;
            // Nobody hears that the player knew it, on no PC.
            on && (knows(object, players()) || tell(object, ALL))
        }
    }
}

/// Every PC: do the record of a discovery.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let [key, whom, knew, class, ..] = *numbers;
    if knew == FORGETS {
        go_forgets(slot, key, whom);
        return;
    }
    count(&DONE);
    let is_own = slot == view_points::local_slot_now();
    if is_own {
        ON_ITS_WAY.remove([key, whom]);
    }
    let was = reserved::as_others(key, || learns(key, whom, knew, is_own));
    let is_rock = class == u64::from(asteroid::global::VTABLE.rva);
    if is_rock && was.is_none() {
        count(&ROCKS);
    } else {
        count_done(was);
    }
    if was == Some(true) {
        name_early(key, whom);
    } else if was.is_none() && !is_rock && MISSED.get()[0] == 0 {
        MISSED.set([key, class, gate::tick()]);
    }
    let word = said_of(was, is_rock);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, whom, word, 0), Relaxed);
}

/// What the sum says of a discovery: whether the thing was known here already, 2: it is not here. Of a rock the same on every
/// PC, for not every one has it.
pub(super) fn said_of(was: Option<bool>, is_rock: bool) -> u64 {
    if is_rock { 3 } else { was.map_or(2, u64::from) }
}

/// `whom` learn of the thing `key` by a record, whoever knows it here already (`learn`). `knew`: whoever told it did.
fn learns(key: u64, whom: u64, knew: u64, is_own: bool) -> Option<bool> {
    let knew_here = if knew == KNEW {
        // It learns of it with the others: all scripts hear of it then, on every PC. So does another PC that knows it already.
        // MEASURED in five games of the kits 0549 and 0550: a zone was known there since X4 had made it for a turn, 10 to 14
        // steps before, a loose piece of a field since the game's start, and the sum was another one from then on.
        learn(key, whom, 0) == Some(true) && !is_own
    } else {
        // Whoever told it did not know it, but this PC may.
        takes_back(key, whom)
    };
    if knew_here {
        count(&SOONER);
        name_early(key, whom);
    }
    learn(key, whom, 1)
}

/// `whom` know the object `key` on this PC, before the record that says so: they do not any longer. False: they do not know it.
fn takes_back(key: u64, whom: u64) -> bool {
    let faction = if whom == ALL { Some(players()) } else { named(whom) };
    let Some((object, faction)) = leave::here(key).zip(faction).filter(|&(object, own)| knows(object, own))
    else {
        return false;
    };
    of_class::<LearnFn>(object, SET_KNOWN).is_some_and(|set| {
        set(object, faction, 0);
        true
    })
}

/// Every PC: do the record of what `whom` forgets.
fn go_forgets(slot: u32, key: u64, whom: u64) {
    count(&LOSES_DONE);
    let object = leave::here(key);
    if slot == view_points::local_slot_now() {
        object.inspect(|&object| LOSING.remove([runtime(object), whom]));
    }
    let was = reserved::as_others(key, || learn(key, whom, 0));
    if let Some((object, true)) = object.zip(was) {
        heard(object, whom, Way::Back);
    }
    if was.is_none() {
        count(&LOSES_GONE);
    }
    // Behind this record nobody knows it, and what is not here is not known: so that alone is no difference.
    let word = 4 + u64::from(was != Some(false));
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, whom, word, 0), Relaxed);
}

/// Keep what tells how this PC could know the thing `key` before the record that is done now.
fn name_early(key: u64, whom: u64) {
    if let Some(object) = leave::here(key) {
        EARLY.add(key, whom, runtime(object));
    }
}

/// Count what came of a record.
fn count_done(was: Option<bool>) {
    match was {
        Some(true) => count(&KNOWN),
        Some(false) => {}
        None => count(&MISSING),
    }
}

/// X4's setter lets `whom` know the object `key` (`on` 1), or no longer (0); whether it was known to them, or to the player
/// when all are meant. None: the object or the faction is not here.
fn learn(key: u64, whom: u64, on: u8) -> Option<bool> {
    let object = leave::here(key)?;
    if whom == ALL {
        let was = knows(object, players());
        of_class::<LearnAllFn>(object, SET_KNOWN_TO_ALL)?(object, on);
        return Some(was);
    }
    let faction = named(whom)?;
    let was = knows(object, faction);
    of_class::<LearnFn>(object, SET_KNOWN)?(object, faction, on);
    Some(was)
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_kn_told", &TOLD),
        ("sown_kn_again", &AGAIN),
        ("sown_kn_left", &LEFT),
        ("sown_kn_strangers", &STRANGERS),
        ("sown_kn_unsent", &UNSENT),
        ("sown_kn_thread", &OTHER_THREAD),
        ("sown_kn_radar", &RADAR),
        ("sown_kn_done", &DONE),
        ("sown_kn_known", &KNOWN),
        ("sown_kn_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_kn_sum", SUM.load(Relaxed));
}

/// So many of the things that wait in `STRANGE` stand in the row.
const SHOWN: usize = 4;

/// What waits in `STRANGE`: how many, and of the first ones the key (0: none), the class and where it lies: `h` in a sector
/// of this PC, `x` in another PC's, `e` in one of everybody's, `n` in none. What waits for long is told by no turn.
fn show_strange(row: &mut Row<'_>) {
    row.u64("sown_kn_waiting", STRANGE.count.load(Relaxed) as u64);
    let first = (0..SHOWN).map_while(|place| STRANGE.at(place));
    let found = first.filter_map(|[runtime, _]| Some((runtime, registry::find(runtime).map(Address::of)?)));
    for (i, (runtime, object)) in found.enumerate() {
        if i == 0 {
            row.key("sown_kn_strange");
        } else {
            row.append_char(b'+');
        }
        let lies = local::sector_of(object.value()).map(|_| decides(local::sector_key(object.value())));
        let lies = match lies {
            Some(Decides::Here) => b'h',
            Some(Decides::Elsewhere) => b'x',
            Some(Decides::Everyone) => b'e',
            None => b'n',
        };
        row.append_hex_u64(leave::key_by_all(runtime).unwrap_or(0)).append_char(b':');
        row.append_hex_u64(class_of(object)).append_char(b':').append_char(lies);
    }
}

/// The part of the `PERF_HANDS` row. Only when there is one: `sown_kn_missed`, `key:class@step`, `sown_kn_strange`,
/// `key:class:where` (`show_strange`), and `sown_kn_early` and `sown_kn_lost_first` (`Named`).
pub(super) fn more_fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_kn_named", &NAMED),
        ("sown_kn_unnamed", &UNNAMED),
        ("sown_kn_by_key", &BY_KEY),
        ("sown_kn_late", &LATE),
        ("sown_kn_anew", &ANEW),
        ("sown_kn_passes", &PASSES),
        ("sown_kn_pass_max", &PASS_US),
        ("sown_kn_lost", &LOST),
        ("sown_kn_loses_told", &LOSES_TOLD),
        ("sown_kn_loses_left", &LOSES_LEFT),
        ("sown_kn_loses_done", &LOSES_DONE),
        ("sown_kn_loses_gone", &LOSES_GONE),
        ("sown_kn_sooner", &SOONER),
        ("sown_kn_late_work", &LATE_WORK),
        ("sown_kn_rocks", &ROCKS),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.u64("sown_kn_by_radar", WAYS[Way::Radar as usize - 1].0.load(Relaxed));
    row.key("sown_kn_ways");
    for (i, (count, sum)) in WAYS.iter().enumerate() {
        if i > 0 {
            row.append_char(b'/');
        }
        row.append_u64(count.load(Relaxed)).append_char(b':').append_hex_u64(sum.load(Relaxed) & 0xffff_ffff);
    }
    show_strange(row);
    let [missed, class, tick] = MISSED.get();
    if missed != 0 {
        row.key("sown_kn_missed").append_hex_u64(missed).append_char(b':').append_hex_u64(class);
        row.append_char(b'@').append_u64(tick);
    }
    EARLY.show(row, "sown_kn_early");
    AGAIN_FOUND.show(row, "sown_kn_lost_first");
}
