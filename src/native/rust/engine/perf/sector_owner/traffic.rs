//! The drones that repair a ship, or fight for it: traffic a script of the ship has X4 make (`launch_repair_drones`).
//! While a sector has an owner that script runs on the owner's PC alone, so X4 has the traffic there alone, and
//! nothing told of it. It stayed behind the hand-over. X4 makes real craft of such drones only where a player is
//! near, so nobody saw it until one came by: then one PC made craft the others did not have, and the PCs went apart.
//! MEASURED (hl88-loop, step 3,405): one PC alone made four small craft without a pilot, and a fifth in step 3,413,
//! in the 60 steps in which it had one traffic more switched on than the other. Repairs had begun in owned sectors,
//! four on one PC and five on the other, and none for 260 steps before. That the craft were drones of one of these is
//! READING.
//! The ship's own count went apart, too (READING): X4 counts the drones as out while they are in such traffic and
//! gives them back one by one when it is over. The owner told how many are out, with these, and only on his PC did
//! they come back: on the others the ship had none left to send, for good.
//! So in the step a sector is handed over every PC ends all such traffic in it (`handed`), as X4 does when it gives a
//! build up: at once, whatever flies. The ship's script finds none and sends its drones again, on every PC. A ship
//! that goes into another sector ends its own in the step it goes over (`leaves`). And the drones in such traffic are
//! not told as out (`drones_of`): where there is none they are the ship's again at once.
//! So does the traffic of a deal that began by drones in an owned sector, which the owner's PC alone has (`trade::air`).
//! What every PC begins in one step stays: any other trade's traffic, which brings the goods, and that of a build or a
//! dismantling. `sown_mt_left` and `sown_mt_sum` are made of it: equal on all PCs, or one of them has other drones
//! there.
//! WHAT RUNS OUT IS NOT AMONG THEM (row 517). When a stage of a build is done X4 gives its traffic an end: where that is switched
//! on, the time when its last drone is through, elsewhere now (READING, 0x8bb3c0). While a sector has an owner it is on only
//! where a player looks on, so at a hand-over one PC may have one that runs out and the others none. MEASURED
//! (heard495-0595v-touch0, shipped95t, shipped94, try9-fight-join3-0595u): `_left` was 1 and 0, by `_sum` the same yard's in zone
//! a0457 each time, with all numbers of builds alike; when the sector opened none went on on either PC (`sown_qu_others` 0 and 0),
//! and all four stayed in step. That it ran out is INFERENCE from that. In `PERF_NEXT`, each PC's own: `sown_mt_running`, those,
//! and `sown_mt_running_in`, of these with somebody in them still. Above 0 that one is a LOOK: who waits for such a traffic may
//! hear later on that PC that it is over.
//! WHO WAITS FOR SUCH A TRAFFIC. X4 leaves one that is over in its zone's list until the last part of it is gone. Before a big
//! ship lets go of its pier, and when its trade is done, its script asks whether it is still in any (0x830df0), and if so
//! waits: for the event X4 posts when the last one with the ship in it goes (0x831440), five minutes at most. MEASURED
//! (near26-shots, 5,609, eleven steps behind an opening): in one and the same step the ship's pilot went on at once on one PC and
//! waited on the PC that had worked the sector out, and out of its dock was the ship on the first alone. A deal of drones had
//! ended on that PC alone at the hand-over (`sown_mt_ended` 1 and 0).
//! So nobody is in what is over at a hand-over any longer (`lets_go`): X4 finds none of them there, takes it out of the list as
//! ever, and has nobody to tell. The deals that began before the sector had an owner brought all their goods then
//! (`trade::freights`), and their drones went home on the owner's PC while they stood still on the others: those end on every PC,
//! too (`is_done`). And who waited already hears it on every PC in the step the sector opens (`opens`), by X4's own event, unless
//! what the ship is in goes on: `sown_mt_out` ships, one number of them is `sown_mt_out_sum`, both the same on every PC.
//! `sown_mt_let_go`: traffic nobody is in any longer, each PC's own number, and above 0 this stands.
//! X4 TAKES A TRAFFIC ALONG WITH ITS SHIP. When what a traffic stands around comes into another zone X4 moves the traffic into
//! that zone's list, over or not (READING, 0x82d0b0, 0x8bbac0). So what one PC alone had for a ship, and `leaves` had ended, came
//! along into a sector every PC works out, with the ship still in it. MEASURED (lays84-ways, 5,665, and its twin, 5,432; kit 0592):
//! ship 87346 crossed out of PC 1's sector, `sown_mt_behind` went up there alone, and three and four steps later the ship heard on
//! that PC alone that it is in no traffic any longer (`dq_told` 67 and 66). A pilot who waits for that goes on there alone; and one
//! that is over with somebody in it takes a round of X4's as well (READING).
//! So nobody is in what ends at a crossing any longer: who goes hears it on every PC in one step, behind the crossing (`crossed`),
//! and who stays hears it on the PC that works that sector out. What a script had made around the one that goes ends, too, whoever
//! has drones in it. `sown_mt_along`: traffic a crossing let go of, each PC's own number, and above 0 this stands. `sown_mt_heard`:
//! ships that heard it behind a crossing into a sector every PC works out, and `sown_mt_heard_sum`, made of them: both the same on
//! every PC.
//! Not covered: a ship that goes and is in a traffic that is neither its own nor around it, which stays behind; and drones of a
//! deal from before the sector had an owner that are still on their way home.
//! WHAT IS OVER HAS NO TURN (`round`). Where a player is near, X4 switches the traffic of a zone on one after the other: in
//! each round of its pass, once in four steps, the first in the zone's list that is off, over or not (0x82ed50). MEASURED (set 4
//! on kit 0557b, 23-battle): sector 9e573 opened in 5,762; in 5,788 both PCs switched the station's own traffic on; in 5,792 one
//! PC switched on that of a ship being built there, whose six drones it had a step later, and the other, which had worked the
//! sector out, one more, without a lane and with nobody in it. It came to the build in 5,796, and the worlds were apart. That
//! this one was over is INFERENCE: there alone one had ended at a hand-over (`sown_mt_ended` 1 and 0). READING: X4 takes one that
//! is over out of the list only when no group of drones and nothing drawn that moves along with a ship of it are left. Which of the two was left the log does not
//! say; `sown_mt_passed_ships` does now.
//! So what is over with nobody in it counts as switched on where X4 comes to the zone, without lanes or pictures, and the
//! round is the next one's, as if it were not there. `sown_mt_passed`: how often, each PC's own number, and above 0 this stands;
//! `sown_mt_passed_ships`: of these, X4 still counted a ship of it. `sown_mt_turns`: rounds in which there was one to switch on
//! in a sector every PC works out, and `sown_mt_turns_sum`, made of the step, the zone and whose drones it has: both the same on
//! every PC.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::detached_from_mass_traffic_event::proposed::function::MAKE;
use x4::data::event_source::function::POST_EVENT;
use x4::data::{component, mass_traffic, traffic_object, zone, zone_traffic_container as network};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, image, lockstep, mem, registry};

