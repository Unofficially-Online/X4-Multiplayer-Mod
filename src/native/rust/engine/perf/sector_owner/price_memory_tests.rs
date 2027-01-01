//! Tests of what a company remembers of the stations its radars saw.
use super::Decides;
use super::price_memory::{Says, entry, is_a_time, rest, says};

/// Without sharing every PC notes it. Else whoever works the place out tells it, and where all do the first player who is there.
#[test]
fn one_pc_says_what_left_the_sight() {
    for (who, there, own) in
        [(Decides::Everyone, 0, 1), (Decides::Here, 0b11, 2), (Decides::Elsewhere, 0b11, 2)]
    {
        assert_eq!(says(false, who, there, own), Says::All);
    }
    let all = |who: fn() -> Decides| [1, 2, 3].map(|own| says(true, who(), 0b110, own));
    assert_eq!(all(|| Decides::Here), [Says::This; 3]);
    assert_eq!(all(|| Decides::Elsewhere), [Says::Another; 3]);
    assert_eq!(all(|| Decides::Everyone), [Says::Another, Says::This, Says::Another]);
    assert_eq!(says(true, Decides::Everyone, 0, 1), Says::Another, "nobody is there yet");
}

/// X4's settings say five hours. What is no time, or nonsense where another number stands, is not used.
#[test]
fn only_a_time_is_a_time() {
    assert!(is_a_time(18_000.0) && is_a_time(1.0));
    assert!(!is_a_time(f64::NAN) && !is_a_time(0.0) && !is_a_time(-1.0) && !is_a_time(1e300));
}

/// An entry of a list: the station's key and the second, both in hex. What is none is passed over.
#[test]
fn a_list_is_read_entry_by_entry() {
    assert_eq!(entry(b"d6024:40e8fac78f4aef16"), Some((0xd6024, f64::from_bits(0x40e8_fac7_8f4a_ef16))));
    for none in [b"".as_slice(), b"d6024", b"d6024:", b":1", b"xy:1", b"1:12345678901234567"] {
        assert_eq!(entry(none), None, "{none:?}");
    }
}

/// What is remembered ends when it did before the load: what is over is not given back, what has no end keeps none.
#[test]
fn it_ends_when_it_did() {
    assert_eq!(rest(51_158.5, 51_000.0), Some(158.5));
    assert_eq!(rest(51_000.25, 51_000.0), Some(0.25));
    assert_eq!(rest(-1.0, 51_000.0), Some(-1.0));
    assert_eq!([rest(51_000.0, 51_000.0), rest(4.0, 51_000.0), rest(f64::NAN, 51_000.0)], [None; 3]);
}
