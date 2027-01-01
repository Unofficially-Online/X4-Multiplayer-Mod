//! Who goes down with a ship or a station that dies in an owned sector. X4's kill goes through all that hangs on it, the
//! ships in its docks too, and those are not the same everywhere: a drone flies out, or lands, by its owner's work alone,
//! and the others hear of it at the sector's next turn. (MEASURED: a miner died; one of its drones was out at the owner
//! and lay in its dock on the other PC, where it went down with the miner. The next record about it found none there, and
//! the session stopped.)
//! So the owner tells who is aboard, each with its dock, just before the death (`records::ABOARD`). In the death's step
//! every PC, the owner too, has them there and nobody else, and only then X4 kills: what flew out or landed at the owner
//! since it told is as if it had not (as at a crossing, session/own_snap/aboard_of.h).
//! X4 asks for one death up to three times, some steps apart; each time tells it anew.
//! X4 kills one step behind the record. The owner's sector does not move until then (`holds`), so whoever is aboard is as far
//! in or out of its bay as it was told, and nobody slides out in between.
//! Where the owner told that nobody is aboard there is nothing to keep, and the sector goes on (`dies_in`): a stand holds
//! all who are there, the player too. MEASURED in seven logs of four games: each Move a player's own ship lacked, up to 7
//! of 60, was such a stand, and in the 564 windows without one none was lacking; two of the 608 deaths of one game had a
//! ship aboard. Every fighter has a small bay, so a dock alone says nothing. READING: no Move begins a landing. X4 starts
//! one (0x540530) for a script's action, for the player's key and where it makes a ship, so no stand kept anybody from it.
//! Not all of them go down with it: X4 lets a ship go that is in a bay open to space, and asks for that what only the
//! owner works out (`bays`). So the owner says that of each ship too: one that goes free is told with the zone of what
//! dies in the place of its dock, and every PC has it out there before X4 kills. (MEASURED, s80-pairs, 1,953, and
//! slc-supply3, 1,401: a laser tower lived on at the owner alone; in the second game the sector was held.)
//! ONE THAT WAS TO GO DOWN WITH IT may be on its way out by the death's step: some steps lie between the telling and the
//! record, and the owner's sector goes on until then. There X4 let it go, for the owner's bay was open for it by now; on the others
//! it lay still, as it was told, and died. MEASURED, recorded game X1 (0536), between 23,061 and 23,120: one ship told aboard,
//! `sown_ad_unlike` 1 at the owner, `sown_ad_in` 1 on the other PC. From the next turn of that sector on, 24,656, a ship was
//! a wreck there and flew at its owner, 11,000 steps long, until it crossed and the PCs parted (35,513). That it was that
//! very ship is INFERENCE: no row has the names. So whoever was told to go down and would go free here is laid into its dock anew,
//! as one that is put there (`lies_still`, `sown_ad_anew`), on every PC, the owner too, and goes down everywhere.
//! ONCE MORE IN THE KILL ITSELF (row 552), for X4 kills one step behind the record, and what scripts do in between is the owner's
//! alone: a start that begins there has X4 let the ship go at its owner only. MEASURED, srv98, a round of the published 0.29.9.3,
//! the logs of its three PCs: a laser tower was told aboard (2,600), 27 steps after it was laid out it went from the bay into the
//! store on the two others, as one that dies, and at its owner it flew and looked around 3,200 steps later; four turns in a row were
//! refused for it, and the sector counted as lost. That its start fell into that one step is INFERENCE: no row has the bay's state. So
//! where X4 asks whether the ship leaves a wreck, just before it kills what hangs on it, those told to go down lie still again
//! (`killed`). `sown_ad_late`, in `PERF_NEXT`, each PC's own, counts them: above 0 it was needed; `sown_ad_late_not`: X4 did not do
//! it, goal 0. `X4MP_DEAD_STAY=0` turns this off as well (`dies_docked`).
//! A CROSSING BETWEEN TWO SECTORS OF ONE OWNER goes without the ship's state, and nobody was told who is aboard: on the others
//! those crossed with it that lay in its docks there. Whoever had landed at the owner since the last turn stayed behind in the
//! first sector for good: that sector's turn does not call it gone, for its owner still has it, and the other's may not fetch it
//! from another sector (READING). MEASURED in sr19-still, 4,639: when such a ship left its owner, the small ship he told aboard
//! flew free on the three others and could not be put into its dock; it went along on one PC of four, and they parted. That it
//! had stayed behind this way is INFERENCE. So this crossing has behind it who is aboard (`write`), and in the record's step
//! every PC has them there and nobody else, before X4 moves the ship (`goes`). Who landed at the owner in between lets go of its
//! dock again, by his own work; a ship that lies in a dock on another PC still lets go of that.
//! WHAT IT LAID OUT LAST comes off it on every PC. A ship has a laser tower come up through its bay, by a record, and dies in that
//! step or soon after: its owner told who is aboard before he had that tower himself, so it is let go everywhere, as whoever
//! nobody told of. But where it came out was each PC's own, as its ship's place is. MEASURED in gate50-a4 (0550f), step 5,454, and
//! gate49-a3 (0549f), 5,447, both logs: of 18 towers in each game that one alone was named by its sector and not by a ship, in the
//! same 60 steps both PCs let somebody go of what died (`sown_ad_out`), and the scripts of all PCs were told another place and
//! speed of it on each (`sown_tv_made_sum`). One laid out a few steps before was told to lie in the middle of its ship, and that is
//! gone then: a script would see it as it is on each PC. So whoever comes off this way is told where what dies was told to be, as
//! those who go free (`comes_off`, `sown_ad_off`), until its owner's next record.
//! Not covered: a drone told in a dock of what dies that had flown out at its owner; more ships than `MOST`, a turn read between the death's telling and its record that is done in just that one
//! step, and a script that begins a landing there in the record's step or the next one.
//! Goal: whoever lives on one PC lives on all.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, guard, lockstep};

