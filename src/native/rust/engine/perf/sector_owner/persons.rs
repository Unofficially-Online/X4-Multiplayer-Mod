//! The people near a player, as X4's scripts see them. A mission script of X4's own moves everybody who walks about in a station
//! or a ship, and it runs on every PC. Beside a player X4 gives such a person a body, and lets it walk step by step: for the
//! PC that works the place out. On another PC nobody is near, so there the person has no body and is at the end of each way at
//! once. The script asks for all of that: whether somebody has a body, walks, stands still on the way, how far it is to a seat.
//! It would go one way beside the player and another way elsewhere, and what it makes then (a drink, a guard, a ship's pilot)
//! with it. READING: no game shows it yet, for none had a player on foot in a sector with an owner.
//! So every PC keeps what the owner told of the people near its player, and a script all PCs run gets that, on the owner's PC
//! too: `BODY`, `WALKS`, `MOVES`, what the person is in and where there. Nobody else has a body or walks, for such a script, and
//! is where it is on each PC: at the end of its last way.
//!
//! The owner goes through these people after each step and tells what has changed. A walker is told every `STRIDE`. Near is a room
//! somebody is near to, or a ship: of that its pilot. Which these are, all PCs know from `attention`.
//! X4 answers from a stand-in. The person itself keeps its place: X4 starts its next way from there.
//! What somebody holds is no news: X4 keeps what a script put into a hand beside the body, too, and every PC runs that script. So
//! a script hears of a thing in a hand on every PC when the person has a body for all (`HAS_TOOL`). READING: X4 looks at the
//! body alone, and the script that looks for something to do for somebody shuffles a longer list for empty hands: another number
//! of draws on each PC.
//! Which way somebody looks is told of those who do not walk, every `TURNS_EVERY` steps, and with all other news of a person. So is
//! a small step aside (`SHIFTED`): that is where everybody has them when their sector is everybody's again (`clips`, `lays`).
//! An animation starts where the person has a body (`on_actor`). Who has one for all, but none here, gets a double without a
//! body to move: whether there is such an animation is in X4's files, and that is all the script hears.
//! With a body X4 also ends the animation before it there and then, and says so: that one ends and this one begins. The double
//! says nothing, and what a script raises counts as everybody's. So the scripts of the PC with the body heard one animation more
//! end than all others. MEASURED: test-scans-0516, steps 2,074, 2,231 and 3,678, and near16-meet, 870 and 1,247, each beside a
//! double of the other PC's. What X4 says while an animation begins (`BEGINS`) is the sector's owner's to tell, so all hear it
//! with the next carry. READING: a script that has written down the next animation by then takes it for an old one, on every PC.
//! X4 throws a die there for the way over to the next animation, and one for somebody it puts where a player is near. Both
//! only with somebody near, and with the dice of the script that asks: what that script draws next (a chance, a place, a
//! shuffled list) would be another on each PC. So the script's dice are as before afterwards, on every PC (`dice_kept`).
//! READING: no game has shown it.
//! What X4 says while such a script puts somebody somewhere, and where they are from the step it sends them off in: `sent`.
//! Whether there is a way to somewhere, and how a lift stands: `ways`.
//! A story also sends somebody through a transporter. X4 moves who stands in it, and it sees that where the floor under them is
//! laid out: near a player alone. The story hears who was moved, and waits for the end of that, or puts somebody who was not
//! there at once. So in a sector with an owner X4 moves nobody for a story, on any PC (`on_carry`), and the story puts them. What
//! is lost: a player who stands by sees somebody gone without a flash. READING: no game has shown it.
//!
//! A script every PC runs also puts people somewhere (a room, a place in it, a ship, a post) and asks for it right after that,
//! long before the owner's news is there. X4's own place is right on every PC then, so that counts for all until there is news, and
//! news from before the put is not listened to (`moved`, `sown_ps_put`, `sown_ps_old`: the same on every PC). It is not right for
//! somebody on a chair, which only a PC with somebody near turns (`seated`).
//!
//! `sown_ps_told`, `_sum`, `_asked`, `_ask_sum` are the same on every PC; the first above 0 says that this stands. By the rule
//! `far` nobody walks in a sector with an owner, and all of them stay 0.
//! How far something else is from a person goes by the told place, too (`on_far`): a script sends a welder to the ship nearest to
//! them, and another ship is the nearest one where the welder has got on already. So does whether somebody is near enough to a
//! player to speak to them (`on_talk`): X4's conversations ask it at the start and choose the words by it.
//! And a script's search of a ship or a room finds people where they were told to be (`indoors`).
//! Who is still on the way when the sector is everybody's again, or when the ship they are on crosses into such a one, goes on by
//! the word of their PC until that way has ended (`underway`).
//! Whom nobody is near to any longer is where they were told to be last, on every PC (`unseen`).
//! How far it is to a seat, which only a PC with somebody near turns: `slot_places`.
//! Not covered: how far it is to a place in a lift, for only a PC with somebody near moves it; and who
//! walks still when their sector is everybody's again and goes on alone (`sown_ps_left`: those for whom there was no room in
//! `underway`, or a save).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::script_property_number::proposed as property;
use x4::data::{class_id, component, container, npc, positional, script_ask, static_movement_controller};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry};

use super::events::count;
use super::known::AskFn;
use super::near_row::{self, Put};
use super::struck::{Kept, Times, Told};
use super::told::Flight;
use super::trade::sites::{self, Site};
use super::values::Reader;
use super::{
    Decides, afoot, agents, answers, attention, built, clips, decides, floors, hangs, leave, local, looks,
    news, pilot, records, seated, seats, sent, spots, told, travel, turns, underway, unseen, ways, welds,
    who_moved,
};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::radar::target_asks::people;

/// The word news of this kind begins with (`news`).
pub(super) const CODE: u32 = 9;
/// and the second one: how people are,
const PEOPLE_ARE: u32 = 1;
/// or what `ways` answers,
pub(super) const ANSWERS: u32 = 2;
/// or where they can stand and walk (`spots`).
pub(super) const SPOTS: u32 = 3;
/// X4's number for `hasbody`,
const HAS_BODY: u32 = 0x1b9;
/// for `iswalking`,
const IS_WALKING: u32 = 0x31c;
/// for `hastool`,
const HAS_TOOL: u32 = 0x1e1;
/// for `commoncontext`,
const COMMON_CONTEXT: u32 = 0xca;
/// for `isinspeakrange`: whether the person is in the same room as the player and near enough to speak to,
const IN_RANGE: u32 = 0x28d;
/// and those for what a person is in and how it moves there.
const BY_PLACE: [u32; 17] = [
    property::DISTANCE_TO,
    property::RELATIVE_SPEED,
    property::PARENT,
    property::CONTAINER,
    property::OBJECT,
    property::HAS_CONTEXT,
    COMMON_CONTEXT,
    IN_RANGE,
    property::POSITION,
    property::ROTATION,
    0x473, // room
    0x551, // walkablemodule
    hangs::CONTROLLABLE,
    hangs::DEFENSIBLE,
    hangs::SHIP,
    0x4d0, // station
    0x3a3, // module
];
/// X4 works out for a script how far it is from one thing to another: both, the time, and how it is measured.
pub(super) type FarFn = extern "C" fn(Address, Address, f64, u32) -> f32;
/// Where that stands (9.00).
pub(super) const FAR: u32 = 0x4b_6ff0;
/// X4 works out for a script whether two people are near enough to speak: both, and whether one room is enough for it.
pub(super) type TalkFn = extern "C" fn(Address, Address, u8) -> u8;
/// Where that stands (9.00).
pub(super) const TALK: u32 = 0x55_ca30;
/// In a person: it walks,
const WALKING: usize = 0x5d4;
/// and how many things scripts have put into its hands, with a body or without.
const TOOLS: usize = 0x578;
/// In a body: how many of them it holds.
const HELD: usize = 0x148;

/// The person has a body,
pub(super) const BODY: u32 = 1;
/// walks,
pub(super) const WALKS: u32 = 2;
/// and gets on.
pub(super) const MOVES: u32 = 4;
/// Nobody is near it any longer: this is how it was in the end, and nothing more is told of it.
const GONE: u32 = 8;
/// X4 has it on a way (`clips::has_way`), whether it walks just now or not. No script hears of that.
pub(super) const WAY: u32 = 16;
/// What gets on slower than this, in metres a second, stands still for X4's script.
const STILL: f32 = 0.01;
/// Whoever gets on goes so fast for scripts: they only ask whether it is more than `STILL`.
const PACE: f32 = 1.0;
/// A walker is told again so many metres on,
const STRIDE: f32 = 0.5;
/// whoever stands, when the others push it so far,
const PUSHED: f32 = 0.1;
/// or, looked at as seldom as which way they look, when it has moved so far,
const SHIFTED: f32 = 0.01;
/// and when it has turned so far: the sine of a twentieth of a degree. X4's script takes a tenth for the same.
const TURNED: f32 = 0.000_87;
/// Which way they look is compared every so many steps: with no number of `SECTORS` it is always the same one's turn.
const TURNS_EVERY: u64 = 7;
/// What stands for a whole one in `Person::turn`.
const WHOLE: f32 = 32_767.0;
/// Whoever stands no more upright than this leans, as on a seat: the second number of the second turned row.
const UPRIGHT: f32 = 0.999;

