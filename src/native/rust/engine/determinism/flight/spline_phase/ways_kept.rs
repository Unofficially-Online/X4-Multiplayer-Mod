//! The ways of the last hundreds of steps, one by one, for a parting in a game whose sectors have owners. Nothing is done about them.
//!
//! MEASURED why (row 503, try9-fight3-0595u, 4,521): nothing at all was unlike in 600 ships, a fighter asked for a way, and the
//! answer was another one on the PC that had owned the sector until then. `ways` has sums and the last eight jobs alone. So what one
//! job was asked, what stood around and the answer were in no log.
//!
//! Kept is each way of a ship that every PC works out by itself (`sector_owner/everybodys`): what it was asked, in three numbers (its
//! points, their space, what it has to keep to); each thing it has to go round, by its key, with a number of where that stands, how
//! it is turned and how big it is, as X4's job is about to take it (READING of 0xec0cb0: 0x3dde10 into the way's space, and the
//! bounds); what the job used: searches of X4's nav graph, their nodes, those that ran into the time limit, and questions for an
//! octree that is not shown yet; and the answer. X4 also looks at what lies in the space around the ship by itself: NOT here.
//!
//! At a split `gate.path_parallel_status('routes', FROM, TO[, BEHIND])` has them, the oldest first, as many as fit: a line `ROUTE_MARK`
//! each and behind it one `ROUTE_THINGS` or more. All of it is the same on every PC but `at=` and the order of the ships in a step.
//! `X4MP_WAYS_KEPT=0`: none are kept (each PC's own; it changes nothing). In `PERF_NEXT`, each PC's own: `sown_hv_ways`, how many were
//! kept, and `sown_hv_us`, what that has taken.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::{component, spline_request};
use x4::{Address, Cell, Row, gate, lockstep, net, os::performance_counter, registry};

use super::job_filter::{job_us, phase_open};
use super::{beside, c_api, long_waits};
use crate::perf::sector_owner::{self, everybodys};

/// 0: none are kept.
const SWITCH: &CStr = c"X4MP_WAYS_KEPT";
/// Ways kept: some hundreds of steps of a fight, 1.6 MB.
const KEPT: usize = 1024;
/// Things kept of one way; the numbers are made of all.
const THINGS: usize = 120;
/// Things read of one way.
const MOST: usize = 1024;
/// Things in one line.
const IN_LINE: usize = 40;
/// Room for the line of a way, and for one of things.
const LINE: [usize; 2] = [256, 1400];
/// Where a request names the space of its points (READING: 0xebdcc0 resolves it).
const SPACE: usize = 0x18;
/// X4's numbers of how big a thing is: half of its size, its middle, half its diagonal. X4 keeps three more words behind them and
/// never writes those. MEASURED (yardstill-0595w18-off): with them in the number two destroyers were unlike in 15 of 15 ways, and
/// their sizes were alike in all 212 looks.
const BOUNDS: usize = 9;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// Ways kept since the session began,
static WAYS: AtomicU64 = AtomicU64::new(0);
/// and the microseconds that took.
static US: AtomicU64 = AtomicU64::new(0);

/// A thing to go round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Thing {
    /// Its key, 0: it has none.
    key: u64,
    /// A number of where it stands and how big it is.
    lies: u32,
}

/// One way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Way {
    /// The step, 0: none.
    tick: u64,
    /// The ship's key.
    ship: u64,
    /// The points before, their space, what it has to keep to, the things by name, and by where they stand.
    asked: [u32; 5],
    /// The points after, and the request's state with its marks.
    answer: [u32; 2],
    /// How many points before and after, and how many things.
    count: [u32; 3],
    /// See `long_waits::Counts`.
    used: [i64; 4],
    /// The first `THINGS` of them, as X4 takes them.
    things: [Thing; THINGS],
}

impl Way {
    /// No way.
    const NONE: Self = Self {
        tick: 0,
        ship: 0,
        asked: [0; 5],
        answer: [0; 2],
        count: [0; 3],
        used: [0; 4],
        things: [Thing { key: 0, lies: 0 }; THINGS],
    };
}

/// The last ones: the calculator's thread writes, one job at a time; the gate's reads while that is held.
static LAST: Cell<[Way; KEPT]> = Cell::new([Way::NONE; KEPT]);

