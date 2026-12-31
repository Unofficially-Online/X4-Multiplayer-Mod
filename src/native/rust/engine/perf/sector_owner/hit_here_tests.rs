//! Tests of what one PC's copy alone was hit by, where its sector opens.
use x4::data::destructible;
use x4::{Address, Cell};

use super::hit_here::{goes_back, is_of_a_hit, is_otherwise};
use super::struck::NEVER;

/// Words of a thing up to the last field that says who attacked it last, and when.
const WORDS: usize = destructible::ATTACK_TIMES / 8 + 3;
/// When it was attacked on purpose is each PC's own.
const ON_PURPOSE: f64 = 17.5;

/// A thing as X4 has it: who attacked it last, from which ship, with what, and the last time at all and from a ship.
struct Thing([Cell<u64>; WORDS]);

impl Thing {
    fn new(attacker: u64, method: u32, times: [f64; 2]) -> Self {
        let own = Self([const { Cell::new(0) }; WORDS]);
        own.at(destructible::ATTACKER).store_plain::<[u64; 2]>([attacker; 2]);
        own.at(destructible::ATTACK_METHOD).store_plain::<u32>(method);
        own.at(destructible::ATTACK_TIMES).store_plain::<[f64; 3]>([times[0], times[1], ON_PURPOSE]);
        own
    }

    fn at(&self, field: usize) -> Address {
        Address::new(self.0.as_ptr() as usize).offset(field)
    }

    fn says(&self) -> ([u64; 2], u32, [f64; 3]) {
        (
            self.at(destructible::ATTACKER).load_plain(),
            self.at(destructible::ATTACK_METHOD).load_plain(),
            self.at(destructible::ATTACK_TIMES).load_plain(),
        )
    }
}

/// THE FAULT (seated-0593): a ship ran into another on the copy's PC alone. It never was attacked for its owner, and is so again.
#[test]
fn a_thing_hit_on_the_copy_alone_never_was_attacked() {
    let (owners, copy) = (Thing::new(0, 0, [NEVER; 2]), Thing::new(9, 4, [5060.37; 2]));
    assert!(!is_otherwise(owners.at(0), NEVER) && is_otherwise(copy.at(0), NEVER));
    [&owners, &copy].into_iter().for_each(|own| goes_back(own.at(0), NEVER));
    assert_eq!(copy.says(), owners.says());
    assert_eq!(copy.says(), ([0; 2], 0, [NEVER, NEVER, ON_PURPOSE]));
}

/// Hit later on the copy than at the owner: it has the time that was told, and names nobody. The owner's keeps who it was. Its last
/// attack from a ship was an earlier one: no copy that was hit since knows of that, so both times are the same on every PC.
#[test]
fn a_thing_hit_on_the_copy_later_has_the_time_that_was_told() {
    let (owners, copy) = (Thing::new(7, 3, [5063.82, 532.25]), Thing::new(9, 4, [5090.67; 2]));
    [&owners, &copy].into_iter().for_each(|own| goes_back(own.at(0), 5063.82));
    assert_eq!(owners.says(), ([7; 2], 3, [5063.82, 5063.82, ON_PURPOSE]));
    assert_eq!(copy.says(), ([0; 2], 0, [5063.82, 5063.82, ON_PURPOSE]));
    assert!(!is_otherwise(copy.at(0), 5063.82));
}

/// What keeps a ship from travelling began with a hit; X4 writes the time of the next one after a second.
#[test]
fn a_halt_behind_the_last_hit_told_is_of_this_pc_alone() {
    assert!(is_of_a_hit(NEVER, NEVER) && is_of_a_hit(NEVER, 612.5), "nothing keeps it");
    assert!(is_of_a_hit(612.5, 612.5) && is_of_a_hit(613.25, 612.5) && is_of_a_hit(600.0, 612.5));
    assert!(!is_of_a_hit(613.75, 612.5), "it was not hit then");
    assert!(!is_of_a_hit(0.5, NEVER) && !is_of_a_hit(612.5, NEVER), "nobody ever hit it");
}
