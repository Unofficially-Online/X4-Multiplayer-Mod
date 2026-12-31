//! Which commands of a script are carried out, and which X4 finds nobody for.
use super::Decides;
use super::commands::{Fate, Runs, fate, side};

/// On one side of a border everything is as in X4.
#[test]
fn a_command_on_one_side_is_x4s() {
    assert_eq!(fate(Runs::Everyone, Decides::Everyone), Fate::X4s);
    assert_eq!(fate(Runs::Here, Decides::Here), Fate::X4s);
    assert_eq!(fate(Runs::Elsewhere, Decides::Elsewhere), Fate::X4s);
}

/// The owner's script and the end of the same script on the other PCs do the same to somebody outside: nothing.
#[test]
fn nobody_outside_hears_of_an_owned_sector() {
    for lies in [Decides::Everyone, Decides::Here, Decides::Elsewhere] {
        let there = match lies {
            Decides::Here => Decides::Elsewhere,
            Decides::Elsewhere => Decides::Here,
            Decides::Everyone => Decides::Everyone,
        };
        assert_eq!(fate(Runs::Here, lies), fate(Runs::Elsewhere, there), "{lies:?}");
    }
    assert_eq!(fate(Runs::Here, Decides::Everyone), Fate::Nobodys);
    assert_eq!(fate(Runs::Here, Decides::Elsewhere), Fate::Others);
}

/// Whom a sector's owner has told for the last time none of his scripts commands any more; until then they do, and what a
/// script every PC runs does there is the same on all of them, for only the owner knows of it.
#[test]
fn nobody_is_commanded_behind_the_last_word_about_him() {
    let of = |runs, lies, has_told: bool| fate(runs, side(runs, lies, || has_told, || panic!("not his")));
    assert_eq!(of(Runs::Here, Decides::Here, false), Fate::X4s);
    assert_eq!(of(Runs::Here, Decides::Here, true), Fate::Nobodys);
    for has_told in [false, true] {
        assert_eq!(of(Runs::Everyone, Decides::Here, has_told), Fate::Inward);
        assert_eq!(of(Runs::Here, Decides::Elsewhere, has_told), Fate::Others);
        assert_eq!(of(Runs::Here, Decides::Everyone, has_told), Fate::Nobodys);
    }
}

/// THE FAULT: the owner of a sector left what the end of a leader's script does to a wing man he had told by then, and the other
/// PCs, where the same script ends in the same step, did it to the orders they had just made anew.
#[test]
fn the_end_of_a_script_leaves_those_made_anew_alone_everywhere() {
    let owners = |has_told: bool| {
        fate(Runs::Here, side(Runs::Here, Decides::Here, || has_told, || panic!("another PC's question")))
    };
    let others = |are_anew: bool| {
        let elsewhere = Runs::Elsewhere;
        fate(elsewhere, side(elsewhere, Decides::Elsewhere, || panic!("the owner's question"), || are_anew))
    };
    assert_eq!([owners(false), others(false)], [Fate::X4s; 2]);
    assert_eq!([owners(true), others(true)], [Fate::Nobodys; 2]);
    // Nobody is asked about a sector that is everybody's, or about another owner's.
    for (runs, lies) in [
        (Runs::Everyone, Decides::Elsewhere),
        (Runs::Elsewhere, Decides::Everyone),
        (Runs::Elsewhere, Decides::Here),
        (Runs::Here, Decides::Elsewhere),
    ] {
        assert_eq!(side(runs, lies, || panic!("not asked"), || panic!("not asked")), lies);
    }
}

/// A script every PC runs commands everybody, on all of them.
#[test]
fn a_script_of_all_commands_everybody() {
    assert_eq!(fate(Runs::Everyone, Decides::Here), Fate::Inward);
    assert_eq!(fate(Runs::Everyone, Decides::Elsewhere), Fate::Inward);
}

/// THE FAULT: a ship made while its sector had an owner was taken for one only this PC has, and did here alone what a script
/// ordered.
#[test]
fn a_ship_made_under_an_owner_is_no_stranger() {
    let own = include_str!("commands.rs");
    assert!(
        own.contains("if leave::key_told(runtime).is_none() {\n")
            || own.contains("if leave::key_told(runtime).is_none() {\r\n")
    );
}
