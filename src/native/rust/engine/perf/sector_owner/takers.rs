//! Who has a wreck. A tug claims one, flies there and takes it on its rope; another ship claims one and cuts it up where it
//! lies. X4 keeps each of these as a tie between the ship and the thing, and whoever looks for wrecks asks the thing first
//! who tows it, who has claimed it and who cuts it up, and goes on to the next one if somebody does.
//! The scripts of an owned sector run on its owner's PC alone, and so their ships' ties were there alone. MEASURED in
//! hl85-again: three tugs of a sector every PC works out, at 5,178, 5,216 and 5,708, asked for the tug of a wreck in an
//! owned one. The owner's PC named one, and the tug gave its order up there; on the other PC nobody towed the wreck, the
//! tug flew on, and the worlds parted.
//! So the owner tells what each of its ships has (`records`): all of it, whenever it is no longer what was told last. Every
//! PC, the owner too, keeps that list from the record's step on, and a script from outside is answered on every PC alike
//! (`seen`): with the ships of the sectors every PC works out, whose ties are X4's own and the same everywhere, and with
//! those of the list. What an owner's ship is tied to here counts for its own scripts alone.
//! To take a wreck on the rope also takes it from all who had claimed it. For the ships of every PC's sectors that is done
//! in the record's step on each PC. On the owner's X4 has done it already, so until then it answers with them still
//! (`LATE`).
//! When a ship crosses a border, or its sector is everybody's again, its pilot begins anew on every PC. What it had claimed
//! is free then on all of them (`anew`), and its script claims it again. A rope stays (`tows`).
//! A ship that cuts a wreck up goes on with it without its script: a part of it looks once a minute, lowers the hull of the
//! wreck and keeps the scrap until there is enough for a cube (READING). On the owner's PC alone that part had a wreck and
//! scrap in it when the sector was handed over, and the script began anew with it: the wreck fell apart in other steps there.
//! So the scrap is told with the rest, and every PC ends the cutting in the same step (`end_cutting`), as if nothing had been
//! cut since the last look, with the scrap that was told. X4's own way to end it would lower the hull by the part of the
//! minute that is over, on one PC.
//! WHERE IT IS TOLD: on X4's MoveWorker, where scripts run and where this PC's message is made (`look`). A step begins on X4's
//! main thread, and there no record is kept. MEASURED, 02999c-3-01: looked at there, 19 and 14 ships that had something when
//! their sectors got an owner were refused, all of them, and never told. What can not go now is told by a later look.
//! X4 reads the ties out of the thing. So it gets a stand-in, which is the thing in all else, with ties of ours.
//! A WRECK ON A ROPE DOES NOT END. X4 sets the moment a wreck goes when it becomes one, forgets it when a tug takes the wreck on
//! its rope and sets a new one when the tug lets go (READING, 0x7e0d80 and 0x7e1470: nothing else forgets it). The new one was
//! told (`leave`), that it was forgotten was not: the other PCs tie a rope only when its ship crosses or its sector is handed
//! over. A wreck whose old moment came before that ended there alone. MEASURED: near16-long 22,105 and 31,384, near15-long
//! 17,417 and 31,383, PC 2 alone each time; in the first of them its owner's tug crossed with that wreck in tow at 30,178, and
//! PC 2 had nothing to put on the rope. That the rope went on before 22,105 is INFERENCE. So every PC but the owner's forgets
//! the moment with the record (`stays`). `sown_tk_stays`: how often one was forgotten so, `sown_tk_gone`: how often the thing
//! was no longer here when the record came, and no record had ended it; both each PC's own, the second must be 0. A moment that
//! came between the owner's tug and its record still ended the wreck on the others alone: see `wreck_ends`.
//! THE DRONES OF SUCH A PART ARE AT HOME FOR EVERYBODY ELSE (row 628). X4 lends the part all drones of the ship that build,
//! and the more it has the more is cut in a minute (READING, 0x57ef50). As long as it has them they count as out. The owner
//! told them as out as his sector was handed over, and nobody that the part has them. MEASURED (live-w28-b, both logs and
//! saves): in the opening of 20,038 the scrapper e0cc9 had 24 out on PC 2 and none on PC 1 (`sown_hr_out`): the end of the
//! cutting had given back those the part had, and on PC 2 it had none. For X4 they stayed out there, so the next wreck was
//! cut without them: 100 and 700 of scrap in the same minute, nobody near, and in 21,939 PC 1 pressed a cube and PC 2 did
//! not. The game parted by its number. So what an owner tells of such a ship has them at home (`at_work`, asked by `stores`):
//! on his own PC they are home behind the end of the cutting, in the step of the hand-over (`returning`). `sown_tk_at_work`:
//! drones found at such a part as a ship's store was read for that, each PC's own; above 0 this was needed, and `sown_hr_out`
//! and its sum are alike on all PCs. `X4MP_CUTTERS_HOME=0`, the same on every PC: told as out, as before.
//! A WORLD THAT HAS SUCH A SHIP ALREADY, with drones out that nothing has, out of a save or from before, is alike on all PCs, but that
//! ship cuts at a seventh for good. So in the step of each hand-over and opening, when nobody there cuts and who was on the way home
//! is there, whoever such a ship has out for nothing comes home as well (`comes_to_itself`). `sown_tk_out_for_nothing`: how many
//! they were, each PC's own.
//! Not covered: a ship that crosses a border while it cuts: its drones come home on its old owner's PC some steps later.
//! `sown_tk_sum` is made of every such answer to a script all PCs run and of every record: equal on all PCs.
//! Not covered: what is left in a wreck that is being cut up (`.recyclingwares`), which only the owner's PC knows until the
//! sector's next turn; a condition of a mission that looks into an owned sector, which waits as before (`looks`).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{ai_script_context, component};
use x4::{Address, Cell, Row, gate, lockstep, net, registry};

use super::events::count;
use super::records::{self, Numbers};
use super::trade::{self, deal};
use super::wanted::x4s;
use super::{
    Decides, answers, books, decides, drops, hushed, leave, local, owner_now, pilot, promised, region_things,
    stores, told, undone,
};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::md::script_rng::{self, Running};