/// One number of `words`, floats or not; the sign of a zero does not count.
fn fold(words: &[u32]) -> u32 {
    let all = words.iter().fold(words.len() as u64, |sum, &own| {
        lockstep::mix(sum ^ u64::from(if own == 1 << 31 { 0 } else { own }))
    });
    (all ^ all >> 32) as u32
}

/// The first three of each four words, and a last one that stands alone: X4 leaves in the fourth what was there.
fn threes<const ALL: usize>(words: &[u32; ALL]) -> u32 {
    let mut out = [0; ALL];
    for (at, &own) in words.iter().enumerate() {
        out[at] = if at % 4 == 3 { 0 } else { own };
    }
    fold(&out)
}

/// A place as X4 works with it: where, then how it is turned.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Place([u32; 16]);
/// A thing that stands where its space begins.
const NOWHERE: Place = {
    let (mut place, one) = (Place([0; 16]), 1f32.to_bits());
    (place.0[4], place.0[9], place.0[14]) = (one, one, one);
    place
};

/// X4's place of a thing in a space, as it was published last.
type SeenFn = extern "C" fn(from: Address, place: usize, space: Address, more: u64) -> usize;
/// X4's bounds of a thing.
type BoundsFn = extern "C" fn(thing: Address) -> Address;

/// A number of where `thing` stands in `space` and how big it is, as X4's job asks for both.
fn lies(thing: Address, space: Address) -> u32 {
    let place = Cell::new(NOWHERE);
    let at = Address::new((&raw const place).expose_provenance());
    component::proposed::function::GET_WORLD_TRANSFORM.as_c_fn::<SeenFn>()(thing, at.value(), space, 0);
    let bounds = vtable_entry_of_live::<BoundsFn>(thing.as_c().cast(), component::slot::GET_BOUNDS)(thing);
    let size = bounds.read::<[u32; BOUNDS]>().unwrap_or_default();
    threes(&place.get().0) ^ threes(&size).rotate_left(1)
}

/// The things `request` names, in their order.
fn things(request: Address) -> impl Iterator<Item = Address> {
    let list = request.offset(spline_request::proposed::OBSTACLES).read::<Address>();
    let ends = list.filter(|list| !list.is_null()).and_then(|list| list.read::<[usize; 2]>());
    let [first, end] = ends.filter(|ends| ends[0] != 0 && ends[1] >= ends[0]).unwrap_or_default();
    let many = ((end - first) / size_of::<usize>()).min(MOST);
    (0..many).map(move |at| {
        Address::new(first).offset(at * size_of::<usize>()).read::<Address>().unwrap_or(Address::NULL)
    })
}

/// What `request` asks and what it has to go round; `key_of` a runtime ID, `lies` a thing.
fn asked(request: Address, key_of: impl Fn(u64) -> u64, lies: impl Fn(Address) -> u32) -> Way {
    let mut way = Way::NONE;
    let at = |offset| request.offset(offset);
    way.ship = key_of(at(spline_request::proposed::OWNER).read::<u64>().unwrap_or(0));
    let (count, points) = super::ways::points(request);
    let space = at(spline_request::proposed::POSE).read::<[u32; 16]>().unwrap_or_default();
    let limits = at(spline_request::proposed::LIMITS).read::<[u32; 12]>().unwrap_or_default();
    let (mut names, mut all) = (0u64, 0u64);
    for (at, thing) in things(request).enumerate() {
        let mut own = Thing { key: 0, lies: 0 };
        if !thing.is_null() {
            own.key = key_of(thing.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0));
            own.lies = lies(thing);
        }
        names = lockstep::mix(names ^ own.key);
        all = lockstep::mix(all ^ u64::from(own.lies));
        if let Some(to) = way.things.get_mut(at) {
            *to = own;
        }
        way.count[2] += 1;
    }
    way.count[0] = count;
    way.asked = [points as u32, threes(&space), fold(&limits), names as u32, all as u32];
    way
}