/// People the list has at most,
const PEOPLE: usize = 1 << 10;
/// and so many places of it are compared with who is near after each step, for one sector (`swept`).
const SWEPT: usize = 128;
/// Rooms and ships near a player at most: 1,100 for two players at busy stations (MEASURED, near58-first), and eight may be.
const NEAR: usize = 1 << 13;
/// Words of one person in the news: its key and that of what it is in, `BODY` and the others, its place, which way it looks.
const WORDS: usize = 9;
/// People in one piece of news, which is what goes in one step: behind its length, two words, the sector, the step and their
/// number.
const EACH: usize = (news::WORDS - 7) / WORDS;
/// `PUT` does not go by sectors.
const ANYWHERE: u64 = 1;
/// No news takes so many steps.
const ON_THE_WAY: f64 = 2_000.0;
/// Sectors of this PC's with somebody near to something in them at most: each has its turn.
const SECTORS: usize = 4;
/// So many records stay free for all else.
const SPARE: usize = records::ROOM / 2;

/// What everybody is told of a person.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Person {
    /// `BODY`, `WALKS`, `MOVES`, `WAY`.
    pub(super) state: u32,
    /// The runtime ID of what it is in,
    pub(super) parent: u64,
    /// where there,
    pub(super) place: [f32; 3],
    /// and which way it looks: the first and the third number of the first turned row, in parts of `WHOLE`.
    pub(super) turn: [i16; 2],
}

impl Person {
    /// It was told to walk, or to be on a way whose end X4 has yet to tell. X4's mark for walking is one for speed: whoever
    /// goes slower than 0.2 m/s, as at the beginning, in a turn and on the last bit, has it not (0x6c2bd0), and the end comes later.
    pub(super) fn walks(self) -> bool {
        self.state & (WALKS | WAY) != 0
    }
}

/// How a person who was told is on this PC.
pub(super) struct Stand {
    /// It has no body,
    pub(super) is_bare: bool,
    /// is in another thing, or elsewhere in it,
    pub(super) is_apart: bool,
    /// or walks.
    pub(super) walks: bool,
}

impl Told for Person {
    const NONE: Self = Self { state: 0, parent: 0, place: [0.0; 3], turn: [0; 2] };
}

/// Which way somebody with this `pose` looks. Whoever is in a building or a ship stands upright there.
pub(super) fn turn_of(pose: &[f32; 16]) -> [i16; 2] {
    [pose[4], pose[6]].map(|own| (own * WHOLE) as i16)
}

/// The turned rows of the pose of somebody who looks this way; nothing told of it: straight on.
pub(super) fn turned(turn: [i16; 2]) -> [f32; 16] {
    let mut pose = Flight::MIDDLE;
    if turn != [0; 2] {
        let [along, across] = turn.map(|own| f32::from(own) / WHOLE);
        [pose[4], pose[6], pose[12], pose[14]] = [along, across, -across, along];
    }
    pose
}

/// Somebody with this `pose` does not stand upright.
pub(super) fn leans(pose: &[f32; 16]) -> bool {
    pose[9] <= UPRIGHT
}

/// The `pose` of somebody who was `told` so: there, and turned that way. Who leans keeps how they are turned, for only the way they
/// look is told.
pub(super) fn laid(mut pose: [f32; 16], told: Person) -> [f32; 16] {
    pose[..3].copy_from_slice(&told.place);
    if !leans(&pose) {
        let turned = turned(told.turn);
        for row in [4, 8, 12] {
            pose[row..row + 3].copy_from_slice(&turned[row..row + 3]);
        }
    }
    pose
}

/// Which way it looks as one word of the news,
pub(super) fn turn_word(turn: [i16; 2]) -> u32 {
    let [along, across] = turn.map(|own| u32::from(own as u16));
    along | across << 16
}

/// and from there.
fn turn_from(word: u32) -> [i16; 2] {
    [word as u16 as i16, (word >> 16) as u16 as i16]
}

/// The list: the people near a player in the sectors with an owner, for everybody,
static KEPT: Kept<Person, PEOPLE> = Kept::new();
/// and what this PC has said of its own last.
static SAID: Kept<Person, PEOPLE> = Kept::new();
/// In which step a script every PC runs put somebody somewhere last.
static PUT: Times<PEOPLE> = Times::new();
/// The runtime IDs of the rooms and ships somebody is near to, and their sectors; 0: the place is free.
static NEAR_BY: [Cell<(u64, u64)>; NEAR] = [const { Cell::new((0, 0)) }; NEAR];
/// How many,
static NEAR_COUNT: AtomicUsize = AtomicUsize::new(0);
/// so many places of the list are looked at: behind them all are free,
static NEAR_TOP: AtomicUsize = AtomicUsize::new(0);
/// and the most there were at once in this session. The same on every PC.
static NEAR_MOST: AtomicUsize = AtomicUsize::new(0);
/// Who is near this PC's player after this step,
static FOUND: [Cell<u64>; PEOPLE] = [const { Cell::new(0) }; PEOPLE];
/// So often one of this PC's sectors had its turn (`sector_now`).
static TURN: AtomicUsize = AtomicUsize::new(0);

/// What was told of people: the same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and one number made of it.
static TOLD_SUM: AtomicU64 = AtomicU64::new(0);
/// Answers to scripts all PCs run: the same on every PC,
static ASKS: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those that are not what this PC has: without this the scripts would have gone by that.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Questions of scripts every PC runs for what somebody holds: the same on every PC,
static HANDS: AtomicU64 = AtomicU64::new(0);
/// and those for its place among what it is in, or which way it looks: the same on every PC.
static WHERE: AtomicU64 = AtomicU64::new(0);
/// People this PC told because they had turned.
static TURNS: AtomicU64 = AtomicU64::new(0);
/// People without a body whom X4 put at the end of their way at once.
static AT_ONCE: AtomicU64 = AtomicU64::new(0);
/// What scripts every PC runs did to people without its showing in their dice: the same on every PC.
pub(super) static DICE: AtomicU64 = AtomicU64::new(0);
/// People whose owner's `GONE` arrived after a common script sent them off anew: kept in `sent` from their `GONE`
/// place. The same on every PC.
static GONE_SENT: AtomicU64 = AtomicU64::new(0);
/// Off, the same on every PC, for the red game: such people are in no list, as before, and `GONE_SENT` says how many.
const GONE_SWITCH: &CStr = c"X4MP_GONE_SENT";
/// See `GONE_SWITCH`.
static DROPS_GONE: AtomicBool = AtomicBool::new(false);
/// Times a story every PC runs wanted somebody sent through a transporter: the same on every PC.
static CARRIED: AtomicU64 = AtomicU64::new(0);
/// Animations of somebody who has no body here: each PC's own number.
static DOUBLES: AtomicU64 = AtomicU64::new(0);
/// People a script every PC runs has put somewhere in a sector with an owner: the same on every PC,
static PUTS: AtomicU64 = AtomicU64::new(0);
/// and what was told of somebody before that, or before it went into another sector: the same on every PC.
static OLD: AtomicU64 = AtomicU64::new(0);
/// People who walked still, for all, when their sector was everybody's again: the same on every PC.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// People without a name for the others, or in something that has none,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// or who are not here though they were told: the same on every PC, for a script every PC runs ends them,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// The first of `MISSING`.
static MISSED: [Cell<Option<Missed>>; MISSED_MAX] = [const { Cell::new(None) }; MISSED_MAX];
/// So many of them have their names in the log.
const MISSED_MAX: usize = 4;
/// or whose sector was everybody's when the news came: the same on every PC,
static LATE: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for: must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Steps after which some had to wait.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Questions how near somebody is who was told to be in something this PC does not have: each PC's own, must be none.
pub(super) static ROOMLESS: AtomicU64 = AtomicU64::new(0);

/// Words of a person up to whether it walks, and that.
const STAND_IN: usize = WALKING / size_of::<u64>() + 1;
/// A person as X4 reads one.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct StandIn([u64; STAND_IN]);
/// Stand-ins, one after the other: X4 asks one thing at a time and keeps none.
static STAND_INS: [Cell<StandIn>; 8] = [const { Cell::new(StandIn([0; STAND_IN])) }; 8];
/// The next one's number.
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// The one whose animation starts, as long as X4's action runs,
static DOUBLE: Cell<StandIn> = Cell::new(StandIn([0; STAND_IN]));
/// and its body: X4 only looks whether there is one,
static NO_BODY: [Cell<u64>; 128] = [const { Cell::new(0) }; 128];
/// or whether it holds something, as this one does.
static FULL_HANDS: [Cell<u64>; 128] = {
    let mut body = [const { Cell::new(0) }; 128];
    body[HELD / size_of::<u64>()] = Cell::new(1);
    body
};
/// The person whose animation starts has a body for all PCs: the sector they are in.
static ACTOR: Cell<Option<u64>> = Cell::new(None);
/// The same as long as X4 begins with that animation here.
static BEGINS: Cell<Option<u64>> = Cell::new(None);
/// Times a script was to hear at once what X4 said meanwhile: only where that person has a body.
pub(super) static AT_BEGINNINGS: AtomicU64 = AtomicU64::new(0);