use super::ahead::now;
use super::events::count;
use super::{Decides, attention, books, built, decides, leave, local, pilot, trade};

/// X4 ends a traffic: it, when, one part of it or all, whether at once, and whether what has not begun goes with it.
type EndFn = extern "C" fn(Address, f64, Address, u8, u8);
/// X4's step of one traffic: it, the game time.
type StepFn = extern "C" fn(Address, f64);
/// X4 renews what the stations and the jobs of a zone have there: the zone's traffic, the zone.
type RenewFn = extern "C" fn(Address, Address);
/// X4 makes the event of a thing that is in no traffic any longer.
type MakeFn = extern "C" fn() -> Address;
/// X4's `EventSource::PostEvent(source, event, due, deliver it at once when it is due)`.
type PostFn = extern "C" fn(Address, Address, f64, u8);
/// Whether it is of a kind: what works it out, the kind.
type KindFn = extern "C" fn(Address, u32) -> u8;

/// See `EndFn`.
const END: u32 = 0x8b_b3c0;
/// See `StepFn`.
const STEP: u32 = 0x8a_b1e0;
/// See `RenewFn`.
const RENEW: u32 = 0x82_d680;
/// X4's functions called here, with the SHA-256 of their first 16 bytes.
const CALLED: [(u32, &CStr); 3] = [
    (END, c"1618ab2c1f448aca8f21e645f548259fc2ad7c7c11610827f54441d3add865c7"),
    (STEP, c"7df71b3fcc24580cadb07ebfd6d609ccd6cc5a5e4c4e59693121c237a125c065"),
    (RENEW, c"96fd228c623f838980625c9cb26f7da4ced5c939f2a76837b9e28462aacd1214"),
];

