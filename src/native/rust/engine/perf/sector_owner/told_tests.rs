//! Tests of what a script from outside sees of an owned sector.
extern crate std;

use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::vec::Vec;

use x4::Address;
use x4::data::{component, positional};

use super::told::{
    ASIDE, Flight, Ships, begins, comes_home, docked, dress, finds_beside, flight_of, for_ears, hang, head,
    in_scope, is_common, looks_beside, marks, no_part_of_it, pack, script_ends, set_table, single, split,
    unpack,
};

/// A script of this PC's own that a common one calls is its own until it ends, whatever runs within it, and the common one
/// goes on as before. So it is with what X4 does for this PC alone in the middle of one. In one test, for all of it stands in
/// the same places.
#[test]
fn a_script_at_home_within_a_common_one_is_its_own() {
    assert!(!comes_home(0x10), "nothing runs around it");
    assert!(for_ears(|| !is_common()), "no script runs");
    let many = AtomicU64::new(0);
    in_scope(true, || {
        assert!(for_ears(|| !is_common()));
        assert!(is_common());
        // THE FAULT: the first two values of a script of an owned sector that X4 starts here were noted as everybody's.
        assert!(no_part_of_it(&many, || no_part_of_it(&many, || !is_common())));
        assert_eq!(many.load(Relaxed), 1, "the inner one had none around it");
        assert!(is_common());
        assert!(comes_home(0x20));
        assert!(!is_common());
        assert!(!comes_home(0x30), "it is at home already");
        script_ends(0x30);
        assert!(!is_common());
        script_ends(0x20);
        assert!(is_common());
        assert!(comes_home(0x40), "the next one");
        script_ends(0x40);
        assert!(is_common());
    });
    assert!(!is_common());
}

/// A ship that hangs on `parent` and is at `at`.
fn at(parent: u64, at: f32) -> Flight {
    let mut flight = Flight { pose: [0.0; 16], speed: [at + 0.5; 8], parent, duty: 0, dock: 0 };
    flight.pose[0] = at;
    flight
}

/// No ship is gone.
fn none(_: u64) -> bool {
    false
}

/// Who goes through all ships part by part meets each of the sectors asked for once a round. One it has no use for comes once in
/// so many rounds, and another ship that gets its place is met at once.
#[test]
fn a_ship_that_is_passed_over_comes_now_and_then() {
    const ROUNDS: u64 = 4;
    let ships = Ships::<64>::new();
    let is_told = |own: u64, sector: u64| ships.tell(own, sector, at(0, 1.0), none);
    assert!((1..=20).all(|own| is_told(own, 100 + own % 2)));
    let round = |round: u64| {
        let part = |at: u64| ships.part([at, 12], [round, ROUNDS], |sector| sector == 101);
        let mut met: Vec<(usize, u64)> = (0..12).flat_map(part).collect();
        met.sort_unstable_by_key(|&(_, own)| own);
        met
    };
    let of = |met: &[(usize, u64)]| met.iter().map(|&(_, own)| own).collect::<Vec<_>>();
    let odd: Vec<u64> = (1..=20).filter(|own| own % 2 == 1).collect();
    let all = round(0);
    assert_eq!(of(&all), odd, "those of the sector asked for, each once");
    all.iter().filter(|&&(_, own)| own != 7).for_each(|&(at, _)| ships.passes(at, true));
    let rounds: Vec<_> = (1..=ROUNDS).map(round).collect();
    assert!(rounds.iter().all(|met| of(met).contains(&7)), "that one is wanted");
    let mut others: Vec<u64> = rounds.iter().flat_map(|met| of(met)).filter(|&own| own != 7).collect();
    others.sort_unstable();
    let expected: Vec<_> = odd.into_iter().filter(|&own| own != 7).collect();
    assert_eq!(others, expected, "each in one of them");

    let one = Ships::<1>::new();
    let is_met =
        |own: u64, round: u64| one.part([0, 1], [round, ROUNDS], |_| true).any(|met| met == (0, own));
    let times = |own: u64| (0..ROUNDS).filter(|&round| is_met(own, round)).count();
    assert!(one.tell(5, 101, at(0, 1.0), none));
    one.passes(0, true);
    assert!(one.tell(5, 102, at(0, 2.0), none));
    assert_eq!(times(5), 1, "it is the same ship in another sector");
    one.left(5);
    assert!(times(5) == 0 && one.tell(6, 101, at(0, 1.0), none));
    assert_eq!(times(6), ROUNDS as usize, "nobody has passed over this one");
}

