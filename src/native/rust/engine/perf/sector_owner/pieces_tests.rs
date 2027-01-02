//! A piece's form, and the number its record knows it by.
extern crate std;
use std::sync::Mutex;
use std::vec;
use std::vec::Vec;

use super::leave::{BYTES, Leaving};
use super::pack::unpack;
use super::pieces::{
    Piece, SHUT_STEPS, Writing, comes_out, digest, go_out, has_no_way, has_one, is_shut_for_good,
    left_behind, may_be_behind, mean, names_none, room, sectors_wait, ships_wait, steps_shut, with_room,
};
use super::records;
use super::squeeze::{CODED, PLAIN, Tables, opened};

/// `bytes` at the beginning of the room; None when they have none.
fn put(room: &mut [u8], bytes: &[u8]) -> Option<usize> {
    room.get_mut(..bytes.len())?.copy_from_slice(bytes);
    Some(bytes.len())
}

/// A piece is read as it was written, and one that is cut or had too little room is none.
#[test]
fn a_piece_is_read_as_it_was_written() {
    let mut crossing = Leaving::NOTHING;
    crossing.set_key(0, 1 << 63 | 5);
    crossing.set_one_owner();
    let write = |room: &mut [u8]| {
        let mut piece = Writing::begin(room, &crossing)?;
        piece.part(|room| put(room, &[1, 2, 3, 4, 5]))?;
        piece.part(|_| Some(0))?;
        piece.part(|room| put(room, &[6, 7]))?;
        piece.part(|room| put(room, &[8]))?;
        piece.part(|room| put(room, &[10, 11, 12]))?;
        piece.part(|room| put(room, &[13]))?;
        piece.end(|room| put(room, &[9]))
    };
    let whole = BYTES + 4 + 5 + 4 + 4 + 2 + 4 + 1 + 4 + 3 + 4 + 1 + 1;
    let mut room = vec![0xee; whole + 3];
    assert_eq!(write(&mut room), Some(whole));
    let piece = Piece::read(&room[..whole]).expect("whole");
    let orders: &[u8] = &[1, 2, 3, 4, 5];
    let helm: &[u8] = &[10, 11, 12];
    assert_eq!(
        piece,
        Piece {
            crossing,
            orders,
            holds: &[],
            stores: &[6, 7],
            people: &[8],
            helm,
            turned: &[13],
            state: &[9]
        }
    );
    assert!(piece.crossing.has_one_owner() && !Leaving::NOTHING.has_one_owner());
    for short in [0, BYTES - 1, BYTES + 3, BYTES + 8, BYTES + 12] {
        assert!(Piece::read(&room[..short]).is_none(), "{short}");
        assert_eq!(write(&mut room.clone()[..short]), None, "{short}");
    }
}

/// Only steps in a row count: a slow line is not one that is not there.
#[test]
fn a_way_is_shut_only_when_nothing_goes() {
    let row = [true, true, false, true, true, true];
    let steps = row.map({
        let mut before = 0;
        move |shut| {
            before = steps_shut(before, shut);
            before
        }
    });
    assert_eq!(steps, [1, 2, 0, 1, 2, 3]);
}

/// A piece somebody confirms late is none that is lost, and when it has come the game is in step again (row 643: 1,509 steps).
#[test]
fn what_comes_late_is_not_lost() {
    let waits = |steps: u64| (0..steps).fold(0, |before, _| steps_shut(before, true));
    for late in [900, 934, 1_509, SHUT_STEPS - 1] {
        assert!(!is_shut_for_good(waits(late)), "{late}");
    }
    assert!(is_shut_for_good(waits(SHUT_STEPS)) && is_shut_for_good(waits(SHUT_STEPS + 1)));
    assert!(!is_shut_for_good(steps_shut(waits(SHUT_STEPS + 1), false)));
}

/// Who plays alone has no lane and misses none; with somebody else there it must be.
#[test]
fn nobody_misses_a_way_to_nobody() {
    assert!(!has_no_way(-1, false));
    assert!(has_no_way(-1, true));
    assert!(!has_no_way(0, true));
}

/// Nobody has room for endless pieces whose names wait: with 96 of them a PC begins no new one. 0 is the red game.
#[test]
fn only_so_many_pieces_wait_for_their_names() {
    assert_eq!([None, Some(1), Some(0)].map(may_be_behind), [96, 96, u64::MAX]);
    assert!(names_none(records::NEWS[0], &[0; 8]) && !names_none(records::TURN, &[7; 8]));
}

/// A sector waits behind what fills the line, 64 KB on a line nobody knows, and never behind more than a ship.
#[test]
fn a_sector_waits_behind_what_fills_the_line() {
    let kb = |n: i64| n << 10;
    for (fill, wait) in [(0, 64), (64, 64), (65, 65), (256, 256), (257, 256)] {
        assert_eq!(sectors_wait(kb(fill)), kb(wait), "{fill}");
    }
    assert_eq!(sectors_wait(-1), kb(64));
    for (fill, wait) in [(0, 128), (100, 200), (128, 256), (256, 256)] {
        assert_eq!(ships_wait(kb(fill)), kb(wait), "{fill}");
    }
}

