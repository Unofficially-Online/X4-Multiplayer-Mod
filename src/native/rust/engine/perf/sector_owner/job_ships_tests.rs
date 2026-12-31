//! Which ship waits on the list of its job, that it begins once on every PC, whoever tells it and when, when the asking
//! for one ends, and that two PCs whose jobs differ see it.
extern crate std;

use x4::Address;

use super::job_ships::{BEGINS, Book, Call, ENDS, ORDERS, call, is_asked_for, set_end, waits, with_job};
use super::records::{BEGIN, DOORS, JOB_SHIP, Queue, Record};

/// What a job has in a game, as X4 lays it out: the random word, the ships that are out (+0x18), those that wait (+0x30)
/// and the tree of those asked for (+0x90, its first entry at +0x98).
#[repr(C, align(16))]
struct State([u64; 0xa8 / 8]);

impl State {
    /// With this word and these lists.
    fn new(word: u64, out: &[u64], wait: &[u64]) -> Self {
        let mut own = Self([0; 0xa8 / 8]);
        own.0[0] = word;
        for (at, list) in [(0x18 / 8, out), (0x30 / 8, wait)] {
            let first = list.as_ptr().expose_provenance() as u64;
            (own.0[at], own.0[at + 1]) = (first, first + size_of_val(list) as u64);
        }
        own
    }

    /// Where it stands.
    fn at(&self) -> Address {
        Address::new(core::ptr::from_ref(self).expose_provenance())
    }
}

/// An entry of the tree: up, left, right, two words between, the ship's number, two more, the time.
#[repr(C)]
struct Asked([u64; 8]);

/// A ship waits while its address is on the list; a list that never had one has no address either.
#[test]
fn a_ship_waits_while_it_is_on_the_list() {
    let wait = [0x1000, 0x2000, 0x3000];
    let state = State::new(5, &[], &wait);
    let is = |ship: usize| waits(state.at(), Address::new(ship));
    assert!(is(0x1000) && is(0x3000) && !is(0x4000) && !is(0));
    assert!(!waits(State([0; 0xa8 / 8]).at(), Address::new(0x1000)));
}

/// The time goes to the ship that was asked for and to no other; one nobody asks for changes nothing.
#[test]
fn the_asking_ends_for_one_ship() {
    let at = |own: &Asked| core::ptr::from_ref(own).expose_provenance() as u64;
    let left = Asked([0, 0, 0, 0, 7, 0, 0, 1.0f64.to_bits()]);
    let right = Asked([0, 0, 0, 0, 11, 0, 0, 2.0f64.to_bits()]);
    let first = Asked([0, at(&left), at(&right), 0, 9, 0, 0, 3.0f64.to_bits()]);
    let mut state = State::new(5, &[], &[]);
    state.0[0x98 / 8] = at(&first);
    assert_eq!([7, 9, 10, 11].map(|own| is_asked_for(state.at(), own)), [true, true, false, true]);
    assert!(set_end(state.at(), 11, 3600.5) && !set_end(state.at(), 10, 1.0));
    let ends = |own: &Asked| f64::from_bits(Address::new(at(own) as usize).offset(0x38).load_plain::<u64>());
    assert_eq!([ends(&left), ends(&first), ends(&right)], [1.0, 3.0, 3600.5]);
}

/// Two PCs with the same random word and as many ships out and waiting have the same number; any one of the three apart, and
/// they do not. Where the ships lie in memory is each PC's own.
#[test]
fn a_job_that_differs_is_seen() {
    let sum = |word, out: &[u64], wait: &[u64]| with_job(1, State::new(word, out, wait).at());
    let same = sum(5, &[1, 2], &[0x1000]);
    assert_eq!(same, sum(5, &[1, 2], &[0x9000]));
    let others = [sum(6, &[1, 2], &[0x1000]), sum(5, &[1], &[0x1000]), sum(5, &[1, 2], &[])];
    assert!(others.iter().all(|&other| other != same));
}

/// The three have one door, and a yard may be given a build about a ship such a record names.
#[test]
fn a_ship_on_its_way_keeps_no_build_back() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&JOB_SHIP)).count(), 1);
    assert!(BEGINS != ENDS && ENDS != ORDERS && ORDERS != BEGINS);
    let queue = std::boxed::Box::new(Queue::new());
    assert!(queue.add(Record { kind: JOB_SHIP, numbers: [7, BEGINS, 0, 0, 0, 0, 0, 100] }, 100));
    assert!(!queue.has(7));
    assert!(queue.add(Record { kind: BEGIN, numbers: [8, 9, 7, 0, 0, 0, 0, 100] }, 100));
    assert!(queue.has(7));
}

