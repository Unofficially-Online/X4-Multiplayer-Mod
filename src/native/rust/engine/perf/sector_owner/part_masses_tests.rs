use super::part_masses::{Masses, halves, stands, turning, whole, word};

fn part(mass: f32, turns: f32) -> Masses {
    let mut own = [0.0; 20];
    (own[0], own[4]) = (mass, turns);
    Masses(own)
}

#[test]
fn a_part_is_told_by_its_mass_its_turning_and_its_kind() {
    let [high, low, turns, kind] = halves(&part(1.5, 2.0), 0x1102);
    assert_eq!(u32::from(high) << 16 | u32::from(low), 1.5_f32.to_bits());
    assert_eq!((turns, kind), (turning(&part(1.5, 2.0)) as u16, 0x1102));
    assert_ne!(turning(&part(1.5, 2.0)), turning(&part(1.5, 2.5)));
}

#[test]
fn the_order_of_the_parts_says_nothing_and_each_part_does() {
    let of = |all: [(f32, f32); 2]| word(true, all.into_iter().map(|(mass, turns)| part(mass, turns)));
    let one = of([(1.0, 2.0), (3.0, 4.0)]);
    assert_eq!(one, of([(3.0, 4.0), (1.0, 2.0)]));
    assert_ne!(one, of([(1.0, 2.0), (3.0, 5.0)]));
    assert_ne!(one, of([(1.5, 2.0), (3.0, 4.0)]));
}

#[test]
fn the_body_is_told_by_what_it_has_and_what_its_shape_says_now() {
    let hard = [1, 2, 3, 4, 5, 6, 7, 8];
    let own = Masses(core::array::from_fn(|at| at as f32));
    let all = whole(&hard, 9, 0x3f, &own, [0.5, -0.5, 0.25]);
    assert_eq!((&all[..8], all[8], all[9]), (&hard[..], 9, 0x3f));
    assert_eq!(all[10..17], [0.0, 4.0, 5.0, 6.0, 9.0, 10.0, 14.0_f32].map(f32::to_bits));
    assert_eq!(all[17..], [0.5, -0.5, 0.25_f32].map(f32::to_bits));
}

#[test]
fn a_part_stands_where_all_its_six_numbers_say() {
    let pose = [0x2_0000_0001, 0x4_0000_0003, 0x6_0000_0005];
    assert_eq!(stands(pose, 1), [1, 2, 3, 4, 5, 6, 1]);
    assert_eq!(stands(pose, 0)[6], 0);
}

#[test]
fn the_first_bit_says_that_the_parts_are_not_the_holders() {
    let of = |is_holders| word(is_holders, [part(1.0, 2.0)].into_iter());
    assert_eq!(of(true) & 0x8000, 0);
    assert_eq!(of(false), of(true) | 0x8000);
}
