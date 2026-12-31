//! More of the scripts' questions about a ship's radar contacts answered from the look over them (X4MP_V3_CONTACTS:
//! 1 on, unset or 0 off; only beside X4MP_V3_EVENTS). `guard` alone reads one class and one owner. Here:
//!
//! - a list of classes, what the orders that fight and patrol ask for: X4 makes one filter of it, true for an object
//!   that is of any class in the list. A list with anything else in it stays X4's;
//! - a question that names neither a class nor an owner: a ship without one contact has none that counts, whatever else
//!   is asked.
//!
//! Both give X4's own answer, so it does not matter whether every PC of a session has the switch.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row};

use super::add;
use super::guard::{self, ATTRIBUTES, CLASS, VALUE};
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_V3_CONTACTS";
/// The switch before it was read.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Classes in a list that is read.
const MOST: usize = 16;

/// Questions with a list of classes, of them "no" from here; the same for those that name nothing.
static ASKED: [[AtomicU64; 2]; 2] = [const { [const { AtomicU64::new(0) }; 2] }; 2];

/// The switch, read once.
pub(super) fn on() -> bool {
    let mut known = MODE.load(Relaxed);
    if known == UNREAD {
        let mut text = [0u8; 4];
        let used = switches::setting(SWITCH, &mut text) as usize;
        known = u32::from(text.get(..used) == Some(b"1".as_slice()));
        MODE.store(known, Relaxed);
    }
    known == 1
}

/// The classes a question asks for: an object of any of them counts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Classes {
    /// X4's class numbers.
    list: [u32; MOST],
    /// How many there are.
    count: usize,
}

impl Classes {
    /// Whether one of them passes `test`.
    pub(super) fn any(&self, mut test: impl FnMut(usize) -> bool) -> bool {
        self.list.iter().take(self.count).any(|&class| test(class as usize))
    }
}

/// What a question names.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    /// One class, or an owner: the guard's own.
    Plain,
    /// A list of classes.
    List,
    /// Neither a class nor an owner that can be read.
    Nothing,
}

/// The kind of a question about `classes`, with or without an `owner`.
pub(super) fn kind(classes: Option<&Classes>, owner: Option<u64>) -> Kind {
    match (classes, owner) {
        (Some(classes), _) if classes.count > 1 => Kind::List,
        (None, None) => Kind::Nothing,
        _ => Kind::Plain,
    }
}

/// A question of `kind` was looked at; `no`: answered here.
pub(super) fn counted(kind: Kind, no: bool) {
    let numbers = match kind {
        Kind::Plain => return,
        Kind::List => &ASKED[0],
        Kind::Nothing => &ASKED[1],
    };
    add(&numbers[0], 1);
    add(&numbers[1], u64::from(no));
}

/// The classes in a value that is worked out: one class, or with `lists` a list of nothing but classes.
fn classes_in((kind, payload): (u32, u64), lists: bool) -> Option<Classes> {
    let mut classes = Classes { list: [0; MOST], count: 1 };
    if kind == CLASS {
        classes.list[0] = payload as u32;
        return Some(classes);
    }
    if kind != ATTRIBUTES || !lists {
        return None;
    }
    let (first, count) = guard::list(payload)?;
    if count == 0 || count > MOST {
        return None;
    }
    for (i, place) in classes.list.iter_mut().take(count).enumerate() {
        let (kind, class) = guard::value(first.offset(i * VALUE));
        if kind != CLASS {
            return None;
        }
        *place = class as u32;
    }
    classes.count = count;
    Some(classes)
}

/// The classes that the attribute at `at` names in the script's `context`; None: nothing that can be read here.
pub(super) fn classes(at: Address, context: usize) -> Option<Classes> {
    guard::worked_out(at, context, |value| classes_in(value, on()))
}

/// The row's part, only with the switch on: lists asked and answered "no", questions without a name the same.
pub(super) fn fields(row: &mut Row<'_>) {
    if !on() {
        return;
    }
    row.u64("v3ev_contacts", ASKED[0][0].load(Relaxed));
    for number in [&ASKED[0][1], &ASKED[1][0], &ASKED[1][1]] {
        row.append_text("/").append_u64(number.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A counted payload that holds `values`: its own words, then the list's first and end.
    fn payload(values: &[[u64; 2]]) -> [u64; 5] {
        let first = values.as_ptr() as u64;
        [1, 0, 0, first, first + (VALUE * values.len()) as u64]
    }

    /// The classes of a list of `values`.
    fn of(values: &[[u64; 2]], lists: bool) -> Option<Classes> {
        let payload = payload(values);
        classes_in((ATTRIBUTES, payload.as_ptr() as u64), lists)
    }

    /// One class with the switch off as on; a list only with it on.
    #[test]
    fn one_class_or_a_list_of_them() {
        let class = |number: u64| [u64::from(CLASS), number];
        for lists in [false, true] {
            let one = classes_in((CLASS, 0x41), lists).unwrap();
            assert!(one.any(|class| class == 0x41) && !one.any(|class| class == 0x42));
            assert_eq!((kind(Some(&one), None), kind(Some(&one), Some(7))), (Kind::Plain, Kind::Plain));
        }
        let ships = [class(0x66), class(0x67), class(0x68)];
        assert_eq!(of(&ships, false), None);
        let named = of(&ships, true).unwrap();
        let mut seen = 0;
        assert!(!named.any(|class| {
            seen += class;
            false
        }));
        assert_eq!((seen, kind(Some(&named), None)), (0x66 + 0x67 + 0x68, Kind::List));
        assert!(named.any(|class| class == 0x68) && !named.any(|class| class == 0));
    }

    /// Anything else stays X4's: no class at all, a value that is none, an empty list, one that is too long.
    #[test]
    fn a_list_with_anything_else_is_left() {
        let class = [u64::from(CLASS), 0x41];
        assert_eq!(classes_in((1, 0x41), true), None);
        assert_eq!(classes_in((ATTRIBUTES, 0), true), None);
        assert_eq!(of(&[], true), None);
        assert_eq!(of(&[class, [1, 0x41]], true), None);
        assert_eq!(of(&[class; MOST + 1], true), None);
        assert!(of(&[class; MOST], true).is_some());
    }

    /// A question without a class and an owner is of its own kind.
    #[test]
    fn a_question_may_name_nothing() {
        assert_eq!((kind(None, None), kind(None, Some(1))), (Kind::Nothing, Kind::Plain));
    }
}
