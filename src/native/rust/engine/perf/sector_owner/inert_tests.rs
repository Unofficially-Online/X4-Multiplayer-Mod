//! Tests of how hard a body is to turn, worked out anew on every PC in the same step.
extern crate std;

use std::boxed::Box;

use x4::Address;
use x4::data::component::slot::{IS_CLASS, IS_REAL_CLASS};
use x4::data::{jolt_body, jolt_motion_properties, jolt_shape, physics_body_record};

use super::inert::{by, is_weighed, number, weighs};

type Words = [u64; 32];
/// How hard player 1's big ship is to turn, as the PC has it that made its body with turned guns, and as the other one.
const TURNED: [u32; 8] = [0x2f1a_0b31, 0x2e90_4410, 0x2e91_7d02, 0, 0x3a10_0000, 0, 0, 0x3f80_0000];
const AT_REST: [u32; 8] = [0x2f1a_0b2f, 0x2e90_4412, 0x2e91_7d02, 0, 0x3a0f_ff00, 0, 0, 0x3f80_0000];
const MASS: u32 = 0x3400_0000;

/// Words of X4's memory that stay for good, all 0.
fn block() -> Address {
    Address::new(Box::leak(Box::<Words>::new([0; 32])).as_mut_ptr().expose_provenance())
}

/// A record and its body, which has a mass from X4's files and is as `hard` to turn as that. The ship's second one, if `is_second`.
fn ship(hard: [u32; 8], is_second: bool) -> (Address, Address, Address) {
    let [record, body, motion, shape] = [(); 4].map(|()| block());
    record.offset(physics_body_record::NO_FEEDBACK.offset).store_plain(u8::from(is_second));
    shape.offset(jolt_shape::proposed::TYPE).store_plain(jolt_shape::proposed::TYPE_DECORATED as u8);
    shape
        .offset(jolt_shape::proposed::SUBTYPE.offset)
        .store_plain(jolt_shape::proposed::SUBTYPE_DEFINED_MASS as u8);
    body.offset(jolt_body::proposed::MOTION_PROPERTIES).store_plain(motion);
    body.offset(jolt_body::proposed::SHAPE).store_plain(shape);
    motion.offset(jolt_motion_properties::proposed::INVERSE_INERTIA).store_plain(hard);
    motion.offset(jolt_motion_properties::proposed::INVERSE_MASS).store_plain(MASS);
    (record, body, motion)
}

/// How hard the body with this `motion` is to turn.
fn hard(motion: Address) -> [u32; 8] {
    motion.offset(jolt_motion_properties::proposed::INVERSE_INERTIA).load_plain()
}

/// docks37-own1: one PC made the ship's body with its guns turned, the other one with all at rest. Behind it both have the same.
#[test]
fn a_ship_is_as_hard_to_turn_on_both() {
    let after = [TURNED, AT_REST].map(|before| {
        let (record, body, motion) = ship(before, false);
        by(record, body, (0x92dab, true), |shape| {
            assert!(!shape.is_null());
            motion.offset(jolt_motion_properties::proposed::INVERSE_INERTIA).store_plain(AT_REST);
        });
        hard(motion)
    });
    assert_eq!(after, [AT_REST; 2]);
}

/// X4 makes a ship's second body before it has parts and leaves it so: so do we. And what never moves, or has no mass from X4's
/// files, is left alone.
#[test]
fn what_x4_does_not_work_out_so_is_left_alone() {
    let never = |_| panic!("not this one");
    let (record, body, motion) = ship(TURNED, true);
    by(record, body, (0x92dab, true), never);
    assert_eq!(hard(motion), TURNED);
    let (record, body, _) = ship(TURNED, false);
    let shape = body.offset(jolt_body::proposed::SHAPE).load_plain::<Address>();
    shape.offset(jolt_shape::proposed::SUBTYPE.offset).store_plain(0_u8);
    by(record, body, (0x92dab, true), never);
    let (record, body, _) = ship(TURNED, false);
    body.offset(jolt_body::proposed::MOTION_PROPERTIES).store_plain(Address::NULL);
    by(record, body, (0x92dab, true), never);
}

