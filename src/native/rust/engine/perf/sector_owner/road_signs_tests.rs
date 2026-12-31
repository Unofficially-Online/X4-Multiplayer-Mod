//! The signs beside a highway.
use super::moves::nearest;
use super::road_signs::{X4Would, x4_would};

/// X4 ranks a zone of the map before one it made for ships, in whatever order they stand; with none around it makes one.
#[test]
fn what_x4_would_do_goes_by_the_zones_around_the_sign() {
    let would = |around: &[bool]| x4_would(around.iter().copied());
    assert_eq!(would(&[]), X4Would::Make);
    assert_eq!(would(&[true]), X4Would::Ships);
    assert_eq!(would(&[true, true]), X4Would::Ships);
    assert_eq!(would(&[false]), X4Would::Map);
    assert_eq!(would(&[true, false]), X4Would::Map);
    assert_eq!(would(&[false, true]), X4Would::Map);
}

/// The sign of the red: a zone made for ships lies nearer than the station's, and is not asked at all.
#[test]
fn a_sign_hangs_in_the_zone_of_the_map_next_to_it() {
    let sign = [20_000.0_f32, 0.0, 5_000.0];
    let of_the_map = [("far", 0, [90_000.0, 0.0, 0.0]), ("the station's", 0, [25_000.0, 0.0, 30_000.0])];
    assert_eq!(nearest(of_the_map.into_iter(), sign), Some("the station's"));
    assert_eq!(nearest(core::iter::empty::<(u8, u64, [f32; 3])>(), sign), None);
}
