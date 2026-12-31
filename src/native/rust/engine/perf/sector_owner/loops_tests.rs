//! What turns for ever stands alike on every PC, whenever it was made.
use x4::Address;
use x4::data::named_animation_state::proposed as of_state;
use x4::data::{animation_stage, animation_timeline, positional, sequence_control_unit};

use super::loops::{
    Made, Seen, away_in, begins, into_row, is_still, made, moved, name_of, number_in, part_of, settle,
};
use super::turned::Place;

/// The name of a dish's state.
const TURNS: u64 = 0x10_0f;
/// How long a dish of a factory turns once: 7,980 pictures, 30 a second.
const DISH: f32 = 266.0;
/// How long the inner ring of a trade station turns once: 20,000 pictures.
const RING: f32 = 20_000.0 / 30.0;

/// A state, its stage, the sequence and the unit of one part, as X4 has made them.
struct Part {
    state: [u64; 8],
    stage: [u64; animation_stage::proposed::LENGTH / 8 + 1],
    sequence: [u64; animation_timeline::proposed::SIZE as usize / 8],
    unit: [u64; 11],
}

impl Part {
    /// The part `runtime` in a state of `length` seconds. X4 begins somewhere in it (`is_random`).
    fn new(runtime: u64, length: f32, is_random: bool) -> Self {
        let mut own = Self {
            state: [0; 8],
            stage: [0; animation_stage::proposed::LENGTH / 8 + 1],
            sequence: [0; animation_timeline::proposed::SIZE as usize / 8],
            unit: [0; 11],
        };
        own.state[0] = TURNS;
        own.state[of_state::AGAIN / 8] = u64::from(is_random) << 8;
        own.stage[0] = TURNS;
        own.stage[animation_stage::proposed::LENGTH / 8] = length.to_bits().into();
        own.sequence[animation_timeline::START / 8] = 77.0f64.to_bits();
        own.sequence[animation_timeline::STAGE_STORAGE / 8] = 4;
        own.sequence[animation_timeline::proposed::STAGE_COUNT / 8] = 1;
        own.sequence[animation_timeline::proposed::OWNER_ID / 8] = runtime;
        own
    }

    /// The unit and the sequence, by address: the part stays where it is from now on.
    fn at(&mut self) -> [Address; 2] {
        let state = self.state.as_ptr() as u64;
        self.sequence[animation_timeline::proposed::STAGES / 8] = self.stage.as_ptr() as u64;
        self.unit[sequence_control_unit::STATE / 8] = state;
        self.unit[sequence_control_unit::NEXT / 8] = state;
        [self.unit.as_mut_ptr() as usize, self.sequence.as_mut_ptr() as usize].map(Address::new)
    }

    fn start(&self) -> f64 {
        f64::from_bits(self.sequence[animation_timeline::START / 8])
    }
}

/// THE FAULT: made in two moments, a dish began in two. Now both are the same or whole rounds apart, to the last bit, also after
/// a thousand hours and as X4 adds round by round.
#[test]
fn it_begins_in_the_same_row_whenever_it_is_made() {
    for (length, part) in [(DISH, 0), (DISH, 255), (RING, 0), (199.0 / 30.0, 77), (31.0 / 30.0, 129)] {
        for from in [0.5, 4_735.144, 3_600_000.7] {
            let first = begins(length, part, from).expect("it lasts");
            let later = begins(length, part, from + 1_000.3).expect("it lasts");
            let rounds = ((later - first) / f64::from(length)).round() as u32;
            let round = (0..rounds).fold(first, |own, _| own + f64::from(length));
            assert!(first <= from && from < first + f64::from(length));
            assert_eq!(round.to_bits(), later.to_bits(), "{length} {part} {from}");
        }
    }
}

/// Exactly at the beginning of a round it is that one, and before the first of them the one before.
#[test]
fn the_last_beginning_not_behind_now() {
    assert_eq!(begins(4.0, 0, 8.0), Some(8.0));
    assert_eq!(begins(4.0, 64, 8.0), Some(5.0));
    assert_eq!(begins(4.0, 128, 1.0), Some(-2.0));
    assert_eq!(begins(4.0, PARTS_AND_MORE, 9.0), Some(9.0));
    for length in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(begins(length, 3, 9.0), None);
    }
    assert_eq!(begins(4.0, 3, f64::NAN), None);
}