/// X4 cuts a tie: the object, its end of the tie.
type CutFn = extern "C" fn(Address, Address);
/// The part of a ship that cuts wrecks up: the ship, where the answer goes, null: it has none.
type PartFn = extern "C" fn(Address, *mut Address) -> *mut Address;
/// That part lets go of what it is about: the part, whether the hull is to be lowered by what was cut since its last look.
/// With `BUSY` off it does nothing to the wreck and raises nothing (READING).
type StopFn = extern "C" fn(Address, u8);
/// The tie between that part and its wreck is cut: the part.
type UntieFn = extern "C" fn(Address);
/// So much more of a ware is in a list of wares: the list, the ware, how much, the room there is to be, 0: X4 sees to it.
type AddFn = extern "C" fn(Address, Address, i32, usize);
/// See `CutFn`,
const CUT: u32 = 0x3d_8a50;
/// `PartFn`,
const PART: u32 = 0x4d_1e90;
/// `StopFn`,
const STOP: u32 = 0x58_0be0;
/// `UntieFn`
const UNTIE: u32 = 0x58_0a40;
/// and `AddFn`.
const ADD: u32 = 0x8f_12e0;
/// Their first 16 bytes, the same on 9.00 and 634655; `trade::sites` looks at them before it writes anything.
pub(super) const CALLED: [(u32, &CStr); 5] = [
    (CUT, c"f9134d4d64b960d9816cb9f816ab12fc63f2a85e57a52eed260216c3d1d5e8e1"),
    (PART, c"45e39264951c0fe19347e0490bbeed7584adf0f504c30fc012060de773c0d915"),
    (STOP, c"306f2937f47ef3bead6bfa28abaa94a0668562f7564606382f0dd89a2809e617"),
    (UNTIE, c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780"),
    (ADD, c"319fdb0d4a5d80cff000d5aaa834033eeb04a7a265bd9e141ab46ab7e7db93c4"),
];
/// In the part that cuts wrecks up: the scrap it keeps, a list of wares,
const SCRAP: usize = 0x250;
/// and whether it is about something.
const BUSY: usize = 0x2a5;
/// The drones it has, a list as those of a ship's store (`stores::walk`).
const DRONES: usize = 0x200;
/// The switch.
const SWITCH: &CStr = c"X4MP_CUTTERS_HOME";
/// It is not `0`.
static ARE_HOME: AtomicBool = AtomicBool::new(true);
/// See `sown_tk_at_work`.
static AT_WORK: AtomicU64 = AtomicU64::new(0);
/// See `sown_tk_out_for_nothing`.
static IDLE: AtomicU64 = AtomicU64::new(0);
/// In a list of wares: the room it has (`INLINE`: its wares stand in the list itself, else the list begins with where)
const ROOM: usize = 0x20;
/// and how many there are.
const WARES: usize = 0x28;
/// See `ROOM`.
const INLINE: usize = 2;
/// Two numbers so near are the same for X4.
const NEARLY: f32 = 0.0001;
/// A list has no more wares: X4 knows some 200.
const MANY: usize = 1024;
/// X4's number of the event by which the part looks at the wreck again,
const LOOKS: i32 = 0x20e;
/// and of the ship's by which a cube of scrap leaves it.
const EJECTS: i32 = 0x1fd;

/// X4's numbers of what a script asks: `.tugship`, `.dismantlingobject` and `.salvageclaimants` of a thing,
const TUG: u32 = 0x526;
/// See `TUG`.
const CUTTER: u32 = 0x12f;
/// See `TUG`.
const CLAIMANTS: u32 = 0x47e;
/// and `.towedobject` of a ship.
const TOWED: u32 = 0x511;
/// X4's numbers of the actions that change a tie of the ship whose script does them: abort_dismantling,
/// assign_dismantling_target, assign_tow_target, clear_dismantling_target, clear_tow_target, start_dismantling,
/// start_towing_object and stop_towing_object.
const CHANGES: [u32; 8] = [0x655, 0x6b5, 0x6b6, 0x6d8, 0x6e0, 0x969, STARTS, 0x977];
/// The one that takes a thing on the rope,
const STARTS: u32 = 0x975;
/// and the two that give a claim back.
const GIVES_BACK: [u32; 2] = [0x6d8, 0x6e0];

/// How a ship has a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum How {
    /// On its rope.
    Tows = 1,
    /// It has claimed it.
    Claims = 2,
    /// It cuts it up.
    Cuts = 3,
}

impl How {
    /// All of them.
    const ALL: [Self; 3] = [Self::Tows, Self::Claims, Self::Cuts];

    /// The list of the thing's ties that leads to such ships, or to a part of them (`Cuts`).
    const fn at_the_thing(self) -> usize {
        match self {
            Self::Tows => 2,
            Self::Claims => 4,
            Self::Cuts => 3,
        }
    }

    /// The list of the ship's ties, or of that part's, that leads to the things.
    const fn at_the_ship(self) -> usize {
        match self {
            Self::Tows => ROPE,
            Self::Claims => CLAIMED,
            Self::Cuts => 2,
        }
    }
}

/// The list of a ship's ties for what it tows,
const ROPE: usize = 0x12;
/// and for what it has claimed. X4 ties nothing else so: two actions of scripts do, READ in all of its code.
const CLAIMED: usize = 0xc;
/// The bytes of a list of ties: the node that is its head and end, how many there are, and one more word.
const LIST: usize = 0x18;
/// In a node: this end of the tie,
const THIS_END: usize = 0x10;
/// the other end,
const OTHER_END: usize = 0x20;
/// and in an end: the object it is of.
const ENDS_AT: usize = 0x18;
/// More ties of one kind than anything has: a list this long does not end.
const LONGEST: usize = 64;

/// Things one ship has at most: one on its rope, and its script claims one at a time.
pub(super) const MOST: usize = 4;
/// Bits of `How` in a record.
const HOW_BITS: u32 = 2;

/// What a ship has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Has {
    /// Things by their keys, 0: none, and how.
    things: [(u64, u8); MOST],
    /// The scrap it has cut: the ware by its key, and how much; (0, 0): none.
    scrap: (u64, u32),
}

impl Has {
    /// Nothing.
    pub(super) const NOTHING: Self = Self { things: [(0, 0); MOST], scrap: (0, 0) };

