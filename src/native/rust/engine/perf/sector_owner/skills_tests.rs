//! What a record of an experience says, and how X4 reads how much of it there is.
use super::skills::{Lesson, Role, number};

#[test]
fn an_experience_is_read_as_it_was_told() {
    let pilot = Lesson { who: 7, name: 0x1234_5678_9abc_def0, crew: None, part: 0.25 };
    let crew = Lesson { crew: Some(0x8000_0002), part: -1.0, ..pilot };
    let nobody = Lesson { crew: Some(0), ..pilot };
    for own in [pilot, crew, nobody] {
        let numbers = own.numbers(4_000);
        assert_eq!(Lesson::of(&numbers), own);
        assert_eq!([numbers[4], numbers[5], numbers[6], numbers[7]], [0, 0, 0, 4_000], "it is no lack");
    }
    assert_ne!(pilot.numbers(1), nobody.numbers(1), "a crew with no mark is no person");
}

#[test]
fn a_part_is_read_as_x4_reads_a_number() {
    let half = f64::from(0.5_f32).to_bits();
    assert_eq!([number(1, 3), number(3, 4)], [Some(3.0), Some(4.0)]);
    // Behind the four bytes of a short value stands anything.
    assert_eq!(number(4, 0xffff_ffff_0000_0000 | u64::from(0.5_f32.to_bits())), Some(0.5));
    assert_eq!([number(9, half), number(0x54, half)], [Some(0.5), None]);
}

#[test]
fn a_role_has_its_mark_where_x4_reads_it() {
    assert_eq!(Role::new(0x55aa).mark, 0x55aa);
    assert_eq!([core::mem::offset_of!(Role, mark), size_of::<Role>()], [0x16c, 0x170]);
}
