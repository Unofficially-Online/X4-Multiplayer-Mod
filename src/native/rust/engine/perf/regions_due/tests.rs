//! The look at made-up regions: who sleeps, what wakes one, and what is never left out.
extern crate std;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::vec;
use std::vec::Vec;

use x4::Address;
use x4::data::{component, damage_field, region};

use super::asleep::{self, Awake, due, look, made, sum};
use super::{CHECK, ON, parse, x4_needs as n};

/// The table is one for the program: one test at a time.
static ONE: Mutex<()> = Mutex::new(());

/// No turn, a damage field's, an influence field's: made-up addresses.
const PLAIN: usize = 0x1_0000;
/// See PLAIN.
const DAMAGE: usize = 0x2_0000;
/// See PLAIN.
const INFLUENCE: usize = 0x3_0000;

/// A step begins, X4's turns at the made-up addresses.
fn begin(forget: bool) {
    asleep::begin(forget, [PLAIN, DAMAGE, INFLUENCE].map(Address::new));
}

/// The table for this test, empty.
fn table() -> MutexGuard<'static, ()> {
    let guard = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    begin(true);
    guard
}

/// An object's memory.
struct Made(Vec<u64>);

impl Made {
    /// `bytes` of zeros.
    fn new(bytes: usize) -> Self {
        Self(vec![0; bytes / 8 + 1])
    }
    /// Its address.
    fn at(&self) -> Address {
        Address::new(self.0.as_ptr() as usize)
    }
    /// Eight bytes at `offset`.
    fn put(&mut self, offset: usize, value: u64) {
        assert_eq!(offset % 8, 0);
        self.0[offset / 8] = value;
    }
    /// Four bytes at `offset`.
    fn put_u32(&mut self, offset: usize, value: u32) {
        let (word, high) = (offset / 8, !offset.is_multiple_of(8));
        let shift = if high { 32 } else { 0 };
        self.0[word] = self.0[word] & !(0xffff_ffff << shift) | u64::from(value) << shift;
    }
}

/// A field whose turn is the function at `turn`: its table, itself.
fn field(turn: usize) -> (Made, Made) {
    let mut vtable = Made::new(n::TURN_SLOT + 8);
    vtable.put(n::TURN_SLOT, turn as u64);
    let mut field = Made::new(0x1140);
    field.put(0, vtable.at().value() as u64);
    (vtable, field)
}

/// A region with fields.
struct World {
    /// The region.
    region: Made,
    /// Its field list.
    list: Vec<u64>,
    /// The fields.
    fields: Vec<(Made, Made)>,
}

impl World {
    /// One with fields of these turns, far from everybody.
    fn new(id: u64, turns: &[usize]) -> Self {
        let fields: Vec<_> = turns.iter().map(|turn| field(*turn)).collect();
        let list: Vec<u64> = fields.iter().map(|(_, field)| field.at().value() as u64).collect();
        let mut region = Made::new(0x2c0);
        region.put(component::RUNTIME_ID.offset, id);
        region.put(region::DEFINITION, 0x1000);
        region.put(region::FIELDS, list.as_ptr() as u64);
        region.put(region::FIELDS_END, list.as_ptr() as u64 + 8 * list.len() as u64);
        Self { region, list, fields }
    }
    /// A step with this region alone, at the game time `now`.
    fn step(&self, now: f64) -> Option<Awake> {
        begin(false);
        look(self.region.at(), now)
    }
    /// Field `at`'s next turn.
    fn turn(&mut self, at: usize, effect: u64, offset: usize, time: f64) {
        self.fields[at].1.put(n::EFFECT, effect);
        self.fields[at].1.put(offset, time.to_bits());
    }
}

/// One digit; everything else is off.
#[test]
fn the_switch_reads_one_digit() {
    assert_eq!(
        [parse(b""), parse(b"0"), parse(b"1"), parse(b"2"), parse(b"3"), parse(b"22")],
        [0, 0, CHECK, ON, 0, 0]
    );
}

/// A far region sleeps from the first step on; each thing its Move would act on wakes it, and only while it is there.
#[test]
fn a_far_region_sleeps_until_something_is_there() {
    let _table = table();
    let mut w = World::new(7, &[PLAIN, PLAIN, PLAIN]);
    assert_eq!([w.step(1.0), w.step(2.0)], [None, None]);
    for (attention, answer) in
        [(2, None), (3, Some(Awake::Attention)), (10, Some(Awake::Attention)), (0, None)]
    {
        w.region.put_u32(component::ATTENTION.offset, attention);
        assert_eq!(w.step(3.0), answer);
    }
    w.region.put(n::TIMELINES, 8);
    assert_eq!(w.step(4.0), Some(Awake::Timelines));
    w.region.put(n::TIMELINES, 0);
    let mut children = Made::new(0x28);
    for list in [component::CHILDREN, component::ATTACHMENTS] {
        w.region.put(list, children.at().value() as u64);
        assert_eq!(w.step(5.0), None);
        children.put_u32(n::CHILDREN_COUNT, 1);
        assert_eq!(w.step(5.0), Some(Awake::Children));
        children.put_u32(n::CHILDREN_COUNT, 0);
        w.region.put(list, 0);
    }
    w.region.put(region::OBJECTS, 0x100);
    w.region.put(n::OBJECTS_END, 0x108);
    assert_eq!(w.step(6.0), Some(Awake::Objects));
    w.region.put(n::OBJECTS_END, 0x100);
    assert_eq!(w.step(7.0), None);
}

