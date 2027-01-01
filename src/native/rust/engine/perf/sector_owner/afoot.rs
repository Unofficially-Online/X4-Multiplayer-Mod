//! Where a player on foot is, for all PCs. X4 moves who walks with the shapes of the room around them, and only near a player
//! are there any. By the rule `near` a player's own place is near on that player's PC alone. So in a sector with an owner a
//! player walked through the ship there and stood still at the seat on every other PC. MEASURED (docks06-walk, 0506): from the
//! step they got up in both players were some ten metres from where the other PC had them, for 1,100 steps. A script every PC
//! runs asks which room a player is in, how far something is from them, and where to put the next thing: it heard another
//! answer on each PC. And when the sector is everybody's again, because players meet, that player stands elsewhere on each.
//!
//! So that player's own PC says where they are, as it does for a ship they fly (`flown`), in the steps between: the room, the
//! place there and how fast they go. From the step it is done in, scripts hear that on every PC, the player's own too (`seen`,
//! `other`, `on_word`), and the other PCs put their copy there. On the player's own PC nothing is moved: their steps, rooms and
//! prompts are X4's, at once. Another room is told in front of what the scripts hear of that step (`say`, before
//! `happened::say`), so no script hears of a change of rooms and finds the player in the old one.
//! Until the first such record is there, some steps after they got up, a player is in the middle of the room they got up in.
//! That is the same on every PC, which the place X4 has them at in that step is not: MEASURED, up to 0.74 m of height. Who was on
//! foot before their sector got its owner begins where they stood (`was_afoot`).
//! A script every PC runs that puts a player somewhere itself begins this anew (`is_put`): it may ask the next moment. So does a
//! teleport (`is_sent`): every PC takes the player there in the same step, and it may lead into everybody's sector, where they
//! would be put back to where they had been told before it (found by share-audit, 26 Dec, READING). A lift and a transporter do
//! not: only that player's own PC knows what they stand on, so they are told as another room.
//!
//! WHEN THE SECTOR IS EVERYBODY'S AGAIN every PC puts them where they were told last, their own PC too (`meet`): that sets them
//! back by as far as they came since, once, for from then on every PC works out the same steps. `sown_af_back` says how far in
//! millimetres at most. Nobody is set back who stands still. X4 goes on from more than the place: how high the eyes are, whether
//! they crouch and whether they run is told with it, and all else begins anew on every PC, the body the player walks with too
//! (players/slots/pilot_join_modules/walk.h; found by share-audit, 26 Dec, READING) and what X4's update keeps with the keys
//! (pilot_foot_slots/bank.h; found by share-sweep, 26 Dec, READING). Of whom nothing was told yet the first record is waited
//! for (`sown_af_bare` steps).
//!
//! THAT X4 HAS THEM COME INTO THE ROOM THEY ARE PUT IN IS NO NEWS (`is_silent`): their own PC heard it from X4 as they went
//! there, and tells it. MEASURED (docks09-lift, 0509): player 1 rode a lift, and in the step PC 2 put them into the other room
//! (1,197) X4 told all scripts there so, on PC 2 alone, one of them took a shared number, and the worlds parted; the word of
//! PC 1 came on both in 1,205. For players 2 to 8 our own part of the change says nothing then (`pfbody_room_hushed`).
//!
//! ON THE OTHER PCs THERE IS NOTHING TO WALK ON, so X4 is not asked to (`is_elsewhere`): not at each step
//! (`players/on_foot/pilot_foot_slots/update.h`), and not when somebody gets up (`on_stand`). MEASURED (docks06-foot, 0506):
//! player 2 got up, on PC 1 the zone had no physics, so X4 made no body for them; but the room had its shapes, so X4 went on and
//! read through the missing one (0xd82e94). For players 2 to 8 we ended the game there (reason 185, slot_stand_fault); with
//! player 1 nobody would have caught it. X4's update of every step does the same, so in everybody's sector both are asked only
//! where the zone has its physics (`sown_af_bodiless` times without: goal 0). What that update writes among the keys and the
//! sticks is that PC's alone as long, and the step check leaves it out (players/on_foot/pilot_foot/receipt.h).
//!
//! WHO SITS DOWN GOES TO THE SEAT. X4 takes its own player there in a second, and only on a PC that has something near them; players
//! 2 to 8 it takes nowhere. MEASURED (docks10-alone, 0510): player 1 sat down in 1,230, and scripts heard them 12.1 m off on PC 2,
//! where they had stood last, for as long as the sector had its owner; docks09-lift from 4,080 on the same. So every PC but player
//! 1's own has them at the seat at once (`sits`, players/on_foot/pilot_foot_slots/update.h), and until X4 is there, too, scripts
//! hear on every PC where they stood last (`is_on_way`): 1.25 s of the game, 8 steps at least. When the sector is everybody's
//! before that, they are at the seat at once on every PC. So is who came to the seat by a teleport, or a script's word: of the room
//! they are in since nothing was told, and the one before may lie in another sector.
//!
//! WHO IS MEANT INSIDE A PLAYER'S SCOPE. Players 2 to 8 get their events, and their scripts run, while X4 has that player as
//! its own, so its own is not player 1 then (`scans::player_in`). MEASURED (docks12-foot, 0512, and seven more games): player 1
//! was on foot in a station, player 2 took the map's teleport into a docked ship in 888 and was back in the old one in 891.
//! READING: the teleport began the walk of player 1 anew (`is_sent`). Of player 2 the old room stayed told, where they went
//! was everybody's, and in the next step every PC put them where they were told last. In the same way a script of player 2
//! heard the room of player 1, and player 2 was not put on the floor as they got up (`on_stand`). `sown_af_scoped`, how often
//! another player was meant there while player 1 was on foot, is each PC's own, and above 0 it says that this stands.
//!
//! WHO COMES FROM EVERYBODY'S SECTOR ON FOOT IS TOLD IN THE SAME STEP (`came`), not only behind it (`look`). MEASURED (recorded
//! game X1 on 0536, step 2,892): player 2 stood in a ship in everybody's sector and clicked on the seat of their own, which lay
//! in a sector with an owner. They were taken there in the replay of the clicks (`pfbody_walk_home`). The place X4 makes of that
//! goes by where that ship is, which was kilometres apart on the two PCs, as it may be there. The step check took it in and scripts
//! heard it, both in this one step. So behind the replay every PC looks who came, whatever way took them, and behind a teleport
//! and a script's word too. `sown_af_came`, the same on every PC: above 0 it says that this stands.
//!
//! A PLACE FAR OUTSIDE THE ROOM IS NOT TOLD (`is_far`). MEASURED (the same game, 2,897 to 2,899): some steps long their own PC
//! had them 270,000 km from that room, by the way between the two sectors, told it, and scripts heard it on every PC. Until a
//! place in the room is there scripts hear its middle. `sown_af_far`, how often, is each PC's own.
//!
//! `sown_af_seats`, how often that began, is the same on every PC, and above 0 it says that this stands. `sown_af_seated`, how often
//! somebody was taken to the seat here, is each PC's own: above 0 where player 1 is another PC's.
//! `sown_af_done`, `_sum`, `_begun`, `_old`, `_late`, `_asks`, `_ask_sum`, `_met`, `_bare`, `_puts` and `_sent` are the same on
//! every PC, and the first above 0 says that this stands. `sown_af_told`, `_moved`, `_rooms`, `_other`, `_back`, `_stood` and
//! `_hushed` are each PC's own.
//! `sown_af_nowhere` (a room that is not here), `_nameless` (a room nobody else knows) and `_stuck` (X4 did not take the player
//! into the room): goal 0.
//! Not covered: a script's search for what is closest to a player goes by where each PC has them. Whoever is pushed by a player
//! while their set-back is due.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::script_property_number::proposed as property;
use x4::data::{component, movement_controller, script_event_handler};
use x4::math::sqrtf;
use x4::{Address, Cell, Row, gate, guard, lockstep, registry};

