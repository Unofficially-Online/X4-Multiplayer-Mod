//! Where the leavers were: the newest place and speed of every ship on X4's list of objects that change their space or
//! leave the world, taken from its agent before X4's orders carry it over (the frame thread).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{navigation_agent, pathing_manager, pathing_state};
use x4::guard::{self, Filter};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, image};

use crate::determinism::navigation::path_transforms::{IDENTITY, Matrix, STANDS, Speed, carried};
use crate::perf::v3_register::wake::agent_of;

/// The lock of the manager's list of leavers.
const LIST_LOCK: usize = 0xc8;
/// Its root: a tree of runtime IDs.
const LIST_ROOT: usize = 0xf8;
/// A node's child with smaller IDs.
const NODE_LEFT: usize = 8;
/// The one with larger IDs.
const NODE_RIGHT: usize = 0x10;
/// The runtime ID.
const NODE_ID: usize = 0x20;
/// The deepest such tree that is walked.
const DEPTH: usize = 64;
/// The most IDs looked at in one step.
const LISTED: u32 = 200_000;
/// The most leavers with an agent in one step: far more than change their space at once.
const MOST: usize = 1024;
/// The longest row of ships that fly behind one another.
const ROW: u32 = 8;

/// A ship's place and speed in a space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Kept {
    /// The ship's runtime ID.
    pub id: u64,
    /// The space's.
    pub space: u64,
    /// The place.
    pub place: Matrix,
    /// The speed and the spin.
    pub speed: Speed,
}

/// No ship.
const NOBODY: Kept = Kept { id: 0, space: 0, place: IDENTITY, speed: STANDS };
/// The leavers of the orders that run, by ID.
static KEPT: Cell<[Kept; MOST]> = Cell::new([NOBODY; MOST]);
/// Their number.
static N: Cell<usize> = Cell::new(0);

/// What happened (the status row): `COUNT_NAMES`.
static COUNTS: [AtomicU64; COUNT_NAMES.len()] = [const { AtomicU64::new(0) }; COUNT_NAMES.len()];
/// Their names: leavers kept; leavers past the table or in a list without an end (a fault above 0).
const COUNT_NAMES: [&str; 2] = ["ll_leavers", "ll_full"];

/// Nothing happened yet (a session begins).
pub(super) fn forget() {
    N.set(0);
    COUNTS.iter().for_each(|count| count.store(0, Relaxed));
}

/// The orders are done.
pub(super) fn let_go() {
    N.set(0);
}

/// Each ID of the tree at `root`, ascending, to `see`; false: it is too deep or has no end.
fn each_listed(root: Address, mut see: impl FnMut(u64)) -> bool {
    let mut open = [Address::NULL; DEPTH];
    let mut n = 0;
    let mut node = root;
    for _ in 0..LISTED {
        while !node.is_null() {
            let Some(place) = open.get_mut(n) else { return false };
            *place = node;
            n += 1;
            node = node.offset(NODE_LEFT).load_plain::<Address>();
        }
        if n == 0 {
            return true;
        }
        n -= 1;
        see(open[n].offset(NODE_ID).load_plain::<u64>());
        node = open[n].offset(NODE_RIGHT).load_plain::<Address>();
    }
    false
}

/// A place given relative to `on`, in `on`'s own frame of reference (as X4 puts it: the point, then the three axes).
pub(super) fn put_on(place: &Matrix, on: &Matrix) -> Matrix {
    let mut out = [0.0; 16];
    for line in 0..4 {
        for axis in 0..3 {
            let turned = place[line * 4] * on[4 + axis]
                + place[line * 4 + 1] * on[8 + axis]
                + place[line * 4 + 2] * on[12 + axis];
            out[line * 4 + axis] = if line == 0 { turned + on[axis] } else { turned };
        }
    }
    out
}

/// The same for a speed relative to `on`, which moves with `moves` itself. The spins are added as they are: so X4 does.
pub(super) fn speed_on(speed: &Speed, on: &Matrix, moves: &Speed) -> Speed {
    let turned = |axis: usize| speed[0] * on[4 + axis] + speed[1] * on[8 + axis] + speed[2] * on[12 + axis];
    [
        turned(0) + moves[0],
        turned(1) + moves[1],
        turned(2) + moves[2],
        0.0,
        speed[4] + moves[4],
        speed[5] + moves[5],
        speed[6] + moves[6],
        0.0,
    ]
}