/// One PC with a job that has two ships waiting: where they lie is its own.
struct Pc {
    /// What it has done.
    book: Book,
    /// The random word of the job.
    word: u64,
    /// The ships that are out, by their keys,
    out: std::vec::Vec<u64>,
    /// and those that wait, by address.
    wait: std::vec::Vec<u64>,
    /// Who leads a ship of this job, by the key.
    leader: u64,
}

impl Pc {
    /// With the ships 7 and 8, which lie at `at` and behind it.
    fn new(at: u64) -> Self {
        Self { book: Book::new(), word: 5, out: std::vec![1, 2], wait: std::vec![at + 7, at + 8], leader: 1 }
    }

    /// In a step every PC does the same in: the ship `key`, which lies at `at` + `key`, begins, as X4 does it. It turns the
    /// random word of the job and moves the ship from one list to the other.
    fn begin(&mut self, at: u64, key: u64) -> bool {
        let ship = at + key;
        let mut state = State::new(self.word, &self.out, &self.wait);
        let to = state.0.as_mut_ptr().expose_provenance();
        let (word, out, wait, leader) = (&mut self.word, &mut self.out, &mut self.wait, self.leader);
        self.book.begin(Address::new(to), Address::new(ship as usize), key, || {
            *word = word.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
            out.push(key);
            wait.retain(|&own| own != ship);
            let after = State::new(*word, out, wait);
            for (i, own) in after.0.iter().enumerate() {
                Address::new(to).offset(i * 8).store_plain::<u64>(*own);
            }
            leader
        })
    }

    /// What all PCs must have alike.
    fn all(&self) -> ([u64; 2], u64, std::vec::Vec<u64>, usize) {
        (self.book.numbers(), self.word, self.out.clone(), self.wait.len())
    }
}

/// Where the ships lie on the two PCs.
const AT: [u64; 2] = [0x1000, 0x9000];

/// The build ends in a sector with an owner: the ship begins on both in that step, and the script finds it done. Should a
/// record come for it all the same, neither does anything, and the job's random word was turned once on both.
#[test]
fn a_ship_begins_when_its_build_ends() {
    let mut pcs = AT.map(Pc::new);
    let word = pcs[0].word;
    assert!(pcs.iter_mut().zip(AT).all(|(pc, at)| pc.begin(at, 7)));
    assert_eq!(call(true, false, true), Call::Done);
    let once = pcs[0].all();
    assert!(once.1 != word && once.2 == [1, 2, 7] && once.3 == 1);
    assert!(pcs.iter_mut().zip(AT).all(|(pc, at)| !pc.begin(at, 7)));
    assert!(pcs.iter().all(|pc| pc.all() == once));
}

/// The build ended while the sector was everybody's, and the script comes to it when that has an owner: it is told, and
/// begins on both in the step of the record. The sector gets another owner before that step, whose script tells it, too:
/// the second record finds the ship begun on both. The other ship waits on.
#[test]
fn a_ship_begins_once_whoever_owns_its_sector() {
    assert_eq!(call(false, true, true), Call::X4s);
    assert_eq!(call(true, true, true), Call::Told);
    assert_eq!(call(true, true, false), Call::X4s);
    let mut pcs = AT.map(Pc::new);
    let before = pcs[0].all();
    assert_eq!(before, pcs[1].all());
    let told = [7, 7].map(|key| {
        let did: std::vec::Vec<bool> = pcs.iter_mut().zip(AT).map(|(pc, at)| pc.begin(at, key)).collect();
        assert_eq!(pcs[0].all(), pcs[1].all());
        did
    });
    assert_eq!(told, [[true, true], [false, false]]);
    assert!(pcs[0].all() != before && pcs[0].wait.len() == 1);
}

/// X4 picks the leader out of another list of ships on one PC: the random word and the lists stand alike afterwards, and
/// the number of what was done shows it in that step.
#[test]
fn another_leader_is_seen_at_once() {
    let mut pcs = AT.map(Pc::new);
    pcs[1].leader = 2;
    assert_eq!(pcs[0].all(), pcs[1].all());
    assert!(pcs.iter_mut().zip(AT).all(|(pc, at)| pc.begin(at, 7)));
    let [[ships, jobs], [others, same]] = [pcs[0].book.numbers(), pcs[1].book.numbers()];
    assert!(ships != others && jobs == same && pcs[0].word == pcs[1].word);
}
