//! Tests of a ship that is flown on from where its owner wrote it down.
extern crate std;

use core::cell::{Cell, RefCell};
use std::vec;
use std::vec::Vec;

use x4::Address;
use x4::data::{navigation_agent, pathing_state};

use super::onward::{ASKS, BY_TURNS, Flyer, Place, SPACES, Shown, evens, flown_together, put, stays_in, sum};

/// An autopilot's memory.
struct Agent([Cell<u64>; 0xf90 / 8]);

impl Agent {
    /// It lies in its bank 0 at this place in the space 5; what X4 wrote before is in bank 1.
    fn at(z: f32) -> Self {
        let own = Self([const { Cell::new(0) }; 0xf90 / 8]);
        for (bank, z) in [(0, z), (1, z - 10.0)] {
            own.bank(bank).store_plain::<[f32; 3]>([1.0, 2.0, z]);
            own.bank(bank).offset(pathing_state::REFERENCES).store_plain::<u64>(5);
            own.bank(bank).offset(pathing_state::APPROACHING_WAYPOINT_TIME).store_plain::<f64>(-1.0);
        }
        own
    }

    /// Where it is.
    fn agent(&self) -> Address {
        Address::new(self.0.as_ptr() as usize)
    }

    /// Bank `which`.
    fn bank(&self, which: usize) -> Address {
        self.agent().offset(navigation_agent::STATE_BANKS + which * pathing_state::BANK_SIZE as usize)
    }

    /// How many spaces its way leads through, in bank `which`.
    fn spaces(&self, which: usize) -> Address {
        self.agent().offset(navigation_agent::TRANSITIONS + which * 0x10 + SPACES)
    }

    /// A full update writes `row` into bank `which`: one of its rows, and the same as the number of spaces.
    fn writes(&self, which: usize, row: u64) {
        self.bank(which).offset(BY_TURNS.start).store_plain::<u64>(row);
        self.spaces(which).store_plain::<u64>(row);
    }

    /// X4's update, as it works: from bank `read` into the other, 10 m further on.
    fn flies(&self, read: usize) {
        let mut place = self.bank(read).load_plain::<[f32; 3]>();
        place[2] += 10.0;
        self.bank(1 - read).store_plain::<[f32; 3]>(place);
    }
}

/// One ship is flown on alone, by `update`, which gets how many steps come behind this one: how many steps it did.
fn flown(
    ends: [Address; 2],
    steps: u64,
    mut update: impl FnMut(u64) -> bool,
    mut tells: impl FnMut(),
) -> u64 {
    let one = [x4::Cell::new(Flyer::new(ends, steps))];
    flown_together(&one, |_, left| update(left), |_| tells());
    one[0].get().done
}

/// Two ships, each of which keeps to where the other is, and which were written down some steps apart: where both are does
/// not depend on which of them comes first, and the later one begins when the other has come as far.
#[test]
fn two_that_fly_by_each_other_have_no_order() {
    let run = |turned: bool| {
        let ships = [Agent::at(100.0), Agent::at(260.0)];
        let z = |ship: usize, bank: usize| ships[ship].bank(bank).load_plain::<[f32; 3]>()[2];
        let order = if turned { [1, 0] } else { [0, 1] };
        let steps = [5, 3];
        let flyers = order
            .map(|ship| x4::Cell::new(Flyer::new([ships[ship].agent(), ships[ship].bank(0)], steps[ship])));
        let first = RefCell::new(Vec::new());
        let update = |at: usize, left: u64| {
            let ship = order[at];
            if ship == 1 {
                first.borrow_mut().push(left);
            }
            // A quarter of the way to the other one, as it is read now.
            let to = (z(1 - ship, 0) - z(ship, 0)) / 4.0 + z(ship, 0);
            ships[ship].bank(1).store_plain::<[f32; 3]>([1.0, 2.0, to]);
            true
        };
        flown_together(&flyers, update, |_| panic!("nothing to say"));
        assert_eq!(first.into_inner(), [2, 1, 0]);
        assert_eq!(order.map(|ship| steps[ship]), flyers.map(|one| one.get().done));
        [z(0, 0), z(1, 0)].map(f32::to_bits)
    };
    assert_eq!(run(false), run(true));
}

/// Each is told of what its bank says when the banks of all are turned over: X4 may ask then where another one is.
#[test]
fn nobody_hears_before_all_have_flown() {
    let ships = [Agent::at(0.0), Agent::at(50.0)];
    let flyers = [0, 1].map(|at: usize| x4::Cell::new(Flyer::new([ships[at].agent(), ships[at].bank(0)], 1)));
    let update = |at: usize, _: u64| {
        ships[at].flies(0);
        ships[at].bank(1).offset(pathing_state::ARRIVED).store_plain::<[u8; 2]>([1, 0]);
        true
    };
    let heard = RefCell::new(Vec::new());
    let tells = |at: usize| {
        let z = [0, 1].map(|ship: usize| ships[ship].bank(0).load_plain::<[f32; 3]>()[2]);
        assert_eq!(z, [10.0, 60.0]);
        heard.borrow_mut().push(at);
    };
    flown_together(&flyers, update, tells);
    assert_eq!(heard.into_inner(), [0, 1]);
}

