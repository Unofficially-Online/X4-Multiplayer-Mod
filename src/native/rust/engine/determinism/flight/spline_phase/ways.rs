//! What each route was worked out from and what came of it, for two clients to compare. A ship that parts while
//! everything around it is equal took another way, and then the first unequal part says why: `asked` (its points
//! before, the space, the limits), `around` (the obstacles by their portable keys, in the order X4 takes them) or only
//! `way` (the points after: something it read of the world itself). Reads only. The rows of the last jobs are part of
//! the module's status; the sums count from the session's start, so a player who joined later has others.
use x4::data::{component, spline_point, spline_request};
use x4::{Address, AtomicU64, Cell, Ordering, Row, gate};

use super::c_api;

/// The jobs the row names.
const KEPT: usize = 8;
/// Points and obstacles read of one job; what lies behind is in the number alone.
const MOST: usize = 1024;
/// Four rows of four floats.
type Rows = [u32; 16];
/// The limits' words.
type Limits = [u32; 12];

/// One job.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Way {
    /// The step.
    tick: u64,
    /// The ship's portable key.
    owner: u64,
    /// The points before X4's job, the space and the limits.
    asked: u64,
    /// The obstacles.
    around: u64,
    /// The points after it.
    way: u64,
    /// How many points before, how many obstacles, how many points after.
    count: [u32; 3],
}

/// Jobs since the install.
static JOBS: AtomicU64 = AtomicU64::new(0);
/// `asked`, `around` and `way` of all of them, added up: in whatever order the ships asked.
static SUMS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// The last ones (the calculator's thread writes, one job at a time).
static LAST: Cell<[Way; KEPT]> =
    Cell::new([Way { tick: 0, owner: 0, asked: 0, around: 0, way: 0, count: [0; 3] }; KEPT]);

/// One word more in a hash.
fn mix(hash: u64, word: u64) -> u64 {
    let x = (hash ^ word).wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^ (x >> 32)
}

/// Four rows' first three floats; the fourth is whatever the register held.
fn mix_rows(hash: u64, rows: &Rows) -> u64 {
    rows.iter().enumerate().filter(|(i, _)| i % 4 != 3).fold(hash, |h, (_, &w)| mix(h, u64::from(w)))
}

/// The list of points: how many, their hash.
pub(super) fn points(request: Address) -> (u32, u64) {
    let Some(head) = request.offset(spline_request::proposed::POINTS).read::<usize>().filter(|&h| h != 0)
    else {
        return (0, 0);
    };
    let (mut count, mut hash) = (0u32, 0u64);
    let mut node = Address::new(head).read::<usize>().unwrap_or(head);
    while node != head && node != 0 && (count as usize) < MOST {
        let Some(rows) = Address::new(node).offset(spline_point::proposed::PLACE).read::<Rows>() else {
            break;
        };
        hash = mix_rows(hash, &rows);
        count += 1;
        node = Address::new(node).read::<usize>().unwrap_or(head);
    }
    (count, hash)
}

/// The obstacles in the order of the vector: how many, their hash.
fn obstacles(request: Address, key: impl Fn(u64) -> (u64, u32)) -> (u32, u64) {
    let vector = request.offset(spline_request::proposed::OBSTACLES).read::<usize>().unwrap_or(0);
    let ends = if vector == 0 { None } else { Address::new(vector).read::<[usize; 2]>() };
    let Some([first, end]) = ends.filter(|e| e[0] != 0 && e[1] >= e[0]) else { return (0, 0) };
    let count = (end - first) / size_of::<usize>();
    let hash = (0..count.min(MOST)).fold(0, |hash, i| {
        let object = Address::new(first).offset(i * size_of::<usize>()).read::<usize>().unwrap_or(0);
        let id =
            if object == 0 { None } else { Address::new(object).offset(component::RUNTIME_ID.offset).read() };
        let (key, class) = key(id.unwrap_or(0));
        mix(mix(hash, key), u64::from(class))
    });
    (count as u32, hash)
}

/// Everything of a request but its result.
fn asked_with(request: Address, tick: u64, key: impl Fn(u64) -> (u64, u32)) -> Way {
    let at = |offset| request.offset(offset);
    let (before, hash) = points(request);
    let hash = at(spline_request::proposed::POSE).read::<Rows>().map_or(hash, |rows| mix_rows(hash, &rows));
    let limits = at(spline_request::proposed::LIMITS).read::<Limits>().unwrap_or_default();
    let asked = limits.iter().fold(hash, |h, &w| mix(h, u64::from(w)));
    let (objects, around) = obstacles(request, &key);
    let owner = key(at(spline_request::proposed::OWNER).read::<u64>().unwrap_or(0)).0;
    Way { tick, owner, asked, around, way: 0, count: [before, objects, 0] }
}

/// A job that has begun.
pub struct Asked(Way);