/// The calculator's thread, before X4's job; None: this way is not kept.
pub(super) fn ask(request: Address) -> Option<Way> {
    // A job that was held too long runs all the same, beside whatever the others do: this look at the world's places has no guard
    // against those who publish them then, as X4's own job has. Nor is there one beside the menus (`beside`).
    if !IS_ON.load(Relaxed) || !sector_owner::requested() || !phase_open() || beside::is_out() {
        return None;
    }
    let number = |at: usize| request.offset(at).read::<u64>().filter(|&id| id != 0);
    let here = |id: u64| registry::find(id).map(Address::of);
    let ship = number(spline_request::proposed::OWNER).and_then(here)?;
    if !everybodys::has(ship) {
        return None;
    }
    let from = performance_counter();
    let space = number(SPACE).and_then(here).unwrap_or(Address::NULL);
    let lies = |thing: Address| {
        let is_here = thing.offset(component::IN_UNIVERSE.offset).read::<u8>().is_some_and(|own| own != 0);
        if space.is_null() || !is_here { 0 } else { lies(thing, space) }
    };
    let mut way = asked(request, |id| c_api::identity_key(id).0, lies);
    way.tick = gate::tick();
    way.used = long_waits::counts();
    US.fetch_add(job_us(from, performance_counter()) as u64, Relaxed);
    Some(way)
}

/// The calculator's thread, behind it.
pub(super) fn note(way: Option<Way>, request: Address) {
    let Some(mut way) = way else { return };
    let (count, points) = super::ways::points(request);
    let word = |at: usize| request.offset(at).read::<u32>().unwrap_or(0);
    way.count[1] = count;
    way.answer =
        [points as u32, word(spline_request::DONE) ^ word(spline_request::proposed::FLAGS).rotate_left(8)];
    way.used = long_waits::between(way.used, long_waits::counts());
    let number = WAYS.load(Relaxed);
    LAST.set_at(number as usize % KEPT, way);
    WAYS.store(number + 1, Relaxed);
}

/// The install: another session begins.
pub(super) fn clear() {
    for count in [&WAYS, &US] {
        count.store(0, Relaxed);
    }
    let mut text = [0u8; 4];
    IS_ON.store(net::environment_variable(SWITCH, &mut text) == 0 || text[0] != b'0', Relaxed);
    LAST.fill(Way::NONE);
}

/// The lines of `way`, kept as number `number`: each but the first line of the row begins on a new one.
fn write(row: &mut Row<'_>, way: &Way, number: u64) {
    let begins = |row: &mut Row<'_>, name: &str| {
        if !row.is_empty() {
            row.append_char(b'\n');
        }
        row.append_text(name)
            .append_text(" tick=")
            .append_u64(way.tick)
            .append_text(" key=")
            .append_hex_u64(way.ship);
    };
    for (part, things) in way.things[..THINGS.min(way.count[2] as usize)].chunks(IN_LINE).enumerate() {
        begins(row, "ROUTE_THINGS");
        row.append_text(" part=").append_uint(part as u32).append_text(" ");
        for (at, own) in things.iter().enumerate() {
            row.append_text(if at == 0 { "" } else { "," }).append_hex_u64(own.key);
            row.append_text("/").append_hex(own.lies);
        }
    }
    begins(row, "ROUTE_MARK");
    row.append_text(" points=").append_uint(way.count[0]).append_text(">").append_uint(way.count[1]);
    row.append_text(" things=").append_uint(way.count[2]);
    for (name, words) in [(" asked=", &way.asked[..]), (" answer=", &way.answer[..])] {
        row.append_text(name);
        for (at, &own) in words.iter().enumerate() {
            row.append_text(if at == 0 { "" } else { "." }).append_hex(own);
        }
    }
    row.append_text(" used=");
    for (at, &own) in way.used.iter().enumerate() {
        row.append_text(if at == 0 { "" } else { "." }).append_i64(own);
    }
    row.append_text(" at=").append_u64(number);
}

/// Into `row`: the ways of the steps `from` to `to` kept behind number `behind` (from 1 on), the oldest first, as many as fit.
pub(crate) fn lines(row: &mut Row<'_>, from: u64, to: u64, behind: u64) {
    let last = WAYS.load(Relaxed);
    for number in last.saturating_sub(KEPT as u64).max(behind) + 1..=last {
        let way = LAST.at((number - 1) as usize % KEPT);
        if way.tick == 0 || !(from..=to).contains(&way.tick) {
            continue;
        }
        if !row.has_room(LINE[0] + LINE[1] * THINGS.min(way.count[2] as usize).div_ceil(IN_LINE)) {
            return;
        }
        write(row, &way, number);
    }
}

