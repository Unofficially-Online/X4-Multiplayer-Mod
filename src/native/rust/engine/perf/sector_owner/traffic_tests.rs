//! Script-made traffic in memory laid out as X4's: which it is, whose drones are in it, and when it is switched on.
extern crate std;
use std::{boxed::Box, cell::RefCell, vec, vec::Vec};

use x4::Address;
use x4::data::{zone, zone_traffic_container as network};

use super::traffic::{
    drones_in, goes_on, is_a_scripts, is_in, is_in_another, is_nobodys, is_on, is_theirs, lets_go, others_in,
    returning, runs_out, trade_of, turn_in,
};

/// Words of X4's memory that stay where they are.
pub(super) type Words = Box<[usize]>;

/// `count` words, all 0.
fn words(count: usize) -> Words {
    vec![0; count].into_boxed_slice()
}

fn at(own: &[usize]) -> usize {
    own.as_ptr() as usize
}

pub(super) extern "C" fn is_repair(_: Address, kind: u32) -> u8 {
    [1, 5, 6, 8].contains(&kind).into()
}

pub(super) extern "C" fn is_build(_: Address, kind: u32) -> u8 {
    [1, 2, 5, 8].contains(&kind).into()
}

extern "C" fn is_welding(_: Address, kind: u32) -> u8 {
    [1, 5, 8].contains(&kind).into()
}

extern "C" fn is_fight(_: Address, kind: u32) -> u8 {
    [1, 4, 5].contains(&kind).into()
}

pub(super) extern "C" fn is_trade(_: Address, kind: u32) -> u8 {
    [1, 7].contains(&kind).into()
}

/// What answers which kind a traffic is of.
pub(super) type Kind = extern "C" fn(Address, u32) -> u8;

/// A traffic of this `kind` with one of the ship `runtime` in it, which has `many` drones of the macro `thing` there. `all`
/// keeps its memory.
pub(super) fn traffic(all: &mut Vec<Words>, kind: Kind, runtime: usize, many: usize, thing: usize) -> usize {
    let mut keep = |own: Words| {
        all.push(own);
        at(&all[all.len() - 1])
    };
    let mut drones = words(8);
    (drones[0x18 / 8], drones[0x30 / 8]) = (many, thing);
    let drones = keep(drones);
    let drones = keep(vec![drones].into_boxed_slice());
    let mut whose = words(0x80 / 8);
    (whose[0x10 / 8], whose[0x18 / 8], whose[0x78 / 8]) = (drones, drones + 8, runtime);
    let whose = keep(whose);
    let whose = keep(vec![whose].into_boxed_slice());
    let table = keep(vec![0, 0, 0, kind as usize].into_boxed_slice());
    let worker = keep(vec![table, 0, 0, runtime, 0x700 + runtime].into_boxed_slice());
    let mut own = words(0x290 / 8);
    (own[0xc0 / 8], own[0xc8 / 8], own[0x280 / 8]) = (whose, whose + 8, worker);
    own[0xe0 / 8] = (-1.0f64).to_bits() as usize;
    keep(own)
}

/// A zone with these `traffics` in its list; `is_here`: X4 has them in the list's own room.
pub(super) fn zone_with(all: &mut Vec<Words>, traffics: &[usize], is_here: bool) -> Address {
    let mut list = words(network::proposed::OBJECTS_COUNT / 8 + 1);
    let first = network::proposed::OBJECTS / 8;
    let own_room = network::proposed::OBJECTS_INLINE_CAPACITY as usize;
    if is_here {
        list[first..first + traffics.len()].copy_from_slice(traffics);
    } else {
        all.push(traffics.into());
        list[first] = at(&all[all.len() - 1]);
    }
    list[network::proposed::OBJECTS_CAPACITY / 8] = if is_here { own_room } else { 200 };
    list[network::proposed::OBJECTS_COUNT / 8] = traffics.len();
    let mut own = words(zone::proposed::TRAFFIC_CONTAINER / 8 + 1);
    own[zone::proposed::TRAFFIC_CONTAINER / 8] = at(&list);
    all.push(list);
    all.push(own);
    Address::new(at(&all[all.len() - 1]))
}

/// The traffic of a repair and of a fight is on one PC alone; that of a build, of its welders and of a trade every PC has, and
/// what nothing works out is left alone.
#[test]
fn only_a_scripts_traffic_is_ended() {
    let mut all = vec![];
    let mut is = |kind: Kind| is_a_scripts(Address::new(traffic(&mut all, kind, 5, 1, 0x1000)));
    let kinds: [Kind; 5] = [is_repair, is_fight, is_build, is_welding, is_trade];
    assert_eq!(kinds.map(|kind| is(kind)), [true, true, false, false, false]);
    assert!(!is_a_scripts(Address::new(at(&words(0x290 / 8)))));
}

