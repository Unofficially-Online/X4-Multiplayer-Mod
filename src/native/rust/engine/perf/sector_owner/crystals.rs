//! A CRYSTAL THAT A PLAYER HAS MINED, AND THOSE X4 CHANGES BEHIND IT. Which crystal a rock gets comes from the rock's name, so
//! every PC hangs the same one, whenever it makes the rock (`strewn`). But one that is mined goes on the PCs alone that have
//! it: a PC that makes the rock later hangs it anew, and a player who comes there finds, and mines, what is no longer there on
//! the others. And X4 has a rule of its own (0x73f3e0, READING): a rare crystal, one of the kinds with a cooldown (one or two
//! minutes, it stands in the crystal), is not to be followed at once by the next. When one is mined, and no such time runs,
//! every other rare one in the sector that lies more than `NEAR` from the camera becomes a common one. Each one mined begins the
//! time anew, and until it is over X4 rolls common ones alone. It rolls with the word of that moment, for the rocks this PC
//! happens to have, and keeps the time in its one player's object, for the sector that player is in, whoever mined it.
//!
//! So here it goes by the sector the crystal was in, and by a word made of the rock's name. X4 always rolls as if no time ran
//! (`as_rolled`), and what became of a rock's crystal since is told (`records::CRYSTAL`): it is GONE, CHANGED, or STAYS, a rare
//! one that was near a player when the others were changed; and until when the sector's time runs. EVERY PC KEEPS THE LAST WORD
//! OF A ROCK (`Kept`) by its name. In the record's step the rock's crystal becomes what that says where the rock is, and a rock
//! that is made later gets it so (`hung`). Whoever works the sector out tells it; where all do, all tell it, for one may lack
//! that crystal still (a rock gets it when it has a body), and the second word changes nothing. When a rock is no longer in the
//! world of a PC, back in its field or dug away, that PC says it is as X4 rolls it from there on (`Kept::left`), as in X4: a mined
//! crystal comes back when nobody saw the rock for a while. But A PC THAT STILL HAS THE ROCK SAYS THE LAST WORD AGAIN (`STILL`), for
//! which rocks are in the world is each PC's own, and the crystal would come back before the eyes of whoever mined it. So a word is
//! forgotten with the last PC that lets go of the rock. Said again, it comes later than what others may have said meanwhile, so it
//! has a mark (`AGAIN`) and counts for a rock of which nothing is said by then.
//!
//! A ROCK THAT A SHIP HAS TAKEN ABOARD HAS NO CRYSTAL (row 437). A miner takes a small rock at once, on the PC alone that works the
//! sector out, and on a rock that is aboard X4 finds no place for a crystal (`strewn`): that PC had none, and the others, for whom
//! the rock lay in space still, had one, which the miner had with it on them alone from the next opening on. MEASURED in tele-0586
//! (small rocks of 2,106 and 5,416, the crystal on the other PC in 2,125 and 5,431). So whoever works the sector out says GONE when a
//! rock is aboard, whether it was to get one still or had one (`WATCHED`, looked at every `LOOKS_EVERY` steps).
//!
//! A ROCK THAT IS USED UP TAKES ITS CRYSTAL WITH IT. A heavy gun breaks the whole rock with one shot. Its end is told and done on
//! every PC (`mined`), but where its player was elsewhere a PC had put the rock back into its own field, and the field still says it
//! is there. MEASURED (row 455, pieces-0583 and pieces-0591): player 1 broke ffffff6df3380120 in 1,361, player 2 came, his PC made
//! it anew in 2,978 with its crystal, and as the owner's PC asks for each rock another PC has alone it was back there as well in
//! 3,134, before the eyes of whoever broke it. So whoever works the sector out says USED_UP of such a rock while a player is in its
//! sector, and no PC makes it out of its field any more (`strewn`, `sown_ro_used_up`). When no player is left there he says RENEWED,
//! and it is again as its field says. A record that brings the rock takes the word off, too (`is_brought`): X4 let a miner of the
//! owner's have the next one there. Nothing said of a crystal counts for a rock that is used up.
//!
//! WHOEVER JOINS gets these words with all others
//! (`joiners::word`). In no save: whoever loads one begins without them, all PCs the same one in one step. X4 saves a crystal where
//! its rock hangs on a ship and no other, so all have that one behind it, or none has it.
//!
//! In `PERF_NOW`, the same on every PC: `sown_kr_told`, words that changed something, `sown_kr_sum`, made of them, and of these
//! `sown_kr_gone`, `_changed`, `_stays`, `_used_up` and `_back` (as rolled again, or renewed). Each PC's own: `sown_kr_made`,
//! crystals that were otherwise here and were put right; above 0 this was needed and stands. `sown_kr_passes`: rare ones mined
//! here. `sown_kr_away`: crystals that ended here in a sector of another PC, as its record said, and whose word that PC tells.
//! `sown_kr_aboard`: rocks aboard a ship whose crystal this PC said is gone; `sown_kr_still`: words it said again, for it has
//! the rock still; above 0 each was needed. Goal 0: `sown_kr_lost`, words that could not be told; `sown_kr_full`, no room for a
//! word or a crystal; `sown_kr_aside`, crystals that ended on another thread, as X4 does it. Not covered: a rock without a name
//! (a field that turns none of its rocks), and one made within the few steps in which the time of its sector ends.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, crystal};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Set, Site, Stub};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry};

