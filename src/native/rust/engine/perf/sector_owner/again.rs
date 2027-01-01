//! A ship of a sector that was handed over and is not open yet is put once more on every PC, as if it had crossed the border
//! (`equal`). The owner writes it down as it does one that crosses (`pieces`), and in the record's step every PC, the owner
//! too, makes its own ship what was written: what moves it, its engines and guns, its holds, its orders and what everybody
//! aboard keeps in mind. It stays where it is, and nobody begins: that comes when the sector opens.
//! MEASURED why it is done: in six games of three builds one to four ships of a sector came out of its hand-over otherwise
//! on one PC, for reasons that differ. `sown_rp_put` says how many needed it, and the goal is 0.
//! Each record says how many follow, so every PC knows the last one, also when a ship is not there.
//! In a sector that flies meanwhile (`flies`) all of them wait for the last one and are put in its step, together
//! (`pieces::put_together`): one that flies by another would else have flown by it for some steps while it was not the same
//! everywhere, and the other way round in the next round, for ever. The first one of 64 waits 8 steps so, and all are flown on
//! over the steps they waited: what that costs in the one step stands in `sown_rp_us`.
//! MORE THAN 64 GO IN GROUPS (`ends_group`), the smaller one first: each group is put in the step of its own last ship, and only
//! behind the last group do all look anew. One look for each 64 took some 75 steps each time, nearly all of them its way there
//! and back. MEASURED in test-meets-0512, where one group had a round: 282, 214, 147, 80 and 17 ships were otherwise in five
//! looks, so of those that were put nearly none was otherwise again 75 steps later, though the others flew around it otherwise
//! still. `sown_rp_many` says how many they were, `sown_rp_groups` how many groups were put.
//! THE SHIP THIS PC'S PLAYER IS IN is not written while one of that player's clicks is told and not carried out: what the click
//! did in between would be undone by the put, and paid for. The other half: `clicks_wait::has_said`, `sown_rp_clicks`.
//! IT HAS ITS TURN: when it is the next to be written no further click of that player is told until it is on its way
//! (`is_ours_next`, asked by `clicks_wait::say`). MEASURED in test-meets-0510: a click took 10 to 20 steps and a new one came
//! every 2 to 6, so one was always under way. The ship waited for up to 2,247 steps in a row, all others of its round for it, and
//! nobody looked at the sector again: of eight times that player 2 wanted in, one opened after 215 steps, one when the patience
//! was over, after 1,465, and six not at all as long as they waited, 450 steps and more.
//! THE SHIP OF ANOTHER PLAYER IS TOLD BY THEIR OWN PC. While a sector flies nobody but them can say how it is, and what its
//! owner says of it is done nowhere (`resumes::is_a_players`). MEASURED (test-pad-0514, test-meets-0514): the ship of the player
//! who had come was otherwise in every look, the owner told it five and six rounds, no PC put it, and the sector opened loud
//! behind 838 and 657 steps. So the owner ASKS for it, in a record with no piece that names the slot (`BY`), and that PC answers
//! from the step on in which the record is done (`OURS`). The owner's own ones wait until then (`is_asking`): so all come at
//! about the same time, and none is flown on for longer than in another round. The round is over when the last ship is there
//! and nobody is asked any more (`Asks`), in the same step on every PC. A player who leaves the session meanwhile is not waited
//! for. `sown_rp_asked` and `sown_rp_answers` are the same number on every PC, and `sown_on_player` stays 0 in a meeting.
//! A STATION IS TOLD SO, TOO, its guns alone and only where its sector flies (`forts`), and so is what drifts in that sector
//! (`adrift`), and the hull and shields of all in it that is no ship (`wounds`). All are put behind the ships of their group.
//! `sown_rp_absent` counts records that put nothing, and `sown_rp_absent_last` names the last four: step, whom it was about, and
//! 0: it came without a piece, for its owner could not write it down (`sown_rp_untold` there), on every PC alike; 1: this PC has
//! no such thing to put it to. A ship only one PC has (small traffic) is told to PCs without it, and goes when the sector opens:
//! then its key stands in `sown_ns_lacked_last`, too. MEASURED (boxes198-0581, step 4,100): 3 | 1 | 3, and no log said who.
//! Not covered: all else of a station, what has no pilot, and what a crossing does not tell either: whom a radar sees, how far a script
//! has come. And of the 7 to 20 steps between the writing and the put, for a ship that flies on in them: wares of a crate it
//! took are lost (pockets and money come by records of their own, `loot`), a missile it fired is aboard once more, and its
//! shields are as they were then.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, lockstep};

