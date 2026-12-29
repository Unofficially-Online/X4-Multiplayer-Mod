//! Steps that stood for the route calculator: when the gate waited over 100 ms for it, the log says which ships asked,
//! for how many ways, and what the longest took. Reads only: nothing in the world hangs on it.
//!
//! The calculator notes each job while the gate's thread waits for it (`queue_apply`), and a wait that was long stays
//! until the next row has said it: ROUTE_WAIT, every 240 steps (`gate.created_identities_status(5)`). The times and
//! the questions without an octree are a PC's own, all other numbers the same on every client.
use x4::data::spline_request;
use x4::lua::Lua;
use x4::{Address, AtomicI64, AtomicU64, Cell, Ordering, Row, gate};

use crate::determinism::navigation::nav_search;

use super::c_api;
use super::state::STATE;

/// A wait of so many microseconds is a long one.
const LONG_US: i64 = 100_000;
/// The jobs a wait names, the longest first.
const NAMED: usize = 8;
/// The long waits kept between two rows.
const KEPT: usize = 4;
/// The ships told apart in one wait.
const SHIPS: usize = 64;
/// Room for the row.
const STATUS_BYTES: usize = 4096;

/// The request's points: the head node of a list (0xeb55a0 makes it with the first and the last one).
const POINTS: usize = 0x00;
/// How many points.
const POINT_COUNT: usize = 0x08;
/// The runtime ID of the ship that asked (0xec0cb0 leaves it out of the obstacles).
const OWNER: usize = 0x20;
/// A node's neighbour before it; the one behind it stands at 0.
const NODE_BEFORE: usize = 0x08;
/// A node's place, three floats.
const NODE_PLACE: usize = 0x10;

/// What a job used: searches of X4's nav graph, their nodes, those that ran into the limit; questions for an octree
/// that X4 has and that is not shown yet, because not every client has it (`nav_octree`).
type Counts = [i64; 4];

/// One job of the calculator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Job {
    /// What it took.
    us: i64,
    /// The ship's portable key; 0: a way to a dock, whose job does not name its ship.
    ship: u64,
    /// The portable key of the object it asked about; 0: none.
    goal: u64,
    /// Its first and its last point, as one number: the same ask gives the same one.
    ask: u32,
    /// Points before and after.
    points: [u32; 2],
    /// Obstacles.
    around: u32,
    /// What it used.
    counts: Counts,
}

impl Job {
    /// Nothing.
    const NONE: Job =
        Job { us: -1, ship: 0, goal: 0, ask: 0, points: [0; 2], around: 0, counts: [0; 4] };
}

/// One wait of the gate's thread.
#[derive(Clone, Copy)]
struct Wait {
    /// The step.
    tick: u64,
    /// Where in it: 0 before the pathing pass, 1 behind it.
    point: u32,
    /// How long.
    us: i64,
    /// Ways of ships, ways to a dock.
    jobs: [u32; 2],
    /// Different ships, up to `SHIPS`.
    ships: usize,
    /// Their keys.
    keys: [u64; SHIPS],
    /// The longest jobs, the longest first.
    longest: [Job; NAMED],
}

impl Wait {
    /// Nothing asked yet.
    const NONE: Wait = Wait {
        tick: 0,
        point: 0,
        us: 0,
        jobs: [0; 2],
        ships: 0,
        keys: [0; SHIPS],
        longest: [Job::NONE; NAMED],
    };

    /// One job more.
    fn add(&mut self, job: Job) {
        self.jobs[usize::from(job.ship == 0)] += 1;
        if job.ship != 0 && self.ships < SHIPS && !self.keys[..self.ships].contains(&job.ship) {
            self.keys[self.ships] = job.ship;
            self.ships += 1;
        }
        if let Some(at) = self.longest.iter().position(|kept| job.us > kept.us) {
            self.longest[at..].rotate_right(1);
            self.longest[at] = job;
        }
    }

    /// `step:point:us:ways+docks:ships`, then `/ship>goal:us:ask:points>points:obstacles:` and the `Counts` a job.
    fn write(&self, row: &mut Row<'_>) {
        row.append_u64(self.tick).append_text(":").append_uint(self.point).append_text(":");
        row.append_i64(self.us).append_text(":").append_uint(self.jobs[0]).append_text("+");
        row.append_uint(self.jobs[1]).append_text(":").append_uint(self.ships as u32);
        for job in self.longest.iter().filter(|job| job.us >= 0) {
            row.append_text("/").append_hex_u64(job.ship).append_text(">").append_hex_u64(job.goal);
            row.append_text(":").append_i64(job.us).append_text(":").append_hex(job.ask).append_text(":");
            row.append_uint(job.points[0]).append_text(">").append_uint(job.points[1]).append_text(":");
            row.append_uint(job.around);
            for count in job.counts {
                row.append_text(":").append_i64(count);
            }
        }
    }
}