/// In a traffic: when it is over, a game time; below 0: open (0x831440).
const OVER: usize = 0xe0;
/// In it: what works it out (0xbc67e0),
const WORKER: usize = 0x280;
/// and there in its table of functions: `KindFn`.
const IS_KIND: usize = 0x18;
/// The kinds only the PC has that works the ship's sector out: a repair (X4's own way to end one asks for this number, 0xbc67e0)
/// and a fight. No other: every PC begins a build, a dismantling and the welding that belongs to both in one step.
const ALONE: [u32; 2] = [6, 4];
/// The kind of the traffic that brings a trade's goods, and of no other (0x7c9760).
const TRADES: [u32; 1] = [7];
/// The kind of the traffic of drones that were sent out to work, be it a repair, a fight, a build, a dismantling or welding, and of
/// no other: not that of a trade, nor what a zone's stations had before X4 renewed it.
const SENT: [u32; 1] = [5];
/// In a traffic: what it stands around, if that is no zone; X4 takes it along when that comes into another one (0x82d0b0).
const AROUND: usize = 0x108;
/// In what works that one out: the number of the trade (0x83cd60).
const TRADE: usize = 0x20;
/// In a traffic: the two lists of who has drones in it (0x8bdb20).
const WHOSE: [usize; 2] = [0xa8, 0xc0];
/// In one of these: its list of drones, by kind (0x8a5480),
const DRONES: usize = 0x10;
/// and the runtime ID of the ship or station they are from (0xbac9d0).
const OWNER: usize = 0x78;
/// In a kind of drones: how many X4 has not given back (0x89fd10),
const MANY: usize = 0x18;
/// and their macro.
const MACRO: usize = 0x30;
/// X4's class of a lot of drones that build (U::MT::BuildTrafficQuota).
const BUILDERS: u32 = 0x2aa_c530;
/// In a traffic: X4's two sets of the runtime IDs of who is in it (0x8bc520, 0x830df0), trees whose end is the set itself.
const WHO: [usize; 2] = [0x110, 0x150];
/// In a traffic: X4's lock on these two.
const WHO_LOCK: usize = 0x200;
/// In a set: its first node,
const FIRST: usize = 0x20;
/// and how many it has.
const NODES: usize = 0x28;
/// In a node: the one it hangs on,
const ABOVE: usize = 0x0;
/// the ones before it
const BEFORE: usize = 0x8;
/// and behind it that hang on it,
const BEHIND: usize = 0x10;
/// and the runtime ID.
const WHICH: usize = 0x20;
/// No tree of X4's is that high.
const HIGHEST: usize = 128;
/// The number of that event's kind (0x7c6b00).
const DETACHED: i32 = 0x8b;
/// In a traffic: X4's lock on whether it is switched on (0x8aacb0),
const ON_LOCK: usize = 0x1d8;
/// and how many things that are drawn move along with a ship of it, the ship too (0xd64820, 0xe343e0, 0xe33f10): each PC's own.
const SHIPS_OUT: usize = 0x288;
/// So many ships in a sector hear it, at most.
const SHIPS: usize = 1 << 12;
/// A list has at most so many places.
const MOST: usize = 1024;

/// Zones looked at in a hand-over's step: the same on every PC, and above 0 this stands.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// Traffic that ended there,
static ENDED: AtomicU64 = AtomicU64::new(0);
/// and when its ship went into another sector: each PC's own numbers.
static LEFT_BEHIND: AtomicU64 = AtomicU64::new(0);
/// Drones that were not told or taken as out, for they were in such traffic here: each PC's own number.
static NOT_OUT: AtomicU64 = AtomicU64::new(0);
/// Traffic that stays there,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and one number made of it, in no order: both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Traffic that runs out there,
static RUNNING: AtomicU64 = AtomicU64::new(0);
/// and of these, with somebody in it: each PC's own numbers.
static RUNNING_IN: AtomicU64 = AtomicU64::new(0);
/// Traffic nobody is in any longer: each PC's own number.
static LET_GO: AtomicU64 = AtomicU64::new(0);
/// Ships that heard at an opening that they are in none,
static OUT: AtomicU64 = AtomicU64::new(0);
/// and one number made of them, in no order: both the same on every PC.
static OUT_SUM: AtomicU64 = AtomicU64::new(0);
/// Traffic a crossing let go of: each PC's own number.
static ALONG: AtomicU64 = AtomicU64::new(0);
/// Ships that heard behind a crossing into a sector every PC works out that they are in none,
static HEARD: AtomicU64 = AtomicU64::new(0);
/// and one number made of them, in no order: both the same on every PC.
static HEARD_SUM: AtomicU64 = AtomicU64::new(0);
/// Traffic that was over and had no turn,
static PASSED: AtomicU64 = AtomicU64::new(0);
/// and of these, with a ship X4 still counted: each PC's own numbers.
static PASSED_SHIPS: AtomicU64 = AtomicU64::new(0);
/// Rounds in which X4 had one to switch on where every PC works the sector out,
static TURNS: AtomicU64 = AtomicU64::new(0);
/// and one number made of them, in no order: both the same on every PC.
static TURNS_SUM: AtomicU64 = AtomicU64::new(0);
/// The ships of a sector: the key all PCs have, the runtime ID.
static HEARERS: [Cell<[u64; 2]>; SHIPS] = [const { Cell::new([0; 2]) }; SHIPS];

/// Another session begins.
pub(super) fn forget() {
    let all = [&LOOKED, &ENDED, &LEFT_BEHIND, &NOT_OUT, &LEFT, &SUM, &LET_GO, &OUT, &OUT_SUM];
    let more = [&PASSED, &PASSED_SHIPS, &TURNS, &TURNS_SUM, &ALONG, &HEARD, &HEARD_SUM];
    let last = [&RUNNING, &RUNNING_IN];
    all.into_iter().chain(more).chain(last).for_each(|own| own.store(0, Relaxed));
}

/// X4's functions are the known ones.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// The pointers from `first` on, so many.
fn pointers(first: Address, count: usize) -> impl Iterator<Item = Address> {
    let count = if first.is_null() { 0 } else { count.min(MOST) };
    let all = (0..count).filter_map(move |i| first.offset(i * size_of::<Address>()).read::<Address>());
    all.filter(|own| !own.is_null())
}