/// Somebody who was told and is not here, for the log: a number alone does not say who stands on their owner's PC only. MEASURED
/// (shipped49f-66b, 4,160 to 4,220): one PC 2 did not have, and neither the rows of what was made nor the save had a name for them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Missed {
    /// Their portable key.
    pub(super) key: u64,
    /// The sector they were told in, or what stands for it (`underway`),
    pub(super) sector: u64,
    /// and the slot that works it out, or whose word it stands for; 0: nobody.
    pub(super) owner: u32,
    /// The step.
    pub(super) tick: u64,
    /// The key of the ship or room they were told to be in,
    pub(super) parent: u64,
    /// and where that lies on this PC, with the slot of that place as above; None: it is not here either.
    pub(super) lies: Option<(u64, u32)>,
}

impl Missed {
    /// The person `key`, told in `sector` to be in `parent`.
    fn now(key: u64, sector: u64, parent: u64) -> Self {
        let owner_of = |key: u64| underway::teller(key).unwrap_or_else(|| super::owner_now(key));
        let lies = leave::here(parent).map(underway::sector_of).map(|own| (own, owner_of(own)));
        Self { key, sector, owner: owner_of(sector), tick: gate::tick(), parent, lies }
    }

    /// `key:sector/owner@step:parent:sector/owner`, a `-` for the last two when the parent is not here.
    fn show(self, row: &mut Row<'_>) {
        let place = |row: &mut Row<'_>, sector: u64, owner: u32| {
            row.append_hex_u64(sector).append_char(b'/').append_u64(owner.into());
        };
        row.append_hex_u64(self.key).append_char(b':');
        place(row, self.sector, self.owner);
        row.append_char(b'@').append_u64(self.tick).append_char(b':').append_hex_u64(self.parent);
        row.append_char(b':');
        match self.lies {
            Some((sector, owner)) => place(row, sector, owner),
            None => {
                row.append_char(b'-');
            }
        }
    }
}

/// `sown_ps_missed`, the names of `all` with a `+` between them. Nothing when there is none.
pub(super) fn show_missed(row: &mut Row<'_>, all: impl Iterator<Item = Missed>) {
    for (i, own) in all.enumerate() {
        if i == 0 {
            row.key("sown_ps_missed");
        } else {
            row.append_char(b'+');
        }
        own.show(row);
    }
}

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    MISSED.iter().for_each(|own| own.set(None));
    SAID.clear();
    PUT.clear();
    NEAR_BY.iter().for_each(|own| own.set((0, 0)));
    for own in [&NEAR_COUNT, &NEAR_TOP, &NEAR_MOST] {
        own.store(0, Relaxed);
    }
    ACTOR.set(None);
    BEGINS.set(None);
    for own in [
        &TOLD, &TOLD_SUM, &ASKS, &SUM, &HANDS, &WHERE, &PUTS, &OLD, &LEFT, &MISSING, &LATE, &DICE, &CARRIED,
        &GONE_SENT,
    ] {
        own.store(0, Relaxed);
    }
    DROPS_GONE.store(turns::number(GONE_SWITCH) == Some(0), Relaxed);
    sent::forget();
    ways::forget();
    welds::forget();
}

/// The runtime ID of the live object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The live object at `object` is a person, and no player.
pub(super) fn is_person(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(class_id::proposed::NPC as i32)) == Some(true)
}

/// The part of `NEAR_BY` that is looked at.
pub(super) fn near_by() -> &'static [Cell<(u64, u64)>] {
    &NEAR_BY[..NEAR_TOP.load(Relaxed).min(NEAR)]
}

/// Nobody is near what stands at `place` any longer.
pub(super) fn is_left(place: &Cell<(u64, u64)>) {
    place.set((0, 0));
    if NEAR_COUNT.fetch_sub(1, Relaxed) == 1 {
        NEAR_TOP.store(0, Relaxed);
    }
}

/// Somebody comes near `runtime` in `sector`: it gets a free place, a new one behind the others when none of them is free.
/// `None`: there is none.
pub(super) fn comes_near(runtime: u64, sector: u64) -> Option<()> {
    let (many, top) = (NEAR_COUNT.load(Relaxed), NEAR_TOP.load(Relaxed));
    let place = match near_by().iter().find(|own| many < top && own.get().0 == 0) {
        Some(place) => place,
        None => {
            let place = NEAR_BY.get(top)?;
            NEAR_TOP.store(top + 1, Relaxed);
            place
        }
    };
    place.set((runtime, sector));
    NEAR_COUNT.store(many + 1, Relaxed);
    NEAR_MOST.fetch_max(many + 1, Relaxed);
    Some(())
}

/// Every PC: somebody is near the thing `runtime` in the sector `sector` with an owner, or nobody any longer (`attention`).
pub(super) fn near(runtime: u64, sector: u64, is_near: bool) {
    if !is_near && NEAR_COUNT.load(Relaxed) == 0 {
        return;
    }
    let place = near_by().iter().find(|own| own.get().0 == runtime);
    if !is_near {
        if let Some(place) = place {
            is_left(place);
        }
        return;
    }
    if let Some(place) = place {
        return place.set((runtime, sector));
    }
    let has_people = |own: Address| pilot::is_ship(own) || attention::is_room(own);
    if !registry::find(runtime).map(Address::of).is_some_and(has_people) {
        return;
    }
    if comes_near(runtime, sector).is_some() {
        return;
    }
    if let Some(place) = near_by().iter().find(|own| is_gone(own.get().0)) {
        place.set((runtime, sector)); // that room is gone
    } else {
        count(&FULL);
    }
}

/// Who is in the room at `place`, or the pilot when that is a ship.
fn people_in(place: Address) -> impl Iterator<Item = Address> {
    let is_ship = pilot::is_ship(place);
    let pilot = if is_ship { pilot::of(place) } else { None };
    let others = (!is_ship).then(|| built::children(place)).into_iter().flatten();
    pilot.into_iter().chain(others).filter(|&own| is_person(own))
}

/// The person at `person` as it is on this PC; None: it is in nothing.
pub(super) fn here(person: Address) -> Option<Person> {
    let flight = told::flight_of(person)?;
    let has_body = person.offset(npc::ANIMATION_STATE).load_plain::<usize>() != 0;
    let walks = person.offset(WALKING).load_plain::<u8>() != 0;
    let gets_on = walks && flight.speed[..3].iter().map(|own| own * own).sum::<f32>() > STILL * STILL;
    let state = [(has_body, BODY), (walks, WALKS), (gets_on, MOVES), (clips::has_way(person), WAY)];
    let place = [flight.pose[0], flight.pose[1], flight.pose[2]];
    Some(Person {
        state: state.iter().filter(|own| own.0).map(|own| own.1).sum(),
        parent: flight.parent,
        place: if place.iter().all(|own| own.is_finite()) { place } else { [0.0; 3] },
        turn: turn_of(&flight.pose),
    })
}

/// How far it is from one place to the other, times itself.
fn way(from: [f32; 3], to: [f32; 3]) -> f32 {
    from.iter().zip(to).map(|(from, to)| (to - from) * (to - from)).sum::<f32>()
}

/// A person who was told as `before` and is as `now` is to be told again.
pub(super) fn is_news(before: Option<Person>, now: Person) -> bool {
    let Some(before) = before else { return true };
    let way = way(before.place, now.place);
    let most = if now.state & WALKS != 0 { STRIDE } else { PUSHED };
    (before.state, before.parent) != (now.state, now.parent) || way > most * most
}

/// Somebody who was told as `before` and does not walk `now` has turned since, or stepped aside.
pub(super) fn has_turned(before: Option<Person>, now: Person) -> bool {
    let Some(before) = before.filter(|_| now.state & WALKS == 0) else { return false };
    if way(before.place, now.place) > SHIFTED * SHIFTED {
        return true;
    }
    let [(along, across), (to_along, to_across)] =
        [before.turn, now.turn].map(|own| (f32::from(own[0]) / WHOLE, f32::from(own[1]) / WHOLE));
    let sine = along * to_across - across * to_along;
    sine * sine > TURNED * TURNED || along * to_along + across * to_across < 0.0
}

/// The places of `SAID` that are compared with who is near in the turn `turn`, when `many` sectors take turns: each of them sees all
/// places in as many steps as one alone would. The places went on with the step before, and with two sectors each saw the same
/// half for ever. MEASURED (rocks43-ore): one of two pilots who had walked from a dock into their ships was never told of again
/// (`sown_ou_walkers` 1, not 2), and all PCs had him on the dock to the end.
pub(super) fn swept(turn: usize, many: usize) -> impl Iterator<Item = usize> {
    let many = many.max(1);
    let first = (turn / many).wrapping_mul(SWEPT * many);
    (0..SWEPT * many).map(move |at| first.wrapping_add(at) % PEOPLE)
}

/// This PC's sector whose people are looked at in the turn `turn`, and how many sectors take turns.
fn sector_now(turn: usize) -> Option<(u64, usize)> {
    let mut own = [0u64; SECTORS];
    let mut many = 0;
    let near = near_by().iter().map(Cell::get).filter(|own| own.0 != 0).map(|own| own.1);
    // Where nobody is near any longer they are still to hear that of whoever was told of.
    for sector in near.chain(SAID.all().map(|own| own.1)) {
        if many < SECTORS && !own[..many].contains(&sector) && decides(sector) == Decides::Here {
            own[many] = sector;
            many += 1;
        }
    }
    Some((own[turn.checked_rem(many)?], many))
}