    /// The same with this scrap.
    pub(super) const fn with(self, scrap: (u64, u32)) -> Self {
        Self { scrap: if scrap.0 == 0 || scrap.1 == 0 { (0, 0) } else { scrap }, ..self }
    }

    /// The scrap it has.
    pub(super) const fn scrap(&self) -> (u64, u32) {
        self.scrap
    }

    /// And the thing with the key `thing`. False: there is no room.
    pub(super) fn add(&mut self, thing: u64, how: How) -> bool {
        if thing == 0 || self.has(thing, how) {
            return true;
        }
        let free = self.things.iter_mut().find(|own| own.0 == 0);
        free.map(|own| *own = (thing, how as u8)).is_some()
    }

    /// It has `thing` so.
    pub(super) fn has(&self, thing: u64, how: How) -> bool {
        thing != 0 && self.things.contains(&(thing, how as u8))
    }

    /// The first thing it has so.
    pub(super) fn first(&self, how: How) -> Option<u64> {
        self.things.iter().find(|own| own.0 != 0 && own.1 == how as u8).map(|own| own.0)
    }

    /// The record of it, told in step `tick`.
    pub(super) fn numbers(&self, ship: u64, tick: u64) -> Numbers {
        let [a, b, c, d] = self.things.map(|own| own.0);
        let more =
            self.things.iter().rev().fold(self.scrap.1.into(), |all, own| all << HOW_BITS | u64::from(own.1));
        [ship, a, b, c, d, more, self.scrap.0, tick]
    }

    /// What a record says: the ship, and what it has.
    pub(super) fn of(numbers: &Numbers) -> (u64, Self) {
        let much = u32::try_from(numbers[1 + MOST] >> (MOST as u32 * HOW_BITS)).unwrap_or(0);
        let mut own = Self::NOTHING.with((numbers[2 + MOST], much));
        for (i, place) in own.things.iter_mut().enumerate() {
            let how = numbers[1 + MOST] >> (i as u32 * HOW_BITS) & ((1 << HOW_BITS) - 1);
            *place = (numbers[1 + i], how as u8);
        }
        (numbers[0], own)
    }

    /// One number made of it.
    fn mark(&self) -> u64 {
        let things = self.things.iter().fold(0, |all, own| lockstep::mix(all ^ own.0 ^ u64::from(own.1)));
        lockstep::mix(things ^ self.scrap.0 ^ u64::from(self.scrap.1))
    }
}

/// Something of each of some ships, by their keys.
pub(super) struct Ships<T, const N: usize> {
    /// The first `count` are in use.
    all: [Cell<(u64, Option<T>)>; N],
    /// How many.
    count: AtomicUsize,
}

impl<T: Copy, const N: usize> Ships<T, N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, None)) }; N], count: AtomicUsize::new(0) }
    }

    /// The places in use.
    fn used(&self) -> &[Cell<(u64, Option<T>)>] {
        &self.all[..self.count.load(Relaxed)]
    }

    /// All of them.
    pub(super) fn all(&self) -> impl Iterator<Item = (u64, T)> + '_ {
        self.used().iter().filter_map(|own| Some((own.get().0, own.get().1?)))
    }

    /// What is known of `ship`; None: nothing.
    pub(super) fn of(&self, ship: u64) -> Option<T> {
        self.all().find(|own| own.0 == ship).map(|own| own.1)
    }

    /// From now on this is known of `ship`. False: there is no room.
    pub(super) fn put(&self, ship: u64, what: T) -> bool {
        let count = self.count.load(Relaxed);
        let at = self.used().iter().position(|own| own.get().0 == ship).unwrap_or(count);
        let Some(place) = self.all.get(at) else {
            return false;
        };
        place.set((ship, Some(what)));
        self.count.store(count.max(at + 1), Relaxed);
        true
    }

    /// Nothing is known of `ship` any longer.
    pub(super) fn remove(&self, ship: u64) {
        let used = self.used();
        if let (Some(place), Some(last)) = (used.iter().find(|own| own.get().0 == ship), used.last()) {
            place.set(last.get());
            self.count.store(used.len() - 1, Relaxed);
        }
    }

    /// The one at `at`, counted on from the first again behind the last.
    pub(super) fn at(&self, at: usize) -> Option<u64> {
        let used = self.used();
        used.get(at.checked_rem(used.len())?).map(|own| own.get().0)
    }

    /// Nothing of any ship.
    fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// Pairs of a thing and a ship; (0, 0): a free place.
pub(super) struct Pairs<const N: usize>([Cell<(u64, u64)>; N]);

impl<const N: usize> Pairs<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0)) }; N])
    }

    /// `pair` is one of them. False: there is no room.
    pub(super) fn add(&self, pair: (u64, u64)) -> bool {
        let place = |is: (u64, u64)| self.0.iter().find(|own| own.get() == is);
        place(pair).or_else(|| place((0, 0))).map(|own| own.set(pair)).is_some()
    }

    /// All of them.
    pub(super) fn all(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.0.iter().map(Cell::get).filter(|&own| own != (0, 0))
    }

    /// Those that are `gone` are none any longer.
    pub(super) fn remove(&self, gone: impl Fn((u64, u64)) -> bool) {
        self.0.iter().filter(|own| gone(own.get())).for_each(|own| own.set((0, 0)));
    }
}

/// Ships of owned sectors that have something, at most: a busy save has some 60 tugs in all.
const SHIPS: usize = 1024;
/// Claims of others there may be on the things one ship has claimed, and on their way at one time.
const RIVALS: usize = 64;
/// Ships looked at in one step for what became of their ties without a script: a rope is shot off, a wreck melts.
const EACH_STEP: usize = 8;
/// Places in the line of records that stay free for what can not wait.
const SPARE: usize = 256;
/// Ships a stand-in names at most.
const NAMED: usize = 16;
/// The random word's domain of `SUM`, "X4LTAKER".
const DOMAIN: u64 = 0x5834_4c54_414b_4552;

