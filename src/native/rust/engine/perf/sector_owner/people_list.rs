//! WHERE EVERYBODY IN A SECTOR THAT OPENS IS, AND WHERE THEY ARE GOING, for a test's log.
//! The look before an opening (`equal`) has numbers for every ship and all that hangs on it. Of all else it sees only that it is
//! there, and of the people near a player it leaves out where they stand. So somebody could begin the common work of a sector
//! somewhere else on one PC, or on another way, and nothing said so. MEASURED (s1-0550h-27-meet): a sector opened in 2,495; a guard
//! in it set off in 3,857 on both PCs, was there in 4,166 on one and in 4,171 on the other, and in 4,221 the shared numbers were
//! unlike. Not one number of ours had been.
//! So every PC writes all people of such a sector down, in the same steps (`LOOKS`): the one it opens in, the one behind it, in
//! which X4 has looked who is near and has given out bodies and places in the crowds, and one much later, for what goes apart by
//! and by. A reader lays the rows of two PCs side by side (rigs/share/sweep/people.py): who is on one PC alone, and who is
//! elsewhere, in something else, on another way or in another place in X4's crowd.
//! THE ROW `SECTOR_OWNER_PEOPLE`: the sector, how many steps ago it opened, how many people there are (`all`), how many of these
//! go on by one PC's word (`held`, `underway`), who has no name the others know (`nameless`), for whom there was no room (`full`),
//! one number of all but the held (`sum`), and the time it took; in the step of the opening also what hangs on what in it, but for
//! the held: the ships and all else in space (`space`), the ships in docks (`docks`), the people in rooms (`rooms`); see `kids`.
//! A second row about the same people has `from` in place of all that. Then the people, by their keys:
//!   ` key/place.turn` for somebody without a body, a way and a place in a crowd;
//!   ` *key:in/place.turn/state/way/crowd.apart.how` for all others. `in` is what they are in; `state` are the marks of `persons` in
//!   hex, and `HELD`; `way` is made of what it ends in and where there; `crowd` of the place X4's crowd has for them, `apart` is how
//!   far that is from where they stand, in millimetres; `how` of how fast and how wide they are there. A `-`: there is none.
//! Each PC's own by its nature: all about who is held, and how somebody is turned who leans (`clips`). In the step of the opening also
//! `state` and `crowd`: X4 has not looked yet. `place`, `in` and `way` of all others are the same on every PC, and so is `sum`.
//! `sown_pe_looks`, `sown_pe_people` and `sown_pe_sum` are made of these looks: the same on every PC whose log is full.
//! Rows with `looks` in place of `age` and `from` are about the sector's radars, see `first_looks`; with `ways`, about ships that come
//! off its highways, see `way_out`; with `crosses`, about a ship that leaves a sector with an owner, see `who_crosses`.
//! It only reads, and only when the log is full (X4LS_LOG_ROWS): otherwise nobody asks for the row, and nothing is gone through.
//! Not covered: a sector that opens in a hurry, for a save; a player; and what goes apart between two looks.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{crowd, crowd_agent, entity, nav_helper};
use x4::math::sqrtf;
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, lockstep, os};

use super::events::count;
use super::persons::{self, Person};
use super::struck::Told;
use super::{
    Decides, attention, clips, decides, first_looks, kids, leave, near_words, pieces, pilot, underway,
    way_out, who_crosses,
};

/// So many steps behind an opening everybody is written down.
const LOOKS: [u64; 3] = [0, 1, 600];
/// Openings kept in mind, the last ones: those of as many steps as the last of `LOOKS`.
const OPENINGS: usize = 1 << 8;
/// People in one sector, at most: X4's busy save has some 200 in each.
const MOST: usize = 1 << 12;
/// So deep below a sector X4 has people: in a room of a ship in a dock of a station in a zone, and some more.
const DEPTH: usize = 16;
/// Letters of a row, at most: X4's log cuts a line at 8,191,
const ROW: usize = 8000;
/// and one person needs so many of them, at most.
const LINE: usize = 112;
/// Agents in one crowd, at most.
const AGENTS: i32 = 1 << 14;
/// A mark beside those of `persons`: they go on by one PC's word.
pub(super) const HELD: u32 = 0x20;

