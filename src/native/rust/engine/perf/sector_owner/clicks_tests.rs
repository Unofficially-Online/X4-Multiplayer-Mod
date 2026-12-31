//! Tests of what a player does to somebody in an owned sector.
use x4::data::value;

use super::clicks::{Act, COURSE, act_of, is_a_course};
use super::theirs_tests::hears;

/// A signal is a player's only while a player's command is done; else somebody in the sector gave it.
#[test]
fn a_signal_is_a_players_while_a_command_is_done() {
    assert_eq!(act_of(0x580, true), Some(Act::Signal));
    assert_eq!(act_of(0x580, false), None);
}

/// X4 delivers what a menu tells when the command that said it is long over.
#[test]
fn what_a_menu_tells_is_a_players_at_any_time() {
    for is_command in [false, true] {
        assert_eq!(act_of(0x599, is_command), Some(Act::Menu));
    }
}

/// A talk is with a player whenever X4 says so; the end of a line has its own rule, and a death is the sector's.
#[test]
fn a_talk_is_a_players() {
    for kind in 0x50e..=0x511 {
        assert_eq!(act_of(kind, false), Some(Act::Talk));
    }
    for kind in [0, 0x50d, 0x512, 0x4ac] {
        assert_eq!(act_of(kind, true), None);
    }
}

/// THE FAULT, by what fly-rehearse-0550h did at steps 741 and 750: the course a player set on their own map was told to every PC,
/// for a signal without a command is the sector's. It is known by the whole word, in a signal, and by nothing else.
#[test]
fn a_course_is_known_by_its_word() {
    const SIGNAL: u32 = 0x580;
    let text = value::proposed::TYPE_TEXT;
    for word in COURSE {
        assert!(is_a_course(hears(SIGNAL, text, word)));
        assert!(!is_a_course(hears(0x599, text, word)), "a menu's word");
        assert!(!is_a_course(hears(SIGNAL, value::TYPE_COMPONENT, word)), "a thing, no text");
    }
    for other in [&b"guidance_ended"[..], b"set guidancE", b"startactivity"] {
        assert!(!is_a_course(hears(SIGNAL, text, other)));
    }
    assert_eq!(act_of(SIGNAL, false), None, "else it is the sector's");
}

/// A ship that called hears its answer from X4's queue, too.
#[test]
fn an_answer_is_a_players_at_any_time() {
    for is_command in [false, true] {
        assert_eq!(act_of(0x551, is_command), Some(Act::Answer));
    }
}
