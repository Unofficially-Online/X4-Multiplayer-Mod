//! What X4 makes the small traffic of is the same on every PC behind a late join.
//! A zone's network keeps groups: so many pictures of a job or of a station's drones, from when to when. When
//! X4 switches it on it throws dice for each of them, in their order, also for those that are over; beside a
//! player a picture is a real ship. A save leaves the groups of jobs out: a guest has them made anew, a host
//! keeps his with their history. So other ships came up beside the player on each PC, and the worlds parted.
//! Behind the join's first common step, while all traffic is off, every PC has X4 make them all anew; what is
//! over goes, and the rest, which has always run, is put into one order: docs/native/history/mass_traffic.md.
mod groups;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::crt::CBlock;
use x4::data::mass_traffic_object::proposed as network;
use x4::data::traffic_group::proposed as group;
use x4::data::zone_traffic_container::proposed as container;
use x4::data::{job_engine, mass_traffic, mass_traffic_network, pointer_vector, zone};
use x4::sync::X4Lock;
use x4::{Address, Component, Row, call, gate, image, os, registry, require, tls};

use crate::determinism::threads::area_jobs::at_step;
use crate::diagnostics::crash_note::{note_aside, note_write};
use crate::perf::sector_owner::name_for_all;
use groups::{Sums, with};

/// Not set: the cure. Else the sum of `CURE` and `ROWS`, for a test, the same on every PC.
const SWITCH: &CStr = c"X4MP_JOIN_GROUPS";
/// The groups are made alike.
const CURE: u32 = 1;
/// They are written down, each network's, and those of each network that goes on soon after.
const ROWS: u32 = 2;
/// Less than a step, in seconds: what ended just now is over.
const LATER: f64 = 0.001;
/// Steps behind it in which a network that goes on has a row,
const LAUNCHES: u64 = 200;
/// and groups in that row.
const SHOWN: usize = 40;
/// Zones and highways at most: a galaxy has some 2,000.
const MOST: usize = 1 << 15;
/// Networks made for something in one of them.
const FURTHER: usize = 4096;
/// The longest row.
const LINE: usize = 260 + SHOWN * 40;

/// X4's own functions: a zone's groups of jobs are made anew; whether a group is over; pointers put into a
/// vector; an object deletes itself; a network ends.
type RenewFn = extern "C" fn(Address, Address);
/// See `RenewFn`.
type OverFn = extern "C" fn(Address, f64) -> u8;
/// See `RenewFn`.
type InsertFn = extern "C" fn(Address, Address, Address, Address);
/// See `RenewFn`.
type DeleteFn = extern "C" fn(Address, u32) -> Address;
/// See `RenewFn`.
type EndFn = extern "C" fn(Address, f64, Address, u8, u8);

/// What was asked for at the last join, and the step it began behind; 0: there was none.
static MODE: AtomicU32 = AtomicU32::new(0);
/// See `MODE`.
static BEGAN: AtomicU64 = AtomicU64::new(0);
/// The last join's numbers, see `NAMES`.
static LAST: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];
/// The sums of what the groups are, of how far they are, and of the networks made for a trade or a build.
static SUMS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The numbers of the status row. The same on every PC: zones with a place for traffic, their networks, the
/// groups, networks made for something. Each PC's own: groups that were over, stood elsewhere, had not always
/// run; networks that had not, and that were running out; zones X4 was about to make anew; microseconds. The
/// rest must be 0: such zones without a network, networks that were on, quotas without a name, no memory.
const NAMES: [&str; 15] = [
    "zones", "nets", "groups", "others", "over", "moved", "begun", "later", "ended", "marked", "us", "empty",
    "on", "nameless", "noroom",
];

/// `more` for the number `name` of `NAMES`.
fn count(name: &str, more: u64) {
    if let Some(at) = NAMES.iter().position(|own| *own == name) {
        LAST[at].fetch_add(more, Relaxed);
    }
}

/// What `SWITCH` says.
fn mode() -> u32 {
    let mut text = [0; 4];
    match (x4::net::environment_variable(SWITCH, &mut text), text[0]) {
        (1, digit @ b'0'..=b'3') => u32::from(digit - b'0'),
        _ => CURE,
    }
}

