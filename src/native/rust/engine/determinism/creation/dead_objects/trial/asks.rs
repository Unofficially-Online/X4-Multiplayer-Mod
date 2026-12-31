//! Who asks for somebody who is gone, by name: a property of an object by its keyword, with what the script was answered;
//! an event by its word; every other door by its place in X4. With X4MP_DEAD_OBJECTS=1 the answers are X4's own, for a
//! dead object that somebody holds; with 2 they are what X4 says of nobody. Side by side the two say what a script of
//! X4's would hear otherwise.
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::sync::SrwLock;
use x4::{Address, Cell, Row, image};

use super::super::{doors, is_gone, is_on, map};

/// `Scripts::EvaluateComponentIDProperty(number, key, answers)`: finds the object and asks its property.
const PROPERTY: u32 = 0x00ce_09a0;
/// `Scripts::EvaluateComponentProperty(object, key, answers)`.
const EVALUATE: u32 = 0x00ce_deb0;
/// The first one's own look-up, a door of `doors`.
const PROPERTY_CALL: u32 = 0x00ce_09c0;
/// Their type.
type Property = extern "C" fn(Address, Address, Address) -> usize;
/// The first of the two is ours as a whole: it has no more in it than `property`.
static ENTRY: Fact = Fact::new(PROPERTY, &[0x48, 0x89, 0x5c, 0x24, 0x08], None, 0, SiteKind::Entry, 0);
/// Our patch of it.
static SITE: Site = Site::new();
/// Our jump (kept across sessions).
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// A key's or an answer's content, behind what it is.
const CONTENT: usize = 8;
/// A key that is a keyword.
const KEYWORD: u32 = 0x16;
/// The record of a question: where its answer goes.
const ANSWER: usize = 0x28;

/// How many askers are told apart.
const ROOM: usize = 256;
/// A row's bytes, and the most one asker takes of them.
const ROW: usize = 1024;
/// See `ROW`.
const PIECE: usize = 64;
/// Steps between two looks.
const EVERY: u64 = 600;

/// One asker.
#[derive(Clone, Copy)]
struct Asker {
    /// `p` a property, `e` an event.
    kind: u8,
    /// Its keyword (0: a name of a script's own), or the event's word.
    word: u32,
    /// How often.
    count: u64,
    /// The last one asked for: its class.
    class: u32,
    /// What the last answer was, and its content.
    answer: (u32, u64),
}

/// All askers of a session.
struct Askers {
    /// Those below: scripts run beside the frame's thread.
    lock: SrwLock,
    /// In the order they came.
    all: Cell<[Asker; ROOM]>,
    /// How many.
    used: Cell<usize>,
}

/// This session's.
static ASKERS: Askers = Askers {
    lock: SrwLock::new(),
    all: Cell::new([Asker { kind: 0, word: 0, count: 0, class: 0, answer: (0, 0) }; ROOM]),
    used: Cell::new(0),
};

impl Askers {
    /// Asker `kind` `word` met somebody of `class`.
    fn note(&self, kind: u8, word: u32, class: u32, answer: (u32, u64)) {
        self.lock.with_exclusive(|| {
            let used = self.used.get();
            let known = (0..used).find(|n| (self.all.at(*n).kind, self.all.at(*n).word) == (kind, word));
            let nth = known.unwrap_or(used);
            if nth < ROOM {
                let count = known.map_or(0, |n| self.all.at(n).count) + 1;
                self.all.set_at(nth, Asker { kind, word, count, class, answer });
                self.used.set(used.max(nth + 1));
            }
        });
    }

    /// Asker `nth`.
    fn get(&self, nth: usize) -> Option<Asker> {
        self.lock.with_exclusive(|| (nth < self.used.get()).then(|| self.all.at(nth)))
    }
}