use super::events::{self, count};
use super::flown::{flight_in, is_same, numbers_of, read_after};
use super::records::{self, AFOOT, NUMBERS, Numbers};
use super::told::{self, Flight};
use super::trade::sites::{self, Site};
use super::was_afoot::{self, Noted};
use super::{Decides, ahead, answers, attention, decides, leave, local, looks, persons, pilot, scans};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::camera::fpc_base;
use crate::players::missions::mission_owners;

/// It is told in every second step, in those a player's ship is not told in (`flown`).
const EVERY: u64 = 2;
/// Steps after which the same is told once more.
const AGAIN: u64 = 30;
/// Who sat down is at the seat by then, in seconds of the game: X4 takes one, and begins a step or two later.
const TO_SEAT: f64 = 1.25;
/// Not before so many steps, for with SETA a step can be a third of a second.
const SEAT_STEPS: u64 = 8;
/// Steps after which it goes before all other records of a message.
const LONG: u64 = 8;
/// Where a record has how the player stands (`Doors::stance`), with the slot,
const STANCE: usize = 0;
/// and the key of the room.
const ROOM: usize = 1;
/// Nobody is so many metres from the room they are in: that is the way between two sectors.
const FAR: f32 = 100_000.0;
/// X4's words for somebody who comes into another room, or onto another ship or station.
const SILENT: [u32; 2] = [0x4a6, 0x4a4];
/// The random word's domain of the sums, "X4LAFOOT".
const DOMAIN: u64 = 0x5834_4c41_464f_4f54;

/// What C does with a player on foot (players/on_foot/pilot_foot_body/told_place.h), each for a slot.
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// They are on foot: the same on every PC.
    walking: extern "C" fn(u32) -> i32,
    /// How the player at this address stands: the eyes' height, a float, in the upper half, 0x100: crouched, 0x200: they run.
    stance: extern "C" fn(u32, usize) -> u64,
    /// In their scope: they go into this room by X4's own way, to this place there, and stand still like that; how they
    /// moved before is forgotten. 0: X4 did not take them there.
    put: extern "C" fn(u32, usize, usize, *const f32, u64) -> i32,
    /// X4 has something to stand on here for whom this walking controller moves.
    has_ground: extern "C" fn(usize) -> i32,
}