/// Every PC: what the ships of owned sectors have, as told.
static TOLD: Ships<Has, SHIPS> = Ships::new();
/// This PC's own ships: what it told last, None: nobody knows any longer what the others have, so it is told anew.
static SENT: Ships<Option<Has>, SHIPS> = Ships::new();
/// See `EACH_STEP`: where the last look ended.
static LOOKED: AtomicUsize = AtomicUsize::new(0);
/// The runtime ID of the ship whose script on this PC alone has just begun an action of `CHANGES`, 0: none.
static ACTS: AtomicU64 = AtomicU64::new(0);
/// Before it takes a thing on the rope: the things it has claimed, and the ships of everybody's sectors that have, too, by
/// their runtime IDs.
static BEFORE: Pairs<RIVALS> = Pairs::new();
/// Claims X4 has taken from such ships on this PC and will on the others in the step of the record: the thing, the ship.
static LATE: Pairs<RIVALS> = Pairs::new();

/// Records this PC told.
static SENT_COUNT: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and those that were void: the ship is another PC's by now, or everybody's, or gone.
static VOID: AtomicU64 = AtomicU64::new(0);
/// Answers to scripts all PCs run, the same on every PC.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Made of these and of the records, in order: the same number everywhere.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Answers that were not what this PC has itself: without this they would have gone by that.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Claims that were given back because a script began anew,
static FREED: AtomicU64 = AtomicU64::new(0);
/// or because an owner's ship took the thing on its rope.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Ships that were cutting something up here when every PC ended it.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Ships with a part that cuts and that began anew: the same on every PC.
static CUTTERS: AtomicU64 = AtomicU64::new(0);
/// Ships and things only this PC has: nothing is told of them, and nobody outside can ask. What X4 made out of a region is
/// told as a whole instead (`region_things`), and what the ship has of it by a later look.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Ships that could not be told at once, and are by a later look.
static LATER: AtomicU64 = AtomicU64::new(0);
/// No room for something. More than 0: out of step.
static FULL: AtomicU64 = AtomicU64::new(0);
/// The key of the ship or the thing of the first of them, 0: it has none.
static FULL_OF: AtomicU64 = AtomicU64::new(0);
/// See above: `sown_tk_stays`
static STAYS: AtomicU64 = AtomicU64::new(0);
/// and `sown_tk_gone`.
static GONE: AtomicU64 = AtomicU64::new(0);

/// There was no room for something of the ship or the thing with the key `whose`.
fn full(whose: u64) {
    if FULL.fetch_add(1, Relaxed) == 0 {
        FULL_OF.store(whose, Relaxed);
    }
}