use super::asks::{self, NAMED};
use super::events::count;
use super::lasts::Lasts;
use super::records::{self, Numbers};
use super::values::Reader;
use super::{Decides, bays, decides, dies_docked, drops, leave, local, pieces, told};
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;

/// Ships aboard that are told, at most: more than a carrier has.
pub(super) const MOST: usize = 240;
/// Ships in one record.
pub(super) const TOGETHER: usize = 3;
/// Records that stay free for all else.
const SPARE: usize = 256;
/// Slots with a player, and none.
const SLOTS: usize = 9;
/// Sectors with a death in one step that are remembered.
const DYING_MAX: usize = 16;

/// The ships a slot has told so far.
pub(super) struct Heard {
    /// Aboard this one.
    of: Cell<u64>,
    /// How many.
    count: Cell<usize>,
    /// Each one's key and its dock's.
    all: [Cell<[u64; 2]>; MOST],
}

impl Heard {
    /// None.
    pub(super) const fn new() -> Self {
        Self { of: Cell::new(0), count: Cell::new(0), all: [const { Cell::new([0; 2]) }; MOST] }
    }

    /// A record of `parts`.
    pub(super) fn hear(&self, numbers: &Numbers) {
        let [of, first, ships @ ..] = numbers;
        if *first == 0 {
            self.of.set(*of);
            self.count.set(0);
        }
        if self.of.get() != *of || self.count.get() as u64 != *first {
            return self.of.set(0); // one before it is missing
        }
        for ship in ships.chunks_exact(2).filter(|ship| ship[0] != 0) {
            let count = self.count.get();
            let Some(to) = self.all.get(count) else {
                return self.of.set(0);
            };
            to.set([ship[0], ship[1]]);
            self.count.set(count + 1);
        }
    }

    /// The `count` ships aboard `of`; None: others were told.
    pub(super) fn take(&self, of: u64, count: usize) -> Option<&[Cell<[u64; 2]>]> {
        if count == 0 {
            return self.all.get(..0); // such a death may go by a list that waits for its own
        }
        let is_whole = self.of.get() == of && self.count.get() == count;
        self.of.set(0);
        self.all.get(..count).filter(|_| is_whole)
    }
}

/// The numbers of the records that tell that `ships` are aboard `of`.
pub(super) fn parts(of: u64, ships: &[Cell<[u64; 2]>]) -> impl Iterator<Item = Numbers> + '_ {
    ships.chunks(TOGETHER).enumerate().map(move |(i, some)| {
        let mut own = [0; records::NUMBERS];
        (own[0], own[1]) = (of, (i * TOGETHER) as u64);
        for (to, ship) in own[2..].chunks_exact_mut(2).zip(some) {
            to.copy_from_slice(&ship.get());
        }
        own
    })
}