/// The pointers in X4's list whose two ends stand at `ends`.
pub(super) fn list(ends: Address) -> impl Iterator<Item = Address> {
    let [first, end] = ends.read::<[usize; 2]>().unwrap_or([0; 2]);
    pointers(Address::new(first), end.saturating_sub(first) / size_of::<Address>())
}

/// The traffic in the zone at `own` that was made for something; its stations' own is not in it.
pub(super) fn all_in(own: Address) -> impl Iterator<Item = Address> {
    let all = own.offset(zone::proposed::TRAFFIC_CONTAINER).read::<Address>().filter(|all| !all.is_null());
    all.into_iter().flat_map(|all| {
        let number = |at: usize| all.offset(at).read::<u64>().unwrap_or(0) as usize;
        let first = all.offset(network::proposed::OBJECTS);
        let is_here = number(network::proposed::OBJECTS_CAPACITY)
            == network::proposed::OBJECTS_INLINE_CAPACITY as usize;
        let first = if is_here { first } else { first.read::<Address>().unwrap_or(Address::NULL) };
        pointers(first, number(network::proposed::OBJECTS_COUNT))
    })
}

/// The traffic of the stations in the zone at `own`.
pub(super) fn stations_in(own: Address) -> Option<Address> {
    let all = own.offset(zone::proposed::TRAFFIC_CONTAINER).read::<Address>().filter(|all| !all.is_null())?;
    all.offset(network::proposed::FIRST_OBJECT).read::<Address>().filter(|own| !own.is_null())
}

/// All traffic in the live `sector`, that of its stations too.
pub(super) fn all_under(sector: Address) -> impl Iterator<Item = Address> {
    zones_under(sector).flat_map(|zone| stations_in(zone).into_iter().chain(all_in(zone)))
}

/// What works the `traffic` out, when it is of one of the `kinds`.
fn worker_of(traffic: Address, kinds: &[u32]) -> Option<Address> {
    let own = traffic.offset(WORKER).read::<Address>().filter(|own| !own.is_null())?;
    let is_kind = own.read::<Address>()?.offset(IS_KIND).read::<Address>()?.as_c_fn::<KindFn>()?;
    kinds.iter().any(|&kind| is_kind(own, kind) != 0).then_some(own)
}

/// A script had X4 make the `traffic`, on the PC it ran on.
pub(super) fn is_a_scripts(traffic: Address) -> bool {
    worker_of(traffic, &ALONE).is_some()
}

/// The number of the trade whose goods the `traffic` brings; None: it brings none.
pub(super) fn trade_of(traffic: Address) -> Option<u64> {
    worker_of(traffic, &TRADES)?.offset(TRADE).read::<u64>().filter(|&number| number != 0)
}

/// The `traffic` is not over at `now`.
pub(super) fn goes_on(traffic: Address, now: f64) -> bool {
    traffic.offset(OVER).read::<f64>().is_some_and(|over| over < 0.0 || over > now)
}

/// The `traffic` is running out at `now`: X4 has given it an end, and that has not come.
pub(super) fn runs_out(traffic: Address, now: f64) -> bool {
    traffic.offset(OVER).read::<f64>().is_some_and(|over| over >= 0.0 && over > now)
}

/// Who has drones in the `traffic`.
pub(super) fn whose(traffic: Address) -> impl Iterator<Item = Address> {
    WHOSE.into_iter().flat_map(move |at| list(traffic.offset(at)))
}

/// The lots of drones, one kind each, in `one` of `whose`.
pub(super) fn drones(one: Address) -> impl Iterator<Item = Address> {
    list(one.offset(DRONES))
}

/// The runtime ID of the ship or station that `one` of `whose` stands for.
fn owner_of(one: Address) -> u64 {
    one.offset(OWNER).read::<u64>().unwrap_or(0)
}

/// Every drone of the ship or station with this runtime ID that is in a traffic only this PC has in one of the `zones`, or on its
/// way `home` from any other work then, None: not these. `each` gets the macro and how many.
pub(super) fn drones_in(
    zones: impl Iterator<Item = Address>,
    runtime: u64,
    home: Option<f64>,
    mut each: impl FnMut(Address, u32),
) {
    for traffic in zones.flat_map(all_in) {
        if trade::air::is_own(traffic) {
            trade::air::drones_in(traffic, runtime, &mut each);
        } else if is_a_scripts(traffic) || home.is_some_and(|now| returns(traffic, now)) {
            whose(traffic).filter(|&own| owner_of(own) == runtime).for_each(|own| lots(own, &mut each));
        }
    }
}

/// The lots of drones in `one` of `whose`: `each` gets the macro and how many X4 has not given back.
fn lots(one: Address, mut each: impl FnMut(Address, u32)) {
    for own in drones(one) {
        let many = own.offset(MANY).read::<u64>().map_or(0, |many| many.min(u64::from(u32::MAX)) as u32);
        let thing = own.offset(MACRO).read::<Address>();
        if let Some(thing) = thing.filter(|own| many != 0 && !own.is_null()) {
            each(thing, many);
        }
    }
}

