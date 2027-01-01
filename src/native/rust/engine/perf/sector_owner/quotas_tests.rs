//! Groups of traffic in memory laid out as X4's: every PC has them in one order, whatever it had before.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;

use super::quotas::{Group, MOST, NO_NAME, always_run, count_in, group, groups, hash_at, put, sends};
use super::values;

/// Words of X4's memory that stay where they are.
type Words = Box<[usize]>;

/// All memory of one PC.
#[derive(Default)]
struct Pc(Vec<Words>);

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

    /// A group with one quota: `many` ships of the job `name`, `used` of them through, from the station with this runtime ID.
    fn group(&mut self, name: &str, [many, used]: [usize; 2], runtime: usize) -> usize {
        let mut quota = vec![0, 0, 0, many, used, 0, values::hash(name.as_bytes()) as usize];
        self.text(&mut quota, name);
        let quota = self.keep(quota);
        let quota = self.keep(vec![quota]);
        let mut own = vec![0; 200 / 8];
        (own[0x10 / 8], own[0x18 / 8]) = (quota, quota + 8);
        (own[0x30 / 8], own[0x38 / 8]) = ((-1.0f64).to_bits() as usize, (-1.0f64).to_bits() as usize);
        own[0x60 / 8] = runtime;
        self.keep(own)
    }

    /// A traffic with these groups: those that wait, and those in use.
    fn traffic(&mut self, [waiting, used]: [&[usize]; 2]) -> Address {
        let mut own = vec![0; 0x310 / 8];
        for (list, all) in [(0xa8 / 8, waiting), (0xc0 / 8, used)] {
            let first = self.keep(all.to_vec());
            (own[list], own[list + 1], own[list + 2]) = (first, first + all.len() * 8, first + all.len() * 8);
        }
        Address::new(self.keep(own))
    }
}

/// The names of the groups in the order X4 takes them in, before and after they are put into one order, and how many moved. The
/// runtime IDs of this PC begin with `first`.
fn ordered(traffic: Address, first: u64) -> ([Vec<u64>; 2], usize) {
    let key = |runtime: u64| if runtime == 0 { 0 } else { runtime - first };
    let names = |all: &[Group]| all.iter().map(|own| own.name).collect::<Vec<_>>();
    let mut room = [Group::default(); MOST];
    let all = groups(traffic, &mut room, key).expect("room for all");
    let before = names(all);
    all.sort_unstable();
    let moved = put(traffic, all);
    let mut room = [Group::default(); MOST];
    ([before, names(groups(traffic, &mut room, key).expect("room for all"))], moved)
}

/// Stations made while the sector had an owner have other runtime IDs on each PC, and X4 lists their groups by these.
#[test]
fn every_pc_has_the_groups_in_one_order() {
    let (mut one, mut other) = (Pc::default(), Pc::default());
    let its = |pc: &mut Pc, first: usize| {
        [
            pc.group("police_patrol_s", [4, 0], first + 7),
            pc.group("a_job_with_a_very_long_name_indeed", [9, 0], first + 7),
            pc.group("police_patrol_s", [4, 0], first + 9),
        ]
    };
    let [a, b, c] = its(&mut one, 1000);
    let first = one.traffic([&[c, a], &[b]]);
    let [a, b, c] = its(&mut other, 5000);
    let second = other.traffic([&[], &[b, a, c]]);
    let ([was, is], moved) = ordered(first, 1000);
    let ([was_there, is_there], moved_there) = ordered(second, 5000);
    assert_ne!(was, was_there);
    assert_eq!(is, is_there);
    assert_eq!(is.len(), 3);
    assert!(moved + moved_there > 0);
    assert!(is[0] != is[1] && is[1] != is[2] && is[0] != is[2]);
    // They are in it now.
    assert_eq!(ordered(first, 1000).1, 0);
}

/// Police of a station has the number the station says; what has a way of its own, is of a job or is nobody's is left alone.
#[test]
fn a_station_sends_what_it_has_out() {
    let mut pc = Pc::default();
    let mut one = |name: &str, many: usize, places: [usize; 3]| {
        let own = pc.group(name, [many, 0], places[0]);
        Address::new(own).offset(0x68).store_plain(places[1]);
        Address::new(own).offset(0x78).store_plain(places[2]);
        own
    };
    let its = [
        one("police", 0, [0, 0, 7]),
        one("police", 5, [0, 0, 8]),
        one("police", 5, [3, 4, 7]),
        one("a_job", 5, [0, 0, 7]),
        one("police", 5, [0, 0, 0]),
        one("police", 5, [0, 0, 9]),
    ];
    let traffic = pc.traffic([&its[..2], &its[2..]]);
    let of = |name: &str| values::hash(name.as_bytes()) as usize;
    let kind = |quota: Address| {
        let word = quota.offset(0x30).load_plain::<usize>();
        (word == of("police")).then_some(Address::new(0x1000))
    };
    // Station 7 has 13 out, 8 has 5, and 9 is not here.
    let out = |station: u64, thing: Address| match station {
        7 if thing == Address::new(0x1000) => Some(13),
        8 => Some(5),
        _ => None,
    };
    sends(traffic, 100.0, kind, out);
    let many = its.map(|own| group(Address::new(own), 0, |_| 0).many);
    assert_eq!(many, [13, 5, 5, 5, 5, 5]);
}

