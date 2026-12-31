//! Whose membership ends at a border, with Agents and formations of our own.
extern crate std;

use std::boxed::Box;

use x4::Address;
use x4::data::{formation, navigation_agent};

use super::wings::{forget_banks, next};
use crate::determinism::navigation::path_parallel::fast_cheap::AGENT_FORMATION_PARENT;

/// Bytes of an Agent, as words.
const AGENT: usize = 0xf90 / 8;

/// Three Agents, the list of the formation of the first one, and that formation.
struct Wing {
    agents: [[u64; AGENT]; 3],
    list: [u64; 3],
    formation: [u64; 16],
}

impl Wing {
    /// The first Agent leads the others.
    fn new() -> Box<Self> {
        let mut own = Box::new(Self { agents: [[0; AGENT]; 3], list: [0; 3], formation: [0; 16] });
        let formation = own.formation.as_ptr() as u64;
        for at in 0..3 {
            own.list[at] = own.agent(at).value() as u64;
            let field = if at == 0 { AGENT_FORMATION_PARENT } else { navigation_agent::FORMATION };
            own.agents[at][field / 8] = formation;
        }
        own.has(3);
        own
    }

    /// The Agent `at`.
    fn agent(&self, at: usize) -> Address {
        Address::new(self.agents[at].as_ptr() as usize)
    }

    /// The formation has the first `count` members.
    fn has(&mut self, count: usize) {
        let from = self.list.as_ptr() as u64;
        self.formation[formation::MEMBERS / 8] = from;
        self.formation[formation::MEMBERS / 8 + 1] = from + 8 * count as u64;
    }
}

/// A leader that crosses lets its wingmen go one by one, the last one first; a wingman that crosses leaves alone.
#[test]
fn who_leaves_when_a_ship_crosses() {
    let mut wing = Wing::new();
    let [leader, first, second] = [0, 1, 2].map(|at| wing.agent(at));
    let all = |_: Address, _: Address| true;
    assert_eq!(next(leader, &all), Some(second));
    assert_eq!(next(first, &all), Some(first));
    wing.has(2);
    assert_eq!(next(leader, &all), Some(first));
    wing.has(1);
    assert_eq!(next(leader, &all), None, "a leader alone has nobody to let go");
    wing.agents[0][AGENT_FORMATION_PARENT / 8] = 0;
    assert_eq!(next(leader, &all), None);
}

/// Where a border comes to lie between them, only those on the other side leave.
#[test]
fn only_those_across_the_border_leave() {
    let wing = Wing::new();
    let [leader, first, second] = [0, 1, 2].map(|at| wing.agent(at));
    let across = |from: Address, to: Address| (from == second) != (to == second);
    assert_eq!(next(leader, &across), Some(second));
    assert_eq!(next(first, &across), None);
    assert_eq!(next(second, &across), Some(second));
}

/// What the last steps wrote of the formation is gone, and nothing beside it.
#[test]
fn nothing_of_the_formation_is_left() {
    let mut own = Box::new([u64::MAX; AGENT]);
    forget_banks(Address::new(own.as_mut_ptr() as usize));
    let banks = navigation_agent::FORMATION_BANKS / 8..navigation_agent::FORMATION_BANKS / 8 + 24;
    for (at, word) in own.iter().enumerate() {
        let wanted = match at {
            _ if banks.contains(&at) => 0,
            0x1e6 => u64::MAX << 16, // 0xf30 and 0xf31
            _ => u64::MAX,
        };
        assert_eq!(*word, wanted, "{at:#x}");
    }
}
