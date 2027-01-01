//! What a PC does not have of a turn it says (`X4MP_SECTOR_LACKS=1`, the host's, a default of the launcher; 0: not).
//! A turn makes no objects but zones. Whatever else X4 made under an owner is on its PC alone, unless a record of its own has
//! every PC make it. That the others do not have it the owner heard from the answer to a check alone, and a game that is
//! played has no checks (`X4MP_SECTOR_CHECK_EACH=0`): there it took all it had read for had by everybody, named such things to
//! the others, and told them no more (MEASURED: 74 | 34 things in 27 | 14 of the 694 turns of hl90-loop, 25 | 17 in hl85-again).
//! So every other PC says after each turn which of the objects in it are not there: their keys, or that it has all. That goes
//! as a record of the kind `SUMS` with a mark in its PART (`WORD`), the keys as its piece; without keys there is no piece.
//! THE OWNER. What was made in this session and is told for the first time counts as missing everywhere from the turn on
//! until each PC there has said so. Nothing is taken for there because nobody spoke. What is missing somewhere is not
//! named to the others (`leave::key_told` says no, and what waits for a name goes on waiting: `known`), and the next turn
//! tells it whole, as something new, so that it is right wherever it has come into being meanwhile.
//! A word is about the last turn alone, by the mark of its piece. One about an older turn is late, and one with as many keys as
//! fit is full: what they name is missing, and that the rest is there the next one says. A PC that could not write a part of
//! the turn down says nothing. A thing first named while the next turn was read already may not be in that turn, so the word about it
//! does not take the name back (`Missing::since`).
//! HOW MANY. The first turn a PC tells of a sector may have a whole battle in it. MEASURED (near19-shots-b, 0519): C kept 512 of
//! each turn, and in four jumps 2,772, 245, 2,614 and 312 more had no room, the third at the first turn of the sector of the
//! battle: 5,943 things counted as there everywhere before anybody had said so. This list, of 1,024, was not full. Now C
//! keeps all of a turn and this list 16,384, and a thing is found by its key (`Absent::place_of`), however many there are: it is
//! asked for every object of every turn. `sown_nt_most`: the most there were at one time; `sown_nt_over` is to stay 0.
//! A SHIP THAT STAYS MISSING (row 557) is told of by nobody else: no check looks into a sector with an owner while the game runs.
//! MEASURED (r60on-dayB-0595w7, both logs): a laser tower died on the other PC in 38,514 and lived on at its owner. His turn of
//! 38,815 was the first and the last of that sector; the other PC said that it lacked the tower, and the game counted as in step until
//! a pilot's opinion of it came in 39,850. Most of what a word names is there by the next turn. So a ship that lies in the sector at its
//! owner and is named again, `LONG` steps or more behind the first word, is counted at its owner, once: `sown_nt_stays`, goal 0,
//! with the last one's key (`_key`) and the slot that lacks it (`_slot`), in `PERF_NEXT`. It takes two turns: in that hour it would
//! have come with the next one. THE SHIPS OF THE MASS TRAFFIC AND OF A HIGHWAY'S TUNNEL ARE NONE OF THEM: X4 makes those where a player is
//! near, so they are their owner's alone, and end when the sector changes hands (`craft`). MEASURED (share-audit): the first long games
//! with this had 2 to 9, in step, and those of yard551-0595w12-1 that were named were small police ships of stations.
//! Equal on every PC: `sown_nt_words`, `_all` (those that lacked nothing), `_keys`, `_sum`. This PC's own: the rest.
//! Not covered: an object that is there and did not take all it was told (`not_taken`); one that only another PC has, which
//! the owner can not tell to go, for it never had it: the look of a hand-over finds it (`there=`). And what an owner
//! alone has when its sector is handed over: the next one never had it either.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Cell, Row, gate, lockstep, net};

