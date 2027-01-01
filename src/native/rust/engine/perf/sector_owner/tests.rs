//! The switch's text, the hold of the asked wakes, the crossings kept back, the records an owner tells and its own
//! numbers.
extern crate std;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::{boxed::Box, vec, vec::Vec};

use x4::{Address, Row};

use super::hold::{away_s, comes_back, ours, places, take_back};
use super::leave::{self, Leaving, WAITING_MAX};
use super::local;
use super::near::Rule;
use super::numbers::{OWN_BANK, OWN_FIRST, OWN_LAST, Own, Place, hand_on};
use super::passing_tests::Nobody;
use super::pieces;
use super::plan::{FROM_DEFAULT, NAMED_MAX, Named, Plan};
use super::records::{self, DOORS, Queue, ROOM, Record};
use super::whereto_tests;
use crate::perf::oos_stride::dispatch::Wake;

/// Something that writes numbers into a row.
type Fields = fn(&mut Row<'_>);

/// What `fields` write when nothing has been counted yet.
fn written(fields: Fields) -> std::string::String {
    let mut text = vec![0; 1 << 16];
    let mut row = Row::begin(&mut text);
    fields(&mut row);
    let length = row.finish();
    str::from_utf8(&text[..length]).expect("a row is letters").into()
}

/// X4's log cuts a line at 8,191 letters, and a part of a row without room is left out whole: then a new counter is not zero,
/// it is missing. MEASURED in a game of 6,740 steps: a number grows by up to eight letters.
/// Behind `PERF_SINCE` stand the guns' numbers (`fight_guns::fields`), which ask C who plays here, so no test can write them.
/// MEASURED in the log of a game: 89 of them, 1,841 letters by the same rule.
#[test]
fn the_newest_rows_have_room_for_a_long_game() {
    const GUNS: usize = 2_000;
    let rows: [(&str, &[Fields]); 12] = [
        ("PERF_MORE", &[super::more_fields, super::kinds::fields]),
        ("PERF_NEWER", &[super::newer_fields]),
        (
            "PERF_LAST",
            &[super::last_fields, super::events::fields, super::looks::fields, super::news::fields],
        ),
        ("PERF_NEAR", &[super::place_fields, super::looks::kinds, super::news::kinds]),
        ("PERF_HANDS", &[super::player_fields]),
        ("PERF_UNLIKE", &[super::unlike_fields]),
        ("PERF_LATEST", &[super::latest_fields]),
        ("PERF_NEWEST", &[super::newest_fields]),
        ("PERF_YOUNG", &[super::young_fields]),
        ("PERF_FRESH", &[super::fresh_fields]),
        ("PERF_SINCE", &[super::since_fields]),
        ("PERF_NOW", &[super::now_fields]),
    ];
    for (name, parts) in rows {
        let row: std::string::String = parts.iter().map(|&own| written(own)).collect();
        let behind = if name == "PERF_SINCE" { GUNS } else { 0 };
        let late = row.len() + 8 * row.matches('=').count() + behind;
        assert!(late < 8_000, "{name}: {late}, now {}", row.len());
    }
}

/// Whoever reads two PCs' rows goes by the names alone: of two numbers with one name they see the last only.
#[test]
fn no_two_numbers_have_one_name() {
    let parts: [(&str, Fields); 20] = [
        ("fields", super::fields),
        ("told", super::told_fields),
        ("things", super::thing_fields),
        ("berths", super::berth_fields),
        ("job ships", super::job_ship_fields),
        ("all jobs", super::all_job_fields),
        ("galaxy", super::galaxy_fields),
        ("more", super::more_fields),
        ("newer", super::newer_fields),
        ("last", super::last_fields),
        ("near a player", super::place_fields),
        ("unlike", super::unlike_fields),
        ("players", super::player_fields),
        ("latest", super::latest_fields),
        ("newest", super::newest_fields),
        ("young", super::young_fields),
        ("fresh", super::fresh_fields),
        ("since", super::since_fields),
        ("now", super::now_fields),
        // `travel` writes them, but without a plan by distance it writes nothing.
        ("back", super::back::fields),
    ];
    let mut names = Vec::new();
    for (part, fields) in parts {
        let row = written(fields);
        let own = row.split(' ').filter_map(|item| Some(item.split_once('=')?.0));
        names.extend(own.map(|name| (std::string::String::from(name), part)));
    }
    assert!(names.len() > 700, "{}", names.len());
    names.sort();
    let twice: Vec<_> = names.windows(2).filter(|two| two[0].0 == two[1].0).collect();
    assert!(twice.is_empty(), "{twice:?}");
}

/// The plan a text gives, None when it is refused.
fn plan(text: &str) -> Option<Plan> {
    let plan = Plan::new();
    plan.take(text.as_bytes()).map(|()| plan)
}

/// A named sector has its owner, from the step the text names on; every other sector has none.
#[test]
fn a_text_names_owners() {
    let plan = plan("0x1f:2,64:1@900").expect("a plan");
    assert_eq!((plan.count(), plan.from()), (2, 900));
    assert_eq!(plan.owner_of(0x1f, |_| false), 2);
    assert_eq!(plan.owner_of(64, |_| false), 1);
    assert_eq!(plan.owner_of(65, |_| false), 0);
    assert_eq!(plan.owner_of(0, |_| false), 0);
    assert_eq!(self::plan("5:1").expect("a plan").from(), FROM_DEFAULT);
}

/// Asked again and again, and after another plan was made, a sector has the place it has in the list; what is not named has
/// none. Among as many sectors as there may be some share a room.
#[test]
fn a_place_is_found_again() {
    let plan = Plan::new();
    let named = |first: u64| -> Vec<Named> {
        (0..NAMED_MAX as u64)
            .map(|at| Named { key: (first + at) << 32 | 7, slot: 1, ..Named::default() })
            .collect()
    };
    for first in [1, 90, 1] {
        assert!(plan.fill(&named(first)));
        for key in (0..=2 * NAMED_MAX as u64).chain(0..=2 * NAMED_MAX as u64) {
            let at = key.checked_sub(first).filter(|&at| at < NAMED_MAX as u64);
            assert_eq!(plan.place_of(key << 32 | 7), at.map(|at| at as usize), "{first} {key}");
        }
    }
    assert_eq!(plan.place_of(0), None);
    assert!(plan.fill(&[]));
    assert_eq!(plan.place_of(1 << 32 | 7), None);
}

/// Every PC works out a sector with a player in it, until those have owners too.
#[test]
fn a_players_sector_has_no_owner() {
    assert_eq!(plan("7:2").expect("a plan").owner_of(7, |_| true), 0);
}

/// Both rules by which owners change are told apart; `all` and a list are none.
#[test]
fn the_text_names_the_rule() {
    let rule = |text| plan(text).expect(text).rule();
    assert_eq!((rule("far"), rule("far@900")), (Some(Rule::Far), Some(Rule::Far)));
    assert_eq!((rule("near"), rule("near@900")), (Some(Rule::Near), Some(Rule::Near)));
    assert_eq!((rule("all"), rule("7:1")), (None, None));
    let plan = plan("near").expect("the rule");
    assert!(plan.is_far() && plan.waits());
    plan.take(b"far").expect("the rule");
    assert_eq!(plan.rule(), Some(Rule::Far));
}

/// A text that is not understood is refused, not read as something near it.
#[test]
fn a_wrong_text_is_refused() {
    for text in
        ["", "7", "7:0", "7:9", ":1", "0:1", "7:1,", "7:1,7:2", "+7:1", "7:1@", "7:1@0", "7:1@x", "seven:1"]
    {
        assert!(plan(text).is_none(), "{text}");
    }
}

/// The switch takes every sector of the universe and no more.
#[test]
fn a_text_names_at_most_every_sector() {
    let mut text = [0u8; 6 * (NAMED_MAX + 1)];
    for (i, item) in text.chunks_exact_mut(6).enumerate() {
        let key = i + 100;
        let digit = |of: usize| b'0' + (key / of % 10) as u8;
        item.copy_from_slice(&[digit(100), digit(10), digit(1), b':', b'1', b',']);
    }
    let all = &text[..6 * NAMED_MAX - 1];
    let plan = Plan::new();
    assert!(plan.take(all).is_some());
    assert_eq!((plan.count(), plan.named(0), plan.named(NAMED_MAX)), (NAMED_MAX, Some((100, 1)), None));
    assert!(Plan::new().take(&text[..text.len() - 1]).is_none());
}

/// Contexts whose wakes were taken back, added up.
static CLEARED: AtomicUsize = AtomicUsize::new(0);

/// X4's ClearWake for the test.
extern "C" fn cleared(context: usize) {
    CLEARED.fetch_add(context, Relaxed);
}

/// Only the held contexts' wakes are taken back; empty places and the others stay.
#[test]
fn asked_wakes_of_held_scripts_are_taken_back() {
    assert_eq!(take_back([10, 0, 20, 30].into_iter(), |context| context != 20, cleared), 2);
    assert_eq!(CLEARED.load(Relaxed), 40);
}

/// A held script's wake moves on by whole seconds: never by none, or it would be due again in the same step.
#[test]
fn a_held_wake_always_moves_on() {
    assert_eq!([None, Some(0), Some(1), Some(8), Some(900)].map(away_s), [8, 1, 1, 8, 60]);
}

/// For a save the wakes put off for long come back, so many a step; one X4 gave a script that sleeps for long is not touched,
/// nor any of a script that runs here, whose time may end in the same bits by chance.
#[test]
fn a_save_has_no_wake_put_off_for_long() {
    let now = 86_400.25;
    let far = ours(now + 60.0);
    assert!((far - now - 60.0).abs() < 0.001, "the mark is no time");
    let mut left = 2;
    assert_eq!(comes_back(&mut left, far, now, || false), Wake::Stays, "it runs here");
    let mut back = |wake: f64| comes_back(&mut left, wake, now, || true);
    assert_eq!(back(now + 60.0), Wake::Stays, "X4's own");
    assert_eq!(back(ours(now + 7.0)), Wake::Stays, "it is short enough");
    let soon = Wake::At(ours(now + 1.0));
    assert_eq!([far, far, far].map(&mut back), [soon, soon, Wake::Ends]);
    assert_eq!(back(now + 61.0), Wake::Stays, "nothing of X4's ends the walk");
}

/// A vector's places are counted from its bounds; bounds that are no list of X4's give none.
#[test]
fn only_a_list_has_places() {
    assert_eq!(places([0x1000, 0x1018]), 3);
    assert_eq!(places([0x1000, 0x1000]), 0);
    assert_eq!(places([0, 0]), 0);
    assert_eq!(places([0x1008, 0x1000]), 0);
    assert_eq!(places([0x1000, 0x1000 + (8 << 18)]), 0);
}

/// A crossing of the ship `ship` with `mark` in its last word.
fn crossing(ship: u64, mark: u32) -> Leaving {
    let mut own = Leaving::NOTHING;
    own.set_key(0, ship);
    own.0[43] = mark;
    own
}

/// The death of the ship `ship` with `mark` in its last word.
fn death(ship: u64, mark: u32) -> Leaving {
    let mut own = crossing(ship, mark);
    own.0[42] = 8;
    own
}

/// A ship waits with one crossing, its newest, until that is told; what X4 asks for after that changes nothing until it is
/// done. A ship that dies does not cross any longer, until its death is done; one that dies after its crossing was told
/// crosses first.
#[test]
fn a_ship_crosses_once() {
    let waits = |own: &[Leaving]| leave::untold().eq(own.iter().copied());
    let keep = |own: Leaving| assert!(leave::keep(own));
    [(1 << 63 | 7, 1), (9, 2), (5, 3), (9, 4)].iter().for_each(|&(ship, mark)| keep(crossing(ship, mark)));
    assert!(waits(&[crossing(1 << 63 | 7, 1), crossing(9, 4), crossing(5, 3)]));
    leave::told(9);
    keep(crossing(9, 5));
    assert!(waits(&[crossing(1 << 63 | 7, 1), crossing(5, 3)]));
    leave::crossed(9);
    keep(crossing(9, 6));
    assert!(waits(&[crossing(1 << 63 | 7, 1), crossing(5, 3), crossing(9, 6)]));
    [5, 9, 1 << 63 | 7].into_iter().for_each(leave::crossed);
    // Death first: it stays, whatever X4 asks for.
    for own in [crossing(5, 1), death(5, 2), death(5, 3), crossing(5, 4)] {
        keep(own);
    }
    leave::told(5);
    leave::crossed(5);
    keep(crossing(5, 5));
    assert!(waits(&[]));
    leave::died(5);
    keep(crossing(5, 6));
    // The crossing is told, then the ship dies: the crossing's end leaves the death.
    leave::told(5);
    keep(death(5, 7));
    leave::crossed(5);
    keep(crossing(5, 8));
    assert!(waits(&[]));
    leave::died(5);
    // Somebody else has it before its death is done: it lives on, and the crossing that gave way to the death is kept nowhere
    // (`waits::asks_anew`). The one X4 asks for next is.
    keep(crossing(5, 9));
    keep(death(5, 10));
    keep(crossing(5, 11));
    leave::lets_live(5);
    assert!(waits(&[]));
    keep(crossing(5, 12));
    leave::lets_live(5);
    assert!(waits(&[crossing(5, 12)]), "only a death goes");
    // It was told before the death: it is still to come, so what X4 asks for meanwhile is not kept.
    leave::told(5);
    keep(death(5, 13));
    leave::lets_live(5);
    keep(crossing(5, 14));
    assert!(waits(&[]), "the first one is still to come");
    leave::crossed(5);
    keep(crossing(5, 15));
    assert!(waits(&[crossing(5, 15)]));
    // It came before the ship was to live on.
    leave::told(5);
    keep(death(5, 16));
    leave::crossed(5);
    leave::lets_live(5);
    keep(crossing(5, 17));
    assert!(waits(&[crossing(5, 17)]));
    leave::crossed(5);
    for ship in 1..=WAITING_MAX as u64 {
        keep(crossing(ship, 0));
    }
    keep(crossing(1, 1));
    assert!(!leave::keep(crossing(WAITING_MAX as u64 + 1, 0)));
    (1..=WAITING_MAX as u64).for_each(leave::died);
    assert!(waits(&[]));
    whereto_tests::a_crossing_gets_its_name_or_goes();
}

/// A wreck lives as long as X4 says: only a death of now is told as one.
#[test]
fn a_death_for_later_says_when() {
    assert_eq!([4720.0, 4719.5, 4720.4, 4721.0].map(|time| leave::when(time, 4720.0)), [0; 4]);
    assert_eq!([5020.0, 6520.25].map(|time| f64::from_bits(leave::when(time, 4720.0))), [5020.0, 6520.25]);
    assert_eq!(leave::when(f64::NAN, 4720.0), 0);
}

#[test]
fn an_end_some_time_from_now_is_told_once_the_others_have_the_thing() {
    assert_eq!([false, true].map(|have| leave::has_record(true, || have)), [false, true]);
    assert!(leave::has_record(false, || panic!("a death of now, and that of what all have, asks nobody")));
}

/// A crossing X4 asked for before the ship crossed is of the sector it left; one it asks for later counts.
#[test]
fn an_old_crossing_is_not_heard() {
    leave::note_crossed(77, 100.5, 41);
    assert!(leave::has_crossed(77, 100.0) && leave::has_crossed(77, 100.5));
    assert!(!leave::has_crossed(77, 100.6) && !leave::has_crossed(78, 100.0));
    assert!(!leave::has_crossed(77, 0.0), "the flight's own, asked for and delivered in this step");
    assert!(leave::crossed_since(77, 41) && !leave::crossed_since(77, 42) && !leave::crossed_since(78, 0));
    assert!(!leave::crossed_since(0, 0), "what has no name");
}

/// X4 kills one step behind the record: in both steps the victim stays where the record put it, and only it.
#[test]
fn a_victim_stays_until_x4_has_killed_it() {
    leave::note_killed(781, 5, 2451, false);
    assert_eq!([2450, 2451, 2452, 2453].map(|tick| leave::stays_dead(781, tick)), [false, true, true, false]);
    assert!(!leave::stays_dead(782, 2451) && !leave::stays_dead(0, 0), "an empty place is nobody");
}

/// What X4 raises at the end of a victim every PC has is heard at once, in the step behind the record too; of another it is not.
#[test]
fn an_end_every_pc_has_is_heard_at_once() {
    leave::note_killed(791, 5, 2461, true);
    leave::note_killed(792, 5, 2461, false);
    let heard = [2460, 2461, 2462, 2463].map(|tick| leave::ended_for_all(791, tick));
    assert_eq!(heard, [false, true, true, false]);
    assert!(!leave::ended_for_all(792, 2461), "only its owner has it, for all it knows");
    assert!(leave::stays_dead(792, 2461) && !leave::ended_for_all(0, 0));
}

/// A ship that is gone when it should die or cross is named in the log with the next carry, once.
#[test]
fn a_ship_that_is_gone_is_named() {
    let named = |notes: &[[u64; 2]]| {
        let now = leave::gone_now();
        now[..notes.len()] == *notes && now[notes.len()..].iter().all(|note| *note == [0; 2])
    };
    leave::gone([7, 1 << 63 | 1234 << 32 | 3]);
    leave::gone([5, 0]);
    assert!(named(&[[7, 1 << 63 | 1234 << 32 | 3], [5, 0]]));
    assert!(named(&[]));
    leave::gone([6, 0]);
    assert!(named(&[[6, 0]]));
}

/// A ship the owner no longer has is killed while its state is carried in: that kill is not another PC's business.
#[test]
fn a_carry_may_take_a_ship_away() {
    assert!(!leave::is_as_is());
    super::carry(true);
    assert!(leave::is_as_is() && local::is_written());
    super::carry(false);
    assert!(!leave::is_as_is() && !local::is_written());
    local::carry(true); // a record of a trade: its numbers are the teller's own, and what it raises is heard
    assert!(!local::is_written());
    // What only some PCs do has numbers of this PC's own while it runs, also within a record that has none.
    for before in [true, false] {
        local::carry(before);
        assert!(local::by_some(local::in_sector));
        assert_eq!((local::in_sector(), local::luck_kept(local::in_sector)), (before, before));
    }
    // What a record has every PC do is the owner's work still: it tells what comes of it, the others keep quiet.
    let state = || (leave::is_as_is(), leave::is_again(), leave::is_everybodys());
    leave::as_is(true);
    leave::owners_work(true);
    assert_eq!(state(), (false, false, false));
    leave::owners_work(false);
    assert_eq!(state(), (true, true, false));
    assert_eq!(super::commands::tells(), super::commands::Runs::Elsewhere);
    leave::records_work();
    assert_eq!(state(), (true, false, true));
    // A script of an owned sector that hears in a record's step does its owner's work, and the record goes on as before.
    leave::owners_work(true); // the two steps of `news::work`, whose guard is C's
    assert_eq!(state(), (false, false, false));
    leave::records_work();
    assert_eq!(state(), (true, false, true));
    // Every PC does what an ended script of an owned sector does in a record's step, a step later the owner alone.
    assert!(!super::trade::stands_still(leave::is_as_is(), || true));
    leave::as_is(false);
    assert!(super::trade::stands_still(leave::is_as_is(), || true));
}

/// Only the owner looks for its sector: that is no common look. What all PCs do in the same step is one.
#[test]
fn a_look_of_one_pc_is_no_common_one() {
    assert!(local::passes(false, false) && !local::passes(true, false));
}

/// The scripts of a pilot whose ship left an owned sector end on every PC: on the owner as its own work, on the others as
/// it is and muted. What they look at outside moves on none of them.
#[test]
fn the_end_of_scripts_moves_no_station() {
    let [owner, other] = [(false, false), (true, true)].map(|(as_is, muted)| local::passes(as_is, muted));
    assert!(owner && other);
}

/// Without an owner no look is held off.
#[test]
fn a_look_without_owners_is_x4s() {
    assert!(!local::looks_past(0));
    // what X4 works out for this PC alone moves nothing, on this thread and until it is over
    let nothing = x4::Address::new(0);
    assert!(!local::looks_for_us(nothing));
    let inner = || local::for_us(false, || local::looks_for_us(nothing));
    let seen = local::for_us(false, || [inner(), local::looks_for_us(nothing)]);
    assert_eq!((seen, local::looks_for_us(nothing)), ([true; 2], false));
}

/// A record whose first numbers are these.
fn record(kind: u8, first: u64, second: u64) -> Record {
    Record { kind, numbers: [first, second, 0, 0, 0, 0, 0, 1 << 63] }
}

/// What an owner tells reaches every PC whole and in the order it was told, over as many messages as it needs; a record
/// that has no room waits for the next message; the messages say since when it waited.
#[test]
fn records_go_in_order_over_several_messages() {
    let queue = Queue::new();
    let told: [Record; 5] =
        core::array::from_fn(|i| record(i as u8 + 1, u64::MAX - i as u64, 0x7f + i as u64));
    for (record, tick) in told.iter().zip(10..) {
        assert!(queue.add(*record, tick));
    }
    let (mut message, mut heard, mut since) = ([0u8; 60], 0, 10);
    let mut messages = 0;
    loop {
        let length = queue.message(
            &mut message,
            &Nobody,
            |_| true,
            |_, tick| {
                assert_eq!(tick, since);
                since += 1;
            },
        );
        if length == 0 {
            break;
        }
        messages += 1;
        for record in records::read(&message[..length]).expect("whole") {
            assert_eq!(record, told[heard]);
            heard += 1;
        }
    }
    assert!(heard == told.len() && messages > 1);
    assert_eq!(queue.message(&mut [], &Nobody, |_| true, |_, _| ()), 0);
}

/// What names a piece not every PC has yet stays, and what may not go by it waits behind it, so that the order holds.
#[test]
fn a_record_waits_until_its_piece_is_everywhere() {
    let queue = Queue::new();
    let told = [
        record(1, 40, 0),
        record(records::TURN, 3, 0),
        record(records::TAKEN, 41, 0),
        record(records::PIECE, 4, 0),
    ];
    assert!(told.iter().all(|record| queue.add(*record, 1)));
    let mut heard = Vec::new();
    for held in [2, 2, 3, 4] {
        let mut message = [0u8; 200];
        let may_go = |record: &Record| !pieces::has_one(record.kind) || record.numbers[0] <= held;
        let length = queue.message(&mut message, &Nobody, may_go, |_, _| ());
        heard.push(
            records::read(&message[..length]).expect("whole").map(|own| own.numbers[0]).collect::<Vec<_>>(),
        );
    }
    assert_eq!(heard, [vec![40], vec![], vec![3, 41], vec![4]]);
}

/// A small record costs few bytes: its kind, which numbers it has, and seven bits a byte.
#[test]
fn a_small_record_is_short() {
    let queue = Queue::new();
    assert!(queue.add(Record { kind: 9, numbers: [0, 5, 0, 300, 0, 0, 0, 0] }, 1));
    let mut message = [0u8; 16];
    assert_eq!(queue.message(&mut message, &Nobody, |_| true, |_, _| ()), 6);
    assert_eq!(message[..6], [1, 9, 0b1010, 5, 0xac, 2]);
}

/// A message that is cut, of another form, or has a number too large is refused whole; no message is no record.
#[test]
fn a_broken_message_is_refused() {
    for message in [&[2u8, 9, 0][..], &[1, 9], &[1, 9, 1], &[1, 9, 1, 0x80]] {
        assert!(records::read(message).is_none(), "{message:?}");
    }
    let mut large = [0xffu8; 13];
    large[..3].copy_from_slice(&[1, 9, 1]);
    large[12] = 1;
    assert_eq!(records::read(&large).expect("whole").next().expect("one").numbers[0], u64::MAX);
    large[12] = 2;
    assert!(records::read(&large).is_none());
    assert_eq!(records::read(&[]).expect("empty").count(), 0);
    let mut bytes = [0u8; 2];
    assert_eq!(records::bytes_of(b"0a9F", &mut bytes), Some(&[10, 0x9f][..]));
    assert!([&b"0"[..], b"0g", b"000000"].iter().all(|text| records::bytes_of(text, &mut bytes).is_none()));
}

/// The queue refuses what it has no room for. A record keeps its place until it is done; one of another PC, or one that
/// has not gone out, is not done.
#[test]
fn a_full_queue_refuses() {
    let queue = Queue::new();
    assert!((0..ROOM as u64).all(|i| queue.add(record(1, i, 0), 1)));
    let more = record(1, 7, 0);
    assert!(!queue.add(more, 1));
    queue.done(&record(1, 0, 0));
    assert!(!queue.add(more, 1));
    let mut message = [0u8; 60];
    assert!(queue.message(&mut message, &Nobody, |_| true, |_, _| ()) > 0);
    queue.done(&record(1, 1, 0));
    assert!(!queue.add(more, 1));
    queue.done(&record(1, 0, 0));
    assert!(queue.add(more, 1) && !queue.add(more, 1));
}

/// A ship is not written down while something told of it is not done; a piece is about the ship as it was.
#[test]
fn a_ship_is_busy_until_its_records_are_done() {
    let queue = Queue::new();
    let own = record(5, 40, 41);
    assert!(queue.add(own, 1) && queue.add(record(records::PIECE, 50, 51), 1));
    let mut message = [0u8; 60];
    for _ in 0..2 {
        assert!(queue.has(40) && queue.has(41) && !queue.has(42) && !queue.has(50));
        queue.message(&mut message, &Nobody, |_| true, |_, _| ());
    }
    queue.done(&own);
    assert!(!queue.has(41));
}

/// A sector is read when all told before it stood still is done; what was told since does not count.
#[test]
fn a_sector_settles_when_its_records_are_done() {
    let queue = Queue::new();
    assert!(queue.are_done_to(9));
    assert!([(1, 7), (2, 9), (3, 10)].iter().all(|&(key, tick)| queue.add(record(1, key, 0), tick)));
    queue.message(&mut [0u8; 60], &Nobody, |_| true, |_, _| ());
    assert!(!queue.are_done_to(9) && queue.are_done_to(6));
    queue.done(&record(1, 1, 0));
    assert!(!queue.are_done_to(9));
    queue.done(&record(1, 2, 0));
    assert!(queue.are_done_to(9) && !queue.are_done_to(10));
}

/// Every kind has one door at most.
#[test]
fn doors_do_not_overlap() {
    for kind in 0..=u8::MAX {
        assert!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&kind)).count() <= 1, "{kind}");
    }
}