/// See `Doors`. None: nobody walks.
static DOORS: Cell<Option<Doors>> = Cell::new(None);

/// X4 puts who stands up on the floor there: the walking controller, and whether that player was brought here.
pub(super) type StandFn = extern "C" fn(Address, usize);
/// X4 works out a word such as `player` with the property behind it, for a script: which word, the property, where the answer
/// goes.
pub(super) type WordFn = extern "C" fn(u32, usize, usize) -> usize;

/// A player on foot of whom every PC hears what was told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Walk {
    /// Since which step.
    pub(super) since: u64,
    /// The runtime ID of the room they were in then.
    pub(super) room: u64,
    /// The newest record of them since then; without a room there is none yet.
    pub(super) told: Numbers,
    /// The step that one was read after.
    pub(super) read: u64,
    /// Where they stood in that room when it began, if all PCs know that (`was_afoot`).
    pub(super) first: Option<[f32; 16]>,
}

impl Walk {
    /// Nothing is told yet of who was in `room` in step `since`.
    pub(super) const fn begins(since: u64, room: u64) -> Self {
        Self { since, room, told: [0; NUMBERS], read: since, first: None }
    }

    /// A record of them was done.
    pub(super) const fn is_told(&self) -> bool {
        self.told[ROOM] != 0
    }

    /// The runtime ID here of the room they count as in. `here`: what the shared key of a thing is on this PC.
    pub(super) fn room_now(&self, here: impl FnOnce(u64) -> u64) -> u64 {
        if self.is_told() { here(self.told[ROOM]) } else { self.room }
    }

    /// The same with the record `numbers`, which was read after step `read`. None: it is older than what is known.
    pub(super) fn hears(&self, numbers: &Numbers, read: u64) -> Option<Self> {
        (read >= self.read).then_some(Self { told: *numbers, read, ..*self })
    }
}

/// The players on foot in a sector with an owner, slot 1 first. The same on every PC but for the runtime IDs.
static WALKS: [Cell<Option<Walk>>; PLAYERS_MAX] = [const { Cell::new(None) }; PLAYERS_MAX];
/// Which of them there are, bit slot - 1: the cheap look first.
static WHO: AtomicU32 = AtomicU32::new(0);
/// The step in which each of them was seen to sit, and the game's time then. The same on every PC.
static SAT: [Cell<Option<(u64, f64)>>; PLAYERS_MAX] = [const { Cell::new(None) }; PLAYERS_MAX];
/// Whose way to the seat is to end at once, bit slot - 1.
static AT_ONCE: AtomicU32 = AtomicU32::new(0);
/// The step in which players were put where they were told, for everybody, at last,
static MET_AT: AtomicU64 = AtomicU64::new(0);
/// and which, bit slot - 1: the same on every PC.
static MET_WHO: AtomicU32 = AtomicU32::new(0);
/// What this PC told last, and in which step.
static LAST: Cell<(Numbers, u64)> = Cell::new(([0; NUMBERS], 0));

/// Records of this PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and looks at a player in a room that has no name for the others.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Looks at a player whose place was not in their room.
static FAR_OFF: AtomicU64 = AtomicU64::new(0);
/// Records done, of every slot,
static DONE: AtomicU64 = AtomicU64::new(0);
/// one number made of them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// those that were read before the newest one,
static OLD: AtomicU64 = AtomicU64::new(0);
/// and those of somebody who sits by now, or is in everybody's sector: all the same on every PC.
static LATE: AtomicU64 = AtomicU64::new(0);
/// How often a player began to be told so: the same on every PC.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// Records and questions whose room is not here.
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// Times this PC put its copy of a player somewhere,
static MOVED: AtomicU64 = AtomicU64::new(0);
/// into another room,
static ROOMS: AtomicU64 = AtomicU64::new(0);
/// and those X4 did not take there.
static STUCK: AtomicU64 = AtomicU64::new(0);
/// Questions of a script every PC runs that were answered by what was told,
static ASKS: AtomicU64 = AtomicU64::new(0);
/// one number made of them: the same on every PC.
static ASK_SUM: AtomicU64 = AtomicU64::new(0);
/// Words that this PC would have worked out with another room.
static OTHER: AtomicU64 = AtomicU64::new(0);
/// Players put where they were told as their sector became everybody's,
static MET: AtomicU64 = AtomicU64::new(0);
/// and steps in which one of whom nothing had been told waited for it: both the same on every PC.
static BARE: AtomicU64 = AtomicU64::new(0);
/// How far that set this PC's own player back, at most, in millimetres.
static BACK: AtomicU64 = AtomicU64::new(0);
/// Times a script put a player somewhere: the same on every PC.
static PUTS: AtomicU64 = AtomicU64::new(0);
/// Times a teleport took a player on foot into another room: the same on every PC.
static SENT: AtomicU64 = AtomicU64::new(0);
/// Times a player on foot came into a sector with an owner within a step: the same on every PC.
static CAME: AtomicU64 = AtomicU64::new(0);
/// Times somebody got up on this PC where there is nothing to stand on.
static STOOD: AtomicU64 = AtomicU64::new(0);
/// Frames in which a player was to walk, or to get up, in everybody's sector and this PC had no physics there.
static BODILESS: AtomicU64 = AtomicU64::new(0);
/// X4 takes a player into the room this PC puts them in.
static PUTTING: AtomicBool = AtomicBool::new(false);
/// Words of X4's that a player came into the room they were put in, for one script each.
static HUSHED: AtomicU64 = AtomicU64::new(0);

