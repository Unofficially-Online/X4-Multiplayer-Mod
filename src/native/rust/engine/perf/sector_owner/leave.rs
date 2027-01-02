//! A ship that leaves a sector this PC works out for all, for another sector or for good. On the other PCs that sector
//! stands still, so nobody there posts the ship's crossing. The owner keeps the crossing back, writes the ship down and
//! tells it (`pieces`); some steps later every PC, the owner too, makes the ship what was written and lets it cross, all
//! in the same step. When something all PCs work out sends such a ship away, the other PCs drop the crossing: the owner's
//! comes. Between two sectors of one owner the ship waits for its record as well, or a mission script's search in one of
//! them would find it on one PC only; but nothing of it is written down: it stays the owner's.
//! A death there is told too (`records`): every PC posts it in the same step, so that every script and job count hears of
//! it then.
//! X4 also asks for a death some time from now: that is how long a wreck stays (1,800 s) or what floats (300 s). The
//! record says when, and every PC asks X4 for it in the record's step: X4's own queue does it on all of them in one step.
//! (MEASURED, m73r-both: told as a death of now, a wreck was gone 13 steps after the ship was shot, and what a drill broke
//! off a rock after 5.)
//! X4 kills one step behind the record, and what falls out has its key from the zone the victim is in then. So until then
//! the victim stays in the zone or dock the record put it into (`stays_dead`): X4 takes it into no other one, on no PC,
//! and when a turn that was told before the death lays it back to where it was, it goes there again (`dead_stay`).
//! MEASURED in t84-third, 2,451: two crates have the zone 0x9900b in their keys at the owner and 0x9d0fc on the other PC,
//! and kept other keys from then on. X4 hangs a thing that was put into another zone back in the next step (MEASURED live in
//! s85-busy, at things that drift: `zones`); that it did so with these two victims is INFERENCE. A turn could do the same.
//! Both are shut here, and `sown_lv_kept_dead` and `sown_lv_laid_back` count each.
//! What was made while its sector had an owner has a number of each PC's own list: a crate that fell out of a ship, a laser
//! tower. A drone all PCs have crosses like any ship (`over_border`), and its death of now is told like any other
//! (`sown_lv_own_told`). MEASURED in s84-save2: PC 2's ship took three such crates up, X4 killed them there and no record
//! said so; the turns told PC 1 that they were gone, and a turn takes only ships away: it kept them. For a death some time
//! from now each PC asks X4 itself, in the one step in which all make the thing or its wreck.
//! Whether a wreck stays is told with the death (`wrecks`), and how long X4's scripts still find who died is the same everywhere
//! (`remains`).
//! But once the others have the thing, its owner tells such a death too (`sown_lv_own_later`), and what a PC had asked X4
//! for by itself gives way to it (`ends_then`). READING: the drones of a ship that is gone end one after another, each some
//! part of a second behind the last, as X4 draws it for those it finds: every PC drew for itself. What the others lack ends
//! at its owner alone, for only that has it: a hand-over before then tells of neither, and it is one of those `lone` ends.
//! X4 asks for some deaths on another thread (`aside`): when no player of this PC is near a place any longer, it switches the
//! mass traffic there off and kills the small ships with a pilot it had made of it. By the rule `near` that is so on every PC
//! but the owner's as soon as the place has one. MEASURED in near90-, near91- and near92-first: such a ship, made on both PCs
//! in step 81, died on PC 1 alone in step 744 (`sown_lv_thread` 1 | 0), and a script every PC runs looked after its pilot on
//! PC 2 alone from then on. So these deaths go the way of all others: the owner says when.
//! X4 also takes a small ship away by itself in the midst of a record's work or a turn's, and there an end went through on every PC,
//! for the record itself may mean it. MEASURED: 8008ae4ef6719f60 (order311-0587-loop3) was gone on PCs 2 and 3 in 2,777, its owner's
//! record came in 2,781; 80085250b0f4a34b (names415-0585) in 2,666 and 2,675. Both are small ships of the traffic, their owner had
//! asked for the end before the others did, and what was told of the first one in between found nobody. So such an end is the
//! owner's to tell as well (`is_taken_by_x4`), and `sown_lv_taken_later` counts those that waited for it.
//! A script may put a ship into a zone that has no name all PCs know: the crossing waits for one (`whereto`).
//! A ship that enters such a sector needs none of this: its crossing is dispatched on every PC in the same step.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::c::{Opaque, slice, slice_mut};
use x4::data::{class_id, component, missile, thread_state, universe_id, warp_event, warp_record};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry, stack, tls};

use super::over_border::{self, Border};
use super::values::Reader;
use super::whereto::{self, Goes};
use super::{
    Decides, PLAN, aboard, after, ahead, asks, attention, berths, bodied, books, borders, built, carried,
    chased, choices, claims, comes_out, craft, crews, decides, doings, drops, ends, events, expands, fallen,
    fleets, found, gives, hands, how_hard, hushed, job_notes, job_ships, jumps, just_put, key_aboard, known,
    lacks, laid_out, later_places, launch_over, launched, leaders, local, lone, looks, loot, mined, misfits,
    nameless_ends, newer, orders, people, pieces, pilot, plans_apart, poses, powers, purse, radars, records,
    region_things, remains, rezoned, rooms_go, salvage, salvos, saves, script_ends, standing, stepped, stock,
    suit_home, taken_in, takers, told, tows, trade, travel, tunnel_ends, turns, undone, waits, wanted,
    way_out, wheeled, wings, with_a_drone, wreck_ends, wrecks, yards, zones,
};
use crate::determinism::creation::runtime_ids::routes_resolve::local_of;
use crate::determinism::creation::{world_created, world_identity};
use crate::determinism::random::warp_rng;

/// Crossings and deaths that wait at most: more than ships ever queue at the gates of one PC's sectors in some steps.
pub(super) const WAITING_MAX: usize = 512;
/// The words of one crossing.
const WORDS: usize = 46;
/// Its bytes.
pub(super) const BYTES: usize = WORDS * size_of::<u32>();
/// Which number of a death's record says who killed it,
pub(super) const BY: usize = 1;
/// and why, in X4's words.
const WHY: usize = 2;
/// X4's reasons when a script takes an object away, without an explosion and with one: there is no killer then.
const TAKEN_AWAY: [u32; 2] = [0xd, 0xe];
/// The same when a ship or station puts one of its own drones into its storage: that ship or station is the killer.
const PUT_AWAY: u32 = 1;
/// So far up a drone in its bay hangs under its ship or station, at most.
const PARENTS: usize = 8;
/// `WHY`: nobody killed it, and in the killer's place stands whose it was (`hands`).
const NAMES_OWNER: u64 = 1 << 32;
/// `WHY`: the owner knows that every PC has the victim, so what X4 raises at its end is raised on all of them in the same step
/// (`ended_for_all`, and `says_all_have`).
const ALL_HAVE: u64 = 1 << 35;
/// `WHY`: X4's reason itself; above it stand `NAMES_OWNER`, what `wrecks` says and `ALL_HAVE`.
const REASON: u64 = u32::MAX as u64;
/// Which number of a death's record says what the victim hangs on (`drops::place_of`).
const HANGS_ON: usize = 6;
/// and when it is to die, in the bits of X4's time; 0: now.
const WHEN: usize = 7;
/// What the record says of a victim that was made under an owner: a ship or a station that dies now, or anything that dies
/// some time later.
const OWNERS: u32 = 2;
/// X4's kind of the event that ends something (`KillFn`), on 9.00 and 634655.
pub(super) const ENDS: i32 = 0xeb;
/// A death less than this many seconds from now is one of now: its record takes half a second.
const SOON: f64 = 1.0;
/// Bytes of X4's WarpEvent: past its last flag, rounded up.
const EVENT_BYTES: usize = 0x40;
/// The event's two flags: a flight asked for it (`waits::is_ask`); X4 refuses a crossing into another sector when the
/// second one is not set.
const FLAGS: [usize; 2] = [0x30, 0x31];
/// The object the event's placement refers to, by runtime ID.
const PLACEMENT_ABOUT: usize = 0x10;
/// The random word's domain for a crossing let go, "X4LLEAVE".
const DOMAIN: u64 = 0x5834_4c4c_4541_5645;

/// Where the parts of a crossing stand in its words: the ship's portable key,
const SHIP: usize = 0;
/// the target space's,
const TARGET: usize = 2;
/// the key of the object the placement refers to, or of the killer (0: none),
const ABOUT: usize = 4;
/// the asked transform, or first the reason of the death, the step it was told in, whether it is a ship or a station and
/// what `aboard::tell` says,
const PLACE: usize = 6;
/// the placement,
const PLACEMENT: usize = 22;
/// the direction it pushes in,
const PUSH: usize = 38;
/// which of these the event has,
const HAS: usize = 42;
/// its flags,
const SETS: usize = 43;
/// and what the owner's order queue of the ship looks like, then its holds.
const QUEUE: usize = 44;
/// `HAS`: a transform, a placement, a direction, or it is a death.
const HAS_PLACE: u32 = 1;
/// See `HAS_PLACE`.
const HAS_PLACEMENT: u32 = 2;
/// See `HAS_PLACE`.
const HAS_PUSH: u32 = 4;
/// See `HAS_PLACE`.
const HAS_DEATH: u32 = 8;
/// `HAS`: the sector it leaves and the one it enters have the same owner.
const HAS_ONE_OWNER: u32 = 16;
/// `HAS`, here alone: it is told, and X4 may ask for it again until it is done.
const HAS_TOLD: u32 = 32;
/// It is a death in the place of a crossing that is told and not done yet.
const HAS_TOLD_BEFORE: u32 = 64;
/// `HAS`, here alone: `TARGET` is this PC's runtime ID of a zone that not all PCs know by a name yet (`whereto`), and the first
/// word of `QUEUE` the step X4 asked in.
const HAS_NUMBER: u32 = 128;
/// `HAS`: it stays in its sector, and goes into a highway there or out of one (`chased`); the last word of `QUEUE` is the step X4
/// asked in.
const HAS_ROAD: u32 = 256;
/// The bytes of the placement that hold something the other PCs can use: not the padding, the runtime ID and the pointer.
const PLACEMENT_KEPT: [u32; 16] = {
    let all = u32::MAX;
    [0xffff, all, all, 0, 0, 0, 0, 0, all, all, all, all, 0, 0, all, 0xff]
};

/// X4's WarpEvent constructor: event, target space, transform, placement, the two flags.
type ConstructFn = extern "C" fn(Opaque, Opaque, Opaque, Opaque, u8, u8) -> Opaque;
/// X4's WarpEvent::Dispatch: event, the ship as listener, the ship as the event's object, the time.
type DispatchFn = extern "C" fn(Opaque, Opaque, Opaque, f64);
/// X4's destructor of an event, slot 0; 0: the memory is ours.
type DestroyFn = extern "C" fn(Opaque, u32) -> Opaque;

/// X4's Component::Kill: victim, reason, killer, the time. It posts the event that all listeners get.
type KillFn = extern "C" fn(Address, u32, Address, f64);

/// One crossing or death in a form every PC can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Leaving(pub(super) [u32; WORDS]);

impl Leaving {
    /// Nothing.
    pub(super) const NOTHING: Self = Self([0; WORDS]);

    /// The key at `at`.
    fn key(&self, at: usize) -> u64 {
        u64::from(self.0[at]) | u64::from(self.0[at + 1]) << 32
    }

    /// Set the key at `at`.
    pub(super) fn set_key(&mut self, at: usize, key: u64) {
        self.0[at] = key as u32;
        self.0[at + 1] = (key >> 32) as u32;
    }

    /// The ship's portable key.
    pub(super) fn ship(&self) -> u64 {
        self.key(SHIP)
    }

    /// The portable key of the space it goes to.
    pub(super) fn target(&self) -> u64 {
        self.key(TARGET)
    }

    /// The ship with the key `ship`, which is told whole and stays in the zone or dock with the key `place`; 0: it is in none
    /// that has one.
    pub(super) fn staying(ship: u64, place: u64) -> Self {
        let mut own = Self::NOTHING;
        own.set_key(SHIP, ship);
        own.set_key(TARGET, place);
        own
    }