/// How often something was not kept that every PC must know.
pub(super) fn lost() -> u64 {
    FULL.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    TOLD.clear();
    SENT.clear();
    ACTS.store(0, Relaxed);
    BEFORE.remove(|_| true);
    LATE.remove(|_| true);
    SUM.store(0, Relaxed);
    FULL.store(0, Relaxed);
    FULL_OF.store(0, Relaxed);
    AT_WORK.store(0, Relaxed);
    IDLE.store(0, Relaxed);
    let mut text = [0_u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ARE_HOME.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// Everybody gets the same answer to a question with X4's number `number`.
pub(super) fn covers(number: u32) -> bool {
    matches!(number, TUG | CUTTER | CLAIMANTS | TOWED)
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The live `object` is in a sector every PC works out.
fn is_everyones(object: Address) -> bool {
    decides(local::sector_key(object.value())) == Decides::Everyone
}

/// What the first tie in the list `list` of the live `object` leads to; None: there is none.
pub(super) fn tied_to(object: Address, list: usize) -> Option<Address> {
    ties(object, list).next().map(|own| own.0)
}

/// The ties in the list `list` of the live `object`, in X4's order: what each leads to, and the object's own end of it.
fn ties(object: Address, list: usize) -> impl Iterator<Item = (Address, Address)> {
    walk(object.offset(component::CONNECTIONS).load_plain::<Address>(), list)
}

/// The same of the ties at `all`; null: there are none.
pub(super) fn walk(all: Address, list: usize) -> impl Iterator<Item = (Address, Address)> {
    let head = if all.is_null() { None } else { head_of(all, list) };
    let mut at = head.unwrap_or(Address::NULL);
    let nodes = core::iter::from_fn(move || {
        at = at.load_plain::<Address>();
        (Some(at) != head).then_some(at)
    });
    let count = if head.is_some() { LONGEST } else { 0 };
    nodes.take(count).filter_map(|node| {
        let other = node.offset(OTHER_END).load_plain::<Address>();
        let to = if other.is_null() { other } else { other.offset(ENDS_AT).load_plain::<Address>() };
        (!to.is_null()).then_some((to, node.offset(THIS_END)))
    })
}

/// The node that is the head of the list `list` of the ties at `all`; None: it is empty.
fn head_of(all: Address, list: usize) -> Option<Address> {
    let [first, end] = all.load_plain::<[usize; 2]>();
    let own = first + (list - 1) * LIST;
    if first == 0 || own + LIST > end {
        return None;
    }
    let [head, count] = Address::new(own).load_plain::<[usize; 2]>();
    (count != 0 && head != 0).then_some(Address::new(head))
}

/// The part of the live `ship` that cuts wrecks up; None: it has none.
pub(super) fn part_of(ship: Address) -> Option<Address> {
    let mut part = Address::NULL;
    x4s::<PartFn>(PART)(ship, &raw mut part);
    (!part.is_null()).then_some(part)
}

/// The drones the live `object` has lent to its part that cuts wrecks up: `each` gets the macro and how many. See the head.
pub(super) fn at_work(object: Address, mut each: impl FnMut(Address, u32)) {
    let part = Some(object).filter(|&own| ARE_HOME.load(Relaxed) && pilot::is_ship(own)).and_then(part_of);
    if let Some(part) = part {
        drones_at(part, |drone, many| {
            AT_WORK.fetch_add(many.into(), Relaxed);
            each(drone, many);
        });
    }
}

/// Every PC, in the step a sector is handed over or opens, behind the ends of its traffic: nobody cuts anything up there by now.
/// Whoever the live `ship` with such a part has out for nothing is at home. See the head.
pub(super) fn comes_to_itself(ship: Address) {
    let Some(part) = part_of(ship).filter(|_| ARE_HOME.load(Relaxed)) else { return };
    let mut many = 0;
    drones_at(part, |_, own| many += own);
    if many == 0 {
        IDLE.fetch_add(stores::builders_come_home(ship).into(), Relaxed);
    }
}

/// The drones the `part` has: `each` gets the macro and how many.
pub(super) fn drones_at(part: Address, mut each: impl FnMut(Address, u32)) {
    stores::walk(part.offset(DRONES), &mut |drone, many| {
        each(drone, many);
        true
    });
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_tk_at_work", AT_WORK.load(Relaxed)).u64("sown_tk_out_for_nothing", IDLE.load(Relaxed));
}

/// The things the live `ship` has so.
fn things(ship: Address, how: How) -> impl Iterator<Item = Address> {
    let holder = if how == How::Cuts { part_of(ship) } else { Some(ship) };
    holder.into_iter().flat_map(move |own| ties(own, how.at_the_ship())).map(|own| own.0)
}

/// The ships that have the live `thing` so.
fn takers(thing: Address, how: How) -> impl Iterator<Item = Address> {
    ties(thing, how.at_the_thing()).filter_map(move |(own, _)| match how {
        How::Cuts => deal::ship_of(own),
        _ => Some(own),
    })
}

/// How many ships have the live `thing` on their ropes.
pub(super) fn ropes(thing: Address) -> u32 {
    ties(thing, How::Tows.at_the_thing()).fold(0, |all, _| all + 1)
}

/// Some ship has the live `thing` on its rope, has claimed it or cuts it up.
pub(super) fn is_taken(thing: Address) -> bool {
    How::ALL.into_iter().any(|how| ties(thing, how.at_the_thing()).next().is_some())
}

/// Some ship but the one with the key `but` has the live `thing` in one of these ways, by what every PC knows.
pub(super) fn is_known_taken(thing: Address, but: u64) -> bool {
    settle();
    let key = Some(leave::key_by_all(runtime_of(thing)).unwrap_or(0));
    How::ALL.into_iter().any(|how| of_thing(thing, key, how).has_other(but))
}

/// The wares in the list at `list` and how much of each; the first one of which there is most. (null, 0): none.
pub(super) fn most_of(list: Address) -> (Address, u32) {
    let (_, ware, much) = most_in(list);
    (ware, much)
}

/// There is `much` in the list at `list` now of the ware of which there was most; 0: nothing is in it any more. True: there was
/// another number of it. False as well when there was nothing in it: no ware is made here.
pub(super) fn set_most(list: Address, much: u32) -> bool {
    let (at, _, was) = most_in(list);
    if was == much || at.is_null() {
        return false;
    }
    if much == 0 {
        list.offset(WARES).store_plain::<usize>(0);
    } else {
        let word = at.load_plain::<u64>() as u32 & 0x7fff_ffff;
        at.offset(size_of::<u64>()).store_plain::<u32>(word ^ much);
    }
    true
}

/// There is `by` times as much of each ware in the list at `list`, rounded down, as X4 has it (0x125bc0).
pub(super) fn multiply(list: Address, by: f32) {
    if by.abs() < NEARLY {
        list.offset(WARES).store_plain::<usize>(0);
    }
    if (by - 1.0).abs() < NEARLY {
        return;
    }
    let [room, count] = list.offset(ROOM).load_plain::<[usize; 2]>();
    let first = if room == INLINE { list } else { list.load_plain::<Address>() };
    for i in 0..if first.is_null() { 0 } else { count.min(MANY) } {
        let at = first.offset(i * 16);
        let [ware, much] = at.load_plain::<[u64; 2]>();
        let word = ware as u32 & 0x7fff_ffff;
        let much = ((word ^ much as u32).cast_signed() as f32 * by) as i32;
        at.offset(size_of::<u64>()).store_plain::<u32>(word ^ much.cast_unsigned());
    }
}

/// See `most_of`, with where it stands in front.
fn most_in(list: Address) -> (Address, Address, u32) {
    let [room, count] = list.offset(ROOM).load_plain::<[usize; 2]>();
    let first = if room == INLINE { list } else { list.load_plain::<Address>() };
    let mut most = (Address::NULL, Address::NULL, 0);
    for i in 0..if first.is_null() { 0 } else { count.min(MANY) } {
        // X4 keeps each with its own place in it: the ware's is mixed into the first word, half of that into the second.
        let at = first.offset(i * 16);
        let [ware, much] = at.load_plain::<[u64; 2]>();
        let much = (ware as u32 & 0x7fff_ffff) ^ much as u32;
        if much.cast_signed() > 0 && much > most.2 {
            most = (at, Address::new((ware ^ at.value() as u64) as usize), much);
        }
    }
    most
}

/// X4's list of the scrap such a live `part` keeps.
pub(super) const fn scrap_at(part: Address) -> Address {
    part.offset(SCRAP)
}

/// That scrap, and how much of it.
pub(super) fn scrap_of(part: Address) -> (Address, u32) {
    most_of(scrap_at(part))
}

/// How much of the `ware` X4's list at `list` has.
pub(super) fn amount_in(list: Address, ware: Address) -> u32 {
    drops::amounts(list).find(|own| own.0 == ware).map_or(0, |own| own.1)
}

/// Such a live `part` keeps these `wares` from now on, and no others.
pub(super) fn keeps(part: Address, wares: impl IntoIterator<Item = (Address, u32)>) {
    scrap_at(part).offset(WARES).store_plain::<usize>(0);
    for (ware, much) in wares {
        x4s::<AddFn>(ADD)(scrap_at(part), ware, much.cast_signed(), 0); // nothing when there is none of it
    }
}

/// The scrap the live `ship` has cut, by its ware's key.
fn scrap_in(ship: Address) -> (u64, u32) {
    let (ware, much) = part_of(ship).map_or((Address::NULL, 0), scrap_of);
    match deal::ware_key(ware) {
        Some(key) => (key, much),
        None => (0, 0),
    }
}

/// What the live `ship` has on this PC, as far as the others can know it.
fn has(ship: Address) -> Has {
    let mut own = Has::NOTHING.with(scrap_in(ship));
    for how in How::ALL {
        for thing in things(ship, how) {
            if region_things::wants(thing) {
                continue; // a later look tells it
            }
            let Some(key) = leave::key_told(runtime_of(thing)) else {
                count(&STRANGERS);
                continue;
            };
            let is_kept = own.add(key, how);
            if !is_kept {
                full(leave::key_told(runtime_of(ship)).unwrap_or(0));
            }
        }
    }
    own
}

/// The live `ship` has nothing.
fn is_free(ship: Address) -> bool {
    How::ALL.iter().all(|&how| things(ship, how).next().is_none()) && scrap_in(ship).1 == 0
}

/// Take the claim of the live `ship` off the live `thing`, None: off all it has claimed. How many there were.
fn give_back(ship: Address, thing: Option<Address>) -> u64 {
    let mut given = 0;
    while given < LONGEST as u64 {
        let is_it = |own: &(Address, Address)| thing.is_none_or(|thing| own.0 == thing);
        let Some((_, tie)) = ties(ship, CLAIMED).find(is_it) else { break };
        x4s::<CutFn>(CUT)(ship, tie);
        given += 1;
    }
    given
}

/// A script is about to do X4's action `number`: called for every action of every script.
pub(super) fn begins(number: u32) {
    settle();
    if !CHANGES.contains(&number) || pilot::stops() || trade::muted() {
        return;
    }
    if let Some(ship) = trade::script().and_then(deal::ship_of) {
        if number == STARTS {
            note_rivals(ship);
        }
        return ACTS.store(runtime_of(ship), Relaxed);
    }
    if GIVES_BACK.contains(&number)
        && told::is_common()
        && let Some(Running::Ship(context)) = script_rng::running()
        && let Some(entity) = Address::new(context).offset(ai_script_context::ENTITY).read::<Address>()
        && let Some(ship) = deal::ship_of(entity)
    {
        // On the others the claim is there, and this action takes it.
        let key = leave::key_by_all(runtime_of(ship)).unwrap_or(0);
        LATE.remove(|(_, own)| own == key);
    }
}

/// The live `ship` of this PC's own takes a thing on its rope next: note who else has claimed one of those it has.
fn note_rivals(ship: Address) {
    for thing in things(ship, How::Claims) {
        for rival in takers(thing, How::Claims).filter(|&own| own != ship && is_everyones(own)) {
            if !BEFORE.add((runtime_of(thing), runtime_of(rival))) {
                full(leave::key_told(runtime_of(thing)).unwrap_or(0));
            }
        }
    }
}

/// The action that began last (`ACTS`) is over: tell what has become of the ship's ties.
fn settle() {
    let ship = ACTS.load(Relaxed);
    if ship == 0 {
        return;
    }
    ACTS.store(0, Relaxed);
    let live = |id: u64| registry::find(id).map(Address::of);
    for (thing, rival) in BEFORE.all().filter_map(|(thing, rival)| live(thing).zip(live(rival))) {
        let keys = leave::key_told(runtime_of(thing)).zip(leave::key_by_all(runtime_of(rival)));
        let has_lost = things(rival, How::Claims).all(|own| own != thing);
        if let Some(pair) = keys.filter(|_| has_lost)
            && !LATE.add(pair)
        {
            full(pair.0);
        }
    }
    BEFORE.remove(|_| true);
    if let Some(ship) = live(ship) {
        tell(ship);
    }
}

/// Tell what the live `ship` has, if that is not what was told last and it is in a sector of this PC's own.
fn tell(ship: Address) {
    if decides(local::sector_key(ship.value())) != Decides::Here {
        return;
    }
    let Some(key) = leave::key_told(runtime_of(ship)) else {
        return count(&STRANGERS);
    };
    let own = has(ship);
    let known = SENT.of(key).unwrap_or_else(|| Some(TOLD.of(key).unwrap_or(Has::NOTHING)));
    if known == Some(own) {
        if own == Has::NOTHING && TOLD.of(key).is_none() {
            // What only this PC has yet is everybody's with the sector's next turn: until then the ship is looked at.
            if is_free(ship) {
                SENT.remove(key);
            } else if !SENT.put(key, known) {
                full(key);
            }
        }
        return;
    }
    let goes = may_go(gate::on_frame_thread(), records::free());
    if !SENT.put(key, goes.then_some(own)) {
        full(key);
    } else if !goes {
        count(&LATER);
    } else if records::tell(records::TAKER, &own.numbers(key, gate::tick())) {
        count(&SENT_COUNT);
    } else {
        full(key);
    }
}

/// A record can be told now: on X4's MoveWorker, and with so many places `free` in the line.
pub(super) const fn may_go(on_frame_thread: bool, free: usize) -> bool {
    on_frame_thread && free > SPARE
}

/// Once a step, before this PC's message is made: some of its own ships that have something are looked at once more. With no
/// room for what is found, none is.
pub(super) fn look() {
    if gate::boot_phase() != 3 || !may_go(gate::on_frame_thread(), records::free()) {
        return;
    }
    settle();
    let ships = SENT.all().count();
    for _ in 0..ships.min(EACH_STEP) {
        let Some(key) = SENT.at(LOOKED.fetch_add(1, Relaxed)) else { return };
        match leave::here(key) {
            Some(ship) if decides(local::sector_key(ship.value())) == Decides::Here => tell(ship),
            Some(_) => SENT.remove(key),
            None => {
                SENT.remove(key);
                // It died with something: nobody is to go on naming it.
                if TOLD.of(key).is_some()
                    && !records::tell(records::TAKER, &Has::NOTHING.numbers(key, gate::tick()))
                {
                    full(key);
                }
            }
        }
    }
}

/// Every PC: do the record of what a ship of slot `slot` has.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let (key, own) = Has::of(numbers);
    let ship = leave::here(key);
    let is_its = ship.is_some_and(|ship| owner_now(local::sector_key(ship.value())) == slot);
    count(&DONE);
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, own.mark(), u64::from(is_its), 0);
    SUM.store(sum, Relaxed);
    // Also when it is void: on the owner's PC X4 has done it.
    let before = TOLD.of(key).and_then(|before| before.first(How::Tows));
    if let Some(thing) = own.first(How::Tows).filter(|&thing| Some(thing) != before) {
        LATE.remove(|(own, _)| own == thing);
        if is_its && !leave::stays_dead(thing, gate::tick()) {
            undone::stays(thing);
        }
        let is_anothers = is_its && slot != view_points::local_slot_now();
        if let Some(there) = leave::here(thing) {
            all_lose(there);
            // The end a record tells for this very step is the same event of X4's, and that one comes.
            if is_anothers && !leave::stays_dead(thing, gate::tick()) {
                stays(there);
            }
        } else if is_anothers && !leave::was_ended(thing) {
            count(&GONE);
        }
    }
    let Some(ship) = ship else {
        return TOLD.remove(key);
    };
    if !is_its {
        return count(&VOID);
    }
    // That one that cuts has nothing any longer is kept: what was in its part before is no longer there on its owner's PC.
    if own == Has::NOTHING && part_of(ship).is_none() {
        TOLD.remove(key);
        if slot == view_points::local_slot_now() && SENT.of(key) == Some(Some(own)) {
            SENT.remove(key);
        }
    } else if !TOLD.put(key, own) {
        full(key);
    }
}

/// The live `thing` is on the rope of another PC's ship: the moment X4 waits for here to end it does not come. X4 has
/// forgotten it on the owner's PC when the rope went on, and sets a new one there when the ship lets go.
fn stays(thing: Address) {
    let before = books::events_of(thing);
    books::cancel(thing, &[leave::ENDS]);
    STAYS.fetch_add(u64::from(books::events_of(thing) < before), Relaxed);
}

/// Every PC in the same step: an owner's ship has the live `thing` on its rope, so no ship of everybody's sectors has a
/// claim on it any longer. X4 does the same on the owner's PC when the rope goes on, but not to who claimed it since.
fn all_lose(thing: Address) {
    for _ in 0..LONGEST {
        let Some(rival) = takers(thing, How::Claims).find(|&own| is_everyones(own)) else { return };
        if give_back(rival, Some(thing)) == 0 {
            return;
        }
        count(&LOST);
    }
}

/// Every PC in the same step: the scripts of the live `ship` have ended, and will begin anew where it is now. They may have
/// run on one PC alone until now, or will from now on.
pub(super) fn anew(ship: Address) {
    if !pilot::is_ship(ship) {
        return;
    }
    FREED.fetch_add(give_back(ship, None), Relaxed);
    let key = leave::key_by_all(runtime_of(ship));
    if let Some(part) = part_of(ship) {
        count(&CUTTERS);
        end_cutting(ship, part, key.and_then(|key| TOLD.of(key)));
        let now = Has::NOTHING.with(scrap_in(ship)).mark();
        let sum = SUM.load(Relaxed) ^ DOMAIN;
        SUM.store(lockstep::seed(sum, gate::tick(), key.unwrap_or(0), now, 2, 0), Relaxed);
    }
    let Some(key) = key else { return };
    TOLD.remove(key);
    LATE.remove(|(_, own)| own == key);
    begin(ship, key);
}

/// Every PC in the same step: the `part` of the live `ship` that cuts wrecks up is about nothing any longer, and keeps the
/// scrap that was `told`; None: nothing was, so it has on every PC what it had when its sector got an owner.
fn end_cutting(ship: Address, part: Address, told: Option<Has>) {
    if ties(part, How::Cuts.at_the_ship()).next().is_some() || part.offset(BUSY).load_plain::<u8>() != 0 {
        count(&ENDED);
    }
    let scrap = told.map(|told| told.scrap());
    let ware = scrap.filter(|scrap| scrap.1 != 0).map(|scrap| (deal::ware_of(scrap.0), scrap.1));
    // Its drones are here where it was cutting: X4 ends their flight with it.
    local::by_some(|| {
        part.offset(BUSY).store_plain::<u8>(0);
        x4s::<StopFn>(STOP)(part, 0);
        x4s::<UntieFn>(UNTIE)(part);
        hushed::all_of(part, &[LOOKS]);
        hushed::all_of(ship, &[EJECTS]);
        if scrap.is_some() {
            part.offset(SCRAP + WARES).store_plain::<usize>(0);
        }
        match ware {
            Some((Some(ware), much)) => x4s::<AddFn>(ADD)(part.offset(SCRAP), ware, much.cast_signed(), 0),
            Some((None, _)) => full(leave::key_by_all(runtime_of(ship)).unwrap_or(0)),
            None => {}
        }
    });
}

/// Every PC: the live `ship`, by its key, is in an owned sector from now on, or in one of everybody's. Its owner tells what
/// it has, even if that is nothing and a record from before is on its way still.
pub(super) fn begin(ship: Address, key: u64) {
    let is_own = decides(local::sector_key(ship.value())) == Decides::Here;
    if !is_own || SENT.of(key).is_none() && is_free(ship) {
        SENT.remove(key);
    } else if !SENT.put(key, None) {
        full(key);
    }
}

/// What a question is answered with: ships, or the one thing of a ship, by their keys.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Named {
    /// The first `count`, in the order of their keys.
    all: [(u64, usize); NAMED],
    /// How many.
    count: usize,
}