/// The ship is where it would be after as many steps, whichever bank is read; each step knows how
/// many come behind it, the last one is the pass that ran before; and what was there a step ago stands in the other
/// bank, as behind a pass.
#[test]
fn it_flies_one_step_for_each() {
    for read in [0, 1] {
        let own = Agent::at(100.0);
        let from = Place::of(own.bank(read)).to(Place::of(own.bank(0))).expect("one space");
        let lefts = RefCell::new(Vec::new());
        let update = |left: u64| {
            lefts.borrow_mut().push(left);
            own.flies(read);
            true
        };
        let done = flown([own.agent(), own.bank(read)], 3, update, || panic!("nothing to say"));
        assert_eq!((done, lefts.into_inner()), (3, vec![2, 1, 0]));
        let z = |bank: usize| own.bank(bank).load_plain::<[f32; 3]>()[2];
        assert_eq!((z(read), z(1 - read)), (130.0 - from, 120.0 - from));
    }
}

/// A ship that asks for another space flies no further here: X4 takes it there at the head of the next step. One that asked
/// before does not fly at all, and one X4 has no update for neither. One that flies `through` its steps does not mind.
#[test]
fn it_ends_when_it_asks_for_another_space() {
    let own = Agent::at(0.0);
    let steps = Cell::new(0);
    let update = |_: u64| {
        own.flies(0);
        steps.set(steps.get() + 1);
        own.agent().offset(ASKS).store_plain::<u8>((steps.get() == 2).into());
        true
    };
    let ends = [own.agent(), own.bank(0)];
    assert_eq!(flown(ends, 9, update, || {}), 2);
    assert_eq!(flown(ends, 9, |_| panic!("it waits"), || {}), 0);
    let through = [x4::Cell::new(Flyer::new(ends, 9).through())];
    flown_together(&through, |_, _| true, |_| {});
    assert_eq!(through[0].get().done, 9);
    own.agent().offset(ASKS).store_plain::<u8>(0);
    assert_eq!(flown(ends, 9, |_| false, || {}), 0);
}

/// A pass that leaves a ship where it is: whichever bank is read behind it, the ship is there; and that it came into
/// another space is not said once more.
#[test]
fn one_that_is_held_stays() {
    for read in [0, 1] {
        let own = Agent::at(100.0);
        let place = Place::of(own.bank(read));
        let changed = |bank: usize| own.agent().offset(navigation_agent::TRANSITIONS + bank * 0x10);
        changed(read).store_plain::<u64>(77);
        changed(1 - read).store_plain::<u64>(78);
        own.writes(read, 2);
        own.writes(1 - read, 3);
        stays_in(own.agent(), read);
        assert_eq!(rows(&own, 1 - read), [2, 3], "each goes with the bank that is read, or with the other");
        assert_eq!([0, 1].map(|bank| Place::of(own.bank(bank)).to(place)), [Some(0.0); 2]);
        assert_eq!([changed(read), changed(1 - read)].map(|own| own.load_plain::<u64>()), [77, 0]);
    }
}

/// What the two banks have of the last full update, first the one that is read.
/// The number of spaces goes with its rows.
fn rows(own: &Agent, read: usize) -> [u64; 2] {
    [read, 1 - read].map(|which| {
        let row = own.bank(which).offset(BY_TURNS.start).load_plain::<u64>();
        assert_eq!(own.spaces(which).load_plain::<u64>(), row, "the spaces of bank {which}");
        row
    })
}

/// X4's step, from bank `read` into the other: a full one goes on from the rows that one had, any other leaves them there.
fn steps(own: &Agent, read: usize, is_full: bool) {
    own.flies(read);
    if is_full {
        let [_, row] = rows(own, read);
        own.writes(1 - read, row * 3 + 1);
    }
}