use super::events::count;
use super::lasts::Lasts;
use super::pieces::Waiting;
use super::records::{self, Numbers};
use super::{
    PLAN, adrift, bends, clicks_wait, equal, flies, forts, hand_models, jumps, leave, left_over, level,
    onward, owner_now, pieces, shots, travel, wounds,
};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// Ships that wait to be told, at most: some sectors stand at one time.
const SHIPS: usize = 8 * onward::SHIPS_MAX;
/// Ships of sectors that fly which wait to be put, at most; the others are put at once.
const KEPT_MOST: usize = 256;
/// Ships written down in one step, at most. MEASURED (near19-shot, 0519): with four the 43 ships of a first look were put 34 steps behind
/// it, of which eleven went by until the last one was written.
pub(super) const EACH_STEP: usize = 8;
/// Where a record with no piece says whose PC is to tell the ship, by the slot; 0: nobody's, the ship is not here.
const BY: usize = 7;
/// Why nothing was put: the record came without a piece,
const NO_PIECE: u64 = 0;
/// or what it tells of is not here.
const NOT_HERE: u64 = 1;
/// What the record of who was asked says instead of how many follow: it does not know how many are told by now.
pub(super) const ANSWER: u64 = u64::MAX;
/// Ships that are asked for, at most: each player is in one, and may have been in another one a moment ago. And what each tows.
const ASKS_MOST: usize = 4 * PLAYERS_MAX;

/// A ship the owner has to tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Due {
    /// The place of its sector in the plan,
    pub(super) place: usize,
    /// its own key,
    pub(super) ship: u64,
    /// and how many of the same sector follow.
    pub(super) follow: u64,
}

impl Due {
    /// None.
    const NOBODY: Self = Self { place: 0, ship: 0, follow: 0 };
}

/// Ships that wait to be told, in their order.
pub(super) struct Line<const N: usize> {
    /// The ships,
    all: [Cell<Due>; N],
    /// and how many.
    count: Cell<usize>,
}

impl<const N: usize> Line<N> {
    /// Nobody.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new(Due::NOBODY) }; N], count: Cell::new(0) }
    }

    /// The `ships` of the sector at `place` come behind the others, first those that are not `last`. False: they have no room,
    /// and none of them came.
    pub(super) fn add(&self, place: usize, ships: &[u64], last: impl Fn(u64) -> bool) -> bool {
        let from = self.count.get();
        let Some(room) = self.all.get(from..from + ships.len()).filter(|room| !room.is_empty()) else {
            return false;
        };
        let last = &last;
        let of = |is_last: bool| ships.iter().copied().filter(move |&ship| last(ship) == is_last);
        for (at, (to, ship)) in room.iter().zip(of(false).chain(of(true))).enumerate() {
            to.set(Due { place, ship, follow: (ships.len() - 1 - at) as u64 });
        }
        self.count.set(from + ships.len());
        true
    }

    /// The first one. None: nobody waits.
    pub(super) fn first(&self) -> Option<Due> {
        self.all[..self.count.get()].first().map(Cell::get)
    }

    /// The first one waits no longer.
    pub(super) fn drop_first(&self) {
        let count = self.count.get();
        for at in 1..count {
            self.all[at - 1].set(self.all[at].get());
        }
        self.count.set(count.saturating_sub(1));
    }

    /// Nobody waits.
    pub(super) fn clear(&self) {
        self.count.set(0);
    }
}