/// Bytes from one of X4's lists' start to its banks' words, and from the words the module exchanges.
const BANKS: usize = 0x58;
/// See `BANKS`.
const WORDS_AT: usize = 0x38;

/// One of X4's lists with a first bank of 32,768 numbers, all free.
struct List {
    /// X4's object: words, then the banks.
    map: Box<[u64; 0x98 / 8]>,
    /// The first bank, and room for the own one.
    banks: [Vec<u64>; 2],
}

impl List {
    /// All of the first bank's `numbers` free.
    fn new(numbers: u32) -> Self {
        let banks = [vec![0u64; 0x55560 / 8], vec![0u64; 0x55560 / 8]];
        let list = Self { map: Box::new([0; 0x98 / 8]), banks };
        list.at().offset(BANKS).store_plain::<usize>(list.banks[0].as_ptr() as usize);
        for number in 1..=numbers {
            let after = if number == numbers { 0 } else { number + 1 };
            list.link(number).store_plain::<[u32; 2]>([number - 1, after]);
        }
        list.at().offset(WORDS_AT).store_plain::<[u32; 8]>([0, 0, 0, numbers, 0, 0, 1, numbers]);
        list
    }

    /// X4's object.
    fn at(&self) -> Address {
        Address::new(self.map.as_ptr() as usize)
    }

