//! Two PCs' scripts are told of an attack, and one of them still holds the dead attacker.
extern crate std;
use std::{boxed::Box, vec::Vec};

use x4::data::component;
use x4::{Address, registry};

use super::told::clean;
use super::words::HANDED;
use super::{DEAD, DEAD_MARK, NOW, ON, SWITCHED, is_gone, is_gone_but, is_nobody, read};
use core::sync::atomic::Ordering::Relaxed;

/// An event's word whose second value is an object X4 was handed.
const SHOT: u32 = 1210;
/// The attack: its second value is the attacker, the fourth a list of the gun and the part that was hit.
const ATTACKED: u32 = 1220;
/// A word none of whose values is made from an object: a script's own signal.
const SIGNAL: u32 = 1176;

/// An object in its three states.
struct Object(Box<[u64; 64]>);

impl Object {
    fn new(id: u64, is_dead: bool, parent: usize) -> Self {
        let made = Self(Box::new([0; 64]));
        made.at().offset(component::RUNTIME_ID.offset).store_plain::<u64>(id);
        made.at().offset(component::PARENT.offset).store_plain::<usize>(parent);
        made.at().offset(component::LIFECYCLE).store_plain::<u8>(if is_dead { DEAD_MARK } else { 0 });
        made
    }

    fn at(&self) -> Address {
        Address::new(self.0.as_ptr() as usize)
    }
}

/// A script's event handler: its vtable and two words, the event's word, then four values.
struct Handler(Box<[u64; 12]>);

impl Handler {
    /// `values`: what each is, and its content.
    fn new(word: u32, values: [(u32, u64); 4]) -> Self {
        let mut words = Box::new([0; 12]);
        words[3] = word.into();
        for (n, (kind, content)) in values.into_iter().enumerate() {
            (words[4 + 2 * n], words[5 + 2 * n]) = (kind.into(), content);
        }
        Self(words)
    }

    fn at(&self) -> Address {
        Address::new(self.0.as_ptr() as usize)
    }

    fn value(&self, n: usize) -> (u32, u64) {
        let at = self.at().offset(0x20 + 0x10 * n);
        (at.load_plain::<u32>(), at.offset(8).load_plain::<u64>())
    }
}

/// The numbers `objects` are found by.
fn finder(objects: &[&Object]) -> impl Fn(u64) -> Address + use<> {
    let known: Vec<Address> = objects.iter().map(|object| object.at()).collect();
    move |id| {
        let is_it = |at: &&Address| at.offset(component::RUNTIME_ID.offset).load_plain::<u64>() == id;
        known.iter().find(is_it).copied().unwrap_or(Address::NULL)
    }
}

/// Whom every PC holds for its scripts is found by them until all let go, also dead and off the world.
#[test]
fn who_is_held_is_not_gone() {
    let id = 0x7a_1234;
    let object = Object::new(id, true, 0);
    assert!(registry::keeps(id, 0));
    let held = is_gone(object.at());
    registry::keeps_no_more(id);
    assert_eq!((held, is_gone(object.at())), (false, true));
}

/// Dead alone is not gone (X4 tells the scripts of a death then), nor is one that has no place yet.
#[test]
fn who_is_gone() {
    let gone = [(false, 0), (false, 7), (true, 7), (true, 0)].map(|(is_dead, parent)| {
        let object = Object::new(1, is_dead, parent);
        is_gone(object.at())
    });
    assert_eq!(gone, [false, false, false, true]);
}

/// A story's actor who died with the ship a script ended speaks later: nobody only once the cue has let go. A count
/// alone is not enough, for X4 holds ships and rocks so, too.
#[test]
fn an_actor_whom_a_cue_holds_is_not_gone() {
    const ACTORS: [usize; 2] = [0x1_4000_1000, 0x1_4000_2000];
    let [person, voice] = ACTORS;
    let gone = [(person, 1), (voice, 1), (person, 0), (voice, 0), (person + 8, 1)].map(|(class, holds)| {
        let object = Object::new(0x7a_5678, true, 0);
        object.at().store_plain::<usize>(class);
        object.at().offset(component::HOLD_COUNT).store_plain::<i32>(holds);
        is_gone_but(object.at(), || ACTORS.map(Address::new))
    });
    assert_eq!(gone, [false, false, true, true, true]);
}

