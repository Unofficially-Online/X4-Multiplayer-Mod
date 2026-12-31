//! Whose values a test asks for.
use super::asks::NAME;
use super::writes::Asked;

/// `text` as a script's name.
fn name(text: &str) -> [u8; NAME] {
    core::array::from_fn(|i| text.as_bytes().get(i).copied().unwrap_or(0))
}

/// The scripts whose names begin so, in these steps, the first and the last one too, and no others.
#[test]
fn those_of_the_name_in_these_steps() {
    let own = Asked::of(b"FactionLogic_Economy.:1700-2100").expect("it is well written");
    for step in [1700, 1754, 2100] {
        assert!(own.has(step, || name("FactionLogic_Economy.ProcessStations")));
        assert!(!own.has(step, || name("FactionLogic.Manager")));
        assert!(!own.has(step, || name("Factionlogic_economy.ProcessStations")));
    }
    for step in [0, 1699, 2101] {
        assert!(!own.has(step, || unreachable!("its name is looked for in these steps alone")));
    }
}

/// What is not written so asks for nothing.
#[test]
fn anything_else_asks_for_nothing() {
    let long = [b'a'; NAME + 1];
    for wrong in
        [&b""[..], b":1-2", b"Name", b"Name:", b"Name:5", b"Name:5-", b"Name:x-7", b"Name:1-2:3", &long]
    {
        assert_eq!(Asked::of(wrong), None);
    }
}