    /// Its words.
    fn words(&self) -> [u32; 8] {
        self.at().offset(WORDS_AT).load_plain()
    }

    /// The link of `number`.
    fn link(&self, number: u32) -> Address {
        let (bank, i) = ((number as usize - 1) >> 15, (number as usize - 1) & 0x7fff);
        let bank = self.at().offset(BANKS + bank * 8).load_plain::<usize>();
        Address::new(bank + i / 3 * 0x20 + i % 3 * 8)
    }

    /// X4's Insert of `number`, without its generation.
    fn insert(&self, number: u32, place: &Place) -> u64 {
        assert_eq!(place.group + place.entry * 8, self.link(number).value());
        let [before, after] = self.link(number).load_plain::<[u32; 2]>();
        let mut words = self.words();
        assert_eq!((words[6], before), (number, 0));
        words[6] = after;
        if after == 0 {
            words[7] = 0;
        } else {
            self.link(after).store_plain::<u32>(0);
        }
        (words[0], words[2], words[3]) = (words[0] + 1, words[2] + 1, words[3] - 1);
        self.at().offset(WORDS_AT).store_plain(words);
        self.set_used(number, true);
        u64::from(number)
    }

    /// Whether an object has `number`, as X4 marks it: a bit in the last word of its group.
    fn set_used(&self, number: u32, on: bool) {
        let which = (number as usize - 1) % 0x8000 % 3;
        let word = Address::new(self.link(number).value() - which * 8 + 0x1c);
        let bit = 1 << (0x10 + which * 4);
        let others = word.load_plain::<u32>() & !bit;
        word.store_plain::<u32>(if on { others | bit } else { others });
    }