/// What each slot has told.
static HEARD: [Heard; SLOTS] = [const { Heard::new() }; SLOTS];
/// The ships aboard what dies now, on the frame thread.
static NOW: [Cell<[u64; 2]>; MOST] = [const { Cell::new([0; 2]) }; MOST];

/// Deaths told with who is aboard,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and without: too many, no room, or X4 keeps its objects otherwise. Each PC kills who is aboard there.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Ships told aboard, on every PC the same.
static ABOARD: AtomicU64 = AtomicU64::new(0);
/// Lists that did not come whole. More than 0 is a fault of ours.
static BROKEN: AtomicU64 = AtomicU64::new(0);
/// The sectors in which somebody dies, each with the step of the death's record, and the place of the next one.
static DYING: [Cell<[u64; 2]>; DYING_MAX] = [const { Cell::new([0; 2]) }; DYING_MAX];
/// See `DYING`.
static DYING_NEXT: Cell<usize> = Cell::new(0);
/// Moves of this PC's sectors that were left out for it.
static HELD: AtomicU64 = AtomicU64::new(0);
/// Ships and stations that died with nobody aboard, so that no sector stood for them, on every PC the same.
static EMPTY: AtomicU64 = AtomicU64::new(0);
/// Ships told aboard that went free, on every PC the same;
static FREE: AtomicU64 = AtomicU64::new(0);
/// of those the ones that were in their bay at their owner still, who let them go;
static LET_GO: AtomicU64 = AtomicU64::new(0);
/// and ships told to go down with it that X4 would let go here. More than 0: they live on on this PC alone.
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// Ships told to go down with it that were on their way out here, and were laid into their docks anew;
static ANEW: AtomicU64 = AtomicU64::new(0);
/// those X4 did not lay there again;
static ANEW_NOT: AtomicU64 = AtomicU64::new(0);
/// The same just before X4 killed what they lay in: a start had begun since the record's step;
static LATE: AtomicU64 = AtomicU64::new(0);
/// those X4 did not lay there again.
static LATE_NOT: AtomicU64 = AtomicU64::new(0);
/// The last ones told to go down: the step of the record, with whom, the ship and its dock, by key. More than do in two steps.
static GO_DOWN: Lasts<4, 64> = Lasts::new();
/// Ships laid out so late that nobody told of them, which come off what dies, on every PC the same;
static OFF: AtomicU64 = AtomicU64::new(0);
/// those nobody could be told of, for the zone of what dies has no name;
static OFF_NOT: AtomicU64 = AtomicU64::new(0);
/// and ships X4 lets go at their owner that were told as if they went down, for the zone of what dies has no name.
static NO_ZONE: AtomicU64 = AtomicU64::new(0);
/// Ships that were aboard here alone and let go, that were put aboard, that are not here, or not as told after all.
static HERE: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Ships told aboard one that went into another sector of its owner, and a number of them all, on every PC the same;
static WITH: AtomicU64 = AtomicU64::new(0);
/// See `WITH`.
static WITH_SUM: AtomicU64 = AtomicU64::new(0);
/// and such crossings of which the owner could not say who is aboard: each PC takes along who is there.
static WITH_UNSAID: AtomicU64 = AtomicU64::new(0);
/// As `HERE`, of those crossings; the last: the ship itself lay in a dock here.
static WITH_HERE: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// The random word's domain of `WITH_SUM`, "X4LALONG".
const DOMAIN: u64 = 0x5834_4c41_4c4f_4e47;

/// This PC tells the death of `victim`, whose key is `key`: who is aboard goes first. What the death's record says of it:
/// how many, and one more; 0: nobody told.
pub(super) fn tell(victim: Address, key: u64) -> u64 {
    let Some(found) = pieces::aboard(victim, &NOW) else {
        count(&UNTOLD);
        return 0;
    };
    let mut ships = 0;
    let zone = Some(drops::told_place(victim, found > 0));
    let zone = zone.filter(|&place| bays::is_zone(place) && !dies_docked::is_tested());
    for own in &NOW[..found] {
        // One only this PC has goes down here alone, and nobody else hears of it.
        if let [Some(ship), Some(dock)] = own.get().map(leave::key_of) {
            let is_free = leave::here(ship).is_some_and(|own| bays::goes_free(own, victim));
            NO_ZONE.fetch_add(u64::from(is_free && zone.is_none()), Relaxed);
            NOW[ships].set([ship, zone.filter(|_| is_free).unwrap_or(dock)]);
            ships += 1;
        }
    }
    if ships.div_ceil(TOGETHER) + SPARE > records::free()
        || !parts(key, &NOW[..ships]).all(|numbers| records::tell(records::ABOARD, &numbers))
    {
        count(&UNTOLD);
        return 0;
    }
    count(&TOLD);
    ships as u64 + 1
}