/// The drones in `one` of `whose` are nobody's from now on: X4 gives none of them back.
pub(super) fn is_nobodys_now(one: Address) {
    one.offset(OWNER).store_plain::<u64>(0);
}

/// The drones of the `traffic` were sent out to work, and that is over at `now`.
fn returns(traffic: Address, now: f64) -> bool {
    !goes_on(traffic, now) && worker_of(traffic, &SENT).is_some()
}

/// The drones in the live `zone` that are on their way home at `now`: those sent out to work whose traffic is over. `each` gets
/// the one of `whose` they are in, whose they are, their macro and how many.
pub(super) fn returning(zone: Address, now: f64, mut each: impl FnMut(Address, u64, Address, u32)) {
    for own in all_in(zone).filter(|&own| returns(own, now)).flat_map(whose) {
        let home = owner_of(own);
        if home != 0 {
            lots(own, |thing, many| each(own, home, thing, many));
        }
    }
}

/// See `drones_in`: of the live ship or station `object`, in the sector it is in.
pub(super) fn drones_of(object: Address, home: Option<f64>, mut each: impl FnMut(Address, u32)) {
    let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    drones_in(zones_around(object), runtime, home, |thing, many| {
        NOT_OUT.fetch_add(many.into(), Relaxed);
        each(thing, many);
    });
}

/// `own` is a lot of drones that build.
fn is_builders(own: Address) -> bool {
    own.read::<usize>() == Some(image::address(BUILDERS).value())
}

/// Every drone of the live ship or station `object` that X4 has in a building traffic and has not given back: `each` gets the
/// macro and how many.
pub(super) fn builders_of(object: Address, mut each: impl FnMut(Address, u32)) {
    let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    for traffic in zones_around(object).flat_map(all_in) {
        let its = whose(traffic).filter(|&own| owner_of(own) == runtime).flat_map(drones);
        for own in its.filter(|&own| is_builders(own)) {
            let many = own.offset(MANY).load_plain::<u64>().min(u64::from(u32::MAX)) as u32;
            let thing = own.offset(MACRO).load_plain::<Address>();
            if many != 0 && !thing.is_null() {
                each(thing, many);
            }
        }
    }
}

/// Every PC, in the step of a hand-over (`yard_ends`): X4 gives the live ship or station `object` no drone back that builds, nor one
/// of a traffic that is over at `now`. Those that build and still fly end now. X4 asks a lot of drones for its station by the
/// runtime ID in it as each comes home (0x89cc80, 0x870a60), and has nobody to tell when there is none.
pub(super) fn keeps_drones(object: Address, now: f64) {
    let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    for traffic in zones_around(object).flat_map(all_in) {
        let its = || whose(traffic).filter(|&own| owner_of(own) == runtime);
        if goes_on(traffic, now) && its().flat_map(drones).any(is_builders) {
            end(traffic, now);
        }
        if !goes_on(traffic, now) {
            X4Lock::at(image::address(mass_traffic::global::LOCK.rva))
                .plain(|| its().for_each(is_nobodys_now));
        }
    }
}

/// Every drone of the live ship or station `object` that is in the traffic of a deal, whichever PCs have that: `each` gets the macro
/// and how many.
pub(super) fn carriers_of(object: Address, mut each: impl FnMut(Address, u32)) {
    let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    for traffic in zones_around(object).flat_map(all_in).filter(|&own| trade_of(own).is_some()) {
        trade::air::drones_in(traffic, runtime, &mut each);
    }
}

/// The zones of the sector the live `object` is in.
fn zones_around(object: Address) -> impl Iterator<Item = Address> {
    local::sector_of(object.value()).into_iter().flat_map(zones_under)
}

/// The zones of the live `sector`.
pub(super) fn zones_under(sector: Address) -> impl Iterator<Item = Address> {
    built::children(sector).filter(is_zone)
}

/// The live `own` is a zone.
pub(super) fn is_zone(own: &Address) -> bool {
    own.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true)
}

/// X4 ends the `traffic` now. Only some PCs have it: whatever X4 does in that takes no number and no luck of all of them. (By
/// READING it takes none: it writes times and lets go of who has not begun.)
fn end(traffic: Address, now: f64) {
    local::by_some(|| over(traffic, now));
}

/// See `end`: in a step in which every PC does so with what it has.
pub(super) fn over(traffic: Address, now: f64) {
    if let Some(end) = image::address(END).as_c_fn::<EndFn>() {
        end(traffic, now, Address::NULL, 1, 1);
    }
}

/// The `traffic` is switched on: it has pictures, or will.
pub(super) fn is_on(traffic: Address) -> bool {
    traffic.offset(traffic_object::proposed::ACTIVE).load_plain::<u8>() != 0
}

