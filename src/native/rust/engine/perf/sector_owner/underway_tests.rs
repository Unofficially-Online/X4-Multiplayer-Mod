//! Tests of who goes on by one PC's word, and how long.
use x4::Address;
use x4::data::npc;

use super::Decides;
use super::underway::{
    self, Held, along, arrived, cuts, ends, forget, held, is_left_out, is_on_a_way, is_time, key_of,
    says_it_again, sent_off, sets_off, stands_everywhere, takes, teller, to_cut,
};

/// See `underway::to_end`, where nothing is due before somebody is let go.
fn to_end(is_there: impl Fn(u32) -> bool) -> Option<Held> {
    underway::to_end(is_there, |_| false)
}

/// What stands for a slot is no sector, and the other way round.
#[test]
fn a_word_is_no_sector() {
    assert_eq!(teller(key_of(1)), Some(1));
    assert_eq!(teller(key_of(2)), Some(2));
    for key in [0, 1, 0xc_10e4, u64::MAX] {
        assert_eq!(teller(key), None);
    }
}

/// Whoever walks stands when that has ended, and nobody is said to stand before all that was told has come.
#[test]
fn nobody_is_let_go_on_a_way() {
    assert!(!is_time(2_847, false, 2_848));
    assert!(!is_time(2_847, true, 4_000));
    assert!(is_time(2_847, false, 2_887));
}

/// THE FAULT, near10-jump: somebody sent off just before the border was told to stand still. They are kept, and told to walk behind
/// it; once each. Who walked, or came over a border, begins their clip anew.
#[test]
fn who_is_told_of_goes_on() {
    forget();
    assert!(takes([5, 75], 0x52_905, 1, true, false) && takes([6, 76], 0x52_905, 1, false, false));
    assert!(held(5).is_some_and(|own| own.slot == 1 && own.before == 0x52_905) && held(7).is_none());
    sets_off(5);
    sets_off(5);
    // THE FAULT, hulls42-dfw, 4,800: where they are on their way is each PC's own, and the census read it. Nobody else is left out.
    let person = |runtime: u64| [0, runtime];
    let (one, other) = (person(5), person(7));
    let at = |own: &[u64; 2]| Address::new(own.as_ptr().expose_provenance());
    let kind = npc::global::VTABLE.rva;
    assert!(
        is_left_out(at(&one), kind) && !is_left_out(at(&other), kind) && !is_left_out(at(&one), kind + 8)
    );
    assert!(ends(5) && !ends(5) && held(5).is_none() && !is_left_out(at(&one), kind));
    assert!(!ends(6));
    assert!(takes([8, 78], 0x52_905, 2, false, false));
    sets_off(8);
    assert!(ends(8));
    assert!(takes([9, 79], 0x52_905, 2, false, true) && to_cut().is_some());
    cuts(9);
    assert!(held(9).is_none() && to_cut().is_none());
    forget();

    // THE FAULT, near14-shot: their teller, in slot 1, said that they stand, and they still walked on the PC of slot 2.
    let is_there = |slot| slot <= 2;
    assert!(takes([10, 80], 0x52_905, 1, false, false) && to_end(is_there).is_none());
    arrived(10, 1, 0, false);
    assert!(to_end(is_there).is_none() && to_end(|slot| slot == 1).is_some());
    arrived(10, 2, 0, true);
    assert_eq!(to_end(is_there).map(|own| own.runtime), Some(10));
    // Sent off again by a script every PC runs, or told to walk by their teller: all wait once more.
    sets_off(10);
    assert!(to_end(is_there).is_none());
    arrived(10, 1, 0, false);
    assert!(to_end(is_there).is_some());
    sent_off(10);
    arrived(10, 2, 0, false);
    assert!(to_end(is_there).is_none());
    arrived(10, 1, 0, false);
    assert!(to_end(is_there).is_some() && ends(10) && to_end(is_there).is_none());

    // THE FAULT, tales62, 2,448: nobody of the crew walked while they were held. They are let go like the others, and `ends` says
    // that they only stood. That `persons::go_on` has them come into X4's crowd anew all the same is not tested here: it looks
    // for them in X4's registry, which no unit test has (`sown_cg_stood` says it in a game).
    assert!(takes([12, 82], 0x52_905, 1, false, false) && to_end(is_there).is_none());
    [1, 2].into_iter().for_each(|slot| arrived(12, slot, 0, false));
    assert_eq!(to_end(is_there).map(|own| own.runtime), Some(12));
    assert!(!ends(12) && held(12).is_none() && to_end(is_there).is_none());

    // THE FAULT, rooms63-cross, 9,087: they were let go on a floor that was each PC's own. All PCs say it once more, when they have
    // it, and nobody is let go before; who is sent off meanwhile has all of them say it from the beginning.
    assert!(takes([13, 83], 0x52_905, 1, true, false));
    let say = || [1, 2].into_iter().for_each(|slot| arrived(13, slot, 0, false));
    let stands = || held(13).is_some_and(|own| stands_everywhere(&own, is_there));
    say();
    assert!(stands() && underway::to_end(is_there, |own| !own.again).is_none());
    assert!(says_it_again(13) && !stands() && held(13).is_some_and(|own| own.again));
    sets_off(13); // on the PC of slot 2 they stand still, as it has said
    assert!(!stands() && held(13).is_some_and(|own| !own.again));
    arrived(13, 1, 0, false);
    assert!(stands() && says_it_again(13));
    sent_off(13);
    assert!(!stands() && held(13).is_some_and(|own| !own.again));
    say();
    assert!(says_it_again(13));
    say();
    assert_eq!(underway::to_end(is_there, |own| !own.again).map(|own| own.runtime), Some(13));
    assert!(ends(13));

    // X4 tells the scripts of a way's end one step after it: a PC says that somebody stands one look later, also when a script has
    // just put them at the end.
    let looks = |is_now| held(11).is_some_and(|own| is_on_a_way(own, is_now));
    assert!(takes([11, 81], 0x52_905, 1, false, false));
    assert_eq!([false, true, false, false].map(looks), [false, true, true, false]);
    sent_off(11);
    assert_eq!([false, false].map(looks), [true, false]);
    forget();
}

/// THE FAULT, r49-0545f, 1,324: somebody sent off beside one who was held walked otherwise on each PC. They go on by that word,
/// but not where a sector has an owner, whose word counts already, nor where nobody is held.
#[test]
fn who_is_sent_off_beside_one_of_them_goes_along() {
    assert_eq!(along(Decides::Everyone, Some(key_of(2))), Some(2));
    assert_eq!(along(Decides::Everyone, None), None);
    assert_eq!(along(Decides::Everyone, Some(0xc_039b)), None);
    for decides in [Decides::Here, Decides::Elsewhere] {
        assert_eq!(along(decides, Some(key_of(1))), None);
    }
}