    /// The crossing X4's `event` asks of the ship `ship` into the space `target`; None when one of them has no key.
    pub(super) fn of(event: Address, ship: u64, target: u64) -> Option<Self> {
        Self::into(event, ship, key_of(target)?)
    }

    /// The same into the zone `zone`, which has no name for all yet, asked for in this step; both are this PC's runtime IDs.
    pub(super) fn into_unnamed(event: Address, ship: u64, zone: u64) -> Option<Self> {
        let mut own = Self::into(event, ship, 0)?;
        own.stands_by_number(zone, gate::tick() as u32);
        Some(own)
    }

    /// It goes into the zone with this PC's runtime ID `zone`, and X4 asked for it in step `since`.
    pub(super) fn stands_by_number(&mut self, zone: u64, since: u32) {
        self.set_key(TARGET, zone);
        self.0[HAS] |= HAS_NUMBER;
        self.0[QUEUE] = since;
    }

    /// The zone it stands by the number of has the name `key`, by which all PCs know it.
    pub(super) fn gets_name(&mut self, key: u64) {
        self.set_key(TARGET, key);
        self.0[HAS] &= !HAS_NUMBER;
        self.0[QUEUE] = 0;
    }

    /// Where it goes has a name all PCs know, or it goes nowhere.
    pub(super) fn has_name(&self) -> bool {
        self.0[HAS] & HAS_NUMBER == 0
    }

    /// See `of`: into the space with the portable key `target`.
    fn into(event: Address, ship: u64, target: u64) -> Option<Self> {
        let mut own = Self::NOTHING;
        own.set_key(SHIP, over_border::name_of(ship)?);
        own.set_key(TARGET, target);
        let place = event.offset(warp_event::TRANSFORM).read::<Address>()?;
        if !place.is_null() {
            own.0[PLACE..PLACEMENT].copy_from_slice(&place.read::<[u32; 16]>()?);
            own.0[HAS] |= HAS_PLACE;
        }
        let placement = event.offset(warp_event::PLACEMENT).read::<Address>()?;
        if !placement.is_null() {
            let words = placement.read::<[u32; 16]>()?;
            for (to, (word, kept)) in own.0[PLACEMENT..PUSH].iter_mut().zip(words.iter().zip(PLACEMENT_KEPT))
            {
                *to = word & kept;
            }
            own.0[HAS] |= HAS_PLACEMENT;
            let about = placement.offset(PLACEMENT_ABOUT).read::<u64>()?;
            if about != 0 {
                own.set_key(ABOUT, key_of(about)?);
            }
            let push = placement.offset(warp_record::proposed::DIRECTION).read::<Address>()?;
            if !push.is_null() {
                own.0[PUSH..HAS].copy_from_slice(&push.read::<[u32; 4]>()?);
                own.0[HAS] |= HAS_PUSH;
            }
        }
        let [first, second] = FLAGS;
        own.0[SETS] =
            u32::from(event.offset(first).read::<u8>()?) | u32::from(event.offset(second).read::<u8>()?) << 8;
        Some(own)
    }

    /// The death of the object with the runtime ID `victim`, by nobody yet; None when it has no key. What was made under an
    /// owner has one, too.
    fn death(victim: u64, reason: u32) -> Option<Self> {
        let mut own = Self::NOTHING;
        own.set_key(SHIP, key_by_all(victim)?);
        own.0[PLACE] = reason;
        own.0[PLACE + 1] = gate::tick() as u32;
        own.0[HAS] = HAS_DEATH;
        Some(own)
    }

    /// What a record says of a death (`die`).
    fn numbers(&self) -> records::Numbers {
        [
            self.ship(),
            self.key(ABOUT),
            u64::from(self.0[PLACE]),
            u64::from(self.0[PLACE + 1]),
            u64::from(self.0[PLACE + 2]),
            u64::from(self.0[PLACE + 3]),
            0,
            0,
        ]
    }

    /// It is a death.
    fn is_death(&self) -> bool {
        self.0[HAS] & HAS_DEATH != 0
    }

    /// It is told, and not done yet.
    fn is_told(&self) -> bool {
        self.0[HAS] & HAS_TOLD != 0
    }

    /// The death is off; what it leaves: that the crossing before it is told, when that is still to come.
    fn without_death(&self) -> Option<Self> {
        let is_to_come = self.0[HAS] & HAS_TOLD_BEFORE != 0;
        is_to_come.then(|| {
            let mut own = Self::NOTHING;
            own.set_key(SHIP, self.ship());
            own.0[HAS] = HAS_TOLD;
            own
        })
    }

    /// The sector the ship leaves and the one it enters have the same owner.
    pub(super) fn has_one_owner(&self) -> bool {
        self.0[HAS] & HAS_ONE_OWNER != 0
    }

    /// Mark it as one between two sectors of the same owner.
    pub(super) fn set_one_owner(&mut self) {
        self.0[HAS] |= HAS_ONE_OWNER;
    }

    /// It goes into a highway of the sector it is in, or out of one.
    pub(super) fn is_road(&self) -> bool {
        self.0[HAS] & HAS_ROAD != 0
    }

    /// Mark it as such a way that X4 asked for in step `tick`.
    pub(super) fn set_road(&mut self, tick: u64) {
        self.0[HAS] |= HAS_ONE_OWNER | HAS_ROAD;
        self.0[QUEUE + 1] = tick as u32;
    }

    /// The step X4 asked for such a way in.
    pub(super) fn asked_in(&self) -> u64 {
        self.0[QUEUE + 1].into()
    }

    /// The crossing as it is told: between two sectors of one owner it goes without the ship's state, but not when it `must`
    /// have it by now. It may have waited for a way since it was kept: the ship tows something, which crosses on every PC, or
    /// the sector it goes into is no longer one whose next turn tells of it (`is_told_there`).
    pub(super) fn whole_when(mut self, must: bool) -> Self {
        if must {
            self.0[HAS] &= !HAS_ONE_OWNER;
        }
        self
    }

    /// This PC decides for the sector the ship goes into, and goes on to: a turn of it will tell the others what the ship is.
    /// While it hands that sector over the turns are over, or the last of them may be read before the ship is there, and once
    /// it is everybody's there is none: its pilot worked here alone until now, and nobody would tell of that.
    /// (MEASURED in m82-late: two ships that came into a sector while it stood were otherwise in how they fly, and one in what
    /// its people do. That they came out of one of the same owner is an inference.)
    pub(super) fn is_told_there(&self) -> bool {
        let sector = here(self.target()).map(|space| local::sector_key(space.value()));
        sector.is_some_and(|key| has_next_turn(decides(key), PLAN.place_of(key).is_some_and(travel::leaves)))
    }

    /// Note what the order queue of `ship` and its holds look like now.
    pub(super) fn note_load(&mut self, ship: Address) {
        self.0[QUEUE..].copy_from_slice(&load_of(ship));
    }

    /// Write it into `out`; its bytes, None when they have no room.
    pub(super) fn write(&self, out: &mut [u8]) -> Option<usize> {
        for (bytes, word) in out.get_mut(..BYTES)?.chunks_exact_mut(size_of::<u32>()).zip(self.0) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
        Some(BYTES)
    }

    /// The crossing `from` begins with; None: there is none.
    pub(super) fn read(from: &mut Reader<'_>) -> Option<Self> {
        let mut own = Self::NOTHING;
        for word in &mut own.0 {
            *word = from.word()?;
        }
        Some(own)
    }

    /// The crossing: the pilot's scripts end in the old sector, X4's own event, built anew, is delivered at once, and the
    /// pilot begins anew in the new sector with the first order of the ship; so do the pilots of the ships docked in it.
    /// What the end of the scripts sets off belongs to the old sector; `draw` gives each part a random word of its own,
    /// however much the part before it drew. False: the ship or its target is gone. `orders`: what the owner sent of the
    /// orders of its ships.
    /// So does everybody else at a post aboard, `posts` (`travel::write_posts`): a defence computer keeps lists of who
    /// attacks the ship and what it shoots at, and only the owner's has them. (MEASURED, s74-busy: behind a crossing the
    /// computers of two ships asked other things on each PC.)
    fn cross(&self, time: f64, draw: impl Fn(u64, u64), orders: orders::Written<'_>, posts: &[u8]) -> bool {
        let (Some(ship), Some(target)) = (here(self.ship()), here(self.key(TARGET))) else {
            return false;
        };
        let [queue, holds] = load_of(ship);
        if queue != self.0[QUEUE] {
            QUEUES_APART.fetch_add(1, Relaxed);
        }
        if holds != self.0[QUEUE + 1] {
            trade::cargo_apart();
        }
        let pilots = pilot::Pilots::of(ship, key_with_drones);
        if pilots.more {
            lose(Loses::Crew, self.ship());
        }
        let told = hushed::last_told();
        ends::beside(ship, || {
            // The end of the scripts is the old sector's work still: what they clean up and raise is told by its owner.
            local::carry(true);
            for (ship, pilot) in pilots.all() {
                draw(1, ship);
                let own = decides(local::sector_key(pilot.value())) == Decides::Here;
                as_owner(own, || trade::ending(pilot, own, || pilot::stop(pilot)));
            }
            let own = decides(local::sector_key(ship.value())) == Decides::Here;
            for (object, person) in travel::aboard(posts).filter_map(|told| told.person()) {
                draw(5, object);
                as_owner(own, || trade::ending(person, own, || pilot::stop(person)));
            }
            as_owner(own, || {
                if !books::leaves(ship, self.ship()) {
                    lose(Loses::Books, self.ship());
                }
            });
            local::carry(false);
            orders_anew(ship, &pilots, told, orders, &draw);
        });
        radars::crosses(ship);
        stock::crosses(ship);
        draw(2, self.ship());
        let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        tows::crosses(runtime, borders::is_flown(ship), || self.dispatch(ship, target, time));
        let ships = || pilots.each().filter_map(|(key, _)| here(key)).chain([ship]);
        ships().for_each(takers::anew);
        for (ship, pilot) in pilots.each() {
            draw(3, ship);
            pilot::start(pilot);
            PILOTS.fetch_add(1, Relaxed);
            COMPUTERS.fetch_add(borders::is_computer(pilot).into(), Relaxed);
        }
        for told in travel::aboard(posts) {
            let begun = told.person().is_some_and(|(object, person)| {
                draw(6, object);
                told.begin_now(person)
            });
            (if begun { &POSTS } else { &POSTS_MISSING }).fetch_add(1, Relaxed);
        }
        // Last, so that nothing waits any more, whoever began or was moved.
        draw(9, self.ship());
        let is_everybodys = decides(local::sector_key(ship.value())) == Decides::Everyone;
        carried::crossed(is_everybodys, |id| {
            ships().any(|own| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>() == id)
        });
        // A player who is aboard crosses, too, and has none of a ship's fields (row 636, `salvos`).
        if is_ship_or_station(ship) {
            // By a speed that is the same on every PC now, and with what a launch took from it back.
            launch_over::crossed(ship);
            powers::crossed(ship);
        }
        bodied::begins(runtime);
        poses::rests_in(ship);
        poses::begins(runtime);
        if is_everybodys {
            just_put::puts(runtime);
            salvos::crossed(ship, self.ship());
            plans_apart::crossed(ships(), key_with_drones);
            how_hard::anew(ships().filter(|&own| is_ship_or_station(own)));
        }
        way_out::crossed(ship);
        true
    }