/// Do the record of `parts`.
pub(super) fn hears(slot: u32, _: u8, numbers: &Numbers) {
    if let Some(own) = HEARD.get(slot as usize) {
        own.hear(numbers);
    }
}

/// The `ships` that are told to go down with `dies`, each with its dock, and would go free here lie still from now on: how many
/// `did` and did `not`.
fn lies_still(ships: impl Iterator<Item = [u64; 2]>, dies: Address, [did, not]: [&AtomicU64; 2]) {
    for [ship, dock] in ships {
        let goes = |&own: &Address| drops::place_of(own) == dock && bays::goes_free(own, dies);
        if leave::here(ship).filter(goes).is_some() {
            count(if pieces::lies_anew(ship) { did } else { not });
        }
    }
}

/// Of `all`, each ship with its dock that was told to go down with the one with the key `of`, which X4 kills in step `tick`: in the
/// record's or one behind it.
pub(super) fn go_down<const N: usize>(
    all: &Lasts<4, N>,
    of: u64,
    tick: u64,
) -> impl Iterator<Item = [u64; 2]> {
    let is_now = move |&[since, own, ..]: &[u64; 4]| own == of && (since..=since + 1).contains(&tick);
    all.all().filter(is_now).map(|[_, _, ship, dock]| [ship, dock])
}

/// X4 is killing the live `dies`, whose key is `of`, and goes through all that hangs on it next: see the head.
pub(super) fn killed(of: u64, dies: Address) {
    let all = || go_down(&GO_DOWN, of, gate::tick());
    if all().next().is_none() || !dies_docked::is_on() {
        return;
    }
    let lies = || lies_still(all(), dies, [&LATE, &LATE_NOT]);
    if local::is_written() {
        return lies();
    }
    // In the midst of X4's own step: whose numbers it takes then is as before afterwards.
    local::by_some(|| {
        local::written(true);
        guard::finally(lies, || local::written(false));
    });
}

/// Of the ships `found`, each with its runtime ID and its key, those that are not among `ships`: one made in this step has no
/// key yet.
pub(super) fn untold(
    ships: &[Cell<[u64; 2]>],
    found: impl Iterator<Item = (u64, Option<u64>)>,
) -> impl Iterator<Item = u64> {
    let is_told = |key: u64| ships.iter().any(|own| own.get()[0] == key);
    found.filter(move |&(_, key)| !key.is_some_and(is_told)).map(|(runtime, _)| runtime)
}

/// Every PC: whoever was laid out by `dies` in this step or shortly before, and is not among the `ships` told aboard, is let go
/// now. Until its owner's next record it is where `dies` was told to be, in the zone with the key `place`.
fn comes_off(dies: Address, place: u64, ships: &[Cell<[u64; 2]>]) {
    // Who has no name yet was made in this step: by every PC, or its number is one of this PC's own.
    let is_new = |&own: &u64| leave::key_by_all(own).is_none() && !leave::only_here(own) && !is_own(own);
    let found = pieces::aboard(dies, &NOW).unwrap_or(0);
    let new = NOW[..found].iter().map(|own| own.get()[0]).filter(is_new).map(|own| (own, None));
    // One that was named since is told to lie in the middle of `dies`, everywhere (`told::made`).
    let since = told::all_on(dies).map(|own| (own, leave::key_by_all(own)));
    let is_named = bays::is_zone(place);
    for ship in untold(ships, new.chain(since)).filter(|&own| told::ship_of(own).is_some()) {
        if is_named {
            told::goes_free(ship, place, dies);
        }
        count(if is_named { &OFF } else { &OFF_NOT });
    }
}