    /// The free shared numbers, from the first to the last.
    fn free(&self) -> Vec<u32> {
        let words = self.words();
        let mut free = vec![];
        let (mut before, mut at) = (0, words[6]);
        while at != 0 {
            let [back, next] = self.link(at).load_plain::<[u32; 2]>();
            assert_eq!(back, before);
            free.push(at);
            (before, at) = (at, next);
        }
        assert_eq!((words[7], words[3]), (before, free.len() as u32));
        free
    }

    /// X4's Remove of `handle`: to the end of the free ones.
    fn remove(&self, handle: u64) -> u8 {
        let number = handle as u32;
        let mut words = self.words();
        self.link(number).store_plain::<[u32; 2]>([words[7], 0]);
        if words[7] == 0 {
            words[6] = number;
        } else {
            self.link(words[7]).offset(4).store_plain::<u32>(number);
        }
        (words[7], words[2], words[3]) = (number, words[2].wrapping_sub(1), words[3].wrapping_add(1));
        self.at().offset(WORDS_AT).store_plain(words);
        self.set_used(number, false);
        1
    }

    /// Owned work takes a number.
    fn take(&self, own: &Own) -> Option<u64> {
        assert!(own.put_in(self.at(), || self.banks[1].as_ptr() as usize));
        own.take(self.at(), |number, place| self.insert(number, place))
    }

