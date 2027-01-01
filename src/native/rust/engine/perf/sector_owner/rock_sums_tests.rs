//! Tests of the numbers for a sector's rocks.
use super::rock_sums::of;

/// Three rocks, each by its name, its holders and what is in it.
const ROCKS: [[u64; 3]; 3] = [[0xffff_ff91, 0, 980], [0xffff_ffa8, 1, 40], [0xffff_ff67, 0, 0]];

/// X4 keeps them in another order on each PC.
#[test]
fn the_order_says_nothing() {
    let [a, b, c] = ROCKS;
    assert_eq!(of([a, b, c].into_iter()), of([c, a, b].into_iter()));
    assert_eq!(of([].into_iter()), [0; 4]);
}

/// What is unlike shows in its own number, and only there.
#[test]
fn each_number_says_one_thing() {
    let whole = of(ROCKS.into_iter());
    let unlike = |rocks: [[u64; 3]; 3]| {
        let now = of(rocks.into_iter());
        [0, 1, 2, 3].map(|i| now[i] != whole[i])
    };
    let [a, b, c] = ROCKS;
    assert_eq!(unlike([a, [b[0], 0, b[2]], c]), [false, false, true, false]);
    assert_eq!(unlike([a, [b[0], b[1], 41], c]), [false, false, false, true]);
    assert_eq!(unlike([a, b, [7, 0, 0]]), [false, true, true, true]);
    assert_eq!(of([a, b].into_iter())[0], 2);
}

/// One rock twice is not the same as none: a sum and no mix by bits alone.
#[test]
fn two_alike_do_not_go_out() {
    let [a, ..] = ROCKS;
    assert_ne!(of([a, a].into_iter())[1], 0);
}