/// A ship is seen as it was told last, in the sector it was told with and in no other one.
#[test]
fn a_ship_is_seen_as_it_was_told() {
    let ships = Ships::<64>::new();
    assert!(ships.tell(7, 100, at(1, 1.0), none) && ships.tell(8, 200, at(2, 2.0), none));
    assert_eq!((ships.of(7, 100), ships.of(8, 200)), (Some(at(1, 1.0)), Some(at(2, 2.0))));
    let unknown = [(7, 200), (9, 100), (0, 100), (7, 0)];
    assert!(unknown.iter().all(|&(ship, sector)| ships.of(ship, sector).is_none()));
    assert!(ships.tell(7, 100, at(1, 3.0), none));
    assert_eq!(ships.of(7, 100), Some(at(1, 3.0)));
    // It crosses into another sector.
    assert!(ships.tell(7, 200, at(3, 4.0), none));
    assert_eq!((ships.of(7, 100), ships.of(7, 200)), (None, Some(at(3, 4.0))));
    assert!(!ships.tell(0, 100, at(1, 1.0), none));
}

/// What lies in a ship that crosses is told by the dock it lies in, on every PC the same; its pilot is about what it was.
#[test]
fn what_lies_in_a_ship_comes_along() {
    let told = Flight { duty: 9, ..at(5, 1.0) };
    assert_eq!(docked(Some(told), 5), told);
    // It docked since it was told.
    let since = docked(Some(told), 6);
    assert_eq!((since.parent, since.duty, since.pose), (6, 9, Flight::MIDDLE));
    assert_eq!((docked(None, 6).parent, docked(None, 6).duty), (6, 0));
    let promised = Flight { dock: 5, ..told };
    assert_eq!((docked(Some(promised), 5).dock, docked(Some(promised), 6).dock), (5, 5));
}

/// The owner tells of a ship at rest as well when its pilot is about something else.
#[test]
fn another_duty_is_another_flight() {
    let ships = Ships::<64>::new();
    let attacks = Flight { duty: 9, ..at(1, 1.0) };
    assert!(ships.tell(7, 100, at(1, 1.0), none) && ships.of(7, 100) != Some(attacks));
    assert!(ships.tell(7, 100, attacks, none) && ships.of(7, 100) == Some(attacks));
}

/// A sector that gets an owner anew begins with nothing, and a ship that goes where nobody decides for it is not kept.
#[test]
fn a_sector_that_begins_forgets() {
    let ships = Ships::<64>::new();
    assert!(ships.tell(7, 100, at(1, 1.0), none) && ships.tell(8, 200, at(2, 2.0), none));
    ships.forget(100);
    assert_eq!((ships.of(7, 100), ships.of(8, 200)), (None, Some(at(2, 2.0))));
    ships.left(8);
    assert_eq!(ships.of(8, 200), None);
}

/// What is left of a ship is known by what was told of it, in whichever sector, until its owner's record names it.
#[test]
fn a_dead_ship_is_known_until_it_is_let_go() {
    let ships = Ships::<64>::new();
    assert!(!ships.has(7));
    assert!(ships.tell(7, 100, at(1, 1.0), none));
    assert!(ships.has(7) && !ships.has(8) && !ships.has(0));
    ships.left(7);
    ships.left(8);
    assert!(!ships.has(7) && !ships.has(8));
}