use super::events::count;
use super::plan::NAMED_MAX;
use super::records::{self, Numbers};
use super::values::Reader;
use super::{PLAN, craft, leave, local, owner_now, pieces, pilot, turns};
use crate::determinism::attention::view_points;

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_LACKS";
/// In the PART of a record of the kind `SUMS`: it is such a word. Its MORE is the mark of the turn's piece.
const WORD: u64 = 1 << 9;
/// Things one word names at most: as many as C keeps (session/own_snap/own_snap.h).
const KEYS: usize = 512;
/// Things that are missing somewhere, at most, in all sectors of this PC.
const ROOM: usize = 1 << 14;
/// The chains they are found by.
const CHAINS: usize = 1 << 12;
/// So many steps behind the first word about it a ship that is named again stays missing: most things are there long before.
pub(super) const LONG: u64 = 600;
/// The random word's domain of `SUM`, "X4LABSEN".
const DOMAIN: u64 = 0x5834_4c41_4253_454e;

/// A thing of this PC that not all others have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Missing {
    /// Its key.
    pub(super) key: u64,
    /// The sector that told it.
    pub(super) sector: u64,
    /// The slots that do not have it, or have not said yet that they do: bit slot - 1.
    pub(super) slots: u32,
    /// The first of the sector's turns whose word says whether it is there.
    pub(super) since: u64,
    /// The step in which somebody named it; 0: nobody did.
    pub(super) named: u64,
    /// Of `slots` those that have named it and not said since that it is there,
    pub(super) by: u32,
    /// the step since which there is one,
    pub(super) from: u64,
    /// and that it was counted as one that stays missing.
    pub(super) stays: bool,
}

/// All of them, in no order.
pub(super) struct Absent<const N: usize> {
    /// The first `count` are in use.
    all: [Cell<Missing>; N],
    /// How many.
    count: AtomicUsize,
    /// By `chain`: the place of the last thing in that chain and 1, 0: there is none;
    last: [Cell<usize>; CHAINS],
    /// and by the place of a thing the same of the one before it in its chain.
    before: [Cell<usize>; N],
}

/// The chain the thing `key` is in.
fn chain(key: u64) -> usize {
    lockstep::mix(key) as usize % CHAINS
}

impl<const N: usize> Absent<N> {
    /// None.
    pub(super) const fn new() -> Self {
        const NONE: Missing =
            Missing { key: 0, sector: 0, slots: 0, since: 0, named: 0, by: 0, from: 0, stays: false };
        Self {
            all: [const { Cell::new(NONE) }; N],
            count: AtomicUsize::new(0),
            last: [const { Cell::new(0) }; CHAINS],
            before: [const { Cell::new(0) }; N],
        }
    }

    /// Those in use.
    fn used(&self) -> &[Cell<Missing>] {
        &self.all[..self.count.load(Relaxed)]
    }

    /// The place of `key`; None: it is missing nowhere.
    fn place_of(&self, key: u64) -> Option<usize> {
        let mut next = self.last[chain(key)].get();
        loop {
            let at = next.checked_sub(1)?;
            if self.all[at].get().key == key {
                return Some(at);
            }
            next = self.before[at].get();
        }
    }

    /// What is known of `key` in `sector`.
    fn of(&self, key: u64, sector: u64) -> Option<Missing> {
        self.place_of(key).map(|at| self.all[at].get()).filter(|own| own.sector == sector)
    }

    /// The thing at `at`, which is in no chain, goes into its own.
    fn chains(&self, at: usize) {
        let last = &self.last[chain(self.all[at].get().key)];
        self.before[at].set(last.get());
        last.set(at + 1);
    }

    /// The slots that do not have `key`; 0: none.
    pub(super) fn slots(&self, key: u64) -> u32 {
        self.place_of(key).map_or(0, |at| self.all[at].get().slots)
    }

    /// One more, or this in the place of what is known of the same thing; false: there is no room.
    fn put(&self, new: Missing) -> bool {
        if let Some(at) = self.place_of(new.key) {
            self.all[at].set(new);
            return true;
        }
        let count = self.count.load(Relaxed);
        let Some(free) = self.all.get(count) else {
            return false;
        };
        free.set(new);
        self.chains(count);
        self.count.store(count + 1, Relaxed);
        true
    }

