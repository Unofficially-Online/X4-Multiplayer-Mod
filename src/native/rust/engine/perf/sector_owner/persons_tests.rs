//! What of the people near a player is told, and what X4 hears of an animation nobody plays here.
extern crate std;

use super::persons::{
    BODY, MOVES, Missed, Person, WALKS, WAY, begins, comes_near, covers, dice_kept, gone_leaves_sent, has,
    has_turned, is_left, is_news, is_old, is_on_a_way, laid, leans, may_cover, near_by, show_missed, swept,
    turn_of, turned, while_begins,
};
use super::sent;

/// Somebody stands in the thing 7.
const STANDS: Person = Person { state: BODY, parent: 7, place: [1.0, 0.0, 2.0], turn: [32_767, 0] };

/// Who is new is told, and each change of what scripts ask for.
#[test]
fn each_change_is_told() {
    assert!(is_news(None, STANDS));
    assert!(!is_news(Some(STANDS), STANDS));
    for now in [
        Person { state: 0, ..STANDS },
        Person { state: BODY | WALKS, ..STANDS },
        Person { state: BODY | MOVES, ..STANDS },
        Person { parent: 8, ..STANDS },
    ] {
        assert!(is_news(Some(STANDS), now));
    }
}

/// A walker is told every half a metre, one who stands as soon as it was pushed.
#[test]
fn a_walker_is_told_by_strides() {
    let at = |state: u32, x: f32| Person { state, place: [x, 0.0, 2.0], ..STANDS };
    let walks = BODY | WALKS | MOVES;
    assert!(!is_news(Some(at(walks, 1.0)), at(walks, 1.4)));
    assert!(is_news(Some(at(walks, 1.0)), at(walks, 1.6)));
    assert!(!is_news(Some(at(BODY, 1.0)), at(BODY, 1.05)));
    assert!(is_news(Some(at(BODY, 1.0)), at(BODY, 1.2)));
}

/// Which way somebody looks comes out as it went in, to a hundredth of a degree; nothing told of it is straight on.
#[test]
fn a_turn_goes_there_and_back() {
    let straight = turned([0; 2]);
    assert_eq!((straight[4], straight[6], straight[12], straight[14]), (1.0, 0.0, 0.0, 1.0));
    assert_eq!(turn_of(&straight), [32_767, 0]);
    let mut pose = straight;
    [pose[4], pose[6], pose[12], pose[14]] = [-0.6, 0.8, -0.8, -0.6]; // more than a quarter round
    let back = turned(turn_of(&pose));
    assert!(pose.iter().zip(back).all(|(own, back)| (own - back).abs() < 0.000_1));
    pose[4] = f32::NAN;
    assert_eq!(turn_of(&pose)[0], 0);
}

/// Who stands and has turned by a tenth of a degree is told again, also when it is the whole way round; a walker is not.
#[test]
fn who_has_turned_is_told() {
    let looks = |state: u32, turn: [i16; 2]| Person { state, turn, ..STANDS };
    assert!(!has_turned(None, STANDS) && !has_turned(Some(STANDS), STANDS));
    assert!(!has_turned(Some(STANDS), looks(BODY, [32_767, 9])));
    assert!(has_turned(Some(STANDS), looks(BODY, [32_766, 57])));
    assert!(has_turned(Some(STANDS), looks(BODY, [-32_767, 0])));
    assert!(!has_turned(Some(STANDS), looks(BODY | WALKS, [0, 32_767])));
    assert!(!is_news(Some(STANDS), looks(BODY, [0, 32_767]))); // that is looked at more seldom
}

/// What is in a hand has an answer for everybody, told or not; what somebody is in only when it was told.
#[test]
fn what_is_answered() {
    assert!([0x1b9, 0x31c, 0x1e1].into_iter().all(|own| covers(own) && may_cover(own)));
    assert!(
        [0x1bc, 0xca, 0x28d, 0x478, 0x40b, 0x473, 0x4d0, 0x4a1]
            .into_iter()
            .all(|own| !covers(own) && may_cover(own))
    );
    assert!(!may_cover(0x56e)); // the zone: a ship's own answer
}

/// News from before a script put somebody somewhere is not listened to; of the same step it is, for the owner tells after it.
#[test]
fn news_from_before_a_put_is_old() {
    assert!(is_old(9, Some(10.0)) && !is_old(10, Some(10.0)) && !is_old(11, Some(10.0)));
    assert!(!is_old(9, None));
}

/// An animation is there when its kind and how it is done stand in one place of the list.
#[test]
fn both_hashes_count() {
    let all = [[1, 10], [2, 20]];
    assert!(has([2, 20], all.into_iter()));
    assert!(!has([1, 20], all.into_iter()));
    assert!(!has([1, 10], core::iter::empty()));
}