    /// A number is given back, from the plan's first step on (`aside`) or before.
    fn give_back(&self, own: &Own, number: u64, aside: bool) {
        assert_eq!(own.give_back(self.at(), number, aside, || self.remove(number)), 1);
    }

    /// The numbers 1 to `count` are in use.
    fn use_first(&self, count: u32) {
        for number in 1..=count {
            let i = number as usize - 1;
            self.insert(number, &Place { group: self.link(number).value() - i % 3 * 8, entry: i % 3 });
        }
    }

    /// The order with the number `handle` ends, as X4's Remove has it: the number counts one more from then on.
    fn ends(&self, own: &Own, handle: u64) {
        self.give_back(own, handle, true);
        self.count(handle).store_plain::<u16>((handle >> 18) as u16 + 1);
    }

    /// Where the list counts how often the number of `handle` was given.
    fn count(&self, handle: u64) -> Address {
        let number = handle as u32 & 0x3_ffff;
        let which = (number as usize - 1) % 0x8000 % 3;
        Address::new(self.link(number).value() - which * 8 + 0x18 + which * 2)
    }

    /// What this PC tells now.
    fn tell(&self, own: &Own) -> Vec<u64> {
        let numbers = own.untold(self.at());
        own.tell(self.at(), &numbers);
        numbers.into_iter().filter(|&number| number != 0).collect()
    }
}