/// Times another player than player 1, who is told, was asked for as X4's own.
static SCOPED: AtomicU64 = AtomicU64::new(0);
/// Times one of them sat down: the same on every PC.
static SEATS: AtomicU64 = AtomicU64::new(0);
/// Times this PC took somebody to the seat.
static SEATED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    WALKS.iter().for_each(|own| own.set(None));
    SAT.iter().for_each(|own| own.set(None));
    WHO.store(0, Relaxed);
    AT_ONCE.store(0, Relaxed);
    MET_AT.store(0, Relaxed);
    MET_WHO.store(0, Relaxed);
    LAST.set(([0; NUMBERS], 0));
    for own in [
        &DONE, &SUM, &OLD, &LATE, &BEGUN, &ASKS, &ASK_SUM, &MET, &BARE, &PUTS, &SENT, &SEATS, &SEATED,
        &SCOPED, &CAME,
    ] {
        own.store(0, Relaxed);
    }
}

/// The runtime ID of the live object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// What the live object at `object` is in.
fn parent_of(object: Address) -> Address {
    object.offset(component::PARENT.offset).load_plain::<Address>()
}

/// The player at `player` is in a sector with an owner.
fn has_owner(player: Address) -> bool {
    decides(local::sector_key(player.value())) != Decides::Everyone
}

/// The player of `slot` is one of those who are told: the same on every PC.
pub(super) fn is_one(slot: u32) -> bool {
    (1..=PLAYERS_MAX as u32).contains(&slot) && WHO.load(Relaxed) & 1 << (slot - 1) != 0
}

/// The player of `slot` is on foot: the same on every PC.
pub(super) fn is_walking(slot: u32) -> bool {
    DOORS.get().is_some_and(|doors| (doors.walking)(slot) != 0)
}

/// A player on foot counts as in the room with the runtime ID `room`, for everybody: the same on every PC.
pub(super) fn has_player(room: u64) -> bool {
    let is_there = |walk: Walk| walk.room_now(leave::runtime_of) == room;
    room != 0 && WHO.load(Relaxed) != 0 && WALKS.iter().filter_map(Cell::get).any(is_there)
}

/// The ship or station the player of `slot` counts as in for everybody while they are told on foot: the same on every PC, also
/// while a lift or a transporter has them somewhere else on their own PC already. None: they are not, or their room is not here.
pub(super) fn aboard(slot: u32) -> Option<Address> {
    let walk = WALKS.get((slot as usize).checked_sub(1)?)?.get()?;
    let room = registry::find(walk.room_now(leave::runtime_of)).map(Address::of)?;
    attention::chain(room).find(|&own| pilot::has_posts(own))
}

/// The one of the slots in `who`, bit slot - 1, in which `in_slot` has `player`.
pub(super) fn slot_among(who: u32, player: Address, in_slot: impl Fn(u32) -> Address) -> Option<u32> {
    (1..=PLAYERS_MAX as u32).find(|&slot| who & 1 << (slot - 1) != 0 && in_slot(slot) == player)
}

/// The slot of the live player at `player`, one of those who are told.
fn slot_of(player: Address) -> Option<u32> {
    let who = WHO.load(Relaxed);
    if who == 0 || player.is_null() {
        return None;
    }
    let slot = slot_among(who, player, scans::player_in);
    let is_scoped = who & 1 != 0 && slot != Some(1) && scans::x4s_player() == player;
    SCOPED.fetch_add(is_scoped.into(), Relaxed);
    slot
}

/// `player` of slot `slot` begins to be told so, in the room they are in.
fn begin(slot: u32, player: Address) {
    let room = parent_of(player);
    if let Some(own) = WALKS.get(slot as usize - 1).filter(|_| !room.is_null()) {
        let (tick, room) = (gate::tick(), runtime_of(room));
        own.set(Some(Walk { first: was_afoot::begins(slot, room, tick), ..Walk::begins(tick, room) }));
        SAT[slot as usize - 1].set(None);
        AT_ONCE.fetch_and(!(1 << (slot - 1)), Relaxed);
        WHO.fetch_or(1 << (slot - 1), Relaxed);
        count(&BEGUN);
        if slot == view_points::local_slot_now() {
            LAST.set(([0; NUMBERS], 0));
        }
    }
}