/// THE FAULT: the goods drones carry came at another time on each PC. Which deal a traffic is of: only a trade's has one.
#[test]
fn a_traffic_that_brings_goods_names_its_trade() {
    let mut all = vec![];
    let mut of = |kind: Kind| trade_of(Address::new(traffic(&mut all, kind, 5, 1, 0x1000)));
    let kinds: [Kind; 5] = [is_repair, is_fight, is_build, is_welding, is_trade];
    assert_eq!(kinds.map(|kind| of(kind)), [None, None, None, None, Some(0x705)]);
    assert_eq!(trade_of(Address::new(at(&words(0x290 / 8)))), None);
}

/// The drones of one ship are counted in every zone, but not those of another ship, nor those in a trade's traffic.
#[test]
fn the_drones_of_a_ship_are_found() {
    let mut all = vec![];
    let mine = [
        traffic(&mut all, is_repair, 5, 3, 0x1000),
        traffic(&mut all, is_repair, 6, 9, 0x1000),
        traffic(&mut all, is_trade, 5, 7, 0x1000),
    ];
    let other = [traffic(&mut all, is_repair, 5, 2, 0x2000), traffic(&mut all, is_repair, 5, 0, 0x3000)];
    let zones = [zone_with(&mut all, &mine, true), zone_with(&mut all, &other, false)];
    let empty = words(zone::proposed::TRAFFIC_CONTAINER / 8 + 1);
    let mut found = vec![];
    let zones = zones.into_iter().chain([Address::new(at(&empty))]);
    drones_in(zones, 5, None, |thing, many| found.push((thing.value(), many)));
    assert_eq!(found, [(0x1000, 3), (0x2000, 2)]);
}

/// THE FAULT: the owner told a drone as out that had built and was on its way home. It took the drone home, and the others counted
/// it as out for good. One that still builds is out for everybody.
#[test]
fn who_has_built_and_is_on_the_way_home_is_not_told_as_out() {
    let mut all = vec![];
    let there = [traffic(&mut all, is_build, 5, 4, 0x1000), traffic(&mut all, is_build, 5, 2, 0x2000)];
    Address::new(there[0] + 0xe0).store_plain(99.5f64);
    let zone = zone_with(&mut all, &there, true);
    let of = |home: Option<f64>| {
        let mut found = vec![];
        drones_in([zone].into_iter(), 5, home, |thing, many| found.push((thing.value(), many)));
        found
    };
    assert_eq!(of(Some(100.0)), [(0x1000, 4)]);
    assert!(of(Some(99.0)).is_empty() && of(None).is_empty());
}

/// On their way home are the drones of a traffic that is over, whatever they did, but for those that bring goods: these have a
/// deal to end. Not those of one that goes on, nor those that are nobody's.
#[test]
fn the_drones_on_their_way_home_are_found() {
    let mut all = vec![];
    let mut is_over = |kind: Kind, runtime: usize, many: usize| {
        let own = traffic(&mut all, kind, runtime, many, 0x1000 + runtime);
        Address::new(own + 0xe0).store_plain(99.5f64);
        own
    };
    let mut there = vec![
        is_over(is_repair, 5, 3),
        is_over(is_build, 6, 2),
        is_over(is_trade, 7, 4),
        is_over(is_fight, 0, 1),
        is_over(is_repair, 8, 0),
    ];
    there.push(traffic(&mut all, is_repair, 9, 1, 0x1009));
    let zone = zone_with(&mut all, &there, true);
    let mut found = vec![];
    returning(zone, 100.0, |_, home, thing, many| found.push((home, thing.value(), many)));
    assert_eq!(found, [(5, 0x1005, 3), (6, 0x1006, 2)]);
    found.clear();
    returning(zone, 99.0, |_, home, thing, many| found.push((home, thing.value(), many)));
    assert!(found.is_empty());
}

/// A traffic goes on until its time to be over has come; below 0 it has none. It runs out while it has one that is to come.
#[test]
fn a_traffic_that_is_over_is_left_alone() {
    let mut own = words(0x290 / 8);
    let mut goes = |over: f64| {
        own[0xe0 / 8] = over.to_bits() as usize;
        let own = Address::new(at(&own));
        [goes_on(own, 100.0), runs_out(own, 100.0)]
    };
    let all = [goes(-1.0), goes(100.5), goes(100.0), goes(0.0)];
    assert_eq!(all, [[true, false], [true, true], [false, false], [false, false]]);
}