/// A zone some ship hangs on for everybody: until it is told otherwise, or the ship left or is gone.
#[test]
fn a_zone_is_hung_on_as_it_was_told() {
    let ships = Ships::<64>::new();
    let hung = |zone| ships.hung_on(zone, none);
    assert!(!hung(31) && ships.tell(7, 100, at(31, 1.0), none));
    assert!(hung(31) && !hung(0));
    assert!(ships.tell(7, 200, at(32, 1.0), none) && !hung(31) && hung(32));
    ships.left(7);
    assert!(!hung(32));
    assert!(ships.tell(8, 200, at(34, 1.0), none) && hung(34));
    ships.forget(200);
    assert!(!hung(34));
    // One of the two ships there dies, then the other one.
    assert!(ships.tell(7, 100, at(35, 1.0), none) && ships.tell(8, 100, at(35, 2.0), none));
    assert!(ships.hung_on(35, |ship| ship == 7) && ships.of(8, 100).is_some());
    assert!(!ships.hung_on(35, |_| true) && ships.of(8, 100).is_none() && !hung(35));
}

/// The ships that hang on one thing are found together, wherever they went before, in whatever order they were told.
#[test]
fn the_ships_on_a_zone_are_found_together() {
    let ships = Ships::<32>::new();
    let on = |zone, sector| {
        let mut all: Vec<u64> = ships.all_on(zone, sector).collect();
        all.sort_unstable();
        all
    };
    // Ten zones share the lists of 32 places, so some have one together.
    assert!((1..=20).all(|ship| ships.tell(ship, 100, at(40 + ship % 10, 1.0), none)));
    assert!((40..50).all(|zone| on(zone, 100).len() == 2 && on(zone, 200).is_empty()));
    assert_eq!(on(43, 100), [3, 13]);
    assert!(on(0, 100).is_empty() && on(50, 100).is_empty());
    // One flies on, one is told again where it was, one leaves; then the sector is nobody's any longer.
    assert!(ships.tell(3, 100, at(47, 1.0), none) && ships.tell(7, 100, at(47, 2.0), none));
    ships.left(13);
    assert!(on(43, 100).is_empty());
    assert_eq!(on(47, 100), [3, 7, 17]);
    ships.forget(100);
    assert!((40..50).all(|zone| on(zone, 100).is_empty()));
    assert!(ships.tell(3, 200, at(43, 1.0), none));
    assert_eq!(on(43, 200), [3]);
}

/// The ship a dock is promised to is found from the dock, in its own sector, until it is promised another one or none.
#[test]
fn a_dock_knows_whom_it_is_promised_to() {
    let ships = Ships::<32>::new();
    let to = |ship, sector, dock| ships.tell(ship, sector, Flight { dock, ..at(1, 1.0) }, none);
    let of = |dock, sector| ships.promised_to(dock, sector).collect::<Vec<_>>();
    assert!(to(3, 100, 50) && to(4, 100, 0) && to(5, 200, 51));
    assert_eq!((of(50, 100), of(51, 200)), (Vec::from([3]), Vec::from([5])));
    assert!(of(50, 200).is_empty() && of(0, 100).is_empty());
    assert!(to(3, 100, 52) && of(50, 100).is_empty());
    ships.left(3);
    assert!(of(52, 100).is_empty());
}

/// When all places are taken a ship gets none, until one is gone or left; the others stay as they are.
#[test]
fn a_ship_that_is_gone_makes_room() {
    let ships = Ships::<8>::new();
    assert!((1..=8).all(|ship| ships.tell(ship, 100, at(1, ship as f32), none)));
    assert!(!ships.tell(9, 100, at(1, 9.0), none));
    assert!(ships.tell(9, 100, at(1, 9.0), |other| other == 3));
    let of = |ship| ships.of(ship, 100);
    assert_eq!((of(3), of(9), of(2)), (None, Some(at(1, 9.0)), Some(at(1, 2.0))));
    ships.left(5);
    assert!(ships.tell(3, 100, at(1, 0.5), none));
    assert_eq!((of(5), of(3)), (None, Some(at(1, 0.5))));
}