/// The owner, after a step: what has changed about the people near its player goes now, and what `ways` has to say.
pub(super) fn say() {
    if !attention::is_on() {
        return;
    }
    ways::say();
    // Every other step, so that many who walk do not keep those near a player from being told of.
    let is_theirs = gate::tick().is_multiple_of(2) && goes_on_saying();
    if is_theirs || NEAR_COUNT.load(Relaxed) == 0 && SAID.all().next().is_none() {
        return;
    }
    let turn = TURN.load(Relaxed);
    let Some((sector, sectors)) = sector_now(turn) else { return };
    if records::free() < SPARE {
        return count(&WAITS);
    }
    TURN.store(turn.wrapping_add(1), Relaxed);
    let mut own = [(0u64, Person::NONE); EACH];
    let (mut many, mut found, mut is_whole) = (0, 0, true);
    // In another order each time, so that a crowd in one room lets the next room have its turn.
    let first = gate::tick() as usize;
    let looks_at_turns = gate::tick().is_multiple_of(TURNS_EVERY);
    let near = near_by();
    let places = (0..near.len()).map(|at| near[first.wrapping_add(at) % near.len()].get());
    for (place, _) in places.filter(|own| own.0 != 0 && own.1 == sector) {
        let Some(place) = registry::find(place).map(Address::of) else { continue };
        if local::sector_key(place.value()) != sector {
            continue;
        }
        for person in people_in(place) {
            let runtime = runtime_of(person);
            match FOUND.get(found) {
                Some(to) => {
                    to.set(runtime);
                    found += 1;
                }
                None => is_whole = false,
            }
            unseen::is_seen(runtime);
            let Some(now) = here(person) else { continue };
            let before = SAID.told(runtime, sector);
            if !is_news(before, now) {
                if !looks_at_turns || !has_turned(before, now) {
                    continue;
                }
                count(&TURNS);
            }
            match own.get_mut(many) {
                Some(to) => (*to, many) = ((runtime, now), many + 1),
                None => count(&WAITS),
            }
        }
    }
    if is_whole {
        many = gone(sector, swept(turn, sectors), found, &mut own, many);
    }
    let own = &own[..many];
    if !own.is_empty() && !send(sector, own) {
        return count(&WAITS);
    }
    for &(runtime, now) in own {
        if now.state & GONE != 0 {
            SAID.left(runtime);
        } else if !SAID.tell((runtime, sector, now), is_gone) {
            count(&FULL);
        }
    }
}

/// The PC whose word still counts for people in everybody's sectors, after a step: what has changed about them goes now. And every
/// PC says when somebody of these stands here (`underway`). Whether it said something: that is enough for one step.
fn goes_on_saying() -> bool {
    let slot = view_points::local_slot_now();
    let sector = underway::key_of(slot);
    let mut own = [(0u64, Person::NONE); EACH];
    let mut many = 0;
    for held in underway::all() {
        let person = registry::find(held.runtime).map(Address::of);
        let Some(now) = person.and_then(here) else { continue };
        if now.state & WALKS == 0 && now.walks() {
            underway::is_slow(held);
        }
        let is_on_a_way = underway::is_on_a_way(held, now.walks());
        let to_say = if held.slot == slot {
            let before = SAID.told(held.runtime, sector);
            let has_said = before.is_some_and(|own| own.state & GONE != 0);
            let is_over = underway::is_over(held, is_on_a_way) && floors::is_ready(&held);
            if is_over && has_said || !is_over && !is_news(before, now) {
                continue;
            }
            Person { state: if is_over { now.state | GONE } else { now.state }, ..now }
        } else {
            let is_ready = floors::is_ready(&held);
            let Some(walked) = underway::stands_here(held, is_on_a_way, is_ready) else { continue };
            Person { state: if walked { GONE | WALKS } else { GONE }, ..Person::NONE }
        };
        match own.get_mut(many) {
            Some(to) => (*to, many) = ((held.runtime, to_say), many + 1),
            None => count(&WAITS),
        }
    }
    let own = &own[..many];
    if own.is_empty() {
        return false;
    }
    if records::free() < SPARE || !send(sector, own) {
        count(&WAITS);
        return true;
    }
    for &(runtime, now) in own {
        if underway::held(runtime).is_some_and(|own| own.slot != slot) {
            underway::has_said(runtime);
        } else if !SAID.tell((runtime, sector, now), is_gone) {
            count(&FULL);
        }
    }
    true
}

/// See `say`: those who were near and stand at the places `places` are looked for among the `found` ones, and whoever is not goes
/// behind the `many` of `own`, as they are now, or as long as they walk with what is new of them. How many there are now.
fn gone(
    sector: u64,
    places: impl Iterator<Item = usize>,
    found: usize,
    own: &mut [(u64, Person); EACH],
    mut many: usize,
) -> usize {
    for (runtime, _, before) in SAID.some(places).filter(|own| own.1 == sector) {
        if FOUND[..found].iter().any(|own| own.get() == runtime) {
            continue;
        }
        let Some(person) = registry::find(runtime).map(Address::of) else {
            SAID.left(runtime);
            continue;
        };
        let Some(to) = own.get_mut(many) else { break };
        let now = here(person).unwrap_or(Person::NONE);
        let goes_on = unseen::goes_on(runtime, sector, now.walks());
        if goes_on && !is_news(Some(before), now) {
            continue;
        }
        *to = (runtime, if goes_on { now } else { Person { state: now.state | GONE, ..now } });
        many += 1;
    }
    many
}

/// Tell how `own` people in the sector `sector` are.
fn send(sector: u64, own: &[(u64, Person)]) -> bool {
    let mut named = [(0u64, 0u64, Person::NONE); EACH];
    let mut many = 0;
    for &(runtime, now) in own {
        // Of whom nothing more is told all have to hear, also when what they are in has no name.
        let nameless = (now.parent == 0 || now.state & GONE != 0).then_some(0);
        let parent = Some(now.parent).filter(|&own| own != 0).and_then(leave::key_told).or(nameless);
        match leave::key_told(runtime).zip(parent) {
            Some((key, parent)) => {
                named[many] = (key, parent, now);
                many += 1;
            }
            None => count(&NAMELESS),
        }
    }
    many == 0
        || news::send(|out| {
            out.word(CODE);
            out.word(PEOPLE_ARE);
            out.long(sector);
            out.word(gate::tick() as u32);
            out.word(many as u32);
            for &(key, parent, now) in &named[..many] {
                out.long(key);
                out.long(parent);
                out.word(now.state);
                now.place.iter().for_each(|own| out.word(own.to_bits()));
                out.word(turn_word(now.turn));
            }
        })
}

/// The person `runtime` is not there any longer.
fn is_gone(runtime: u64) -> bool {
    registry::find(runtime).is_none()
}

/// Every PC in the same step: this holds for everybody.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (what, sector) = (from.word()?, from.long()?);
    if what == ANSWERS {
        return ways::go(sector, from);
    }
    let is_owned = underway::decides(sector) != Decides::Everyone;
    if !is_owned {
        count(&LATE);
    }
    if what == SPOTS {
        return spots::go(sector, is_owned, from);
    }
    let said = from.word()?;
    for _ in 0..from.word()? {
        let (key, parent, state) = (from.long()?, from.long()?, from.word()?);
        let place = [from.word()?, from.word()?, from.word()?];
        let turn = from.word()?;
        let all = place.iter().chain([&turn]);
        let how = all.fold(parent ^ u64::from(state), |all, &own| lockstep::mix(all ^ u64::from(own)));
        TOLD_SUM.store(lockstep::seed(TOLD_SUM.load(Relaxed), gate::tick(), key, how, 0, 0), Relaxed);
        let own = leave::here(key);
        // What their owner told before they went on counts, too: it is the same PC's word.
        let held = own.and_then(|own| underway::held(runtime_of(own)));
        if let Some((held, slot)) = held.zip(underway::teller(sector)).filter(|_| state & GONE != 0) {
            underway::arrived(held.runtime, slot, said.into(), state & WALKS != 0);
            if slot != held.slot {
                continue;
            }
        }
        let held = held.filter(|own| [own.before, underway::key_of(own.slot)].contains(&sector));
        if !is_owned && held.is_none() {
            continue;
        }
        let Some(own) = own else {
            count(&MISSING);
            if let Some(free) = MISSED.iter().find(|own| own.get().is_none()) {
                free.set(Some(Missed::now(key, sector, parent)));
            }
            continue;
        };
        let runtime = runtime_of(own);
        let is_there = held.is_some() || underway::sector_of(own) == sector;
        if is_old(said, PUT.told(runtime, ANYWHERE)) || !is_there {
            count(&OLD);
            continue;
        }
        let (place, turn) = (place.map(f32::from_bits), turn_from(turn));
        let person = Person { state: state & !GONE, parent: leave::runtime_of(parent), place, turn };
        if state & GONE != 0 && underway::teller(sector).is_none() {
            if held.is_none() {
                KEPT.left(runtime);
                let is_off = unseen::is_off_since(runtime, said);
                unseen::goes(own, key, person, is_off);
                if let Some(from) = gone_leaves_sent(is_off, person) {
                    count(&GONE_SENT);
                    if !DROPS_GONE.load(Relaxed) {
                        sent::leaves(runtime, sector, || Some(from), is_gone);
                    }
                }
            }
            continue; // of one who goes on they say more
        }
        if person.walks() {
            underway::sets_off(runtime);
        }
        let at = held.map_or(sector, |own| underway::key_of(own.slot));
        sent::stands(runtime);
        if !KEPT.tell((runtime, at, person), is_gone) {
            count(&FULL);
        }
    }
    who_moved::look(who_moved::Seen::Word);
    Some(&TOLD)
}

