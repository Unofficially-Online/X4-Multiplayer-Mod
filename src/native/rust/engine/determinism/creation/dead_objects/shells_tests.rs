//! What is counted of the dead, and how long they are held and found.
extern crate std;
use std::{boxed::Box, string::String, vec, vec::Vec};

use x4::Address;
use x4::data::component;

use super::DEAD_MARK;
use super::shells::Shells;

/// The class of who dies here.
const CLASS: u64 = 0x2b7_d738;

/// X4's last release: here the number is gone.
extern "C" fn last(counted: Address) -> usize {
    Address::new(counted.value() - 0x38).offset(component::RUNTIME_ID.offset).store_plain::<u64>(0);
    0
}

/// The virtual functions of a count.
static COUNTED: [extern "C" fn(Address) -> usize; 1] = [last];

/// A dead object that its parent alone holds, with its own memory for children.
struct Object {
    words: Box<[u64; 64]>,
    lists: Box<[usize; 5]>,
    list: Box<[usize; 4]>,
    children: Vec<usize>,
}

impl Object {
    fn new(id: u64) -> Self {
        let object = Self {
            words: Box::new([0; 64]),
            lists: Box::new([0; 5]),
            list: Box::new([0; 4]),
            children: vec![],
        };
        let at = object.at();
        at.offset(component::RUNTIME_ID.offset).store_plain::<u64>(id);
        at.offset(0x38).store_plain::<usize>(COUNTED.as_ptr() as usize);
        at.offset(component::REFERENCE_COUNT).store_plain::<[i32; 2]>([1, 2]);
        at.offset(component::LIFECYCLE).store_plain::<u8>(DEAD_MARK);
        object
    }

    fn at(&self) -> Address {
        Address::new(self.words.as_ptr() as usize)
    }

    /// `child` hangs below it, behind an empty place.
    fn adopt(&mut self, child: &Self) {
        self.children.extend([0, child.at().value()]);
        let begin = self.children.as_ptr() as usize;
        (self.list[0], self.list[1]) = (begin, begin + self.children.len() * 8);
        (self.lists[1], self.lists[2]) = (self.list.as_ptr() as usize, self.list.as_ptr() as usize + 0x20);
        self.at().offset(component::CHILDREN).store_plain::<usize>(self.lists.as_ptr() as usize);
    }

    /// X4 takes it off its parent.
    fn take_off(&self) {
        let count = self.at().offset(component::REFERENCE_COUNT);
        let [holds, _] = count.load_plain::<[i32; 2]>();
        count.store_plain::<[i32; 2]>([holds - 1, if holds == 1 { 3 } else { 2 }]);
        if holds == 1 {
            last(self.at().offset(0x38));
        }
    }

    fn is_held(&self) -> bool {
        self.at().offset(component::RUNTIME_ID.offset).load_plain::<u64>() != 0
    }
}

/// These words of the row, as they stand there.
fn words<const N: usize>(shells: &Shells, names: [&str; N]) -> [String; N] {
    let mut out = [0u8; 512];
    let mut row = x4::Row::begin(&mut out);
    shells.fields(&mut row);
    let text = String::from_utf8(out.to_vec()).expect("text");
    names.map(|name| {
        let word = text.split(' ').find(|word| word.split('=').next() == Some(name)).expect(name);
        word.split('=').nth(1).expect(name).trim_end_matches('\0').into()
    })
}

/// A ship and its turret are held for 50 steps, or to the session's end, and with 0 not at all.
#[test]
fn a_test_holds_the_dead() {
    static ALL: [Shells; 3] = [const { Shells::new() }; 3];
    for (shells, held) in ALL.iter().zip([50, 50, 0]) {
        let [mut ship, turret] = [9, 8].map(Object::new);
        ship.adopt(&turret);
        shells.died(ship.at(), CLASS, 10, held);
        turret.take_off();
        ship.take_off();
        shells.let_go(59, held);
        assert_eq!([&ship, &turret].map(Object::is_held), [held != 0; 2]);
        if core::ptr::eq(shells, &ALL[1]) {
            shells.let_all_go();
            shells.let_all_go();
        } else {
            shells.let_go(60, held);
        }
        assert_eq!([&ship, &turret].map(Object::is_held), [false; 2]);
        assert_eq!(words(shells, ["dead", "dead_missed"]), ["1", "0"]);
    }
}

/// The three sums say what was unlike: the order of two deaths in one step, the step of one, or who died.
#[test]
fn the_sums_tell_order_step_and_thing_apart() {
    static ALL: [Shells; 5] = [const { Shells::new() }; 5];
    let deaths = [[(1, 7), (2, 7)], [(1, 7), (2, 7)], [(2, 7), (1, 7)], [(1, 7), (2, 8)], [(1, 7), (3, 7)]];
    let sums = [0, 1, 2, 3, 4].map(|nth| {
        for (id, step) in deaths[nth] {
            ALL[nth].died(Object::new(id).at(), CLASS, step, 0);
        }
        words(&ALL[nth], ["dead_sum", "dead_set", "dead_ids"])
    });
    let unlike = |nth: usize| [0, 1, 2].map(|sum| sums[0][sum] != sums[nth][sum]);
    assert_eq!(unlike(1), [false; 3]);
    assert_eq!(unlike(2), [true, false, false]);
    assert_eq!(unlike(3), [true, true, false]);
    assert_eq!(unlike(4), [true; 3]);
}

/// The rows: each death once, in its order, from the step after it on; no row where nobody died.
#[test]
fn a_test_is_told_who_died() {
    static SHELLS: Shells = Shells::new();
    for id in 1..=20 {
        SHELLS.died(Object::new(id).at(), CLASS, if id < 19 { 10 } else { 11 }, 0);
    }
    let told = |now| {
        let mut rows = String::new();
        SHELLS.tell(now, |row| rows.push_str(core::str::from_utf8(row).expect("text")));
        rows
    };
    assert_eq!(told(10), "");
    let rows = told(11);
    assert_eq!((rows.lines().count(), rows.matches(" 10:").count()), (2, 18));
    assert!(rows.starts_with("[X4LAN] NATIVE_GATE DEAD_ROW tick=11 10:1:2b7d738 10:2:"), "{rows}");
    let last = told(12);
    assert_eq!((last.lines().count(), last.matches(" 11:").count()), (1, 2));
    assert_eq!(told(13), "");
}

/// A ship that died in step 10, and its turret, are fresh for two steps: 10 and 11. Somebody else is not.
#[test]
fn the_dead_are_fresh_for_some_steps() {
    static SHELLS: Shells = Shells::new();
    let [mut ship, turret] = [9, 8].map(Object::new);
    ship.adopt(&turret);
    SHELLS.died(Object::new(5).at(), CLASS, 9, 0);
    SHELLS.died(ship.at(), CLASS, 10, 2);
    let fresh = |now| [9, 8, 5, 7].map(|id| SHELLS.is_fresh(id, now, 2));
    assert_eq!(fresh(10), [true, true, true, false]);
    assert_eq!(fresh(11), [true, true, false, false]);
    assert_eq!(fresh(12), [false; 4]);
    let mut of = Vec::new();
    SHELLS.each_of(10, |id, is_part| of.push((id, is_part)));
    assert_eq!(of, [(8, true), (9, false)]);
    SHELLS.none_is_fresh(); // somebody joins
    SHELLS.died(Object::new(7).at(), CLASS, 10, 0);
    assert_eq!(fresh(10), [false, false, false, true]);
    SHELLS.let_all_go();
}