/// `of` dies now, on every PC, as `slot` told, in the zone with the key `place`: aboard are those it told, `told` as `tell` gave
/// it, and nobody else.
pub(super) fn settle(slot: u32, of: u64, told: u64, place: u64) {
    let Some(many) = told.checked_sub(1) else {
        return;
    };
    let ships = HEARD.get(slot as usize).and_then(|own| own.take(of, usize::try_from(many).ok()?));
    let Some(ships) = ships else {
        return count(&BROKEN);
    };
    ABOARD.fetch_add(many, Relaxed);
    let dies = leave::here(of);
    let is_own = dies.is_some_and(|own| decides(local::sector_key(own.value())) == Decides::Here);
    for [ship, place] in ships.iter().map(Cell::get).filter(|&[_, place]| bays::is_zone(place)) {
        count(&FREE);
        if let Some(dies) = dies {
            told::goes_free(leave::runtime_of(ship), place, dies);
        }
        // At its owner this is X4's own work, which a script may wait for; elsewhere its state is written, as below.
        if is_own && leave::here(ship).is_some_and(|own| drops::place_of(own) != place) {
            count(&LET_GO);
            local::by_some(|| leave::as_owner(true, || pieces::lets_go(ship, place)));
        }
    }
    if let Some(dies) = dies {
        comes_off(dies, place, ships);
    }
    local::written(true);
    let settles = || {
        if let Some(dies) = dies {
            lies_still(ships.iter().map(Cell::get), dies, [&ANEW, &ANEW_NOT]);
        }
        pieces::are_aboard(of, ships)
    };
    let did = guard::finally(settles, || local::written(false));
    HERE.iter().zip(did).for_each(|(all, own)| {
        all.fetch_add(u64::from(own), Relaxed);
    });
    let stays = || ships.iter().map(Cell::get).filter(|&[_, place]| !bays::is_zone(place));
    stays().for_each(|[ship, dock]| GO_DOWN.add([gate::tick(), of, ship, dock]));
    let goes = |&[ship, _]: &[u64; 2]| {
        leave::here(ship).zip(dies).is_some_and(|(own, dies)| bays::goes_free(own, dies))
    };
    UNLIKE.fetch_add(stays().filter(goes).count() as u64, Relaxed);
}

/// Who is aboard `ship`, which goes into another sector of its owner, into `out`: how many, then each one's key and its dock's.
/// Also one the others do not have yet: else its owner would let go of it. The bytes, 0: nobody can say; None: no room.
pub(super) fn write(ship: Address, out: &mut [u8]) -> Option<usize> {
    let Some(found) = pieces::aboard(ship, &NOW) else {
        return Some(0);
    };
    let mut ships = 0;
    for own in &NOW[..found] {
        if let [Some(ship), Some(dock)] = own.get().map(leave::key_by_all) {
            NOW[ships].set([ship, dock]);
            ships += 1;
        }
    }
    list(&NOW[..ships], out)
}

/// These `ships` as `write` leaves them in `out`.
pub(super) fn list(ships: &[Cell<[u64; 2]>], out: &mut [u8]) -> Option<usize> {
    let words = || core::iter::once(ships.len() as u64).chain(ships.iter().flat_map(Cell::get));
    let bytes = words().count() * size_of::<u64>();
    for (to, word) in out.get_mut(..bytes)?.chunks_exact_mut(size_of::<u64>()).zip(words()) {
        to.copy_from_slice(&word.to_le_bytes());
    }
    Some(bytes)
}

/// The ships `write` has told in `bytes`, into `room`; None: nobody could say, or it is no such list.
pub(super) fn listed<'a>(bytes: &[u8], room: &'a [Cell<[u64; 2]>]) -> Option<&'a [Cell<[u64; 2]>]> {
    let mut from = Reader(bytes);
    let ships = room.get(..usize::try_from(from.long()?).ok()?)?;
    for ship in ships {
        ship.set([from.long()?, from.long()?]);
    }
    from.0.is_empty().then_some(ships)
}

/// Every PC in the record's step: the ship with the key `key` is about to go into another sector of its owner, `own`: this PC.
/// Aboard are those he told in `bytes`, and nobody else.
pub(super) fn goes(key: u64, bytes: &[u8], own: bool) {
    let Some(ships) = listed(bytes, &NOW) else {
        return count(&WITH_UNSAID);
    };
    if let Some(first) = ships.first().map(Cell::get) {
        let sum = ships
            .iter()
            .map(Cell::get)
            .fold(key, |sum, [ship, dock]| lockstep::seed(DOMAIN, sum, ship, dock, 0, 0));
        WITH.fetch_add(ships.len() as u64, Relaxed);
        WITH_SUM.fetch_add(sum, Relaxed);
        if asks::wanted() {
            let mut words = [0; NAMED];
            words[..2].copy_from_slice(&first);
            asks::of_words(b'W', key, ships.len() as u32, sum, words, 2);
        }
    }
    let did = Cell::new([0; 5]);
    let put = || did.set(pieces::go_along(key, ships));
    if own {
        // A script of his may wait for a landing or a start: it is his own work, and he tells it.
        local::by_some(|| leave::as_owner(true, put));
    } else {
        local::written(true);
        guard::finally(put, || local::written(false));
    }
    for (all, own) in WITH_HERE.iter().zip(did.get()) {
        all.fetch_add(u64::from(own), Relaxed);
    }
}