/// A part beyond all there are: it counts as the one that is left.
const PARTS_AND_MORE: u32 = 256 + 64;

/// Different dishes stand differently, as in X4.
#[test]
fn another_part_begins_elsewhere() {
    let all: [u32; 8] = core::array::from_fn(|at| part_of(0x601 + at as u64));
    assert!(all.iter().all(|&own| own < 256));
    assert!((1..all.len()).any(|at| all[at] != all[0]));
}

/// X4 has made one: it begins in the row. One that does not repeat itself stays as it is, and so does one with nothing to play, one
/// that plays something else, and one that lasts no time.
#[test]
fn only_what_repeats_itself_is_moved() {
    let mut dish = Part::new(0x601, DISH, true);
    let [unit, sequence] = dish.at();
    assert_eq!(made(unit, sequence), Some(Made::Somewhere(DISH)));
    assert_eq!(settle(unit, sequence, 4_735.144, |_| false), Some(()));
    assert_eq!(Some(dish.start()), begins(DISH, part_of(0x601), 4_735.144));

    let mut plain = Part::new(0x601, DISH, false);
    let [unit, sequence] = plain.at();
    plain.unit[sequence_control_unit::NEXT / 8] = 0;
    assert_eq!(made(unit, sequence), Some(Made::Other));
    assert_eq!(settle(unit, sequence, 4_735.144, |_| false), None);
    assert_eq!(plain.start().to_bits(), 77.0f64.to_bits());

    let mut empty = Part::new(0x601, DISH, true);
    let [unit, sequence] = empty.at();
    empty.sequence[animation_timeline::proposed::STAGE_COUNT / 8] = 0;
    assert_eq!(made(unit, sequence), Some(Made::Other));
    let mut another = Part::new(0x601, DISH, true);
    another.stage[0] = TURNS + 1;
    let [unit, sequence] = another.at();
    assert_eq!(settle(unit, sequence, 4_735.144, |_| false), None);
    let mut short = Part::new(0x601, 0.0, true);
    let [unit, sequence] = short.at();
    assert_eq!(settle(unit, sequence, 4_735.144, |_| false), None);
    assert!([&empty, &another, &short].into_iter().all(|own| own.start().to_bits() == 77.0f64.to_bits()));
}

/// THE FAULT: the ring of a trade station begins at its beginning, when it is made, so it stood otherwise on the PC that made it later.
/// Now it is whole turns apart, whosever ID it has; and one that lasts no time or has two stages is left alone.
#[test]
fn what_begins_at_its_beginning_stands_alike_whenever_it_is_made() {
    let starts = [(0x601, 4_735.144), (0x602, 5_811.7)].map(|(runtime, now)| {
        let mut ring = Part::new(runtime, RING, false);
        let [unit, sequence] = ring.at();
        assert_eq!(made(unit, sequence), Some(Made::Plain(RING)));
        assert_eq!(settle(unit, sequence, now, |_| runtime == 0x602), Some(()));
        assert!(ring.start() <= now && now < ring.start() + f64::from(RING));
        ring.start()
    });
    assert_eq!(starts.map(f64::to_bits), [7.0, 8.0].map(|turns| (turns * f64::from(RING)).to_bits()));

    let mut short = Part::new(0x601, 0.0, false);
    let [unit, sequence] = short.at();
    assert_eq!(settle(unit, sequence, 4_735.144, |_| false), None);
    let mut two = Part::new(0x601, RING, false);
    two.sequence[animation_timeline::proposed::STAGE_COUNT / 8] = 2;
    let [unit, sequence] = two.at();
    assert_eq!(made(unit, sequence), Some(Made::Left));
    assert_eq!(settle(unit, sequence, 4_735.144, |_| false), None);
    assert!([&short, &two].into_iter().all(|own| own.start().to_bits() == 77.0f64.to_bits()));
}