impl Named {
    /// Nobody.
    pub(super) const NOBODY: Self = Self { all: [(0, 0); NAMED], count: 0 };

    /// And the object at `at` with the key `key`. False: there is no room.
    pub(super) fn add(&mut self, key: u64, at: usize) -> bool {
        let place = self.all[..self.count].partition_point(|own| own.0 < key);
        if self.all[..self.count].get(place).is_some_and(|own| own.0 == key) {
            return true;
        }
        if self.count == NAMED {
            return false;
        }
        self.all.copy_within(place..self.count, place + 1);
        self.all[place] = (key, at);
        self.count += 1;
        true
    }

    /// The live `object`, too.
    fn and(&mut self, object: Address) {
        let key = leave::key_by_all(runtime_of(object)).unwrap_or(0);
        if !self.add(key, object.value()) {
            full(key);
        }
    }

    /// One of them is not the one with the key `but`.
    pub(super) fn has_other(&self, but: u64) -> bool {
        self.all[..self.count].iter().any(|own| own.0 != but)
    }

    /// X4's own ties, which lead to `here`, answer a script as these do on every PC. Of two and more X4 has them in the order
    /// they were tied, another one where some are in our list: `.salvageclaimants.indexof` was 2 there and 1 here (MEASURED,
    /// buyers-0498-shared, 8,308). So those are laid in the order of their keys on every PC.
    pub(super) fn is_as_x4_says(&self, here: &Self) -> bool {
        self.count < 2 && self == here
    }

