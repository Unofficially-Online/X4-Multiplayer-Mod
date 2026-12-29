//! Groups in memory laid out as X4's: two PCs with another history of a zone have the same ones in one order.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;
use x4::data::mass_traffic_object::proposed as network;
use x4::data::traffic_group::proposed as group;

use super::groups::{self, Sums, hash, hash_at, look, settle};

/// The time of the renewal, and one before it.
const TIMES: [f64; 2] = [213.4, 95.0];

/// All memory of one PC: words that stay where they are.
#[derive(Default)]
struct Pc(Vec<Box<[usize]>>);

/// A job's name of more than 15 letters, which X4 keeps outside.
const LONG: &str = "argon_trader_wares_container_m_sector";

impl Pc {
    /// `own` stays from now on. Where it is.
    fn keep(&mut self, own: Vec<usize>) -> usize {
        self.0.push(own.into_boxed_slice());
        self.0[self.0.len() - 1].as_ptr() as usize
    }

    /// A std::string at the end of `own`, in its own room or, when it is long, outside.
    fn text(&mut self, own: &mut Vec<usize>, text: &str) {
        let mut room = vec![0; text.len() / 8 + 2];
        for (i, &letter) in text.as_bytes().iter().enumerate() {
            room[i / 8] |= usize::from(letter) << (i % 8 * 8);
        }
        if text.len() < 16 {
            own.extend([room[0], room[1], text.len(), 15]);
        } else {
            let first = self.keep(room);
            own.extend([first, 0, text.len(), text.len() + 16]);
        }
    }

    /// A group of `many` ships of the job `name`, that begins at `begins`.
    fn job(&mut self, name: &str, many: usize, begins: f64) -> usize {
        let mut quota = vec![0, 0, 0, many, 0, 0, hash(name.as_bytes()) as usize];
        self.text(&mut quota, name);
        self.group(quota, begins, 0)
    }

    /// A group of `many` drones of the macro `name`, of the station `whose`.
    fn drones(&mut self, name: &str, many: usize, whose: usize) -> usize {
        let mut own = vec![0; 4];
        self.text(&mut own, name);
        let own = self.keep(own);
        self.group(vec![0, 0, 0, many, 0, 0, own, 0, 0, 0, 0], -1.0, whose)
    }

    /// See `job` and `drones`.
    fn group(&mut self, quota: Vec<usize>, begins: f64, whose: usize) -> usize {
        let quota = self.keep(quota);
        let quota = self.keep(vec![quota]);
        let mut own = vec![0; 200 / 8];
        (own[2], own[3]) = (quota, quota + 8);
        (own[6], own[7]) = (begins.to_bits() as usize, (-1.0f64).to_bits() as usize);
        own[group::GOES / 8] = 1;
        own[group::WHOSE / 8] = whose;
        self.keep(own)
    }

    /// X4 made the groups of jobs anew: the one at `own` is over, and nobody holds it.
    fn released(&mut self, own: usize) -> usize {
        Address::new(own).offset(group::RELEASED).store_plain(1_u8);
        Address::new(own).offset(group::ENDS).store_plain(TIMES[0]);
        own
    }

    /// A network with these groups, those that wait and those in use, and room for more.
    fn network(&mut self, [waiting, used]: [&[usize]; 2]) -> Address {
        let mut own = vec![0; 0x310 / 8];
        for (list, all) in [(network::GROUPS_WAITING / 8, waiting), (network::GROUPS_USED / 8, used)] {
            let mut room = all.to_vec();
            room.resize(waiting.len() + used.len() + 1, 0);
            let first = self.keep(room);
            (own[list], own[list + 1]) = (first, first + all.len() * 8);
        }
        Address::new(self.keep(own))
    }
}

/// X4's vector takes the pointers from `first` to `end` in at its end.
fn insert(list: Address, place: Address, first: Address, end: Address) {
    assert_eq!(list.offset(8).load_plain::<Address>(), place);
    for at in (0..end.value() - first.value()).step_by(8) {
        place.offset(at).store_plain(first.offset(at).load_plain::<usize>());
    }
    list.offset(8).store_plain(place.value() + (end.value() - first.value()));
}

/// As X4 tells it: released, and its end lies before now.
fn is_gone(own: Address) -> bool {
    own.offset(group::RELEASED).load_plain::<u8>() != 0
        && (0.0..TIMES[0] + 0.05).contains(&own.offset(group::ENDS).load_plain::<f64>())
}

