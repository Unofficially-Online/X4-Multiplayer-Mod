//! WHO STANDS SOMEWHERE STANDS THERE FOR X4'S CROWD, TOO, ON EVERY PC. X4 lets the people of a station or a ship walk by a crowd
//! of its rooms (Detour): everybody near a player is an agent of it, and an agent has a place of its own. Whoever stands is
//! passed by others, and the crowd pushes the agents apart: the agent stands aside then, while the person X4 shows stays where
//! they are. With the next walk X4 keeps the agent it has (READING: 0x55e0a0 makes a new one only where the old one is on no
//! floor, and 0x571450 leaves its place alone) and the person sets off from there.
//! In a sector with an owner people walk on the owner's PC alone, and on another PC a crowd has nobody or others. When the
//! sector is everybody's again each person was laid where they were told to stand (`clips`), but not their agent.
//! MEASURED (s1-0550h-27-meet): 98fcb opened in 2,495. A guard sets off in 3,857 on both PCs, stride for stride the same to
//! 4,157, and is there in 4,171 on PC 1 and in 4,166 on PC 2; in 4,221 the shared numbers were unlike. INFERENCE: these agents.
//!
//! So whoever stands, on every PC in the same step, leaves the crowd and comes into it anew where they stand, by X4's own two
//! calls and in the order of their keys, and each room's crowd counts its time from then on:
//! - in the step a sector opens, behind `clips`, so that nobody sets off from another place in that step;
//! - in the step behind it, when X4 has looked who is near a player (`just_open`): from then on everybody has the same agents;
//! - and when somebody is let go who went on by one PC's word (`underway`), whether they walked or only stood: those are left
//!   alone until then, and who walked pushed others aside.
//! MEASURED (tales62, 0562): all nine held of player 1's ship stood when 98fcb opened in 2,448, so both looks of the opening left
//! them alone, and only the end of a WAY had this done: nobody came into the crowd anew. The agent of 92ddd was 247 mm away from
//! them on PC 2 alone, 600 steps behind the opening, too; 92dce, who walks on that bridge, was at the end of the way in 4,061 on
//! PC 2 and in 4,065 on PC 1, and in 4,116 the shared numbers were unlike. doors140-0562, the same scene and the same 247 mm: there
//! one of the nine walked, all came in anew at the end of that way, and the game stayed in step. That 92dce goes round 92ddd
//! otherwise is INFERENCE.
//! Nobody who walks is touched, and nobody is moved: the crowd is no part of what is seen of those who stand.
//! WHO STANDS IN A CROWD'S ROOMS WITHOUT AN AGENT GETS ONE FIRST. X4 lets the people of a room, a cockpit or a dock in when the
//! plan of its floor is laid, but where that plan is a plain module's, with the rooms in it, it asks nobody (READING: 0x773970 goes
//! through the room's own people, and a connection module has nothing there): they come in when they first turn or walk, and on
//! the owner's PC alone somebody had. MEASURED (gate57b-crowd, 0557b): two people on the observation deck of a station, 80008e1b..
//! and 80008e91.., stood in the crowd of PC 1, whose sector it had been, and were in none on PC 2, whose plan of that floor was
//! laid 66 steps before the opening; at every later count, to the end.
//! Not covered: the place in the list of agents of those who walk, which X4 goes by where two have waited equally long. A
//! player on foot, whose agent is each player's own. And a floor whose plan is laid before the opening on one PC and behind it on
//! another.
//!
//! In `PERF_NEWEST`. The same on every PC: `sown_cg_times` so many times all of a sector were taken, `sown_cg_people` who came
//! into a crowd anew when X4 had looked, `sown_cg_sum` made of who and where. Above 0 and alike they say that this stands. When
//! they are unlike the log of a test says who it was: the line `C` has each of them with four hex digits of who, where and when.
//! MEASURED (gate53-a4 and three more, 0553): two people fewer on player 2's PC when somebody's way had ended. Each PC's own:
//! `sown_cg_apart` agents that stood a centimetre or more away from their person: above 0 on one PC says that this was needed;
//! `sown_cg_stood`, the same on every PC: those let go who had only stood, above 0 says that they are not forgotten any more.
//! `sown_cg_let_in`, each PC's own again: those who stood without an agent and got one: unlike says that this was needed;
//! `sown_cg_refused` those X4 had none for all the same;
//! `sown_cg_most` the most of it, in millimetres; `sown_cg_walkers` those who walked and were left alone; `sown_cg_failed` those
//! X4 took no more, goal 0; `sown_cg_full` there was no room, must be 0; `sown_cg_us` the longest time one sector took.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{crowd, crowd_agent, entity, map_node, nav_helper, nav_mesh_cache};
use x4::math::sqrtf;
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, mem, os, registry};