/// A ship the owner of its sector asked a player's PC for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ask {
    /// The place of its sector in the plan,
    place: usize,
    /// its own key,
    ship: u64,
    /// and whose PC tells it. 0: this PC, the owner, has said for them that it does not come.
    slot: u32,
    /// All others of its round have come.
    is_last: bool,
}

/// Ships that are asked for. Every PC does the same records in the same steps, so these are the same everywhere.
pub(super) struct Asks<const N: usize>([Cell<Option<Ask>>; N]);

impl<const N: usize> Asks<N> {
    /// Nobody.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(None) }; N])
    }

    /// The PC of the player `slot` is asked for the `ship` of the sector at `place`. False: there is no room.
    pub(super) fn add(&self, place: usize, ship: u64, slot: u32) -> bool {
        let free = self.0.iter().find(|own| own.get().is_none());
        free.inspect(|to| to.set(Some(Ask { place, ship, slot, is_last: false }))).is_some()
    }

    /// Those of the sector at `place`.
    fn of(&self, place: usize) -> impl Iterator<Item = (&Cell<Option<Ask>>, Ask)> {
        self.0.iter().filter_map(|at| Some((at, at.get()?))).filter(move |(_, own)| own.place == place)
    }

    /// The last ship of the round of the sector at `place` came. True: the round is over; else it is with the last answer.
    pub(super) fn ends(&self, place: usize) -> bool {
        self.of(place).fold(true, |_, (at, own)| {
            at.set(Some(Ask { is_last: true, ..own }));
            false
        })
    }

    /// The answer for the `ship` of the sector at `place` came. True: the round is over with it. None: nobody was asked for it, or it
    /// is of a round before.
    pub(super) fn answers(&self, place: usize, ship: u64) -> Option<bool> {
        let (at, own) = self.of(place).find(|(_, own)| own.ship == ship)?;
        at.set(None);
        Some(own.is_last && self.of(place).next().is_none())
    }

    /// One whose player is not among those `there` (bit slot - 1) any more, in a sector `is_ours` says yes to: its place and
    /// the ship. Each only once.
    pub(super) fn left(&self, there: u32, is_ours: impl Fn(usize) -> bool) -> Option<(usize, u64)> {
        let mut all = self.0.iter().filter_map(|at| Some((at, at.get()?)));
        let has_left = |own: &Ask| own.slot != 0 && there << 1 >> own.slot & 1 == 0 && is_ours(own.place);
        let (at, own) = all.find(|(_, own)| has_left(own))?;
        at.set(Some(Ask { slot: 0, ..own }));
        Some((own.place, own.ship))
    }

    /// Nobody in the sectors `is_one` says yes to is asked for any more.
    pub(super) fn forget(&self, is_one: impl Fn(usize) -> bool) {
        let goes = |own: &&Cell<Option<Ask>>| own.get().is_some_and(|own| is_one(own.place));
        self.0.iter().filter(goes).for_each(|own| own.set(None));
    }
}

/// The ships that are asked for,
static ASKS: Asks<ASKS_MOST> = Asks::new();
/// and those of them this PC was asked for and has not told.
static OURS: Line<ASKS_MOST> = Line::new();
/// The last ship this PC, the owner, asked for, until every PC knows; 0: none.
static LAST_ASKED: AtomicU64 = AtomicU64::new(0);

/// The ships this PC has to tell.
static LINE: Line<SHIPS> = Line::new();

/// Ships of sectors that fly, until the last one of their sector comes: its place in the plan, and what was told.
/// Every PC does the same records in the same steps, so their order is the same.
static KEPT: [Cell<Option<(usize, Waiting)>>; KEPT_MOST] = [const { Cell::new(None) }; KEPT_MOST];
/// How many they are.
static KEEPS: AtomicUsize = AtomicUsize::new(0);