/// What a PC keeps beside a list, nothing yet: too much for the stack of a test.
fn nothing_kept() -> Box<Own> {
    Box::new(const { Own::new() })
}

/// Whatever owned work takes and gives back, the shared list stays as it was, so the next number is the same on every
/// PC; own numbers go round among themselves, a shared one that owned work gives back is laid aside.
#[test]
fn owned_work_leaves_the_shared_list_alone() {
    let (list, own) = (List::new(9), nothing_kept());
    let shared: Vec<u64> = (1..=3)
        .map(|n| list.insert(n, &Place { group: list.link(1).value(), entry: n as usize - 1 }))
        .collect();
    let before = list.words();
    let taken = [(); 3].map(|()| list.take(&own).expect("free"));
    assert_eq!(taken, [0, 1, 2].map(|i| u64::from(OWN_FIRST + i)));
    list.give_back(&own, taken[1], true);
    list.give_back(&own, taken[0], false);
    list.give_back(&own, shared[1], true);
    list.give_back(&own, shared[0], true);
    assert_eq!(list.words(), before);
    assert_eq!(list.take(&own), Some(u64::from(OWN_FIRST + 3)));
    list.give_back(&own, shared[2], false);
    assert_eq!((list.words()[7], list.words()[3]), (3, before[3] + 1));
}

/// An order goes and another takes its number: in between the number is in use and nobody's, and the list does not change.
/// A number that is free, or that names an earlier order, can not be handed on.
#[test]
fn a_number_goes_from_one_order_to_the_next() {
    let list = List::new(9);
    list.use_first(4);
    let (before, holder) = (list.words(), || list.link(4).load_plain::<u64>());
    assert!(hand_on(list.at(), 4, 0));
    assert_eq!((holder(), list.words()), (0, before));
    assert!(hand_on(list.at(), 4, 0x1234));
    assert_eq!((holder(), list.words()), (0x1234, before));
    assert!([5, 1 << 18 | 4, 0].iter().all(|&nobodys| !hand_on(list.at(), nobodys, 0)));
    assert_eq!((holder(), list.free()), (0x1234, vec![5, 6, 7, 8, 9]));
}

/// An order in an owned sector ends on the owner first and on the other PC later, or the other way round: its number is
/// free again when both have told, for both in the same step and order.
#[test]
fn a_number_comes_back_when_all_have_it() {
    let pcs = [(); 2].map(|()| (List::new(20), nothing_kept()));
    let hear = |slot: u32, told: &[u64]| {
        for (list, own) in &pcs {
            assert!(told.iter().all(|&number| own.heard(list.at(), number, slot, 0b11)));
        }
    };
    for (list, _) in &pcs {
        list.use_first(12);
    }
    let [(owner, its), (other, others)] = &pcs;
    [2, 4, 5, 1].iter().for_each(|&number| owner.give_back(its, number, true));
    [1, 4].iter().for_each(|&number| other.give_back(others, number, true));
    let rest: Vec<u32> = (13..=20).collect();
    let told = [owner.tell(its), other.tell(others)];
    assert_eq!(told, [vec![2, 4, 5, 1], vec![1, 4]]);
    assert!(owner.tell(its).is_empty() && other.tell(others).is_empty());
    assert_eq!((owner.free(), other.free()), (rest.clone(), rest.clone()));
    hear(1, &told[0]);
    assert_eq!((owner.free(), other.free()), (rest.clone(), rest.clone()));
    hear(2, &told[1]);
    let now: Vec<u32> = rest.iter().copied().chain([1, 4]).collect();
    assert_eq!((owner.free(), other.free()), (now.clone(), now.clone()));
    // The rest end on the other PC, more than one message holds; a number may go round again.
    (5..=12).chain([2]).for_each(|number| other.give_back(others, number, true));
    let told = [other.tell(others), other.tell(others)];
    assert_eq!(told, [(5..=12).collect::<Vec<u64>>(), vec![2]]);
    hear(2, &told[0]);
    hear(2, &told[1]);
    let now: Vec<u32> = now.into_iter().chain([5, 2]).collect();
    assert_eq!((owner.free(), other.free()), (now.clone(), now));
    // Words as X4 would have them: 12 were in use, 4 came back.
    assert_eq!([owner, other].map(|list| list.words()[2..4].to_vec()), [vec![8, 12], vec![8, 12]]);
    // What cannot be: a number in use, none, one of the own bank, a slot no session has.
    assert!(owner.free().contains(&5) && !its.heard(owner.at(), 0, 1, 0b11));
    assert!(!its.heard(owner.at(), u64::from(OWN_FIRST), 1, 0b11) && !its.heard(owner.at(), 3, 9, 0b11));
    assert!(its.heard(owner.at(), 3, 1, 0b11) && !its.heard(owner.at(), 3, 2, 0b11));
}