    /// It is delivered now, at the game time `time`, as X4 would have done, and nothing else. False: the ship or its target
    /// is gone.
    pub(super) fn arrives(&self, time: f64) -> bool {
        let both = here(self.ship()).zip(here(self.key(TARGET)));
        if let Some((ship, target)) = both {
            wings::enters(ship, target.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
            self.dispatch(ship, target, time);
            way_out::crossed(ship);
            how_hard::anew(core::iter::once(ship).filter(|&own| is_ship_or_station(own)));
        }
        both.is_some()
    }

    /// X4 does it on this PC alone, which works its sector out, as if it had not been kept. Where every PC works it out by now, or
    /// where it was to go is gone, X4 counts the ship as stuck, and its pilot looks for another way.
    fn goes_alone(&self) {
        let Some(ship) = here(self.ship()) else {
            return;
        };
        let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        waits::ends(runtime, self.ship(), gate::tick(), true);
        let named = || here(self.target());
        let by_number = || registry::find(self.target()).map(Address::of);
        let target = if self.has_name() { named() } else { by_number() };
        let is_own = decides(local::sector_key(ship.value())) == Decides::Here;
        let Some(target) = target.filter(|_| is_own) else {
            return;
        };
        travel::between_steps(|| {
            let time = tls::x4_block().offset(thread_state::GAME_TIME).load_plain::<f64>();
            local::carry(true);
            let goes = || as_owner(true, || self.dispatch(ship, target, time));
            guard::finally(goes, || local::carry(false));
            note_crossed(self.ship(), time, gate::tick());
        });
    }

    /// X4's event, built anew, is delivered to `ship` at once.
    fn dispatch(&self, ship: Address, target: Address, time: f64) {
        let place = core::array::from_fn(|i| f32::from_bits(self.0[PLACE + i]));
        told::enters(ship, target, Some(place).filter(|_| self.0[HAS] & HAS_PLACE != 0));
        let mut placement = [0u64; 8];
        let mut push = [0u32; 4];
        push.copy_from_slice(&self.0[PUSH..HAS]);
        for (to, pair) in placement.iter_mut().zip(self.0[PLACEMENT..PUSH].chunks_exact(2)) {
            *to = u64::from(pair[0]) | u64::from(pair[1]) << 32;
        }
        placement[PLACEMENT_ABOUT / 8] = runtime_of(self.key(ABOUT));
        if self.0[HAS] & HAS_PUSH != 0 {
            placement[warp_record::proposed::DIRECTION / 8] = push.as_ptr() as u64;
        }
        let mut place = Aligned([0u32; 16]);
        place.0.copy_from_slice(&self.0[PLACE..PLACEMENT]);
        let mut event = Aligned([0u32; EVENT_BYTES / 4]);
        let given = |bit: u32, at: usize| Opaque::of_value(if self.0[HAS] & bit != 0 { at } else { 0 });
        let event = Opaque::of_value(event.0.as_mut_ptr() as usize);
        let [first, second, ..] = self.0[SETS].to_le_bytes();
        let from = comes_out::space_of(ship);
        let listener = Opaque::of_value(ship.value());
        constructor()(
            event,
            Opaque::of_value(target.value()),
            given(HAS_PLACE, place.0.as_ptr() as usize),
            given(HAS_PLACEMENT, placement.as_ptr() as usize),
            first,
            second,
        );
        let before = wheeled::Before::of([first != 0, second != 0], ship, target);
        warp_event::function::DISPATCH.as_c_fn::<DispatchFn>()(event, listener, listener, time);
        wheeled::came(self.ship(), ship, target, before);
        if let Some(destroy) = image::address(warp_event::global::VTABLE.rva).read::<Address>()
            && let Some(destroy) = destroy.as_c_fn::<DestroyFn>()
        {
            destroy(event, 0);
        }
        comes_out::comes(ship, from, !self.has_one_owner());
    }
}

/// 16-aligned, as X4's vector loads want it.
#[repr(C, align(16))]
struct Aligned<const N: usize>([u32; N]);

/// The crossings kept back, on the frame thread.
static WAITING: [Cell<Leaving>; WAITING_MAX] = [const { Cell::new(Leaving::NOTHING) }; WAITING_MAX];
/// How many.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// Crossings kept back in the session.
static HELD: AtomicU64 = AtomicU64::new(0);
/// Crossings of a ship another PC decides for, dropped here.
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// Crossings let go, on every PC the same.
static LET_GO: AtomicU64 = AtomicU64::new(0);
/// Crossings whose ship or target was gone when they were let go, on every PC the same.
static GONE: AtomicU64 = AtomicU64::new(0);
/// The first ships that were gone since the last file before this one, each as its key and, for a death, 1 << 63 with the
/// step it was told in and its reason. What became of them is only seen by looking at such a ship.
static GONE_LAST: Cell<[[u64; 2]; GONE_NOTED]> = Cell::new([[0; 2]; GONE_NOTED]);
/// What `GONE_LAST` says is in the log already.
static GONE_SHOWN: AtomicBool = AtomicBool::new(false);
/// How many of them are noted.
const GONE_NOTED: usize = 4;
/// Crossings that could not be kept back: X4 did them on this PC alone. More than 0: out of step.
static LOST: AtomicU64 = AtomicU64::new(0);
/// The first of them, or of the other things that are lost here: where (`Loses`), which thing, and the step.
static LOST_FIRST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Where something is lost here. The row SECTOR_LOST has their names, in this order (session/own_snap/own_snap.h).
#[derive(Clone, Copy)]
enum Loses {
    /// A crossing whose ship has no name all PCs know,
    Ship = 1,
    /// one of which where it goes has none,
    Target,
    /// or what its place counts from; the row has the ship then.
    About,
    /// There was no room to keep a crossing.
    Room,
    /// More pilots aboard a ship that crosses than can be done,
    Crew,
    /// what is written of it in X4's books could not be taken out.
    Books,
    /// A death for some time from now that could not be told,
    Later,
    /// and one of now.
    Death,
    /// `Crew`, of a ship that stays in its sector.
    Staying,
}

/// Something of the thing with the key `key` is lost at `place`: from here on this PC is out of step.
fn lose(place: Loses, key: u64) {
    LOST.fetch_add(1, Relaxed);
    if LOST_FIRST[0].load(Relaxed) == 0 {
        let first = [place as u64, key, gate::tick()];
        LOST_FIRST.iter().zip(first).for_each(|(to, own)| to.store(own, Relaxed));
    }
}

/// The crossing of the ship `ship` into `target`, both this PC's runtime IDs, could not be read: which of its names is missing,
/// and the thing that has none.
fn lose_unread(ship: u64, target: u64) {
    let (place, thing) = if over_border::name_of(ship).is_none() {
        (Loses::Ship, ship)
    } else if key_of(target).is_none() {
        (Loses::Target, target)
    } else {
        (Loses::About, ship)
    };
    lose(place, key_by_all(thing).unwrap_or(thing));
}

/// Deaths told in the session.
static DEATHS: AtomicU64 = AtomicU64::new(0);
/// Deaths done, on every PC the same.
static DIED: AtomicU64 = AtomicU64::new(0);
/// Deaths for later this PC told,
static LATER: AtomicU64 = AtomicU64::new(0);
/// and those X4 was asked for here, on every PC the same but for what is not here yet.
static WILL_DIE: AtomicU64 = AtomicU64::new(0);
/// Deaths told by a killer only this PC has, a drone that was let out since the sector's last turn: its leader is named,
static BY_LEADER: AtomicU64 = AtomicU64::new(0);
/// or nobody, for it has none that every PC has. X4 gives nobody anything for these.
static BY_NOBODY: AtomicU64 = AtomicU64::new(0);
/// Crossings of a ship only the owner has, made in the sector: it stays there.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Crossings between two sectors of one owner, on every PC the same.
static ONE_OWNER: AtomicU64 = AtomicU64::new(0);
/// Crossings X4 had asked for before the ship crossed, and delivers after: heard by nobody.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Records of another PC about a ship that is written down already: what they do to it is undone, on every PC the same.
static RACED: AtomicU64 = AtomicU64::new(0);
/// Records of this PC told about a ship after it was written down: done after its crossing, to a pilot that may know
/// nothing of it, on every PC the same.
static AFTER: AtomicU64 = AtomicU64::new(0);
/// The last ships that crossed, each with the game time and the step.
static CROSSED: [Cell<(u64, f64, u64)>; CROSSED_MAX] = [const { Cell::new((0, 0.0, 0)) }; CROSSED_MAX];
/// How many did.
static CROSSED_COUNT: AtomicUsize = AtomicUsize::new(0);
/// See `CROSSED`: more than cross in the step or two an event waits.
const CROSSED_MAX: usize = 64;
/// The last ones a record killed: the key, the zone or dock it was put into, the step, and whether every PC has it (1).
static KILLED: [Cell<[u64; 4]>; KILLED_MAX] = [const { Cell::new([0; 4]) }; KILLED_MAX];
/// Those the owner said every PC has, and that are not here.
static SHORT: AtomicU64 = AtomicU64::new(0);
/// Deaths this PC told of what has a number all PCs share, though no turn of its sector had it yet.
static UNTURNED: AtomicU64 = AtomicU64::new(0);
/// See `of_what_hangs`.
static ON_ROCKS: AtomicU64 = AtomicU64::new(0);
/// How many were.
static KILLED_COUNT: AtomicUsize = AtomicUsize::new(0);
/// See `KILLED`: more than die in two steps.
const KILLED_MAX: usize = 64;
/// Changes of zone X4 had for one of these and did not get, on this PC,
static KEPT_DEAD: AtomicU64 = AtomicU64::new(0);
/// and how often a turn had laid one elsewhere.
static LAID_BACK: AtomicU64 = AtomicU64::new(0);
/// Deaths told of what was made under an owner,
static OWN_TOLD: AtomicU64 = AtomicU64::new(0);
/// and those X4 wanted in another PC's sector: its owner says when.
static OWN_DROPPED: AtomicU64 = AtomicU64::new(0);
/// Drones X4 would have put away on this PC alone while it did a record or wrote a turn down: they stay.
static STAYS_OUT: AtomicU64 = AtomicU64::new(0);
/// The same outside such work, some time from now, of a drone made under the owner: see `hold_death`.
static STAYS_LATER: AtomicU64 = AtomicU64::new(0);
/// Ships whose end some time from now their owner's X4 keeps to itself, for the others did not have them when it was asked.
/// Expected: 0. Otherwise a turn or a hand-over may give all PCs a ship that ends on one alone.
static LATER_ALONE: AtomicU64 = AtomicU64::new(0);
/// Ships that ended on this PC in such work though no record says so, in a sector another PC works out. None is expected:
static UNASKED: AtomicU64 = AtomicU64::new(0);
/// the last of them, and why.
static UNASKED_LAST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Whom the record of a death has X4 kill just now, by address; 0: nobody.
static ENDING: AtomicUsize = AtomicUsize::new(0);
/// Whom we have X4 end just now without such a record (`ends`), by address; 0: nobody.
static OURS: AtomicUsize = AtomicUsize::new(0);
/// Ships X4 wanted to take away on this PC in a record's work or a turn's: they wait for their owner's record.
static TAKEN_LATER: AtomicU64 = AtomicU64::new(0);
/// Ships and stations X4 was asked to kill some time from now: nobody puts these anywhere before (this PC's own).
static SHIPS_LATER: AtomicU64 = AtomicU64::new(0);
/// Kills asked for on another thread for which there was no room (`ASIDE`): X4 did them on this PC alone. Must be none.
static OTHER_THREAD: AtomicU64 = AtomicU64::new(0);
/// Those that wait for this PC's next message,
static ASIDE: Aside<256> = Aside::new();
/// how many there were,
static PUT_ASIDE: AtomicU64 = AtomicU64::new(0);
/// and those that were another PC's to say: each PC's own numbers.
static ASIDE_DROPPED: AtomicU64 = AtomicU64::new(0);
/// Those whose place was everybody's before they could be told, so they live on. Must be none.
static ASIDE_LEFT: AtomicU64 = AtomicU64::new(0);
/// Deaths of what is no ship and no station, and was gone in their step: nobody hears of them, on no PC.
static EXPIRED: AtomicU64 = AtomicU64::new(0);
/// Of those the ships, and what was made under an owner, that were to die some time later. What was gone before its record
/// came counts on every PC: only where the PCs differ does one lack something;
static NOT_HERE: AtomicU64 = AtomicU64::new(0);
/// the key of the last one.
static NOT_HERE_LAST: AtomicU64 = AtomicU64::new(0);
/// Deaths for later of what is here and lies nowhere: X4 is not asked. Each PC's own.
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// Records of the death, some time later, of what was made under an owner: the same on every PC.
static OWN_LATER: AtomicU64 = AtomicU64::new(0);
/// What X4 had been asked for here about the end of one of those, or of such a ship that dies now, and forgot: this PC's
/// own.
static GAVE_WAY: AtomicU64 = AtomicU64::new(0);
/// Pilots started anew, on every PC the same.
static PILOTS: AtomicU64 = AtomicU64::new(0);
/// and how many of them are computers, as a Xenon ship's: by the rule `near` it was 0 as long as they counted as players.
static COMPUTERS: AtomicU64 = AtomicU64::new(0);
/// People at another post of a ship that crossed, begun anew with what the owner's kept in mind, on every PC the same;
static POSTS: AtomicU64 = AtomicU64::new(0);
/// and those who were not at their post here, or could not begin.
static POSTS_MISSING: AtomicU64 = AtomicU64::new(0);
/// Ships whose order queue was not the owner's when they crossed.
static QUEUES_APART: AtomicU64 = AtomicU64::new(0);
/// See `no_drones`.
static NO_DRONES: AtomicU64 = AtomicU64::new(0);
/// What an owner kept back or told is done now, or its state is written into this PC's world: X4's functions run as
/// they are.
static GOING: AtomicBool = AtomicBool::new(false);
/// This PC does what a sector's owner does in the same step for itself: the owner tells what comes of it.
static AGAIN: AtomicBool = AtomicBool::new(false);
/// It is that owner (`as_owner`).
static OWNERS_WORK: AtomicBool = AtomicBool::new(false);

/// From now on (`on`) X4's functions run as they are, or no longer.
pub(super) fn as_is(on: bool) {
    GOING.store(on, Relaxed);
}

/// X4's functions run as they are: nothing is kept back, dropped or told.
pub(super) fn is_as_is() -> bool {
    GOING.load(Relaxed)
}

/// In a record's step every PC runs `work`, which is the work of the sector that told it. For its owner (`own`) it is that
/// still: what comes of it is kept back and told as ever. For the others X4's functions run as they are, but no script
/// outside hears of it from them (`news`), and nothing they would do to anybody else is done (`is_everybodys`): it would
/// be done twice, and the first time on their PCs alone.
pub(super) fn as_owner(own: bool, work: impl FnOnce()) {
    owners_work(own);
    guard::finally(work, records_work);
}

/// The work of `as_owner` begins.
pub(super) fn owners_work(own: bool) {
    as_is(!own);
    AGAIN.store(!own, Relaxed);
    OWNERS_WORK.store(own, Relaxed);
}

/// It is over: the rest of the record is everybody's.
pub(super) fn records_work() {
    AGAIN.store(false, Relaxed);
    OWNERS_WORK.store(false, Relaxed);
    as_is(true);
}

/// See `as_owner`: the owner tells what is raised now.
pub(super) fn is_again() -> bool {
    AGAIN.load(Relaxed)
}

/// See `as_owner`: this PC is the owner, and the others do its work after it.
pub(super) fn is_owners_work() -> bool {
    OWNERS_WORK.load(Relaxed)
}

/// X4's functions run as they are, on every PC alike: what comes of it is everybody's.
pub(super) fn is_everybodys() -> bool {
    is_as_is() && !is_again()
}

/// Nothing is kept back any longer: another session begins.
pub(super) fn forget() {
    COUNT.store(0, Relaxed);
    LOST.store(0, Relaxed);
    LOST_FIRST[0].store(0, Relaxed);
    ASIDE.clear();
    lacks::forget();
    CROSSED.iter().for_each(|kept| kept.set((0, 0.0, 0)));
    KILLED.iter().for_each(|kept| kept.set([0; 4]));
    pieces::forget();
}

/// Only this PC has the object with runtime ID `runtime`: its ID is from this PC's own list.
pub(super) fn only_here(runtime: u64) -> bool {
    local_of(runtime as u32 & universe_id::INDEX_MASK).is_some()
}

/// The portable key of runtime ID `runtime`; None: it has none, or only this PC has the object.
pub(super) fn key_of(runtime: u64) -> Option<u64> {
    Some(runtime).filter(|&own| !only_here(own)).and_then(key_by_all)
}

/// The portable key of runtime ID `runtime`, an object that every PC has; None: it has none. What was made while its sector
/// had an owner keeps a number of this PC's own list, on every PC and for good, so `key_of` takes it for a stranger.
pub(super) fn key_by_all(runtime: u64) -> Option<u64> {
    Some(world_identity::portable_key(runtime)).filter(|&key| key != 0)
}

/// The portable key of runtime ID `runtime` for what this PC tells now; None: it has none, or the others will not have the
/// object when they hear of it. `key_of` has none for a zone, a crate or a wreck that was made under an owner either, though
/// a turn told it and it is the same for all: ships in such zones were told to nobody (MEASURED, 1,417 of 74,691 in
/// s79b-long: the scripts of all PCs saw them where they had been last).
pub(super) fn key_told(runtime: u64) -> Option<u64> {
    key_of(runtime)
        .or_else(|| known::key_for_all(registry::find(runtime).map(Address::of)?).map(|(key, _)| key))
}

/// The portable key of runtime ID `runtime` where a sector changes hands and at a border: also of a drone that was sent out
/// under an owner. It keeps a number of each PC's own, so `key_of` has none for it, and nobody was told what its pilot was
/// about: he neither ended nor began at the hand-over. MEASURED in both PCs' saves of near16-shot: all other pilots of a
/// sector had begun anew, those of its four drones had not. On its owner's PC each still flew where it was to mine, on the
/// other none had ever begun, and in step 2,143 one asked for a dock on one PC alone. None: only this PC has it so far.
/// THE SMALL TRAFFIC'S SHIPS ARE NO DRONES. X4 makes them where a player is near, so the owner alone has them, with numbers of
/// its own list as well, and they end with the hand-over (`craft`). MEASURED, four games of kit 0518: the owner told the others
/// of the pilots, holds and stores of its police and passers-by, 1 in near18-meet, 2 in near18-shot, 16 in docks18-start2, 21 in
/// docks18-own2. The others had none of them, so their list of who is to begin anew was so much shorter.
pub(super) fn key_with_drones(runtime: u64) -> Option<u64> {
    let is_drone = || {
        let ship = registry::find(runtime).map(Address::of).filter(|&own| pilot::is_ship(own));
        let is_traffics = ship.is_some_and(craft::ends_here);
        NO_DRONES.fetch_add(is_traffics.into(), Relaxed);
        is_told_drone(ship.is_some(), is_traffics, || launched::is_new(runtime))
    };
    or_drone(key_of(runtime), is_drone, || key_by_all(runtime))
}

/// What has a number of this PC's own is a drone the others have as well: a ship, not one of the small traffic, and no longer new.
pub(super) fn is_told_drone(is_ship: bool, is_traffics: bool, is_new: impl FnOnce() -> bool) -> bool {
    is_ship && !is_traffics && !is_new()
}

/// How often `key_with_drones` was asked for a ship of the small traffic that only this PC has: this PC's own number.
pub(super) fn no_drones() -> u64 {
    NO_DRONES.load(Relaxed)
}

/// See `key_with_drones`: the name `of_all`, else that of what `is_drone`.
pub(super) fn or_drone(
    of_all: Option<u64>,
    is_drone: impl FnOnce() -> bool,
    own: impl FnOnce() -> Option<u64>,
) -> Option<u64> {
    of_all.or_else(|| if is_drone() { own() } else { None })
}

/// This PC's runtime ID of a portable key; 0: none.
pub(super) fn runtime_of(key: u64) -> u64 {
    if key == 0 {
        return 0;
    }
    let saved = world_identity::runtime_of(key);
    if saved != 0 { saved } else { world_created::runtime_of(key) }
}

/// This PC's object with the portable key `key`.
pub(super) fn here(key: u64) -> Option<Address> {
    Some(runtime_of(key)).filter(|&runtime| runtime != 0).and_then(registry::find).map(Address::of)
}

/// X4's constructor; the gate stands in front of it (determinism/random/warp_rng), which changes nothing here.
fn constructor() -> ConstructFn {
    image::address(warp_rng::CTOR).as_c_fn::<ConstructFn>().expect("sector_owner: WarpEvent's constructor")
}

/// X4 is about to deliver the crossing `event`, asked for at the game time `time`, to the ship `ship`. True: X4 must not
/// deliver it, every PC does in the step of its record.
pub(crate) fn hold(event: Address, ship: Address, time: f64) -> bool {
    let is_held = holds(event, ship, time);
    stepped::warps(ship, || {
        let may_leave = event.offset(FLAGS[1]).read::<u8>().unwrap_or(0) != 0;
        let who = decides(local::sector_key(ship.value()));
        [waits::is_ask(event), may_leave, who == Decides::Here, who == Decides::Elsewhere, is_held]
    });
    is_held
}

/// See `hold`.
fn holds(event: Address, ship: Address, time: f64) -> bool {
    if !super::requested() || !gate::on_frame_thread() || gate::boot_phase() != 3 || event.is_null() {
        return false;
    }
    let runtime = ship.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    let key = key_with_drones(runtime);
    let any_key = key.or_else(|| key_by_all(runtime)); // a wreck made under an owner has only that
    if any_key.is_some_and(|key| has_crossed(key, time)) {
        LATE.fetch_add(1, Relaxed);
        return true;
    }
    if key.is_some_and(|key| stays_dead(key, gate::tick())) {
        KEPT_DEAD.fetch_add(1, Relaxed);
        return true;
    }
    let target = event.offset(warp_event::TARGET_SPACE).read::<u64>().unwrap_or(0);
    if tows::follows(ship) {
        if let Some(key) = any_key {
            note_crossed(key, time, gate::tick());
        }
        goes_in(event, ship, target);
        return false;
    }
    // Three of the four events a flight's own update makes may not leave the sector, and change the zone all the same.
    let may_leave = event.offset(FLAGS[1]).read::<u8>().unwrap_or(0) != 0;
    if !may_leave && !waits::is_ask(event) {
        return false;
    }
    let from = local::sector_key(ship.value());
    let who = decides(from);
    if !may_leave && who == Decides::Everyone {
        return false;
    }
    if who == Decides::Everyone {
        if jumps::waits(event, ship, runtime, [from, target]) {
            return true;
        }
        wings::enters(ship, target);
        goes_in(event, ship, target);
        return false;
    }
    let Some(space) = registry::find(target).map(Address::of) else {
        return false; // gone: X4 cancels the ship's order, inside its sector
    };
    if local::sector_key(space.value()) == from {
        if zones::hangs_as_told(ship, from, who) {
            return true;
        }
        rezoned::leaves(ship, from, who);
        if !waits::is_ask(event) {
            return false;
        }
        // X4 flies the ships of a sector that stands still on, on every PC, and lets them ask for another zone. The way
        // into a highway and out of it is X4's: a ship asks for that once, and would stand there for ever.
        if laid_out::is_highway(space) || laid_out::is_nowhere(ship) {
            return chased::holds(event, [ship, space], runtime, from, who);
        }
        // Between two turns the others' ships change their zones here as X4 will, and the next turn puts them right.
        let closes = || turns::is_still(from) || PLAN.place_of(from).is_some_and(travel::somebody_begins);
        return (who == Decides::Elsewhere && waits::is_old(runtime) || closes()) && waits::stays(runtime);
    }
    if !may_leave {
        return false; // X4 refuses it
    }
    if who == Decides::Elsewhere {
        DROPPED.fetch_add(1, Relaxed);
        waits::begins(runtime, gate::tick(), false);
        return true;
    }
    let one_owner = decides(local::sector_key(space.value())) == Decides::Here;
    match over_border::asks(ship, runtime, one_owner) {
        Border::Goes => {}
        Border::Waits => {
            _ = waits::stays(runtime); // without room its ask stands, and the pilot looks for another way: it never goes alone
            return true;
        }
        Border::Stays => return true,
        own @ (Border::Untold | Border::AsEver) => {
            STRANGERS.fetch_add((!one_owner).into(), Relaxed);
            return !one_owner || own == Border::Untold;
        }
    }
    waits::begins(runtime, gate::tick(), true);
    let unnamed = || {
        let may_wait = whereto::may_wait(space);
        may_wait.then(|| Leaving::into_unnamed(event, runtime, target)).flatten()
    };
    let Some(mut crossing) = Leaving::of(event, runtime, target).or_else(unnamed) else {
        lose_unread(runtime, target);
        return false;
    };
    if is_told(crossing.ship()) || is_dying(crossing.ship()) {
        return true;
    }
    if one_owner && !pieces::tows(runtime) {
        crossing.set_one_owner();
    }
    let kept = keep(crossing);
    if kept {
        HELD.fetch_add(1, Relaxed);
    } else {
        lose(Loses::Room, crossing.ship());
    }
    kept
}

/// X4's `event` takes the ship with the runtime ID `ship`, whose sector this PC works out, into `space`: a highway there, or out of
/// one. It is kept back and told. False: that could not be done.
pub(super) fn keep_road(event: Address, ship: u64, space: Address) -> bool {
    let target = space.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let unnamed = || whereto::may_wait(space).then(|| Leaving::into_unnamed(event, ship, target)).flatten();
    Leaving::of(event, ship, target).or_else(unnamed).is_some_and(|mut own| {
        own.set_road(gate::tick());
        keep(own)
    })
}

/// This PC, between two steps: of the ways of `keep_road` that are not told yet those that wait no longer. `is_over` says so, by
/// the step X4 asked in and the sector the ship is in.
pub(super) fn end_roads(is_over: impl Fn(u64, u64) -> bool) {
    let ends = |own: &Leaving| {
        let ship = Some(own).filter(|own| own.is_road()).and_then(|own| here(own.ship()));
        ship.is_some_and(|ship| is_over(own.asked_in(), local::sector_key(ship.value())))
    };
    while let Some(own) = untold().find(&ends) {
        crossed(own.ship());
        own.goes_alone();
    }
}

/// Every PC in the same step: X4 delivers `event`, which moves `ship` into the space with the runtime ID `target`.
fn goes_in(event: Address, ship: Address, target: u64) {
    if let Some(space) = registry::find(target).map(Address::of) {
        let place = event.offset(warp_event::TRANSFORM).read::<Address>().filter(|at| !at.is_null());
        told::enters(ship, space, place.and_then(|at| at.read::<[f32; 16]>()));
    }
}

/// A sector for which this PC `decides` so, and which it `leaves` or not, has a turn that tells who came in by now.
pub(super) const fn has_next_turn(decides: Decides, leaves: bool) -> bool {
    matches!(decides, Decides::Here) && !leaves
}

/// The ship `key` has crossed, on every PC in the same step, after `time`. What the flight asks for has no time (0): X4
/// delivers it in the step it is asked for in, and the records are done before that, so it is never of the sector the
/// ship has left. Were it old, the ship could not go through any gate until 64 others had crossed.
pub(super) fn has_crossed(key: u64, time: f64) -> bool {
    time > 0.0 && CROSSED.iter().any(|kept| kept.get().0 == key && time <= kept.get().1)
}

/// The ship `key` has crossed in step `tick` or behind it, as far as `CROSSED` goes back.
pub(super) fn crossed_since(key: u64, tick: u64) -> bool {
    key != 0 && CROSSED.iter().any(|kept| kept.get().0 == key && tick <= kept.get().2)
}

/// The ship `key` crosses now, at the game time `time`, in step `tick`.
pub(super) fn note_crossed(key: u64, time: f64, tick: u64) {
    let count = CROSSED_COUNT.fetch_add(1, Relaxed);
    CROSSED[count % CROSSED_MAX].set((key, time, tick));
}

/// A record had X4 kill the one with the key `key`, put into `place`, in step `tick`; `all_have` it, as its owner knows.
pub(super) fn note_killed(key: u64, place: u64, tick: u64, all_have: bool) {
    let count = KILLED_COUNT.fetch_add(1, Relaxed);
    KILLED[count % KILLED_MAX].set([key, place, tick, all_have.into()]);
}

/// In step `tick` X4 ends the one with the key `key`, by a record, and every PC has it: all of them hear of it now.
pub(super) fn ended_for_all(key: u64, tick: u64) -> bool {
    KILLED.iter().map(Cell::get).any(|[own, _, since, all_have]| {
        key != 0 && own == key && all_have != 0 && (since..=since + 1).contains(&tick)
    })
}

/// Those a record killed in step `tick` or in the one before, with where they are: X4 may not have done it yet.
fn killed_now(tick: u64) -> impl Iterator<Item = [u64; 2]> {
    let all = KILLED.iter().map(Cell::get);
    all.filter(move |&[key, _, since, _]| key != 0 && (since..=since + 1).contains(&tick))
        .map(|[key, place, ..]| [key, place])
}

/// In step `tick` the one with the key `key` stays where the record of its death put it.
pub(super) fn stays_dead(key: u64, tick: u64) -> bool {
    killed_now(tick).any(|[own, _]| own == key)
}

/// A record ended the one with the key `key`, not long ago.
pub(super) fn was_ended(key: u64) -> bool {
    key != 0 && KILLED.iter().any(|own| own.get()[0] == key)
}

/// Another PC's turn is written: whom it laid elsewhere goes back to where the record of their death put them.
pub(super) fn dead_stay() {
    for [key, place] in killed_now(gate::tick()).filter(|&[_, place]| place != 0) {
        if pieces::into_place(key, place).is_some_and(|did| did > 0) {
            LAID_BACK.fetch_add(1, Relaxed);
        }
    }
}

/// What the record of a death says of when it is to be: 0 when that is now, or `SOON`.
pub(super) fn when(time: f64, now: f64) -> u64 {
    if time > now + SOON { time.to_bits() } else { 0 }
}

/// Whom the record of a death names as the killer, by portable key: who did it, or who leads it when only this PC has it.
/// 0: nobody.
fn killer_key(killer: Address) -> u64 {
    let runtime = killer.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    if killer.is_null() || runtime == 0 {
        return 0;
    }
    key_of(runtime).unwrap_or_else(|| {
        let leader = if is_ship_or_station(killer) { leaders::leader_of(killer) } else { Address::NULL };
        let leader = leader.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(key_of);
        let counter = if leader.is_some() { &BY_LEADER } else { &BY_NOBODY };
        counter.fetch_add(1, Relaxed);
        leader.unwrap_or(0)
    })
}

/// X4 kills `victim` for a record that says so.
fn kills(victim: Address, reason: u64, killer: Address, time: f64) {
    ENDING.store(victim.value(), Relaxed);
    component::function::KILL.as_c_fn::<KillFn>()(victim, reason as u32, killer, time);
    ENDING.store(0, Relaxed);
}

/// In a record's step: X4 takes the live `victim` away at the game time `time`, by itself, and at no other time.
pub(super) fn ends_at(victim: Address, time: f64) {
    books::cancel(victim, &[ENDS]);
    kills(victim, TAKEN_AWAY[1].into(), Address::NULL, time);
}

/// X4 puts the drone `victim` away: it lies in a bay of `killer`, whose drone it is, and goes into its storage.
pub(super) fn is_put_away(victim: Address, reason: u32, killer: Address) -> bool {
    let above =
        |of: &Address| of.offset(component::PARENT.offset).read::<Address>().filter(|own| !own.is_null());
    reason == PUT_AWAY
        && !killer.is_null()
        && core::iter::successors(above(&victim), above)
            .take(PARENTS)
            .any(|own| own.value() == killer.value())
}

/// X4 takes something away by itself, without an explosion: nobody did it, and it is none of `ours`, as the traffic's ships are when
/// a sector changes hands (`craft`), which every PC ends in the same step.
pub(super) fn is_taken_by_x4(reason: u32, has_killer: bool, is_ours: bool) -> bool {
    reason == TAKEN_AWAY[0] && !has_killer && !is_ours
}

/// X4 ends `victim` in the midst of a record or of a turn that is written down, and no record asks for that. True: it does not.
/// A sector's owner says when a drone is put away: X4 does it as soon as one lies in its bay and the bay is wanted, and on the
/// other PCs that is so at other times, for a record laid the next drone into it, or a turn or a hand-over the drone itself.
/// Such an end went through there, and the owner's drone flew on. At the owner it is told like any other (None).
/// MEASURED: docks10-harm 3,524 and 4,771 (PC 1 alone, in the step a record made the next drone in the same bay),
/// near10-meet 1,827 (PC 2, owner 3,337), near10-long four times, up to 4,959 steps before its owner; X4's reason in these
/// two games was `PUT_AWAY`, the first has no row of it. Behind a hand-over
/// one PC alone had the drone: its sector stood shut to the end of the patience and opened out of step.
/// A ship X4 takes away is its owner's to end, too (`is_taken_by_x4`), when it has a key all PCs know.
fn ends_unasked(victim: Address, reason: u32, killer: Address) -> Option<bool> {
    if !gate::on_frame_thread() || ENDING.load(Relaxed) == victim.value() {
        return Some(false);
    }
    let who = decides(local::sector_key(victim.value()));
    if is_put_away(victim, reason, killer) {
        if who == Decides::Here {
            return None;
        }
        STAYS_OUT.fetch_add(1, Relaxed);
        return Some(true);
    }
    let runtime = victim.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    let is_ours = OURS.load(Relaxed) == victim.value();
    let is_taken = is_taken_by_x4(reason, !killer.is_null(), is_ours) && pilot::is_ship(victim);
    if is_taken && who == Decides::Here {
        return None;
    }
    if is_taken && who == Decides::Elsewhere && key_by_all(runtime).is_some() {
        TAKEN_LATER.fetch_add(1, Relaxed);
        log_askers(runtime, reason);
        return Some(true);
    }
    if who == Decides::Elsewhere && is_ship_or_station(victim) {
        UNASKED.fetch_add(1, Relaxed);
        UNASKED_LAST[0].store(key_by_all(runtime).unwrap_or(0), Relaxed);
        UNASKED_LAST[1].store(reason.into(), Relaxed);
        log_askers(runtime, reason);
    }
    Some(false)
}

/// In a test's log: which of X4's functions ask for the end of the ship or station `runtime` now.
fn log_askers(runtime: u64, reason: u32) {
    if asks::wanted() {
        let mut all = [0; stack::WINDOW_WHOLE]; // our own functions stand before X4's and would take their places
        stack::capture_whole(0, &mut all);
        name_askers(key_by_all(runtime).unwrap_or(0), reason, core::array::from_fn(|at| all[at]));
    }
}

/// Two lines `d` for the log of a test, for X4 ends the ship or station with this `key` on this PC before its owner's record
/// does: why, and which of X4's functions ask for that, the innermost first; the second line has bit 8 in front of the reason.
/// MEASURED (order311-0587-loop3): 8008ae4ef6719f60 went so on two PCs in 2,777, its owner's record came in 2,781, and two told
/// events found nobody there and the dead one at its owner (`sown_rl_heard` 38 and 40); no row said what ended it.
fn name_askers(key: u64, reason: u32, askers: [u32; 2 * ASKERS]) {
    for (line, own) in (0..).zip(askers.chunks_exact(ASKERS)) {
        let [one, two] = [0, 2].map(|at| u64::from(own[at]) << 32 | u64::from(own[at + 1]));
        asks::of_ship(b'd', key, reason & 0xff | line << 8, one, two);
    }
}
const ASKERS: usize = 4;

/// X4 is about to post the death of `victim` for the game time `time`. True: X4 must not post it, every PC does in the step
/// of its record (`die`), some steps from now; the ship lives on until then. What has no key dies at once, but for what a
/// ship laid out or let fall in this step (`nameless_ends`), and so does a missile: it would go off in every step until then.
/// What was made under an owner (`is_own`) dies by a record as well, but for its death some time from now each PC asks itself
/// until the others have it (`has_record`). The rooms X4 takes out of a ship by itself while a record is done are no part of
/// that record (`rooms_go`). A ship X4 made for a highway's tunnel, which this PC alone has, ends at once (`tunnel_ends`).
/// The end X4 set for a wreck long ago comes here when X4 is about to deliver it (`wreck_ends`).
pub(super) fn hold_death(victim: Address, reason: u32, killer: Address, time: f64) -> bool {
    if !super::requested() || gate::boot_phase() != 3 || victim.is_null() {
        return false;
    }
    if !is_kept(victim) {
        script_ends::asked(victim);
    }
    if is_as_is()
        && !rooms_go::is_on()
        && let Some(stays) = ends_unasked(victim, reason, killer)
    {
        let block = tls::x4_block();
        if !stays
            && !block.is_null()
            && when(time, block.offset(thread_state::GAME_TIME).load_plain::<f64>()) == 0
        {
            wreck_ends::asked(victim);
            script_ends::by_work(victim, ENDING.load(Relaxed) == victim.value());
        }
        return stays;
    }
    let sector = local::sector_key(victim.value());
    let who = decides(sector);
    if who == Decides::Everyone || !is_kept(victim) {
        return false;
    }
    let runtime = victim.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    if !gate::on_frame_thread() {
        let is_ours = who == Decides::Here;
        let is_kept = !is_ours || ASIDE.put(runtime, reason);
        let counter = match (is_kept, is_ours) {
            (false, _) => &OTHER_THREAD,
            (true, true) => &PUT_ASIDE,
            (true, false) => &ASIDE_DROPPED,
        };
        counter.fetch_add(1, Relaxed);
        return is_kept;
    }
    let (block, is_own) = (tls::x4_block(), only_here(runtime));
    let when = if block.is_null() {
        0
    } else {
        when(time, block.offset(thread_state::GAME_TIME).load_plain::<f64>())
    };
    if who == Decides::Here && !is_as_is() {
        with_a_drone::ends(victim, time); // the others may have no such ship, and have what it took in
    }
    let Some(mut death) = Leaving::death(runtime, reason) else {
        let end = || nameless_ends::end(who, lone::is_laid(victim));
        return when == 0 && nameless_ends::stays(runtime, reason, end(), || ASIDE.put(runtime, reason));
    };
    let is_ours = OURS.load(Relaxed) == victim.value();
    if when == 0
        && who == Decides::Here
        && !is_as_is()
        && is_taken_by_x4(reason, !killer.is_null(), is_ours)
        && tunnel_ends::goes_at_once(victim, death.ship(), sector)
    {
        return false;
    }
    let is_later = is_own && when != 0;
    if !has_record(is_later, || who == Decides::Here && turns::others_have(sector, death.ship())) {
        // X4 asks for a drone's end when its bay begins to store it, for the moment in which it has. Where a sector flies on
        // every PC (`flies`) that begins at other times on each, and the owner tells it by a record of its own. MEASURED
        // (near12-meet): the other PC alone put 800475ab.. away in 1,838, in the midst of a meeting. From then on its ship had
        // 39 objects there and 43 at its owner, was unlike in all rounds that followed, and the sector opened out of step.
        let stays = who == Decides::Elsewhere && is_put_away(victim, reason, killer);
        STAYS_LATER.fetch_add(stays.into(), Relaxed);
        LATER_ALONE.fetch_add((who == Decides::Here && is_ship_or_station(victim)).into(), Relaxed);
        return stays;
    }
    death.0[PLACE + 2] = match is_ship_or_station(victim) {
        _ if is_later => OWNERS,
        true => 1 + u32::from(is_own),
        false => 0,
    };
    if who == Decides::Elsewhere {
        DROPPED.fetch_add(1, Relaxed);
        OWN_DROPPED.fetch_add(is_own.into(), Relaxed);
        return true;
    }
    if is_dying(death.ship()) {
        return true; // it becomes a wreck on every PC then, and X4 asks anew
    }
    death.set_key(ABOUT, killer_key(killer));
    if when != 0 {
        SHIPS_LATER.fetch_add(u64::from(is_ship_or_station(victim)), Relaxed);
        let mut numbers = death.numbers();
        numbers[WHEN] = when;
        numbers[HANGS_ON] = later_places::word(victim, f64::from_bits(when));
        let is_told = records::tell(records::DEATH, &numbers);
        if is_told {
            LATER.fetch_add(1, Relaxed);
        } else {
            lose(Loses::Later, death.ship());
        }
        return is_told;
    }
    let kept = keep(death) && {
        let is_told = mined::ends(victim, death.ship(), reason, sector).or_else(|| of_what_hangs(victim));
        death.0[PLACE + 3] = aboard::tell(victim, death.ship()) as u32;
        let mut numbers = death.numbers();
        numbers[HANGS_ON] = drops::told_place(victim, is_ship_or_station(victim));
        if killer.is_null() && TAKEN_AWAY.contains(&reason) && is_ship_or_station(victim) {
            numbers = of_owner(numbers, hands::whose(victim));
        }
        numbers[WHY] |= wrecks::word(victim);
        let others_have = turns::others_have(sector, death.ship());
        let by_number = has_all_by_number(is_own, || region_things::has_source(victim));
        UNTURNED.fetch_add((is_told.is_none() && by_number && !others_have).into(), Relaxed);
        if says_all_have(is_told, by_number, others_have) {
            numbers[WHY] |= ALL_HAVE;
        }
        records::tell(records::DEATH, &numbers)
    };
    if kept {
        DEATHS.fetch_add(1, Relaxed);
    } else {
        lose(Loses::Death, death.ship());
    }
    OWN_TOLD.fetch_add((kept && is_own).into(), Relaxed);
    kept
}

/// Before this PC's next message: X4 is asked anew, on this thread, for the deaths it wanted on another one. The owner tells
/// them then (`hold_death`). In a place that is everybody's by now it would die on this PC alone, so it stays.
pub(super) fn tell_aside() {
    ASIDE.each(|runtime, reason| {
        let Some(victim) = registry::find(runtime).map(Address::of) else { return };
        if decides(local::sector_key(victim.value())) == Decides::Everyone {
            // Every PC has ended the ships of the mass traffic there.
            ASIDE_LEFT.fetch_add((!craft::is_quiet(victim)).into(), Relaxed);
        } else {
            ends(victim, reason);
        }
    });
}

/// X4 is asked for the end of the live `victim`, now and by nobody: `hold_death` hears of it.
pub(super) fn ends(victim: Address, reason: u32) {
    if let Some(now) = ahead::now() {
        ends_for(victim, reason, now);
    }
}

/// The same for the end at the game time `time`. X4 can be asked for another one's meanwhile.
pub(super) fn ends_for(victim: Address, reason: u32, time: f64) {
    let before = OURS.swap(victim.value(), Relaxed);
    component::function::KILL.as_c_fn::<KillFn>()(victim, reason, Address::NULL, time);
    OURS.store(before, Relaxed);
}

/// X4 ends the live `victim` at the game time `time` on this PC alone: a test's.
pub(super) fn ends_here(victim: Address, reason: u32, time: f64) {
    kills(victim, reason.into(), Address::NULL, time);
}

/// Deaths another thread wants to be told: `N` at most.
pub(super) struct Aside<const N: usize> {
    /// The runtime ID, `FREE` or `TAKEN`,
    whose: [AtomicU64; N],
    /// and the reason.
    why: [AtomicU32; N],
}

impl<const N: usize> Aside<N> {
    /// The place is empty,
    const FREE: u64 = 0;
    /// or about to be written. X4 gives no such runtime ID.
    const TAKEN: u64 = 1;

