//! WHO IS ABOARD AND WHO WORKS THERE, as numbers in the row a test's log has about a sector (`sums`, own_snap/sums.h).
//! Until 0595 no number of ours held any of it (READING): the part `people` is what is ordered and what those at a post do.
//! A lesson one PC lost (`skills`), a crew that came aboard on one PC alone (`people`) or workers a script carries from station to
//! station would have shown only when a price, a repair or a boarding went another way.
//!
//!   crew      who is aboard each ship and station, in X4's order, which its dice go by: face, work, skills;
//!   crewmen   how many that are;
//!   posts     who is at which post, a ship's pilot too, by work and skills;
//!   labour    how many workers of each race a station has;
//!   labourers how many that are;
//!   coming    who is still on the way to a ship, and when they arrive.
//!
//! `crew` unlike and `crewmen` alike: somebody else, another order, or a lesson. X4 marks in a person's work that they are on
//! the way, or that an order in the queue is to take them elsewhere. That is in `coming` and in `people`, so not here.
//! In the row alone, not in the number a sector opens by: what is unlike here holds no sector up. A row costs nothing in a game
//! without check=true, and tells and changes nothing.
//! Not covered: how a race's workers feel, by which they grow; passengers' rooms.
use x4::data::controllable::proposed::{PEOPLE, PERSON_BYTES};
use x4::{Address, lockstep, registry};

use super::{leave, pilot, skills};

/// In X4's record of somebody aboard: the seed that makes the face and the name, the work with its marks and the skills, and
/// when they arrive, 0: they are here.
const PERSON: [usize; 3] = [8, 0x10, 0x18];
/// X4's marks in the work: somebody is on the way (it sets it with the pod, 0x45bb80, and takes it off in 0x457a10), or an order
/// in the queue wants them (0x45d030).
const PASSING: u64 = 0x800 | 0x8000;
/// People aboard one thing, at most: more is no list.
const MOST: usize = 1 << 14;

/// In a station: where X4 keeps its workers, null as long as there were none.
const WORKERS: usize = 0xa50;
/// That is a list of X4's: a record for each race, there itself when there is room for `INSIDE`, else where its first word says;
const ROOM: usize = 6 * size_of::<u64>();
/// See `ROOM`.
const INSIDE: u64 = 1;
/// and behind the room, how many.
const RACES: usize = ROOM + size_of::<u64>();
/// A race's record: which race, how many,
const RACE_BYTES: usize = 0x30;
/// and races of one station, at most.
const RACES_MOST: u64 = 64;
/// X4 keeps a race in a map by the hash of its name, which stands so far before it. The address is each PC's own.
const NAME_BEFORE: usize = 0x10;

/// The numbers of the row, in its order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Staff {
    /// See the file's head, as for all of these.
    pub(super) crew: u64,
    pub(super) crewmen: u64,
    pub(super) posts: u64,
    pub(super) labour: u64,
    pub(super) labourers: u64,
    pub(super) coming: u64,
}

impl Staff {
    /// The numbers as C takes them (own_snap/sums.h, `own_snap_staff_put`).
    pub(super) fn numbers(self) -> [u64; 6] {
        [self.crew, self.crewmen, self.posts, self.labour, self.labourers, self.coming]
    }

    /// And those of the ship or station `key`, whose list of people is at `list`.
    pub(super) fn add_crew(&mut self, key: u64, list: Address) {
        let mut sum = lockstep::mix(key);
        for [seed, work, arrives] in aboard(list) {
            sum = lockstep::mix(lockstep::mix(sum ^ seed) ^ lasting(work));
            self.crewmen += 1;
            if arrives != 0 {
                let own = lockstep::mix(lockstep::mix(key ^ arrives) ^ seed);
                self.coming = self.coming.wrapping_add(own);
            }
        }
        self.crew = self.crew.wrapping_add(sum);
    }

    /// And of who is at the post `post` there, with this work and these skills.
    pub(super) fn add_post(&mut self, key: u64, post: u32, work: u64) {
        let own = lockstep::mix(lockstep::mix(key ^ (u64::from(post) << 32)) ^ lasting(work));
        self.posts = self.posts.wrapping_add(own);
    }

    /// And of the station's workers, X4's list of whom is at `list`. X4 has the races in the order of their addresses, which
    /// are each PC's own.
    pub(super) fn add_workers(&mut self, key: u64, list: Address) {
        for (race, many) in workers(list) {
            let own = lockstep::mix(lockstep::mix(key ^ race) ^ u64::from(many));
            self.labour = self.labour.wrapping_add(own);
            self.labourers += u64::from(many);
        }
    }
}

/// Somebody's work and skills, without what passes.
fn lasting(work: u64) -> u64 {
    work & skills::WORK_AND_SKILLS & !PASSING
}

/// The people in X4's list at `list`: `PERSON`. Nobody when it can not be read.
fn aboard(list: Address) -> impl Iterator<Item = [u64; 3]> {
    let [first, end] = list.read::<[usize; 2]>().unwrap_or([0; 2]);
    let count = end.saturating_sub(first) / PERSON_BYTES as usize;
    let count = if count > MOST { 0 } else { count };
    let one = move |which: usize| Address::new(first).offset(which * PERSON_BYTES as usize);
    (0..count).filter_map(move |which| {
        let [seed, work, arrives] = PERSON.map(|at| one(which).offset(at).read::<u64>());
        Some([seed?, work?, arrives?])
    })
}

/// The workers in X4's list at `list`: which race, by the hash of its name, and how many. A race nobody is left of counts as none:
/// X4 keeps its record on the PC where somebody was.
fn workers(list: Address) -> impl Iterator<Item = (u64, u32)> {
    let word = |at: usize| list.offset(at).read::<u64>().unwrap_or(0);
    let first = if word(ROOM) == INSIDE { list } else { Address::new(word(0) as usize) };
    let count = if list.is_null() || word(RACES) > RACES_MOST { 0 } else { word(RACES) as usize };
    (0..count).filter_map(move |which| {
        let own = first.offset(which * RACE_BYTES);
        let race = own.read::<Address>()?;
        let many = own.offset(size_of::<Address>()).read::<u32>().filter(|&many| many != 0)?;
        Some((Address::new(race.value().wrapping_sub(NAME_BEFORE)).read::<u64>()?, many))
    })
}

/// Every PC after the same step: the numbers for the ships and stations among the objects `runtimes`.
pub(super) fn of_all(runtimes: &[u64]) -> Staff {
    let mut all = Staff::default();
    let known = |&runtime: &u64| {
        let own = registry::find(runtime).map(Address::of)?;
        pilot::has_posts(own).then_some((leave::key_with_drones(runtime)?, own))
    };
    for (key, own) in runtimes.iter().filter_map(known) {
        all.add_crew(key, own.offset(PEOPLE));
        for (post, person) in pilot::posts(own) {
            all.add_post(key, post, person.offset(skills::SKILLS).read::<u64>().unwrap_or(0));
        }
        if let Some(list) = own.offset(WORKERS).read::<Address>().filter(|list| !list.is_null()) {
            all.add_workers(key, list);
        }
    }
    all
}