/// Turns that have begun and told nothing yet take their share of the line: the next one waits for them.
#[test]
fn a_turn_counts_before_it_is_told() {
    let each = [90 << 10, 90 << 10, 10 << 10].into_iter().fold(0, mean);
    assert_eq!(each, 70 << 10);
    let left = |turns| left_behind(sectors_wait(200 << 10), turns, each) >> 10;
    assert_eq!([0, 1, 2, 3].map(left), [200, 130, 60, -10]);
    assert_eq!(left_behind(64 << 10, 5, 0), 64 << 10, "nobody knows yet what one brings");
}

/// Every byte and the length count: a file of the same name from another session is not taken for the piece.
#[test]
fn a_piece_has_its_own_number() {
    let own = [7u8, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let mark = digest(&own);
    assert_eq!(mark, digest(&own.clone()));
    assert!((0..own.len()).all(|length| digest(&own[..length]) != mark));
    for i in 0..own.len() {
        let mut other = own;
        other[i] ^= 1;
        assert_ne!(digest(&other), mark, "{i}");
    }
}

/// Only a sector that stays with this PC has a turn that tells of a ship that came in without its state: not one that it hands
/// over, nor one that is everybody's or another PC's by the time the crossing is told.
#[test]
fn a_ship_is_told_of_by_a_next_turn_only() {
    use super::Decides::{Elsewhere, Everyone, Here};
    let all = [(Here, false), (Here, true), (Everyone, false), (Everyone, true), (Elsewhere, false)];
    let told = all.map(|(decides, leaves)| super::leave::has_next_turn(decides, leaves));
    assert_eq!(told, [true, false, false, false, false]);
}

/// A crossing between two sectors of one owner waits for a way, and its ship takes something on its rope meanwhile, or the
/// sector it goes into is to be everybody's: it is told whole then, or the thing would cross on its owner's PC alone, and
/// nobody would tell what the ship is. Any other stays as it was kept.
#[test]
fn a_ship_that_must_be_told_whole_is() {
    let mut crossing = Leaving::NOTHING;
    crossing.set_key(0, 7);
    let whole = crossing;
    crossing.set_one_owner();
    assert_eq!(crossing.whole_when(false), crossing);
    assert_eq!(crossing.whole_when(true), whole);
    assert_eq!(whole.whole_when(false), whole);
}

/// What an owner built for the ways of ships goes as a piece: its record waits until every PC has it (near99-rate: it did not, and
/// player 1's PC lost two octrees).
#[test]
fn octrees_wait_for_their_piece() {
    assert!(
        has_one(records::OCTREES)
            && has_one(records::TURNED)
            && has_one(records::TURN)
            && !has_one(records::DEATH)
    );
}

/// What went out last, packed, in the form it goes in.
static WENT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Stands for C's: every piece goes.
extern "C" fn goes(_: u32, _: u64, piece: *const u8, length: usize) -> i32 {
    *WENT.lock().unwrap() = x4::c::slice(piece, length).to_vec();
    1
}

/// The first byte of what went out last, and the piece it was.
fn went(room: &mut [u8]) -> (u8, Option<usize>) {
    let went = WENT.lock().unwrap();
    let mut tables: Tables = [0; size_of::<Tables>() / size_of::<u16>()];
    let mut codes = vec![0; 9_000];
    (went[0], opened(&went, &mut tables, &mut codes).and_then(|packed| unpack(&[], packed, room)))
}

/// A PC tells what it lacks of a turn while it reads that turn in the room for a piece: what happened in the turn is heard
/// behind it (near98-rate, near99-rate: the keys lay over it, and 21 events were lost on that PC alone).
#[test]
fn what_is_told_beside_a_piece_leaves_it_alone() {
    let turn: Vec<u8> = (0..200).collect();
    let keys = [0xabu8; 64];
    let read = with_room(|room| put(room, &turn)).unwrap();
    let (numbers, _) = go_out(goes, 7, None, &keys).unwrap();
    assert_eq!(read, turn);
    let [_, bytes, mark, tick, ..] = numbers.unwrap();
    assert_eq!((bytes, mark, tick), (64, digest(&keys), 7));
    let mut came = [0u8; 4_000];
    assert_eq!(went(&mut came), (PLAIN, Some(64)));
    assert_eq!(came[..64], keys);
    // One whose bytes have frequent ones among them goes in codes, and leaves the turn alone, too.
    let many: [u8; 4_000] = core::array::from_fn(|at| (at * at * at >> 7) as u8 % 11);
    let (_, bytes) = go_out(goes, 7, None, &many).unwrap();
    assert_eq!((went(&mut came), WENT.lock().unwrap().len()), ((CODED, Some(4_000)), bytes));
    assert!(came == many && bytes < 3_000, "{bytes}");
    // What would not come out of its codes as it was is found out before it goes.
    let sent = WENT.lock().unwrap().clone();
    let (mut tables, mut codes): (Tables, _) = ([0; size_of::<Tables>() / size_of::<u16>()], vec![0; 9_000]);
    let left = opened(&sent, &mut tables, &mut codes).unwrap();
    assert!(comes_out(&sent, left) && !comes_out(&sent, &left[1..]) && !comes_out(&sent[1..], left));
    assert_eq!(read, turn);
    // As it was done before, through the room, the keys lie where the turn is read.
    assert!(with_room(|room| put(room, &keys)).is_some());
    assert_eq!((room().as_ptr(), &room()[..64]), (read.as_ptr(), &keys[..]));
}