    /// Only those for which `stays` says so stay; it may change them.
    fn keep(&self, mut stays: impl FnMut(&mut Missing) -> bool) {
        let (count, mut kept) = (self.count.load(Relaxed), 0);
        for at in 0..count {
            let mut own = self.all[at].get();
            if stays(&mut own) {
                self.all[kept].set(own);
                kept += 1;
            }
        }
        if kept != count {
            self.count.store(kept, Relaxed);
            self.last.iter().for_each(|last| last.set(0));
            (0..kept).for_each(|at| self.chains(at));
        }
    }

    /// The `turn`-th turn of `sector` was told, with these new things in it (`fresh`): the slots `others` do not have them
    /// yet. What is not there any more (`lies`) is nobody's. How many there was no room for.
    pub(super) fn told(
        &self,
        sector: u64,
        turn: u64,
        others: u32,
        fresh: impl Iterator<Item = u64>,
        lies: impl Fn(u64) -> bool,
    ) -> u64 {
        self.keep(|own| own.sector != sector || lies(own.key));
        let new = |key| Missing { key, sector, slots: others, since: turn, ..Missing::default() };
        fresh.map(|key| u64::from(self.of(key, sector).is_none() && !self.put(new(key)))).sum()
    }

    /// The word of `slot` about the `turn`-th turn of `sector`, in step `tick`: `keys`, at most `KEYS`, are not there, and all
    /// else in it is, unless the word `only_names`. The next turn is read already (`is_read`): it may not have what is named now. How many there was no room for, and the
    /// longest time in steps something was missing that is there now.
    pub(super) fn heard(
        &self,
        (sector, turn, is_read): (u64, u64, bool),
        (slot, tick, only_names): (u32, u64, bool),
        keys: impl Iterator<Item = u64>,
    ) -> [u64; 2] {
        let mut named = [0; KEYS];
        let count = named.iter_mut().zip(keys).map(|(own, key)| *own = key).count();
        let keys = &mut named[..count];
        keys.sort_unstable();
        let (bit, since) = (1 << (slot - 1), turn + 1 + u64::from(is_read));
        let mut longest = 0;
        self.keep(|own| {
            let is_told = !only_names && own.sector == sector && own.slots & bit != 0 && own.since <= turn;
            if is_told && keys.binary_search(&own.key).is_err() {
                own.slots &= !bit;
                own.by &= !bit;
                if own.slots == 0 && own.named != 0 {
                    longest = longest.max(tick.saturating_sub(own.named));
                }
            }
            own.slots != 0
        });
        let mut over = 0;
        for &mut key in keys {
            let old = self.of(key, sector).unwrap_or_default();
            let named = if old.named == 0 { tick.max(1) } else { old.named };
            let from = if old.by == 0 { tick } else { old.from };
            let new = Missing { slots: old.slots | bit, by: old.by | bit, since, named, from, ..old };
            over += u64::from(!self.put(Missing { key, sector, ..new }));
        }
        [over, longest]
    }

    /// `key` of `sector` was named just now, in step `tick`, and somebody lacks it for `LONG` steps: once for each.
    pub(super) fn stays(&self, key: u64, sector: u64, tick: u64) -> bool {
        let Some(at) = self.place_of(key) else { return false };
        let own = self.all[at].get();
        let is_long = own.sector == sector && own.by != 0 && tick.saturating_sub(own.from) >= LONG;
        if is_long && !own.stays {
            self.all[at].set(Missing { stays: true, ..own });
        }
        is_long && !own.stays
    }

    /// How many are missing somewhere, and how many of them somebody named.
    fn sizes(&self) -> [usize; 2] {
        let named = self.used().iter().filter(|own| own.get().named != 0).count();
        [self.used().len(), named]
    }

    /// None.
    fn clear(&self) {
        self.keep(|_| false);
    }
}

/// What a turn, of which some parts are written down, did not find here.
struct Here {
    /// The first `count`: their keys.
    keys: [Cell<u64>; KEYS],
    /// How many.
    count: AtomicUsize,
    /// A part could not be written down.
    is_broken: AtomicBool,
}

impl Here {
    /// Nothing.
    const fn new() -> Self {
        Self {
            keys: [const { Cell::new(0) }; KEYS],
            count: AtomicUsize::new(0),
            is_broken: AtomicBool::new(false),
        }
    }
}