/// Ships put as they were told,
static PUT: AtomicU64 = AtomicU64::new(0);
/// and what they were then, in one number: both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Records of a sector that was open already, on every PC the same.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Ships that are not here, or whose piece was none.
static ABSENT: AtomicU64 = AtomicU64::new(0);
/// The last of these: the step, the key, and `NO_PIECE` or `NOT_HERE`.
static ABSENT_LAST: Lasts<3, 4> = Lasts::new();
/// Ships that were in another zone or dock here.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Ships that were put together with others: the same on every PC.
static TOGETHER: AtomicU64 = AtomicU64::new(0);
/// Groups of them behind which others of the same round came: the same on every PC.
static GROUPS: AtomicU64 = AtomicU64::new(0);
/// Ships this PC, their owner, could not write down.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// The most ships of one sector that were otherwise at one time, when they were too many for one put: this PC's own number.
static MANY: AtomicU64 = AtomicU64::new(0);
/// Steps in which this PC's player's ship was not written for the sake of a click.
static CLICKS: AtomicU64 = AtomicU64::new(0);
/// Ships a player's PC was asked for, and answers that came, with a piece or none: both the same on every PC.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// See `ASKED`.
static ANSWERS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LINE.clear();
    OURS.clear();
    LAST_ASKED.store(0, Relaxed);
    ABSENT_LAST.clear();
    ASKS.forget(|_| true);
    let_go(|_| true);
    MANY.store(0, Relaxed);
}

/// Every PC, in the step the sector at `place` opens: what it still kept for it goes.
pub(super) fn opens(place: usize) {
    let_go(|own| own == place);
    ASKS.forget(|own| own == place);
}

/// Those that wait in the sectors `is_one` says yes to wait no longer.
fn let_go(is_one: impl Fn(usize) -> bool) {
    if KEEPS.load(Relaxed) == 0 {
        return;
    }
    let goes = |kept: &&Cell<Option<(usize, Waiting)>>| kept.get().is_some_and(|(place, _)| is_one(place));
    KEPT.iter().filter(goes).for_each(|kept| kept.set(None));
    KEEPS.store(KEPT.iter().filter(|kept| kept.get().is_some()).count(), Relaxed);
    if KEEPS.load(Relaxed) == 0 {
        pieces::none_waits();
    }
}

/// Some wait to be put with others.
pub(super) fn keeps_some() -> bool {
    KEEPS.load(Relaxed) != 0
}

/// The ship with the key `ship` was told and waits to be put with others.
pub(super) fn waits(ship: u64) -> bool {
    KEEPS.load(Relaxed) != 0
        && KEPT.iter().filter_map(Cell::get).any(|(_, own)| own.numbers[pieces::KEY] == ship)
}

/// Those kept for the sector at `place`, as each said how many `follow`, are of a round before when one comes that says so
/// too: in a round each has fewer behind it than the last. The last one of that round never came.
pub(super) fn is_anew(mut kept: impl Iterator<Item = (usize, u64)>, place: usize, follow: u64) -> bool {
    kept.any(|(own, before)| own == place && before <= follow)
}

/// The record of a ship of the sector at `place`, which flies, waits for the last one. False: there is no room, on every PC
/// alike.
fn keep(place: usize, slot: u32, numbers: &Numbers) -> bool {
    let follow = numbers[pieces::PART];
    let kept = KEPT.iter().filter_map(Cell::get).map(|(own, kept)| (own, kept.numbers[pieces::PART]));
    if follow != ANSWER && is_anew(kept, place, follow) {
        let_go(|own| own == place);
    }
    let free = KEPT.iter().find(|kept| kept.get().is_none());
    let Some((to, own)) = free.and_then(|to| Some((to, pieces::lay_aside(slot, numbers)?))) else {
        return false;
    };
    to.set(Some((place, own)));
    KEEPS.fetch_add(1, Relaxed);
    true
}

/// The ship behind which so many `follow` is the last one of its group.
pub(super) const fn ends_group(follow: u64) -> bool {
    follow.is_multiple_of(onward::SHIPS_MAX as u64)
}