/// A set of X4's at `set`, with these runtime IDs in their order: the first hangs on the second, the third on that, too, and any
/// more on the right of the one before. `all` keeps the nodes.
fn fill(all: &mut Vec<Words>, set: usize, ids: &[usize]) {
    let mut node = |id: usize| {
        let mut own = words(5);
        own[4] = id;
        all.push(own);
        at(&all[all.len() - 1])
    };
    let nodes: Vec<usize> = ids.iter().map(|&id| node(id)).collect();
    let put = |own: usize, word: usize, what: usize| Address::new(own + word * 8).store_plain(what);
    let hang = |own: usize, on: usize, word: usize| {
        put(on, word, own);
        put(own, 0, on);
    };
    put(set, 5, ids.len());
    put(set, 4, nodes.first().copied().unwrap_or(set));
    let top = usize::from(nodes.len() > 1);
    let Some(&root) = nodes.get(top) else { return };
    hang(root, set, 1);
    if top == 1 {
        hang(nodes[0], root, 1);
    }
    nodes[top..].windows(2).for_each(|pair| hang(pair[1], pair[0], 2));
}

/// X4's question whether a runtime ID is in the set at `set` (0x830df0): down the tree to the first that is not below it.
fn x4_finds(set: usize, id: usize) -> bool {
    let word = |own: usize, word: usize| Address::new(own + word * 8).load_plain::<usize>();
    let (mut own, mut found) = (word(set, 1), set);
    while own != 0 {
        if word(own, 4) < id {
            own = word(own, 2);
        } else {
            found = own;
            own = word(own, 1);
        }
    }
    found != set && word(found, 4) <= id
}

/// THE FAULT: behind an opening a ship's pilot waited for a traffic that only one PC still had. Whoever is in it is found in both
/// sets, and nobody is behind `lets_go`; the sets keep all their nodes.
#[test]
fn nobody_is_in_a_traffic_that_let_go() {
    let mut all = vec![];
    let own = words(0x290 / 8);
    let traffic = Address::new(at(&own));
    let sets = [0x110, 0x150].map(|set| at(&own) + set);
    fill(&mut all, sets[0], &[5, 7, 9, 11]);
    fill(&mut all, sets[1], &[6]);
    let ids = [5, 6, 7, 9, 11];
    assert!(ids.iter().all(|&id| is_in(traffic, id as u64)) && !is_in(traffic, 8));
    assert_eq!(ids.map(|id| x4_finds(sets[0], id)), [true, false, true, true, true]);
    lets_go(traffic);
    assert!(!ids.iter().any(|&id| is_in(traffic, id as u64)));
    assert!(!ids.iter().any(|&id| sets.iter().any(|&set| x4_finds(set, id))));
    assert_eq!([own[0x138 / 8], own[0x178 / 8]], [4, 1]);
    assert!(all.iter().all(|node| node[4] == 0));
}

/// THE FAULT, lays84-ways: X4 took the drones around a ship along into the next sector on one PC alone. What ends as ship 5 goes:
/// its own drones, wherever they are, and another's around it. Not another's around that one, nor what every PC has around it.
#[test]
fn what_x4_would_take_along_is_theirs() {
    use x4::data::component;
    let mut all = vec![];
    let ships = [5, 6].map(|runtime| {
        let mut own = words(component::RUNTIME_ID.offset / 8 + 1);
        own[component::RUNTIME_ID.offset / 8] = runtime;
        own
    });
    let mut is = |kind: Kind, whose: usize, around: usize| {
        let own = Address::new(traffic(&mut all, kind, whose, 1, 0x1000));
        own.offset(0x108).store_plain(around);
        is_theirs(own, &[5, 50])
    };
    let [goes, stays] = [at(&ships[0]), at(&ships[1])];
    assert_eq!([is(is_repair, 5, 0), is(is_repair, 5, stays), is(is_fight, 6, goes)], [true; 3]);
    assert_eq!([is(is_repair, 6, stays), is(is_repair, 6, 0), is(is_build, 6, goes)], [false; 3]);
}