/// The names in the order X4 throws dice for them, and their sums.
fn thrown(own: Address) -> (Vec<u64>, Sums) {
    let mut names = vec![];
    let sums = look(own, |one, _| names.push(one[0]));
    (names, sums)
}

/// The host has played: old groups of jobs beside the new ones, some of them in use, in an order of his. The
/// guest has them from the load. Behind the join both have X4 throw dice for the same groups, in one order.
#[test]
fn host_and_guest_throw_for_the_same_groups() {
    let (mut host, mut guest) = (Pc::default(), Pc::default());
    let own = {
        let old = [host.job(LONG, 4, TIMES[1]), host.job("police_s", 9, -1.0)].map(|own| host.released(own));
        let new = [host.job("police_s", 9, TIMES[0]), host.job(LONG, 4, TIMES[0])];
        let drones = [host.drones("drone_a", 13, 77), host.drones("drone_a", 13, 78)];
        host.network([&[old[1], new[0], new[1]], &[drones[1], old[0], drones[0]]])
    };
    // There were none to end, so X4 lets the new ones have run always (0x82f8a0).
    let other = {
        let new = [guest.job(LONG, 4, -1.0), guest.job("police_s", 9, -1.0)];
        let drones = [guest.drones("drone_a", 13, 77), guest.drones("drone_a", 13, 78)];
        guest.network([&[drones[0], drones[1], new[0], new[1]], &[]])
    };
    assert_ne!(thrown(own), thrown(other));
    let [first, second] = [own, other].map(|own| settle(own, is_gone, insert).expect("room"));
    assert_eq!((first.over, first.begun, second.over, second.begun), (2, 2, 0, 0));
    assert!(first.moved + second.moved > 0);
    assert_eq!((first.names, first.states, first.groups), (second.names, second.states, 4));
    let (names, sums) = thrown(own);
    assert_eq!((names, sums), thrown(other));
    assert_eq!((sums.names, sums.states, sums.nameless), (first.names, first.states, 0));
    // Nothing is left in the list of those in use, so what X4 adds later stands behind the same ones on both.
    let used = own.offset(network::GROUPS_USED).load_plain::<[usize; 2]>();
    assert_eq!(used[0], used[1]);
    assert_eq!(settle(own, is_gone, insert), Some(Sums { begun: 0, moved: 0, over: 0, ..first }));
}

/// What something of X4's still holds is not taken away, over or not, and a network without groups stays one.
#[test]
fn what_is_held_stays() {
    let mut pc = Pc::default();
    let held = pc.job("police_s", 9, -1.0);
    Address::new(held).offset(group::ENDS).store_plain(TIMES[1]);
    let own = pc.network([&[], &[held]]);
    assert_eq!(settle(own, is_gone, insert).map(|sums| (sums.over, sums.groups)), Some((0, 1)));
    let own = pc.network([&[], &[]]);
    assert_eq!(settle(own, is_gone, insert), Some(Sums::default()));
}

/// Another job, another number, another station or another place in time is another group.
#[test]
fn a_group_goes_by_what_it_is() {
    let mut pc = Pc::default();
    let all = [
        pc.job("police_s", 9, -1.0),
        pc.job("police_s", 8, -1.0),
        pc.job("police_m", 9, -1.0),
        pc.drones("police_s", 9, 7),
        pc.drones("police_s", 9, 8),
    ];
    let mut names = all.map(|own| groups::read(Address::new(own), 0).0[0]).to_vec();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all.len());
    let later = pc.job("police_s", 9, TIMES[1]);
    let [one, later] = [all[0], later].map(|own| groups::read(Address::new(own), 0).0);
    assert!(one[0] == later[0] && one[1] != later[1]);
    let unknown = pc.group(vec![0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0], -1.0, 7);
    assert_eq!(groups::read(Address::new(unknown), 0).1, 1);
}

/// What is no text is not read as one.
#[test]
fn only_a_text_has_a_hash() {
    let mut pc = Pc::default();
    for name in ["traffic", LONG] {
        let mut own = vec![];
        pc.text(&mut own, name);
        let at = pc.keep(own);
        assert_eq!(hash_at(Address::new(at)), Some(hash(name.as_bytes())));
    }
    for own in [[0; 4], [1, 0, 5, 2], [0, 0, 20, 31], [0, 0, 1 << 40, 1 << 41]] {
        let at = pc.keep(own.to_vec());
        assert_eq!(hash_at(Address::new(at)), None);
    }
}