/// Every PC, after each step and as soon as a sector is everybody's: who is told so from now on, and who no longer.
pub(super) fn look() {
    let is_on = attention::is_on();
    if !is_on && WHO.load(Relaxed) == 0 {
        return;
    }
    for (slot, own) in (1..).zip(&WALKS) {
        let player = scans::player_in(slot);
        let is_afoot = !player.is_null() && is_walking(slot);
        let is_told = is_on && !player.is_null() && has_owner(player);
        match own.get() {
            None if is_afoot && is_told => begin(slot, player),
            Some(_) if is_afoot && is_told => SAT[slot as usize - 1].set(None),
            Some(walk) if is_afoot => meet(slot, player, &walk),
            Some(walk) if is_told && walk.is_told() && is_on_way(slot) => {}
            Some(_) => {
                end(slot);
                AT_ONCE.fetch_or(1 << (slot - 1), Relaxed); // who sits is there now, on every PC
            }
            None => {}
        }
    }
}

/// How `player` of slot `slot` stands now.
fn standing(slot: u32, player: Address) -> Option<Noted> {
    let Some(flight) = mission_owners::as_player(slot, || told::flight_of(player)) else {
        was_afoot::refused();
        return None;
    };
    let flight = flight.filter(|own| !is_far(&own.pose))?;
    Some(Noted { tick: gate::tick(), room: flight.parent, pose: flight.pose })
}

/// Every PC, between two steps: the sector with the shared key `sector` is everybody's and is about to get an owner. Who is on foot
/// there begins where they stand now.
pub(super) fn gets_owner(sector: u64) {
    if !attention::is_on() {
        return;
    }
    for (slot, _) in (1..).zip(&WALKS).filter(|(_, own)| own.get().is_none()) {
        let player = scans::player_in(slot);
        if !player.is_null() && is_walking(slot) && local::sector_key(player.value()) == sector {
            was_afoot::note(slot, standing(slot, player));
        }
    }
}

/// Every PC in the same step: the live object at `object` is put somewhere. Where it stood before counts no more.
fn is_moved(object: Address) {
    if was_afoot::is_any()
        && let Some(slot) = slot_among(u32::MAX, object, scans::player_in)
    {
        was_afoot::note(slot, None);
    }
}

/// Those of the slots 1 to 8, bit slot - 1, who are not in `who` and `is_there`.
pub(super) fn newcomers(who: u32, is_there: impl Fn(u32) -> bool) -> u32 {
    (1..=PLAYERS_MAX as u32)
        .filter(|&slot| who & 1 << (slot - 1) == 0 && is_there(slot))
        .fold(0, |all, slot| all | 1 << (slot - 1))
}

/// Every PC, in the same place of a step: who came on foot from everybody's sector into one with an owner is told so from now
/// on, for the rest of this step.
pub(super) fn came() {
    if !attention::is_on() {
        return;
    }
    let is_there = |slot: u32| {
        let player = scans::player_in(slot);
        !player.is_null() && is_walking(slot) && has_owner(player)
    };
    let new = newcomers(WHO.load(Relaxed), is_there);
    for slot in (1..=PLAYERS_MAX as u32).filter(|slot| new & 1 << (slot - 1) != 0) {
        count(&CAME);
        begin(slot, scans::player_in(slot));
    }
}

/// Every PC after a step: the player of `slot`, who was told so, sits, and X4 may still take them to the seat on their own PC.
fn is_on_way(slot: u32) -> bool {
    let (sat, tick) = (&SAT[slot as usize - 1], gate::tick());
    let Some(now) = ahead::now() else { return false };
    let Some((step, time)) = sat.get() else {
        sat.set(Some((tick, now)));
        count(&SEATS);
        return true;
    };
    !has_come(tick.saturating_sub(step), now - time)
}

/// Who sat down so many `steps` and `seconds` ago is at the seat.
pub(super) fn has_come(steps: u64, seconds: f64) -> bool {
    steps >= SEAT_STEPS && seconds >= TO_SEAT
}

/// The player of `slot` is not told so any longer.
fn end(slot: u32) {
    SAT[slot as usize - 1].set(None);
    WALKS[slot as usize - 1].set(None);
    WHO.fetch_and(!(1 << (slot - 1)), Relaxed);
}

/// Every PC: `player` of slot `slot` was told so and walks in everybody's sector now. All put them where they were told last.
/// Nothing was told yet: the other PCs wait for the first record as before, and do it then (`go`).
fn meet(slot: u32, player: Address, walk: &Walk) {
    if !walk.is_told() {
        return count(&BARE);
    }
    end(slot);
    count(&MET);
    let who = if MET_AT.swap(gate::tick(), Relaxed) == gate::tick() { MET_WHO.load(Relaxed) } else { 0 };
    MET_WHO.store(who | 1 << (slot - 1), Relaxed);
    let Some((room, flight)) = place(walk) else {
        return count(&NOWHERE);
    };
    if slot == view_points::local_slot_now()
        && let Some(now) = told::flight_of(player).filter(|now| now.parent == flight.parent)
    {
        BACK.fetch_max(millimetres(&now.pose, &flight.pose), Relaxed);
    }
    put(slot, player, room, &flight, walk.told[STANCE]);
}

