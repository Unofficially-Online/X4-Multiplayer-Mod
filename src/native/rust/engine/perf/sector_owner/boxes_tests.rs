use super::boxes::named;

/// A box that stands at `place`, with `size` in all other numbers.
fn numbers(place: [f32; 3], size: f32) -> impl Iterator<Item = u32> {
    place.into_iter().chain([size; 19]).map(f32::to_bits)
}

/// A hair more in the place changes the first byte alone, in the size the second one, and the name stays.
#[test]
fn the_line_tells_a_place_from_a_size() {
    let here = named(numbers([-13_812.3, 188.9, 18_780.1], 3_531.082_5));
    let place = named(numbers([-13_812.3, 188.9, 18_780.123], 3_531.082_5));
    let size = named(numbers([-13_812.3, 188.9, 18_780.1], 3_531.082_8));
    assert_eq!(here.0, u64::from(-13_812_i32 as u32) << 32 | 18_780);
    assert_eq!([place.0, size.0], [here.0; 2]);
    assert_eq!([place.1 & 0xff, size.1 >> 8], [here.1 & 0xff, here.1 >> 8]);
    assert!(place.1 != here.1 && size.1 != here.1);
}