/// X4's functions are the known ones.
fn prepared() -> bool {
    let needed = [
        &group::function::IS_OVER,
        &pointer_vector::proposed::function::INSERT_RANGE,
        &container::function::RENEW,
        &job_engine::proposed::function::MOVE,
        &network::function::END_TRAFFIC,
    ];
    needed.into_iter().all(require::pin_ok)
}

/// A zone or highway with a place for traffic.
struct Place {
    /// What every PC calls it (its runtime ID where sectors have no owners),
    id: u64,
    /// where it is,
    zone: Address,
    /// the network of its stations and jobs,
    own: Option<Address>,
    /// and its container, that has further ones.
    container: Address,
}

/// The network whose address stands at `at`.
fn network_at(at: Address) -> Option<Address> {
    let table = image::address(mass_traffic_network::proposed::global::VTABLE.rva);
    at.read::<Address>().filter(|own| !own.is_null() && own.read::<Address>() == Some(table))
}

impl Place {
    /// The networks made for something there: a trade, a build; and one that is running out.
    fn further(&self) -> impl Iterator<Item = Address> {
        use container::{OBJECTS, OBJECTS_CAPACITY, OBJECTS_COUNT, OBJECTS_INLINE_CAPACITY};
        let word = |at: usize| self.container.offset(at).read::<usize>().unwrap_or(0);
        let is_here = word(OBJECTS_CAPACITY) == OBJECTS_INLINE_CAPACITY as usize;
        let row = if is_here { self.container.offset(OBJECTS) } else { Address::new(word(OBJECTS)) };
        let count = if row.is_null() { 0 } else { word(OBJECTS_COUNT).min(FURTHER) };
        (0..count).filter_map(move |i| network_at(row.offset(i * size_of::<Address>())))
    }
}

/// Every place there is. They are all found first, for what is done to one may change X4's list of numbers.
fn places(mut see: impl FnMut(&Place)) {
    let (Some(map), Some(room)) = (registry::map(), CBlock::<[usize; 3]>::allocate(MOST)) else {
        return count("noroom", 1);
    };
    let mut found = 0;
    registry::each_live(map, |object: Component| {
        if object.is_class(zone::CLASS_ZONE as i32) != Some(true) {
            return;
        }
        let zone = Address::of(object);
        let container = zone.offset(zone::proposed::TRAFFIC_CONTAINER).read::<Address>();
        let Some(container) = container.filter(|own| !own.is_null()) else { return };
        if found == MOST {
            return count("noroom", 1);
        }
        let id = object.runtime_id().and_then(name_for_all).unwrap_or(0) as usize;
        room.set_at(found, [id, zone.value(), container.value()]);
        found += 1;
    });
    for [id, zone, at] in (0..found).map(|i| room.at(i)) {
        let container = Address::new(at);
        let own = network_at(container.offset(container::FIRST_OBJECT));
        see(&Place { id: id as u64, zone: Address::new(zone), own, container });
    }
    room.free();
}

/// The lock X4 has whenever it is at the zones' traffic.
fn traffic() -> X4Lock {
    X4Lock::at(image::address(mass_traffic::global::LOCK.rva))
}

/// Every PC, behind the first common step of a join; `now` is its game time. No traffic runs: it is in the
/// join's quiet window.
fn begin(completed: u64, now: f64) {
    LAST.iter().chain(&SUMS).for_each(|own| own.store(0, Relaxed));
    let mode = if prepared() { mode() } else { 0 };
    MODE.store(mode, Relaxed);
    BEGAN.store(completed, Relaxed);
    if mode == 0 {
        return;
    }
    let started = os::performance_counter();
    // The host's X4 was about to do this for all zones: it is done with this.
    let engine = image::load_global(&job_engine::global::INSTANCE);
    if mode & CURE != 0 && !engine.is_null() {
        done(engine.offset(job_engine::proposed::RENEWS_TRAFFIC));
    }
    // Nothing of this throws dice; if ever, they are the same on every PC.
    at_step(tls::x4_block(), now, completed, || {
        traffic().plain(|| places(|place| settled(place, completed, now, mode)));
    });
    let ticks = os::performance_counter().wrapping_sub(started).max(0);
    count("us", (ticks.wrapping_mul(1_000_000) / os::performance_frequency().max(1)) as u64);
}