/// What was `said` in this step of somebody a script has `put` somewhere in that one is of before that.
pub(super) fn is_old(said: u32, put: Option<f64>) -> bool {
    put.is_some_and(|put| f64::from(said) < put)
}

/// When an owner's `GONE` arrives after a common script sent the person off (`is_off`), `sent_off` skipped `sent::leaves`
/// because they were still in `KEPT`. Keep their last agreed `person` in `sent` until the owner speaks again or a script puts them.
pub(super) const fn gone_leaves_sent(is_off: bool, person: Person) -> Option<Person> {
    if is_off && person.parent != 0 { Some(person) } else { None }
}

/// Those a script every PC runs has put somewhere, and in which step last.
pub(super) fn put_lately() -> impl Iterator<Item = (u64, f64)> {
    PUT.all().map(|(runtime, _, step)| (runtime, step))
}

/// Somebody is near what has the runtime ID `parent` in the sector `sector`: the same on every PC.
fn is_near(parent: u64, sector: u64) -> bool {
    near_by().iter().any(|own| own.get() == (parent, sector))
}

/// A script has put the person at `person` somewhere. If every PC runs it, this counts for everybody now: X4 has just put it there on
/// each of them. A body it had it still has, until the owner says more.
fn moved(person: Address) {
    if !attention::is_on() || !told::is_outside() || !told::is_common() || !is_person(person) {
        return;
    }
    let (runtime, sector) = (runtime_of(person), local::sector_key(person.value()));
    let before = KEPT.told(runtime, sector);
    KEPT.left(runtime);
    SAID.left(runtime);
    sent::stands(runtime);
    unseen::is_seen(runtime);
    underway::ends(runtime); // X4 has put it there on every PC
    if decides(sector) == Decides::Everyone {
        return;
    }
    count(&PUTS);
    let step = gate::tick() as f64;
    if !PUT.tell((runtime, ANYWHERE, step), |own| is_gone(own) || PUT.of(own, ANYWHERE) + ON_THE_WAY < step) {
        count(&FULL);
    }
    // Else nobody is told of it there.
    let Some(now) = here(person).filter(|now| is_near(now.parent, sector)) else { return };
    let now = seated::for_all(person, now); // a chair somebody has turned stands otherwise on each PC
    near_row::stands(person, now);
    let key = leave::key_by_all(runtime).unwrap_or(0);
    let how = now.place.iter().fold(sector, |all, own| lockstep::mix(all ^ u64::from(own.to_bits())));
    let how = lockstep::mix(how ^ u64::from(turn_word(now.turn)));
    TOLD_SUM.store(lockstep::seed(TOLD_SUM.load(Relaxed), gate::tick(), key, how, 0, 0), Relaxed);
    let state = before.map_or(0, |before| before.state & BODY);
    if !KEPT.tell((runtime, sector, Person { state, ..now }), is_gone) {
        count(&FULL);
    }
}

/// X4 puts somebody somewhere for a script: seven words, of which it takes as many as it has use for. Whether it did, in the lowest
/// byte.
pub(super) type PutFn = extern "C" fn(usize, usize, usize, usize, usize, usize, usize) -> usize;
/// Where that stands (9.00): into a room, who comes first,
pub(super) const ROOM: u32 = 0x6c_5f70;
/// aboard something,
pub(super) const ABOARD: u32 = 0x6c_63a0;
/// at a place in a room,
pub(super) const SLOT: u32 = npc::proposed::function::SETUP_ENTITY.rva;
/// and where somebody with a post stands, who comes second.
pub(super) const POST: u32 = 0x45_3a20;

/// A script calls X4's function at `AT`, one of these.
pub(super) extern "C" fn on_put<const AT: u32>(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
) -> usize {
    let who = if AT == POST { b } else { a };
    let own = || image::address(AT).as_c_fn::<PutFn>().expect("persons: X4's puts")(a, b, c, d, e, f, g);
    let put = || dice_kept(attention::is_on() && told::is_common(), || sent::while_put(owned(who), own));
    let is_put = near_row::put(Put::There, who, put, |&own| own as u8 != 0);
    if is_put as u8 != 0 {
        moved(Address::new(who));
    }
    is_put
}

/// The sector of the person at `who`, if a script every PC runs is at work and that sector has an owner.
fn owned(who: usize) -> Option<u64> {
    if who == 0 || !attention::is_on() || !told::is_outside() || !told::is_common() {
        return None;
    }
    let person = Some(Address::new(who)).filter(|&own| is_person(own))?;
    Some(underway::sector_of(person)).filter(|&own| underway::decides(own) != Decides::Everyone)
}

/// A script sends somebody on their way who has no body here: X4 puts them at its end at once. To do so it asks how the ship
/// flies they are in. Where somebody is near they walk (`on_walk`). So one PC had more looks of that script than the
/// other, though all of them do the same for the world (MEASURED, near97-first: `sown_tv_all` one higher on one PC from step
/// 1,610 on, and `sown_tv_sum` another number from there to the end).
#[allow(clippy::too_many_arguments, reason = "X4's")]
pub(super) extern "C" fn on_way(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
) -> usize {
    count(&AT_ONCE);
    sent_off(a);
    let own = image::address(SLOT).as_c_fn::<PutFn>().expect("persons: X4's place in a room");
    let put = || told::unnoted(|| sent::while_put(owned(a), || own(a, b, c, d, e, f, g)));
    near_row::put(Put::AtOnce, a, put, |&own| own as u8 != 0)
}

/// Every PC in the same step: a script all run sends the live `person` off. In everybody's sector they are held from now on, too,
/// if one who is held is in the same ship or station: X4's walkers make way for each other (`underway`).
fn goes_along(person: Address, runtime: u64) {
    if travel::is_closed() || !is_person(person) || underway::held(runtime).is_some() {
        return;
    }
    let decides = decides(local::sector_key(person.value()));
    let Some(slot) = underway::along(decides, underway::around(person)) else { return };
    let Some(now) = here(person) else { return };
    if goes_on(runtime, 0, Person { state: now.state & BODY, ..now }, slot, false) {
        underway::came_along();
    }
}

/// A script sends the person at `who` on their way. If every PC runs it, those who go on by one PC's word stand nowhere now, and
/// those of whom nothing is told count as where they are now until something is.
fn sent_off(who: usize) {
    if who == 0 || !attention::is_on() || !told::is_common() {
        return;
    }
    let person = Address::new(who);
    let runtime = runtime_of(person);
    unseen::sent_off(runtime);
    if let Some(sector) = owned(who).filter(|&own| KEPT.told(runtime, own).is_none()) {
        sent::leaves(runtime, sector, || here(person).map(|now| seated::for_all(person, now)), is_gone);
    }
    goes_along(person, runtime);
    if underway::held(runtime).is_some() {
        underway::sent_off(runtime);
        SAID.left(runtime); // their teller says all of it anew
    }
}

/// X4 has somebody walk somewhere: who, the place there and in what, the way they take, how fast, and one more answer.
pub(super) type WalkFn = extern "C" fn(usize, usize, usize, usize, usize, usize);
/// That (9.00).
pub(super) const WALK: u32 = 0x6c_1fb0;

/// The same action sends somebody on their way who has a body here. X4 measures the way from where they are then, and may ask how
/// the ship flies they are in; a PC where they have no body does not (MEASURED, near98-first: one look of that script more in
/// step 1,594 on the PC with the bodies, two more in 1,987). See `on_way`.
pub(super) extern "C" fn on_walk(
    who: usize,
    place: usize,
    within: usize,
    way: usize,
    speed: usize,
    more: usize,
) {
    sent_off(who);
    let own = image::address(WALK).as_c_fn::<WalkFn>().expect("persons: X4's walk");
    let walk = || told::unnoted(|| sent::while_put(owned(who), || own(who, place, within, way, speed, more)));
    near_row::put(Put::Walks, who, walk, |()| true);
}

/// Whether a live person is on a way: X4's speed mark (`WALKING`), or a pending walk (`clips::has_way`)
/// when going slower than 0.2 m/s (start, turn, final bit before sitting). Second: by `has_way` alone.
pub(super) const fn is_on_a_way(walking: bool, has_way: bool) -> (bool, bool) {
    (walking || has_way, !walking && has_way)
}

/// The live `person` is on the way to somewhere on this PC: `(on_way, by_way_only)`.
pub(super) fn walks(person: Address) -> (bool, bool) {
    if !is_person(person) {
        return (false, false);
    }
    is_on_a_way(person.offset(WALKING).load_plain::<u8>() != 0, clips::has_way(person))
}