/// What X4 says comes back as it is, with the script's dice kept or not; only the first is counted.
#[test]
fn what_x4_says_comes_back() {
    let counted = || super::persons::DICE.load(core::sync::atomic::Ordering::Relaxed);
    let before = counted();
    assert_eq!(dice_kept(false, || 7_usize), 7);
    assert_eq!(counted(), before);
    assert_eq!(dice_kept(true, || 0x101_usize), 0x101);
    assert_eq!(counted(), before + 1);
}

/// THE FAULT, test-scans-0516, step 2,074: X4 ended a person's last animation as a script began the next one, where they have a
/// body, and only that PC's scripts heard it. What it says meanwhile is the sector's to tell, and nothing after it.
#[test]
fn what_x4_says_at_a_beginning() {
    let sector = || begins().map(|(_, sector)| sector);
    assert_eq!(sector(), None);
    let mut meanwhile = None;
    let started = while_begins(7, || {
        meanwhile = sector();
        1_usize
    });
    assert_eq!((started, meanwhile, sector()), (1, Some(7), None));
}

/// THE FAULT, near14-shot: who goes slower than X4's mark for walking knows has not arrived yet. They are on their way to its end.
#[test]
fn a_way_counts_to_its_end() {
    for (state, is_on_a_way) in [(BODY, false), (BODY | WAY, true), (BODY | WALKS | WAY, true), (WALKS, true)]
    {
        assert_eq!(Person { state, ..STANDS }.walks(), is_on_a_way);
    }
    assert!(is_news(Some(Person { state: BODY | WAY, ..STANDS }), STANDS));
    assert_eq!(is_on_a_way(false, false), (false, false));
    assert_eq!(is_on_a_way(false, true), (true, true));
    assert_eq!(is_on_a_way(true, false), (true, false));
    assert_eq!(is_on_a_way(true, true), (true, false));
}

/// A small step aside of somebody who stands is told when it is looked for, and is none of the news of every step.
#[test]
fn a_small_step_aside_is_told() {
    let at = |x: f32| Person { place: [x, 0.0, 2.0], ..STANDS };
    assert!(!is_news(Some(at(1.0)), at(1.02)) && has_turned(Some(at(1.0)), at(1.02)));
    assert!(!has_turned(Some(at(1.0)), at(1.005)));
    let walks = Person { state: BODY | WALKS, ..at(1.02) };
    assert!(!has_turned(Some(at(1.0)), walks));
}

/// Two PCs have somebody at two places, turned two ways: both have them where they were told to be, to the last bit. Who leans stays
/// as they are turned, and what is no number of the three of a row stays, too.
#[test]
fn everybody_has_them_where_they_were_told() {
    let told = Person { place: [3.0, 0.5, -2.0], turn: [0, -32_767], ..STANDS };
    let mut one = turned([32_767, 0]);
    one[..4].copy_from_slice(&[3.01, 0.5, -2.0, 1.0]);
    let mut other = turned([0, 32_767]);
    other[..4].copy_from_slice(&[2.0, 0.4, -2.5, 1.0]);
    let [one, other] = [one, other].map(|own| laid(own, told).map(f32::to_bits));
    assert_eq!(one, other);
    assert_eq!([one[0], one[1], one[2], one[3]], [3.0_f32, 0.5, -2.0, 1.0].map(f32::to_bits));
    assert_eq!(turn_of(&one.map(f32::from_bits)), told.turn);
    let mut seated = turned([32_767, 0]);
    (seated[9], seated[10]) = (0.8, 0.6);
    let now = laid(seated, told);
    assert_eq!(now[..3], told.place);
    assert_eq!(now[4..], seated[4..]);
    assert!(leans(&seated) && !leans(&turned(told.turn)));
}

/// However many sectors take turns, each of them sees every place of the list, and no later than one alone would.
#[test]
fn each_sector_sees_the_whole_list() {
    for many in 1..=4 {
        for own in 0..many {
            let mut seen = [0u8; 1 << 10];
            // From somewhere in the middle: eight steps, of which this sector has every `many`-th one, or a part more.
            let turns = (5 * many..).skip(own).step_by(many).take(8usize.div_ceil(many));
            turns.for_each(|turn| swept(turn, many).for_each(|at| seen[at] = 1));
            assert!(seen.iter().all(|&own| own == 1), "sector {own} of {many}");
        }
    }
    assert_eq!(swept(0, 0).count(), swept(0, 1).count());
}

