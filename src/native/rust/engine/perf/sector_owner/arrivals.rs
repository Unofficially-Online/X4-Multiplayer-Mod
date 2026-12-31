//! A player who goes to a far ship in one step, by X4's teleport. Whoever flies comes through the next clusters, and
//! the sectors ahead are everybody's before the player is there (`travel`). A teleport ends anywhere, also in a sector
//! one PC works out for all: there the ships of the other PCs are where its last turn told them to be. MEASURED in
//! m70r-both, whose two ships were put into such a sector: the players' own ships were equal, eight others beside them
//! not, and the PCs parted two steps later.
//! So the player counts as being there from the click on: the owner hands the sector over, before all others. The
//! teleport waits, and is done in the first step in which nobody owns the sector. Every PC asks in the same step,
//! before it runs, and has the same answer: an owner changes by records, which all PCs do in one step. By the rule `near` the
//! sector flies from its hand-over on, while all look whether it is equal, and they are there in that step (`flies::lets_in`).
//! MEASURED by `far` (twelve hand-overs somebody waited for): 128 to 148 steps, 43 of them behind the last turn. A PC may
//! just have said that it takes the cluster, for nobody was near when it did: that record is not done when a player is
//! about to arrive there, or has (`travel`), so where the player goes is kept after the teleport, too.
//! Into a sector that is nobody's already, from far away, a player goes when their view counts there on every PC
//! (`near::is_unseen`): the next look has it, for this click says where they go.
//! Who waits is a click's (presentation/ui/menus/ui_compslot/decide.h), and a script's or a gate's warp (`jumps`).
//!
//! THE ROOM IT LEADS TO is X4's choice, where nobody named one: it takes the rooms of a station or a large ship in an order
//! it throws dice for, and throws once more for the place in the first that has one free. Every PC does the click, in the same
//! step. But in a game whose sectors have owners each PC has thrown other dice by then, and a click comes in front of the word
//! the step begins with (READING). MEASURED (docks07r-lift and docks09-lift, step 842): player 1 went to a station by the map,
//! and stood in one of its rooms on PC 1 and in another on PC 2. The scripts that heard of it had another room on each PC,
//! until the first record of where that player is (`afoot`). So the choice has a word of its own (`on_room`), made of the
//! step, the player's slot and where they go, and leaves X4's as it was. `sown_ar_rooms` (how often) and `_rooms_sum` (which
//! rooms and places) are the same on every PC, and the first above 0 says that this stands. `_rooms_words`, the words the
//! choices would have had, is each PC's own: where it is unlike the choice could have been, too.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, image, lockstep, registry, tls};

use super::events::count;
use super::{PLAN, attention, built, flies, leave, local, near, owner_now, scans, spots};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// X4 looks where a teleport ends: the player, where the room and the place in it go, the object they go to, and whether they
/// are to be at its controls.
pub(super) type RoomFn = extern "C" fn(Address, Address, Address, u8);
/// Where that stands (9.00).
pub(super) const ROOM: u32 = 0x71_43c0;
/// What the word of the choice is made of besides (`built::with_word`), with the slot: the letters X4LAROOM.
const WORD: u64 = 0x5834_4c41_524f_4f4d;

/// What the click is told: the object is not here any longer,
const GONE: i32 = -1;
/// one PC still works its sector out,
const WAITS: i32 = 0;
/// or nobody owns it.
const OPEN: i32 = 1;

/// Where a player is about to arrive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Going {
    /// The sector's key; 0: nowhere.
    pub(super) sector: u64,
    /// The step the player asked for it in first,
    pub(super) since: u64,
    /// and last.
    pub(super) last: u64,
    /// The teleport is not done yet.
    pub(super) waits: bool,
}

/// By slot.
static GOING: [Cell<Going>; PLAYERS_MAX + 1] =
    [const { Cell::new(Going { sector: 0, since: 0, last: 0, waits: false }) }; PLAYERS_MAX + 1];
/// Teleports that waited; this and the next three are the same on every PC,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// those of them that were done,
static OPENED: AtomicU64 = AtomicU64::new(0);
/// the steps all of them waited together,
static WAITED: AtomicU64 = AtomicU64::new(0);
/// and the most one took.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Rooms X4 chose with a word of their own,
static ROOMS: AtomicU64 = AtomicU64::new(0);
/// one number made of them and the places: both the same on every PC.
static ROOM_SUM: AtomicU64 = AtomicU64::new(0);
/// The words these choices would have had.
static WORDS: AtomicU64 = AtomicU64::new(0);

/// See `travel::look_anew`: nobody waits, for nobody owns a sector.
pub(super) fn look_anew() {
    GOING.iter().for_each(|own| own.set(Going::default()));
}

