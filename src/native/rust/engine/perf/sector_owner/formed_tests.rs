//! Tests of how a ship's formation is read.
use x4::Address;
use x4::data::{formation, navigation_agent};

use super::formed::{Formed, number, of};
use crate::determinism::navigation::path_parallel::fast_cheap::AGENT_FORMATION_PARENT;

/// An Agent, zeroed.
type Agent = [u64; 0xf90 / 8];

/// The address of `own`.
fn at<T>(own: &T) -> Address {
    Address::new(core::ptr::from_ref(own) as usize)
}

/// A leader and two wingmen, and a ship on its own.
#[test]
fn who_leads_and_which_wingman_it_is() {
    let agents: [Agent; 4] = [[0; 0xf90 / 8]; 4];
    let [leader, one, two, alone] = [0, 1, 2, 3].map(|i| at(&agents[i]));
    let members = [leader, one, two].map(Address::value);
    let own = [0u64; 0x80 / 8];
    at(&own).offset(formation::MEMBERS).store_plain::<usize>(at(&members).value());
    let end = at(&members).value() + size_of_val(&members);
    at(&own).offset(formation::MEMBERS + 8).store_plain::<usize>(end);
    leader.offset(AGENT_FORMATION_PARENT).store_plain::<Address>(at(&own));
    for (place, agent) in [(1u64, one), (2, two)] {
        agent.offset(navigation_agent::FORMATION).store_plain::<Address>(at(&own));
        agent.offset(0xf28).store_plain::<u64>(place);
    }
    let formed = |place| Some(Formed { leader, place, count: 3, shape: 0 });
    assert_eq!([leader, one, two, alone].map(of), [formed(0), formed(1), formed(2), None]);
}

/// Another leader, another place, one more ship or another shape is another number.
#[test]
fn every_part_counts() {
    let own = Formed { leader: Address::NULL, place: 1, count: 3, shape: 7 };
    let others = [Formed { place: 2, ..own }, Formed { count: 4, ..own }, Formed { shape: 8, ..own }];
    let elsewhere = Formed { leader: Address::new(8), ..own };
    assert_eq!(number(&own, 5), number(&elsewhere, 5), "its key says who leads");
    assert!(others.iter().all(|other| number(other, 5) != number(&own, 5)));
    assert_ne!(number(&own, 6), number(&own, 5));
}