/// Whoever is told and not here has a name in the log, and it says who works the place out; without one there is no word of it.
#[test]
fn who_is_not_here_has_a_name() {
    let one =
        Missed { key: 0xab, sector: 0x912b4, owner: 1, tick: 4_170, parent: 0xc0, lies: Some((0xbdb48, 2)) };
    let other = Missed { key: 0xcd, tick: 4_171, owner: 0, lies: None, ..one };
    let written = |all: &[Missed]| {
        let mut out = [0u8; 512];
        let mut row = x4::Row::begin(&mut out);
        show_missed(&mut row, all.iter().copied());
        let length = row.end() as usize;
        std::string::String::from_utf8(out[..length].to_vec()).unwrap()
    };
    assert_eq!(written(&[]), "");
    assert_eq!(written(&[one]), "sown_ps_missed=ab:912b4/1@4170:c0:bdb48/2");
    assert_eq!(written(&[one, other]), "sown_ps_missed=ab:912b4/1@4170:c0:bdb48/2+cd:912b4/0@4171:c0:-");
}

/// Two players beside busy stations have more than 1,024 rooms and ships near (near58-first). A place that is free again is
/// taken first, and the list is looked at only as far as it was filled.
#[test]
fn there_is_room_for_whoever_is_near() {
    let first = near_by().len();
    assert_eq!(first, 0);
    for own in 1..=1_500 {
        assert!(comes_near(own, 9).is_some());
    }
    assert_eq!(near_by().len(), 1_500);
    near_by().iter().filter(|own| own.get().0.is_multiple_of(3)).for_each(is_left);
    for own in 2_001..=2_500 {
        assert!(comes_near(own, 9).is_some());
    }
    assert_eq!(near_by().len(), 1_500);
    assert!(near_by().iter().all(|own| own.get().0 != 0));
    near_by().iter().for_each(is_left);
    assert!(near_by().is_empty());
}

/// If a common script sends somebody off while their owner's `GONE` is in flight, `GONE` keeps their last agreed place in `sent`
/// instead of dropping them out of both `KEPT` and `sent`.
#[test]
fn a_person_sent_off_while_gone_is_in_flight_stays_in_sent() {
    let empty = Person { parent: 0, ..STANDS };
    assert!(gone_leaves_sent(false, STANDS).is_none());
    assert!(gone_leaves_sent(true, empty).is_none());
    let from = gone_leaves_sent(true, STANDS).expect("in-flight GONE behind sent_off");
    let (runtime, sector) = (0x7001, 0x9001);
    sent::leaves(runtime, sector, || Some(from), |_| false);
    assert_eq!(sent::from(runtime, sector), Some(STANDS.parent));
    sent::stands(runtime);
    assert_eq!(sent::from(runtime, sector), None);
}

/// Somebody is on a way when their sector gets an owner (row 633): until something is told they stand where they were then, without a
/// body and not walking, wherever this PC has them meanwhile, and wherever a script sends them next.
#[test]
fn who_is_on_a_way_already_counts_as_where_they_were() {
    let (runtime, sector, tick) = (0x7101, 0x9101, 6_531);
    let walks = Person { state: BODY | WALKS, ..STANDS };
    let there = Some(Person { state: 0, ..STANDS });
    sent::begins([runtime, 5], sector, walks, tick, |_| false);
    assert_eq!(sent::stood(runtime, sector), there);
    let on = Person { place: [9.0; 3], ..walks };
    sent::begins([runtime, 5], sector, on, tick, |_| false);
    sent::leaves(runtime, sector, || Some(on), |_| false);
    assert_eq!(sent::stood(runtime, sector), there);
    // Their room need not be told as near, but not for ever.
    assert!(sent::is_new(runtime, sector, tick + sent::SOON));
    assert!(!sent::is_new(runtime, sector, tick + sent::SOON + 1));
    assert!(!sent::is_new(runtime, sector + 1, tick));
    // The owner's first word, or a script's put.
    sent::stands(runtime);
    assert_eq!(sent::stood(runtime, sector), None);
    assert!(!sent::is_new(runtime, sector, tick));
}

/// Who is in nothing is nowhere, and nobody of a sector that is everybody's again counts as anywhere.
#[test]
fn on_a_way_to_nowhere_and_no_owner_any_longer() {
    let (runtime, sector) = (0x7201, 0x9201);
    let walks = Person { state: WALKS, ..STANDS };
    sent::begins([runtime, 5], sector, Person { parent: 0, ..walks }, 9, |_| false);
    assert_eq!(sent::stood(runtime, sector), None);
    sent::begins([runtime, 5], sector, walks, 9, |_| false);
    sent::ends(sector);
    assert_eq!(sent::stood(runtime, sector), None);
    assert!(!sent::is_new(runtime, sector, 9));
}