/// An actor whom no cue holds any longer is nobody once dead and off the world, as everybody is. Held or not, who lives or
/// still has a place is found. X4 is not asked for its classes of actors then: here it would end the test.
#[test]
fn an_actor_whom_no_cue_holds_is_gone() {
    let gone = [(true, 0, 0), (false, 0, 1), (false, 7, 1), (true, 7, 1)].map(|(is_dead, parent, holds)| {
        let object = Object::new(0x7a_5678, is_dead, parent);
        object.at().offset(component::HOLD_COUNT).store_plain::<i32>(holds);
        assert_eq!(is_nobody(object.at()), is_gone(object.at()));
        is_gone(object.at())
    });
    assert_eq!(gone, [true, false, false, false]);
}

/// Whoever dies is found in the step of the death and in the next one, by everybody, and then by nobody.
#[test]
fn who_just_died_is_not_gone() {
    SWITCHED.store(ON, Relaxed);
    let object = Object::new(77, true, 0);
    DEAD.died(object.at(), 1, 100, 0);
    let gone = [100, 101, 102, 5000].map(|now| {
        NOW.store(now, Relaxed);
        is_gone(object.at())
    });
    assert_eq!(gone, [false, false, true, true]);
}

/// The PC that holds the dead attacker tells its script what the other PC tells: nobody. Who lives stays, and so does the
/// first value, whose event it is, and a number in a script's own signal.
#[test]
fn an_event_names_nobody_who_is_gone() {
    SWITCHED.store(ON, Relaxed);
    let (dead, alive) = (Object::new(5, true, 0), Object::new(6, false, 9));
    let known = [&dead, &alive];
    let find = finder(&known);
    let told = |word, id| {
        let handler = Handler::new(word, [(0x0a, 5), (0x0a, id), (4, 5), (0x0a, 5)]);
        let silenced = clean(handler.at(), &find);
        assert_eq!([handler.value(0), handler.value(2), handler.value(3)], [(0x0a, 5), (4, 5), (0x0a, 5)]);
        (silenced, handler.value(1))
    };
    assert_eq!(told(SHOT, 5), (1, (0, 0)));
    assert_eq!(told(SHOT, 6), (0, (0x0a, 6)));
    assert_eq!(told(SHOT, 8), (0, (0x0a, 8))); // found by no PC: X4 made no such value
    assert_eq!(told(SIGNAL, 5), (0, (0x0a, 5)));
}

/// The gun of the dead attacker, in the attack's list.
#[test]
fn an_attack_names_no_gun_that_is_gone() {
    SWITCHED.store(ON, Relaxed);
    let (gun, part) = (Object::new(5, true, 0), Object::new(6, false, 9));
    let values = [0x0a, 5, 0x0a, 6, 0x0a, 5u64]; // the third is behind the list's end
    let begin = values.as_ptr() as usize as u64;
    let list = [2, 0, 0, begin, begin + 0x20, begin + 0x20];
    let handler =
        Handler::new(ATTACKED, [(0x0a, 6), (0x0a, 5), (0, 0), (0x56, list.as_ptr() as usize as u64)]);
    let known = [&gun, &part];
    assert_eq!(clean(handler.at(), finder(&known)), 2);
    let at = Address::new(begin as usize);
    assert_eq!(at.load_plain::<[u64; 6]>(), [0, 0, 0x0a, 6, 0x0a, 5]);
    assert_eq!((handler.value(1).0, handler.value(3).0), (0, 0x56));
}

/// The words stand in their order, each once, with a value to look at.
#[test]
fn the_words_are_in_order() {
    assert!(HANDED.is_sorted_by(|a, b| a.0 < b.0));
    assert!(HANDED.iter().all(|(_, values)| (1..32).contains(values)));
    assert_eq!([&b"0"[..], b"1", b"2", b"3", b"", b"x", b"12"].map(read), [0, 1, 2, 3, 0, 0, 0]);
}