/// The part of the `PERF_NEXT` row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hv_ways", WAYS.load(Relaxed)).u64("sown_hv_us", US.load(Relaxed));
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::string::String;
    use std::vec::Vec;

    use super::*;

    /// A request of ship 5 with two points and `things` to go round, in our own memory; what stands at `moved` lies elsewhere.
    fn way(things: &[u64], moved: u64) -> Way {
        let all: Vec<[u64; 32]> = things
            .iter()
            .map(|&own| {
                let mut thing = [0u64; 32];
                thing[component::RUNTIME_ID.offset / 8] = own;
                thing
            })
            .collect();
        let at = |words: &[u64]| (words.as_ptr() as usize) as u64;
        let list: Vec<u64> = all.iter().map(|own| at(own)).collect();
        let ends = [at(&list), at(&list) + 8 * list.len() as u64];
        let (mut head, mut one) = ([0u64; 10], [0u64; 10]);
        head[0] = at(&one);
        one[0] = at(&head);
        let mut request = [0u64; 24];
        request[spline_request::proposed::POINTS / 8] = at(&head);
        request[spline_request::proposed::OBSTACLES / 8] = at(&ends);
        request[spline_request::proposed::OWNER / 8] = 5;
        let lies = |thing: Address| {
            let own = thing.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
            if own == moved { 77 } else { own as u32 }
        };
        asked(Address::new(at(&request) as usize), |id| id * 16, lies)
    }

    /// What X4 never writes of a size does not count; half the diagonal does.
    #[test]
    fn a_size_is_what_x4_writes() {
        let size: [u32; BOUNDS] = core::array::from_fn(|at| at as u32 + 1);
        for at in 0..BOUNDS {
            let mut other = size;
            other[at] += 1;
            assert_eq!(threes(&other) == threes(&size), at % 4 == 3);
        }
    }

    /// Something that stands elsewhere changes its own number and the one of all places, and nothing else.
    #[test]
    fn what_stands_elsewhere_is_named() {
        let (here, there) = (way(&[7, 8, 9], 0), way(&[7, 8, 9], 8));
        assert_eq!((here.ship, here.count), (80, [1, 0, 3]));
        assert_eq!(here.asked[..4], there.asked[..4]);
        assert_ne!(here.asked[4], there.asked[4]);
        let other: Vec<usize> = (0..THINGS).filter(|&at| here.things[at] != there.things[at]).collect();
        assert_eq!(other, [1]);
        assert_eq!(here.things[1].key, 128);
    }

    /// More things than are kept still count in the numbers.
    #[test]
    fn many_things_all_count() {
        let all: Vec<u64> = (1..=THINGS as u64 + 9).collect();
        let (one, two) = (way(&all, 0), way(&all, THINGS as u64 + 5));
        assert_eq!(one.count[2] as usize, all.len());
        assert_eq!(one.things, two.things);
        assert_ne!(one.asked[4], two.asked[4]);
    }

    /// A way is a line of its own behind those of its things, and the first has no blank before it.
    #[test]
    fn the_lines_of_a_way() {
        let mut own = way(&(1..=IN_LINE as u64 + 1).collect::<Vec<u64>>(), 0);
        own.tick = 12;
        let mut out = [0u8; 4096];
        let length = {
            let mut row = Row::begin(&mut out);
            write(&mut row, &own, 3);
            write(&mut row, &own, 4);
            row.end() as usize
        };
        let text = String::from_utf8(out[..length].to_vec()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 6);
        assert!(lines[0].starts_with("ROUTE_THINGS tick=12 key=50 part=0 10/1,20/2,"));
        assert!(lines[1].starts_with("ROUTE_THINGS tick=12 key=50 part=1 290/29"));
        assert!(lines[2].starts_with("ROUTE_MARK tick=12 key=50 points=1>0 things=41 asked="));
        assert!(lines[5].ends_with(" at=4"));
    }
}
