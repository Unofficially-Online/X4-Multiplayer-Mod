//! What a script put off keeps of its event, and the ways out of our stub in X4's check.
extern crate std;

use std::boxed::Box;
use std::vec;

use x4::data::{cue, script};
use x4::{Address, Cell};

use super::aimed::{HIT, Meant, hearing};
use super::looks::{
    ANSWER_IS_OBJECT, GIVEN, Known, Later, MOST, Same, WAYS, divide, give, is_of_a_course, of_events,
};
use super::truths::{Nodes, Truths, numbered};
use super::values;

/// A jump to an address anywhere, as the stub ends with, in bytes.
const JUMP: usize = 14;

/// Memory that stays, holding `words`; its address.
fn stays(words: &[u64]) -> Address {
    Address::new(Box::leak(words.to_vec().into_boxed_slice()).as_ptr() as usize)
}

/// A way as X4 walks it: `next` of `many` properties is the next one, and its answer goes to `to`.
fn way(next: u64, many: u64, to: Address) -> Address {
    stays(&[0, many, next, 0, 0, to.value() as u64, 0])
}

/// A value is given where X4 would write its own, and the walk is done; what stands there already is no number that is counted.
/// Nobody may want it (a script that only asks whether there is one), and with more behind it on the way it is X4's.
#[test]
fn an_answer_is_given_at_the_end_of_the_way() {
    let own = [7, 120.5f64.to_bits()];
    let to = stays(&[4, 99]);
    let last = way(1, 1, to);
    assert_eq!(give(last, own), Some(GIVEN));
    assert_eq!((to.load_plain::<[u64; 2]>(), last.offset(0x30).load_plain::<u8>()), (own, 1));
    let nowhere = way(2, 2, Address::NULL);
    assert_eq!((give(nowhere, own), nowhere.offset(0x30).load_plain::<u8>()), (Some(GIVEN), 1));
    let to = stays(&[4, 99]);
    let more = way(1, 2, to);
    assert_eq!((give(more, own), to.load_plain::<[u64; 2]>()), (None, [4, 99]));
    assert_eq!(more.offset(0x30).load_plain::<u8>(), 0);
}

/// THE FAULT, by what sr06-ride did at step 802: a course on player 1's map looked into an owned sector, was put off on their PC
/// alone, and the next script put off in that step had number 1 there and 0 on the other PC. So a script of the course's file
/// is never put off, be it the one X4 made first or one made from it; one of any other file is, whatever its own name.
#[test]
fn a_course_on_a_map_never_waits() {
    assert_ne!(numbered(802, 0), numbered(802, 1), "one check more before it, and it hears another's word");
    let room = 0x400;
    let of_file = |name: &'static [u8]| {
        let file = stays(&vec![0; room]);
        file.offset(script::MD_SCRIPT_NAME).store_plain::<[u64; 4]>(values::string(name));
        let first = stays(&vec![0; room]);
        first.offset(cue::MD_SCRIPT).store_plain::<Address>(file);
        let made = stays(&vec![0; room]);
        made.offset(cue::DEFINITION).store_plain::<Address>(first);
        [first, made].map(is_of_a_course)
    };
    assert_eq!(of_file(b"Guidance"), [true; 2]);
    for other in [b"NPC_State_Machines".as_slice(), b"GuidanceToOffer", b"Upkeep", b""] {
        assert_eq!(of_file(other), [false; 2]);
    }
    assert!(!is_of_a_course(stays(&vec![0; room])), "a script without a file");
}

/// Our stub in X4's read goes back at once with an answer that is given: the jump leads over the return and nothing else, and
/// it all has room before X4's own first instruction (16 bytes at most, five of them X4's).
#[test]
fn a_given_answer_goes_back_at_once() {
    let [_, _, _, given, jne, over, ret, ..] = ANSWER_IS_OBJECT;
    assert_eq!((usize::from(given), jne, over, ret), (GIVEN, 0x75, 1, 0xc3));
    assert!(ANSWER_IS_OBJECT.len() + 5 <= 16);
}

/// A script heard a signal: its object, a counted text, a counted list and nothing. The two that are counted get one more
/// holder, so that they outlive X4's own form of the event.
#[test]
fn an_event_put_off_holds_its_values() {
    let (text, list) = (stays(&[1, 0]), stays(&[3, 0]));
    let values = [[10, 77], [0x54, text.value() as u64], [0x56, list.value() as u64], [0, 0]];
    let mut script = [0; 12];
    (script[1], script[3]) = (9001, 0x4a0);
    script[4..].iter_mut().zip(values.as_flattened()).for_each(|(to, word)| *to = *word);
    let own = Later::of(stays(&script));
    assert_eq!((own.script, own.keyword), (9001, 0x4a0));
    assert_eq!(own.values[..3], values[..3]);
    own.hold();
    assert_eq!([text, list].map(|at| at.load_plain::<u64>()), [2, 4]);
}