    /// None.
    pub(super) const fn new() -> Self {
        Self { whose: [const { AtomicU64::new(Self::FREE) }; N], why: [const { AtomicU32::new(0) }; N] }
    }

    /// Another session begins.
    pub(super) fn clear(&self) {
        self.whose.iter().for_each(|own| own.store(Self::FREE, Relaxed));
    }

    /// Any thread: `runtime` is to die for this reason. False: there is no room.
    pub(super) fn put(&self, runtime: u64, reason: u32) -> bool {
        if self.whose.iter().any(|own| own.load(Relaxed) == runtime) {
            return true;
        }
        let is_free =
            |own: &AtomicU64| own.compare_exchange(Self::FREE, Self::TAKEN, Acquire, Relaxed).is_ok();
        let Some(at) = self.whose.iter().position(is_free) else { return false };
        self.why[at].store(reason, Relaxed);
        self.whose[at].store(runtime, Release);
        true
    }

    /// One thread: take each of them out, whom and why.
    pub(super) fn each(&self, mut take: impl FnMut(u64, u32)) {
        for (own, why) in self.whose.iter().zip(&self.why) {
            let runtime = own.load(Acquire);
            if runtime > Self::TAKEN {
                let reason = why.load(Relaxed);
                own.store(Self::FREE, Release);
                take(runtime, reason);
            }
        }
    }
}

/// The number of a thing says that every PC has it: one all PCs share came in a step they all did, a PC's own (`is_own`) under an owner.
/// What comes out of a region (`is_regions`) may have the first and yet be missing: a PC whose player is elsewhere puts it back into its
/// field (`mined`, where such rocks were MEASURED).
pub(super) fn has_all_by_number(is_own: bool, is_regions: impl FnOnce() -> bool) -> bool {
    !is_own && !is_regions()
}

/// A death's record says that every PC has the victim (`ALL_HAVE`): what is known of its kind decides (`is_told`), else its number does
/// (`by_number`), and of all else what the turns told.
/// THE FAULT: a turn was asked for both, and a sector tells its first one long after it got its owner. MEASURED (shipped69, kit
/// 0569): 9e573 had its owner from 705 on and told its first turn in 2,323. Every PC had made two ships there in 1,232 and 1,233;
/// they became wrecks before that turn, and the scripts of the owner heard of their pilots' ends, in 1,638 and 2,039, with the turn
/// and not in that step. The pilot of a third ship of 1,232, a wreck in 2,783, was heard of at once.
/// `sown_lv_unturned`, each PC's own: such deaths this PC told. Above 0 says that this stands.
pub(super) fn says_all_have(is_told: Option<bool>, by_number: bool, others_have: bool) -> bool {
    is_told.unwrap_or(by_number || others_have)
}

/// See `says_all_have`, for the live `victim`: no PC can say that all have what hangs on a rock, a crystal or a place to mine. Each PC
/// has those of the rocks that have a body there, and that goes by who is near on that PC. None: it hangs on no rock.
/// THE FAULT: their numbers come from their rocks' names, which all PCs share, so the owner said that every PC has them. MEASURED (row
/// 594, yardstill-0595w18-on): PC 1 put 20 crystals away in 6,545 and PC 2 seven of them; in 6,557 PC 2 told the ends of the other
/// 13, as everybody's. PC 1 had none of them (`sown_lv_short` 13 and 0) and held 13 dead less (`sown_rl_held` 2,337 and 2,350).
/// `sown_lv_on_rocks`, each PC's own: such ends this PC told. Above 0 says that this stands.
fn of_what_hangs(victim: Address) -> Option<bool> {
    let hangs = region_things::hangs_on_a_rock(victim);
    ON_ROCKS.fetch_add(hangs.into(), Relaxed);
    hangs.then_some(false)
}

/// A death goes by a record, but not that of what was made under an owner, some time from now (`is_later`), while the
/// others do not have it.
pub(super) fn has_record(is_later: bool, others_have: impl FnOnce() -> bool) -> bool {
    !is_later || others_have()
}

/// This PC has told the death of the ship `key`, which is not done yet.
pub(super) fn is_dying(key: u64) -> bool {
    WAITING[..COUNT.load(Relaxed)].iter().any(|kept| kept.get().is_death() && kept.get().ship() == key)
}

/// A crossing or the death of the ship `key` is kept or told, and not done yet.
pub(super) fn is_on_its_way(key: u64) -> bool {
    WAITING[..COUNT.load(Relaxed)].iter().any(|kept| kept.get().ship() == key)
}

/// The crossing of the ship `key` is told and not done yet.
fn is_told(key: u64) -> bool {
    WAITING[..COUNT.load(Relaxed)].iter().any(|kept| kept.get().is_told() && kept.get().ship() == key)
}

/// The death of the ship `key` is done: nothing of it waits any longer.
pub(super) fn died(key: u64) {
    change(key, |_| None);
}

/// The ship at `ship`, whose key is `key`, lives on although its death was told: it is somebody else's by now. A crossing that
/// was told before that comes as ever. One X4 asked for, or would have, gave way to the death: the ship asks for it anew.
fn lives_on(key: u64, ship: Address) {
    lets_live(key);
    if !is_told(key) && waits::asks_anew(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>()) {
        hands::one_asks_anew();
    }
}

/// The ship `key` is not to die any longer. A crossing told before its death is still to come: a second one would set the
/// ship back to where the first one took it from.
pub(super) fn lets_live(key: u64) {
    change(key, |kept| if kept.is_death() { kept.without_death() } else { Some(*kept) });
}

/// The crossing of the ship `key` is done, or the ship is gone. A death told since then is still to come.
pub(super) fn crossed(key: u64) {
    change(key, |kept| {
        let mut own = *kept;
        own.0[HAS] &= !HAS_TOLD_BEFORE;
        kept.is_death().then_some(own)
    });
}

/// The crossings that are not told yet, in the order X4 asked for them. Some have no name to be told by (`Leaving::has_name`).
pub(super) fn untold() -> impl Iterator<Item = Leaving> {
    WAITING[..COUNT.load(Relaxed)].iter().map(Cell::get).filter(|kept| !kept.is_death() && !kept.is_told())
}

/// This PC, before its message: `goes` says what becomes of each crossing into a zone without a name for all, by this PC's
/// runtime ID of the zone and the step X4 asked in. A ship that goes nowhere stays where it is, as on the other PCs, and `stays`
/// hears its key.
pub(super) fn name_targets(goes: impl Fn(u64, u32) -> Goes, stays: impl Fn(u64)) {
    let mut count = 0;
    for kept in &WAITING[..COUNT.load(Relaxed)] {
        let mut own = kept.get();
        let goes = if own.has_name() { Goes::Waits } else { goes(own.target(), own.0[QUEUE]) };
        match goes {
            Goes::Into(key) => own.gets_name(key),
            Goes::Nowhere => {
                stays(own.ship());
                continue;
            }
            Goes::Waits => {}
        }
        WAITING[count].set(own);
        count += 1;
    }
    COUNT.store(count, Relaxed);
}

/// The crossing of the ship `key` is told.
pub(super) fn told(key: u64) {
    for kept in &WAITING[..COUNT.load(Relaxed)] {
        let mut crossing = kept.get();
        if crossing.ship() == key && !crossing.is_death() {
            crossing.0[HAS] |= HAS_TOLD;
            kept.set(crossing);
        }
    }
}

/// Another PC's record with these numbers is done: count it when it names a ship whose crossing is told.
pub(super) fn count_race(numbers: &records::Numbers) {
    if numbers.iter().any(|&number| is_told(number)) {
        RACED.fetch_add(1, Relaxed);
    }
}

/// This PC tells a record with these numbers: the same for it.
pub(super) fn count_after(numbers: &records::Numbers) {
    if numbers.iter().any(|&number| is_told(number)) {
        AFTER.fetch_add(1, Relaxed);
    }
}

/// What waits of the ship `key` becomes what `to` makes of it, None: nothing. The rest waits on, in its order.
fn change(key: u64, to: impl Fn(&Leaving) -> Option<Leaving>) {
    let mut count = 0;
    for kept in &WAITING[..COUNT.load(Relaxed)] {
        let kept = kept.get();
        let stays = if kept.ship() == key { to(&kept) } else { Some(kept) };
        if let Some(kept) = stays {
            WAITING[count].set(kept);
            count += 1;
        }
    }
    COUNT.store(count, Relaxed);
}

/// The numbers of a death that a script asked for, of what is `whose` (0: nobody can say).
pub(super) fn of_owner(mut numbers: records::Numbers, whose: u64) -> records::Numbers {
    if whose != 0 {
        numbers[BY] = whose;
        numbers[WHY] |= NAMES_OWNER;
    }
    numbers
}

/// A death's record says whose the victim was, and has no killer.
pub(super) const fn names_owner(numbers: &records::Numbers) -> bool {
    numbers[WHY] & NAMES_OWNER != 0
}

/// What such a record says: the killer, why, and whose the victim was.
pub(super) const fn by_whom(numbers: &records::Numbers) -> (u64, u64, u64) {
    let (by, why) = (numbers[BY], numbers[WHY] & REASON);
    if names_owner(numbers) { (0, why, by) } else { (by, why, 0) }
}

/// Do the record of a death: X4 posts it, and all who listen hear of it in the next step, on every PC the same one. Aboard
/// is who the owner told (`aboard`): X4 kills them all. What a script takes away stays when somebody else has it by now.
pub(super) fn die(slot: u32, _: u8, numbers: &records::Numbers) {
    let [ship, _, _, told, is_ship, aboard, place, when] = *numbers;
    let (killer, reason, whose) = by_whom(numbers);
    if is_ship == lone::ALONE {
        return lone::ends(ship);
    }
    if is_ship == lone::ZONE_ALONE {
        return lone::zone_ends(ship, numbers);
    }
    let block = tls::x4_block();
    let victim = here(ship).filter(|&own| !block.is_null() && !registry::is_dead(own));
    if let Some(victim) = victim
        && hands::has_changed(hands::Takes::Life, ship, victim, whose)
    {
        return lives_on(ship, victim);
    }
    if when != 0 {
        later_places::told(ship, place, f64::from_bits(when));
        return dies_later(ship, killer, reason, is_ship, f64::from_bits(when));
    }
    died(ship);
    let all_have = numbers[WHY] & ALL_HAVE != 0;
    let Some(victim) = victim else {
        SHORT.fetch_add(all_have.into(), Relaxed);
        if is_ship != 1 {
            // A drop whose time was up: X4 takes it away at once, on every PC. Or only its owner had it (2).
            EXPIRED.fetch_add(1, Relaxed);
            return;
        }
        return gone([ship, 1 << 63 | told << 32 | reason]);
    };
    drops::into_place(ship, place); // what falls out of it has its key from there
    note_killed(ship, place, gate::tick(), all_have);
    wrecks::note(ship, numbers[WHY]);
    remains::holds(victim, ship, all_have);
    aboard::settle(slot, ship, aboard, place);
    if is_ship != 0 {
        aboard::dies_in(local::sector_key(victim.value()), gate::tick(), aboard);
    }
    if is_ship == u64::from(OWNERS) {
        ends_then(victim); // the first of a dead ship's drones at its owner may be the second here
    }
    let killer = here(killer).unwrap_or(Address::NULL);
    let time = block.offset(thread_state::GAME_TIME).load_plain::<f64>();
    kills(victim, reason, killer, time);
    undone::dies(ship, victim, time, false);
    wreck_ends::done(ship, victim);
    DIED.fetch_add(1, Relaxed);
}

/// This PC's sector `sector` must not move in this step: X4 kills somebody there who may have ships aboard.
pub(crate) fn somebody_dies(sector: u64) -> bool {
    aboard::holds(sector)
}

/// The same of a death for `when`: X4 waits with it. What is not here yet has its owner's time with the sector's turn
/// (session/own_snap/tows_of.h), as what is gone.
/// What is here and lies nowhere (`fallen::lies`) has had its end: X4 keeps the rocks it took out of their fields, with their
/// numbers, to give them out again (READING, 0xedfaf0), and still finds them. MEASURED (near10-long): the record of such a rock came
/// when its owner had it no more; the other PC did, and there alone it ended once more, 302 s later.
fn dies_later(ship: u64, killer: u64, reason: u64, is_ship: u64, when: f64) {
    let is_owners = is_ship == u64::from(OWNERS);
    OWN_LATER.fetch_add(is_owners.into(), Relaxed);
    let block = tls::x4_block();
    let Some(victim) = here(ship).filter(|_| !block.is_null()) else {
        EXPIRED.fetch_add(1, Relaxed);
        if is_ship != 0 {
            NOT_HERE.fetch_add(1, Relaxed);
            NOT_HERE_LAST.store(ship, Relaxed);
        }
        return;
    };
    if !fallen::lies(attention::chain(victim), laid_out::is) {
        NOWHERE.fetch_add(1, Relaxed);
        return;
    }
    if is_owners {
        ends_then(victim);
    }
    let killer = here(killer).unwrap_or(Address::NULL);
    let now = block.offset(thread_state::GAME_TIME).load_plain::<f64>();
    kills(victim, reason, killer, when.max(now));
    undone::dies(ship, victim, when.max(now), true);
    WILL_DIE.fetch_add(1, Relaxed);
}

/// The owner says when `victim` dies, which was made under it: what X4 waits with here for its end does not come. X4 itself
/// would keep both, and the second would take the wreck away.
fn ends_then(victim: Address) {
    let before = books::events_of(victim);
    books::cancel(victim, &[ENDS]);
    GAVE_WAY.fetch_add(before.saturating_sub(books::events_of(victim)), Relaxed);
}

/// A ship was gone when it should die or cross: `note` is for the log.
pub(super) fn gone(note: [u64; 2]) {
    GONE.fetch_add(1, Relaxed);
    let mut all = if GONE_SHOWN.swap(false, Relaxed) { [[0; 2]; GONE_NOTED] } else { GONE_LAST.get() };
    if let Some(free) = all.iter_mut().find(|note| **note == [0; 2]) {
        *free = note;
    }
    GONE_LAST.set(all);
}

/// The ships that were gone, for the log, once.
pub(super) fn gone_now() -> [[u64; 2]; GONE_NOTED] {
    if GONE_SHOWN.swap(true, Relaxed) {
        GONE_LAST.set([[0; 2]; GONE_NOTED]);
    }
    GONE_LAST.get()
}

/// `victim` is something whose death others hear of: what has a hull, but no missile.
pub(super) fn is_kept(victim: Address) -> bool {
    victim.read::<usize>() != Some(image::address(missile::global::VTABLE.rva).value())
        && victim
            .component()
            .and_then(|own| own.is_class(class_id::proposed::DESTRUCTIBLE as i32))
            .unwrap_or(false)
}

/// `object` is a ship or a station.
pub(super) fn is_ship_or_station(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(class_id::proposed::CONTAINER as i32)) == Some(true)
}