/// What `agent` wrote into bank `bank`: its ship's place and speed, the space, and what they are relative to instead
/// (0: the space).
fn written(agent: Address, bank: usize) -> (Matrix, Speed, [u64; 2]) {
    let at = agent.offset(navigation_agent::STATE_BANKS + bank * pathing_state::BANK_SIZE as usize);
    (
        at.offset(pathing_state::TRANSFORM).load_plain::<Matrix>(),
        at.offset(pathing_state::proposed::LINEAR_VELOCITY).load_plain::<Speed>(),
        at.offset(pathing_state::REFERENCES).load_plain::<[u64; 2]>(),
    )
}

/// The place and speed of ship `id` in its space by bank `bank`, through every ship that it flies behind; None: it has
/// no agent, or nobody can tell. `agent`: a ship's; `carry`: X4's live answer for what has none (from, to, in place).
fn place_by(
    id: u64,
    bank: usize,
    agent: impl Fn(u64) -> Address,
    carry: impl FnOnce(u64, u64, &mut Matrix, &mut Speed) -> bool,
) -> Option<Kept> {
    let own = agent(id);
    if own.is_null() {
        return None;
    }
    let (mut place, mut speed, [mut space, mut behind]) = written(own, bank);
    for _ in 0..ROW {
        if behind == 0 {
            break;
        }
        let ahead = agent(behind);
        if ahead.is_null() {
            if !carry(behind, space, &mut place, &mut speed) {
                return None;
            }
            behind = 0;
            break;
        }
        let (on, moves, next) = written(ahead, bank);
        speed = speed_on(&speed, &on, &moves);
        place = put_on(&place, &on);
        [space, behind] = next;
    }
    (behind == 0 && space != 0).then_some(Kept { id, space, place, speed })
}

/// The bank the last pass wrote (X4 puts the followers back in it, before the banks change places).
fn newest() -> Option<usize> {
    let bank = image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_WRITE) as usize;
    (bank < 2).then_some(bank)
}

/// Ship `id` as its agent has it now; None: it has none, or nobody can tell.
pub(super) fn now(id: u64) -> Option<Kept> {
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if manager.is_null() {
        return None;
    }
    place_by(id, newest()?, |id| agent_of(manager, id), carried)
}

/// Before the orders: every leaver with an agent is kept.
pub(super) fn keep(manager: Address) {
    N.set(0);
    if manager.offset(LIST_ROOT).load_plain::<Address>().is_null() {
        return;
    }
    let mut n = 0;
    let whole = X4Lock::at(manager.offset(LIST_LOCK)).plain(|| {
        guard::catch(Filter::Any, || {
            each_listed(manager.offset(LIST_ROOT).load_plain::<Address>(), |id| {
                let Some(kept) = now(id) else { return };
                if n < MOST {
                    KEPT.set_at(n, kept);
                }
                n += 1;
            })
        })
        .unwrap_or(false)
    });
    N.set(n.min(MOST));
    COUNTS[0].fetch_add(n as u64, Relaxed);
    if !whole || n > MOST {
        COUNTS[1].fetch_add(1, Relaxed);
    }
}

/// Where leaver `id` was.
pub(super) fn find(id: u64) -> Option<Kept> {
    let (mut from, mut to) = (0, N.get());
    while from < to {
        let middle = from.midpoint(to);
        let kept = KEPT.at(middle);
        match kept.id.cmp(&id) {
            core::cmp::Ordering::Equal => return Some(kept),
            core::cmp::Ordering::Less => from = middle + 1,
            core::cmp::Ordering::Greater => to = middle,
        }
    }
    None
}