/// The calculator's thread, before X4's job (the obstacles are in their order).
pub fn ask(request: Address) -> Asked {
    Asked(asked_with(request, gate::tick(), c_api::identity_key))
}

/// The calculator's thread, after it.
pub fn note(asked: Asked, request: Address) {
    let Asked(mut job) = asked;
    (job.count[2], job.way) = points(request);
    let seed = mix(job.tick, job.owner);
    for (sum, part) in SUMS.iter().zip([job.asked, job.around, job.way]) {
        sum.fetch_add(mix(seed, part), Ordering::SeqCst);
    }
    let n = JOBS.fetch_add(1, Ordering::SeqCst);
    LAST.set_at(n as usize % KEPT, job);
}

/// The install: from here on two clients count the same.
pub fn clear() {
    JOBS.store(0, Ordering::SeqCst);
    for sum in &SUMS {
        sum.store(0, Ordering::SeqCst);
    }
    LAST.fill(Way::default());
}

/// ` ways=jobs:asked:around:way last=step:ship:points>points/obstacles:asked:around:way,...`, by step and ship.
pub fn write(row: &mut Row<'_>) {
    row.key("ways");
    row.append_u64(JOBS.load(Ordering::SeqCst));
    for sum in &SUMS {
        row.append_text(":").append_hex_u64(sum.load(Ordering::SeqCst));
    }
    let mut last = LAST.load();
    last.sort_unstable();
    row.key("last");
    let mut between = "";
    for job in last.iter().filter(|job| **job != Way::default()) {
        row.append_text(between)
            .append_u64(job.tick)
            .append_text(":")
            .append_hex_u64(job.owner)
            .append_text(":");
        row.append_uint(job.count[0]).append_text(">").append_uint(job.count[2]).append_text("/");
        row.append_uint(job.count[1]);
        for part in [job.asked, job.around, job.way] {
            row.append_text(":").append_hex(part as u32);
        }
        between = ",";
    }
    if between.is_empty() {
        row.append_text("-");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request, its two points and two obstacles in our own memory; `turn` changes a point, `swap` the obstacles' order.
    fn job(turn: u32, swap: bool, junk: u32) -> Way {
        let mut ship = [0u64; 32];
        let mut rock = [0u64; 32];
        ship[component::RUNTIME_ID.offset / 8] = 7;
        rock[component::RUNTIME_ID.offset / 8] = 9;
        let at = |words: &[u64]| words.as_ptr() as usize as u64;
        let mut vector = [at(&ship), at(&rock)];
        if swap {
            vector.swap(0, 1);
        }
        let ends = [at(&vector), at(&vector) + 16];
        let (mut head, mut one, mut two) = ([0u64; 10], [0u64; 10], [0u64; 10]);
        head[0] = at(&one);
        one[0] = at(&two);
        two[0] = at(&head);
        one[2] = u64::from(turn);
        one[3] = u64::from(junk) << 32;
        let mut request = [0u64; 24];
        request[spline_request::proposed::POINTS / 8] = at(&head);
        request[spline_request::proposed::OBSTACLES / 8] = at(&ends);
        request[spline_request::proposed::OWNER / 8] = 5;
        let request = Address::new(at(&request) as usize);
        let mut way = asked_with(request, 3, |id| (id * 16, 0));
        (way.count[2], way.way) = points(request);
        way
    }

    /// Each part answers for its own things, and the fourth float of a row for none.
    #[test]
    fn a_part_answers_for_its_own() {
        let plain = job(1, false, 0);
        assert_eq!((plain.tick, plain.owner, plain.count), (3, 80, [2, 2, 2]));
        assert_eq!(job(1, false, 77), plain);
        let turned = job(2, false, 0);
        assert!(turned.asked != plain.asked && turned.way != plain.way && turned.around == plain.around);
        let swapped = job(1, true, 0);
        assert!(swapped.around != plain.around && (swapped.asked, swapped.way) == (plain.asked, plain.way));
    }

    /// The order in which ships ask is no difference, a thing that a job read is one.
    #[test]
    fn the_sums_do_not_know_the_order() {
        let sums = |jobs: &[(u64, u64)]| {
            jobs.iter().fold(0u64, |s, &(ship, way)| s.wrapping_add(mix(mix(3, ship), way)))
        };
        assert_eq!(sums(&[(5, 1), (6, 2)]), sums(&[(6, 2), (5, 1)]));
        assert_ne!(sums(&[(5, 1), (6, 2)]), sums(&[(5, 2), (6, 1)]));
    }

    /// A request without anything reads as nothing.
    #[test]
    fn an_empty_request_is_nothing() {
        let empty = [0u64; 24];
        let way = asked_with(Address::new(empty.as_ptr() as usize), 0, |_| (0, 2));
        assert_eq!((way.owner, way.around, way.count), (0, 0, [0; 3]));
    }
}