/// X4 sends who stands in a transporter through it: the station, where it writes who goes, the room and the place in it from
/// which they go, the same to which, who wants it, the time.
pub(super) type CarryFn = extern "C" fn(Address, usize, Address, usize, Address, usize, usize, usize);
/// That (9.00).
pub(super) const CARRY: u32 = container::proposed::function::CARRY_TRANSPORTER_ENTITIES.rva;

/// An action of a script does that. In a sector with an owner nobody goes: the script hears of nobody then, on every PC.
#[allow(clippy::too_many_arguments, reason = "X4's")]
pub(super) extern "C" fn on_carry(
    station: Address,
    who: usize,
    from: Address,
    from_place: usize,
    to: Address,
    to_place: usize,
    by: usize,
    time: usize,
) {
    if attention::is_on()
        && told::is_outside()
        && !from.is_null()
        && decides(local::sector_key(from.value())) != Decides::Everyone
    {
        CARRIED.fetch_add(told::is_common().into(), Relaxed);
        return;
    }
    let own = image::address(CARRY).as_c_fn::<CarryFn>().expect("persons: X4's transporter");
    own(station, who, from, from_place, to, to_place, by, time);
}

/// The runtime IDs of the people in the sector `sector` who have a body for all, and what was told of each, until the sector
/// `ends`: the same people on every PC, in an order of its own.
pub(super) fn with_bodies(sector: u64) -> impl Iterator<Item = (u64, Person)> {
    let all = KEPT.of_sector(sector, true).filter(|own| own.2.state & BODY != 0);
    all.map(|(runtime, _, told)| (runtime, told))
}

/// How the live `person`, who was `told` so, is here.
pub(super) fn stands_now(person: Address, told: Person) -> Stand {
    let here = here(person).unwrap_or(Person::NONE);
    let way = way(here.place, told.place);
    Stand {
        is_bare: here.state & BODY == 0,
        is_apart: here.parent != told.parent || way > (2.0 * PUSHED) * (2.0 * PUSHED),
        walks: here.walks(),
    }
}

/// What the live thing at `own` is in for everybody, when that is a person who is told of, or was sent off and is not told of yet.
/// None: it is no such one, or what they are in is not here. `is_common`: a script every PC runs asks.
pub(super) fn holder_of(own: Address, is_common: bool) -> Option<Address> {
    if !is_person(own) {
        return None; // every script asks how near something is: the cheap look first
    }
    let (runtime, sector) = (runtime_of(own), underway::sector_of(own));
    let Some(told) = KEPT.told(runtime, sector) else { return sent::held_by(runtime, sector, is_common) };
    let holder = registry::find(told.parent).map(Address::of);
    ROOMLESS.fetch_add(u64::from(holder.is_none()), Relaxed);
    holder
}

/// Somebody is told of, or was sent off.
pub(super) fn is_any() -> bool {
    KEPT.all().next().is_some() || sent::all().next().is_some()
}

/// Whoever is told of in the sector `sector`, or was sent off there and is not told of yet, or goes on by some PC's word: the live
/// person, and what they are in for everybody (`holder_of`). Each once, in an order of its own.
pub(super) fn held_in(sector: u64) -> impl Iterator<Item = (Address, Address)> {
    let sent = sent::all().filter(|own| KEPT.told(own.0, own.1).is_none());
    let all = KEPT.all().map(|(runtime, own, _)| (runtime, own)).chain(sent);
    let there = all.filter(move |own| own.1 == sector || underway::teller(own.1).is_some());
    there.filter_map(|(runtime, _)| {
        let person = registry::find(runtime).map(Address::of)?;
        holder_of(person, false).map(|holder| (person, holder))
    })
}

/// The runtime IDs of everybody who is told of, with a body for all or none, as many as `to` has room for. How many: the same people
/// on every PC, in an order of its own.
pub(super) fn told_of(to: &mut [u64]) -> usize {
    let all = to.iter_mut().zip(KEPT.all());
    all.map(|(to, (runtime, _, _))| *to = runtime).count()
}

/// The person with this runtime ID is one of `told_of`.
pub(super) fn is_told(runtime: u64) -> bool {
    KEPT.all().any(|own| own.0 == runtime)
}

/// One number for where the live `object` stands in what it is in and how it is turned, or for what moves it there; None: it
/// has no place of its own.
pub(super) fn placed(object: Address) -> Option<u64> {
    let own = object.component()?;
    if own.is_class(class_id::proposed::POSITIONAL as i32) != Some(true) {
        return None;
    }
    let controller = object.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    if controller.is_null() {
        return None;
    }
    let Some(at) = still(object) else {
        return Some(lockstep::mix(image::rva900_of(controller.load_plain::<Address>()) as u64));
    };
    // The fourth of each row is no part of it.
    let words = at.load_plain::<[u32; 16]>();
    let says = words.into_iter().enumerate().filter(|own| own.0 % 4 != 3);
    Some(says.fold(1, |sum, (_, word)| lockstep::mix(sum ^ u64::from(word))))
}

/// The same for the sector `sector`, with what was told of each.
pub(super) fn told_in(sector: u64) -> impl Iterator<Item = (u64, Person)> {
    KEPT.of_sector(sector, true).map(|(runtime, _, told)| (runtime, told))
}

/// Where the live `person` stands in what they are in, while nothing moves them there. None: something does.
pub(super) fn still(person: Address) -> Option<Address> {
    let controller = person.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    let still = image::address(static_movement_controller::global::VTABLE.rva);
    let is_still = !controller.is_null() && controller.load_plain::<Address>() == still;
    is_still.then(|| controller.offset(static_movement_controller::TRANSFORM))
}

/// Nothing moves the live `person` in what they are in.
pub(super) fn is_still(person: Address) -> bool {
    still(person).is_some()
}

/// The pose of somebody who stands upright as they were `told` to.
pub(super) fn pose_of(told: Person) -> seats::Pose {
    seats::Pose(laid(Flight::MIDDLE, told))
}

/// Every PC in the same step: the live `person` stands where they were `told` to, and that way, to the last bit. Whether they lean:
/// then only the place is alike for sure. None: they walk here, are in another thing, or something moves them.
pub(super) fn lays(person: Address, told: Person) -> Option<bool> {
    here(person).filter(|here| !here.walks() && here.parent == told.parent)?;
    let at = still(person)?;
    let pose = at.load_plain::<[f32; 16]>();
    at.store_plain::<[f32; 16]>(laid(pose, told));
    Some(leans(&pose))
}

/// Every PC in the same step: the person `runtime` of the sector `before`, `told` so by `slot`, goes on by that word (`underway`).
/// False: there is no room.
fn goes_on(runtime: u64, before: u64, told: Person, slot: u32, is_border: bool) -> bool {
    let key = leave::key_by_all(runtime).unwrap_or(0);
    if !underway::takes([runtime, key], before, slot, is_border, told.walks()) {
        return false;
    }
    let sector = underway::key_of(slot);
    if let Some(said) = SAID.told(runtime, before) {
        SAID.tell((runtime, sector, said), |_| false);
    }
    KEPT.tell((runtime, sector, told), |_| false)
}

/// Every PC in the same step: nobody's word about the person `runtime` counts any longer.
fn cut(runtime: u64) {
    KEPT.left(runtime);
    SAID.left(runtime);
    underway::cuts(runtime);
}

/// Every PC in the same step: `held` stands on all of them. They stand where they were told to, and each PC says so once more when
/// it has the floor (`floors`).
pub(super) fn says_it_again(held: &underway::Held) {
    let told = KEPT.told(held.runtime, underway::key_of(held.slot));
    SAID.left(held.runtime); // their teller says all of it anew
    if underway::says_it_again(held.runtime) {
        clips::lays(held.runtime, told.unwrap_or(Person::NONE));
    }
}

/// Every PC after a step: who stands on all PCs is let go, and who is let go without that.
pub(super) fn go_on() {
    floors::go();
    while let Some(held) = underway::to_end(travel::is_there, floors::is_due) {
        let runtime = held.runtime;
        let told = KEPT.told(runtime, underway::key_of(held.slot));
        KEPT.left(runtime);
        SAID.left(runtime);
        let is_due = underway::ends(runtime);
        if is_due {
            clips::arrives(runtime, told.unwrap_or(Person::NONE));
        }
        agents::lets_go(runtime, !is_due);
    }
    while let Some(runtime) = underway::to_cut() {
        cut(runtime);
        agents::lets_go(runtime, false);
    }
    agents::all_let_go();
    floors::ends();
}

/// Every PC in the same step: the ship at `ship` goes into a sector with an owner, who tells of the people aboard from now on.
pub(super) fn lets_go(ship: Address, sector: u64) {
    while let Some(held) = underway::all().find(|own| is_aboard(own.runtime, ship)) {
        comes(held, sector);
    }
}

/// The person `runtime` is in the live ship at `ship`.
fn is_aboard(runtime: u64, ship: Address) -> bool {
    registry::find(runtime).is_some_and(|at| attention::chain(Address::of(at)).any(|at| at == ship))
}

/// Somebody who was `told` so goes on by the word of one PC when their sector is nobody's any longer: who has a body for all, and who
/// walks out of sight.
fn is_to_go_on(told: Person) -> bool {
    told.state & BODY != 0 || told.walks()
}