/// A ship's orders are on their way to the other PC, and some end on their owner before every PC makes them anew: 1 was told
/// and heard by then, 2 told and not heard yet, 3 laid aside and not told, 4 ends with the pilot's scripts in that very step, 5
/// goes on everywhere. All go on with the numbers they had, on both PCs, and what was told of them is void. They come back when
/// both have ended them again. A number that had come back before is no order's, and nothing is changed.
#[test]
fn an_order_in_an_owners_list_goes_on() {
    let pcs = [(); 2].map(|()| (List::new(20), nothing_kept()));
    let hear = |slot: u32, told: &[u64]| {
        for (list, own) in &pcs {
            assert!(told.iter().all(|&number| own.heard(list.at(), number, slot, 0b11)));
        }
    };
    let [(owner, its), (other, others)] = &pcs;
    pcs.iter().for_each(|(list, _)| list.use_first(6));
    [6, 1].iter().for_each(|&number| owner.ends(its, number));
    other.ends(others, 6);
    hear(1, &owner.tell(its));
    hear(2, &other.tell(others));
    owner.ends(its, 2);
    let late = owner.tell(its);
    owner.ends(its, 3);
    let before = owner.free();
    assert_eq!((before.len(), before.last(), other.free()), (15, Some(&6), before.clone()));

    let goes_on = |list: &List, own: &Own| [1, 2, 3, 4, 5, 6].map(|own_one| own.goes_on(list.at(), own_one));
    assert_eq!(goes_on(owner, its), [true, true, true, false, false, false]);
    assert_eq!(goes_on(other, others), [false; 6]);
    owner.ends(its, 4);
    let waits = |list: &List, own: &Own| [1, 2, 3, 4, 5, 6].map(|own_one| own.waits(list.at(), own_one));
    owner.link(5).store_plain::<u64>(0x5555);
    assert_eq!(waits(owner, its), [true, true, true, true, false, false]);
    assert!((1..=4).all(|number| hand_on(owner.at(), number, 0x1234) && !its.waits(owner.at(), number)));
    assert_eq!((its.has_aside(), its.sum(owner.at())), (false, others.sum(other.at())));
    assert!(owner.tell(its).is_empty() && other.tell(others).is_empty());

    hear(1, &late);
    let ended = [2, 1, 3];
    ended.iter().for_each(|&number| other.ends(others, number));
    let named = |number: u64| 1 << 18 | number;
    let told = other.tell(others);
    assert_eq!((&late[..], &told[..]), (&[2][..], &ended.map(named)[..]));
    hear(2, &told);
    assert_eq!((owner.free(), other.free()), (before.clone(), before.clone()), "the owner still has them");
    ended.iter().for_each(|&number| owner.ends(its, number));
    hear(1, &owner.tell(its));
    let now: Vec<u32> = before.into_iter().chain([2, 1, 3]).collect();
    assert_eq!((owner.free(), other.free()), (now.clone(), now));
    assert_eq!(its.sum(owner.at()), others.sum(other.at()));
}

/// A player leaves: what the others have all told comes back, in the order of the numbers, and from then on nobody waits
/// for that player. Somebody plays who has loaded another save: everything laid aside comes back, told or not.
#[test]
fn nobody_waits_for_a_player_who_left() {
    let (list, own) = (List::new(12), nothing_kept());
    list.use_first(8);
    [6, 2, 5, 3, 7].iter().for_each(|&number| list.give_back(&own, number, true));
    list.tell(&own);
    let hear = |slot: u32, numbers: &[u64], there: u8| {
        assert!(numbers.iter().all(|&number| own.heard(list.at(), number, slot, there)));
    };
    hear(1, &[6, 2, 5], 0b111);
    hear(2, &[6, 2, 3], 0b111);
    assert_eq!(list.free(), [9, 10, 11, 12]);
    assert!(own.others_tell(list.at(), 0b011));
    assert_eq!(list.free(), [9, 10, 11, 12, 2, 6]);
    hear(2, &[5], 0b011);
    assert_eq!(list.free(), [9, 10, 11, 12, 2, 6, 5]);
    assert!(own.all_back(list.at()));
    assert_eq!(list.free(), [9, 10, 11, 12, 2, 6, 5, 3, 7]);
    assert!(own.all_back(list.at()) && list.tell(&own).is_empty());
}

