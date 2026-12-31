//! The walk's end of a quick pass (X4MP_V3_REGISTER): no ship came or went since the last pass, so its task table and
//! its agent map hold, and only the ships of the register's order were visited. Their turns, their groups and the
//! pass's hash, as `walk_finish` makes them for every ship; a ship nobody visited has no update and joins no group.
use core::mem::offset_of;

use x4::{Address, Cell};

use super::keyed_turns::keyed_cheap_fast;
use super::map_find::{map_get, union_at};
use super::state::STATE;
use super::types::{Group, MAX_BATCHES, MAX_TASKS, Task};
use super::walk_finish::{End, batch_hashes, batch_hashes_by};
use crate::perf::pipe_far::lists;
use crate::perf::pipe_path::early;
use crate::perf::sector_owner::paused::{HELD, Paused, may_sleep};
use crate::perf::v3_register::{self, Turns};

/// By task, the visited one that stands for it in this pass's groups: the pass's number and that task (itself; for a
/// leader nobody visited the first of its ships). Another number: none.
static STANDS: Cell<[(u32, u32); MAX_TASKS]> = Cell::new([(0, 0); MAX_TASKS]);
/// The quick passes' number.
static PASS: Cell<u32> = Cell::new(0);

/// The table at `base`, entry `i` of `T`.
#[inline(always)]
fn entry<T>(base: *mut T, i: u32) -> Address {
    Address::new(base as usize + i as usize * size_of::<T>())
}

/// A new pass; 0 is no pass.
fn next_pass() -> u32 {
    let mut pass = PASS.get().wrapping_add(1);
    if pass == 0 {
        STANDS.fill((0, 0));
        pass = 1;
    }
    PASS.set(pass);
    pass
}

/// The task that stands for leader `leader` in pass `pass`; `i`, the first that asks, when nobody does yet.
#[inline]
fn stand_in(pass: u32, leader: u32, i: u32) -> u32 {
    let (of, by) = STANDS.at(leader as usize);
    if of == pass {
        return by;
    }
    STANDS.set_at(leader as usize, (pass, i));
    i
}

/// Every task without a next one in its group (the walk writes that; a quick pass had none).
pub(super) fn unlink_all(t: u32) {
    for i in 0..t {
        entry(STATE.tables.tasks.get(), i).offset(offset_of!(Task, next)).store_plain::<u32>(u32::MAX);
    }
}

/// The pass over `t` tasks laid out from its visits; None: a visited ship has no key, and everybody is laid out.
pub(super) fn finish(t: u32) -> Option<End> {
    let order = v3_register::order();
    let n = v3_register::visits(t);
    let pass = next_pass();
    if !alone(order, n, pass) {
        return None;
    }
    let now = u64::from(STATE.now.get());
    let (members, full) = turns_and_leaders(order, n, pass, now, early::tick() % now.max(1));
    super::dock_group::merge(t);
    let (groups, largest) = groups_of(order, n);
    let hash = if lists::as_before(n) { batch_hashes_by(v3_register::hash) } else { batch_hashes() };
    Some(End { unmapped: 0, members, full, groups, largest, hash })
}

/// Each of the `n` visited tasks in a group of its own; false: one has no key.
fn alone(order: Option<Address>, n: u32, pass: u32) -> bool {
    for s in 0..n {
        let i = v3_register::task_of(order, s);
        let at = entry(STATE.tables.tasks.get(), i);
        if at.offset(offset_of!(Task, mapped)).load_plain::<u8>() == 0 {
            return false;
        }
        entry(STATE.tables.parent.get(), i).store_plain::<u32>(i);
        STANDS.set_at(i as usize, (pass, i));
        at.offset(offset_of!(Task, next)).store_plain::<u32>(u32::MAX);
    }
    true
}

