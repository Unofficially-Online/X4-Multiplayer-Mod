//! Tests of how a far ship stands for the scripts of every PC that take one.
extern crate std;
use std::vec::Vec;

use super::hauls::{Hauls, Stand, is_asker, pack, split, unpack};
use super::order_kinds::{LAST, NONE};
use super::struck::Kept;

/// Orders about no trade do not count; of a single trade it counts who sells, of two it does not.
#[test]
fn a_ship_is_free_without_a_trade() {
    let of = |deals: &[u64], sells: bool| Hauls::of(deals.iter().copied(), |_| sells);
    assert_eq!(of(&[], true), Hauls::Free);
    assert_eq!(of(&[0, 0], true), Hauls::Free);
    assert_eq!([of(&[0, 7, 0], true), of(&[7], false)], [Hauls::Sells, Hauls::More]);
    assert_eq!([of(&[7, 0, 8], true), of(&[7, 8, 9], false)], [Hauls::More; 2]);
    let asked = Hauls::of([0, 7].into_iter(), |deal| {
        assert_eq!(deal, 7);
        true
    });
    assert_eq!(asked, Hauls::Sells);
}

/// The script counts none, one or two orders: as many as the stand-in list has.
#[test]
fn the_list_is_as_long_as_the_script_counts() {
    assert_eq!([Hauls::Free, Hauls::Sells, Hauls::More].map(|own| own as usize), [0, 1, 2]);
}

/// A ship with these trades that can be taken from what it does: its order by default, a patrol.
fn at_ease(hauls: Hauls) -> Stand {
    Stand { hauls, is_critical: false, is_default: true, does: 18, by_default: 18 }
}

/// One nobody has told of.
const NOBODY: Stand =
    Stand { hauls: Hauls::More, is_critical: true, is_default: false, does: NONE, by_default: NONE };

/// Each way to stand has bytes of its own, and no other bytes say one.
#[test]
fn its_bytes_say_how_it_stands() {
    let all = [Hauls::Free, Hauls::Sells, Hauls::More]
        .into_iter()
        .flat_map(|hauls| [at_ease(hauls), Stand { hauls, is_critical: true, does: LAST, ..NOBODY }]);
    assert!(all.clone().all(|own| Stand::from(own.bytes()) == Some(own)));
    let known = (0..=u8::MAX).filter(|&first| Stand::from([first, NONE, LAST]).is_some());
    assert_eq!(known.count(), all.count());
    let none = [[0, LAST + 1, 0], [0, 0, LAST + 1], [8, 3, 4], [16, 4, 4]];
    assert!(none.into_iter().all(|own| Stand::from(own).is_none()));
}

/// What the owner writes is what the others read, and what comes behind it is still there.
#[test]
fn a_record_brings_how_they_stand() {
    let docks = Stand { does: 4, by_default: 1, ..NOBODY };
    let told = [(7u64, docks), (1 << 40, at_ease(Hauls::Free)), (u64::MAX, at_ease(Hauls::Sells))];
    let mut room = [0u8; 48];
    let bytes = pack(&mut room, told.into_iter()).expect("there is room");
    assert_eq!(bytes, 4 + 3 * 11);
    room[bytes..bytes + 4].copy_from_slice(b"more");
    let (own, rest) = split(&room[..bytes + 4]).expect("it is whole");
    assert_eq!(unpack(own).collect::<Vec<_>>(), told);
    assert_eq!(rest, b"more");
    assert!(split(&room[..bytes - 1]).is_none(), "it is cut short");
    assert!(pack(&mut room[..30], told.into_iter()).is_none(), "there is no room");
    let empty = pack(&mut room, core::iter::empty()).expect("there is room for nothing");
    assert_eq!(split(&room[..empty]).map(|(own, rest)| [own.len(), rest.len()]), Some([0, 0]));
}

/// A ship nobody has told of is not free, and one that was told of in another sector is not told of.
#[test]
fn an_untold_ship_is_left_where_it_is() {
    let kept = Kept::<Stand, 8>::new();
    let free = at_ease(Hauls::Free);
    assert_eq!(kept.of(1, 50), NOBODY);
    assert!(kept.tell((1, 50, free), |_| false));
    assert_eq!([kept.of(1, 50), kept.of(1, 51), kept.of(2, 50)], [free, NOBODY, NOBODY]);
}

/// Only the scripts of the factions get it, under both names the one that asks can have.
#[test]
fn the_factions_ask() {
    assert!(is_asker(b"FactionLogic.Request_Commandeera") && is_asker(b"FactionLogic_Economy.Request_Com"));
    assert!(!is_asker(b"Notifications.RecyclableNearFur") && !is_asker(b"Orders.PlayerObjectDocked"));
    assert!(!is_asker(b"Encounters.Lone_Plunderer_New_En"));
}
