use super::alike::{ALIKE, covers, is_beside};
use super::asks::NAME;

#[test]
fn the_words_stand_in_order_and_each_once() {
    assert!(ALIKE.windows(2).all(|two| two[0] < two[1]));
    assert!(ALIKE.iter().all(|&number| covers(number)));
}

#[test]
fn what_goes_on_at_the_owners_alone_is_none_of_them() {
    // hull, order, orders, nextorder, pilot, position, speed, cargo, units, money, istraderestricted, owner, room
    for number in [0x1f4, 0x3e0, 0x3e2, 0x3be, 0x3ff, 0x40b, 0x4c4, 0xb0, 0x532, 0x3ac, 0x2fe, 0x3e8, 0x473] {
        assert!(!covers(number), "{number:x}");
    }
}

/// Only the two scripts that take people away are set apart, and by their whole names.
#[test]
fn the_looks_of_people_around_one_player_are_set_apart() {
    let named = |name: &str| {
        let mut own = [0; NAME];
        own[..name.len()].copy_from_slice(name.as_bytes());
        is_beside(&own)
    };
    assert!(named("NPC_Instantiation.OnRemoveLargeObject") && named("NPC_Instantiation.OnRemoveSmallObject"));
    for other in [
        "",
        "NPC_Instantiation.OnAddLargeObject",
        "NPC_Instantiation.OnRemoveInstantiatedNPC",
        "NPC_Instantiation.OnRemoveSmallObjectToo",
        "OnRemoveSmallObject",
    ] {
        assert!(!named(other), "{other}");
    }
}