/// THE FAULT: a factory's parts began to turn when X4 said so, long ago on one PC and just now on the other. Behind an opening they
/// begin in the row on both, and so does a dish; what is at rest and what another kind of unit moves stays, and so does all of it
/// the next time.
#[test]
fn what_an_event_began_is_in_the_row_behind_an_opening() {
    const WORDS: usize = animation_timeline::proposed::SIZE as usize / 8;
    let now = 4_735.144f64;
    let behind = |start: f64| {
        let mut parts = [(RING, false), (DISH, true), (RING, false), (RING, false)]
            .map(|(length, is_random)| Part::new(0x601, length, is_random));
        let mut all = [0u64; 4 * WORDS];
        for (at, own) in parts.iter_mut().enumerate() {
            let [unit, _] = own.at();
            own.unit[0] = if at == 2 { TABLE + 8 } else { TABLE };
            if at == 3 {
                own.unit[sequence_control_unit::NEXT / 8] = 0;
            }
            own.sequence[animation_timeline::START / 8] = start.to_bits();
            own.sequence[animation_timeline::CACHED_TIME / 8] = now.to_bits();
            own.sequence[animation_timeline::proposed::CONTROL_UNIT / 8] = unit.value() as u64;
            all[at * WORDS..][..WORDS].copy_from_slice(&own.sequence);
        }
        let first = all.as_mut_ptr() as u64;
        let list = [first, first + all.len() as u64 * 8];
        let mut thing = [0u64; positional::ANIMATIONS / 8 + 1];
        thing[positional::ANIMATIONS / 8] = list.as_ptr() as u64;
        let put = |now| {
            into_row(
                Address::new(thing.as_ptr() as usize),
                Address::new(TABLE as usize),
                now,
                |_| false,
                true,
                NOBODY,
                |_| Place::Row,
            )
        };
        let puts = [put(now), put(now + 0.48), put(now + 1_000.0)];
        assert_eq!(
            puts.map(|own| [own.put, own.ran_on, own.alone, own.going]),
            [[2, 0, 0, 0], [0; 4], [0; 4]]
        );
        let states = puts.map(|own| own.states);
        assert!(states[0] != 0 && states == [states[0]; 3], "and not of when");
        let word = |at: usize, of: usize| f64::from_bits(all[at * WORDS + of / 8]);
        [0, 1, 2, 3]
            .map(|at| [animation_timeline::START, animation_timeline::CACHED_TIME].map(|of| word(at, of)))
    };
    let dish = begins(DISH, part_of(0x601), now).expect("it lasts");
    for start in [77.0, 4_734.5] {
        let row = [[7.0 * f64::from(RING), -1.0], [dish, -1.0], [start, now], [start, now]];
        assert_eq!(behind(start).map(|own| own.map(f64::to_bits)), row.map(|own| own.map(f64::to_bits)));
    }
    let nothing = [0u64; positional::ANIMATIONS / 8 + 1];
    let nothing = Address::new(nothing.as_ptr() as usize);
    let row = |_| Place::Row;
    assert_eq!(
        into_row(nothing, Address::new(TABLE as usize), now, |_| false, true, NOBODY, row),
        Seen::default()
    );
}

/// Nobody goes on.
const NOBODY: Option<fn(Address) -> bool> = None;
/// The table of the units of the tests below.
const TABLE: u64 = 0x7000;

/// A thing with the one part `own` is seen `now`; `goes_on` as `into_row` has it.
fn seen(own: &mut Part, now: f64, goes_on: Option<impl Fn(Address) -> bool>) -> Seen {
    seen_at(own, now, goes_on, Place::Row).0
}

/// The same with the `place` it is to stand at; and what is not in the row then.
fn seen_at(
    own: &mut Part,
    now: f64,
    goes_on: Option<impl Fn(Address) -> bool>,
    place: Place,
) -> (Seen, Option<(u64, f64)>) {
    own.unit[0] = TABLE;
    own.sequence[animation_timeline::proposed::CONTROL_UNIT / 8] = own.unit.as_ptr() as u64;
    let first = own.sequence.as_mut_ptr() as u64;
    let list = [first, first + size_of_val(&own.sequence) as u64];
    let mut thing = [0u64; positional::ANIMATIONS / 8 + 1];
    thing[positional::ANIMATIONS / 8] = list.as_ptr() as u64;
    let [thing, table] = [thing.as_ptr() as usize, TABLE as usize].map(Address::new);
    let seen = into_row(thing, table, now, |_| false, true, goes_on, |_| place);
    let mut away = None;
    away_in(thing, table, |_| false, |name, start| away = Some((name, start)));
    (seen, away)
}