/// THE FAULT (weighed526-0595w5a): X4's script of a player's hits looks at who was hit and is put off; what the sector's owner had
/// said of the hit was gone when it heard of it again, and each PC weighed it by its own guns. Now the script keeps that, and has it
/// while it hears once more; one that hears of something else, or of a hit nothing was said of, keeps nothing.
#[test]
fn a_hit_put_off_keeps_what_was_said_of_it() {
    let said = Meant { victim: 0x8003_ac65_7f32_5df9, aims: true, ..Meant::NONE };
    let hears = |keyword: u32| {
        let mut script = [0; 12];
        (script[1], script[3]) = (9001, keyword.into());
        Later::of(stays(&script)).meant
    };
    let kept = Cell::new([Meant::NONE; 2]);
    hearing((said, 5), || kept.set([hears(HIT), hears(HIT + 1)]));
    assert_eq!(kept.get(), [said, Meant::NONE]);
    assert_eq!(hears(HIT), Meant::NONE);
    hearing((kept.get()[0], 5), || assert_eq!(hears(HIT), said, "put off once more"));
}

/// A script that looked on its own clock has no event: whatever stands in the form stays there.
#[test]
fn a_look_keeps_no_values() {
    let own = Later::of(stays(&[0, 9001, 0, 0, 0x54, 5, 0x54, 5, 0, 0, 0, 0]));
    assert_eq!((own.script, own.keyword, own.values), (9001, 0, [[0; 2]; 4]));
}

/// Behind the stub's tail stand three jumps: all conditions true, not true, put off. Its two short jumps reach the second
/// and the third.
#[test]
fn each_way_ends_at_its_jump() {
    let [_, _, jne, off, _, _, je, not_true] = WAYS;
    assert_eq!([jne, je], [0x75, 0x74]);
    assert_eq!(4 + usize::from(off), WAYS.len() + 2 * JUMP);
    assert_eq!(WAYS.len() + usize::from(not_true), WAYS.len() + JUMP);
}

/// The checks that wait for one sector go, in their order; those that wait for another stay in theirs.
#[test]
fn checks_wait_for_their_own_sector() {
    let own = |script, sector| Later { script, sector, ..Later::of(stays(&[0; 12])) };
    let all = [own(1, 7), own(2, 9), own(3, 7), own(4, 9)].map(Cell::new);
    let now = all.each_ref().map(|_| Cell::new(own(0, 0)));
    assert_eq!(divide(&all, &now, |own| Same::One(7).has(own.sector)), 2);
    assert_eq!([&now[0], &now[1], &all[0], &all[1]].map(|own| own.get().script), [1, 3, 2, 4]);
    assert!(!Same::None.has(7) && !Same::One(7).has(9));
}

/// When owners tell no longer, what they told of a check put off is forgotten, and its number; it still waits for its turn.
#[test]
fn what_was_told_does_not_outlive_the_telling() {
    let mut nodes = Nodes::NONE;
    nodes.meet(0x10, 7);
    nodes.hear(Truths { of: 1, yes: 1 });
    let own = Later { script: 5, sector: 7, tries: 2, number: Some(9), nodes, ..Later::of(stays(&[0; 12])) };
    let after = Later { is_due: true, ..own }.untold();
    assert_eq!([own, after].map(|own| own.nodes.known(0)), [Some(true), None]);
    assert!(!after.nodes.is_some());
    assert_eq!((after.number, after.is_due), (None, false));
    assert_eq!((after.script, after.sector, after.tries), (5, 7, 2));
}

/// Only an event waits in vain: for long, and in a place somebody plays in, which has no turn.
#[test]
fn an_event_is_given_up_where_no_turn_comes() {
    let own = |keyword, is_old| Later { keyword, is_old, sector: 7, ..Later::of(stays(&[0; 12])) };
    let is_seven = |sector| sector == 7;
    assert!(own(0x63c, true).is_in_vain(is_seven));
    assert!(!own(0x63c, true).is_in_vain(|_| false));
    assert!(!own(0x63c, false).is_in_vain(is_seven));
    assert!(!own(0, true).is_in_vain(is_seven));
}

/// THE FAULT: a script on its own clock was checked again past the watch, so what its owner had told did not count, and each PC
/// took its own copy of an owned sector.
#[test]
fn whoever_checks_a_script_again_has_its_looks_watched() {
    let source = include_str!("looks.rs");
    let checked = source.matches("script_rng_md::check(").count();
    assert_eq!(checked, 1);
    assert_eq!(source.matches("watch(script.value(), || script_rng_md::check(script))").count(), checked);
}

/// A save lacks what a script heard and could not answer yet, but not what a script looks for by its own clock.
#[test]
fn a_save_lacks_events_that_wait() {
    let own = |script, keyword| Later { script, keyword, ..Later::of(stays(&[0; 12])) };
    let all = [own(1, 0), own(2, 0x63c), own(3, 0x63c), own(4, 0)].map(Cell::new);
    assert_eq!(of_events(&all, |_| false), 2);
    assert_eq!(of_events(&all, |own| own.script == 3), 1); // its script waits no longer
}

/// The busy save puts 5,000 scripts off between two carries: each is known once, and none after the carry.
#[test]
fn every_script_put_off_is_known() {
    static KNOWN: Known = Known::new();
    let scripts = || (0..MOST as u64).map(|i| i * 0x1_0001 + 7);
    assert!(MOST >= 3 * 5_000);
    for _ in 0..3 {
        for script in scripts() {
            assert_eq!(KNOWN.at(script), None);
            KNOWN.add(script, script as usize % MOST);
            assert_eq!(KNOWN.at(script), Some(script as usize % MOST));
        }
        assert!(scripts().all(|script| KNOWN.at(script) == Some(script as usize % MOST)));
        assert_eq!(KNOWN.at(8), None);
        KNOWN.clear();
        assert!(!scripts().any(|script| KNOWN.at(script).is_some()));
    }
}