/// `put` takes a player into the room they were told in: no script hears what X4 raises for it (`is_silent`). READING: the room's
/// event is handed out inside that call (0x553660, 0x99a3f0).
pub(super) fn quietly<R: Default>(put: impl FnOnce() -> R) -> R {
    PUTTING.store(true, Relaxed);
    guard::finally(put, || PUTTING.store(false, Relaxed))
}

/// The event `script` is about to hear says that a player came into another room, for this PC puts them there (`quietly`), or
/// while every PC puts them where they were told last: X4 raises it where they were elsewhere, on some PCs alone. What scripts
/// knew of them is that place.
pub(super) fn is_silent(script: Address) -> bool {
    if PUTTING.load(Relaxed) {
        count(&HUSHED);
        return true;
    }
    let met = MET_AT.load(Relaxed);
    if met == 0 || gate::tick() > met + 1 {
        return false;
    }
    let keyword = script.offset(script_event_handler::EVENT_ID).read::<u32>();
    if !keyword.is_some_and(|keyword| SILENT.contains(&keyword)) {
        return false;
    }
    let who = MET_WHO.load(Relaxed);
    let is_one = |own: Address| {
        (1..=PLAYERS_MAX as u32).any(|slot| who & (1 << (slot - 1)) != 0 && scans::player_in(slot) == own)
    };
    let is_silent = events::about(script).is_some_and(|(_, own)| is_one(own));
    HUSHED.fetch_add(is_silent.into(), Relaxed);
    is_silent
}

/// This place is none in the room it is said to be in.
pub(super) fn is_far(pose: &[f32; 16]) -> bool {
    !pose[..3].iter().all(|way| way.abs() < FAR)
}

/// How far it is from one place to the other, in millimetres.
pub(super) fn millimetres(one: &[f32; 16], other: &[f32; 16]) -> u64 {
    let ways = one[..3].iter().zip(&other[..3]).map(|(one, other)| one - other);
    let square: f32 = ways.map(|way| way * way).sum();
    (sqrtf(square) * 1_000.0) as u64
}

/// Where a script hears this player is: the room, and how they stand in it. None: the room is not here.
fn place(walk: &Walk) -> Option<(Address, Flight)> {
    let runtime = walk.room_now(leave::runtime_of);
    let room = registry::find(runtime).map(Address::of)?;
    let nothing =
        Flight { pose: walk.first.unwrap_or(Flight::MIDDLE), speed: [0.0; 8], parent: 0, duty: 0, dock: 0 };
    let flight = if walk.is_told() { flight_in(&walk.told) } else { nothing };
    Some((room, Flight { parent: runtime, ..flight }))
}

/// This PC's copy of `player` in slot `slot` goes into `room`, to the place of `flight`, and stands as `stance` says.
fn put(slot: u32, player: Address, room: Address, flight: &Flight, stance: u64) {
    let Some(doors) = DOORS.get() else { return };
    let is_other = parent_of(player) != room;
    let is_in = || (doors.put)(slot, player.value(), room.value(), flight.pose.as_ptr(), stance);
    if quietly(|| mission_owners::as_player(slot, is_in)) == Some(1) {
        count(&MOVED);
        ROOMS.fetch_add(is_other.into(), Relaxed);
    } else {
        count(&STUCK);
    }
}

/// What this PC has to say of its own player after step `tick`. None: that player is not told so, or in a room without a name.
fn write(tick: u64) -> Option<Numbers> {
    let slot = view_points::local_slot_now();
    WALKS.get((slot as usize).checked_sub(1)?)?.get()?;
    if !is_walking(slot) {
        return None; // on the way to the seat
    }
    let player = scans::player_in(slot);
    let flight = mission_owners::as_player(slot, || told::flight_of(player)).flatten()?;
    if is_far(&flight.pose) {
        count(&FAR_OFF);
        return None;
    }
    let Some(room) = leave::key_told(flight.parent) else {
        count(&NAMELESS);
        return None;
    };
    let stance = DOORS.get().map_or(0, |doors| (doors.stance)(slot, player.value()));
    numbers_of([stance | u64::from(slot), room, local::sector_key(player.value())], &flight, tick)
}

/// After each step, before anything of it is told to scripts: this PC's player has come into another room.
pub(super) fn say() {
    if WHO.load(Relaxed) == 0 {
        return;
    }
    let tick = gate::tick();
    if let Some(numbers) = write(tick).filter(|own| own[ROOM] != LAST.get().0[ROOM])
        && records::tell_first(AFOOT, &numbers)
    {
        went(&numbers, tick);
    }
}

/// Before this PC's message of step `tick`: what it has to say of its player.
pub(super) fn due(tick: u64) -> Option<Numbers> {
    if WHO.load(Relaxed) == 0 || tick.is_multiple_of(EVERY) {
        return None;
    }
    let numbers = write(tick)?;
    let (last, when) = LAST.get();
    (!is_same(&numbers, &last) || tick >= when + AGAIN).then_some(numbers)
}

/// It has waited for long.
pub(super) fn waits_long(tick: u64) -> bool {
    tick > LAST.get().1 + LONG
}