/// The live object at `object` is somebody whose place is one PC's own as the sector `sector` opens: they go on by that PC's word,
/// or are to. The same on every PC.
pub(super) fn goes_by_a_word(object: Address, sector: u64) -> bool {
    if !is_person(object) {
        return false;
    }
    let runtime = runtime_of(object);
    underway::held(runtime).is_some() || KEPT.told(runtime, sector).is_some_and(is_to_go_on)
}

/// Every PC in the same step: the sector `sector`, which was that of `slot`, is nobody's again. Who was told of there goes on by the
/// same word, but for a save.
pub(super) fn opens(sector: u64, slot: u32) {
    if slot != 0 && !travel::is_closed() {
        for (runtime, told) in told_in(sector).filter(|own| is_to_go_on(own.1)) {
            goes_on(runtime, sector, told, slot, false);
        }
    }
    ends(sector);
}

/// Every PC in the same step: whoever is in the live `place`, a room, or flies it, a ship, comes under the owner of the sector
/// `sector`. It was everybody's until now, so they are in the same place on every PC; who is on a way counts as there for now.
pub(super) fn come(place: Address, sector: u64) {
    for person in people_in(place) {
        let runtime = runtime_of(person);
        let Some(now) = here(person).filter(|now| now.walks()) else { continue };
        let key = leave::key_by_all(runtime).unwrap_or(0);
        sent::begins([runtime, key], sector, seated::for_all(person, now), gate::tick(), is_gone);
    }
}

/// The same of who went on by one PC's word until now: what that PC told last. Nobody's word about them counts any longer.
fn comes(held: underway::Held, sector: u64) {
    let told = KEPT.told(held.runtime, underway::key_of(held.slot));
    cut(held.runtime);
    let Some(told) = told else { return };
    let key = leave::key_by_all(held.runtime).unwrap_or(0);
    sent::begins([held.runtime, key], sector, told, gate::tick(), is_gone);
}

/// Every PC in the same step: the sector `sector` gets an owner, or is nobody's again.
pub(super) fn ends(sector: u64) {
    sent::ends(sector);
    let is_there =
        |own: u64| registry::find(own).is_some_and(|at| local::sector_key(Address::of(at).value()) == sector);
    if decides(sector) != Decides::Everyone {
        while let Some(held) = underway::all().find(|own| is_there(own.runtime)) {
            comes(held, sector); // its owner tells of them from now on
        }
    }
    // Who walks still goes on alone on its PC: its place is another one elsewhere until its next way ends.
    let walkers = told_in(sector).filter(|own| own.1.walks());
    LEFT.fetch_add(walkers.count() as u64, Relaxed);
    if NEAR_COUNT.load(Relaxed) != 0 {
        for place in near_by().iter().filter(|own| own.get().1 == sector) {
            is_left(place);
        }
    }
    KEPT.forget(sector);
    SAID.forget(sector);
    unseen::ends(sector);
    ways::ends(sector);
}

/// Every PC in the same step: the ship at `ship` goes from the sector `before` into the sector `sector`, which has an owner if
/// `is_kept`. Who is aboard goes along, and stays as told until its owner there says more. In everybody's sector whoever has a body
/// goes on by the word of the PC that told of them (`underway`).
pub(super) fn enters(ship: Address, before: u64, sector: u64, is_kept: bool) {
    let slot = super::owner_now(before);
    for (runtime, person) in told_in(before).filter(|own| is_aboard(own.0, ship)) {
        if !is_kept && slot != 0 && is_to_go_on(person) && goes_on(runtime, before, person, slot, true) {
            continue;
        }
        SAID.left(runtime);
        // Of whoever walks out of sight the new owner would say nothing.
        if is_kept && person.state & BODY != 0 {
            KEPT.tell((runtime, sector, person), |_| false);
        } else {
            KEPT.left(runtime);
        }
    }
}

/// Everybody gets the same answer to a question with X4's number `number`, out of what the owner told.
pub(super) fn covers(number: u32) -> bool {
    [HAS_BODY, IS_WALKING, HAS_TOOL].contains(&number)
}

/// Whether the property with X4's number `number` may be one of those X4 gets a stand-in for.
pub(super) fn may_cover(number: u32) -> bool {
    covers(number) || BY_PLACE.contains(&number)
}

/// Whether where somebody is answers the property with X4's number `number`.
pub(super) fn is_of_place(number: u32) -> bool {
    BY_PLACE.contains(&number)
}

/// A script that is not the owner's asks for the property `number` of the object at `object`; `is_common`: every PC runs it. The
/// one X4 answers from. None: that is no person in a sector with an owner, or nothing is told of where it is.
pub(super) fn seen(object: usize, number: u32, is_common: bool) -> Option<usize> {
    let own = Address::new(object);
    if object == 0 || !attention::is_on() || !is_person(own) {
        return None; // every ship's script asks where something is: the cheap look first
    }
    let sector = underway::sector_of(own);
    if underway::decides(sector) == Decides::Everyone {
        return None;
    }
    let runtime = runtime_of(own);
    let kept = KEPT.told(runtime, sector);
    // Who was sent off and is about to be told of is where they stood then (`sent`): somebody is near that room, or a player is
    // in it and its owner has not said so yet, or all PCs saw so themselves a short time ago.
    let is_told_soon = |own: &Person| {
        is_near(own.parent, sector)
            || afoot::has_player(own.parent)
            || sent::is_new(runtime, sector, gate::tick())
    };
    let told = kept.or_else(|| sent::stood(runtime, sector).filter(is_told_soon));
    if is_common && told.is_none() {
        sent::is_unanswered(runtime, sector);
    }
    if told.is_none() && !covers(number) {
        return None;
    }
    let state = told.map_or(0, |told| told.state);
    let is_full = number == HAS_TOOL && holds(own);
    if is_common {
        if let Some(stood) = told.filter(|_| kept.is_none()) {
            sent::is_heard(is_near(stood.parent, sector));
        }
        HANDS.fetch_add(u64::from(number == HAS_TOOL), Relaxed);
        let is_where =
            |own: &u32| [property::POSITION, property::ROTATION, COMMON_CONTEXT, IN_RANGE].contains(own);
        WHERE.fetch_add(u64::from(number == property::HAS_CONTEXT || is_where(&number)), Relaxed);
        let key = leave::key_by_all(runtime).unwrap_or(0);
        let place = told.map_or(0, |told| {
            let parent = leave::key_by_all(told.parent).unwrap_or(0);
            told.place.iter().fold(parent, |all, own| lockstep::mix(all ^ u64::from(own.to_bits())))
        });
        count(&ASKS);
        let what = u64::from(number) << 32 | u64::from(is_full) << 16 | u64::from(state);
        SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), key, what, place, 0), Relaxed);
        people::asked(people::PERSON, key, number.into(), what & u64::from(u32::MAX), place);
    }
    let is_here = |now: Person| (now.state ^ state) & (BODY | WALKS) == 0;
    let is_alike = covers(number) && here(own).is_some_and(is_here);
    if underway::teller(sector).is_some() {
        underway::answered(is_common, covers(number) && !is_alike);
    }
    if is_alike && number != HAS_TOOL {
        return Some(object);
    }
    OTHERWISE.fetch_add(u64::from(covers(number) && !is_alike), Relaxed);
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % STAND_INS.len()];
    Some(dress(place, own, told))
}

/// The other one of the two a script asks about, for the property `number`: when that is a person or a player, and every PC
/// runs the script, it is where it was told.
fn other(to: Address, number: u32) -> Address {
    let checks = looks::is_checking(); // it was told, so the check need not wait
    let is_common = (checks || told::is_common()) && !answers::asking();
    let asks = checks || told::is_outside();
    let read = if asks { seen(to.value(), number, is_common) } else { None };
    read.or_else(|| afoot::other(to, number)).map_or(to, Address::new)
}

/// A script asks for the place of the live thing at `own`, which is in a sector with an owner: a stand-in for a person or a player who is
/// where they were told to be, and `own` for all else.
pub(super) fn asked_for(own: Address) -> Address {
    other(own, property::POSITION)
}

/// A script asks how far it is from the live thing at `from` to the one at `to`.
pub(super) extern "C" fn on_far(from: Address, to: Address, time: f64, how: u32) -> f32 {
    let own = image::address(FAR).as_c_fn::<FarFn>().expect("persons: how far something is from somebody");
    own(from, other(to, property::DISTANCE_TO), time, how)
}

/// A script asks whether the person at `from` is near enough to speak to the live one at `to`, the player as a rule.
pub(super) extern "C" fn on_talk(from: Address, to: Address, how: u8) -> u8 {
    let own =
        image::address(TALK).as_c_fn::<TalkFn>().expect("persons: whether two are near enough to speak");
    own(from, other(to, IN_RANGE), how)
}

/// Scripts have put something into a hand of the person at `person`, and have not taken it away.
fn holds(person: Address) -> bool {
    person.offset(TOOLS).load_plain::<usize>() != 0
}

