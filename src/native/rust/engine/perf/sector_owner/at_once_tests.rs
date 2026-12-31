//! `at_once`: two PCs that heard the same have the same row, and one event more on one of them is seen, with its kind.
extern crate std;

use std::string::String;
use std::vec;

use x4::data::{cue, script, value};
use x4::{Address, Row};

use super::at_once::{Heard, is_a_courses, is_over};
use super::theirs_tests::hears;
use super::values;

/// What the row says.
fn row_of(heard: &Heard) -> String {
    let mut text = vec![0; 1 << 13];
    let mut row = Row::begin(&mut text);
    heard.show(&mut row);
    let length = row.finish();
    String::from_utf8_lossy(&text[..length]).into_owned()
}

#[test]
fn the_same_events_in_another_order_of_a_step_give_the_same_row() {
    let (one, other) = (Heard::new(), Heard::new());
    one.add(0x4ed, 7, 100);
    one.add(0x5af, 8, 100);
    other.add(0x5af, 8, 100);
    other.add(0x4ed, 7, 100);
    assert_eq!(row_of(&one), row_of(&other));
    assert!(row_of(&one).contains("4ed:1,5af:1"), "{}", row_of(&one));
}

#[test]
fn one_more_on_one_pc_is_seen_with_its_kind_and_a_step_later_by_the_sum() {
    let (one, other, late) = (Heard::new(), Heard::new(), Heard::new());
    one.add(0x4ed, 7, 100);
    one.add(0x4ed, 7, 100);
    other.add(0x4ed, 7, 100);
    late.add(0x4ed, 7, 101);
    assert!(row_of(&one).contains("4ed:2") && row_of(&other).contains("4ed:1"));
    assert!(row_of(&late).contains("4ed:1") && row_of(&late) != row_of(&other));
}

#[test]
fn the_last_signals_stand_there_with_their_step_and_name_and_how_many_heard_them() {
    let heard = Heard::new();
    [(7, 0xab, 2), (7, 0xcd, 1), (8, 0xcd, 3)].into_iter().for_each(|(step, name, many)| {
        (0..many).for_each(|_| heard.signal(name, step));
    });
    assert!(row_of(&heard).contains("sown_hx_said=7:ab:2,7:cd:1,8:cd:3,"), "{}", row_of(&heard));
    (10..20).for_each(|step| heard.signal(1, step));
    let row = row_of(&heard);
    assert!(row.ends_with("sown_hx_said=14:1:1,15:1:1,16:1:1,17:1:1,18:1:1,19:1:1,"), "{row}");
}

/// The scene of tow159-0562: two people end a walk in one step, two scripts hear of each. Each stands there once, and the last six.
#[test]
fn who_has_ended_a_walk_stands_there_once_with_where_they_are() {
    let walks_of = |heard: &Heard| {
        let mut text = vec![0; 1 << 13];
        let mut row = Row::begin(&mut text);
        heard.show_walks(&mut row);
        let length = row.finish();
        String::from_utf8_lossy(&text[..length]).into_owned()
    };
    let heard = Heard::new();
    let none = walks_of(&heard);
    let [one, other] = [[1_027, 0x92dce, 0x92dc9, 0x8c7f6, 0], [1_027, 0x92dd1, 0x92dc9, 0x8c7f6, 0]];
    [one, one, other, other].into_iter().for_each(|end| heard.walk(end));
    let row = walks_of(&heard);
    assert!(row.ends_with("sown_hx_walks=1027:92dce:92dc9:8c7f6:0,1027:92dd1:92dc9:8c7f6:0,"), "{row}");
    (2_000..2_006).for_each(|step| heard.walk([step, 1, 2, 3, 4]));
    let row = walks_of(&heard);
    assert!(row.contains("=2000:1:2:3:4,") && row.ends_with(",2005:1:2:3:4,"), "{row}");
    heard.clear();
    assert_eq!(walks_of(&heard), none);
}

/// THE FAULT, by what hl-0584 did in step 10,138: a course stood on player 2's map, and its script on their PC heard one signal to
/// their figure more than the other PC's scripts did. What a script of that file hears is not everybody's, whatever it is; of any
/// other script it is, but for the word that a course is set.
#[test]
fn what_a_course_on_a_map_hears_is_not_everybodys() {
    let text = value::proposed::TYPE_TEXT;
    let of_file = |name: &'static [u8], word: &[u8]| {
        let file = Address::new(vec![0u64; 0x80].leak().as_ptr() as usize);
        file.offset(script::MD_SCRIPT_NAME).store_plain::<[u64; 4]>(values::string(name));
        let own = hears(0x580, text, word);
        own.offset(cue::MD_SCRIPT).store_plain::<Address>(file);
        is_a_courses(own)
    };
    assert!(of_file(b"Guidance", b"activitycharged"));
    assert!(!of_file(b"Modes", b"activitycharged"));
    assert!(of_file(b"Modes", b"set guidance"));
}

/// 1: X4 is ending them, 2: it has.
#[test]
fn whoever_lives_is_there_and_nobody_else() {
    assert_eq!([Some(0), Some(1), Some(2), None].map(is_over), [false, true, true, true]);
}

#[test]
fn a_keyword_outside_the_table_is_counted_and_all_goes_with_the_session() {
    let heard = Heard::new();
    let none = row_of(&heard);
    heard.add(1, 7, 100);
    heard.add(0x9999, 7, 100);
    heard.signal(9, 100);
    assert!(row_of(&heard).contains("sown_hx_many=2") && row_of(&heard).contains("sown_hx_else=2"));
    heard.clear();
    assert_eq!(row_of(&heard), none);
}