/// X4 renews the groups in the live `zone`, whose stations have a traffic there that is off, as it does in its own step of a zone
/// something large came to (0x834950): the old groups of its jobs are over, new ones stand beside them, and the ways are laid
/// anew. Whoever calls has X4's lock on all traffic.
pub(super) fn renews(zone: Address) {
    let all = zone.offset(zone::proposed::TRAFFIC_CONTAINER).read::<Address>().filter(|all| !all.is_null());
    if let (Some(all), Some(renew)) = (all, image::address(RENEW).as_c_fn::<RenewFn>()) {
        renew(all, zone);
    }
}

/// X4's own step of the `traffic`, which is off: it takes in the groups that wait (0x8a4d80) and takes away those that were over
/// before `now` (0x8a50f0). It throws no dice then and makes nothing. X4 does this in its pass, once in four steps, on another
/// thread, with its lock on all traffic. False: the traffic is on, and nothing was done.
pub(super) fn tidies(traffic: Address, now: f64) -> bool {
    let step = image::address(STEP).as_c_fn::<StepFn>().filter(|_| !is_on(traffic));
    step.map(|step| step(traffic, now)).is_some()
}

/// The node behind `own` in one of X4's trees; None: it is none.
fn next(own: Address) -> Option<Address> {
    let at = |own: Address, place: usize| own.offset(place).load_plain::<Address>();
    let mut own = own;
    if !at(own, BEHIND).is_null() {
        own = at(own, BEHIND);
        for _ in 0..HIGHEST {
            if at(own, BEFORE).is_null() {
                return Some(own);
            }
            own = at(own, BEFORE);
        }
        return None;
    }
    for _ in 0..HIGHEST {
        let above = at(own, ABOVE);
        if above.is_null() || at(above, BEFORE) == own {
            return Some(above).filter(|above| !above.is_null());
        }
        own = above;
    }
    None
}

/// Where the runtime IDs of who is in the live `traffic` stand.
fn who(traffic: Address) -> impl Iterator<Item = Address> {
    WHO.into_iter().flat_map(move |at| {
        let set = traffic.offset(at);
        let many = set.offset(NODES).load_plain::<usize>().min(MOST);
        let first = set.offset(FIRST).load_plain::<Address>();
        let is_node = move |own: &Address| !own.is_null() && *own != set;
        let mut own = Some(first).filter(is_node);
        core::iter::from_fn(move || {
            let this = own?;
            own = next(this).filter(is_node);
            Some(this.offset(WHICH))
        })
        .take(many)
    })
}

/// The thing with this runtime ID is in the live `traffic`.
pub(super) fn is_in(traffic: Address, runtime: u64) -> bool {
    who(traffic).any(|own| own.load_plain::<u64>() == runtime)
}

/// Nobody is in the live `traffic` any longer, for X4's questions and when it tells who was: each name in its sets is nobody's,
/// and the order of these is as good as before. The sets themselves are X4's to give back.
pub(super) fn lets_go(traffic: Address) {
    who(traffic).for_each(|own| own.store_plain(0u64));
}

/// Nobody is in the live `traffic`, or no longer (`lets_go`).
pub(super) fn is_nobodys(traffic: Address) -> bool {
    who(traffic).all(|own| own.load_plain::<u64>() == 0)
}

/// Which traffic in the live `zone` X4 switches on in this round: the first that is off, its stations' own before any other. One
/// that is over at `now` and has nobody in it (`is_empty`) has no turn: `passes` gets it.
pub(super) fn turn_in(
    zone: Address,
    now: f64,
    is_empty: impl Fn(Address) -> bool,
    passes: impl Fn(Address),
) -> Option<Address> {
    let mut first = stations_in(zone).filter(|&own| !is_on(own));
    for own in all_in(zone).filter(|&own| !is_on(own)) {
        if goes_on(own, now) || !is_empty(own) {
            first = first.or(Some(own));
        } else {
            passes(own);
        }
    }
    first
}

/// X4's own thread of the pass comes to the live `zone`, which a player is near, and has its lock on all traffic. `word` is made
/// of the step and the zone, the same on every PC; None: not every PC works the sector out.
pub(super) fn round(zone: Address, word: Option<u64>) {
    let Some(now) = now() else { return };
    let is_empty = |own: Address| X4Lock::at(own.offset(WHO_LOCK)).plain(|| is_nobodys(own));
    let passes = |own: Address| {
        X4Lock::at(own.offset(ON_LOCK))
            .plain(|| own.offset(traffic_object::proposed::ACTIVE).store_plain(1_u8));
        count(&PASSED);
        PASSED_SHIPS.fetch_add((own.offset(SHIPS_OUT).load_plain::<i32>() != 0).into(), Relaxed);
    };
    let turn = turn_in(zone, now, is_empty, passes);
    if let (Some(own), Some(word)) = (turn, word) {
        count(&TURNS);
        // Whose drones the stations' own has says `quotas`.
        let own = if stations_in(zone) == Some(own) { word } else { made_of(own, word) };
        TURNS_SUM.fetch_add(own, Relaxed);
    }
}