/// Another session begins.
pub(super) fn forget() {
    look_anew();
    let all = [&ASKED, &OPENED, &WAITED, &LONGEST, &ROOMS, &ROOM_SUM, &WORDS];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

impl Going {
    /// The same after the player asked for the sector `key` in step `now`, which has an owner (`is_owned`) or not.
    pub(super) fn asks(self, key: u64, is_owned: bool, now: u64) -> Self {
        let since = if self.waits && self.sector == key { self.since } else { now };
        Self { sector: key, since, last: now, waits: is_owned }
    }
}

/// The slots of those who go somewhere or went, the keys of the sectors and the step they asked in last, as `travel`
/// keeps where a player was seen.
pub(super) fn all() -> impl Iterator<Item = (u32, (u64, u64))> {
    let each = (1..).zip(&GOING[1..]).map(|(slot, own)| (slot, own.get()));
    each.filter(|(_, own)| own.sector != 0).map(|(slot, own)| (slot, (own.sector, own.last)))
}

/// Every PC in the same step, before it runs: the player in `slot` is to arrive at the object with the runtime ID
/// `object`.
fn arrives(slot: u32, object: u64) -> i32 {
    if !super::requested() || !PLAN.is_far() {
        return OPEN;
    }
    let Some(going) = GOING.get(slot as usize) else {
        return OPEN;
    };
    let Some(object) = registry::find(object).map(Address::of) else {
        going.set(Going::default());
        return GONE;
    };
    let key = local::any_sector_key(object.value());
    // By the rule `near` their own PC may work it out: then nobody waits.
    let is_owned = near::is_anothers(PLAN.rule(), owner_now(key), slot) && !flies::lets_in(key);
    let is_unseen = near::is_unseen(key, slot);
    let now = gate::tick();
    let before = going.get();
    let after = before.asks(key, is_owned || is_unseen, now);
    going.set(after);
    if after.waits {
        if !before.waits {
            count(&ASKED);
            if is_unseen {
                near::waits_to_be_seen();
            }
        }
        count(&WAITED);
        return WAITS;
    }
    if before.waits {
        count(&OPENED);
        LONGEST.fetch_max(now.saturating_sub(before.since), Relaxed);
    }
    OPEN
}

/// Every PC in step `now`: the player in `slot` is moved into the sector `key`, which has an owner, and waits (`jumps`).
pub(super) fn waits_for(slot: u32, key: u64, now: u64) {
    if let Some(going) = GOING.get(slot as usize) {
        going.set(going.get().asks(key, true, now));
        count(&ASKED);
    }
}

/// Every PC in step `now`: the player in `slot`, who waits for the sector `key`, still does.
pub(super) fn goes_on(slot: u32, key: u64, now: u64) {
    if let Some(going) = GOING.get(slot as usize) {
        let own = going.get();
        if own.waits && own.sector == key {
            going.set(Going { last: now, ..own });
        }
    }
}

/// Every PC after step `now`: that player is there.
pub(super) fn is_there(slot: u32, now: u64) {
    if let Some(going) = GOING.get(slot as usize) {
        let before = going.get();
        going.set(Going { last: now, waits: false, ..before });
        count(&OPENED);
        WAITED.fetch_add(now.saturating_sub(before.since), Relaxed);
        LONGEST.fetch_max(now.saturating_sub(before.since), Relaxed);
    }
}

/// The same, if that player waited (`borders`).
pub(super) fn has_come(slot: u32, now: u64) {
    if GOING.get(slot as usize).is_some_and(|going| going.get().waits) {
        is_there(slot, now);
    }
}

/// X4 looks where the teleport of the live `player` to the live `object` ends, and writes the room and the place to `to`. Every
/// PC does so in the same step: with the same dice.
pub(super) extern "C" fn on_room(player: Address, to: Address, object: Address, controls: u8) {
    let look = || {
        image::address(ROOM).as_c_fn::<RoomFn>().expect("arrivals: the room")(player, to, object, controls)
    };
    if !attention::is_on() || !gate::on_frame_thread() {
        return look();
    }
    let slot = (1..=PLAYERS_MAX as u32).rev().find(|&slot| scans::player_in(slot) == player).unwrap_or(0);
    let key = key_of(object);
    WORDS.fetch_add(tls::random_word().map_or(0, lockstep::mix), Relaxed);
    built::with_word(key, word_of(slot), || {
        look();
        0
    });
    count(&ROOMS);
    let [room, place] = [0, size_of::<usize>()].map(|at| to.offset(at).load_plain::<Address>());
    let which =
        if room.is_null() { 0 } else { spots::Ties::of(room).number(place.value()).map_or(0, |own| own + 1) };
    let sum =
        lockstep::seed(ROOM_SUM.load(Relaxed), gate::tick(), key, key_of(room), which.into(), slot.into());
    ROOM_SUM.store(sum, Relaxed);
}

/// The name all PCs have for the live object at `object`; 0: none, or there is no object.
fn key_of(object: Address) -> u64 {
    if object.is_null() { 0 } else { leave::key_by_all(attention::runtime_of(object)).unwrap_or(0) }
}

/// What the word of the choice for the player in `slot` is made of besides the step and where they go.
pub(super) fn word_of(slot: u32) -> u64 {
    WORD ^ u64::from(slot)
}

/// The part of the `PERF_NEAR` row.
pub(super) fn near_fields(row: &mut Row<'_>) {
    row.u64("sown_ar_rooms", ROOMS.load(Relaxed));
    row.hex_u64("sown_ar_rooms_sum", ROOM_SUM.load(Relaxed));
    row.hex_u64("sown_ar_rooms_words", WORDS.load(Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ar_asked", ASKED.load(Relaxed));
    row.u64("sown_ar_opened", OPENED.load(Relaxed));
    row.u64("sown_ar_waited", WAITED.load(Relaxed));
    row.u64("sown_ar_longest", LONGEST.load(Relaxed));
}

/// What a click's teleport asks.
mod to_c {
    x4::c_api_function! { [] x4sown arrives(slot: u32, object: u64) -> i32 = super::arrives(slot, object) }
}