/// What the owner packs is what every PC finds, to the last bit, with what stands behind it; what is cut short is nothing.
#[test]
fn a_record_says_how_ships_fly() {
    let mut room = [0xaau8; 300];
    let attacks = Flight { duty: 9, ..at(0, 7.25) };
    let ships = [([0x1_0000_0002, 3], at(0, -0.0)), ([4, 5], attacks)];
    let bytes = pack(&mut room, ships.into_iter()).expect("room");
    assert_eq!(bytes, 4 + 2 * 116);
    let (told, rest) = split(&room).expect("two ships");
    assert_eq!((told.len(), rest.len(), rest[0]), (2 * 116, 300 - bytes, 0xaa));
    assert!(unpack(told).eq(ships));
    assert!(unpack(told).any(|(_, flight)| flight.pose[0].to_bits() == (-0.0f32).to_bits()));
    assert!(split(&room[..bytes - 1]).is_none() && split(&room[..3]).is_none());
    assert_eq!(pack(&mut room[..200], ships.into_iter()), None);
    let nothing = pack(&mut room, core::iter::empty()).expect("room for a count");
    assert_eq!(split(&room[..nothing]).map(|(told, rest)| (told.len(), rest.len())), Some((0, 0)));
}

/// A ship that was promised a dock says so behind its own words, whatever its pilot is about; the others need no room for one,
/// and what is left of a ship has none.
#[test]
fn a_record_names_a_promised_dock() {
    let mut room = [0xaau8; 400];
    let lands = Flight { duty: 9, dock: 0x8000_0000_0000_0007, ..at(0, 1.0) };
    let left = Flight { duty: u32::MAX, ..at(0, 2.0) };
    let ships = [([2, 3], lands), ([4, 5], at(0, 3.0)), ([6, 7], left)];
    let bytes = pack(&mut room, ships.into_iter()).expect("room");
    assert_eq!(bytes, 4 + 3 * 116 + 8);
    let (told, rest) = split(&room).expect("three ships");
    assert_eq!((told.len(), rest.len()), (3 * 116 + 8, 400 - bytes));
    assert!(unpack(told).eq(ships));
    assert!((0..bytes).all(|cut| split(&room[..cut]).is_none()));
    let gone = [([6, 7], Flight { dock: 7, ..left })];
    let bytes = pack(&mut room, gone.into_iter()).expect("room");
    assert_eq!((bytes, split(&room).and_then(|own| unpack(own.0).next())), (4 + 116, Some(([6, 7], left))));
    assert_eq!(pack(&mut room[..4 + 116 + 7], [([2, 3], lands)].into_iter()), None);
    let marked = [([2, 3], Flight { duty: 1 << 31 | 9, ..at(0, 1.0) }), ([4, 5], at(0, 3.0))];
    pack(&mut room, marked.into_iter()).expect("room");
    let told = split(&room).expect("two ships").0;
    assert!(unpack(told).eq([([2, 3], Flight { duty: 9, ..at(0, 1.0) }), ([4, 5], at(0, 3.0))]));
}

/// A load on a tug's rope and a wreck that is free have a mark in the place of a duty. Neither says that a dock comes behind it, and
/// both are what they were when they are read.
#[test]
fn a_record_names_loads_and_wrecks() {
    let mut room = [0; 512];
    let [free, roped] = [u32::MAX, u32::MAX - 1].map(|duty| Flight { duty, ..at(0, 2.0) });
    let all = [
        ([2, 3], roped),
        ([4, 5], Flight { dock: 7, ..free }),
        ([6, 7], Flight { duty: 9, dock: 8, ..at(0, 1.0) }),
    ];
    let bytes = pack(&mut room, all.into_iter()).expect("room");
    let (told, rest) = split(&room[..bytes]).expect("three things");
    assert!(rest.is_empty());
    assert!(unpack(told).eq([all[0], ([4, 5], free), all[2]]));
}

/// X4's question to a controller.
type AskFn = extern "C" fn(usize, usize, f64, u8, usize);

/// Ask the controller of the ship at `ship` as X4's two functions do: by the ship's word 0x200 and the table there.
fn asked<const N: usize>(ship: usize, slot: usize) -> [f32; N] {
    let controller = Address::new(ship + 0x200).load_plain::<Address>();
    let ask = controller.load_plain::<Address>().offset(slot * 8).load_plain::<Address>();
    let mut to = MaybeUninit::<[f32; N]>::zeroed();
    ask.as_c_fn::<AskFn>().expect("an answer")(
        controller.value(),
        to.as_mut_ptr().expose_provenance(),
        0.0,
        1,
        0,
    );
    Address::new(to.as_ptr().expose_provenance()).load_plain::<[f32; N]>()
}