/// The switch.
static IS_ON: AtomicBool = AtomicBool::new(false);
/// This PC's sectors'.
static MISSING: Absent<ROOM> = Absent::new();
/// This PC's, by the slot that tells the turn: the parts of two may come in turns.
static HERE: [Here; view_points::PLAYERS_MAX] = [const { Here::new() }; view_points::PLAYERS_MAX];
/// By the place of a sector in the plan: the mark of its last turn's piece, 0 while one of this PC's is on its way;
static MARKS: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// how many turns this PC told of it,
static TURNS: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// and in which step the last one: a turn before it may come back behind it, and a word about that one is late.
static TOLD_AT: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// The step in which this PC ends a turn now (`ends`).
static ENDS_AT: AtomicU64 = AtomicU64::new(0);

/// Words done,
static WORDS: AtomicU64 = AtomicU64::new(0);
/// those of them that lacked nothing,
static ALL: AtomicU64 = AtomicU64::new(0);
/// things named by the others,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// and the sum of who, which and in what step.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Words of this PC that named something.
static SAID: AtomicU64 = AtomicU64::new(0);
/// Words about an older turn: they say what is missing, and not that the rest is there.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Words that did not come through, or did not go: then a turn is not confirmed.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Things without room: they count as there, as without all this.
static OVER: AtomicU64 = AtomicU64::new(0);
/// The most there were at one time.
static MOST: AtomicU64 = AtomicU64::new(0);
/// Times a name was not given, for somebody lacks the thing or has not said yet that it does not.
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// Times a thing was told whole again.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Steps from the first word that named a thing to the last PC that has it, at most.
static LONGEST: AtomicU64 = AtomicU64::new(0);

/// Ships that stayed missing somewhere, and of the last one its key and the slot that lacks it.
static STAYS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Another session begins.
pub(super) fn forget() {
    STAYS.iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) == Some(b"1"), Relaxed);
    MISSING.clear();
    for own in &HERE {
        own.count.store(0, Relaxed);
        own.is_broken.store(false, Relaxed);
    }
    MARKS.iter().chain(&TURNS).chain(&TOLD_AT).for_each(|own| own.store(0, Relaxed));
    let counters =
        [&WORDS, &ALL, &NAMED, &SUM, &SAID, &LATE, &LOST, &OVER, &MOST, &UNNAMED, &AGAIN, &LONGEST];
    counters.into_iter().for_each(|counter| counter.store(0, Relaxed));
}

/// The other PCs there; 0: there is none, or nothing of this is done.
fn others() -> u32 {
    let slot = view_points::local_slot_now();
    if !IS_ON.load(Relaxed) || slot == 0 { 0 } else { turns::who_is_there() & !(1 << (slot - 1)) }
}

/// One of the others there does not have `key`, or has not said yet that it does; `again`: it is told whole for that.
fn is_missing(key: u64, again: bool) -> bool {
    let is_so = MISSING.count.load(Relaxed) != 0 && MISSING.slots(key) & others() != 0;
    if is_so {
        count(if again { &AGAIN } else { &UNNAMED });
    }
    is_so
}

/// This PC's object with the key `key` lies in the sector `sector`.
fn lies_in(key: u64, sector: u64) -> bool {
    leave::here(key).is_some_and(|object| local::sector_key(object.value()) == sector)
}

/// The last part of a turn of this PC is written next, after step `tick`: its record says so (`pieces::WRITTEN_AT`).
pub(super) fn ends(tick: u64) {
    ENDS_AT.store(tick, Relaxed);
}

/// The last part of a turn of this PC's `sector` is written, with the things `fresh` in it for the first time.
/// `over`: so many of them had no room.
fn told(sector: u64, fresh: &[u64], over: u32) {
    let others = others();
    let Some(place) = PLAN.place_of(sector).filter(|_| others != 0) else {
        return;
    };
    MARKS[place].store(0, Relaxed);
    TOLD_AT[place].store(ENDS_AT.load(Relaxed), Relaxed);
    let turn = TURNS[place].fetch_add(1, Relaxed) + 1;
    let more = MISSING.told(sector, turn, others, fresh.iter().copied(), |key| lies_in(key, sector));
    OVER.fetch_add(more + u64::from(over), Relaxed);
    MOST.fetch_max(MISSING.count.load(Relaxed) as u64, Relaxed);
}

