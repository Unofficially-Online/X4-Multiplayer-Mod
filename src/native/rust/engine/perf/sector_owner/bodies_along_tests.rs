//! Tests of what takes a ship's body along when the ship is put.
use x4::Address;
use x4::data::jolt_body;

use super::bodies_along::centimetres;
use super::put_back::{Place, by};

/// A place like that of a drone that was launched, and one some 1.2 km on, as far as its owner's PC had it at the first look; both
/// are turned the same way.
const LAUNCHED: [f32; 3] = [-40_989.85, 200.0, 11_300.0];
const FLOWN: [f32; 3] = [-40_239.85, 200.0, 12_237.5];
/// Of a turn, the last number of one that turns nothing.
const NONE: f32 = 1.0;

fn place([x, y, z]: [f32; 3]) -> Place {
    [x, y, z, 0.0, 0.0, 0.0, 0.0, NONE].map(f32::to_bits)
}

/// X4's step with a ship at `ship` that has this `body`: one that touches something is put where its body is, else the body
/// goes where the ship is.
fn step(ship: &mut Place, body: &mut Place, touches: bool) {
    if touches { *ship = *body } else { *body = *ship }
}

/// The body goes where the thing at `ship` is.
fn along(ship: Place, body: &mut Place) {
    let mut own = [0_u32; 32];
    let from = jolt_body::proposed::POSITION / 4;
    own[from..][..4].copy_from_slice(&body[..4]);
    own[jolt_body::proposed::ROTATION / 4..][..4].copy_from_slice(&body[4..]);
    let mut record = [0_u32; 32];
    let at = |own: &mut [u32; 32]| Address::new(own.as_mut_ptr().expose_provenance());
    let (own, record) = (at(&mut own), at(&mut record));
    let put = |_| {
        own.offset(jolt_body::proposed::POSITION).store_plain(ship);
    };
    *body = by(record, own, put).1.expect("it was put");
}

/// 27-meet: a drone that touches something at the place of its launch. Put alone, it is back behind the next step, however often
/// it is put; with its body it stays where it was put.
#[test]
fn a_ship_that_touches_something_stays_where_it_is_put() {
    let (old, new) = (place(LAUNCHED), place(FLOWN));
    for goes_along in [false, true] {
        let (mut ship, mut body) = (old, old);
        for _ in 0..8 {
            ship = new;
            if goes_along {
                along(ship, &mut body);
            }
            step(&mut ship, &mut body, true);
        }
        assert_eq!(ship, if goes_along { new } else { old });
    }
}

/// One that touches nothing was right without that: X4 takes the body along itself.
#[test]
fn a_ship_that_flies_free_needs_none_of_it() {
    let (mut ship, mut body) = (place(FLOWN), place(LAUNCHED));
    step(&mut ship, &mut body, false);
    assert_eq!((ship, body), (place(FLOWN), place(FLOWN)));
}

/// The way between two places, without what the fourth number says.
#[test]
fn the_way_is_in_centimetres() {
    let (old, mut new) = (place(LAUNCHED), place(FLOWN));
    assert!((120_000..=120_100).contains(&centimetres(&old, &new)));
    new[3] = 5.0_f32.to_bits();
    assert_eq!(centimetres(&place(FLOWN), &new), 0);
}