/// What `tell` says when it told that nobody is aboard.
const NOBODY: u64 = 1;

/// Somebody in the sector `sector` dies by a record of step `tick`, with those aboard whom `told` says, as `tell` gave it: X4
/// does it in the next one. With nobody aboard the sector goes on.
pub(super) fn dies_in(sector: u64, tick: u64, told: u64) {
    if told == NOBODY {
        return count(&EMPTY);
    }
    if sector == 0 || DYING.iter().any(|own| own.get() == [sector, tick]) {
        return;
    }
    let next = DYING_NEXT.get();
    DYING[next % DYING_MAX].set([sector, tick]);
    DYING_NEXT.set((next + 1) % DYING_MAX);
}

/// X4 has not killed yet, or not before step `tick`, who dies in the sector `sector`.
pub(super) fn is_dying_in(sector: u64, tick: u64) -> bool {
    DYING
        .iter()
        .map(Cell::get)
        .any(|[own, since]| own == sector && own != 0 && (since..=since + 1).contains(&tick))
}

/// This PC's sector `sector` does not move in this step: see `is_dying_in`.
pub(super) fn holds(sector: u64) -> bool {
    let holds = is_dying_in(sector, gate::tick());
    if holds {
        count(&HELD);
    }
    holds
}

/// Who went free: the `PERF_UNLIKE` row.
pub(super) fn near_fields(row: &mut Row<'_>) {
    row.u64("sown_ad_free", FREE.load(Relaxed));
    row.u64("sown_ad_let_go", LET_GO.load(Relaxed));
    row.u64("sown_ad_unlike", UNLIKE.load(Relaxed));
}

/// Who was laid into its dock anew, and who came off: the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ad_anew", ANEW.load(Relaxed)).u64("sown_ad_anew_not", ANEW_NOT.load(Relaxed));
    row.u64("sown_ad_no_zone", NO_ZONE.load(Relaxed));
    row.u64("sown_ad_off", OFF.load(Relaxed)).u64("sown_ad_off_not", OFF_NOT.load(Relaxed));
}

/// Who lay still at the last moment: the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_ad_late", LATE.load(Relaxed)).u64("sown_ad_late_not", LATE_NOT.load(Relaxed));
}

/// Nobody told anything: another session begins.
pub(super) fn forget() {
    GO_DOWN.clear();
    HEARD.iter().for_each(|own| own.of.set(0));
    DYING.iter().for_each(|own| own.set([0; 2]));
}

/// The part of the `PERF_LAST` row.
pub(super) fn last_fields(row: &mut Row<'_>) {
    row.u64("sown_ad_held", HELD.load(Relaxed));
    row.u64("sown_ad_empty", EMPTY.load(Relaxed));
}

/// Who went along between two sectors of one owner: the part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_ad_with", WITH.load(Relaxed)).u64("sown_ad_with_unsaid", WITH_UNSAID.load(Relaxed));
    row.hex64("sown_ad_with_sum", WITH_SUM.load(Relaxed));
    let names = [
        "sown_ad_with_out",
        "sown_ad_with_in",
        "sown_ad_with_absent",
        "sown_ad_with_apart",
        "sown_ad_with_lay",
    ];
    for (name, own) in names.iter().zip(&WITH_HERE) {
        row.u64(name, own.load(Relaxed));
    }
}

/// The part of the PERF_MORE row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_ad_told", TOLD.load(Relaxed));
    row.u64("sown_ad_untold", UNTOLD.load(Relaxed));
    row.u64("sown_ad_aboard", ABOARD.load(Relaxed));
    row.u64("sown_ad_broken", BROKEN.load(Relaxed));
    for (name, own) in ["sown_ad_out", "sown_ad_in", "sown_ad_absent", "sown_ad_apart"].iter().zip(&HERE) {
        row.u64(name, own.load(Relaxed));
    }
}