/// X4 need not come for what is marked at `mark`.
fn done(mark: Address) {
    if mark.load_plain::<u8>() != 0 {
        mark.store_plain(0_u8);
        count("marked", 1);
    }
}

/// X4 makes the groups of the zone's jobs anew, as when its jobs have changed (0xf0b870).
fn renewed(place: &Place, now: f64) {
    let renew: RenewFn = call::function(&container::function::RENEW);
    let end: EndFn = call::function(&network::function::END_TRAFFIC);
    renew(place.container, place.zone);
    done(place.zone.offset(zone::proposed::TRAFFIC_RENEWS));
    // Something large came: the zone's traffic of before runs out, in the save without its groups. It has no
    // picture left now, and X4 lets it go in its next pass. One made for a trade goes on.
    let is_ending = |own: &Address| {
        own.offset(network::ZONE_WIDE).load_plain::<u8>() != 0
            && own.offset(network::ENDS).load_plain::<f64>() >= 0.0
    };
    for own in place.further().filter(is_ending) {
        end(own, now, Address::NULL, 1, 1);
        count("ended", 1);
    }
}

/// The traffic of one zone.
fn settled(place: &Place, completed: u64, now: f64, mode: u32) {
    count("zones", 1);
    if mode & CURE != 0 {
        renewed(place, now);
    }
    for own in place.further() {
        count("others", 1);
        let Some(sums) = network_settled(own, now, mode) else { return count("noroom", 1) };
        SUMS[2].fetch_add(of(place.id, own, sums.names, sums.states), Relaxed);
    }
    let Some(own) = place.own else { return count("empty", 1) };
    count("nets", 1);
    let begins = own.offset(network::BEGINS);
    if mode & CURE != 0 && begins.load_plain::<f64>() >= 0.0 {
        begins.store_plain(groups::ALWAYS);
        count("later", 1);
    }
    let Some(sums) = network_settled(own, now, mode) else { return count("noroom", 1) };
    add(place.id, own, &sums);
    if mode & ROWS != 0 && sums.groups != 0 {
        note("JOIN_GROUPS", completed, place.id, &sums, note_write::write, |row| {
            row.hex_u64("since", begins.load_plain::<u64>());
        });
    }
}

/// `run` while no other thread of X4's is at the groups of the network at `own`; X4 takes the two locks in
/// this order.
fn alone<R>(own: Address, run: impl FnOnce() -> R) -> R {
    let [first, second] = [network::GROUPS_WAITING_LOCK, network::GROUPS_USED_LOCK];
    X4Lock::at(own.offset(first)).plain(|| X4Lock::at(own.offset(second)).plain(run))
}

/// The groups of the network at `own`, settled if it is off (see `groups::settle`): what is over goes as X4
/// takes it away in a pass (0x8a50f0). None: there is no room.
fn network_settled(own: Address, now: f64, mode: u32) -> Option<Sums> {
    let is_on = own.offset(network::ON).load_plain::<u8>() != 0;
    count("on", u64::from(is_on));
    if mode & CURE == 0 || is_on {
        return Some(alone(own, || groups::look(own, |_, _| ())));
    }
    let is_over: OverFn = call::function(&group::function::IS_OVER);
    let insert: InsertFn = call::function(&pointer_vector::proposed::function::INSERT_RANGE);
    let is_gone = |one: Address| {
        // Another thing of X4's still holds one that is not released.
        let goes = one.offset(group::RELEASED).load_plain::<u8>() != 0 && is_over(one, now + LATER) != 0;
        if goes {
            let entry = one.load_plain::<Address>().offset(group::slot::DELETE.offset());
            entry.load_plain::<Address>().as_c_fn::<DeleteFn>().expect("a group's delete")(one, 1);
        }
        goes
    };
    alone(own, || groups::settle(own, is_gone, |list, place, first, end| insert(list, place, first, end)))
}