use super::events::count;
use super::pieces::us_since;
use super::{
    Decides, ahead, asks, attention, built, clips, decides, just_open, leave, local, persons, underway,
};

/// X4 takes a person out of the crowd of a room: the person, the room, whether out of the crowd's list, too, and two words about
/// the walk they are on.
type TakesFn = extern "C" fn(Address, Address, u8, u8, u8);
/// X4 lets a person into the crowd of the room they are in, where they are; whether they are to walk.
type AddsFn = extern "C" fn(Address, u8);

/// Where these stand (9.00): a person leaves,
const TAKES: u32 = entity::proposed::function::REMOVE_CROWD_AGENT.rva;
/// and comes.
const ADDS: u32 = entity::proposed::function::ADD_CROWD_AGENT.rva;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 2] = [
    (TAKES, c"011ec1255b72a7c9440b3c01c84e32f75eea1d19b5d8e0cf94518b991d1168fe"),
    (ADDS, c"fc9800b666e8e0fe5072b994173a6edaf636184db43c3a9519ded43c7f93e2f0"),
];

/// Rooms with a crowd at most, in all of the universe,
const ROOMS: usize = 1 << 13;
/// people who stand in one of them,
const PEOPLE: usize = 1 << 10;
/// how deep X4's map of these rooms is,
const DEPTH: usize = 128;
/// how many agents a crowd has room for at most,
const AGENTS: i32 = 1 << 14;
/// and how deep below the thing whose floor it is a room is: a room of a module, or one in that.
const DEEP: u32 = 4;
/// The letter of the line for a test's log.
const LETTER: u8 = b'C';
/// So far from their person an agent counts as elsewhere, in metres.
const APART: f32 = 0.01;

/// Somebody who stands: the key, the runtime ID, where their agent was.
type Stander = (u64, u64, [f32; 3]);

/// The rooms with a crowd: the runtime ID, and what X4 keeps of the crowd.
static LIST: [Cell<(u64, u64)>; ROOMS] = [const { Cell::new((0, 0)) }; ROOMS];
/// Who stands in the one that is gone through.
static STAND: [Cell<Stander>; PEOPLE] = [const { Cell::new((0, 0, [0.0; 3])) }; PEOPLE];

/// See the counters above.
static ALL: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static CAME: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static MOST: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static WALKERS: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static LET_IN: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static FAILED: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static FULL: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static LONGEST_US: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static STOOD: AtomicU64 = AtomicU64::new(0);
/// The sector in which the last one was let go in this step; 0: none, or it has been gone through.
static BEHIND: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let of_agents = [&ALL, &CAME, &SUM, &ELSEWHERE, &MOST, &WALKERS, &LET_IN, &REFUSED, &FAILED, &FULL];
    of_agents.into_iter().chain([&LONGEST_US, &STOOD, &BEHIND]).for_each(|own| own.store(0, Relaxed));
}

/// X4's functions are the known ones.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// X4's function at the 9.00 address `rva`.
fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("agents: one of X4's functions")
}

/// Every PC in the same step, in a sector that is everybody's: whoever stands in the sector `sector` comes into the crowd anew.
/// `is_told`: X4 has looked since it opened, so these are the same people on every PC, and they are counted.
pub(super) fn evens(sector: u64, is_told: bool) {
    let Some(now) = ahead::now() else { return };
    let from = os::performance_counter();
    count(&ALL);
    let all = rooms();
    let there = || {
        LIST[..all].iter().map(Cell::get).filter_map(|(room, helper)| {
            let own = registry::find(room).map(Address::of)?;
            (local::sector_key(own.value()) == sector).then(|| (own, Address::new(helper as usize)))
        })
    };
    there().for_each(|(room, _)| lets_in(room)); // all of them first: X4 may let somebody into another room than theirs
    there().for_each(|(room, helper)| even(room, helper, now, is_told));
    LONGEST_US.fetch_max(us_since(from), Relaxed);
}

/// Every PC in the same step: the person `runtime`, who went on by one PC's word, was let go; `has_stood`: they only stood in that
/// time. Their sector is gone through behind the last one of it (`all_let_go`), once for all who are let go together.
pub(super) fn lets_go(runtime: u64, has_stood: bool) {
    STOOD.fetch_add(has_stood.into(), Relaxed);
    let sector = registry::find(runtime).map_or(0, |own| local::sector_key(Address::of(own).value()));
    if sector != 0 && sector != BEHIND.load(Relaxed) {
        all_let_go();
        BEHIND.store(sector, Relaxed);
    }
}