/// Three PCs have the same numbers in use and gave them back in another order, and one has loaded a save: right before the
/// save all put their free numbers in order, and then the lists are the same.
#[test]
fn whoever_joins_gets_the_same_list() {
    let pcs = [(); 2].map(|()| (List::new(0x8000), nothing_kept()));
    for ((list, own), order) in pcs.iter().zip([[2, 5, 3], [3, 2, 5]]) {
        list.use_first(6);
        order.iter().for_each(|&number| list.give_back(own, number, false));
    }
    let sum = |(list, own): &(List, Box<Own>)| own.sum(list.at());
    assert_ne!(sum(&pcs[0]), sum(&pcs[1]));
    let evens = pcs.each_ref().map(|(list, own)| own.even_out(list.at(), None, || 0));
    assert_eq!(evens, [Some([1, 1]); 2]);
    assert_eq!(sum(&pcs[0]), sum(&pcs[1]));
    assert_eq!(pcs[0].0.free()[..5], [2, 3, 5, 7, 8]);
    assert_eq!(pcs[0].0.words()[2..6], [3, 0x8000 - 3, 0, 1]);

    let (joined, own) = (List::new(0x8000), nothing_kept());
    joined.use_first(6);
    [5, 3, 2].iter().for_each(|&number| joined.give_back(&own, number, false));
    let loaded = (joined, own);
    assert_ne!(sum(&loaded), sum(&pcs[0]), "its free numbers were given less often");
    assert_eq!(loaded.1.even_out(loaded.0.at(), evens[0], || 0), evens[0]);
    assert_eq!(sum(&loaded), sum(&pcs[0]));
    // X4 says of a number that it is a trade's: a PC that does not is another.
    let says = Address::new(loaded.0.link(1).value() + 0x1c);
    says.store_plain::<u32>(says.load_plain::<u32>() | 2 << 0x10);
    assert_ne!(sum(&loaded), sum(&pcs[0]));
    says.store_plain::<u32>(says.load_plain::<u32>() & !(2 << 0x10));
    // The save's list has a bank more: made here, unless there is no memory.
    let bank = vec![0u64; 0x55560 / 8];
    assert_eq!(loaded.1.even_out(loaded.0.at(), Some([2, 5]), || 0), None);
    assert_eq!(loaded.1.even_out(loaded.0.at(), Some([2, 5]), || bank.as_ptr() as usize), Some([2, 5]));
    assert_eq!(loaded.0.words()[2..6], [3, 0x1_0000 - 3, 0, 5]);
    // And one less, while nobody has a number of it; the counts of reuse end somewhere.
    assert_eq!(loaded.1.even_out(loaded.0.at(), Some([1, 6]), || 0), Some([1, 6]));
    assert_eq!(loaded.1.even_out(loaded.0.at(), Some([1, 0x1_0000]), || 0), None);
    assert_eq!(loaded.1.even_out(loaded.0.at(), Some([0, 7]), || 0), None);
    assert_eq!(loaded.0.free().len(), 0x8000 - 3);
}

/// The list of whoever joins is put in order before its first step: what that step gives back is the last free number then,
/// as with the PC that saved. Behind that step it stands in its place by size, and later another number is drawn.
#[test]
fn whoever_joins_has_the_list_before_its_first_step() {
    let [saves, joins, late] = [(); 3].map(|()| (List::new(0x8000), nothing_kept()));
    [&saves, &joins, &late].iter().for_each(|(list, _)| list.use_first(6));
    let first_step = |(list, own): &(List, Box<Own>)| list.give_back(own, 2, false);
    let even = saves.1.even_out(saves.0.at(), None, || 0);
    first_step(&saves);
    assert_eq!(joins.1.even_out(joins.0.at(), even, || 0), even);
    first_step(&joins);
    first_step(&late);
    assert_eq!(late.1.even_out(late.0.at(), even, || 0), even);
    assert_eq!(saves.0.free().first().zip(saves.0.free().last()), Some((&7, &2)));
    assert_eq!(joins.0.free(), saves.0.free());
    assert_eq!(joins.1.sum(joins.0.at()), saves.1.sum(saves.0.at()));
    assert_eq!(late.0.free()[..2], [2, 7]);
}

/// With something laid aside no list can be put in order: it is in use and is not.
#[test]
fn nothing_may_be_laid_aside() {
    let (list, own) = (List::new(0x8000), nothing_kept());
    list.use_first(4);
    list.give_back(&own, 3, true);
    assert!(own.has_aside() && own.even_out(list.at(), None, || 0).is_none());
    assert!(own.all_back(list.at()) && !own.has_aside());
    assert_eq!(own.even_out(list.at(), None, || 0), Some([1, 1]));
}

/// What a PC saved has numbers of its own: whoever loads it gives the others.
#[test]
fn own_numbers_of_the_saving_pc_are_in_use() {
    let (list, own) = (List::new(9), nothing_kept());
    assert_eq!([(); 3].map(|()| list.take(&own)), [0, 1, 2].map(|i| Some(u64::from(OWN_FIRST) + i)));
    let shared = own.sum(list.at());
    let loaded = nothing_kept();
    loaded.own_anew(list.at());
    assert_eq!(list.take(&loaded), Some(u64::from(OWN_FIRST) + 3));
    list.give_back(&loaded, u64::from(OWN_FIRST) + 1, true);
    assert_eq!(loaded.sum(list.at()), shared, "no other PC has them");
}

/// This PC has a whole bank of own numbers, each given once; then there is none, and none is made up.
#[test]
fn own_numbers_end() {
    let (list, own) = (List::new(9), nothing_kept());
    for number in OWN_FIRST..=OWN_LAST {
        assert_eq!(list.take(&own), Some(u64::from(number)));
    }
    assert_eq!((list.take(&own), OWN_LAST), (None, (1 << 18) - 1));
    list.give_back(&own, 0x3_9000, true);
    assert_eq!((list.take(&own), list.take(&own)), (Some(0x3_9000), None));
}

/// X4 takes the bank out at a load: then all own numbers are free again. A bank X4 uses itself is left alone.
#[test]
fn a_load_begins_the_own_numbers_anew() {
    let (list, own) = (List::new(9), nothing_kept());
    assert!(list.take(&own).is_some() && list.take(&own).is_some());
    let bank = list.at().offset(BANKS + OWN_BANK * 8);
    bank.store_plain::<usize>(0);
    assert_eq!(list.take(&own), Some(u64::from(OWN_FIRST)));
    bank.store_plain::<usize>(0x1000);
    assert!(!own.put_in(list.at(), || 0));
    assert!(own.take(list.at(), |_, _| 0).is_none());
}

#[test]
fn a_sector_with_an_owner_names_what_every_pc_makes_in_its_zones() {
    let [none, second] = [0, 2];
    assert!(local::is_named_by_sector(second, false, true));
    assert!(!local::is_named_by_sector(none, false, true), "the zones are the same on every PC");
    assert!(!local::is_named_by_sector(second, true, true), "no other PC has it, nor a number for it");
    assert!(!local::is_named_by_sector(second, false, false), "it is a part of something with one name");
}