/// X4's tests: a damage field turns when the time is past its own, an influence field when its own is not ahead; a
/// field without an effect never.
#[test]
fn a_field_turns_at_its_time() {
    assert_eq!(
        [due(false, 1, 5.0, 5.0), due(false, 1, 5.0, 5.1), due(false, 0, 5.0, 9.0)],
        [false, true, false]
    );
    assert_eq!(
        [due(true, 1, 5.0, 5.0), due(true, 1, 5.0, 5.1), due(true, 0, 5.0, 9.0)],
        [false, true, false]
    );
    assert_eq!([due(false, 1, f64::NAN, 5.0), due(true, 1, f64::NAN, 5.0)], [false, true]);
    let _table = table();
    for (kind, offset) in [(DAMAGE, damage_field::NEXT_PASS_TIME), (INFLUENCE, n::INFLUENCE_DUE)] {
        let mut w = World::new(9, &[PLAIN, kind]);
        w.turn(1, 1, offset, 10.0);
        assert_eq!([w.step(9.0), w.step(10.0), w.step(10.1)], [None, None, Some(Awake::Due)]);
        w.turn(1, 1, offset, 11.1);
        assert_eq!(w.step(10.2), None);
        w.turn(1, 0, offset, 0.0);
        assert_eq!(w.step(12.0), None);
        begin(true);
    }
}

/// Another region, another ID at the same address, another definition, another number of fields: looked at anew, once.
#[test]
fn what_is_known_is_of_this_region_alone() {
    let _table = table();
    let mut w = World::new(1, &[PLAIN, DAMAGE]);
    w.turn(1, 1, damage_field::NEXT_PASS_TIME, 1.0);
    let mut before = made();
    let mut anew = |times: u64| {
        let now = made();
        assert_eq!(now - before, times);
        before = now;
    };
    let due = Some(Awake::Due);
    assert_eq!([w.step(2.0), w.step(2.0)], [due, due]);
    anew(1);
    w.region.put(component::RUNTIME_ID.offset, 2);
    assert_eq!([w.step(2.0), w.step(2.0)], [due, due]);
    anew(1);
    w.region.put(region::DEFINITION, 0x2000);
    assert_eq!([w.step(2.0), w.step(2.0)], [due, due]);
    anew(1);
    w.region.put(region::FIELDS_END, w.list.as_ptr() as u64 + 8);
    assert_eq!([w.step(2.0), w.step(2.0)], [None, None]);
    anew(1);
    let other = World::new(3, &[PLAIN]);
    assert_eq!([other.step(1.0), other.step(1.0), w.step(1.0)], [None, None, None]);
    anew(2);
}

/// A turn we do not know, too many turns, a region moved twice in a step: never left out.
#[test]
fn the_unknown_is_never_left_out() {
    let _table = table();
    for turns in [&[PLAIN, 0x1234][..], &[PLAIN, 0], &[DAMAGE; 5]] {
        let w = World::new(4, turns);
        assert_eq!([w.step(1.0), w.step(1.0)], [Some(Awake::Never), Some(Awake::Never)]);
        begin(true);
    }
    let w = World::new(8, &[PLAIN]);
    asleep::begin(true, [Address::NULL; 3]);
    assert_eq!(look(w.region.at(), 1.0), Some(Awake::Never));
    begin(true);
    let w = World::new(5, &[PLAIN]);
    begin(false);
    assert_eq!([look(w.region.at(), 1.0), look(w.region.at(), 1.0)], [None, Some(Awake::Never)]);
    begin(false);
    assert_eq!(
        [look(w.region.at(), 1.0), look(w.region.at(), 1.0)],
        [Some(Awake::Never), Some(Awake::Never)]
    );
}

/// Regions keep their places while X4 moves them in the same order; one more in front makes every place anew, once. The
/// ones past the table's end are never left out.
#[test]
fn places_follow_the_walk() {
    let _table = table();
    let worlds: Vec<World> = (0..12).map(|id| World::new(id + 1, &[PLAIN, DAMAGE])).collect();
    let step = |order: core::ops::Range<usize>| -> u64 {
        let before = made();
        begin(false);
        for at in order {
            assert_eq!(look(worlds[at].region.at(), 1.0), None);
        }
        made() - before
    };
    assert_eq!([step(1..12), step(1..12), step(0..12), step(0..12)], [11, 0, 12, 0]);
    begin(true);
    for _ in 0..1024 {
        let _ = look(worlds[0].region.at(), 1.0);
    }
    assert_eq!(look(worlds[1].region.at(), 1.0), Some(Awake::Never));
}

/// The comparison sees a word of the region and a field's times; not the references, not the view cache.
#[test]
fn the_sum_sees_what_a_move_writes() {
    let _table = table();
    let mut w = World::new(6, &[DAMAGE]);
    assert_eq!([w.step(0.0), w.step(0.0)], [None, None]);
    let before = sum();
    w.region.put(component::REFERENCE_COUNT, 77);
    w.region.put(0x100, 77);
    assert_eq!(sum(), before);
    w.turn(0, 0, damage_field::LAST_PASS_TIME, 1.0);
    let times = sum();
    assert_ne!(times, before);
    w.region.put(0x250, 1);
    assert_ne!(sum(), times);
}