/// X4's question for the property of object `id`, with the asker noted where the object is gone.
extern "C" fn property(id: Address, key: Address, answers: Address) -> usize {
    let Some(evaluate) = image::address(EVALUATE).as_c_fn::<Property>() else { return 0 };
    let object = doors::named(map(), id.value() as u64);
    if object.is_null() || !is_gone(object) {
        return evaluate(object, key, answers);
    }
    let class = image::rva900_of(object.load_plain::<Address>()) as u32;
    let is_word = key.load_plain::<u32>() == KEYWORD;
    let word = if is_word { key.offset(CONTENT).load_plain::<u32>() } else { 0 };
    doors::met(PROPERTY_CALL);
    let done = evaluate(if is_on() { Address::NULL } else { object }, key, answers);
    let place = answers.offset(ANSWER).load_plain::<Address>();
    let answer = if place.is_null() {
        (u32::MAX, 0)
    } else {
        (place.load_plain::<u32>(), place.offset(CONTENT).load_plain::<u64>())
    };
    ASKERS.note(b'p', word, class, answer);
    done
}

/// An event with `word` named somebody who is gone.
pub(super) fn told(word: u32) {
    ASKERS.note(b'e', word, 0, (0, 0));
}

/// A session begins, and `PROPERTY` is ours; false: it is X4's.
pub(super) fn take() -> bool {
    ASKERS.used.set(0);
    if SITE.installed() {
        return true;
    }
    let aim = |code: Code| {
        SITE.aim_entry(&ENTRY, c"dead_objects", Some(code.address()));
        SITE.aimed()
    };
    let stub = STUB.get().or_else(|| Stub::near(&ENTRY, Code::of::<Property>(property), aim));
    STUB.set(stub);
    stub.is_some_and(|stub| aim(stub.code())) && SITE.install()
}

/// X4's again.
pub(super) fn put_back() -> bool {
    !SITE.installed() || SITE.restore()
}

/// Every `EVERY` steps, all askers so far: `p` a property's keyword, `e` an event's word, `d` another door's place; how
/// often; for a property the class of the last one asked for, what the answer was, and its content.
pub(super) fn tell(now: u64, mut write: impl FnMut(&[u8])) {
    if !now.is_multiple_of(EVERY) {
        return;
    }
    let mut nth = 0;
    while ASKERS.get(nth).is_some() {
        tell_row(now, &mut write, |row| {
            while row.has_room(PIECE)
                && let Some(asker) = ASKERS.get(nth)
            {
                nth += 1;
                let is_property = asker.kind == b'p';
                row.append_text(if is_property { " p" } else { " e" }).append_hex_u64(asker.word.into());
                row.append_text("=").append_u64(asker.count);
                if is_property {
                    for word in [asker.class.into(), asker.answer.0.into(), asker.answer.1] {
                        row.append_text(":").append_hex_u64(word);
                    }
                }
            }
        });
    }
    tell_row(now, &mut write, super::ages::fields);
    tell_row(now, &mut write, |row| {
        doors::each_met(|at, times| {
            if row.has_room(PIECE) {
                row.append_text(" d").append_hex_u64(at.into()).append_text("=").append_u64(times);
            }
        });
    });
}

/// One row of what `fill` puts in it.
fn tell_row(now: u64, write: &mut impl FnMut(&[u8]), fill: impl FnOnce(&mut Row<'_>)) {
    let mut out = [0; ROW];
    let mut row = Row::begin(&mut out);
    row.append_text("[X4LAN] NATIVE_GATE DEAD_ASKS ").u64("tick", now);
    fill(&mut row);
    row.append_text("\r\n");
    let length = row.len();
    if length < ROW {
        write(&out[..length]);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::string::String;

    use super::*;

    /// Each asker once, with its count and its last answer; no row in other steps.
    #[test]
    fn askers_are_told_by_name() {
        for n in 0..3 {
            ASKERS.note(b'p', 0x23c, 0x2b7_d738, (1, n));
        }
        ASKERS.note(b'e', 1210, 0, (0, 0));
        let told = |now| {
            let mut rows = String::new();
            tell(now, |row| rows.push_str(core::str::from_utf8(row).expect("text")));
            rows
        };
        assert_eq!(told(EVERY + 1), "");
        let rows = told(EVERY);
        assert!(
            rows.starts_with("[X4LAN] NATIVE_GATE DEAD_ASKS tick=600 p23c=3:2b7d738:1:2 e4ba=1\r\n"),
            "{rows}"
        );
    }
}