/// The wait under way: the gate's thread clears it before it lets the calculator run and reads it once that is through.
static NOW: Cell<Wait> = Cell::new(Wait::NONE);
/// The last long ones (the gate's thread).
static LAST: Cell<[Wait; KEPT]> = Cell::new([Wait::NONE; KEPT]);
/// Long waits since the arming.
static LONG: AtomicU64 = AtomicU64::new(0);
/// Those a row has said, or that were gone before one could.
static SAID: AtomicU64 = AtomicU64::new(0);
/// All waits' microseconds since the arming.
static WAITED_US: AtomicI64 = AtomicI64::new(0);

/// Four bytes more in a number.
fn mix(hash: u32, word: u32) -> u32 {
    (hash ^ word).wrapping_mul(0x0100_0193).rotate_left(13)
}

/// The first and the last point of the list at `head`, as one number.
fn ends(head: Address) -> u32 {
    [0, NODE_BEFORE].iter().fold(0, |hash, &side| {
        let node = head.offset(side).read::<Address>().filter(|node| !node.is_null());
        let place = node.and_then(|node| node.offset(NODE_PLACE).read::<[u32; 3]>()).unwrap_or_default();
        place.iter().fold(hash, |hash, &word| mix(hash, word))
    })
}

/// How many points `request` has.
fn count_points(request: Address) -> u32 {
    request.offset(POINT_COUNT).read::<u64>().unwrap_or(0) as u32
}

/// What `request` asks; `key` gives a runtime ID's portable key.
fn look(request: Address, key: impl Fn(u64) -> u64) -> Job {
    let number = |at: usize| request.offset(at).read::<u64>().filter(|&id| id != 0).map_or(0, &key);
    let list = |at: usize| request.offset(at).read::<Address>().filter(|list| !list.is_null());
    let obstacles = list(spline_request::proposed::OBSTACLES).and_then(|v| v.read::<[usize; 2]>());
    Job {
        ship: number(OWNER),
        goal: number(spline_request::proposed::RUNTIME_ID),
        ask: list(POINTS).map_or(0, ends),
        points: [count_points(request), 0],
        around: obstacles.map_or(0, |[first, end]| (end.saturating_sub(first) / size_of::<usize>()) as u32),
        ..Job::NONE
    }
}

/// The counts now; the gate's thread waits, and nobody else searches.
fn counts() -> Counts {
    let [searches, nodes, cut] = nav_search::counts();
    [searches, nodes, cut, c_api::octree_hides() as i64]
}

/// From `before` to `after`.
fn between(before: Counts, after: Counts) -> Counts {
    core::array::from_fn(|i| after[i] - before[i])
}

/// One job more in the wait under way (the calculator's thread, the gate's waits for it).
fn note(job: Job) {
    let mut wait = NOW.get();
    wait.add(job);
    NOW.set(wait);
}

/// The calculator begins a ship's way (its thread, the phase open, the obstacles in their order).
pub fn begins(request: Address) -> Job {
    Job { counts: counts(), ..look(request, |id| c_api::identity_key(id).0) }
}

/// It is through with it after `us`.
pub fn ends_way(asked: Job, request: Address, us: i64) {
    let points = [asked.points[0], count_points(request)];
    let counts = between(asked.counts, counts());
    note(Job { us, points, counts, ..asked });
}

/// The calculator begins a way to a dock.
pub fn begins_dock() -> Job {
    Job { counts: counts(), ..Job::NONE }
}

/// It is through with it after `us`.
pub fn ends_dock(asked: Job, us: i64) {
    let counts = between(asked.counts, counts());
    note(Job { us, counts, ..asked });
}

/// The gate's thread, before it lets the calculator run.
pub fn opens() {
    NOW.set(Wait::NONE);
}

/// Behind the wait at `point`, `us` long: the calculator is through and held again.
pub fn closes(point: u32, us: i64) {
    WAITED_US.fetch_add(us, Ordering::SeqCst);
    if us >= LONG_US {
        let n = LONG.fetch_add(1, Ordering::SeqCst);
        LAST.set_at(n as usize % KEPT, Wait { tick: gate::tick(), point, us, ..NOW.get() });
    }
}