/// THE FAULT: what an event had begun on the ship of the player who looks at it was put into the row there, and jumped. Now it
/// stays on that PC, which can say when it began, and stands so on the others; on none of them is it in the row then, and none is
/// moved twice.
#[test]
fn it_stays_where_its_player_sees_it_and_the_others_take_that() {
    let now = 4_735.144f64;
    let mut here = Part::new(0x601, RING, false);
    let _ = here.at();
    let (seen, away) = seen_at(&mut here, now, NOBODY, Place::Stays);
    assert_eq!([seen.put, seen.most], [0, 0]);
    assert_eq!(away, Some((name_of(0, TURNS), 77.0)));

    let mut there = Part::new(0x601, RING, false);
    let _ = there.at();
    there.sequence[animation_timeline::START / 8] = 4_733.0f64.to_bits();
    for put in [1, 0] {
        let (seen, away) = seen_at(&mut there, now, NOBODY, Place::From(77.0));
        assert_eq!((seen.put, away), (put, Some((name_of(0, TURNS), 77.0))));
        assert_eq!(there.start().to_bits(), here.start().to_bits());
    }
    let (seen, away) = seen_at(&mut there, now, NOBODY, Place::Row);
    assert_eq!((seen.put, seen.jumps, seen.most > 0, away), (1, 1, true, None));
}

/// THE FAULT: a part that X4 had moved on by whole rounds was counted as one that jumped. It is put, and stands where it stood.
#[test]
fn whole_rounds_are_no_jump() {
    let mut own = Part::new(0x601, RING, false);
    let _ = own.at();
    let begun = own.start() + 3.0 * f64::from(RING);
    let (seen, _) = seen_at(&mut own, 4_735.144, NOBODY, Place::From(begun));
    assert_eq!([seen.put, seen.jumps, seen.most], [1, 0, 0]);
}

/// THE FAULT: a gear that is down, in a state of one picture, was counted as a part that jumped by a quarter of its round. It is
/// put as before, and does not count.
#[test]
fn what_stands_does_not_jump() {
    for (length, jumps, most) in [(1.0 / 30.0, 0, 0), (0.1, 1, 250)] {
        let mut own = Part::new(0x601, length, false);
        let _ = own.at();
        let begun = own.start() + 0.75 * f64::from(length);
        let (seen, _) = seen_at(&mut own, 4_735.144, NOBODY, Place::From(begun));
        assert_eq!([seen.put, seen.jumps], [1, jumps], "{length}");
        assert!(seen.most.abs_diff(most) <= 1, "{length} {}", seen.most);
    }
}

/// A part is named by where it is in its thing and what it does, and never 0.
#[test]
fn a_part_has_a_name() {
    assert_ne!(name_of(0, 0), 0);
    assert_ne!(name_of(0, TURNS), name_of(1, TURNS));
    assert_ne!(name_of(1, TURNS), name_of(1, TURNS + 1));
    assert_eq!([0, 7, 0xffff].map(|at| number_in(name_of(at, u64::MAX))), [0, 7, 0xffff]);
}

/// Half a round is as far as anything gets, and whole rounds are no way at all.
#[test]
fn how_far_a_part_jumps() {
    for (before, now, far) in
        [(0.0, 1.0, 250), (1.0, 0.0, 250), (0.0, 3.0, 250), (0.0, 2.0, 500), (1.0, 41.0, 0)]
    {
        assert_eq!(moved(before, now, 4.0), far, "{before} {now}");
    }
}

