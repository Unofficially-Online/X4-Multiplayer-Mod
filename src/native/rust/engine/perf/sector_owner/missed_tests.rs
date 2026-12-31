//! Tests of the steps a sector's ships make up for behind their owner's last turn.
extern crate std;

use std::vec;
use std::vec::Vec;

use x4::data::{pathing_batch, pathing_list_node, pathing_manager};
use x4::{Address, Cell, lockstep};

use super::flies;
use super::missed::{Behind, heard, is_full, pace, said, steps_of, turn_ago};
use crate::determinism::navigation::path_parallel::alone::{Pass, near_ones};

/// The owner says how many go in one, by how many ships there are: 300 updates in a step, but 3 to 4 steps.
#[test]
fn as_many_steps_as_fit() {
    let all = [0, 1, 75, 76, 100, 101, 146, 150, 151, 500].map(pace);
    assert_eq!(all, [4, 4, 4, 3, 3, 3, 3, 3, 3, 3]);
}

/// What the record says is heard as it was said, whatever step it is, beside what `flies` says in the same number.
#[test]
fn the_record_says_from_when_they_are() {
    for tick in [40, 5_000, 0xff_ffff + 9, 0x3ff_ffff_ffff] {
        for behind in [1, 7, 39] {
            let number = said(tick - behind, 3, tick);
            assert_eq!(heard(number, tick), Some((tick - behind, 3)));
            assert_eq!(number & ((1 << 33) - 1), 0);
            for flown in [flies::says_so(number), flies::says_so(1 << 32 | 700)] {
                assert_eq!(flown, flies::says_so(number | u64::from(flown) << 32));
            }
        }
    }
    assert_eq!(heard(0, 900), None, "it stood");
    assert_eq!(heard(1 << 32 | 700, 900), None);
    assert_eq!(heard(said(900, 2, 900), 900), None, "nobody missed a step");
    assert_eq!(said(901, 2, 900), 0);
}

/// However far behind they are and however many go in one: they are level in the step all PCs worked out, not one
/// before it, and never fly a step that has not been.
#[test]
fn they_are_level_when_it_was_said() {
    for pace in 2..=4 {
        for missed in 1..=120 {
            let own = Behind { place: 3, told: 1_000, since: 1_000 + missed, pace };
            let level = own.levels_at();
            assert_eq!(own.flown_by(own.since), 0);
            let mut before = 0;
            for tick in own.since + 1..=level {
                let now = own.flown_by(tick);
                assert!(now > before && now - before <= pace && own.told + now <= tick);
                assert_eq!(own.told + now == tick, tick == level, "{own:?} after {tick}");
                before = now;
            }
            assert_eq!(own.flown_by(level + 1), level + 1 - own.told, "and it stays so");
        }
    }
}

/// A ship that came in meanwhile missed only what was after that, or nothing.
#[test]
fn who_came_later_flies_less() {
    let all =
        [None, Some(90), Some(100), Some(102), Some(104), Some(110)].map(|came| steps_of([100, 104], came));
    assert_eq!(all, [4, 4, 4, 2, 0, 0]);
}

/// A far ship gets in the steps it missed what it had in them on its owner's PC: the full update in the one step of twelve that
/// goes by its key. One X4 flies in every step has it in each, and so does a far one without a key.
#[test]
fn a_far_ship_has_its_own_turns() {
    let pass = |turn: u64| Pass { number: turn - 1, turn, every: 12, dt: 0.03, time: turn as f64 };
    let missed = 1_001..=1_044;
    for key in [1, 0x8de3f, 0x12_d32a, u64::MAX] {
        let full = missed.clone().filter(|&turn| is_full(true, key, pass(turn))).collect::<Vec<_>>();
        assert!((3..=4).contains(&full.len()), "{full:?}");
        assert!(full.iter().all(|turn| turn % 12 == lockstep::mix(key) % 12), "{full:?}");
        assert!(missed.clone().all(|turn| is_full(false, key, pass(turn))));
    }
    assert!(missed.clone().all(|turn| is_full(true, 0, pass(turn))));
    let unknown = |turn| Pass { every: 0, ..pass(turn) };
    assert!(!missed.clone().any(|turn| is_full(true, 9, unknown(turn))), "nobody knows whose turn it was");
}

/// The step a ship had its last full update in is the last one of its own, and not further back than a round of the far ones;
/// when nobody knows whose turn it was it is the last step.
#[test]
fn the_last_turn_of_a_ship_is_found() {
    let known = |every: u64| {
        move |tick: u64| {
            (tick > 990).then_some(Pass { number: tick, turn: tick + 5, every, dt: 0.03, time: 1.0 })
        }
    };
    for key in [1, 0x8de3f, 0x12_d32a, u64::MAX] {
        let ago = turn_ago(true, key, 1_010, known(12));
        assert!(ago < 12 && (1_010 - ago + 5) % 12 == lockstep::mix(key) % 12, "{key:x}: {ago}");
        assert_eq!([turn_ago(false, key, 1_010, known(12)), turn_ago(true, key, 1_010, known(0))], [0; 2]);
    }
    assert_eq!(turn_ago(true, 1, 1_010, |_| None), 0);
}

/// Of the two lists X4 keeps, the ships of the batches it updates in every step, in their order; an empty batch has none.
#[test]
fn x4s_near_ones_in_their_order() {
    let block = |words: usize| (0..words).map(|_| Cell::new(0_u64)).collect::<Vec<_>>();
    let at = |own: &[Cell<u64>]| Address::new(own.as_ptr() as usize);
    let manager = block(0x400);
    // A batch's nodes: its end, and one for each ship.
    let ring = |agents: &[u64]| {
        let nodes = (0..=agents.len()).map(|_| block(4)).collect::<Vec<_>>();
        for (which, node) in nodes.iter().enumerate() {
            let next = at(&nodes[(which + 1) % nodes.len()]);
            at(node).offset(8).store_plain::<Address>(next);
            if let Some(agent) = which.checked_sub(1).map(|own| agents[own]) {
                at(node).offset(pathing_list_node::proposed::AGENT).store_plain::<u64>(agent);
            }
        }
        nodes
    };
    let kinds = [vec![(0_u8, vec![5, 6]), (1, vec![7]), (0, vec![])], vec![(3, vec![8]), (0, vec![9])]];
    let mut kept = Vec::new();
    for (list, batches) in kinds.iter().enumerate() {
        let own = block(batches.len() * 4);
        for (which, (kind, agents)) in batches.iter().enumerate() {
            let batch = at(&own).offset(which * 0x20);
            let nodes = ring(agents);
            batch.store_plain::<u8>(*kind);
            batch.offset(8).store_plain::<u64>(agents.len() as u64);
            batch.offset(pathing_batch::proposed::SENTINEL).store_plain::<Address>(at(&nodes[0]));
            kept.push(nodes);
        }
        let first = at(&manager).offset(list * 0x18);
        first.offset(pathing_manager::BATCHES).store_plain::<Address>(at(&own));
        first
            .offset(pathing_manager::BATCHES_END)
            .store_plain::<Address>(at(&own).offset(batches.len() * 0x20));
        kept.push(vec![own]);
    }
    let mut found = Vec::new();
    near_ones(at(&manager), |agent| found.push(agent.value()));
    assert_eq!(found, [5, 6, 9]);
}