/// Every PC in the same step: nobody else is let go now, or somebody in another sector.
pub(super) fn all_let_go() {
    let sector = BEHIND.swap(0, Relaxed);
    if sector != 0 && decides(sector) == Decides::Everyone {
        evens(sector, !just_open::is_unseen(sector));
    }
}

/// Those let go so far who had only stood.
pub(super) fn stood() -> u64 {
    STOOD.load(Relaxed)
}

/// The runtime IDs of the interiors X4 has a plan people walk by for on this PC.
pub(super) fn floors() -> impl Iterator<Item = u64> {
    LIST[..rooms()].iter().map(|own| own.get().0)
}

/// X4's rooms with a crowd, into `LIST`: how many.
fn rooms() -> usize {
    let cache = image::address(nav_mesh_cache::global::INSTANCE.rva).load_plain::<Address>();
    if cache.is_null() {
        return 0;
    }
    let mut used = 0;
    let has_room = X4Lock::at(cache.offset(nav_mesh_cache::HELPERS_LOCK)).plain(|| {
        each(cache.offset(nav_mesh_cache::HELPERS), |room, helper| {
            let place = LIST.get(used).filter(|_| !helper.is_null());
            if let Some(place) = place {
                place.set((room, helper.value() as u64));
            }
            used += usize::from(place.is_some());
            helper.is_null() || place.is_some()
        })
    });
    FULL.fetch_add((!has_room).into(), Relaxed);
    used
}

/// `gets` has each key of X4's map with this `head`, in their order, and what stands there, as long as it says so. False: it
/// said no, or the map is deeper than can be.
pub(super) fn each(head: Address, mut gets: impl FnMut(u64, Address) -> bool) -> bool {
    use map_node::proposed::{KEY, LEFT, NAV_MESH_CACHE_NODE_HELPER, RIGHT};
    let mut above = [Address::NULL; DEPTH];
    let (mut depth, mut node) = (0, head.offset(LEFT).load_plain::<Address>());
    while depth > 0 || !node.is_null() {
        if !node.is_null() {
            let Some(place) = above.get_mut(depth) else { return false };
            *place = node;
            depth += 1;
            node = node.offset(LEFT).load_plain::<Address>();
            continue;
        }
        depth -= 1;
        let own = above[depth];
        let helper = own.offset(NAV_MESH_CACHE_NODE_HELPER).load_plain::<Address>();
        if !gets(own.offset(KEY).load_plain::<u64>(), helper) {
            return false;
        }
        node = own.offset(RIGHT).load_plain::<Address>();
    }
    true
}

/// The agents of the crowd of `helper`; none: it has no crowd.
pub(super) fn agents(helper: Address) -> impl Iterator<Item = (i32, Address)> {
    let crowd = helper.offset(nav_helper::proposed::CROWD).load_plain::<Address>();
    let first = if crowd.is_null() {
        Address::NULL
    } else {
        crowd.offset(crowd::proposed::AGENTS).load_plain::<Address>()
    };
    let all =
        if first.is_null() { 0 } else { crowd.offset(crowd::proposed::AGENT_COUNT).load_plain::<i32>() };
    let of = move |index: i32| first.offset(index as usize * crowd_agent::proposed::SIZE as usize);
    (0..all.min(AGENTS))
        .map(move |index| (index, of(index)))
        .filter(|own| own.1.offset(crowd_agent::proposed::ACTIVE).load_plain::<u8>() != 0)
}

/// Whose the agent at `agent` is: a runtime ID.
fn whose(agent: Address) -> u64 {
    agent.offset(crowd_agent::proposed::USER_DATA).load_plain::<u64>()
}

/// Where the agent at `agent` is, in its room.
fn place(agent: Address) -> [f32; 3] {
    agent.offset(crowd_agent::proposed::POSITION).load_plain::<[f32; 3]>()
}

/// How far these two places are from each other on the floor: the crowd has its agents at the height of the floor's plan.
pub(super) fn way([x, _, z]: [f32; 3], [to_x, _, to_z]: [f32; 3]) -> f32 {
    let (x, z) = (to_x - x, to_z - z);
    sqrtf(x * x + z * z)
}

/// The live `person` walks, or goes on by one PC's word: the crowd's cure leaves them alone.
fn is_on_the_way(person: Address, runtime: u64) -> bool {
    clips::has_way(person) || !persons::is_still(person) || underway::held(runtime).is_some()
}

/// Somebody has no agent, by X4's number `index` of it, and X4 has agents for those who are as near to a player as `level`.
pub(super) fn is_without(index: i32, level: i32) -> bool {
    index < 0 && level >= attention::NEARBY
}