/// Keep `crossing`; a ship has one, the newest, but the first death stays, and what is told unless it is a death that
/// comes. False: no room.
pub(super) fn keep(mut crossing: Leaving) -> bool {
    let count = COUNT.load(Relaxed);
    let place =
        WAITING[..count].iter().position(|kept| kept.get().ship() == crossing.ship()).unwrap_or(count);
    let Some(kept) = WAITING.get(place) else {
        return false;
    };
    if place < count && (kept.get().is_death() || kept.get().is_told() && !crossing.is_death()) {
        return true;
    }
    if place < count && kept.get().is_told() {
        crossing.0[HAS] |= HAS_TOLD_BEFORE;
    }
    kept.set(crossing);
    COUNT.store(count.max(place + 1), Relaxed);
    true
}

/// What the order queue of `ship` looks like, and what its holds hold.
fn load_of(ship: Address) -> [u32; 2] {
    [pilot::queue(ship) as u32, trade::cargo(ship)]
}

/// Do `crossing` in this PC's world, in its record's step, with the orders the owner sent in `orders`. The random word is
/// made of the step and the ship alone. The ship is what the owner wrote by now.
/// `posts`: what the others at a post aboard do and keep in mind.
pub(super) fn let_cross(crossing: &Leaving, orders: orders::Written<'_>, posts: &[u8]) {
    let block = tls::x4_block();
    if block.is_null() {
        return;
    }
    let word = block.offset(thread_state::RNG_STATE);
    let time = block.offset(thread_state::GAME_TIME).load_plain::<f64>();
    let draw = |stream: u64, ship: u64| {
        word.store_plain::<u64>(lockstep::seed(DOMAIN, gate::tick(), ship, stream, 0, 0));
    };
    draw(0, crossing.ship());
    if crossing.cross(time, draw, orders, posts) {
        note_crossed(crossing.ship(), time, gate::tick());
        if let Some(ship) = here(crossing.ship()) {
            over_border::went(ship, crossing.ship(), crossing.target());
        }
        after::crossed(crossing.ship());
        LET_GO.fetch_add(1, Relaxed);
    } else {
        gone([crossing.ship(), 0]);
    }
}