/// X4 finds in a stand-in what it hung on, and a controller that says what was told; while it works on one it may ask for
/// more, and the first still stands.
#[test]
fn a_stand_in_answers_what_was_told() {
    set_table();
    let [first, second] = [at(1, 5.0), at(2, 6.0)];
    let ships = [dress(0x1000, 0, first), dress(0x2000, 0, second)];
    for (ship, parent, flight) in [(ships[0], 0x1000, first), (ships[1], 0x2000, second)] {
        assert_eq!(Address::new(ship + 0x70).load_plain::<usize>(), parent);
        assert_eq!((asked::<16>(ship, 6), asked::<8>(ship, 7)), (flight.pose, flight.speed));
    }
}

/// A ship X4 gave no controller yet lies in the middle of what it hangs on, at rest; one that hangs on nothing is nowhere.
#[test]
fn a_ship_without_a_controller_rests_in_the_middle() {
    let mut parent = [0usize; 80];
    parent[component::RUNTIME_ID.offset / 8] = 0x1_0000_0007;
    let mut ship = [0usize; 80];
    let of = |ship: &[usize; 80]| flight_of(Address::new(ship.as_ptr().expose_provenance()));
    assert_eq!(of(&ship), None);
    ship[component::PARENT.offset / 8] = parent.as_ptr().expose_provenance();
    let rests = Flight { pose: Flight::MIDDLE, speed: [0.0; 8], parent: 0x1_0000_0007, duty: 0, dock: 0 };
    assert_eq!(of(&ship), Some(rests));
}

/// THE FAULT: a new laser tower waits in its ship's store on the PC that shows the bay, and is in the bay on the other. What is
/// told of it is the same: it rests in the middle of its ship. Any other new ship is told as it is.
#[test]
fn a_tower_that_comes_up_from_a_ship_is_told_alike() {
    let (in_bay, in_store) = (at(0x9eaec, 4.0), at(0x9eaf7, 0.0));
    let told = [in_bay, in_store].map(|here| begins(Some(0x7000), || Some(here)));
    let rests = Flight { pose: Flight::MIDDLE, speed: [0.0; 8], parent: 0x7000, duty: 0, dock: 0 };
    assert_eq!(told, [Some(rests); 2]);
    assert_eq!(begins(None, || Some(in_bay)), Some(in_bay));
    assert_eq!(begins(None, || None), None);
}

/// X4 asks to have it added to what is there: of a ship without a controller nothing is.
#[test]
fn nothing_is_added_for_a_ship_without_a_controller() {
    set_table();
    let ship = dress(0x3000, 0, at(3, 7.0));
    let controller = Address::new(ship + 0x200).load_plain::<Address>();
    let table = controller.load_plain::<Address>();
    let mut to = [2.5f32; 16];
    for slot in [6, 7] {
        let ask = table.offset(slot * 8).load_plain::<Address>();
        ask.as_c_fn::<AskFn>().expect("an answer")(
            controller.value(),
            to.as_mut_ptr().expose_provenance(),
            0.0,
            0,
            0,
        );
    }
    assert_eq!(to, [2.5; 16]);
}

/// The stand-in for X4's climb hangs on what was told, and is the ship in all else.
#[test]
fn a_stand_in_for_the_climb_is_the_ship_elsewhere() {
    let ship: [usize; 80] = core::array::from_fn(|i| 0x100 + i);
    let own = hang(Address::new(ship.as_ptr().expose_provenance()), Address::new(0x4000));
    let word = |i: usize| Address::new(own + i * 8).load_plain::<usize>();
    assert_eq!((word(0), word(1), word(0x70 / 8), word(0x200 / 8)), (0x100, 0x101, 0x4000, 0x140));
}

/// The ship as one that flies in no formation: X4 finds no movement controller, and all else as it is.
#[test]
fn a_stand_in_without_a_wing_is_the_ship_in_all_else() {
    let ship: [usize; 80] = core::array::from_fn(|i| 1000 + i);
    let own = Address::new(single(Address::new(ship.as_ptr() as usize)));
    let there = own.load_plain::<[usize; positional::MOVEMENT_CONTROLLER / 8 + 1]>();
    for (i, &word) in there.iter().enumerate() {
        let is_controller = i == positional::MOVEMENT_CONTROLLER / 8;
        assert_eq!(word, if is_controller { 0 } else { ship[i] }, "word {i}");
    }
}