/// `numbers` are told in step `tick`.
pub(super) fn went(numbers: &Numbers, tick: u64) {
    LAST.set((*numbers, tick));
    count(&TOLD);
}

/// Every PC in the same step: the player of `slot` is where this record says, for every script; the other PCs put their copy
/// there.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let all = numbers.iter().fold(DOMAIN, |all, &own| lockstep::mix(all ^ own));
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), u64::from(slot), all, 0, 0), Relaxed);
    count(&DONE);
    let Some((own, walk)) = (slot as usize)
        .checked_sub(1)
        .and_then(|at| WALKS.get(at))
        .and_then(|own| own.get().map(|walk| (own, walk)))
    else {
        return count(&LATE);
    };
    let Some(walk) = walk.hears(numbers, read_after(numbers, gate::tick())) else {
        return count(&OLD);
    };
    own.set(Some(walk));
    let player = scans::player_in(slot);
    if player.is_null() || !is_walking(slot) {
        return; // who sits is at the seat here
    }
    if !has_owner(player) {
        return meet(slot, player, &walk); // the first word of them, and they are everybody's by now
    }
    let Some((room, flight)) = place(&walk) else {
        return count(&NOWHERE);
    };
    if slot != view_points::local_slot_now() {
        put(slot, player, room, &flight, numbers[STANCE]);
    }
}

/// X4 has put the live object at `object` into another room. When that is a player and a script did it that every PC runs, they
/// are there for everybody now.
fn is_put(object: Address) {
    if !told::is_outside() || !told::is_common() {
        return;
    }
    is_moved(object);
    if let Some(slot) = slot_of(object) {
        count(&PUTS);
        begin(slot, object);
    } else {
        came();
    }
}

/// Every PC in the same step: X4 had a teleport for the live player at `object`, to `room`. When they are there, they are there
/// for everybody now. READING: no script of a ship or a station has one for a player.
fn is_sent(object: Address, room: Address) {
    if room.is_null() || parent_of(object) != room {
        return;
    }
    is_moved(object);
    if let Some(slot) = slot_of(object) {
        count(&SENT);
        begin(slot, object);
    } else {
        came();
    }
}

/// The player of slot `slot` is moved by another PC: here X4 has nothing for them to walk on. So is one who is everybody's by
/// now and of whom nothing was told yet.
fn is_elsewhere(slot: u32) -> bool {
    attention::is_on() && slot != view_points::local_slot_now() && {
        let player = scans::player_in(slot);
        !player.is_null() && (is_one(slot) || has_owner(player))
    }
}

/// Whether X4 moves the walking player of slot `slot` here. 0: yes, 1: no, 2: only where it has physics for them.
fn stays(slot: u32) -> i32 {
    if !attention::is_on() || !(1..=PLAYERS_MAX as u32).contains(&slot) {
        0
    } else if is_elsewhere(slot) {
        1
    } else {
        2
    }
}

/// The player of slot `slot`, if they sit, is at the seat here at once. Not player 1 on their own PC: X4 takes them there, and they
/// see it.
fn sits(slot: u32) -> bool {
    if !(1..=PLAYERS_MAX as u32).contains(&slot) || !attention::is_on() {
        return false;
    }
    let own = 1 << (slot - 1);
    if AT_ONCE.load(Relaxed) & own != 0 {
        AT_ONCE.fetch_and(!own, Relaxed);
        return true;
    }
    if slot == 1 && slot == view_points::local_slot_now() {
        return false;
    }
    let player = scans::player_in(slot);
    !player.is_null() && has_owner(player)
}

/// A script of every PC was given the place of the player in `slot` as an answer to `what`.
fn counts(slot: u32, what: u64, walk: &Walk) {
    count(&ASKS);
    let place = walk.told.iter().fold(walk.since, |all, &own| lockstep::mix(all ^ own));
    let who = u64::from(slot) << 32 | what;
    ASK_SUM.store(lockstep::seed(ASK_SUM.load(Relaxed) ^ DOMAIN, gate::tick(), who, place, 0, 0), Relaxed);
}

/// Whether what is told of a player answers the property with X4's number `number`: of one at least something is told.
pub(super) fn covers(number: u32) -> bool {
    WHO.load(Relaxed) != 0
        && (persons::is_of_place(number) || [property::SPEED, property::VELOCITY].contains(&number))
}

/// A script that is not the owner's asks for the property `number` of the object at `object`; `is_common`: every PC runs it.
/// The one X4 answers from. None: that is no player who is told so.
pub(super) fn seen(object: usize, number: u32, is_common: bool) -> Option<usize> {
    let own = Address::new(object);
    let slot = slot_of(own)?;
    let walk = WALKS[slot as usize - 1].get()?;
    if is_common {
        counts(slot, number.into(), &walk);
    }
    let Some((room, flight)) = place(&walk) else {
        count(&NOWHERE);
        return None;
    };
    Some(persons::stands(own, room, flight))
}