/// Whether each visited task is updated cheaply in turn `turn` of `now`, and those of one leader in one group:
/// (formation members, full updates).
fn turns_and_leaders(order: Option<Address>, n: u32, pass: u32, now: u64, turn: u64) -> (u64, u32) {
    let tables = &STATE.tables;
    let task = |i: u32| entry(tables.tasks.get(), i);
    let key_of = |i: u32| entry(tables.ids.get(), i).load_plain::<u64>();
    let parents = entry(tables.parent.get(), 0);
    let mut far = [false; MAX_BATCHES];
    for (b, far) in far.iter_mut().enumerate().take(STATE.pass_batches.get() as usize) {
        let batch = STATE.jobs.at(b).batch;
        *far = batch != 0 && Address::new(batch).load_plain::<u8>() != 0;
    }
    let (mut members, mut full) = (0u64, 0u32);
    let mut turns = Turns::begin();
    let mut paused = Paused::begin();
    for s in 0..n {
        let i = v3_register::task_of(order, s);
        let at = task(i);
        let leader = entry(tables.leaders.get(), i).load_plain::<usize>();
        let in_wing = leader != 0;
        let leader = match leader {
            0 => None,
            own if own == at.load_plain::<usize>() => Some(i),
            other => map_get(other),
        };
        members += u64::from(leader.is_some());
        let far = far[usize::from(at.offset(offset_of!(Task, batch)).load_plain::<u16>())];
        let key = if far {
            match leader.map(key_of) {
                Some(key) if key != 0 => key,
                _ => key_of(i),
            }
        } else {
            0
        };
        let agent = at.load_plain::<usize>();
        let waits = if far { keyed_cheap_fast(key, 1, now, turn) } else { 0 };
        let cheap = if far && paused.holds(agent) {
            HELD
        } else if far {
            u8::from(waits != 0 || paused.keeps(agent) || paused.rests(agent, key, in_wing))
        } else {
            paused.near(agent)
        };
        at.offset(offset_of!(Task, cheap)).store_plain::<u8>(cheap);
        full += u32::from(cheap == 0);
        // By its own turn: a sleeper is visited then, wherever its ship lies. One that stays as it is does not sleep.
        let left = turns.leaves(i, far, key, may_sleep(waits != 0, cheap));
        if let Some(leader) = leader
            && leader != i
            && !left
        {
            union_at(parents, i, stand_in(pass, leader, i));
        }
    }
    turns.done();
    paused.done();
    (members, full)
}