/// Somebody's place in X4's crowd.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Agent {
    /// One number for that place,
    pub(super) place: u32,
    /// how far it is from where they stand, in millimetres; None: they do not hang on that room itself,
    pub(super) apart: Option<u32>,
    /// and one for how fast and how wide they are there.
    pub(super) how: u16,
}

/// Where somebody is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Stands {
    /// Their key,
    pub(super) key: u64,
    /// that of what they are in.
    pub(super) parent: u64,
    /// One number for where in there,
    pub(super) place: u32,
    /// and one for how they are turned.
    pub(super) turn: u16,
    /// `persons`' marks, and `HELD`.
    pub(super) state: u32,
    /// One number for what their way ends in and where there,
    pub(super) way: Option<u32>,
    /// and their place in the crowd.
    pub(super) agent: Option<Agent>,
}

impl Stands {
    /// None.
    pub(super) const NONE: Self =
        Self { key: 0, parent: 0, place: 0, turn: 0, state: 0, way: None, agent: None };

    /// What is the same on every PC, in one number; None: they go on by one PC's word.
    pub(super) fn number(&self) -> Option<u64> {
        let own = [self.key, self.parent, self.place.into(), self.way.map_or(0, u64::from)];
        (self.state & HELD == 0).then(|| own.into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own)))
    }
}

/// The sectors that opened last, and when, in a ring.
static OPENED: [Cell<(u64, u64)>; OPENINGS] = [const { Cell::new((0, 0)) }; OPENINGS];
/// How many there were.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// The people of the look that is written,
static PEOPLE: [Cell<Stands>; MOST] = [const { Cell::new(Stands::NONE) }; MOST];
/// of this sector,
static SECTOR: AtomicU64 = AtomicU64::new(0);
/// how many, and how many of them stand in the log.
static USED: AtomicUsize = AtomicUsize::new(0);
/// See `USED`.
static WRITTEN: AtomicUsize = AtomicUsize::new(0);
/// The step whose looks are written, and how many of these have begun.
static TICK: AtomicU64 = AtomicU64::new(0);
/// See `TICK`.
static BEGUN: AtomicUsize = AtomicUsize::new(0);