/// The arming: the counts begin at 0.
pub fn forget() {
    for count in [&LONG, &SAID] {
        count.store(0, Ordering::SeqCst);
    }
    WAITED_US.store(0, Ordering::SeqCst);
}

/// `rw_waits` waits with work, `rw_us` their sum; `rw_long` those over 100 ms, `rw_new` the ones no row has said yet.
fn write(row: &mut Row<'_>) {
    row.i64("rw_waits", STATE.phase.drains.load(Ordering::SeqCst));
    row.i64("rw_us", WAITED_US.load(Ordering::SeqCst));
    let long = LONG.load(Ordering::SeqCst);
    let said = SAID.swap(long, Ordering::SeqCst);
    row.u64("rw_long", long);
    row.key("rw_new");
    let first = said.max(long.saturating_sub(KEPT as u64));
    if first >= long {
        row.append_text("-");
    }
    for n in first..long {
        row.append_text(if n == first { "" } else { "," });
        LAST.at(n as usize % KEPT).write(row);
    }
}

/// `gate.created_identities_status(5)`: the ROUTE_WAIT row (the gate's thread; nil on another one).
pub(crate) fn lua_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    lua.push_status_row(c"route_wait_status", &mut out, |row| {
        if !gate::accept_frame_thread() {
            return 0;
        }
        write(row);
        row.end()
    });
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A way of `ship` that took `us`.
    fn way(ship: u64, us: i64) -> Job {
        Job { us, ship, ..Job::NONE }
    }

    /// The longest come first, the ninth falls out, and every one counts.
    #[test]
    fn a_wait_names_its_longest_jobs() {
        let mut wait = Wait::NONE;
        for (ship, us) in [(1, 5), (2, 50), (1, 7), (3, 1), (0, 9), (4, 2), (5, 3), (6, 4), (7, 6), (8, 0)] {
            wait.add(way(ship, us));
        }
        assert_eq!(wait.longest.map(|job| job.us), [50, 9, 7, 6, 5, 4, 3, 2]);
        assert_eq!((wait.jobs, wait.ships), ([9, 1], 8));
        for ship in 100..200 {
            wait.add(way(ship, 0));
        }
        assert_eq!((wait.jobs[0], wait.ships), (109, SHIPS));
    }

    /// A request in our own memory: its ship, its goal, its two ends and its obstacles; `turn` moves the last point.
    fn asked(turn: u32) -> Job {
        let at = |words: &[u64]| words.as_ptr() as u64;
        let (mut head, mut one, mut two) = ([0u64; 4], [0u64; 4], [0u64; 4]);
        head[0] = at(&one);
        head[1] = at(&two);
        one[2] = 3;
        two[2] = u64::from(turn);
        let ends = [0x1000u64, 0x1000 + 5 * 8];
        let mut request = [0u64; 24];
        request[POINTS / 8] = at(&head);
        request[POINT_COUNT / 8] = 2;
        request[spline_request::proposed::OBSTACLES / 8] = at(&ends);
        request[OWNER / 8] = 7;
        request[spline_request::proposed::RUNTIME_ID / 8] = 9;
        look(Address::new(at(&request) as usize), |id| id * 16)
    }

    /// Who asks for what, and the same ask gives the same number.
    #[test]
    fn a_request_says_who_asks() {
        let job = asked(1);
        assert_eq!((job.ship, job.goal, job.points, job.around), (112, 144, [2, 0], 5));
        assert_eq!(asked(1), job);
        assert_ne!(asked(2).ask, job.ask);
        let empty = [0u64; 24];
        let nothing = look(Address::new(empty.as_ptr() as usize), |_| 1);
        assert_eq!(nothing, Job::NONE);
    }

    /// A job's row, and its searches are its own.
    #[test]
    fn a_wait_says_itself() {
        let mut wait = Wait { tick: 4779, point: 1, us: 300_000, ..Wait::NONE };
        let counts = between([4, 100, 1, 8], [7, 20_100, 3, 25]);
        wait.add(Job { ask: 0xab, points: [2, 9], around: 97, goal: 0x20, counts, ..way(0x10, 200_000) });
        let mut out = [0u8; 256];
        let n = {
            let mut row = Row::begin(&mut out);
            wait.write(&mut row);
            row.end()
        };
        let text = core::str::from_utf8(&out[..n as usize]).unwrap_or("");
        assert_eq!(text.trim(), "4779:1:300000:1+0:1/10>20:200000:ab:2>9:97:3:20000:2:17");
    }
}