/// The owner, after step `tick`: tell the ships with these keys in the sector at `place` once more. When the last one is taken in
/// every PC calls `equal::put`, all in one step. False: they are not told.
pub(super) fn tell(place: usize, keys: &[u64], tick: u64) -> bool {
    if keys.len() > onward::SHIPS_MAX {
        MANY.fetch_max(keys.len() as u64, Relaxed);
    }
    let is_flying = PLAN.named(place).is_some_and(|(key, _)| flies::is_so(key));
    let by = |ship: u64| if is_flying { leave::here(ship).map_or(0, teller) } else { 0 };
    let mut asked = [(0, 0); 2 * PLAYERS_MAX];
    let mut own = [0; equal::MOST_FLYING];
    let [mut asks, mut others] = [0; 2];
    for &ship in keys {
        let slot = by(ship);
        if let Some(to) = asked.get_mut(asks).filter(|_| slot != 0) {
            *to = (ship, slot);
            asks += 1;
        } else if let Some(to) = own.get_mut(others) {
            *to = ship;
            others += 1;
        }
    }
    // With what drifts there each player's PC tells the load on that player's rope.
    let is_drift = |&key: &u64| forts::key_of(key).is_some_and(adrift::is_named);
    let sector = PLAN.named(place).map(|(key, _)| key).filter(|_| is_flying && keys.iter().any(is_drift));
    for (to, own) in asked[asks..].iter_mut().zip(sector.into_iter().flat_map(adrift::theirs)) {
        *to = own;
        asks += 1;
    }
    let (asked, own) = (&asked[..asks], &own[..others]);
    // What this PC told about one of them is done first, or it would come behind the answer.
    if records::free() < asks || !asked.iter().all(|&(ship, _)| pieces::is_free(ship)) {
        return false;
    }
    // A player's ship last: the fewer steps it is flown on, the nearer it is to where that player has it.
    let is_theirs = |ship| leave::here(ship).is_some_and(jumps::is_their_ship);
    if !own.is_empty() && !LINE.add(place, own, is_theirs) {
        return false;
    }
    for (behind, &(ship, slot)) in (others..others + asks).rev().zip(asked) {
        let numbers = [0, 0, 0, tick, ship, place as u64, behind as u64, slot.into()];
        records::tell(records::AGAIN, &numbers);
        LAST_ASKED.store(ship, Relaxed);
    }
    true
}

/// A ship this PC asked for is not known to all yet.
fn is_asking() -> bool {
    let ship = LAST_ASKED.load(Relaxed);
    let is_so = ship != 0 && records::is_put_anew(ship);
    if !is_so {
        LAST_ASKED.store(0, Relaxed);
    }
    is_so
}

/// Whose PC tells the live `ship` in a sector that flies, by the slot; 0: its owner's, as every other ship.
pub(super) fn teller(ship: Address) -> u32 {
    whose_word(jumps::aboard(ship), level::pilot_of(ship), view_points::local_slot_now())
}

/// The slot whose PC is asked for a ship with the players `aboard` (bit slot - 1), which `pilot` flies: his, else the first
/// one's. 0: nobody is asked, for nobody is aboard, or the owner of its sector, in the slot `own`, is.
pub(super) const fn whose_word(aboard: u32, pilot: u32, own: u32) -> u32 {
    let slots = aboard << 1; // slot 0: nobody
    if slots == 0 || slots >> own & 1 == 1 {
        0
    } else if slots >> pilot & 1 == 1 {
        pilot
    } else {
        slots.trailing_zeros()
    }
}

/// After step `tick`, before this PC's message for its next input: write the next ships down, each when nothing this PC told
/// about it is on its way. One that is gone or can not be written is told as well, with no piece: the others wait for the last.
pub(super) fn write(tick: u64) {
    let is_ours =
        |place| PLAN.named(place).is_some_and(|(key, _)| owner_now(key) == view_points::local_slot_now());
    for _ in 0..EACH_STEP {
        if records::free() == 0 || !pieces::small_ones_have_way() {
            return;
        }
        if let Some((place, ship)) = ASKS.left(travel::there(), is_ours) {
            no_piece([ship, place as u64, ANSWER], tick);
            continue;
        }
        if answer(tick) {
            continue;
        }
        if is_asking() {
            return;
        }
        let Some(due) = LINE.first() else {
            return;
        };
        let stands = equal::is_standing(due.place);
        if stands && !pieces::is_free(due.ship) {
            return;
        }
        if stands && clicks_wait::has_said() && has_our_player(due.ship) {
            return count(&CLICKS);
        }
        LINE.drop_first();
        if !stands {
            continue; // it waited too long, and its sector is open
        }
        post(&due, tick);
    }
}