/// Looks so far,
static MADE: AtomicU64 = AtomicU64::new(0);
/// the people in them that are not held,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and one number of these.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    OPENED.iter().for_each(|own| own.set((0, 0)));
    [&COUNT, &USED, &WRITTEN, &BEGUN].into_iter().for_each(|own| own.store(0, Relaxed));
    [&TICK, &SECTOR, &MADE, &ALL, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: the sector `sector` is everybody's again.
pub(super) fn opens(sector: u64) {
    OPENED[COUNT.fetch_add(1, Relaxed) % OPENINGS].set((sector, gate::tick()));
}

/// A sector that opened in the step `at` is looked at in the step `tick`.
pub(super) fn is_due(at: u64, tick: u64) -> bool {
    at != 0 && tick.checked_sub(at).is_some_and(|age| LOOKS.contains(&age))
}

/// One number for the place `place` in the thing with the key `parent`.
pub(super) fn place_of(parent: u64, place: [f32; 3]) -> u32 {
    // Zero has two signs, and stands for one place.
    let words = place.map(|own| u64::from((own + 0.0).to_bits()));
    words.into_iter().fold(lockstep::mix(parent), |sum, own| lockstep::mix(sum ^ own)) as u32
}

/// The place in X4's crowd of the live `person`, who is as `now`: the crowd is that of a room they are in, not always of what they
/// hang on. A ship whose bridge is its one room has the plan of that floor itself (MEASURED, r60on-server4-0595wsp5-1: NAV_MESH_ROW
/// has c0149, the ship, and no look of the whole game saw an agent of its crew).
fn agent_of(person: Address, now: Person) -> Option<Agent> {
    let index = person.offset(entity::CROWD_AGENT_INDEX).load_plain::<i32>();
    if index < 0 {
        return None;
    }
    let has_floor = |own: &Address| attention::may_have_floor(*own) || pilot::is_ship(*own);
    let mut rooms = attention::chain(person).skip(1).filter(has_floor);
    rooms.find_map(|room| agent_in(room, index, attention::runtime_of(person), now))
}

/// The agent `index` of the crowd of the room `room`, when that is the person's with the runtime ID `runtime`, who is as `now`.
fn agent_in(room: Address, index: i32, runtime: u64, now: Person) -> Option<Agent> {
    let helper = near_words::plan_of(room)?;
    X4Lock::at(helper.offset(nav_helper::proposed::LOCK)).plain(|| {
        let crowd = helper.offset(nav_helper::proposed::CROWD).load_plain::<Address>();
        if crowd.is_null()
            || index >= crowd.offset(crowd::proposed::AGENT_COUNT).load_plain::<i32>().min(AGENTS)
        {
            return None;
        }
        let first = crowd.offset(crowd::proposed::AGENTS).load_plain::<Address>();
        let own = first.offset(index as usize * crowd_agent::proposed::SIZE as usize);
        let is_active = own.offset(crowd_agent::proposed::ACTIVE).load_plain::<u8>() != 0;
        if !is_active || own.offset(crowd_agent::proposed::USER_DATA).load_plain::<u64>() != runtime {
            return None;
        }
        let place = own.offset(crowd_agent::proposed::POSITION).load_plain::<[f32; 3]>();
        let wide = own.offset(crowd_agent::proposed::RADIUS).load_plain::<u32>();
        let fast = own.offset(crowd_agent::proposed::MAX_ACCELERATION).load_plain::<[u32; 2]>();
        let how =
            fast.into_iter().fold(lockstep::mix(wide.into()), |sum, own| lockstep::mix(sum ^ u64::from(own)));
        // Two places in one room, or there is nothing to say.
        let is_in_it = now.parent == attention::runtime_of(room);
        Some(Agent {
            place: place_of(0, place),
            apart: is_in_it.then(|| apart(place, now.place)),
            how: how as u16,
        })
    })
}

/// How far it is on the floor from one place to the other, in millimetres.
pub(super) fn apart([x, _, z]: [f32; 3], [to_x, _, to_z]: [f32; 3]) -> u32 {
    let (x, z) = (to_x - x, to_z - z);
    (sqrtf(x * x + z * z) * 1000.0) as u32
}

/// The live `person` with the key `key`.
pub(super) fn stands(person: Address, key: u64) -> Stands {
    let now = persons::here(person).unwrap_or(Person::NONE);
    let parent = leave::key_by_all(now.parent).unwrap_or(0);
    let is_held = underway::held(attention::runtime_of(person)).is_some();
    Stands {
        key,
        parent,
        place: place_of(parent, now.place),
        turn: lockstep::mix(u64::from(persons::turn_word(now.turn))) as u16,
        state: now.state | if is_held { HELD } else { 0 },
        way: clips::goal_of(person).map(|(to, at)| place_of(leave::key_by_all(to).unwrap_or(0), at)),
        agent: agent_of(person, now),
    }
}

/// Everybody in the sector `sector` goes into `PEOPLE`; the row begins with how many there are. `age`: it opened so many steps ago.
fn look(row: &mut Row<'_>, sector: u64, age: u64) {
    let from = os::performance_counter();
    let [mut used, mut nameless, mut full, mut held] = [0usize; 4];
    if let Some(own) = leave::here(sector) {
        pilot::below(own, DEPTH, &mut |own| {
            if !persons::is_person(own) {
                return;
            }
            let Some(key) = leave::key_by_all(attention::runtime_of(own)) else {
                nameless += 1;
                return;
            };
            match PEOPLE.get(used) {
                Some(to) => {
                    to.set(stands(own, key));
                    used += 1;
                }
                None => full += 1,
            }
        });
    }
    slice_mut(PEOPLE.as_ptr().cast::<Stands>().cast_mut(), used).sort_unstable_by_key(|own| own.key);
    let mut sum = 1;
    for number in PEOPLE[..used].iter().map(|own| own.get().number()) {
        held += usize::from(number.is_none());
        sum = number.map_or(sum, |own| lockstep::mix(sum ^ own));
    }
    count(&MADE);
    ALL.fetch_add((used - held) as u64, Relaxed);
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), sector, sum, 0, 0), Relaxed);
    USED.store(used, Relaxed);
    WRITTEN.store(0, Relaxed);
    SECTOR.store(sector, Relaxed);
    row.key("sector").append_hex_u64(sector).u64("age", age);
    for (name, value) in [("all", used), ("held", held), ("nameless", nameless), ("full", full)] {
        row.u64(name, value as u64);
    }
    row.hex_u64("sum", sum).u64("us", pieces::us_since(from));
    if let Some(numbers) = kids::numbers_of(sector).filter(|_| age == 0) {
        for (name, number) in ["space", "docks", "rooms"].into_iter().zip(numbers) {
            row.hex_u64(name, number);
        }
    }
}