/// What the turn of `slot` that is written down now did not find here.
fn here(slot: u32) -> Option<&'static Here> {
    HERE.get((slot as usize).checked_sub(1)?)
}

/// A part of a turn of `slot` could not be written down here: nobody can say what of the turn is here.
pub(super) fn breaks(slot: u32) {
    if let Some(here) = here(slot) {
        here.is_broken.store(true, Relaxed);
    }
}

/// A piece of a turn of `slot` is written down here, and `keys` of it are not there, and `over` more; `begins`: it is the turn's
/// first one.
fn lacks(slot: u32, begins: bool, keys: &[u64], over: u32) {
    let Some(here) = here(slot).filter(|_| IS_ON.load(Relaxed)) else {
        return;
    };
    if begins {
        here.count.store(0, Relaxed);
        here.is_broken.store(false, Relaxed);
    }
    let had = here.count.load(Relaxed);
    let free = &here.keys[had..];
    free.iter().zip(keys).for_each(|(free, &key)| free.set(key));
    here.count.store(had + keys.len().min(free.len()), Relaxed);
    OVER.fetch_add(keys.len().saturating_sub(free.len()) as u64 + u64::from(over), Relaxed);
}

/// Every PC: the last part of a turn `slot` told of its sector is here, and written down (`is_whole`). All but its owner say
/// what they lack of it.
pub(super) fn seen(slot: u32, numbers: &Numbers, is_whole: bool) {
    let (sector, mark) = (numbers[pieces::KEY], numbers[MARK_AT]);
    let Some(place) = PLAN.place_of(sector).filter(|_| IS_ON.load(Relaxed)) else {
        return;
    };
    if slot != view_points::local_slot_now()
        || is_last(numbers[pieces::WRITTEN_AT], TOLD_AT[place].load(Relaxed))
    {
        MARKS[place].store(mark, Relaxed);
    }
    let Some(here) = here(slot).filter(|_| slot != view_points::local_slot_now() && is_whole) else {
        return;
    };
    let keys = &here.keys[..here.count.swap(0, Relaxed)];
    if here.is_broken.swap(false, Relaxed) {
        count(&LOST);
        return;
    }
    let is_said = if keys.is_empty() {
        records::tell(records::SUMS, &[0, 0, 0, gate::tick(), sector, mark, WORD, 0])
    } else {
        count(&SAID);
        // The turn is still read in the room for a piece: what happened in it is heard behind this (near98-rate, near99-rate: 21
        // events were lost, each time a PC had told what it lacks).
        let mut piece = [0; KEYS * size_of::<u64>()];
        for (bytes, key) in piece.chunks_exact_mut(size_of::<u64>()).zip(keys) {
            bytes.copy_from_slice(&key.get().to_le_bytes());
        }
        let piece = &piece[..size_of_val(keys)];
        pieces::post_beside(records::SUMS, gate::tick(), [sector, mark, WORD], piece).is_some()
    };
    if !is_said {
        count(&LOST);
    }
}

/// A turn of this PC, written in the step `written`, is the last one it told of its sector, in the step `told`.
pub(super) const fn is_last(written: u64, told: u64) -> bool {
    written >= told
}

/// Where the mark of a piece stands among a record's numbers.
const MARK_AT: usize = 2;

/// A record of the kind `SUMS` with these numbers is such a word.
pub(super) const fn is_word(numbers: &Numbers) -> bool {
    numbers[pieces::PART] == WORD
}

/// A record of the kind `SUMS` with these numbers is a word that names nothing: it has no piece.
pub(super) const fn is_bare(numbers: &Numbers) -> bool {
    is_word(numbers) && numbers[pieces::BYTES_AT] == 0
}

