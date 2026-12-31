//! The row names what came, the earliest first.
extern crate std;

use std::string::String;

use x4::Row;

use super::firsts::{Firsts, NAME};

/// `text` as a script's name.
fn name(text: &str) -> [u8; NAME] {
    let mut name = [0; NAME];
    name[..text.len()].copy_from_slice(text.as_bytes());
    name
}

/// What the row says.
fn show<const N: usize>(firsts: &Firsts<N>) -> String {
    let mut out = [0; 256];
    let mut row = Row::begin(&mut out);
    firsts.show(&mut row, ["n", "all"]);
    let length = row.len();
    String::from_utf8(out[..length].to_vec()).unwrap().trim().into()
}

/// The first step and its script stay as they were when it comes again; another session begins with nothing.
#[test]
fn the_row_names_the_earliest_first() {
    let firsts = Firsts::<4>::new();
    assert_eq!(show(&firsts), "n=0 all=");
    firsts.add(0x849, 1203, || name("trade.station"));
    firsts.add(0x67e, 1300, || [0; NAME]);
    firsts.add(0x849, 1400, || unreachable!("the first script is known"));
    assert_eq!(show(&firsts), "n=2 all=849:2@1203:trade.station+67e:1@1300:");
    firsts.forget();
    assert_eq!(show(&firsts), "n=0 all=");
}

/// One more than it has room for is left out, those it has go on.
#[test]
fn it_has_its_places_and_no_more() {
    let firsts = Firsts::<2>::new();
    for number in [1, 2, 3, 2] {
        firsts.add(number, 7, || name("a.script.with.a.name.of.32.lettr"));
    }
    let script = "a.script.with.a.name.of.32.lettr";
    assert_eq!(show(&firsts), std::format!("n=2 all=1:1@7:{script}+2:2@7:{script}"));
}