/// The groups of the visited tasks, as `walk_finish::groups_build` makes them of all: (how many, the largest).
fn groups_of(order: Option<Address>, n: u32) -> (u32, u32) {
    let tables = &STATE.tables;
    let leaving = v3_register::leaving();
    let (mut g, mut largest) = (0u32, 0u32);
    for s in 0..n {
        let i = v3_register::task_of(order, s);
        let at = entry(tables.tasks.get(), i);
        let full = u32::from(at.offset(offset_of!(Task, cheap)).load_plain::<u8>() == 0);
        let up = entry(tables.parent.get(), i);
        let p = up.load_plain::<u32>();
        if p == i {
            entry(tables.root_group.get(), i).store_plain::<u32>(g);
            let count = u32::from(!(leaving && v3_register::left(i)));
            entry(tables.groups.get(), g).store_plain(Group { first: i, last: i, count, pad: full });
            largest = largest.max(1);
            g += 1;
            continue;
        }
        // ascending: the root of a smaller task is final
        let root = entry(tables.parent.get(), p).load_plain::<u32>();
        if root != p {
            up.store_plain::<u32>(root);
        }
        let of = entry(tables.groups.get(), entry(tables.root_group.get(), root).load_plain::<u32>());
        let mut group = of.load_plain::<Group>();
        entry(tables.tasks.get(), group.last).offset(offset_of!(Task, next)).store_plain::<u32>(i);
        group.last = i;
        group.count = group.count.max(1) + 1;
        group.pad += full;
        largest = largest.max(group.count);
        of.store_plain(group);
    }
    (g, largest)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec;
    use std::vec::Vec;

    use super::super::state::lock_state;
    use super::super::tables_make::tables;
    use super::super::types::{JOB_EMPTY, Job, List};
    use super::super::walk_finish::{
        groups_build, leaders_and_turns_with_turn, map_and_unkeyed_with_all, map_open,
    };
    use super::*;

    /// Ships.
    const SHIPS: u32 = 900;

    /// The groups the tables hold: each one's tasks in its order, its size and its full updates.
    fn groups(n: u32) -> Vec<(Vec<u32>, u32, u32)> {
        let of = |g: u32| {
            let group = entry(STATE.tables.groups.get(), g).load_plain::<Group>();
            let (mut tasks, mut i) = (vec![], group.first);
            while i != u32::MAX {
                tasks.push(i);
                i = entry(STATE.tables.tasks.get(), i).offset(offset_of!(Task, next)).load_plain::<u32>();
            }
            assert_eq!(tasks.last(), Some(&group.last));
            (tasks, group.count, group.pad)
        };
        (0..n).map(of).collect()
    }

    /// Every task's cheap flag.
    fn cheap() -> Vec<u8> {
        let at = |i| entry(STATE.tables.tasks.get(), i).offset(offset_of!(Task, cheap));
        (0..SHIPS).map(|i| at(i).load_plain::<u8>()).collect()
    }

    /// All ships visited: the turns, the groups and their order are `walk_finish`'s. Only some visited: each of them
    /// has the turn it has there, and is with the visited ships of its own leader, the leader visited or not.
    #[test]
    fn a_quick_pass_groups_the_visited_ships_as_the_whole_walk_does() {
        let _state = lock_state();
        assert!(tables());
        let batches: Vec<[u64; 8]> = (0..3).map(|b| [u64::from(b != 1), 0, 0, 0, 0, 0, 0, 0]).collect();
        let agents = vec![[0u64; 4]; SHIPS as usize + 1];
        let agent = |i: u32| agents[i as usize].as_ptr() as usize;
        for (b, batch) in batches.iter().enumerate() {
            let first = b as u32 * SHIPS / 3;
            let job = Job {
                batch: batch.as_ptr() as usize,
                first,
                count: SHIPS / 3,
                ordinal: b as u32 + 1,
                ..JOB_EMPTY
            };
            STATE.jobs.set_at(b, job);
        }
        STATE.pass_batches.set(3);
        // formations over the border of batches, their leaders before, among and behind their ships; one leader (the
        // last Agent) that is not in the pass
        let leader = |i: u32| match i % 9 {
            0..=2 => None,
            3 | 4 => Some((i * 7 + 13) / 27 * 27 % SHIPS),
            5 => Some((i + 400) / 27 * 27 % SHIPS),
            6 => Some(SHIPS),
            _ => Some(i / 27 * 27),
        };
        let leader = |i: u32| if i % 27 == 0 { Some(i) } else { leader(i) };
        for i in 0..SHIPS {
            entry(STATE.tables.tasks.get(), i).store_plain(Task {
                agent: agent(i),
                node: 0,
                list: List { head: 0, size: 0 },
                next: u32::MAX,
                batch: (i / (SHIPS / 3)) as u16,
                cheap: 0,
                mapped: 1,
            });
            entry(STATE.tables.ids.get(), i)
                .store_plain::<u64>(u64::from(i + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            entry(STATE.tables.leaders.get(), i).store_plain::<usize>(leader(i).map_or(0, agent));
        }
        for turn in 0..12 {
            unlink_all(SHIPS);
            map_open(SHIPS);
            assert_eq!(map_and_unkeyed_with_all(SHIPS, true), 0);
            let counts = leaders_and_turns_with_turn(SHIPS, 12, turn);
            let (n, largest) = groups_build(SHIPS);
            let (whole, turns) = (groups(n), cheap());

            let pass = next_pass();
            assert!(alone(None, SHIPS, pass));
            assert_eq!(turns_and_leaders(None, SHIPS, pass, 12, turn), counts);
            assert_eq!(groups_of(None, SHIPS), (n, largest));
            assert!(groups(n) == whole && cheap() == turns);

            let visited = |i: u32| turns[i as usize] == 0 || (i * 31 + turn as u32) % 7 < 2;
            let order: Vec<u32> = (0..SHIPS).filter(|&i| visited(i)).collect();
            let at = Some(Address::new(order.as_ptr() as usize));
            let pass = next_pass();
            assert!(alone(at, order.len() as u32, pass));
            let (_, full) = turns_and_leaders(at, order.len() as u32, pass, 12, turn);
            assert_eq!((full, cheap() == turns), (counts.1, true));
            let (n, _) = groups_of(at, order.len() as u32);
            let some = groups(n);
            let mut of = vec![u32::MAX; SHIPS as usize];
            for (g, (tasks, count, full)) in some.iter().enumerate() {
                assert_eq!(*count as usize, tasks.len());
                assert_eq!(*full as usize, tasks.iter().filter(|&&i| turns[i as usize] == 0).count());
                assert!(tasks.is_sorted() && tasks.iter().all(|&i| visited(i)));
                for &i in tasks {
                    of[i as usize] = g as u32;
                }
            }
            assert_eq!(some.iter().map(|(tasks, ..)| tasks.len()).sum::<usize>(), order.len());
            for &i in &order {
                for &j in &order {
                    let together =
                        |i, j| leader(i) != Some(SHIPS) && leader(i).is_some() && leader(i) == leader(j);
                    if together(i, j) {
                        assert_eq!(of[i as usize], of[j as usize], "ships {i} and {j}, turn {turn}");
                    }
                }
            }
        }
    }
}