/// Every PC: the word of `slot` about a turn.
pub(super) fn heard(slot: u32, numbers: &Numbers) {
    let (sector, mark) = (numbers[pieces::KEY], numbers[pieces::MORE]);
    let piece = if numbers[pieces::BYTES_AT] == 0 { Some(&[][..]) } else { pieces::fetch(slot, numbers) };
    let Some((piece, place)) = piece.zip(PLAN.place_of(sector)).filter(|_| slot != 0) else {
        count(&LOST);
        return;
    };
    let mut from = Reader(piece);
    let mut keys = [0u64; KEYS];
    let length = (piece.len() / size_of::<u64>()).min(KEYS);
    let keys = &mut keys[..length];
    keys.iter_mut().for_each(|key| *key = from.long().unwrap_or(0));
    count(&WORDS);
    ALL.fetch_add(keys.is_empty().into(), Relaxed);
    NAMED.fetch_add(keys.len() as u64, Relaxed);
    let sum = |sum, &key: &u64| lockstep::mix(sum ^ lockstep::mix(key ^ u64::from(slot) << 56));
    let word = lockstep::mix(DOMAIN ^ gate::tick() ^ sector);
    SUM.store(keys.iter().fold(lockstep::mix(SUM.load(Relaxed) ^ word), sum), Relaxed);
    if owner_now(sector) != view_points::local_slot_now() {
        return;
    }
    let late = mark == 0 || MARKS[place].load(Relaxed) != mark;
    LATE.fetch_add(late.into(), Relaxed);
    // What has gone from here meanwhile is nobody's, and what lies elsewhere is another turn's.
    let here = keys.iter().copied().filter(|&key| lies_in(key, sector));
    let turn = (sector, TURNS[place].load(Relaxed), turns::is_read_now(sector));
    let [over, longest] = MISSING.heard(turn, (slot, gate::tick(), late || length == KEYS), here);
    OVER.fetch_add(over, Relaxed);
    LONGEST.fetch_max(longest, Relaxed);
    let is_for_all = |own| pilot::is_ship(own) && !craft::is_traffics(own) && !craft::is_tunnels(own);
    let lives = |key: u64| leave::here(key).is_some_and(is_for_all) && !leave::is_dying(key);
    for &key in keys.iter().filter(|&&key| lies_in(key, sector) && lives(key)) {
        if MISSING.stays(key, sector, gate::tick()) {
            count(&STAYS[0]);
            STAYS[1].store(key, Relaxed);
            STAYS[2].store(slot.into(), Relaxed);
        }
    }
}

/// The ships that stay missing somewhere: the part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    let [all, key, slot] = STAYS.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_nt_stays", all).hex64("sown_nt_stays_key", key).u64("sown_nt_stays_slot", slot);
}

/// Add this file's counters to their row.
pub(super) fn fields(row: &mut Row<'_>) {
    if !IS_ON.load(Relaxed) {
        return;
    }
    row.u64("sown_nt_words", WORDS.load(Relaxed)).u64("sown_nt_all", ALL.load(Relaxed));
    row.u64("sown_nt_keys", NAMED.load(Relaxed)).hex64("sown_nt_sum", SUM.load(Relaxed));
    row.u64("sown_nt_said", SAID.load(Relaxed)).u64("sown_nt_late", LATE.load(Relaxed));
    row.u64("sown_nt_lost", LOST.load(Relaxed)).u64("sown_nt_over", OVER.load(Relaxed));
    row.u64("sown_nt_unnamed", UNNAMED.load(Relaxed)).u64("sown_nt_again", AGAIN.load(Relaxed));
    let [missing, named] = MISSING.sizes();
    row.u64("sown_nt_open", missing as u64).u64("sown_nt_lacked", named as u64);
    row.u64("sown_nt_most", MOST.load(Relaxed)).u64("sown_nt_longest", LONGEST.load(Relaxed));
}

/// What C calls.
mod c {
    x4::c_api_function! { [] x4sown absent(key: u64, again: i32) -> i32 = i32::from(super::is_missing(key, again != 0)) }
    x4::c_api_function! { [] x4sown absent_told(sector: u64, keys: *const u64, n: usize, over: u32) =
    super::told(sector, x4::c::slice(keys, n), over) }
    x4::c_api_function! { [] x4sown absent_here(slot: u32, begins: i32, keys: *const u64, n: usize, over: u32) =
    super::lacks(slot, begins != 0, x4::c::slice(keys, n), over) }
}