/// Who stays when ship 5 goes with ship 9 in its dock: all others in either set, until nobody is in it.
#[test]
fn who_stays_behind_hears_it() {
    let mut all = vec![];
    let own = words(0x290 / 8);
    let traffic = Address::new(at(&own));
    fill(&mut all, at(&own) + 0x110, &[5, 7, 9]);
    fill(&mut all, at(&own) + 0x150, &[8, 9]);
    assert_eq!(others_in(traffic, &[5, 9]).collect::<Vec<_>>(), [7, 8]);
    lets_go(traffic);
    assert_eq!(others_in(traffic, &[5, 9]).count(), 0);
}

/// Who stays with a repair of its own around it hears that the one that ended is over, as in X4: ship 5 is in three, the second
/// stands around it, and only the third, around ship 6, keeps it from hearing.
#[test]
fn a_repair_around_a_ship_itself_does_not_count() {
    use x4::data::component;
    let mut all = vec![];
    let ships = [5, 6].map(|runtime| {
        let mut own = words(component::RUNTIME_ID.offset / 8 + 1);
        own[component::RUNTIME_ID.offset / 8] = runtime;
        own
    });
    let three = [0, at(&ships[0]), at(&ships[1])].map(|around| {
        let own = traffic(&mut all, is_repair, 6, 1, 0x1000);
        fill(&mut all, own + 0x110, &[5]);
        fill(&mut all, own + 0x150, &[]);
        Address::new(own).offset(0x108).store_plain(around);
        Address::new(own)
    });
    assert!(!is_in_another(three[..2].iter().copied(), three[0], 5));
    assert!(is_in_another(three.into_iter(), three[0], 5));
    assert!(!is_in_another(three.into_iter(), three[0], 7));
}

/// Nobody has ever been in this one.
#[test]
fn an_empty_traffic_lets_go_of_nobody() {
    let own = words(0x290 / 8);
    let traffic = Address::new(at(&own));
    [0x110, 0x150].iter().for_each(|set| fill(&mut vec![], at(&own) + set, &[]));
    lets_go(traffic);
    assert!(!is_in(traffic, 5) && !is_in(traffic, 0));
}

/// X4's pass comes to the `zone` at 100 seconds: what it switches on, and what had no turn.
fn round(zone: Address) -> (Option<usize>, Vec<usize>) {
    let passed = RefCell::new(vec![]);
    let turn = turn_in(zone, 100.0, is_nobodys, |own| {
        own.offset(0x1d0).store_plain(1_u8);
        passed.borrow_mut().push(own.value());
    });
    if let Some(own) = turn {
        own.offset(0x1d0).store_plain(1_u8);
    }
    (turn.map(|own| own.value()), passed.into_inner())
}

/// THE FAULT: one PC alone still had a traffic that was over, and X4 took a round to switch it on, so the drones of a build came
/// four steps later there. What is over with nobody in it has no turn, wherever it stands; the stations' own comes first.
#[test]
fn what_is_over_takes_no_round_from_a_build() {
    let mut all = vec![];
    let own = [is_repair as Kind, is_build, is_build].map(|kind| traffic(&mut all, kind, 5, 1, 0x1000));
    let (over, build, stations) = (own[0], own[1], own[2]);
    Address::new(over + 0xe0).store_plain(90.0_f64);
    [over, build].into_iter().for_each(|own| fill(&mut all, own + 0x110, &[7]));
    let turns = |all: &mut Vec<Words>, list: &[usize]| {
        list.iter().chain([&stations]).for_each(|own| Address::new(own + 0x1d0).store_plain(0_u8));
        let zone = zone_with(all, list, true);
        let its = zone.offset(zone::proposed::TRAFFIC_CONTAINER).load_plain::<Address>();
        its.offset(network::proposed::FIRST_OBJECT).store_plain(stations);
        [round(zone), round(zone), round(zone)]
    };
    // Somebody is in it still: every PC has it, and it has its turn.
    let has_turn = turns(&mut all, &[over, build]).map(|(own, _)| own);
    assert_eq!(has_turn, [Some(stations), Some(over), Some(build)]);
    lets_go(Address::new(over));
    let alone = turns(&mut all, &[build]);
    assert_eq!(alone, [(Some(stations), vec![]), (Some(build), vec![]), (None, vec![])]);
    for list in [[over, build], [build, over]] {
        let with_it = turns(&mut all, &list);
        assert_eq!(with_it.each_ref().map(|(own, _)| *own), alone.each_ref().map(|(own, _)| *own));
        assert_eq!(with_it.map(|(_, passed)| passed), [vec![over], vec![], vec![]]);
        assert!(is_on(Address::new(over)));
    }
}
