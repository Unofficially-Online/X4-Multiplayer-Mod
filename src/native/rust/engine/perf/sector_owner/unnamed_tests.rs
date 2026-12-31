//! A zone without a name gets one that every PC gives it, and by which the sector's new owner tells the zone.
use super::put_down::name_at;
use super::zones::{keep_old, was_there};

/// A sector, a place in it, and the step it gets its owner in.
const SECTOR: u64 = 0x3c4;
const PLACE: [f32; 3] = [-87_374.0, -50_140.5, -114_603.0];
const TAKEN: u64 = 4326;

/// One PC alone may have it, so the owner tells it as new with his first reading; and it is his from that step on.
#[test]
fn a_named_zone_is_told_by_its_owner() {
    let own = name_at(TAKEN, SECTOR, PLACE);
    let mut sums = [0; 24];
    sums[..8].copy_from_slice(&own.to_le_bytes());
    assert_eq!(keep_old(&mut sums, TAKEN), 0, "not one of those everybody has");
    assert!(was_there(own, TAKEN));
}

/// Two such zones of one sector have two names, and so has the same place at the next owner.
#[test]
fn each_zone_has_its_own_name() {
    let own = name_at(TAKEN, SECTOR, PLACE);
    let others = [
        name_at(TAKEN, SECTOR, [PLACE[0], PLACE[1], PLACE[2] + 1.0]),
        name_at(TAKEN, SECTOR + 1, PLACE),
        name_at(TAKEN + 1200, SECTOR, PLACE),
    ];
    assert!(others.iter().all(|&other| other != own));
}