/// The person at `own` as it was `told`, at `place`: its address.
fn dress(place: &'static Cell<StandIn>, own: Address, told: Option<Person>) -> usize {
    place.set(StandIn(own.load_plain::<[u64; STAND_IN]>()));
    let at = Address::new(core::ptr::from_ref(place).expose_provenance());
    let told = told.unwrap_or(Person { parent: 0, ..Person::NONE });
    let body = if holds(own) { &FULL_HANDS } else { &NO_BODY };
    let body = if told.state & BODY == 0 { 0 } else { core::ptr::from_ref(body).expose_provenance() };
    at.offset(npc::ANIMATION_STATE).store_plain::<usize>(body);
    at.offset(WALKING).store_plain::<u8>(u8::from(told.state & WALKS != 0));
    let Some(parent) = registry::find(told.parent).map(Address::of) else {
        return at.value(); // what it is in is gone here, or nothing is told of it
    };
    let mut flight =
        Flight { pose: turned(told.turn), speed: [0.0; 8], parent: told.parent, duty: 0, dock: 0 };
    flight.pose[..3].copy_from_slice(&told.place);
    flight.speed[2] = if told.state & MOVES == 0 { 0.0 } else { PACE };
    is_in(at, own, parent, flight)
}

/// The live player at `own` as if in `room`, where `flight` says (`afoot`): the address X4 reads.
pub(super) fn stands(own: Address, room: Address, flight: Flight) -> usize {
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % STAND_INS.len()];
    place.set(StandIn(own.load_plain::<[u64; STAND_IN]>()));
    is_in(Address::new(core::ptr::from_ref(place).expose_provenance()), own, room, flight)
}

/// The stand-in at `at` for who is at `own` is in `parent` from now on, where `flight` says: its address.
fn is_in(at: Address, own: Address, parent: Address, flight: Flight) -> usize {
    let real = own.offset(positional::MOVEMENT_CONTROLLER).load_plain::<usize>();
    let other = Address::new(told::dress(parent.value(), real, flight));
    let controller = other.offset(positional::MOVEMENT_CONTROLLER).load_plain::<usize>();
    at.offset(positional::MOVEMENT_CONTROLLER).store_plain::<usize>(controller);
    at.offset(component::PARENT.offset).store_plain::<Address>(parent);
    at.value()
}

/// Where the person at `person` in the sector `sector` with an owner is for everybody: the key of what it is in, and the place
/// there. None: nobody knows it by name, or nothing is told and somebody is near.
pub(super) fn place_of(person: Address, sector: u64) -> Option<(Address, [f32; 3])> {
    let told = KEPT.told(runtime_of(person), sector)?;
    registry::find(told.parent).map(|parent| (Address::of(parent), told.place))
}

/// Where a script's action looks up whose animation it wants (9.00).
pub(super) const WHO: u32 = script_ask::proposed::function::COMPONENT.rva;
/// X4's start of an animation: the body, which kind, how, two marks, all there are for such a person, two more marks. Whether it
/// started.
pub(super) type StartFn =
    extern "C" fn(usize, Address, Address, usize, usize, Address, usize, usize) -> usize;
/// X4 begins with it at once: the body and all animations. Whether it did.
pub(super) type BeginFn = extern "C" fn(usize, Address) -> usize;
/// Where that stands (9.00).
pub(super) const BEGIN: u32 = 0x37_d1f0;
/// Among all animations: the first one and the end,
const ANIMATIONS: usize = 0x58;
/// the bytes of one, whose first word is a hash of its kind,
const ANIMATION: usize = 0xb8;
/// and where the hash of how it is done stands in it.
const HOW: usize = 0x28;
/// More than any person has.
const ANIMATIONS_MAX: usize = 1 << 14;

/// The body of `DOUBLE`.
fn double() -> usize {
    core::ptr::from_ref(&DOUBLE).expose_provenance() + npc::BODY
}

/// A script wants an animation of somebody: X4 looks up who that is. Who has no body for all PCs gets none on any of them, and who
/// has one gets it on every PC, as far as a script can see.
pub(super) extern "C" fn on_actor(
    expression: usize,
    to: Address,
    frame: usize,
    more: usize,
    last: usize,
) -> usize {
    let answer =
        script_ask::proposed::function::COMPONENT.as_c_fn::<AskFn>()(expression, to, frame, more, last);
    ACTOR.set(None);
    let own = to.load_plain::<Address>();
    if own.is_null() || !attention::is_on() || !told::is_outside() || !is_person(own) {
        return answer;
    }
    let sector = underway::sector_of(own);
    if underway::decides(sector) == Decides::Everyone {
        return answer;
    }
    let told = KEPT.told(runtime_of(own), sector);
    if told.is_none_or(|told| told.state & BODY == 0) {
        to.store_plain::<Address>(Address::NULL);
        return answer;
    }
    ACTOR.set(Some(sector));
    if own.offset(npc::ANIMATION_STATE).load_plain::<usize>() == 0 {
        count(&DOUBLES);
        to.store_plain::<usize>(dress(&DOUBLE, own, told));
    }
    answer
}

/// X4 starts an animation, on any thread. The double has none to start: it hears whether there is such a one.
#[allow(clippy::too_many_arguments, reason = "X4's")]
pub(super) extern "C" fn on_start(
    body: usize,
    kind: Address,
    how: Address,
    a: usize,
    b: usize,
    all: Address,
    c: usize,
    d: usize,
) -> usize {
    if body != double() {
        return sites::original::<StartFn>(Site::Animate)(body, kind, how, a, b, all, c, d);
    }
    let [first, end] = all.offset(ANIMATIONS).load_plain::<[usize; 2]>();
    let words = |at: Address| [at.load_plain::<u64>(), at.offset(HOW).load_plain::<u64>()];
    let many = end.saturating_sub(first) / ANIMATION;
    let wished = [kind.load_plain::<u64>(), how.load_plain::<u64>()];
    has(wished, (0..many.min(ANIMATIONS_MAX)).map(|i| words(Address::new(first + i * ANIMATION)))).into()
}

/// The animation `wished`, its kind and how it is done, is one of `all`.
pub(super) fn has(wished: [u64; 2], mut all: impl Iterator<Item = [u64; 2]>) -> bool {
    all.any(|own| own == wished)
}

/// X4 begins with the animation it has just started for a script. Whether it can is another thing on each PC, so the script hears
/// that it does.
pub(super) extern "C" fn on_begin(body: usize, all: Address) -> usize {
    let begin = || image::address(BEGIN).as_c_fn::<BeginFn>().expect("persons: X4's animations")(body, all);
    let Some(sector) = ACTOR.get() else {
        return begin();
    };
    dice_kept(true, || if body == double() { 1 } else { while_begins(sector, begin) });
    1
}

/// X4 does `run`, the beginning of an animation of somebody in the sector `sector`.
pub(super) fn while_begins<R: Default>(sector: u64, run: impl FnOnce() -> R) -> R {
    BEGINS.set(Some(sector));
    guard::finally(run, || BEGINS.set(None))
}

/// Who tells of what X4 says now, and the sector, if it says it because an animation of somebody with a body for all begins.
pub(super) fn begins() -> Option<(Decides, u64)> {
    let sector = BEGINS.get()?;
    count(&AT_BEGINNINGS);
    Some(underway::who_in(sector))
}

/// X4 does `run` to somebody for a script, which every PC runs if `is_common`: then the dice of that script are as before
/// afterwards. How often X4 throws them hangs on whether somebody is near.
pub(super) fn dice_kept<R: Default>(is_common: bool, run: impl FnOnce() -> R) -> R {
    if !is_common {
        return run();
    }
    count(&DICE);
    local::luck_kept(run)
}

/// The part of the `PERF_MORE` row. The first ten are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ps_told", TOLD.load(Relaxed));
    row.hex64("sown_ps_sum", TOLD_SUM.load(Relaxed));
    row.u64("sown_ps_asked", ASKS.load(Relaxed));
    row.hex64("sown_ps_ask_sum", SUM.load(Relaxed));
    row.u64("sown_ps_near", NEAR_COUNT.load(Relaxed) as u64);
    for (name, value) in [
        ("sown_ps_put", &PUTS),
        ("sown_ps_old", &OLD),
        ("sown_ps_left", &LEFT),
        ("sown_ps_late", &LATE),
        ("sown_ps_missing", &MISSING),
        ("sown_ps_otherwise", &OTHERWISE),
        ("sown_ps_doubles", &DOUBLES),
        ("sown_ps_nameless", &NAMELESS),
        ("sown_ps_full", &FULL),
        ("sown_ps_waits", &WAITS),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    ways::fields(row);
}

/// The part of the `PERF_YOUNG` row: the most rooms and ships near players at once, the same on every PC, and who
/// `sown_ps_missing` counts, each PC's own.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ps_near_most", NEAR_MOST.load(Relaxed) as u64);
    show_missed(row, MISSED.iter().map_while(Cell::get));
}

/// The part of the `PERF_NEWER` row. The first six are the same on every PC, the last three are this PC's own.
pub(super) fn more_fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ps_hands", &HANDS),
        ("sown_ps_where", &WHERE),
        ("sown_ps_dice", &DICE),
        ("sown_ps_carried", &CARRIED),
        ("sown_ps_welds", &welds::ASKED),
        ("sown_ps_at_hull", &welds::AT_HULL),
        ("sown_ps_turns", &TURNS),
        ("sown_ps_at_once", &AT_ONCE),
        ("sown_ps_beginnings", &AT_BEGINNINGS),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_ps_gone_sent", GONE_SENT.load(Relaxed));
}