/// THE FAULT: on the PC of the player who looks on X4 has given a station's police an end, and elsewhere not. Behind this they go on
/// on both, and where the station is not there any more they end now on both. A group of jobs, one with a way of its own and one
/// that is nobody's keep their end.
#[test]
fn a_stations_police_go_on() {
    let mut pc = Pc::default();
    let mut one = |name: &str, places: [usize; 3], end: f64| {
        let own = Address::new(pc.group(name, [5, 0], places[0]));
        own.offset(0x68).store_plain(places[1]);
        own.offset(0x78).store_plain(places[2]);
        own.offset(0x38).store_plain(end);
        own.offset(0x50).store_plain([1_u8, 1]);
        own.value()
    };
    let its = [
        one("police", [0, 0, 7], 2186.5),
        one("police", [0, 0, 7], -1.0),
        one("police", [0, 0, 9], 2186.5),
        one("police", [0, 0, 9], -1.0),
        one("a_job", [0, 0, 7], 2186.5),
        one("police", [3, 4, 7], 2186.5),
        one("police", [0, 0, 0], 2186.5),
    ];
    let traffic = pc.traffic([&its[..1], &its[1..]]);
    let word = values::hash(b"police") as usize;
    let kind =
        |quota: Address| (quota.offset(0x30).load_plain::<usize>() == word).then_some(Address::new(0x1000));
    sends(traffic, 2180.0, kind, |station, _| (station == 7).then_some(5));
    let all = its.map(|own| group(Address::new(own), 0, |_| 0));
    assert_eq!(all.map(|own| own.is_over), [false, false, true, true, true, true, true]);
    assert_eq!([all[0].state, all[2].state], [all[1].state, all[3].state]);
    let ends = its.map(|own| Address::new(own).offset(0x38).load_plain::<f64>());
    assert_eq!(ends, [-1.0, -1.0, 2180.0, 2180.0, 2186.5, 2186.5, 2186.5]);
}

/// A group is another one by how many it wants, and in another state by how many are through.
#[test]
fn a_group_goes_by_what_it_is() {
    let mut pc = Pc::default();
    let all = [[4, 0], [4, 1], [5, 0]].map(|numbers| pc.group("traffic_police", numbers, 0));
    let [own, later, more] = all.map(|at| group(Address::new(at), 0, |_| 0));
    assert!(own.name == later.name && own.state != later.state);
    assert!(own.name != more.name && own.state == more.state);
    assert_eq!([(own.many, own.used), (later.many, later.used)], [(4, 0), (4, 1)]);
    assert!(!own.is_over && !own.is_unnamed);
    // Where a place has no name on every PC the log has to say so: its order is each PC's own.
    assert!(group(Address::new(all[0]), 0, |_| NO_NAME).is_unnamed);
}

/// A group of jobs X4 has renewed is over, and stays beside the new one until X4's next step. That step itself (`traffic::tidies`)
/// is X4's own code: no test has it.
#[test]
fn a_group_that_was_renewed_is_over() {
    let mut pc = Pc::default();
    let [old, new] = [(); 2].map(|()| pc.group("traffic_police", [4, 0], 0));
    Address::new(old).offset(0x38).store_plain(1851.7_f64);
    Address::new(old).offset(0x50).store_plain([1_u8, 1]);
    let [was, is] = [old, new].map(|at| group(Address::new(at), 0, |_| 0));
    assert!(was.name == is.name && was.state != is.state);
    assert!(was.is_over && !is.is_over);
    assert_eq!(count_in(pc.traffic([&[new], &[old]])), 2);
}

/// X4 has a renewed group of a job begin when it was renewed, and one it made in a zone that had none has always run. A group
/// of a station's drones keeps its time.
#[test]
fn groups_of_jobs_have_always_run() {
    let mut pc = Pc::default();
    let [first, second, drones] = [(); 3].map(|()| pc.group("traffic_police", [4, 0], 0));
    for (at, begins) in [(second, 1851.7), (drones, 1200.0)] {
        Address::new(at).offset(0x30).store_plain::<f64>(begins);
    }
    let quota = Address::new(drones).offset(0x10).load_plain::<Address>().load_plain::<Address>();
    quota.offset(0x30).store_plain(0_u64);
    let traffic = pc.traffic([&[second], &[first, drones]]);
    let begin = |at: usize| Address::new(at).offset(0x30).load_plain::<f64>();
    assert_eq!((always_run(traffic), always_run(traffic)), (1, 0));
    assert_eq!([first, second, drones].map(begin), [-1.0, -1.0, 1200.0]);
}

/// What is no text is not read as one.
#[test]
fn only_a_text_has_a_hash() {
    let mut pc = Pc::default();
    let mut own = vec![];
    pc.text(&mut own, "traffic");
    let at = pc.keep(own);
    assert_eq!(hash_at(Address::new(at)), Some(values::hash(b"traffic")));
    let bad = [[0; 4], [1, 0, 5, 2], [0, 0, 20, 31], [0, 0, 1 << 40, 1 << 41]];
    for own in bad {
        let at = pc.keep(own.to_vec());
        assert_eq!(hash_at(Address::new(at)), None);
    }
}