/// A ship that is held till its sector is another PC's, whether each pass visits it or it sleeps, and is then flown through the
/// steps it missed, some in each step of the game and held in each: it has what its owner's has in both banks, also what a full
/// update alone writes. With what is read in both it had not (MEASURED: the first looks of 0514).
#[test]
fn who_makes_up_has_both_banks_as_the_owner() {
    const MISSED: u64 = 41;
    let is_full = |step: u64, every: u64| step % every == 5 % every;
    for (every, pace, held, sleeps) in
        [(12, 2, 7, false), (12, 3, 8, true), (12, 4, 7, true), (1, 2, 6, false), (1, 3, 7, false)]
    {
        let [owner, other] = [(); 2].map(|()| {
            let own = Agent::at(50.0);
            // It is at the same place in both.
            own.bank(0).store_plain::<[f32; 3]>([1.0, 2.0, 50.0]);
            own.bank(1).store_plain::<[f32; 3]>([1.0, 2.0, 50.0]);
            own.writes(0, 7);
            own.writes(1, 4);
            assert!(evens(own.agent(), 1), "they had other ones");
            assert!(!evens(own.agent(), 0));
            own
        });
        assert_eq!(rows(&owner, 0), [4; 2]);
        let mut read = 0;
        for step in 1..=MISSED {
            steps(&owner, read, is_full(step, every));
            read = 1 - read;
        }
        let mut reads = 0;
        for _ in 0..held {
            if !sleeps {
                stays_in(other.agent(), reads);
            }
            reads = 1 - reads;
        }
        let mut flown_to = 0;
        while flown_to < MISSED {
            stays_in(other.agent(), reads);
            reads = 1 - reads;
            let to = MISSED.min(flown_to + pace);
            let update = |left: u64| {
                steps(&other, reads, is_full(to - left, every));
                true
            };
            assert_eq!(
                flown([other.agent(), other.bank(reads)], to - flown_to, update, || {}),
                to - flown_to
            );
            flown_to = to;
        }
        assert_eq!(rows(&other, reads), rows(&owner, read), "{every} {pace} {held} {sleeps}");
        let [one, two] = [(&owner, read), (&other, reads)].map(|(own, read)| Place::of(own.bank(read)));
        assert_eq!(one.to(two), Some(0.0));
        assert_eq!(two.to(Place::of(Agent::at(50.0 + MISSED as f32 * 10.0).bank(0))), Some(0.0));
    }
}

/// What X4 says once in a step of what its pass wrote is said behind the step it happened in, and once: a point ahead, an
/// arrival nobody was told of, a new space.
#[test]
fn what_happens_on_the_way_is_said() {
    for what in 0..4 {
        let own = Agent::at(0.0);
        let steps = Cell::new(0);
        let update = |_: u64| {
            own.flies(0);
            steps.set(steps.get() + 1);
            let written = own.bank(1);
            let is_now = steps.get() == 2;
            let time = written.offset(pathing_state::APPROACHING_WAYPOINT_TIME);
            time.store_plain::<f64>(if is_now && what == 0 { 0.4 } else { -1.0 });
            let arrived = [(is_now && matches!(what, 1 | 3)).into(), (what == 3).into()];
            written.offset(pathing_state::ARRIVED).store_plain::<[u8; 2]>(arrived);
            let changed = own.agent().offset(navigation_agent::TRANSITIONS + 0x10);
            changed.store_plain::<u64>(u64::from(is_now && what == 2) * 77);
            true
        };
        let said = RefCell::new(Vec::new());
        flown([own.agent(), own.bank(0)], 4, update, || said.borrow_mut().push(steps.get()));
        let expected = if what == 3 { vec![] } else { vec![2] };
        assert_eq!(said.into_inner(), expected, "case {what}");
    }
}

/// How far a ship was moved is known only where both places are counted from the same.
#[test]
fn a_place_is_told_from_another() {
    let [a, b] = [0.0, 30.0].map(Agent::at);
    let place = |own: &Agent| Place::of(own.bank(0));
    assert_eq!(place(&a).to(place(&b)), Some(30.0));
    b.bank(0).offset(pathing_state::REFERENCES + 8).store_plain::<u64>(9);
    assert_eq!(place(&a).to(place(&b)), None);
}

/// The number all PCs compare is another one when a step, a ship or the order is another.
#[test]
fn the_sum_tells_every_ship() {
    let one = sum(0, 100, 7);
    assert_ne!(one, sum(0, 101, 7));
    assert_ne!(one, sum(0, 100, 8));
    assert_ne!(sum(one, 100, 8), sum(sum(0, 100, 8), 100, 7));
}

/// The picture gets the ships that were set, three numbers each, in their order, and never more than it has room for.
#[test]
fn the_picture_hears_of_them() {
    let ships = [[0x1000, 7, 40], [0x2000, 8, 40], [0x3000, 9, 41]].map(x4::Cell::<Shown>::new);
    let mut room = [0; 8];
    assert_eq!(put(&ships, &mut room), 2, "the third has no room");
    assert_eq!(room, [0x1000, 7, 40, 0x2000, 8, 40, 0, 0]);
    assert_eq!(put(&ships[..0], &mut room), 0);
}