/// Every PC in the record's step: the ship with the key `key` is what its owner wrote by now, and stays where it is, in a
/// sector that stands still (`again`). Its orders are made anew, and whoever is at a post aboard keeps in mind what the owner's
/// does, as at a crossing. Nobody begins: that comes when the sector opens. What the put told the autopilots is carried out
/// here, and nothing waits (`carried::put`). `orders` and `posts`: see `let_cross`.
pub(super) fn stays(key: u64, orders: orders::Written<'_>, posts: &[u8]) {
    let block = tls::x4_block();
    let Some(ship) = here(key).filter(|_| !block.is_null()) else {
        return;
    };
    let word = block.offset(thread_state::RNG_STATE);
    let draw = |stream: u64, ship: u64| {
        word.store_plain::<u64>(lockstep::seed(DOMAIN, gate::tick(), ship, stream, 0, 0));
    };
    let pilots = pilot::Pilots::of(ship, key_with_drones);
    if pilots.more {
        lose(Loses::Staying, key);
    }
    let told = hushed::last_told();
    let own = decides(local::sector_key(ship.value())) == Decides::Here;
    let posts = || travel::aboard(posts).map(|told| (told.person(), told));
    ends::beside(ship, || {
        // Their scripts ended with those of all the sector's people. Who came in since may be at work.
        local::carry(true);
        let people = posts().filter_map(|(person, _)| person);
        for (object, person) in pilots.all().chain(people) {
            draw(7, object);
            as_owner(own, || travel::ends_early(person, own));
        }
        local::carry(false);
        orders_anew(ship, &pilots, told, orders, draw);
    });
    for (person, told) in posts() {
        let noted = person.is_some_and(|(object, person)| {
            draw(8, object);
            told.note(person)
        });
        (if noted { &POSTS } else { &POSTS_MISSING }).fetch_add(1, Relaxed);
    }
    draw(10, key);
    let runtime_of = |own: Address| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let ships = || pilots.each().filter_map(|(key, _)| here(key)).chain([ship]);
    carried::put(|id| ships().any(|own| runtime_of(own) == id));
}