use super::ahead::now as time_now;
use super::events::count;
use super::records::{self, Numbers};
use super::{
    Decides, built, decides, is_shared, last_word, launched, leave, local, pilot, region_things, scans,
    share, strewn, travel,
};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::determinism::creation::world_created;

/// X4's end of a crystal: it, what ends, when, why, and four more that go on to the end of any other thing.
type EndsFn = extern "C" fn(Address, Address, f64, u32, Address, u64, u64, u8);
/// X4 changes the rare ones that are far: its player, and how long no other rare one is to come.
type PassFn = extern "C" fn(Address, f64);
/// X4 changes one: its list of crystals, and the crystal.
type ChangesFn = extern "C" fn(Address, Address);

/// Where `EndsFn` stands (9.00).
const ENDS: u32 = 0x36_fed0;
/// `mov [rsp+8], rbx`: what it begins with.
const ENDS_HEAD: [u8; 5] = [0x48, 0x89, 0x5c, 0x24, 0x08];
/// Where `PassFn` stands.
const PASS: u32 = 0x73_f3e0;
/// Where `ChangesFn` stands,
const CHANGES: u32 = 0x90_82c0;
/// and `test rdx, rdx; je`: what it begins with.
const CHANGES_HEAD: [u8; 5] = [0x48, 0x85, 0xd2, 0x0f, 0x84];
/// Our places in X4: the beginning of the first, and its call of the second.
static FACTS: [facts::Site; 2] = [
    facts::Site::new(ENDS, &ENDS_HEAD, None, 0, SiteKind::Entry, 0),
    facts::Site::new(0x36_ff76, &[], None, PASS, SiteKind::Call, 0),
];
/// See `FACTS`.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// The page with the way to `ends`, and `BACK` behind its begin X4's own.
static PAGE: Cell<Option<CodePage<4096>>> = Cell::new(None);
/// See `PAGE`.
const BACK: u32 = 64;
/// The way to `passes`.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// X4's own end of a crystal.
static X4S_ENDS: Cell<Option<EndsFn>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The places are ours.
const OURS: u32 = 1;
/// They could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// In X4's player: until when it rolls common crystals alone.
const RUNS_UNTIL: usize = 0x8_a700;
/// In a crystal: how long none like it is to follow. A common one has `COMMON` there, or less.
const COOLDOWN: usize = 0x2e0;
/// See `COOLDOWN`.
const COMMON: f64 = -0.9999;
/// The square of how far a rare one is from a player that X4 leaves as it is: three kilometres.
pub(super) const NEAR: f64 = 9.0e6;
/// Why X4 ends a thing when nobody is near any longer: a crystal lets nothing fall then, and no time begins.
const NOBODY_NEAR: u32 = 0xd;
/// A thing whose end is on its way. X4's end of a thing is an event: until that comes the thing is as it was, and would count
/// for the rock's crystal still. X4 marks one so itself right before it asks for the end with this reason (0x3d8240).
const DYING: u8 = 1;
/// With these reasons a crystal ends so (0x36ffc4), a bit for each.
const QUIET: u32 = 1 << 1 | 1 << 3 | 1 << 4 | 1 << NOBODY_NEAR | 0b1_1111 << 0x10;
/// The random word's domain for what a crystal is changed into, "X4LSCRYC",
const CHANGE: u64 = 0x5834_4c53_4352_5943;
/// and that of `SUM`, "X4LSCRYS".
const DOMAIN: u64 = 0x5834_4c53_4352_5953;

/// What became of a rock's crystal: nothing, it is as X4 rolled it;
pub(super) const AS_ROLLED: u64 = 0;
/// it is mined;
pub(super) const GONE: u64 = 1;
/// it was a rare one and is a common one now;
pub(super) const CHANGED: u64 = 2;
/// it is a rare one and was near a player when the others were changed. More than that is said of a sector: the game time until
/// which its cooldown runs, as bits.
pub(super) const STAYS: u64 = 3;
/// The rock itself is used up.
pub(super) const USED_UP: u64 = 4;
/// What is said to take `USED_UP` off, and nothing else does but the rock itself: it is as X4 rolled it. Never kept.
pub(super) const RENEWED: u64 = 5;
/// The mark on what is said of a rock once more (`STILL`).
pub(super) const AGAIN: u64 = 1 << 8;
/// Rocks in one record.
pub(super) const IN_ONE: usize = records::NUMBERS - 2;
/// Rocks and sectors whose last word is kept, at most.
const ROOM: usize = 1 << 11;
/// Every so many steps a PC looks which of those rocks it has no longer.
const LOOKS_EVERY: u64 = 20;
/// Words that make one of them, for whoever joins.
pub(super) const WORDS: usize = 3;

/// The last word of `N` rocks and sectors.
pub(super) struct Kept<const N: usize> {
    /// Each with its name, its sector and what was said last; the name 0: a free place.
    all: [Cell<[u64; WORDS]>; N],
    /// The rock was in this PC's world since that word stands there: each PC's own.
    seen: [Cell<bool>; N],
    /// All places in use are among the first ones, so many.
    used: AtomicUsize,
}

