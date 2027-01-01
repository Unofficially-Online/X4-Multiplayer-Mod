//! A state that an event names begins with that event, whatever the part has played before.
extern crate std;
use std::vec::Vec;

use x4::Address;
use x4::data::named_animation_state::proposed as of_state;
use x4::data::{animation_stage, animation_timeline};

use super::stages::{Played, frees, is_light, is_passed_over, played, sum, word};

/// The names of two states: a bay stores a drone, a bay opens.
const STORES: u64 = 0x5703_e5d0;
/// See `STORES`.
const OPENS: u64 = 0x09e4_5a11;

/// A stage: words up to and with its length.
type Stage = [u64; animation_stage::proposed::LENGTH / 8 + 1];

/// A stage of the state `state`, `length` seconds long.
fn stage(state: u64, length: f32) -> Stage {
    let mut own: Stage = [0; animation_stage::proposed::LENGTH / 8 + 1];
    own[0] = state;
    own[animation_stage::proposed::LENGTH / 8] = length.to_bits().into();
    own
}

/// A sequence that began to play `stages` at `start`. Up to four of them are in the sequence itself, as X4 has it.
struct Sequence {
    words: [u64; animation_timeline::proposed::SIZE as usize / 8],
    _elsewhere: Vec<u64>,
}

impl Sequence {
    fn new(start: f64, stages: &[&Stage], is_inside: bool) -> Self {
        let list: Vec<u64> = stages.iter().map(|&own| own.as_ptr() as u64).collect();
        let mut words = [0; animation_timeline::proposed::SIZE as usize / 8];
        words[animation_timeline::START / 8] = start.to_bits();
        words[animation_timeline::proposed::STAGE_COUNT / 8] = stages.len() as u64;
        words[animation_timeline::STAGE_STORAGE / 8] = if is_inside { 4 } else { 16 };
        let first = animation_timeline::proposed::STAGES / 8;
        if is_inside {
            words[first..first + list.len()].copy_from_slice(&list);
        } else {
            words[first] = list.as_ptr() as u64;
        }
        Self { words, _elsewhere: list }
    }

    fn at(&mut self) -> Address {
        Address::new(self.words.as_mut_ptr() as usize)
    }

    fn count(&self) -> u64 {
        self.words[animation_timeline::proposed::STAGE_COUNT / 8]
    }
}

/// A state: what X4 looks at. `answers` and `goes_on`: it has events it answers, and states behind it.
fn state(name: u64, plays: bool, again: bool, [answers, goes_on]: [bool; 2]) -> [u64; 16] {
    let mut own = [0; 16];
    own[0] = name;
    own[of_state::STAGE / 8] = plays.into();
    own[of_state::AGAIN / 8] = again.into();
    own[of_state::RESPONSES_END / 8] = answers.into();
    own[of_state::TRANSITIONS_END / 8] = goes_on.into();
    own
}

fn address(of: &[u64; 16]) -> Address {
    Address::new(of.as_ptr() as usize)
}

/// near23-fly-shot, 2,813: one PC's bay has stored a drone last, 13.4 s before, the other's has opened last. An event names the
/// storing. Behind it X4 has nothing to wait for on either, and goes on with the event on both.
#[test]
fn a_bay_stores_from_the_event_on_whatever_it_did_last() {
    const NOW: f64 = 4730.94;
    let next = state(STORES, true, false, [true, true]);
    let (stores, opens) = (stage(STORES, 13.37), stage(OPENS, 2.5));
    for is_inside in [true, false] {
        let mut stored = Sequence::new(4704.2, &[&stores], is_inside);
        let had = played(stored.at(), STORES).expect("one stage");
        assert!(had.has_it && had.ends < NOW);
        let behind = frees(stored.at(), address(&next), had, NOW).expect("it would have begun in the past");
        assert!((13.3..13.4).contains(&behind), "{behind}");
        assert_eq!(stored.count(), 0);
        assert_eq!(played(stored.at(), STORES), None);

        let mut opened = Sequence::new(4700.0, &[&opens], is_inside);
        let had = played(opened.at(), STORES).expect("one stage");
        assert!(!had.has_it);
        assert_eq!(frees(opened.at(), address(&next), had, NOW), None);
        assert_eq!(opened.count(), 1, "X4 goes on by itself there");
    }
}