/// The network at `own` of the zone `id` into the numbers of this join, in whatever order the zones come.
fn add(id: u64, own: Address, sums: &Sums) {
    let numbers = [
        ("groups", sums.groups),
        ("over", sums.over),
        ("moved", sums.moved),
        ("begun", sums.begun),
        ("nameless", sums.nameless),
    ];
    numbers.into_iter().for_each(|(name, more)| count(name, more));
    SUMS[0].fetch_add(with(with(0, id), sums.names), Relaxed);
    SUMS[1].fetch_add(of(id, own, 0, sums.states), Relaxed);
}

/// One number made of the network at `own` of the zone `id`: the sums of its groups, when it begins and ends.
fn of(id: u64, own: Address, names: u64, states: u64) -> u64 {
    let times = own.offset(network::BEGINS).read::<[u64; 2]>().unwrap_or([0; 2]);
    times.into_iter().fold(with(with(with(0, id), names), states), with)
}

/// A row for a test by way of `write`, with what `more` puts behind it.
fn note(what: &str, tick: u64, id: u64, sums: &Sums, write: fn(&[u8]), more: impl FnOnce(&mut Row<'_>)) {
    let mut text = [0u8; LINE];
    let mut row = Row::begin(&mut text);
    row.append_text("[X4LAN] NATIVE_GATE ").append_text(what);
    row.u64("tick", tick).hex_u64("zone", id).u64("groups", sums.groups).u64("over", sums.over);
    row.u64("moved", sums.moved).u64("begun", sums.begun);
    row.hex_u64("names", sums.names).hex_u64("states", sums.states);
    more(&mut row);
    row.append_text("\r\n");
    let length = usize::try_from(row.end()).unwrap_or(0);
    write(&text[..length]);
}

/// X4 has switched the network at `own` on: for a test, what it throws dice for, and the dice.
pub(crate) fn launched(own: Address) {
    let began = BEGAN.load(Relaxed);
    let tick = gate::tick();
    let is_near = began != 0 && (began..began + LAUNCHES).contains(&tick);
    if MODE.load(Relaxed) & ROWS == 0 || !is_near || own.is_null() {
        return;
    }
    let mut shown = [[0; 4]; SHOWN];
    let sums = alone(own, || {
        let mut i = 0;
        groups::look(own, |group, at| {
            if let Some(place) = shown.get_mut(i) {
                let [many, used] = groups::numbers(at);
                *place = [group[0], group[1], used, many];
            }
            i += 1;
        })
    });
    let zone = own.offset(mass_traffic_network::proposed::ZONE).read::<Address>();
    let id = zone.and_then(Address::component).and_then(Component::runtime_id).unwrap_or(0);
    let lanes = own.offset(network::LANES).read::<[usize; 2]>();
    let lanes = lanes.map_or(0, |[first, end]| end.saturating_sub(first));
    note("JOIN_LAUNCH", tick, id, &sums, note_aside::write, |row| {
        row.u64("lanes", (lanes / size_of::<Address>()) as u64);
        row.hex_u64("dice", tls::random_word().unwrap_or(0)).key("all");
        for [name, state, used, many] in shown.iter().take(sums.groups as usize) {
            row.append_hex(*name as u32).append_text(":").append_hex(*state as u32 & 0xffff);
            row.append_text(":").append_u64(*used).append_text("/").append_u64(*many).append_text(",");
        }
    });
}

/// The status row's part, once somebody has joined.
pub(crate) fn fields(row: &mut Row<'_>) {
    let began = BEGAN.load(Relaxed);
    if began == 0 {
        return;
    }
    row.u64("join_groups", began).append_text("/").append_uint(MODE.load(Relaxed));
    for (name, own) in NAMES.iter().zip(&LAST) {
        row.append_text(",").append_text(name).append_text(":").append_u64(own.load(Relaxed));
    }
    let [names, states, others] = SUMS.each_ref().map(|own| own.load(Relaxed));
    row.hex_u64("join_groups_names", names).hex_u64("join_groups_states", states);
    row.hex_u64("join_groups_others", others);
}

/// What session/join and region_camera's C half call.
mod to_c {
    use super::Address;

    x4::c_api_function! { [] x4netg begin(completed: u64, now: f64) = super::begin(completed, now) }
    x4::c_api_function! { [] x4netg launched(traffic: usize) = super::launched(Address::new(traffic)) }
}