/// The status row's fields: `ll_leavers` is the same on every client, `ll_full` is 0.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in COUNT_NAMES.into_iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::boxed::Box;
    use std::vec::Vec;

    use super::*;

    /// A quarter turn to the left about the axis up, at `x`.
    fn turned(x: f32) -> Matrix {
        [x, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]
    }

    /// At `x`, not turned.
    fn at(x: f32) -> Matrix {
        let mut place = IDENTITY;
        place[0] = x;
        place
    }

    /// A speed along the nose (z).
    fn ahead(z: f32) -> Speed {
        [0.0, 0.0, z, 0.0, 0.0, 0.0, 0.0, 0.0]
    }

    /// Ten metres to the right of a leader that has turned is ten metres behind it in the world; the speed turns too.
    #[test]
    fn a_place_is_put_on_a_turned_leader() {
        let place = put_on(&at(10.0), &turned(100.0));
        assert_eq!(place[..3], [100.0, 0.0, -10.0]);
        assert_eq!(place[4..], turned(100.0)[4..]);
        assert_eq!(put_on(&turned(3.0), &IDENTITY), turned(3.0));
        assert_eq!(speed_on(&ahead(5.0), &turned(100.0), &ahead(80.0))[..3], [5.0, 0.0, 80.0]);
        assert_eq!(speed_on(&ahead(5.0), &IDENTITY, &STANDS), ahead(5.0));
    }

    /// An agent's memory with bank 1 written.
    fn agent(place: &Matrix, speed: &Speed, space: u64, behind: u64) -> Box<[u32; 0x400]> {
        let mut words = Box::new([0u32; 0x400]);
        let bank = (navigation_agent::STATE_BANKS + pathing_state::BANK_SIZE as usize) / 4;
        let speed_at = bank + pathing_state::proposed::LINEAR_VELOCITY / 4;
        let ids = bank + pathing_state::REFERENCES / 4;
        for (i, value) in place.iter().enumerate() {
            words[bank + i] = value.to_bits();
        }
        for (i, value) in speed.iter().enumerate() {
            words[speed_at + i] = value.to_bits();
        }
        for (i, id) in [space, behind].into_iter().enumerate() {
            words[ids + 2 * i] = id as u32;
            words[ids + 2 * i + 1] = (id >> 32) as u32;
        }
        words
    }

    /// A leader's place is the one in its bank; one that flies behind another ship is put on that one, one that flies
    /// behind a thing without an agent is carried by X4; a ring of ships and a ship without a space have no place.
    #[test]
    fn a_leader_that_follows_is_put_on_its_own_leader() {
        let ships = [
            (1, agent(&at(7.0), &ahead(3.0), 90, 0)),
            (2, agent(&at(10.0), &ahead(1.0), 91, 3)),
            (3, agent(&turned(100.0), &ahead(80.0), 92, 0)),
            (4, agent(&at(1.0), &ahead(1.0), 93, 77)),
            (5, agent(&at(1.0), &STANDS, 94, 5)),
            (6, agent(&at(1.0), &STANDS, 0, 0)),
        ];
        let find = |id| {
            ships
                .iter()
                .find(|(ship, _)| *ship == id)
                .map_or(Address::NULL, |(_, words)| Address::new(words.as_ptr() as usize))
        };
        let none = |_: u64, _: u64, _: &mut Matrix, _: &mut Speed| false;
        let kept = |id, space, place, speed| Some(Kept { id, space, place, speed });
        assert_eq!(place_by(1, 1, find, none), kept(1, 90, at(7.0), ahead(3.0)));
        let two = place_by(2, 1, find, none).unwrap();
        assert_eq!(
            (two.space, &two.place[..3], &two.speed[..3]),
            (92, &[100.0, 0.0, -10.0][..], &[1.0, 0.0, 80.0][..])
        );
        assert_eq!(place_by(4, 1, find, none), None);
        let carry = |from: u64, to: u64, place: &mut Matrix, _: &mut Speed| {
            assert_eq!((from, to), (77, 93));
            place[0] += 1000.0;
            true
        };
        assert_eq!(place_by(4, 1, find, carry), kept(4, 93, at(1001.0), ahead(1.0)));
        for nobody in [5, 6, 8] {
            assert_eq!(place_by(nobody, 1, find, none), None);
        }
    }

    /// A node of X4's tree.
    #[repr(C)]
    struct Node {
        up: usize,
        left: usize,
        right: usize,
        colour: usize,
        id: u64,
    }

    /// The IDs come ascending, whatever the tree's form; a tree that bites its tail has an end.
    #[test]
    fn the_list_is_walked_in_order() {
        let mut nodes: Vec<Node> = [50u64, 20, 80, 10, 30]
            .map(|id| Node { up: 0, left: 0, right: 0, colour: 0, id })
            .into_iter()
            .collect();
        let place = |nodes: &Vec<Node>, i: usize| core::ptr::from_ref(&nodes[i]) as usize;
        let ends = [(0, 1, 2), (1, 3, 4)];
        for (i, left, right) in ends {
            (nodes[i].left, nodes[i].right) = (place(&nodes, left), place(&nodes, right));
        }
        let mut seen = Vec::new();
        assert!(each_listed(Address::new(place(&nodes, 0)), |id| seen.push(id)));
        assert_eq!(seen, [10, 20, 30, 50, 80]);
        assert!(each_listed(Address::NULL, |_| panic!("an empty list")));
        nodes[3].left = place(&nodes, 0);
        assert!(!each_listed(Address::new(place(&nodes, 0)), |_| ()));
    }
}