/// Every PC in the record's step, when the scripts of `ship` and of those in it have ended: the orders of each are made anew as
/// the owner wrote them, nobody hears what became of the old ones, and nothing is carried out of what autopilots were told
/// behind `told`. So are those of a ship a player flies, and what the pilot of its crew keeps in mind (`pilot::Pilots`).
pub(super) fn orders_anew(
    ship: Address,
    pilots: &pilot::Pilots,
    told: Address,
    orders: orders::Written<'_>,
    draw: impl Fn(u64, u64),
) {
    let ships = || pilots.all().filter_map(|(key, _)| here(key)).chain([ship]);
    ships().for_each(|ship| {
        hushed::flight(ship);
        hushed::orders(ship);
    });
    for (key, pilot) in pilots.all() {
        draw(4, key);
        if orders::words_of(orders.bytes, key).is_none() {
            orders::count_untold(); // aboard here still, though it should not be (own_snap/aboard_of.h): it keeps its own
        } else if let Some(ship) = here(key) {
            let before = pilots.is_flown(key).then(|| orders::sum(ship));
            orders::rebuild(ship, key, pilot, orders);
            before.into_iter().for_each(|before| orders::note_flown(before, orders::sum(ship)));
        }
    }
    ships().for_each(hushed::made_anew);
    hushed::told_since(told, |id| {
        ships().any(|own| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>() == id)
    });
    ships().for_each(wings::let_go);
}