/// See `seen`, for a script that asks for the property `number` of something else and the object at `object`: how far it is,
/// or whether the two can speak.
pub(super) fn other(object: Address, number: u32) -> Option<usize> {
    let checks = looks::is_checking(); // it was told, so the check need not wait
    let is_common = (checks || told::is_common()) && !answers::asking();
    if checks || told::is_outside() { seen(object.value(), number, is_common) } else { None }
}

/// X4 works out a word for a script, see `WordFn`. What it says of the player (their room, station, zone, ship ..) it finds on
/// its way up from what that player is in, so for a script from outside that is the room that was told, as long as X4 looks.
/// Only the frame thread runs scripts, and it moves nobody meanwhile.
pub(super) extern "C" fn on_word(word: u32, which: usize, to: usize) -> usize {
    let own = || sites::original::<WordFn>(Site::Word)(word, which, to);
    if WHO.load(Relaxed) == 0 || !gate::on_frame_thread() {
        return own();
    }
    let checks = looks::is_checking();
    if !checks && !told::is_outside() {
        return own();
    }
    let player = scans::x4s_player();
    let Some((slot, walk)) = slot_of(player).and_then(|slot| Some((slot, WALKS[slot as usize - 1].get()?)))
    else {
        return own();
    };
    if (checks || told::is_common()) && !answers::asking() {
        counts(slot, u64::from(word) << 16, &walk);
    }
    let Some((room, _)) = place(&walk) else {
        count(&NOWHERE);
        return own();
    };
    let here = parent_of(player);
    if here == room {
        return own();
    }
    count(&OTHER);
    let parent = player.offset(component::PARENT.offset);
    parent.store_plain::<Address>(room);
    guard::finally(own, || parent.store_plain::<Address>(here))
}

/// See `StandFn`: not where another PC moves that player, nor where the zone has no physics: there is nothing to stand on here.
pub(super) extern "C" fn on_stand(controller: Address, is_brought: usize) {
    let owner = controller.offset(movement_controller::OWNER).load_plain::<Address>();
    let slot = (1..=PLAYERS_MAX as u32).find(|&slot| !owner.is_null() && scans::player_in(slot) == owner);
    if slot.is_some_and(is_elsewhere) {
        return count(&STOOD);
    }
    let has_ground = || DOORS.get().is_none_or(|doors| (doors.has_ground)(controller.value()) != 0);
    if slot.is_some() && attention::is_on() && !has_ground() {
        return count(&BODILESS);
    }
    sites::original::<StandFn>(Site::Stand)(controller, is_brought);
}

/// Its part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, own) in [
        ("sown_af_told", &TOLD),
        ("sown_af_nameless", &NAMELESS),
        ("sown_af_done", &DONE),
        ("sown_af_sum", &SUM),
        ("sown_af_old", &OLD),
        ("sown_af_late", &LATE),
        ("sown_af_begun", &BEGUN),
        ("sown_af_nowhere", &NOWHERE),
        ("sown_af_moved", &MOVED),
        ("sown_af_rooms", &ROOMS),
        ("sown_af_stuck", &STUCK),
        ("sown_af_asks", &ASKS),
        ("sown_af_ask_sum", &ASK_SUM),
        ("sown_af_other", &OTHER),
        ("sown_af_met", &MET),
        ("sown_af_bare", &BARE),
        ("sown_af_back", &BACK),
        ("sown_af_puts", &PUTS),
        ("sown_af_sent", &SENT),
        ("sown_af_stood", &STOOD),
        ("sown_af_bodiless", &BODILESS),
        ("sown_af_hushed", &HUSHED),
    ] {
        row.u64(name, own.load(Relaxed));
    }
}

/// The newer part, of the `PERF_NEAR` row.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_af_seats", SEATS.load(Relaxed));
    row.u64("sown_af_seated", SEATED.load(Relaxed));
}

/// The newest part, of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_af_scoped", SCOPED.load(Relaxed));
    row.u64("sown_af_came", CAME.load(Relaxed));
    row.u64("sown_af_far", FAR_OFF.load(Relaxed));
}

/// What C calls (players/on_foot/pilot_foot_body/told_place.h and rooms.h, pilot_foot_slots/update.h,
/// players/slots/pilot_teleport/handler.h, players/input/pilot_native/pass.h).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown afoot_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
    x4::c_api_function! { [] x4sown player_is_put(object: Address) = super::is_put(object) }
    x4::c_api_function! { [] x4sown player_is_sent(object: Address, room: Address) = super::is_sent(object, room) }
    x4::c_api_function! { [] x4sown players_came() = super::came() }
    x4::c_api_function! { [] x4sown player_stays(slot: u32) -> i32 = super::stays(slot) }
    x4::c_api_function! { [] x4sown player_bodiless() = super::count(&super::BODILESS) }
    x4::c_api_function! { [] x4sown player_sits(slot: u32) -> i32 = super::sits(slot).into() }
    x4::c_api_function! { [] x4sown player_is_seated() = super::count(&super::SEATED) }
    x4::c_api_function! { [] x4sown player_to_base(fpc: Address) = super::fpc_base::to_seat(fpc) }
}