impl<const N: usize> Kept<N> {
    /// Nothing is said.
    pub(super) const fn new() -> Self {
        Self {
            all: [const { Cell::new([0; WORDS]) }; N],
            seen: [const { Cell::new(false) }; N],
            used: AtomicUsize::new(0),
        }
    }

    /// The places among which all words are.
    fn places(&self) -> &[Cell<[u64; WORDS]>] {
        &self.all[..self.used.load(Relaxed).min(N)]
    }

    /// The sector and the last word of what has the name `name`; None: nothing was said, or it is as X4 rolled it.
    pub(super) fn of(&self, name: u64) -> Option<(u64, u64)> {
        let own = self.places().iter().map(Cell::get).find(|own| own[0] == name && name != 0);
        own.map(|[_, sector, said]| (sector, said))
    }

    /// `said` is the last word of what has the name `name`. True: there was no room, and another one's is forgotten, the same
    /// on every PC, for all of them hear all words in one order.
    pub(super) fn notes(&self, name: u64, sector: u64, said: u64) -> bool {
        let has = |wanted: u64| self.places().iter().position(|own| own.get()[0] == wanted);
        if let Some(at) = has(name) {
            self.all[at].set(if said == AS_ROLLED { [0; WORDS] } else { [name, sector, said] });
            return false;
        }
        if said == AS_ROLLED {
            return false;
        }
        let used = self.used.load(Relaxed);
        let is_full = used >= N && has(0).is_none();
        let at = has(0).unwrap_or(if is_full { lockstep::mix(name) as usize % N } else { used });
        self.all[at].set([name, sector, said]);
        self.seen[at].set(false);
        self.used.fetch_max(at + 1, Relaxed);
        is_full
    }

    /// `is_here` says which rocks are in this PC's world now; those that were, and are no longer, with their sectors to `left`,
    /// once.
    pub(super) fn left(&self, is_here: impl Fn(u64) -> bool, mut left: impl FnMut(u64, u64)) {
        for (own, seen) in self.places().iter().zip(&self.seen) {
            let [name, sector, said] = own.get();
            if name == 0 || name == sector || said == USED_UP {
                continue;
            }
            let (was_here, is_here) = (seen.get(), is_here(name));
            seen.set(is_here);
            if was_here && !is_here {
                left(name, sector);
            }
        }
    }

    /// The rocks that are used up, each with its sector.
    pub(super) fn used_up(&self) -> impl Iterator<Item = (u64, u64)> {
        let all = self.places().iter().map(Cell::get);
        all.filter(|&[name, sector, said]| name != sector && said == USED_UP)
            .map(|[name, sector, _]| (name, sector))
    }

    /// The rock with the name `name` was in this PC's world just now, or a moment ago.
    pub(super) fn saw(&self, name: u64) {
        let all = self.places().iter().zip(&self.seen);
        all.filter(|(own, _)| own.get()[0] == name).for_each(|(_, seen)| seen.set(true));
    }

    /// So many words there are for whoever joins.
    pub(super) fn words(&self) -> usize {
        self.places().len() * WORDS
    }

    /// The one at the place `at`.
    pub(super) fn word(&self, at: usize) -> Option<u64> {
        self.places().get(at / WORDS).map(|own| own.get()[at % WORDS])
    }

    /// On the PC that joins: the one at the place `at` is `word`. None: there is no such place.
    pub(super) fn takes(&self, at: usize, word: u64) -> Option<()> {
        let own = self.all.get(at / WORDS)?;
        let mut words = own.get();
        words[at % WORDS] = word;
        own.set(words);
        self.used.fetch_max(at / WORDS + 1, Relaxed);
        Some(())
    }

    /// Nothing is said any longer.
    pub(super) fn clear(&self) {
        self.places().iter().for_each(|own| own.set([0; WORDS]));
        self.seen.iter().for_each(|own| own.set(false));
        self.used.store(0, Relaxed);
    }
}

/// What is to be done with a rock's crystal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Deed {
    /// It is as it should be.
    Nothing,
    /// It ends, as if nobody were near.
    Ends,
    /// It becomes a common one.
    Changes,
}

/// Of a rock `said` is said; `has`: whether its crystal is a rare one, None: it has none here.
pub(super) fn deed(said: u64, has: Option<bool>) -> Deed {
    match (said, has) {
        (GONE, Some(_)) => Deed::Ends,
        (CHANGED, Some(true)) => Deed::Changes,
        _ => Deed::Nothing,
    }
}