/// See the head: whoever stands on the floor of `room`, in it or in the rooms in that, comes into the crowd if they are in none.
/// Not who is in a ship that lies there: its rooms have floors of their own.
fn lets_in(room: Address) {
    in_one(room);
    attention::near_rooms(room, DEEP, false, &mut |own, _| in_one(own));
}

/// See `lets_in`: those in `room` itself.
fn in_one(room: Address) {
    let index = |person: Address| person.offset(entity::CROWD_AGENT_INDEX).load_plain::<i32>();
    for person in built::children(room).filter(|&own| persons::is_person(own)) {
        let runtime = attention::runtime_of(person);
        if !is_without(index(person), attention::here(person)) || is_on_the_way(person, runtime) {
            continue;
        }
        function::<AddsFn>(ADDS)(person, 0);
        count(if index(person) < 0 { &REFUSED } else { &LET_IN });
    }
}

/// See `evens`: those who stand in the room `room` with the crowd of `helper`.
fn even(room: Address, helper: Address, now: f64, is_told: bool) {
    let mut used = 0;
    for (index, agent) in agents(helper) {
        let runtime = whose(agent);
        let Some(person) = registry::find(runtime).map(Address::of).filter(|&own| persons::is_person(own))
        else {
            continue; // a player
        };
        if person.offset(entity::CROWD_AGENT_INDEX).load_plain::<i32>() != index {
            continue;
        }
        if is_on_the_way(person, runtime) {
            count(&WALKERS);
            continue;
        }
        let Some(own) = STAND.get(used) else {
            count(&FULL);
            break;
        };
        own.set((leave::key_by_all(runtime).unwrap_or(0), runtime, place(agent)));
        used += 1;
    }
    if used == 0 {
        return;
    }
    let all = slice_mut(STAND[..used].as_ptr().cast::<Stander>().cast_mut(), used);
    all.sort_unstable_by_key(|own| (own.0, own.1));
    let people = || STAND[..used].iter().map(Cell::get);
    let person_of = |runtime| registry::find(runtime).map(Address::of);
    people()
        .filter_map(|own| person_of(own.1))
        .for_each(|own| function::<TakesFn>(TAKES)(own, room, 1, 0, 0));
    X4Lock::at(helper.offset(nav_helper::proposed::LOCK))
        .plain(|| helper.offset(nav_helper::proposed::TIME).store_plain::<f64>(now));
    for (key, runtime, before) in people() {
        let Some(person) = person_of(runtime) else { continue };
        function::<AddsFn>(ADDS)(person, 0);
        let index = person.offset(entity::CROWD_AGENT_INDEX).load_plain::<i32>();
        // X4 may let them into another room: here that number is somebody else's then
        let is_theirs = |own: &(i32, Address)| own.0 == index && whose(own.1) == runtime;
        let Some((_, agent)) = agents(helper).find(is_theirs) else {
            count(&FAILED);
            continue;
        };
        let after = place(agent);
        let way = way(before, after);
        ELSEWHERE.fetch_add((way >= APART).into(), Relaxed);
        MOST.fetch_max((way * 1000.0) as u64, Relaxed);
        if is_told && key != 0 {
            let mark = mark(gate::tick(), key, after);
            count(&CAME);
            SUM.fetch_add(mark, Relaxed);
            if asks::wanted() {
                asks::listed(LETTER, key, mark as u16);
            }
        }
    }
}

/// One number of the person with the key `key`, whose agent is at `place` in the step `tick`.
pub(super) fn mark(tick: u64, key: u64, place: [f32; 3]) -> u64 {
    place.iter().fold(lockstep::mix(key ^ tick), |all, own| lockstep::mix(all ^ u64::from(own.to_bits())))
}

/// Its part of the `PERF_YOUNG` row. The first three and `sown_cg_stood` are the same on every PC.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_cg_times", ALL.load(Relaxed));
    row.u64("sown_cg_people", CAME.load(Relaxed));
    row.hex_u64("sown_cg_sum", SUM.load(Relaxed));
    row.u64("sown_cg_apart", ELSEWHERE.load(Relaxed));
    row.u64("sown_cg_most", MOST.load(Relaxed));
    row.u64("sown_cg_walkers", WALKERS.load(Relaxed));
    row.u64("sown_cg_let_in", LET_IN.load(Relaxed)).u64("sown_cg_refused", REFUSED.load(Relaxed));
    row.u64("sown_cg_failed", FAILED.load(Relaxed));
    row.u64("sown_cg_full", FULL.load(Relaxed));
    row.u64("sown_cg_us", LONGEST_US.load(Relaxed)).u64("sown_cg_stood", stood());
}
