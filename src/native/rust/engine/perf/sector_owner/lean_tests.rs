//! What the switch means, and who gets a sector then.
use super::lean::{add, parse};
use super::travel::deal;

/// A slot and a percentage; anything else leaves the deal as it is.
#[test]
fn the_switch_names_a_player_and_a_part() {
    assert_eq!([b"2:40" as &[u8], b"1:5", b"8:99"].map(parse), [Some((2, 40)), Some((1, 5)), Some((8, 99))]);
    assert_eq!(
        [b"" as &[u8], b"0", b"2", b"2:", b"9:10", b"0:10", b"2:100", b"2:x", b"240"].map(parse),
        [None; 9]
    );
}

/// Who is counted to have more gets less of what is dealt out, and still what they are alone near.
#[test]
fn a_player_with_more_to_do_gets_less() {
    let shares = |lean| {
        let mut loads = [0; 8];
        add(&mut loads, lean, 100);
        let given = [10; 10].map(|objects| deal(&mut loads, 0b11, 0, objects));
        [1, 2].map(|slot| given.iter().filter(|&&own| own == slot).count())
    };
    assert_eq!([(0, 0), (2, 40), (1, 40), (2, 99)].map(shares), [[5, 5], [7, 3], [3, 7], [10, 0]]);
    let mut loads = [0; 8];
    add(&mut loads, (2, 99), 100);
    assert_eq!(deal(&mut loads, 0b11, 2, 10), 2);
}
