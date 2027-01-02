//! Who needs which script at a post, and how the repair goes through the world.
use super::at_posts::{is_tests, until};
use super::pilot::{Kind, post_name, script_of};

/// THE FAULT (the public server's world, 1 January 2027): two thirds of all managers had none, and nobody knew which one they need.
/// The numbers are those of `pilot::SCRIPTS`.
#[test]
fn every_post_has_the_script_x4_gives_it() {
    let by = |kind: Kind, name: &str| script_of(kind, post_name(name.as_bytes()));
    assert_eq!(by(Kind::Storage, "manager"), Some(3));
    assert_eq!(by(Kind::Station, "manager"), Some(1));
    let guns = [Kind::Station, Kind::Small, Kind::Large].map(|kind| by(kind, "defence"));
    assert_eq!(guns, [Some(2), Some(5), Some(6)]);
    for kind in [Kind::Station, Kind::Small, Kind::Large] {
        assert_eq!((by(kind, "engineer"), by(kind, "shiptrader")), (Some(0), Some(4)));
    }
    // X4 starts a build storage's manager alone, no manager of a ship, and a pilot by another way.
    let none = [(Kind::Storage, "engineer"), (Kind::Small, "manager"), (Kind::Large, "aipilot")];
    for (kind, name) in none.into_iter().chain([(Kind::Station, "shadyguy"), (Kind::Station, "")]) {
        assert_eq!(by(kind, name), None, "{name}");
    }
}

/// The names of posts as X4's table of them has them (READING, 0xe3a240).
#[test]
fn a_post_is_known_by_its_name() {
    assert_eq!(post_name(b"aipilot"), 0xd7a6_de87_f684_1147);
    assert_eq!(post_name(b"manager"), 0x665a_b4a6_ccee_8152);
    assert_eq!(post_name(b"defence"), 0x6c5c_0718_a8d8_713f);
    assert_eq!(post_name(b"engineer"), 0xe627_fbdd_8765_2c7e);
    assert_eq!(post_name(b"shiptrader"), 0x17cc_d71f_0c3b_3acb);
}

/// Every sector is looked at once, a large one in a step of its own.
#[test]
fn the_repair_goes_through_all_sectors() {
    let objects = [10_000u64, 6_000, 400, 90_000, 1, 0, 16_384];
    let (mut from, mut steps) = (0, [0; 5]);
    for to in &mut steps {
        *to = until(from, objects.len(), |place| objects[place]);
        from = *to;
    }
    assert_eq!(steps, [2, 3, 4, 6, 7]);
    assert_eq!(until(7, 7, |_| 0), 7);
}

/// A test takes about every other one, and the same ones on every PC.
#[test]
fn a_test_takes_every_other_one() {
    let taken = (0..1_000u64).filter(|&key| is_tests(key, 3)).count();
    assert!((400..600).contains(&taken), "{taken}");
}