/// THE FAULT: on a PC that has just built it a factory still started up, and what repeats came behind that, from another moment
/// on. Now it is over at once, X4 goes on, and what repeats is in the row, as on the PC that had it long ago. Where nothing goes
/// on it is counted and stays as it is, with the number of its states another one.
#[test]
fn a_factory_that_starts_up_works_at_once() {
    let now = 4_735.144f64;
    let starting = |goes: bool| {
        let mut own = Part::new(0x601, RING, false);
        let _ = own.at();
        // It plays its start, 12 seconds long, since 3 seconds; what repeats is to follow.
        let start_up = [0xec6eu64, 0, 0, 0, 0, 0, 0, 0];
        let mut stage = own.stage;
        stage[0] = start_up[0];
        stage[animation_stage::proposed::LENGTH / 8] = 12.0f32.to_bits().into();
        own.unit[sequence_control_unit::STATE / 8] = start_up.as_ptr() as u64;
        own.sequence[animation_timeline::proposed::STAGES / 8] = stage.as_ptr() as u64;
        own.sequence[animation_timeline::START / 8] = (now - 3.0).to_bits();
        let turns = own.stage.as_ptr() as u64;
        let sequence = own.sequence.as_mut_ptr() as usize;
        let at = |of: usize| Address::new(sequence).offset(of);
        // X4's call, when all is over: what follows is the state, alone in the list, and begins now.
        let x4s = |unit: Address| {
            let ends = at(animation_timeline::START).load_plain::<f64>() + 12.0;
            assert!(ends <= now && now - ends < 0.01, "it is just over");
            let next = unit.offset(sequence_control_unit::NEXT).load_plain::<u64>();
            unit.offset(sequence_control_unit::STATE).store_plain(next);
            at(animation_timeline::proposed::STAGES).store_plain(turns);
            at(animation_timeline::START).store_plain(now);
            true
        };
        let seen = seen(&mut own, now, goes.then_some(x4s));
        (own.start(), seen)
    };
    let (start, there) = starting(true);
    assert_eq!([there.put, there.ran_on, there.alone, there.going], [1, 1, 0, 0]);
    assert_eq!(Some(start), begins(RING, 0, now));
    let (start, left) = starting(false);
    assert_eq!([left.put, left.ran_on, left.alone, left.going], [0, 0, 0, 1]);
    assert_eq!(start.to_bits(), (now - 3.0).to_bits());
    assert_ne!(there.states, left.states);

    let mut works = Part::new(0x601, RING, false);
    let _ = works.at();
    let never = |_: Address| -> bool { unreachable!("it repeats what it plays") };
    let works = seen(&mut works, now, Some(never));
    assert_eq!([works.put, works.ran_on, works.going, works.states], [1, 0, 0, there.states]);
}

/// What repeats is in the list already, behind something that still runs or is over: it is alone there and in the row, and one
/// that was in the row stays as it was.
#[test]
fn what_repeats_is_alone_in_its_list() {
    let now = 4_735.144f64;
    let row = begins(RING, 0, now).expect("it lasts");
    for (start, is_put) in [(now - 3.0, 1), (row - 12.0, 0)] {
        let mut own = Part::new(0x601, RING, false);
        let _ = own.at();
        let mut stage = own.stage;
        stage[0] = 0xec6e;
        stage[animation_stage::proposed::LENGTH / 8] = 12.0f32.to_bits().into();
        let mut list = [stage.as_ptr() as u64, own.stage.as_ptr() as u64];
        own.sequence[animation_timeline::STAGE_STORAGE / 8] = 8;
        own.sequence[animation_timeline::proposed::STAGES / 8] = list.as_mut_ptr() as u64;
        own.sequence[animation_timeline::proposed::STAGE_COUNT / 8] = 2;
        own.sequence[animation_timeline::START / 8] = start.to_bits();
        let seen = seen(&mut own, now, NOBODY);
        assert_eq!([seen.put, seen.ran_on, seen.alone, seen.going], [is_put, 0, 1, 0]);
        assert_eq!(own.start().to_bits(), row.to_bits());
        assert_eq!(own.sequence[animation_timeline::proposed::STAGE_COUNT / 8], 1);
        assert_eq!(list[0], own.stage.as_ptr() as u64);
    }
}

/// Only a state of one picture is a standing one; what turns stays where it is.
#[test]
fn what_stands_has_one_picture() {
    let of = |made: [Made; 3]| made.map(is_still);
    assert_eq!(of([Made::Plain(0.0), Made::Plain(1.0 / 30.0), Made::Somewhere(1.0 / 30.0)]), [true; 3]);
    assert_eq!(of([Made::Plain(2.0 / 30.0), Made::Somewhere(DISH), Made::Left]), [false; 3]);
}