/// A record says `told` of what has the name `name`: into `kept` with it. What was said before, what is said now, and whether there
/// was no room (`Kept::notes`). None: nothing changes, for that is said already, or it is said once more and somebody said something
/// since. The same on every PC.
pub(super) fn takes_in<const N: usize>(
    kept: &Kept<N>,
    name: u64,
    sector: u64,
    told: u64,
) -> Option<(u64, u64, bool)> {
    let is_rock = name != sector;
    let is_again = is_rock && told & AGAIN != 0;
    let was = kept.of(name).map_or(AS_ROLLED, |(_, was)| was);
    if is_rock && (was == USED_UP) != (told == RENEWED) {
        return None; // it is used up, and that stands; or it is renewed already
    }
    let said = match told {
        RENEWED if is_rock => AS_ROLLED,
        _ if is_again => told & !AGAIN,
        _ => told,
    };
    // Where all work a sector out, all tell it.
    let is_new = was != said && !(is_again && was != AS_ROLLED);
    is_new.then(|| (was, said, kept.notes(name, sector, said)))
}

/// Rocks that go into one record: all of one sector, and one thing is said of them.
#[derive(Default)]
pub(super) struct Together {
    /// The key of their sector,
    sector: u64,
    /// what is said,
    said: u64,
    /// and their names, as many as `held`.
    names: [u64; IN_ONE],
    /// See `names`.
    held: usize,
}

impl Together {
    /// One more: its name, its sector and what is said of it. Those before it go to `tell` first when it does not fit to them.
    pub(super) fn add(
        &mut self,
        [name, sector, said]: [u64; WORDS],
        tell: &mut impl FnMut(u64, u64, &[u64]),
    ) {
        if self.held == IN_ONE || (self.sector, self.said) != (sector, said) {
            self.go(tell);
        }
        (self.sector, self.said) = (sector, said);
        self.names[self.held] = name;
        self.held += 1;
    }

    /// All that are left go to `tell`.
    pub(super) fn go(&mut self, tell: &mut impl FnMut(u64, u64, &[u64])) {
        if self.held != 0 {
            tell(self.sector, self.said, &self.names[..self.held]);
            self.held = 0;
        }
    }
}

/// The time that ends at `until`, as bits, still runs at the time `now`.
pub(super) fn runs(until: u64, now: f64) -> bool {
    f64::from_bits(until) >= now
}

/// A rock at `rock` is near one of `players`.
pub(super) fn is_near(rock: [f32; 3], players: impl IntoIterator<Item = [f32; 3]>) -> bool {
    players.into_iter().any(|player| share::distance(rock, player) <= NEAR)
}

/// The last word of each rock and sector: the same on every PC.
pub(super) static KEPT: Kept<ROOM> = Kept::new();

/// A crystal that ended in the step running now.
#[derive(Clone, Copy)]
struct Mined {
    /// The key of its sector,
    sector: u64,
    /// the key of its rock, 0: it has none,
    rock: u64,
    /// and until when no rare one is to follow, as bits; 0: it was a common one.
    until: u64,
}

/// Those, looked at behind the step (`behind`): what runs now may be a record that every PC does, or stand in the midst of a
/// list.
static MINED: [Cell<Mined>; 64] = [const { Cell::new(Mined { sector: 0, rock: 0, until: 0 }) }; 64];
/// How many.
static MINED_COUNT: AtomicUsize = AtomicUsize::new(0);
/// X4 is at the end of a crystal, and `UNTIL` is for `passes` to say.
static IS_ENDING: AtomicBool = AtomicBool::new(false);
/// See `Mined`.
static UNTIL: AtomicU64 = AtomicU64::new(0);
/// The last sector whose time this PC told, and until when that runs: the word may be on its way.
static TOLD_LAST: Cell<(u64, u64)> = Cell::new((0, 0));
/// Rocks with a rare crystal that a pass found, and whether each is near a player.
static FOUND: [Cell<(u64, bool)>; 1024] = [const { Cell::new((0, false)) }; 1024];

/// Rocks that have a crystal here: their runtime IDs and names.
static WATCHED: [Cell<(u64, u64)>; ROOM] = [const { Cell::new((0, 0)) }; ROOM];
/// How many.
static WATCHED_COUNT: AtomicUsize = AtomicUsize::new(0);
/// Rocks this PC has still, which another one has no longer: their names, sectors and last words, to be said again behind the step.
static STILL: [Cell<[u64; WORDS]>; ROOM] = [const { Cell::new([0; WORDS]) }; ROOM];
/// How many.
static STILL_COUNT: AtomicUsize = AtomicUsize::new(0);

/// `sown_kr_aboard`,
static ABOARD: AtomicU64 = AtomicU64::new(0);
/// `sown_kr_still`,
static SAID_AGAIN: AtomicU64 = AtomicU64::new(0);
/// `sown_kr_told`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_kr_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_kr_back`, `_gone`, `_changed`, `_stays` and `_used_up`, by what is said,
static SAID: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// `sown_kr_made`,
static MADE: AtomicU64 = AtomicU64::new(0);
/// `sown_kr_passes`,
static PASSES: AtomicU64 = AtomicU64::new(0);
/// `sown_kr_away`,
static AWAY: AtomicU64 = AtomicU64::new(0);
/// `sown_kr_lost`,
static LOST: AtomicU64 = AtomicU64::new(0);
/// `sown_kr_full`,
static FULL: AtomicU64 = AtomicU64::new(0);
/// and `sown_kr_aside`: see the head of this file.
static ASIDE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&TOLD, &SUM, &MADE, &PASSES, &AWAY, &LOST, &FULL, &ASIDE, &UNTIL, &ABOARD, &SAID_AGAIN];
    all.into_iter().chain(&SAID).for_each(|own| own.store(0, Relaxed));
    KEPT.clear();
    [&MINED_COUNT, &WATCHED_COUNT, &STILL_COUNT].into_iter().for_each(|own| own.store(0, Relaxed));
    IS_ENDING.store(false, Relaxed);
    TOLD_LAST.set((0, 0));
}