/// The first half of a stub: X4's own first instruction and the way back behind the jump that is taken only while a script
/// from outside runs.
#[test]
fn the_first_half_goes_on_or_aside() {
    let own = head(0x1122_3344_5566_7788, 0x99aa_bbcc);
    assert_eq!(own[..2], [0x48, 0xb8]);
    assert_eq!(own[2..10], 0x1122_3344_5566_7788u64.to_le_bytes());
    assert_eq!(own[10..15], [0x80, 0x38, 0x00, 0x75, 17]);
    assert_eq!((15 + 17, own[15..20].to_vec()), (ASIDE, [0x48, 0x89, 0x5c, 0x24, 0x08].to_vec()));
    assert_eq!(
        (own[20..22].to_vec(), own[22..30].to_vec(), own[30..].to_vec()),
        ([0x48, 0xb8].to_vec(), 0x99aa_bbccu64.to_le_bytes().to_vec(), [0xff, 0x20].to_vec())
    );
}

/// The two scripts that lay leaks and a test's watch are set apart by their whole names, those that fill rooms and those of a
/// player's course by their file.
#[test]
fn the_looks_of_a_leak_are_set_apart() {
    let padded = |name: &str| {
        let mut own = name.as_bytes().to_vec();
        own.resize(48, 0);
        looks_beside(&own)
    };
    assert!(
        padded("Signal_Leaks.PlaceMissionLeakOnSurface") && padded("Signal_Leaks.PlaceDataLeakOnSurface")
    );
    assert!(padded("NPC_Instantiation.BrigInterior") && !padded("NPC_Instantiations.BrigInterior"));
    assert!(padded("Guidance.Any") && !padded("Guidance") && !padded("GuidanceOther.Any"));
    assert!(
        !padded("X4LAN.NPC_Instantiation.BrigInterior") && !finds_beside(b"NPC_Instantiation.BrigInterior\0")
    );
    assert!(padded("X4LAN_UiReplay.HostileWatch") && !finds_beside(b"X4LAN_UiReplay.HostileWatch\0"));
    for own in ["X4LAN_BotCrystal.Mark", "X4LAN_BotCrystal.Look"] {
        assert!(
            padded(own) && finds_beside(own.as_bytes()),
            "a test's look for crystals finds what this PC has"
        );
    }
    for other in [
        "",
        "X4LAN_UiReplay.HostileSpawn",
        "X4LAN_BotCrystal.Bring",
        "Signal_Leaks.ObjectEntered",
        "Signal_Leaks.PlaceDataLeakOnSurfaceToo",
        "Leaks.PlaceDataLeakOnSurface",
    ] {
        assert!(!padded(other), "{other}");
    }
}

/// The mark of a told ship says which part of it was told otherwise: the place, the speed, the duty or the controller.
#[test]
fn a_mark_says_which_part_is_unlike() {
    let own = Flight { pose: Flight::MIDDLE, speed: [0.0; 8], parent: 7, duty: 3, dock: 0 };
    let unlike = |other: &Flight, is_bare| marks(&own, false) ^ marks(other, is_bare);
    let mut moved = own;
    moved.pose[2] = 1.5;
    let mut faster = own;
    faster.speed[0] = 20.0;
    let ordered = Flight { duty: 4, ..own };
    let parts =
        |all: u64| [all >> 28 & 0xfff, all >> 16 & 0xfff, all >> 4 & 0xfff, all & 1].map(|part| part != 0);
    assert_eq!(parts(unlike(&own, false)), [false; 4]);
    assert_eq!(parts(unlike(&moved, false)), [true, false, false, false]);
    assert_eq!(parts(unlike(&faster, false)), [false, true, false, false]);
    assert_eq!(parts(unlike(&ordered, false)), [false, false, true, false]);
    assert_eq!(parts(unlike(&own, true)), [false, false, false, true]);
}
