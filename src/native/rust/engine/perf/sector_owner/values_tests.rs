//! How each type of value is sent, all of them written out. What is made of a value on the other PC: `events_tests`, `hired_tests`.
//! A type that stands here as `Refused` is "nothing" for the script that hears of it, on every PC, the owner's too, but for those
//! `Writer::nested` knows. Posts, roles and people aboard were among them, and nobody saw it (row 507).
use super::values::{Form, PERSON, POST, ROLE, form};

/// X4's last type of a value, a script's own.
const LAST: u32 = 0x66;

/// Every type there is: whoever changes how one is sent has to say so here.
#[test]
fn every_type_has_its_form() {
    let all = [
        (0x00, 0x00, Form::Nothing),
        (0x01, 0x09, Form::Plain), // numbers, times, money
        (0x0a, 0x0a, Form::Object),
        (0x0b, 0x0d, Form::Refused), // a deal, a building task, an operation: by the number in an event
        (0x0e, 0x0e, Form::Refused), // a ship of a fleet that is to be built again: lost
        (0x0f, 0x0f, Form::Object),
        (0x10, 0x10, Form::Refused), // an order: by the number in an event and in a list
        (0x11, 0x11, Form::Refused), // lost
        (0x12, 0x12, Form::Cue),
        (0x13, 0x13, Form::Refused), // lost
        (0x14, 0x14, Form::Refused), // somebody aboard: by the seed in an event
        (0x15, 0x46, Form::Plain),   // X4's fixed words
        (0x47, 0x47, Form::Entry),
        (0x48, 0x48, Form::Refused), // a race: lost
        (0x49, 0x49, Form::Entry),
        (0x4a, 0x4b, Form::Refused), // lost
        (0x4c, 0x50, Form::Named),
        (0x51, 0x52, Form::Refused), // lost
        (0x53, 0x53, Form::Tag),
        (0x54, 0x55, Form::Text),
        (0x56, 0x56, Form::List),
        (0x57, 0x57, Form::Refused), // a group: `groups`
        (0x58, 0x58, Form::Refused), // a table: by its name, and in an event with what is in it
        (0x59, 0x62, Form::Refused), // lost
        (0x63, 0x63, Form::Position),
        (0x64, LAST, Form::Refused), // lost
    ];
    let mut next = 0;
    for (first, last, own) in all {
        assert_eq!(first, next, "no type is left out");
        for kind in first..=last {
            assert_eq!(form(kind), own, "{kind:#x}");
        }
        next = last + 1;
    }
    assert_eq!(next, LAST + 1);
    assert_eq!([PERSON, ROLE, POST], [0x14, 0x4c, 0x4d]);
}
