//! What the log says of a ship that comes off a highway.
extern crate std;

use x4::{Cell, Row};

use super::way_out::{Piece, Way, keeps, place_of, seen_at, write};

const WAY: Way = Way {
    space: 0x9a60d,
    lies: 0x3f80_0000,
    model: 0x02c4_f610,
    aim: [1, 2, 3, 4],
    many: 2,
    points: [(0xa0, [5, 6, 7, 8]), (0, [9, 10, 11, 12]), (0, [0; 4])],
    asked: [17, 18, 19, 20],
    by: [0x9a60d, 0xb0, 1, 0],
    anew: 1,
};
const PIECE: Piece =
    Piece { tick: 5_533, sector: 0x98fcb, ship: 0x86ff1, road: 0x9e4a0, way: WAY, place: [13, 14, 15, 16] };

fn written(own: &Piece) -> std::string::String {
    let mut out = [0u8; 1024];
    let mut row = Row::begin(&mut out);
    write(&mut row, own);
    let length = row.len();
    std::string::String::from_utf8(out[..length].to_vec()).unwrap()
}

/// A piece names the ship, what flies it and to where, and as many points as its way has.
#[test]
fn a_piece_has_what_lies_before_the_ship() {
    let says = " 5533:86ff1:9a60d:9e4a0/3f800000:2c4f610:1,2,3,4:2~a0,5,6,7,8~0,9,a,b,c:d,e,f,10:11,12,13,14:9a60d~b0~1~0:1";
    assert_eq!(written(&PIECE), says);
    // Without a way it says so.
    let none = Piece { way: Way { many: 0, ..WAY }, ..PIECE };
    let says = " 5533:86ff1:9a60d:9e4a0/3f800000:2c4f610:1,2,3,4:0:d,e,f,10:11,12,13,14:9a60d~b0~1~0:1";
    assert_eq!(written(&none), says);
}

/// The longest piece has room in what the row keeps for it.
#[test]
fn the_longest_piece_fits() {
    let place = [u32::MAX.into(); 4];
    let way = Way {
        space: u64::MAX,
        lies: u32::MAX,
        model: u32::MAX,
        aim: place,
        many: u32::MAX,
        points: [(u64::MAX, place); 3],
        asked: place,
        by: [u64::MAX; 4],
        anew: u8::MAX,
    };
    let most = Piece { tick: u32::MAX.into(), sector: u64::MAX, ship: u64::MAX, road: u64::MAX, way, place };
    assert!(written(&most).len() < super::way_out::PIECE);
}

/// A ship that has crossed is looked at for 60 steps, one that comes off a highway for 200.
#[test]
fn a_crossing_is_followed_for_less_long() {
    assert_eq!(seen_at(3_820) + 200, 3_880);
    assert_eq!(seen_at(10), 0);
}

/// The fourth number of a row says nothing, each of the others does.
#[test]
fn a_place_is_told_by_what_counts() {
    let rows: [u32; 16] = core::array::from_fn(|i| i as u32 + 1);
    let own = place_of(rows);
    assert_eq!(own[..3], [1, 2, 3]);
    for i in 0..16 {
        let mut other = rows;
        other[i] ^= 1;
        assert_eq!(place_of(other) == own, i % 4 == 3, "{i}");
    }
}

/// Who stays keeps the order.
#[test]
fn the_others_go() {
    let list = [1, 2, 3, 4, 5].map(Cell::new);
    assert_eq!(keeps(&list, |own| own % 2 == 1), 3);
    assert_eq!([0, 1, 2].map(|i: usize| list[i].get()), [1, 3, 5]);
}
