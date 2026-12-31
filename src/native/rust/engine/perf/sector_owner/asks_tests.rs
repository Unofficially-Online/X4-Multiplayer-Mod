//! Tests of the lines about what mission scripts ask of owned sectors.
extern crate std;

use std::format;
use std::string::String;
use std::vec::Vec;

use super::asks::{Ask, Asks, LONG, NAME, NAMED, WAITING, name_of, of_offers};

/// A line of the script `path` in step `tick`.
fn line(tick: u64, path: u64, is_search: bool) -> Ask {
    let mut name = [0; NAME];
    name[..2].copy_from_slice(&[b'S', b'0' + path as u8]);
    Ask { tick, path, name, is_search, ..Ask::NONE }
}

/// The text of the oldest step's lines.
fn text(asks: &Asks) -> String {
    let mut out = [0; 2048];
    let length = asks.take(&mut out);
    String::from_utf8_lossy(&out[..length]).into_owned()
}

/// When one PC finds one object more, the two sums differ by its key.
#[test]
fn the_sums_of_two_searches_name_the_object_one_of_them_has() {
    let of = |keys: &[u64]| {
        let mut own = line(5, 1, true);
        keys.iter().for_each(|&key| own.found(Some(key), true));
        own
    };
    assert_eq!(of(&[0x11, 0x22, 0x33]).sum ^ of(&[0x33, 0x11]).sum, 0x22);
    assert_eq!(of(&[0x11, 0x22]).first[..3], [0x11, 0x22, 0]);
    let mut more = of(&[7; NAMED]);
    more.found(None, true);
    let all = NAMED as u32 + 1;
    assert_eq!((more.times, more.owned, more.only_here, more.first), (all, all, 1, [7; NAMED]));
}

/// The script of a ship is named by the ship's key.
#[test]
fn a_ship_is_named_by_its_key() {
    let text = |key| String::from_utf8_lossy(&name_of(key)).trim_end_matches('\0').into();
    let names: [String; 4] = [0, 0xf, 0x10, 0x6_3551].map(text);
    assert_eq!(names, ["#0", "#f", "#10", "#63551"]);
    assert_eq!(text(u64::MAX), "#ffffffffffffffff");
}

/// Each search is a line, the looks of one script in one step are one; a step has a row of its own.
#[test]
fn a_step_is_a_row() {
    let asks = Asks::new();
    let mut search = line(7, 1, true);
    search.found(Some(0xab), true);
    search.found(Some(0xcd), false);
    asks.look(line(7, 2, false), 0xab, 9, None);
    asks.add(search);
    asks.look(line(7, 2, false), 0xab, 9, None);
    asks.look(line(8, 2, false), 0xab, 9, None);
    let mut twice = line(7, 2, false);
    twice.looked(0xab, 9);
    let once = twice.sum;
    twice.looked(0xab, 9);
    assert_ne!(once, twice.sum);
    assert_eq!(text(&asks), format!("tick=7 lost=0 S2:r:2:{:x} S1:s:2:66:1:0:ab", twice.sum));
    assert_eq!(text(&asks), format!("tick=8 lost=0 S2:r:1:{once:x}"));
    assert_eq!(text(&asks), "");
}

/// A line of answers names whom it asked, and the end of what each gave: a reader sees which of them differs.
#[test]
fn a_line_of_answers_names_whom_it_asked() {
    let asks = Asks::new();
    let mut same = line(7, 2, false);
    for (key, answer) in [(0xab, 0x12345), (0xcd, 0)] {
        asks.look(line(7, 2, false), key ^ answer, 9, Some((key, answer)));
        same.looked(key ^ answer, 9);
    }
    assert_eq!(text(&asks), format!("tick=7 lost=0 S2:r:2:{:x}:ab/2345:cd/0", same.sum));
}