/// X4 is to work out what is asked for here in a game whose sectors have owners.
fn is_ours() -> bool {
    super::requested() && gate::boot_phase() == 3
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// `own` is a live crystal.
pub(super) fn is_one(own: Address) -> bool {
    own.load_plain::<usize>() == image::address(crystal::global::VTABLE.rva).value()
        && own.offset(component::LIFECYCLE).load_plain::<u8>() == 0
}

/// The live `own` is a crystal each PC hangs by the name of its rock, as soon as that has a body there (`strewn`): one PC may have it
/// some time before the others. Not on a rock a ship has aboard: nobody hangs one there any more.
pub(super) fn hangs_by_name(own: Address) -> bool {
    let is_crystal = own.load_plain::<usize>() == image::address(crystal::global::VTABLE.rva).value();
    let rock = || own.offset(component::PARENT.offset).load_plain::<Address>();
    let is_by_name = || leave::key_by_all(runtime_of(own)).is_some_and(world_created::is_by_place);
    is_crystal && !rock().is_null() && is_by_name() && !is_aboard(rock())
}

/// The live crystal on the live `rock`.
pub(super) fn on(rock: Address) -> Option<Address> {
    built::children(rock).find(|&own| is_one(own))
}

/// The live `crystal` is a rare one.
fn is_rare(crystal: Address) -> bool {
    crystal.offset(COOLDOWN).load_plain::<f64>() > COMMON
}

/// `run`, in which X4 rolls for crystals, does so as if no cooldown ran: which one a rock gets hangs on its name alone.
pub(super) fn as_rolled<R: Default>(run: impl FnOnce() -> R) -> R {
    let player = scans::x4s_player();
    if player.is_null() {
        return run();
    }
    let until = player.offset(RUNS_UNTIL);
    let before = until.load_plain::<u64>();
    until.store_plain::<u64>((-1.0f64).to_bits());
    guard::finally(run, || until.store_plain::<u64>(before))
}

/// X4 ends the `crystal`, for `what` ends: itself, or its rock.
#[expect(clippy::too_many_arguments, reason = "X4's own")]
extern "C" fn ends(
    crystal: Address,
    what: Address,
    time: f64,
    why: u32,
    who: Address,
    more: u64,
    still_more: u64,
    last: u8,
) {
    let Some(x4s) = X4S_ENDS.get() else { return }; // never: it is there before our place is
    let x4s = || x4s(crystal, what, time, why, who, more, still_more, last);
    let is_quiet = why < u32::BITS && QUIET >> why & 1 != 0;
    if crystal.value() != what.value() || is_quiet || !is_ours() {
        return x4s();
    }
    if !gate::on_frame_thread() {
        count(&ASIDE);
        return x4s();
    }
    let rock = crystal.offset(component::PARENT.offset).load_plain::<Address>();
    let name = Some(rock).filter(|own| !own.is_null()).map(runtime_of).and_then(leave::key_by_all);
    let sector = local::sector_key(crystal.value());
    UNTIL.store(0, Relaxed);
    IS_ENDING.store(true, Relaxed);
    guard::finally(x4s, || IS_ENDING.store(false, Relaxed));
    let mined = Mined { sector, rock: name.unwrap_or(0), until: UNTIL.load(Relaxed) };
    match MINED.get(MINED_COUNT.load(Relaxed)) {
        Some(free) => {
            free.set(mined);
            MINED_COUNT.fetch_add(1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// X4 is to change the rare ones that are far, and none is to follow for so many `seconds`: that is done behind the step.
extern "C" fn passes(player: Address, seconds: f64) {
    if !gate::on_frame_thread() || !IS_ENDING.load(Relaxed) {
        return image::address(PASS).as_c_fn::<PassFn>().expect("crystals: X4's own function")(
            player, seconds,
        );
    }
    if let Some(now) = time_now() {
        UNTIL.store((now + seconds).to_bits(), Relaxed);
    }
}

/// The rock with the name `name` is in this PC's world.
fn is_here(name: u64) -> bool {
    leave::here(name).is_some_and(strewn::lies)
}

/// A ship has the live `rock` aboard.
pub(super) fn is_aboard(rock: Address) -> bool {
    let holder = rock.offset(component::PARENT.offset).load_plain::<Address>();
    !holder.is_null() && pilot::is_ship(holder)
}

/// A ship has the rock with the name `name` aboard, in the sector with the key `sector`: it has no crystal from now on. Whoever
/// works the sector out says so.
pub(super) fn has_none(sector: u64, name: u64) {
    if sector != 0 && decides(sector) != Decides::Elsewhere {
        count(&ABOARD);
        tells(sector, GONE, &[name]);
    }
}

/// A player is in the sector with the key `sector`.
fn has_player(sector: u64) -> bool {
    let mut seats = [(0, 0); PLAYERS_MAX];
    view_points::player_sectors(&mut seats).iter().any(|&(_, own)| own == sector)
}

/// Whoever works the sector with the key `sector` out has just told the end of the rock with the name `name`, one that scripts hear
/// of: no field is to bring it back before the eyes of a player.
pub(super) fn is_used(sector: u64, name: u64) {
    if world_created::is_by_place(name) && has_player(sector) {
        tells(sector, USED_UP, &[name]);
    }
}

/// The rock with the name `name` is used up: no PC makes it out of its field.
pub(super) fn is_used_up(name: u64) -> bool {
    KEPT.of(name).is_some_and(|(sector, said)| name != sector && said == USED_UP)
}

/// Every PC, in the step of a record that brings the rock with the name `name`: it is there again, whatever was said.
pub(super) fn is_brought(name: u64) {
    if let Some((sector, _)) = KEPT.of(name).filter(|_| is_used_up(name)) {
        hears(name, sector, RENEWED);
    }
}

/// Where no player is left the rocks that were used up are renewed.
fn renews() {
    let mut together = Together::default();
    for (name, sector) in KEPT.used_up() {
        if decides(sector) != Decides::Elsewhere && !has_player(sector) {
            together.add([name, sector, RENEWED], &mut tells);
        }
    }
    together.go(&mut tells);
}

/// `rock`, a runtime ID and a name, has its crystal here now: a ship may take it aboard.
pub(super) fn watches(rock: (u64, u64)) {
    let many = WATCHED_COUNT.load(Relaxed);
    if WATCHED[..many].iter().any(|own| own.get() == rock) {
        return;
    }
    match WATCHED.get(many) {
        Some(free) => {
            free.set(rock);
            WATCHED_COUNT.store(many + 1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// Another PC's player is in the sector with the key `sector`.
pub(super) fn has_another_player(sector: u64) -> bool {
    let mut seats = [(0, 0); PLAYERS_MAX];
    let own = view_points::local_slot_now();
    view_points::player_sectors(&mut seats).iter().any(|&(slot, there)| there == sector && slot != own)
}

/// Tests only (`last_word::crystals_to_go`): crystals of this PC's own sectors end here alone, where another player has come.
fn ends_by_test() {
    if last_word::crystals_to_go() == 0 {
        return;
    }
    for (runtime, _) in WATCHED[..WATCHED_COUNT.load(Relaxed)].iter().map(Cell::get) {
        let Some(rock) = registry::find(runtime).map(Address::of).filter(|&own| strewn::lies(own)) else {
            continue;
        };
        let sector = local::sector_key(rock.value());
        let crystal = on(rock).filter(|&own| hangs_by_name(own));
        let Some(crystal) =
            crystal.filter(|_| decides(sector) == Decides::Here && has_another_player(sector))
        else {
            continue;
        };
        crystal.offset(component::LIFECYCLE).store_plain::<u8>(DYING);
        quietly(|| leave::ends(crystal, NOBODY_NEAR));
        last_word::went(true);
        if last_word::crystals_to_go() == 0 {
            return;
        }
    }
}

/// Which of those a ship has aboard by now. One that is no longer here, or has lost its crystal, is watched no longer.
fn looks_for_ships() {
    let mut left = 0;
    for at in 0..WATCHED_COUNT.load(Relaxed) {
        let (runtime, name) = WATCHED[at].get();
        let rock = registry::find(runtime).map(Address::of).filter(|&own| strewn::lies(own));
        let Some(rock) = rock.filter(|&own| on(own).is_some()) else { continue };
        if is_aboard(rock) {
            has_none(local::sector_key(rock.value()), name);
        }
        // Until the word is here, and where another PC says it, the rock stays among them.
        WATCHED[left].set((runtime, name));
        left += 1;
    }
    WATCHED_COUNT.store(left, Relaxed);
}

/// Behind step `tick`, on the frame thread: what was mined in it is told by whoever works its sector out, and which rocks have
/// left.
pub(super) fn behind(tick: u64) {
    if tick.is_multiple_of(LOOKS_EVERY) {
        let mut together = Together::default();
        KEPT.left(is_here, |name, sector| together.add([name, sector, AS_ROLLED], &mut tells));
        together.go(&mut tells);
        renews();
        looks_for_ships();
        ends_by_test();
    }
    let many = STILL_COUNT.swap(0, Relaxed);
    let mut together = Together::default();
    for [name, sector, said] in STILL[..many].iter().map(Cell::get) {
        count(&SAID_AGAIN);
        together.add([name, sector, said | AGAIN], &mut tells);
    }
    together.go(&mut tells);
    let many = MINED_COUNT.swap(0, Relaxed);
    for own in &MINED[..many] {
        let own = own.get();
        if own.sector == 0 || decides(own.sector) == Decides::Elsewhere {
            AWAY.fetch_add((own.sector != 0).into(), Relaxed);
            continue; // its owner tells it
        }
        if own.rock != 0 {
            tells(own.sector, GONE, &[own.rock]);
        }
        if own.until != 0 {
            count(&PASSES);
            changes_all(own);
        }
    }
}

/// A rare one was mined: the time of its sector begins anew, and if none ran the others there that are far from all players
/// become common ones.
fn changes_all(mined: Mined) {
    let Mined { sector, rock, until } = mined;
    let Some((now, place)) = time_now().zip(leave::here(sector)) else { return };
    let (last_sector, last_until) = TOLD_LAST.get();
    let is_told = last_sector == sector && runs(last_until, now);
    let has_run = is_told || KEPT.of(sector).is_some_and(|(_, until)| runs(until, now));
    TOLD_LAST.set((sector, until));
    tells(sector, until, &[sector]); // each rare one prolongs it
    if has_run {
        return;
    }
    let mut seats = [(0, 0); PLAYERS_MAX];
    let mut players = [None; PLAYERS_MAX];
    let there = view_points::player_sectors(&mut seats).iter().filter(|&&(_, own)| own == sector);
    for (to, &(slot, _)) in players.iter_mut().zip(there) {
        *to = view_points::player_ship(slot).and_then(|ship| share::place_in(Address::of(ship), place));
    }
    let mut many = 0;
    travel::each_in(sector, |own| {
        if !region_things::is_rock(own) || !on(own).is_some_and(is_rare) {
            return;
        }
        let Some(name) = leave::key_by_all(runtime_of(own)).filter(|&name| name != rock) else { return };
        let is_near = share::place_in(own, place).is_none_or(|at| is_near(at, players.into_iter().flatten()));
        match FOUND.get(many) {
            Some(free) => {
                free.set((name, is_near));
                many += 1;
            }
            None => count(&FULL),
        }
    });
    for (said, near) in [(CHANGED, false), (STAYS, true)] {
        let mut together = Together::default();
        for (name, _) in FOUND[..many].iter().map(Cell::get).filter(|&(_, is_near)| is_near == near) {
            together.add([name, sector, said], &mut tells);
        }
        together.go(&mut tells);
    }
}

/// `said` is to be the last word of the rocks `names` of the sector with the key `sector`, or of the sector itself: `IN_ONE` at
/// most. Before any sector has an owner every PC does it at once, in the same step.
fn tells(sector: u64, said: u64, names: &[u64]) {
    let mut numbers = [0; records::NUMBERS];
    [numbers[0], numbers[1]] = [sector, said];
    numbers[2..].iter_mut().zip(names).for_each(|(to, &name)| *to = name);
    if !is_shared() {
        go(0, records::CRYSTAL, &numbers);
    } else if !records::tell(records::CRYSTAL, &numbers) {
        count(&LOST);
    }
}

/// Do a record of the PC of `slot`: every PC in the same step.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let [sector, said, names @ ..] = numbers;
    let is_own = !is_shared() || slot == view_points::local_slot_now();
    for &name in names.iter().filter(|&&name| name != 0) {
        hears(name, *sector, *said);
        if is_own {
            KEPT.saw(name); // it was here when this PC told it, and may have left since
        }
    }
}

/// A record says `told` of what has the name `name`.
fn hears(name: u64, sector: u64, told: u64) {
    let Some((was, said, is_full)) = takes_in(&KEPT, name, sector, told) else { return };
    FULL.fetch_add(is_full.into(), Relaxed);
    count(&TOLD);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), name, said, 0, 0), Relaxed);
    let Some(counter) = SAID.get(said as usize) else { return };
    count(counter);
    if was == USED_UP {
        return; // its crystal comes with it
    }
    if said != AS_ROLLED || !is_here(name) {
        return puts_right(name, said);
    }
    match STILL.get(STILL_COUNT.load(Relaxed)) {
        Some(free) => {
            free.set([name, sector, was]);
            STILL_COUNT.fetch_add(1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// The crystal of the rock with the name `name` becomes what is `said` of it, where that rock is.
fn puts_right(name: u64, said: u64) {
    let Some(rock) = leave::here(name).filter(|&own| strewn::lies(own) && region_things::is_rock(own)) else {
        return;
    };
    let crystal = on(rock);
    let deed = deed(said, crystal.map(is_rare));
    if deed == Deed::Nothing {
        return;
    }
    if let Some(crystal) = crystal {
        crystal.offset(component::LIFECYCLE).store_plain::<u8>(DYING);
        quietly(|| match deed {
            Deed::Changes => {
                let word = lockstep::seed(CHANGE, 0, name, 0, 0, 0);
                let changes = image::address(CHANGES).as_c_fn::<ChangesFn>();
                let changes = changes.expect("crystals: X4's own function");
                strewn::as_rock(0, || launched::drawn(word, || changes(strewn::list(), crystal)));
            }
            _ => leave::ends(crystal, NOBODY_NEAR),
        });
    }
    count(&MADE);
}

/// Some PC lacks the live `crystal`, whose rock all have, and the owner of its sector lets it go (`last_word`): it ends here at once, and no
/// PC hangs it from then on, as if it were mined. False: its rock has no name.
pub(super) fn ends_alone(crystal: Address) -> bool {
    let rock = crystal.offset(component::PARENT.offset).load_plain::<Address>();
    let rock = Some(rock).filter(|&own| !own.is_null() && region_things::is_rock(own));
    let named =
        rock.and_then(|own| Some((local::sector_key(own.value()), leave::key_by_all(runtime_of(own))?)));
    if let Some((sector, name)) = named {
        tells(sector, GONE, &[name]);
        puts_right(name, GONE);
    }
    named.is_some()
}

/// `run` ends or makes a crystal on this PC, maybe on this one alone: at once, by no record, with numbers of its own, and no
/// script hears of it.
fn quietly(run: impl FnOnce()) {
    let as_is = leave::is_as_is();
    launched::quietly(Address::NULL, || {
        leave::as_is(true);
        guard::finally(run, || leave::as_is(as_is));
    });
}

/// The rock with the name `name` is to have no crystal, whatever X4 rolls.
pub(super) fn is_gone(name: u64) -> bool {
    KEPT.of(name).is_some_and(|(_, said)| said == GONE)
}

/// X4 has rolled for the live `rock` with the name `name`, and hung what came of it: it becomes what was said last. A rare one
/// that comes while its sector's time runs becomes a common one, as in X4.
pub(super) fn hung(rock: Address, name: u64) {
    let Some(crystal) = on(rock) else { return };
    if let Some((_, said)) = KEPT.of(name) {
        return puts_right(name, said);
    }
    let sector = local::sector_key(rock.value());
    let runs = || KEPT.of(sector).zip(time_now()).is_some_and(|((_, until), now)| runs(until, now));
    if is_rare(crystal) && runs() && decides(sector) != Decides::Elsewhere {
        tells(sector, CHANGED, &[name]);
    }
}

/// This PC has just made `rock`, which has the name `name`. One that has its crystal at once is looked at with those that get
/// it later, when some word is kept.
pub(super) fn made(rock: Address, name: u64) {
    if on(rock).is_none() {
        return;
    }
    watches((runtime_of(rock), name));
    if KEPT.words() != 0 {
        strewn::owes((runtime_of(rock), name));
    }
}

/// On the PC that joins, when it has all words: the rocks it has made before they came have what they say.
pub(super) fn all_here() {
    for [name, sector, said] in KEPT.places().iter().map(Cell::get) {
        if name != 0 && name != sector {
            puts_right(name, said);
        }
    }
}

/// Our ways there are written, and X4's places reach them.
fn aim() -> bool {
    let [entry, call] = &SITES;
    let [entry_fact, call_fact] = &FACTS;
    call.aim_call(call_fact, c"sector_owner_crystals", None);
    let near = || Stub::near(call_fact, Code::of(passes as PassFn), |code: Code| call.reaches(code));
    let Some(stub) = STUB.get().or_else(near) else { return false };
    STUB.set(Some(stub));
    call.aim_call(call_fact, c"sector_owner_crystals", Some(stub.code()));
    let aim_entry = |page: CodePage<4096>| {
        entry.aim_entry(entry_fact, c"sector_owner_crystals", page.address_at(0));
        entry.aimed()
    };
    let Some(page) = PAGE.get().or_else(|| CodePage::near(entry_fact, aim_entry)) else { return false };
    PAGE.set(Some(page));
    let resume = image::address(ENDS).offset(ENDS_HEAD.len());
    let written =
        page.write(|to| to.jump(0, Code::of(ends as EndsFn)) && to.trampoline(BACK, &ENDS_HEAD, resume));
    X4S_ENDS.set(page.address_at(BACK).and_then(|own| own.as_c_fn::<EndsFn>()));
    written && X4S_ENDS.get().is_some() && aim_entry(page)
}

/// The places are ours: both, or none.
fn install() -> bool {
    let is_known = [ENDS, PASS, CHANGES].into_iter().all(image::mapped)
        && image::address(CHANGES).read::<[u8; 5]>() == Some(CHANGES_HEAD);
    if !is_known || !aim() {
        return false;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let all = Set::all_or_none(&SITES).install();
    frozen.thaw();
    all
}

/// At the start of a step, on the frame thread: the places are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    if STATE.swap(X4S, Relaxed) != OURS {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let all = Set::all_or_none(&SITES).restore();
    frozen.thaw();
    all
}

/// A crystal that was mined on one PC is there still for a PC that makes its rock later.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// The part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    let [back, gone, changed, stays, used_up] = SAID.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_kr_told", TOLD.load(Relaxed)).hex64("sown_kr_sum", SUM.load(Relaxed));
    row.u64("sown_kr_gone", gone).u64("sown_kr_changed", changed);
    row.u64("sown_kr_stays", stays).u64("sown_kr_back", back).u64("sown_kr_used_up", used_up);
    row.u64("sown_kr_made", MADE.load(Relaxed)).u64("sown_kr_passes", PASSES.load(Relaxed));
    row.u64("sown_kr_away", AWAY.load(Relaxed));
    row.u64("sown_kr_lost", LOST.load(Relaxed)).u64("sown_kr_full", FULL.load(Relaxed));
    row.u64("sown_kr_aside", ASIDE.load(Relaxed));
    row.u64("sown_kr_aboard", ABOARD.load(Relaxed)).u64("sown_kr_still", SAID_AGAIN.load(Relaxed));
}