/// The part of the row about `own`.
pub(super) fn write(row: &mut Row<'_>, own: Stands) {
    let number = |row: &mut Row<'_>, own: Option<u32>| match own {
        Some(own) => {
            row.append_hex(own);
        }
        None => {
            row.append_char(b'-');
        }
    };
    let is_short = own.state == 0 && own.way.is_none() && own.agent.is_none();
    row.append_char(b' ');
    if is_short {
        row.append_hex_u64(own.key);
    } else {
        row.append_char(b'*').append_hex_u64(own.key).append_char(b':').append_hex_u64(own.parent);
    }
    row.append_char(b'/').append_hex(own.place).append_char(b'.').append_hex(own.turn.into());
    if is_short {
        return;
    }
    row.append_char(b'/').append_hex(own.state).append_char(b'/');
    number(row, own.way);
    row.append_char(b'/');
    number(row, own.agent.map(|own| own.place));
    if let Some(own) = own.agent {
        row.append_char(b'.');
        match own.apart {
            Some(own) => row.append_uint(own),
            None => row.append_char(b'-'),
        };
        row.append_char(b'.').append_hex(own.how.into());
    }
}

/// Whether the row was asked for in this step, `tick`, or in the one before; `asked`: when it was last.
pub(super) fn is_fresh(asked: u64, tick: u64) -> bool {
    asked != 0 && tick.saturating_sub(asked) <= 1
}

/// The log of this PC is full: it asks for the row in every step.
pub(super) fn is_full_log() -> bool {
    is_fresh(TICK.load(Relaxed), gate::tick())
}

/// The row `SECTOR_OWNER_PEOPLE`: the next one of this step's looks, nothing when all are written. Only a full log asks for it.
pub(crate) fn next(row: &mut Row<'_>) {
    if !super::requested() {
        return;
    }
    let tick = gate::tick();
    if TICK.swap(tick, Relaxed) != tick {
        [&USED, &WRITTEN, &BEGUN].into_iter().for_each(|own| own.store(0, Relaxed));
    }
    if WRITTEN.load(Relaxed) < USED.load(Relaxed) {
        row.key("sector").append_hex_u64(SECTOR.load(Relaxed)).u64("from", WRITTEN.load(Relaxed) as u64);
    } else {
        let due = OPENED.iter().map(Cell::get).filter(|own| is_due(own.1, tick));
        // One that has an owner again is its owner's.
        let mut left = due.skip(BEGUN.load(Relaxed)).inspect(|_| {
            BEGUN.fetch_add(1, Relaxed);
        });
        let Some((sector, at)) = left.find(|own| decides(own.0) == Decides::Everyone) else {
            let empty = row.len();
            first_looks::next(row, tick);
            if row.len() == empty {
                way_out::next(row);
            }
            if row.len() == empty {
                who_crosses::next(row);
            }
            return;
        };
        look(row, sector, tick - at);
    }
    let (from, used) = (WRITTEN.load(Relaxed), USED.load(Relaxed));
    let mut to = from;
    while to < used && row.len() + LINE < ROW {
        write(row, PEOPLE[to].get());
        to += 1;
    }
    WRITTEN.store(to, Relaxed);
}

/// The part of the `PERF_YOUNG` row: the same on every PC whose log is full.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_pe_looks", MADE.load(Relaxed));
    row.u64("sown_pe_people", ALL.load(Relaxed));
    row.hex_u64("sown_pe_sum", SUM.load(Relaxed));
}