/// It names those behind the eighth, too, each with its own line, up to `LONG`; the next step's begin anew.
#[test]
fn a_long_line_of_answers_names_all_it_asked() {
    let asks = Asks::new();
    let ask = |tick, path, keys: core::ops::Range<u64>| {
        keys.for_each(|key| asks.look(line(tick, path, false), key, 9, Some((key, path))));
    };
    let named = |row: &str, path: u64| -> usize {
        let own = row.split(' ').find(|own| own.starts_with(&format!("S{path}:")));
        own.map_or(0, |own| own.matches(&format!("/{path}")).count())
    };
    ask(8, 2, 0..NAMED as u64 + 1);
    ask(8, 3, 0..NAMED as u64);
    ask(8, 2, 0x20..0x25);
    ask(9, 2, 0..LONG as u64 + 5);
    ask(9, 3, 0..2);
    let row = text(&asks);
    assert_eq!((named(&row, 2), named(&row, 3)), (NAMED + 6, NAMED));
    assert!(row.contains(":8/2:20/2:21/2:22/2:23/2:24/2 S3:"), "{row}");
    let row = text(&asks);
    assert_eq!((named(&row, 2), named(&row, 3)), (LONG, 2));
    assert_eq!(text(&asks), "");
}

/// A line longer than what is left of a row begins the next one; one that is longer than a row is cut, and nothing hangs.
#[test]
fn a_long_line_waits_for_the_next_row() {
    let asks = Asks::new();
    let long = |path| {
        (0..LONG as u64)
            .for_each(|key| asks.look(line(8, path, false), key, 9, Some((u64::MAX - key, 0xffff))));
    };
    long(2);
    long(3);
    let things = |row: &str| row.matches("/ffff").count();
    let rows = [text(&asks), text(&asks), text(&asks)];
    assert_eq!((things(&rows[0]), things(&rows[1]), rows[2].as_str()), (LONG, LONG, ""));
    long(4);
    let mut small = [0; 700];
    let length = asks.take(&mut small);
    let row = String::from_utf8_lossy(&small[..length]).into_owned();
    assert!(things(&row) > NAMED && things(&row) < LONG && length < small.len(), "{row}");
    assert_eq!(text(&asks), "");
}

/// What has no room in one row comes with the next, and what has no place is counted.
#[test]
fn nothing_goes_without_a_word() {
    let asks = Asks::new();
    (0..WAITING + 3).for_each(|_| asks.add(line(9, 1, true)));
    let mut lines = 0;
    loop {
        let row = text(&asks);
        if row.is_empty() {
            break;
        }
        assert!(row.starts_with("tick=9 lost=3 S1:s:"));
        lines += row.matches(":s:").count();
    }
    assert_eq!(lines, WAITING);
    asks.forget();
    asks.add(line(10, 1, true));
    assert!(text(&asks).starts_with("tick=10 lost=0"));
}

/// One offer more names its station; another amount or another order shows in the second line alone.
#[test]
fn a_search_for_offers_is_two_lines() {
    let of = |list: &[(u64, u64)]| {
        of_offers(line(5, 1, false), list.iter().map(|&(station, what)| (Some(station), station != 9, what)))
    };
    let [stations, list] = of(&[(0x11, 1), (0x22, 2), (0x22, 3), (9, 4)]);
    assert!(stations.is_search && !list.is_search);
    assert_eq!((stations.times, stations.owned, list.times), (4, 3, 4));
    assert_eq!(stations.sum ^ of(&[(0x11, 1), (0x22, 3), (9, 4)])[0].sum, 0x22);
    for other in [[(0x11, 1), (0x22, 2), (0x22, 5), (9, 4)], [(0x11, 1), (0x22, 3), (0x22, 2), (9, 4)]] {
        let [same, differs] = of(&other);
        assert_eq!(same, stations);
        assert_ne!(differs.sum, list.sum);
    }
}

/// Each thing of a ship stands in its line by its name, also those behind the eighth; when one is otherwise that one shows, and
/// the number of all.
#[test]
fn the_things_of_a_ship_stand_side_by_side() {
    let of = |third: u64| {
        let asks = Asks::new();
        asks.things(line(5, 1, false), |thing| {
            (0..20).for_each(|at| thing(0x100 + at, if at == 12 { third } else { at }))
        });
        text(&asks)
    };
    let [own, other] = [of(0x5_0007), of(0x6_0008)];
    let words = |line: &str| line.split(':').map(String::from).collect::<Vec<_>>();
    let apart: Vec<_> =
        words(&own).into_iter().zip(words(&other)).filter(|(own, other)| own != other).collect();
    assert_eq!(apart.len(), 2, "{own} | {other}");
    assert_eq!(apart[1], ("10c/7".into(), "10c/8".into()));
    assert!(own.contains(":r:20:") && own.contains(":113/13"), "{own}");
}