/// One number made of `word` and of whose drones are in the `traffic`, the same on every PC.
fn made_of(traffic: Address, word: u64) -> u64 {
    lockstep::mix(whose(traffic).fold(word, |sum, own| sum.wrapping_add(mark(owner_of(own)))))
}

/// The same number on every PC for the thing with this runtime ID.
fn mark(runtime: u64) -> u64 {
    lockstep::mix(leave::key_by_all(runtime).unwrap_or(0))
}

/// The `traffic` brought the goods of a deal that has them all.
fn is_done(traffic: Address) -> bool {
    trade_of(traffic).is_some_and(|number| !trade::freights::is_under_way(number))
}

/// Every PC, in the step a sector with the `objects` is nobody's again. `stays`: no save is made and loaded in it.
pub(super) fn handed(objects: &[Cell<u64>], stays: bool) {
    let Some(now) = now() else { return };
    let is_over = |zone: u64, traffic: Address| {
        // The deal of such a one may be over, and its drones are still on their way home.
        let is_own = trade::air::is_own(traffic) || is_done(traffic);
        let had_some = is_own && trade::air::ends(traffic) != 0;
        if !had_some && !goes_on(traffic, now) {
            return true;
        }
        if is_own || is_a_scripts(traffic) {
            end(traffic, now);
            count(&ENDED);
            return true;
        }
        trade::freights::handed(traffic);
        if runs_out(traffic, now) {
            count(&RUNNING);
            RUNNING_IN.fetch_add((!is_nobodys(traffic)).into(), Relaxed);
            return false;
        }
        count(&LEFT);
        SUM.fetch_add(made_of(traffic, mark(zone)), Relaxed);
        false
    };
    for runtime in objects.iter().map(Cell::get) {
        let own = registry::find(runtime).filter(|own| own.is_class(zone::CLASS_ZONE as i32) == Some(true));
        let Some(zone) = own.map(Address::of) else { continue };
        count(&LOOKED);
        for traffic in all_in(zone).filter(|&traffic| is_over(runtime, traffic) && stays) {
            with_who(traffic, || lets_go(traffic));
            count(&LET_GO);
        }
    }
    if stays {
        // What only some PCs had to tell a ship by now is told by nobody: every PC does when the sector opens.
        ships_of(objects).for_each(|(_, ship)| books::cancel(ship, &[DETACHED]));
    }
}

/// `run` is at who is in the live `traffic`: X4 has the first lock whenever it is at the traffic of a zone, on whatever thread,
/// and the second at its sets.
fn with_who(traffic: Address, run: impl FnOnce()) {
    X4Lock::at(image::address(mass_traffic::global::LOCK.rva))
        .plain(|| X4Lock::at(traffic.offset(WHO_LOCK)).plain(run));
}

/// The ships among the `objects`, with their runtime IDs.
fn ships_of(objects: &[Cell<u64>]) -> impl Iterator<Item = (u64, Address)> {
    ships_in(objects.iter().map(Cell::get))
}

/// The ships among those with these runtime IDs.
fn ships_in(objects: impl Iterator<Item = u64>) -> impl Iterator<Item = (u64, Address)> {
    let all = objects.filter_map(|own| Some((own, Address::of(registry::find(own)?))));
    all.filter(|&(_, own)| pilot::is_ship(own))
}

/// Every PC, in the step a sector with the `objects` opens, behind `handed`: the ships that are in no traffic there hear it, by
/// X4's own event and in one order. A script that waits for that goes on; for any other it is nothing.
pub(super) fn opens(objects: &[Cell<u64>]) {
    tells(ships_of(objects), |key| {
        count(&OUT);
        OUT_SUM.fetch_add(lockstep::mix(key), Relaxed);
    });
}

/// See `opens`, for the `ships`: `told` gets the key of each that hears it.
fn tells(ships: impl Iterator<Item = (u64, Address)>, told: impl Fn(u64)) {
    let Some(now) = now() else { return };
    let mut many = 0;
    for (runtime, ship) in ships {
        let Some(key) = leave::key_by_all(runtime) else { continue };
        if zones_of(ship).flat_map(all_in).any(|traffic| is_in(traffic, runtime)) {
            continue;
        }
        let Some(room) = HEARERS.get(many) else { break };
        room.set([key, runtime]);
        many += 1;
    }
    let hearers = slice_mut(HEARERS.as_ptr().cast::<[u64; 2]>().cast_mut(), many);
    hearers.sort_unstable();
    for &mut [key, runtime] in hearers {
        let Some(ship) = registry::find(runtime).map(Address::of) else { continue };
        hears(ship, now);
        told(key);
    }
}

/// The live thing at `own` hears at `now`, by X4's own event, that it is in no traffic any longer.
fn hears(own: Address, now: f64) {
    let event = MAKE.as_c_fn::<MakeFn>()();
    if !event.is_null() {
        POST_EVENT.as_c_fn::<PostFn>()(own, event, now, 0);
    }
}