    /// Where they are.
    pub(super) fn places(&self) -> impl Iterator<Item = usize> + '_ {
        self.all[..self.count].iter().map(|own| own.1)
    }

    /// One number made of their keys.
    fn mark(&self) -> u64 {
        self.all[..self.count].iter().fold(self.count as u64, |all, own| lockstep::mix(all ^ own.0))
    }
}

/// A script at work asks for the property `number` of the object at `object`. The one X4 answers from.
pub(super) fn seen(object: usize, number: u32) -> usize {
    if number == promised::DOCK {
        return promised::seen(object);
    }
    if object == 0 || !covers(number) || !told::is_outside() {
        return object;
    }
    settle();
    let own = Address::new(object);
    let key = leave::key_by_all(runtime_of(own)).unwrap_or(0);
    let (list, here, all) = match number {
        TOWED if !pilot::is_ship(own) => return object,
        TOWED => (ROPE, of_ship(own, None), of_ship(own, Some(key))),
        _ => {
            let how = match number {
                TUG => How::Tows,
                CUTTER => How::Cuts,
                _ => How::Claims,
            };
            (how.at_the_thing(), of_thing(own, None, how), of_thing(own, Some(key), how))
        }
    };
    if told::is_common() && !answers::asking() {
        count(&ASKED);
        let sum = SUM.load(Relaxed) ^ DOMAIN;
        SUM.store(lockstep::seed(sum, gate::tick(), key, u64::from(number), all.mark(), 1), Relaxed);
    }
    if all.is_as_x4_says(&here) {
        return object;
    }
    count(&OTHERWISE);
    let ends = all.places().filter_map(|at| match number {
        CUTTER => part_of(Address::new(at)).map(Address::value),
        _ => Some(at),
    });
    told::tied(own, lay(list, ends))
}