/// Write the ship of `due` down as it is after step `tick`.
fn post(due: &Due, tick: u64) {
    let about = [due.ship, due.place as u64, due.follow];
    let sent = pieces::post_part(records::AGAIN, tick, about, |room| {
        if let Some(sector) = wounds::key_of(due.ship) {
            return wounds::write(room, sector);
        }
        if let Some(load) = adrift::load_of(due.ship) {
            return adrift::write_load(room, load);
        }
        match forts::key_of(due.ship) {
            Some(sector) if adrift::is_named(sector) => adrift::write(room, sector),
            Some(station) => forts::write(room, station, tick),
            None => pieces::write_staying(room, due.ship, tick),
        }
    });
    if sent.is_none() {
        count(&UNTOLD);
        no_piece(about, tick);
    }
}

/// Say that the ship `about` names, as `pieces::post_part` has it, does not come.
fn no_piece([ship, place, follow]: [u64; 3], tick: u64) {
    records::tell(records::AGAIN, &[0, 0, 0, tick, ship, place, follow, 0]);
}

/// The PC that was asked, after step `tick`: write down the first ship it was asked for. True: that is done, or was too late. False:
/// it was asked for none, or that one has to wait: for what this PC told about it, or for a click.
fn answer(tick: u64) -> bool {
    let Some(due) = OURS.first() else {
        return false;
    };
    if equal::is_standing(due.place) {
        // `is_free` would end a deal aboard on this PC alone: only the owner tells of those.
        if !pieces::is_quiet(due.ship) {
            return false;
        }
        if clicks_wait::has_said() && has_our_player(due.ship) {
            count(&CLICKS);
            return false;
        }
        post(&Due { follow: ANSWER, ..due }, tick);
    }
    OURS.drop_first();
    true
}

/// The next ship to be written is one this PC's player is in, or one with theirs aboard, and its sector stands or flies still.
pub(super) fn is_ours_next() -> bool {
    let is_so = |due: Due| equal::is_standing(due.place) && has_our_player(due.ship);
    [OURS.first(), LINE.first()].into_iter().flatten().any(is_so)
}

/// The player of this PC is in the ship with this key, or in one that is docked there.
fn has_our_player(ship: u64) -> bool {
    let slots = leave::here(ship).map_or(0, jumps::aboard);
    slots << 1 >> view_points::local_slot_now() & 1 != 0 // slot 0: nobody
}

/// `piece` is no ship's: it tells the guns of a station, what drifts in the sector, or what is hurt there.
fn is_no_ships(piece: &[u8]) -> bool {
    forts::is_piece(piece) || adrift::is_piece(piece) || wounds::is_piece(piece)
}

/// Such a `piece` is put, as `pieces::put_staying` puts a ship's.
fn put_other(piece: &[u8]) -> Option<[u64; 2]> {
    match piece {
        _ if adrift::is_piece(piece) => adrift::put(piece),
        _ if wounds::is_piece(piece) => wounds::put(piece),
        _ => forts::put(piece),
    }
}