/// Every PC in the record's step: a ship goes from one sector to another of the same owner. It is moved as it is; what it
/// is comes to the others with the next carry; `with`: who is aboard (`aboard`). `own`: this PC decides for both.
pub(super) fn follow(crossing: &Leaving, with: &[u8], own: bool) {
    let block = tls::x4_block();
    let Some((ship, target)) =
        here(crossing.ship()).zip(here(crossing.key(TARGET))).filter(|_| !block.is_null())
    else {
        return gone([crossing.ship(), 0]);
    };
    let names = [crossing.ship(), crossing.target()];
    if crossing.is_road() && !chased::goes(names, [ship, target], crossing.asked_in()) {
        return;
    }
    aboard::goes(crossing.ship(), with, own); // while all is in the first sector still
    wheeled::gives(crossing.ship(), ship);
    let time = block.offset(thread_state::GAME_TIME).load_plain::<f64>();
    // Its numbers are this PC's own, and what it raises the owner tells.
    local::carry(true);
    guard::finally(|| as_owner(own, || crossing.dispatch(ship, target, time)), || local::carry(false));
    over_border::went(ship, crossing.ship(), crossing.target());
    if own {
        note_crossed(crossing.ship(), time, gate::tick());
        saves::has_moved(crossing.ship(), crossing.key(TARGET));
    }
}

/// One more crossing between two sectors of one owner is done.
pub(super) fn count_one_owner() {
    ONE_OWNER.fetch_add(1, Relaxed);
}

/// Tell this PC's mission scripts what happened in an owner's sectors, between two steps. False: it is not such a moment.
fn tell_events(bytes: &[u8]) -> bool {
    let block = tls::x4_block();
    if block.is_null() || !gate::on_frame_thread() {
        return false;
    }
    let word = block.offset(thread_state::RNG_STATE);
    let before = word.load_plain::<u64>();
    as_is(true);
    guard::finally(
        || looks::while_same(looks::Same::Stop, || events::tell(bytes)),
        || {
            word.store_plain::<u64>(before);
            as_is(false);
            local::carry(false);
        },
    );
    gone_now();
    true
}

/// What could not be done as it should, by part: here, trades, orders, pieces, turns, travel, builds and yards, claims,
/// leaders. More than 0 puts the game out of step (`lacks`): this PC would part from the others without a word.
fn lost_by_part() -> [u64; 9] {
    let here = LOST.load(Relaxed);
    [
        here,
        trade::lost(),
        orders::lost() + newer::lost(),
        pieces::lost(),
        turns::lost() + misfits::lost(),
        travel::lost(),
        built::lost()
            + berths::lost()
            + job_ships::lost()
            + yards::lost()
            + gives::lost()
            + expands::lost()
            + wanted::lost()
            + crews::lost()
            + people::lost()
            + taken_in::lost()
            + suit_home::lost()
            + key_aboard::lost()
            + super::claim_marks::lost()
            + found::lost()
            + choices::lost()
            + drops::lost()
            + loot::lost()
            + purse::lost()
            + salvage::lost(),
        claims::lost()
            + job_notes::lost()
            + standing::lost()
            + doings::lost()
            + launched::lost()
            + takers::lost(),
        leaders::lost() + fleets::lost(),
    ]
}

/// See `lost_by_part`.
pub(super) fn lost() -> u64 {
    lost_by_part().iter().sum()
}

/// The same with the records that were lost.
fn all_lost() -> u64 {
    lost() + records::lost()
}

/// What C asks (session/own_snap/own_snap.h, ops 12 to 15; x4/diagnostics/damage_capture.h at Kill's entry).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown events_take(out: *mut u8, capacity: usize) -> i64 =
    super::events::take(super::slice_mut(out, capacity), |of| of == 0 || !super::turns::has_turn(of))
        .map_or(-1, |bytes| bytes as i64) }
    x4::c_api_function! { [] x4sown events_tell(bytes: *const u8, length: usize) -> i32 =
    i32::from(super::tell_events(super::slice(bytes, length))) }
    x4::c_api_function! { [] x4sown leave_death(victim: Address, reason: i32, killer: Address, time: f64) -> i32 =
    i32::from(super::hold_death(victim, reason as u32, killer, time)) }
    x4::c_api_function! { [] x4sown leave_gone(index: usize, what: usize) -> u64 =
    super::GONE_LAST.get().get(index).and_then(|gone| gone.get(what)).copied().unwrap_or(0) }
    x4::c_api_function! { [] x4sown leave_count(which: i32) -> u64 = match which {
        0 => super::HELD.load(super::Relaxed),
        1 => super::LET_GO.load(super::Relaxed),
        2 => super::GONE.load(super::Relaxed),
        3 => super::lacks::stops(super::all_lost()),
        24 => super::all_lost(),
        // With which record: see `records::first_lost`.
        20..=23 => super::records::first_lost(which as usize - 20).unwrap_or(0),
        // Where the first one was lost here, which thing, and the step.
        25..=27 => super::LOST_FIRST[which as usize - 25].load(super::Relaxed),
        part => usize::try_from(part - 4).ok().and_then(|part| super::lost_by_part().get(part).copied()).unwrap_or(0),
    } }
}

/// The part of the `PERF_MORE` row: all that is lost, and the first record something was lost with.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_lv_posts", POSTS.load(Relaxed));
    row.u64("sown_lv_posts_missing", POSTS_MISSING.load(Relaxed));
    row.u64("sown_lv_aside", PUT_ASIDE.load(Relaxed));
    row.u64("sown_lv_aside_dropped", ASIDE_DROPPED.load(Relaxed));
    row.u64("sown_lv_aside_left", ASIDE_LEFT.load(Relaxed));
    row.u64("sown_pc_whole", pieces::told_whole());
    row.u64("sown_lost", all_lost());
    row.u64("sown_lost_kind", records::first_lost(0).unwrap_or(0));
    row.hex_u64("sown_lost_key", records::first_lost(1).unwrap_or(0));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_lv_held", HELD.load(Relaxed));
    row.u64("sown_lv_deaths", DEATHS.load(Relaxed));
    row.u64("sown_lv_died", DIED.load(Relaxed));
    row.u64("sown_lv_thread", OTHER_THREAD.load(Relaxed));
    row.u64("sown_lv_dropped", DROPPED.load(Relaxed));
    row.u64("sown_lv_let_go", LET_GO.load(Relaxed));
    row.u64("sown_lv_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_lv_pilots", PILOTS.load(Relaxed));
    row.u64("sown_lv_queues", QUEUES_APART.load(Relaxed));
    row.u64("sown_lv_missing", GONE.load(Relaxed));
    row.u64("sown_lv_expired", EXPIRED.load(Relaxed));
    row.u64("sown_lv_later", LATER.load(Relaxed));
    row.u64("sown_lv_will_die", WILL_DIE.load(Relaxed));
    row.u64("sown_lv_by_leader", BY_LEADER.load(Relaxed));
    row.u64("sown_lv_by_nobody", BY_NOBODY.load(Relaxed));
    row.u64("sown_lv_lost", LOST.load(Relaxed));
    row.u64("sown_lv_one_owner", ONE_OWNER.load(Relaxed));
    row.u64("sown_lv_late", LATE.load(Relaxed));
    row.u64("sown_lv_raced", RACED.load(Relaxed));
    row.u64("sown_lv_after", AFTER.load(Relaxed));
    pieces::fields(row);
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn near_fields(row: &mut Row<'_>) {
    row.u64("sown_lv_computers", COMPUTERS.load(Relaxed));
    row.u64("sown_lv_not_here", NOT_HERE.load(Relaxed));
    row.hex_u64("sown_lv_not_here_key", NOT_HERE_LAST.load(Relaxed));
    row.u64("sown_lv_own_later", OWN_LATER.load(Relaxed));
    row.u64("sown_lv_gave_way", GAVE_WAY.load(Relaxed));
}

/// The part of the `PERF_LAST` row.
pub(super) fn last_fields(row: &mut Row<'_>) {
    row.u64("sown_lv_kept_dead", KEPT_DEAD.load(Relaxed));
    row.u64("sown_lv_laid_back", LAID_BACK.load(Relaxed));
    row.u64("sown_lv_ships_later", SHIPS_LATER.load(Relaxed));
    row.u64("sown_lv_own_told", OWN_TOLD.load(Relaxed));
    row.u64("sown_lv_own_dropped", OWN_DROPPED.load(Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn place_fields(row: &mut Row<'_>) {
    row.u64("sown_lv_nowhere", NOWHERE.load(Relaxed));
    row.u64("sown_lv_stays_out", STAYS_OUT.load(Relaxed));
    row.u64("sown_lv_stays_later", STAYS_LATER.load(Relaxed));
    row.u64("sown_lv_taken_later", TAKEN_LATER.load(Relaxed));
    row.u64("sown_lv_later_alone", LATER_ALONE.load(Relaxed));
    row.u64("sown_lv_unasked", UNASKED.load(Relaxed));
    row.hex_u64("sown_lv_unasked_key", UNASKED_LAST[0].load(Relaxed));
    row.u64("sown_lv_unasked_why", UNASKED_LAST[1].load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_lv_unturned", UNTURNED.load(Relaxed));
    row.u64("sown_lv_on_rocks", ON_ROCKS.load(Relaxed));
}

/// The part of the `PERF_NEWER` row.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_lv_short", SHORT.load(Relaxed));
}