/// The zone the live `object` is in.
fn zones_of(object: Address) -> impl Iterator<Item = Address> {
    attention::chain(object).find(is_zone).into_iter()
}

/// A script had the `traffic` made on this PC alone, and one of the `objects` has drones in it, or it stands around one of them.
pub(super) fn is_theirs(traffic: Address, objects: &[u64]) -> bool {
    let mut whose = whose(traffic).map(owner_of).chain(around(traffic));
    is_a_scripts(traffic) && whose.any(|own| objects.contains(&own))
}

/// The runtime ID of what the live `traffic` stands around; None: a zone, or nothing.
fn around(traffic: Address) -> Option<u64> {
    let own = Some(traffic.offset(AROUND).load_plain::<Address>()).filter(|own| !own.is_null())?;
    Some(own.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// The thing with this runtime ID is in one of `all` but `traffic`, as X4 counts when it tells who was in that one (0x831440): not
/// in one that stands around the thing itself.
pub(super) fn is_in_another(all: impl Iterator<Item = Address>, traffic: Address, runtime: u64) -> bool {
    let mut others = all.filter(|&own| own != traffic && around(own) != Some(runtime));
    others.any(|own| is_in(own, runtime))
}

/// Who is in the live `traffic` and none of the `objects`.
pub(super) fn others_in(traffic: Address, objects: &[u64]) -> impl Iterator<Item = u64> {
    let all = who(traffic).map(|own| own.load_plain::<u64>());
    all.filter(|own| *own != 0 && !objects.contains(own))
}

/// Every PC, in the step the live `ship` goes into another sector with the `objects`, itself and all that is in it, before it
/// does: what their scripts had made in the old one is over, so are their deals by drones, and nobody is in either any longer.
pub(super) fn leaves(ship: Address, objects: &[u64]) {
    let Some(now) = now() else { return };
    trade::air::leaves(objects);
    let is_here = decides(local::sector_key(ship.value())) == Decides::Here;
    for traffic in zones_around(ship).flat_map(all_in) {
        let is_own = trade::air::is_own(traffic);
        let is_about =
            if is_own { trade::air::is_about(traffic, objects) } else { is_theirs(traffic, objects) };
        if !is_about {
            continue;
        }
        let had_some = is_own && trade::air::ends(traffic) != 0;
        if had_some || goes_on(traffic, now) {
            end(traffic, now);
            count(&LEFT_BEHIND);
        }
        if is_nobodys(traffic) {
            continue;
        }
        with_who(traffic, || {
            if is_here {
                let live = |own: u64| Some((own, Address::of(registry::find(own)?)));
                let is_free = |&(own, thing): &(u64, Address)| {
                    !is_in_another(zones_of(thing).flat_map(all_in), traffic, own)
                };
                let stay = others_in(traffic, objects).filter_map(live).filter(is_free);
                local::by_some(|| stay.for_each(|(_, own)| hears(own, now)));
            }
            lets_go(traffic);
        });
        count(&ALONG);
    }
    // What only this PC had to tell one of them by now: see `crossed`.
    ships_in(objects.iter().copied()).for_each(|(_, ship)| books::cancel(ship, &[DETACHED]));
}

/// Every PC, in that step, behind the crossing of the live `ship` with the `objects`: see `opens`. Where one PC works the new
/// sector out it alone tells them.
pub(super) fn crossed(ship: Address, objects: &[u64]) {
    let ships = ships_in(objects.iter().copied());
    match decides(local::sector_key(ship.value())) {
        Decides::Everyone => tells(ships, |key| {
            count(&HEARD);
            HEARD_SUM.fetch_add(lockstep::mix(key), Relaxed);
        }),
        Decides::Here => local::by_some(|| tells(ships, |_| ())),
        Decides::Elsewhere => {}
    }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_mt_running", RUNNING.load(Relaxed)).u64("sown_mt_running_in", RUNNING_IN.load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_mt_along", ALONG.load(Relaxed)).u64("sown_mt_heard", HEARD.load(Relaxed));
    row.hex64("sown_mt_heard_sum", HEARD_SUM.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_mt_looked", LOOKED.load(Relaxed));
    row.u64("sown_mt_ended", ENDED.load(Relaxed));
    row.u64("sown_mt_behind", LEFT_BEHIND.load(Relaxed));
    row.u64("sown_mt_not_out", NOT_OUT.load(Relaxed));
    row.u64("sown_mt_left", LEFT.load(Relaxed));
    row.hex64("sown_mt_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_mt_passed", PASSED.load(Relaxed));
    row.u64("sown_mt_passed_ships", PASSED_SHIPS.load(Relaxed));
    row.u64("sown_mt_turns", TURNS.load(Relaxed));
    row.hex64("sown_mt_turns_sum", TURNS_SUM.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_mt_let_go", LET_GO.load(Relaxed)).u64("sown_mt_out", OUT.load(Relaxed));
    row.hex64("sown_mt_out_sum", OUT_SUM.load(Relaxed));
}