/// What the live `ship` has on its rope: on this PC, or, by its `key`, for everybody.
fn of_ship(ship: Address, key: Option<u64>) -> Named {
    let mut own = Named::NOBODY;
    let thing = match key.filter(|_| !is_everyones(ship)) {
        Some(key) => TOLD.of(key).and_then(|told| told.first(How::Tows)).and_then(leave::here),
        None => things(ship, How::Tows).next(),
    };
    if let Some(thing) = thing {
        own.and(thing);
    }
    own
}

/// Who has the live `thing` so: on this PC, or, by its `key`, for everybody.
fn of_thing(thing: Address, key: Option<u64>, how: How) -> Named {
    let mut own = Named::NOBODY;
    takers(thing, how).filter(|&ship| key.is_none() || is_everyones(ship)).for_each(|ship| own.and(ship));
    let Some(key) = key else { return own };
    let told = TOLD.all().filter(|(_, told)| told.has(key, how)).map(|(ship, _)| (ship, false));
    let late = LATE.all().filter(|own| own.0 == key && how == How::Claims).map(|(_, ship)| (ship, true));
    for (ship, is_late) in told.chain(late) {
        if let Some(ship) = leave::here(ship).filter(|&ship| is_everyones(ship) == is_late) {
            own.and(ship);
        }
    }
    own
}

/// Words of a node of ours: X4 reads the next one and the other end.
const NODE: usize = 8;

/// Ties as X4 keeps them, for one of its questions.
#[derive(Clone, Copy)]
#[repr(C)]
struct Ties {
    /// Where the lists begin and end, one more word, and how many ties there are in all.
    head: [usize; 4],
    /// The lists.
    lists: [[usize; LIST / size_of::<usize>()]; ROPE],
    /// The head of all of them, then one node for each tie.
    nodes: [[usize; NODE]; NAMED + 1],
    /// Their other ends.
    ends: [[usize; NODE]; NAMED],
}

/// One after the other: X4 asks one thing at a time and keeps none.
static TIES: [Cell<Ties>; 4] = [const {
    Cell::new(Ties {
        head: [0; 4],
        lists: [[0; LIST / size_of::<usize>()]; ROPE],
        nodes: [[0; NODE]; NAMED + 1],
        ends: [[0; NODE]; NAMED],
    })
}; 4];
/// The next one's number.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Ties that lead to the objects at `ends` in the list `list`, and to nothing in any other. Where they are.
pub(super) fn lay(list: usize, ends: impl Iterator<Item = usize>) -> usize {
    let place = &TIES[NEXT.fetch_add(1, Relaxed) % TIES.len()];
    let mut own = place.get();
    let at = core::ptr::from_ref(place).expose_provenance();
    let node = |i: usize| at + core::mem::offset_of!(Ties, nodes) + i * size_of::<[usize; NODE]>();
    let end = |i: usize| at + core::mem::offset_of!(Ties, ends) + i * size_of::<[usize; NODE]>();
    let mut count = 0;
    for to in ends.take(NAMED) {
        own.ends[count][ENDS_AT / size_of::<usize>()] = to;
        count += 1;
        own.nodes[count] = [0; NODE];
        own.nodes[count][1] = node(count - 1);
        own.nodes[count][OTHER_END / size_of::<usize>()] = end(count - 1);
        own.nodes[count - 1][0] = node(count);
    }
    own.nodes[count][0] = node(0);
    own.nodes[0][1] = node(count);
    own.lists = [[node(0), 0, 0]; ROPE];
    own.lists[list - 1][1] = count;
    let first = at + core::mem::offset_of!(Ties, lists);
    own.head = [first, first + size_of_val(&own.lists), 0, count];
    place.set(own);
    at
}

/// The part of the `PERF_LAST` row. The first five are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_tk_asked", ASKED.load(Relaxed));
    row.u64("sown_tk_done", DONE.load(Relaxed));
    row.hex_u64("sown_tk_sum", SUM.load(Relaxed));
    row.u64("sown_tk_now", TOLD.all().count() as u64);
    row.u64("sown_tk_cutters", CUTTERS.load(Relaxed));
    for (name, value) in [
        ("sown_tk_told", &SENT_COUNT),
        ("sown_tk_otherwise", &OTHERWISE),
        ("sown_tk_void", &VOID),
        ("sown_tk_freed", &FREED),
        ("sown_tk_lost", &LOST),
        ("sown_tk_cut_short", &ENDED),
        ("sown_tk_strangers", &STRANGERS),
        ("sown_tk_later", &LATER),
        ("sown_tk_full", &FULL),
        ("sown_tk_stays", &STAYS),
        ("sown_tk_gone", &GONE),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_tk_full_of", FULL_OF.load(Relaxed));
}