/// What still runs is not cut off, and X4 waits for it as before; so does what ends in this very moment, or lasts no time.
#[test]
fn what_runs_or_just_ended_stays() {
    let next = state(STORES, true, false, [true, true]);
    let (long, none) = (stage(STORES, 10.0), stage(STORES, 0.0));
    for (start, own, now) in [(100.0, &long, 105.0), (100.0, &long, 110.0), (100.0, &none, 100.0)] {
        let mut sequence = Sequence::new(start, &[own], true);
        let had = played(sequence.at(), STORES).expect("one stage");
        assert_eq!(frees(sequence.at(), address(&next), had, now), None);
        assert_eq!(sequence.count(), 1);
    }
    let opens = stage(OPENS, 5.0);
    let mut two = Sequence::new(100.0, &[&long, &opens], true);
    assert_eq!(played(two.at(), STORES), Some(Played { ends: 115.0, has_it: true }));
    let had = played(two.at(), STORES).expect("two stages");
    assert_eq!(frees(two.at(), address(&next), had, 112.0), None, "the second one runs");
}

/// A state that plays nothing leaves the part as it stands, so its last stage must stay; and where X4 goes on in any case nothing
/// is needed.
#[test]
fn a_state_without_a_stage_changes_nothing() {
    let stores = stage(STORES, 1.0);
    for next in [state(STORES, false, false, [true, true]), state(STORES, true, true, [true, true])] {
        let mut sequence = Sequence::new(100.0, &[&stores], true);
        let had = played(sequence.at(), STORES).expect("one stage");
        assert_eq!(frees(sequence.at(), address(&next), had, 200.0), None);
        assert_eq!(sequence.count(), 1);
    }
}

/// X4 picks once more only behind a state that answers nothing and has others behind it.
#[test]
fn a_state_that_only_leads_on_is_passed_over() {
    let is = |has| is_passed_over(address(&state(STORES, true, false, has)));
    assert!(is([false, true]));
    assert!(!is([true, true]) && !is([false, false]) && !is([true, false]));
}

/// Another bay, state, time or step is another sum.
#[test]
fn the_sum_says_which_and_from_when() {
    let own = sum(7, STORES, 100.0, 9);
    for other in [
        sum(8, STORES, 100.0, 9),
        sum(7, OPENS, 100.0, 9),
        sum(7, STORES, 100.1, 9),
        sum(7, STORES, 100.0, 8),
    ] {
        assert_ne!(own, other);
    }
}

/// The 13 bits by which the tests' logs had the six (0fef and 007b, 008b and 0bc2 among them), and no other state is one.
#[test]
fn only_six_states_are_lights() {
    let [comes, is_on] = [0xec6e_0d24_39a4_2fef, 0xd84f_062d_0377_207b];
    let [goes_out, is_out] = [0x765c_bf40_a3da_c08b, 0x6259_54a3_b081_6bc2];
    let all = [comes, is_on, goes_out, is_out];
    assert_eq!(all.map(|own| word(own, [false; 3])), [0x0fef, 0x007b, 0x008b, 0x0bc2]);
    assert!(all.into_iter().chain([0x3e17_740c_65cc_af88, 0xa785_a686_ae4d_fbeb]).all(is_light));
    assert!(![STORES, OPENS, 0, comes & 0x1fff, is_out & 0x1fff].into_iter().any(is_light));
}

#[test]
fn a_line_says_which_state_and_whether_the_bay_is_new() {
    assert_eq!(word(STORES, [false; 3]), 0x05d0);
    assert_eq!(word(OPENS, [true, false, false]), 0x9a11);
    assert_eq!(word(OPENS, [false, true, false]), 0x5a11);
    assert_eq!(word(OPENS, [false, false, true]), 0x3a11);
    assert_ne!(word(STORES, [true; 3]), word(OPENS, [true; 3]));
}