/// Do the record of a ship that its owner, or the player in it, `slot`, told once more: every PC, between two steps.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let place = numbers[pieces::MORE] as usize;
    let Some((key, _)) = PLAN.named(place).filter(|_| equal::is_standing(place)) else {
        return count(&LATE);
    };
    let [ship, follow] = [pieces::KEY, pieces::PART].map(|at| numbers[at]);
    equal::tells_anew(place, ship);
    let (steered, ways) = (hand_models::steered(), bends::others());
    let mut is_over = false;
    if follow == ANSWER {
        let Some(is_last) = ASKS.answers(place, ship) else {
            return count(&LATE);
        };
        count(&ANSWERS);
        is_over = is_last;
    }
    let is_ask = numbers[pieces::BYTES_AT] == 0 && numbers[BY] != 0;
    if is_ask {
        count(&ASKED);
        let by = numbers[BY] as u32;
        if ASKS.add(place, ship, by) && by == view_points::local_slot_now() {
            OURS.add(place, &[ship], |_| false);
        }
    } else if numbers[pieces::BYTES_AT] == 0 {
        absent(ship, NO_PIECE);
    } else if !flies::is_so(key) || !keep(place, slot, numbers) {
        let other = pieces::fetch(slot, numbers).filter(|piece| is_no_ships(piece));
        note(numbers, other.map_or_else(|| pieces::put_staying(slot, numbers), put_other));
    }
    is_over |= follow == 0 && ASKS.ends(place);
    if is_over || follow != 0 && !is_ask && ends_group(follow) {
        let all = KEPT.iter().filter_map(Cell::get).filter(|&(own, _)| own == place);
        let kept = all.clone().filter(|(_, own)| !is_no_ships(own.bytes()));
        // Answers come on top of a whole group: then these are two.
        for from in (0..KEEPS.load(Relaxed)).step_by(onward::SHIPS_MAX) {
            let some = kept.clone().skip(from).take(onward::SHIPS_MAX);
            pieces::put_together(key, some.map(|(_, own)| own), |numbers, put| {
                count(&TOGETHER);
                note(numbers, put);
            });
        }
        // Behind the ships, for they aim at those.
        for (_, own) in all.filter(|(_, own)| is_no_ships(own.bytes())) {
            note(&own.numbers, put_other(own.bytes()));
        }
        let_go(|own| own == place);
        if is_over {
            equal::put(place);
        } else {
            count(&GROUPS);
        }
    }
    hand_models::looked(steered);
    bends::looked(ways);
}

/// The ship of a record with these `numbers` was put: what it is now, and whether it was in another zone or dock; None: it
/// was not.
fn note(numbers: &Numbers, put: Option<[u64; 2]>) {
    left_over::put(numbers[pieces::KEY]);
    let Some([mark, moved]) = put else {
        return absent(numbers[pieces::KEY], NOT_HERE);
    };
    count(&PUT);
    shots::put(numbers[pieces::KEY]);
    MOVED.fetch_add(moved, Relaxed);
    SUM.store(sum(SUM.load(Relaxed), numbers[pieces::KEY], gate::tick(), mark), Relaxed);
}

/// Nothing was put for the record about `key`, and `why`.
fn absent(key: u64, why: u64) {
    count(&ABSENT);
    ABSENT_LAST.add([gate::tick(), key, why]);
}

/// `before` with one ship more, that was put in step `tick` and is `mark` then.
pub(super) const fn sum(before: u64, ship: u64, tick: u64, mark: u64) -> u64 {
    lockstep::mix(lockstep::mix(lockstep::mix(before ^ ship) ^ tick) ^ mark)
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rp_put", PUT.load(Relaxed));
    row.hex64("sown_rp_sum", SUM.load(Relaxed));
    row.u64("sown_rp_late", LATE.load(Relaxed));
    row.u64("sown_rp_absent", ABSENT.load(Relaxed));
    row.u64("sown_rp_moved", MOVED.load(Relaxed));
    row.u64("sown_rp_together", TOGETHER.load(Relaxed));
    row.u64("sown_rp_us", pieces::together_us());
    row.u64("sown_rp_many", MANY.load(Relaxed));
    row.u64("sown_rp_untold", UNTOLD.load(Relaxed));
    row.u64("sown_rp_clicks", CLICKS.load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    ABSENT_LAST.field(row, "sown_rp_absent_last");
}

/// The part of the `PERF_HANDS` row.
pub(super) fn group_fields(row: &mut Row<'_>) {
    row.u64("sown_rp_groups", GROUPS.load(Relaxed));
    row.u64("sown_rp_asked", ASKED.load(Relaxed)).u64("sown_rp_answers", ANSWERS.load(Relaxed));
}