/// The number all PCs compare tells two ships and two turns apart, and not X4's fourth number, which says nothing.
#[test]
fn the_number_tells_who_is_how_hard_to_turn() {
    let own = number(7, &TURNED);
    assert_ne!(own, number(8, &TURNED));
    assert_ne!(own, number(7, &AT_REST));
    let mut other = TURNED;
    other[3] = 1;
    assert_eq!(own, number(7, &other));
}

/// The mass the shape and the record of the ship say, and how a push moves it. As bits.
fn mass((record, body, motion): (Address, Address, Address)) -> [u32; 3] {
    let shape = body.offset(jolt_body::proposed::SHAPE).load_plain::<Address>();
    [
        shape.offset(jolt_shape::proposed::WEIGHT.offset).load_plain(),
        record.offset(physics_body_record::proposed::WEIGHT.offset).load_plain(),
        motion.offset(jolt_motion_properties::proposed::INVERSE_MASS).load_plain(),
    ]
}

/// row130-0557-20: ship 6f451 weighed 23.115 on one PC, with the cargo it had when its body was made, and 16.795 on the other.
/// Behind it both say the same; the first body moves by it when X4 has worked it out (`by`), the second one, a ball, at once.
#[test]
fn a_ship_weighs_the_same_on_both() {
    let ball = |mass: f32| {
        let all = (2.5 * mass.recip()).to_bits();
        [all, all, all, all, 0, 0, 0, 0x3f80_0000]
    };
    for is_second in [false, true] {
        let after = [23.115_f32, 16.795].map(|before| {
            let own = ship(if is_second { ball(before) } else { TURNED }, is_second);
            own.2.offset(jolt_motion_properties::proposed::INVERSE_MASS).store_plain(before.recip());
            weighs(own.0, own.1, before, Some(0x6f451));
            weighs(own.0, own.1, 16.795, Some(0x6f451));
            let [shape, record, moves] = mass(own);
            assert_eq!([shape, record], [16.795_f32.to_bits(); 2]);
            assert_eq!(moves == 16.795_f32.recip().to_bits(), is_second || before < 20.0);
            hard(own.2)
        });
        assert_eq!(after, if is_second { [ball(16.795); 2] } else { [TURNED; 2] });
    }
}

/// X4 makes nothing lighter than a hundredth; where it says no weight, and for a shape without a mass of its own, nothing changes.
#[test]
fn a_weight_x4_would_not_give_is_not_given() {
    let own = ship(TURNED, false);
    let least = [0.01_f32.to_bits(); 2];
    weighs(own.0, own.1, 0.0, None);
    assert_eq!(mass(own)[..2], least);
    weighs(own.0, own.1, f32::NAN, None);
    assert_eq!(mass(own)[..2], least);
    let shape = own.1.offset(jolt_body::proposed::SHAPE).load_plain::<Address>();
    shape.offset(jolt_shape::proposed::SUBTYPE.offset).store_plain(0_u8);
    weighs(own.0, own.1, 7.0, None);
    assert_eq!(mass(own)[..2], least);
}

/// THE FAULT, turns309-0584, a2d00: the body one PC had made while the ship lived weighed its cargo of 38 as well, the one the
/// other PC made of the wreck did not, and a wreck, which X4 says is no ship, was not weighed anew.
#[test]
fn the_wreck_of_a_ship_weighs_what_is_left() {
    type Is = extern "C" fn(Address, i32) -> u8;
    extern "C" fn yes(_: Address, class: i32) -> u8 {
        (class == 0x75).into()
    }
    extern "C" fn no(_: Address, _: i32) -> u8 {
        0
    }
    let is = |now: Is, made: Is| {
        let mut table = [0u64; 574];
        table[IS_CLASS.offset() / 8] = now as usize as u64;
        table[IS_REAL_CLASS.offset() / 8] = made as usize as u64;
        let object = [table.as_ptr() as u64];
        is_weighed(Address::new(object.as_ptr() as usize))
    };
    assert_eq!([is(yes, yes), is(no, yes), is(no, no)], [true, true, false], "a ship, a wreck, a rock");
    assert!(!is_weighed(Address::NULL));

    let after = [84.638_f32, 46.638].map(|before| {
        let own = ship(TURNED, false);
        weighs(own.0, own.1, before, None);
        assert_eq!(weighs(own.0, own.1, 46.638, Some(0xa2d00)), before > 50.0);
        mass(own)
    });
    assert_eq!(after[0], after[1]);
}
