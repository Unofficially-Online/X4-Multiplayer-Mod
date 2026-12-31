//! For a test: which words of X4's scripts are answered unlike on the PCs of a session (X4MP_WORDS=<steps>, off by default).
//! A script every PC runs goes two ways as soon as X4 answers one of its words from what only one PC has: what is laid out
//! near a player, or a copy nobody told (`near_words`). A game shows such a word only when a script happens to ask it at the
//! wrong moment, and then the worlds part: one word a game. So a test asks them all.
//! Every so many steps, between two steps, each PC picks the same things of each kind by their portable keys, others each
//! time, a share of them in the sectors each player's PC works out. Of each it asks X4 every word of its kind that takes no
//! second word, and those that take another thing, with the next one of the same kind (`word_list`). It asks twice: as a
//! script every PC runs gets it, with all that owners have told, and as this PC's own X4 says it. The log has the things
//! (`WORDS_THINGS`) and the words (`WORDS_ROW`), ` WORD:GIVEN` or ` WORD:GIVEN/OWN` with one letter for each thing; `WORD`
//! is above `ANOTHER` where it took one. Two PCs must have the same letters in `GIVEN`. `OWN` stands only where it is
//! another text: unlike there and alike in `GIVEN`, the word is one that others are told. A rig reads two logs
//! (share-audit's word_census.py).
//! Nothing comes of a question: no station makes or offers anything for it, no script is said to have asked, and the next
//! draw is what it was (`answers::both`).
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::class_id;
use x4::{Address, Cell, Component, Row, lockstep, net, os, registry};

use super::pieces::us_since;
use super::word_list::{WITH_ANOTHER, WORDS};
use super::{answers, leave, local, owner_now};
use crate::diagnostics::crash_note::note_aside;

/// See above; a number of steps.
const SWITCH: &CStr = c"X4MP_WORDS";
/// The domain of the numbers that pick the things, "X4LWORDS".
const DOMAIN: u64 = 0x5834_4c57_4f52_4453;
/// The things of a kind are picked by who works them out: everybody, the first player's PC, the second's, another.
const OWNERS: usize = 4;
/// Things of a kind with one of these at most.
const MOST: usize = 24;
/// Added to the number of a word that took another thing.
const ANOTHER: u32 = 0x1000;
/// The rank of a free place.
const FREE: u64 = u64::MAX;
/// Bytes that go into the log at once,
const PAGE: usize = 1 << 13;
/// and bytes the longest piece of a line needs at most: the names of all things of a kind.
const LINE: usize = 100 + OWNERS * MOST * 18;

/// A kind of things.
pub(super) struct Kind {
    /// Its name in the log,
    name: &'static str,
    /// X4's class number,
    class: u32,
    /// and how many are picked for each of `OWNERS`.
    many: usize,
}

/// All of them; the bit of a word in `WORDS` is the place here.
pub(super) const KINDS: [Kind; 8] = [
    Kind { name: "person", class: class_id::proposed::NPC, many: MOST },
    Kind { name: "room", class: class_id::proposed::ROOM, many: 16 },
    Kind { name: "bay", class: 0x28, many: 8 },
    Kind { name: "ship", class: class_id::proposed::SHIP, many: 16 },
    Kind { name: "station", class: class_id::proposed::STATION, many: 4 },
    Kind { name: "module", class: 0x73, many: 8 },
    Kind { name: "zone", class: 0x6d, many: 4 },
    Kind { name: "sector", class: 0x58, many: 2 },
];

/// A thing that is picked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Pick {
    /// Which goes first; `FREE`: nothing is picked.
    pub(super) rank: u64,
    /// Its portable key
    pub(super) key: u64,
    /// and its number here.
    pub(super) runtime: u64,
}

impl Pick {
    /// Nothing.
    pub(super) const NONE: Self = Self { rank: FREE, key: 0, runtime: 0 };
}

/// The things picked now, those of each kind and owner by their rank.
static PICKS: [[[Cell<Pick>; MOST]; OWNERS]; KINDS.len()] =
    [const { [const { [const { Cell::new(Pick::NONE) }; MOST] }; OWNERS] }; KINDS.len()];
/// Every so many steps; 0: never.
static EVERY: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let digits = text.get(..length).unwrap_or(b"");
    let every = str::from_utf8(digits).ok().and_then(|digits| digits.parse().ok());
    EVERY.store(every.unwrap_or(0), Relaxed);
}

/// Step `tick` is over: see above. On the frame thread, where a script's look is answered with what was told: at a step's begin
/// X4's main thread runs, for which every answer is X4's own (MEASURED, words-0503-near: in none of 708 rows was `GIVEN` another
/// text than `OWN`).
pub(super) fn go(tick: u64) {
    let _ = super::requested(); // a session reads its switches when the first one asks
    let every = EVERY.load(Relaxed);
    if every == 0 || !tick.is_multiple_of(every) {
        return;
    }
    let Some(map) = registry::map() else { return };
    let begun = os::performance_counter();
    PICKS.iter().flatten().flatten().for_each(|own| own.set(Pick::NONE));
    registry::each_live(map, |object| pick(object, tick));
    let picked = us_since(begun);
    let mut page = Page { text: [0; PAGE], used: 0 };
    for (at, kind) in KINDS.iter().enumerate() {
        ask(at, kind, tick, &mut page);
    }
    page.line(|row| {
        row.append_text("WORDS_DONE").u64("tick", tick).u64("pick_us", picked).u64("us", us_since(begun));
    });
    page.write();
}

/// `object` may be one of the things of step `tick`.
fn pick(object: Component, tick: u64) {
    let Some(at) = KINDS.iter().position(|kind| object.is_class(kind.class as i32) == Some(true)) else {
        return;
    };
    let runtime = object.runtime_id().unwrap_or(0);
    let Some(key) = leave::key_of(runtime) else { return };
    let owner = owner_now(local::sector_key(Address::of(object).value())) as usize;
    let rank = lockstep::seed(DOMAIN, tick, key, 0, 0, 0);
    put(&PICKS[at][owner.min(OWNERS - 1)][..KINDS[at].many], Pick { rank, key, runtime });
}

/// `next` takes its place in `all`, by its rank; the last one falls out.
pub(super) fn put(all: &[Cell<Pick>], mut next: Pick) {
    for own in all {
        let was = own.get();
        if next.rank < was.rank {
            own.set(next);
            next = was;
        }
    }
}

/// The lines about the things of `kind`, which stands at `at` in `KINDS`.
fn ask(at: usize, kind: &Kind, tick: u64, page: &mut Page) {
    let mut things = [(0, Pick::NONE, Address::NULL); OWNERS * MOST];
    let mut many = 0;
    for (owner, own) in PICKS[at].iter().enumerate() {
        for pick in own.iter().map(Cell::get).filter(|own| own.rank != FREE) {
            if let Some(object) = registry::find(pick.runtime).map(Address::of) {
                things[many] = (owner as u32, pick, object);
                many += 1;
            }
        }
    }
    let things = &things[..many];
    page.line(|row| {
        row.append_text("WORDS_THINGS").u64("tick", tick).text("kind", kind.name).key("owners");
        things.iter().for_each(|own| _ = row.append_uint(own.0));
        row.key("keys");
        things.iter().for_each(|own| _ = row.append_hex_u64(own.1.key).append_text(","));
    });
    let with_another = WITH_ANOTHER.iter().map(|word| word | (ANOTHER << KINDS.len()));
    let words = WORDS.iter().copied().chain(with_another).filter(|word| word >> at & 1 != 0);
    let words = words.map(|word| word >> KINDS.len()).map(|word| (word, answers_of(things, word)));
    let mut words = words.filter(|(_, all)| all.iter().any(|all| all[..many].iter().any(|&own| own != b'.')));
    let mut next = words.next();
    while next.is_some() {
        page.line(|row| {
            row.append_text("WORDS_ROW").u64("tick", tick).text("kind", kind.name);
            while let Some((word, [given, own])) = next.take_if(|_| row.has_room(2 * many + 16)) {
                row.append_text(" ").append_hex(word).append_text(":").append_chars(&given[..many]);
                if given != own {
                    row.append_text("/").append_chars(&own[..many]);
                }
                next = words.next();
            }
        });
    }
}

/// What the `things` answer to `word`, a letter each: to a script every PC runs, and by this PC's own X4. A word above
/// `ANOTHER` is asked about the next thing; about the first one, of the last.
fn answers_of(things: &[(u32, Pick, Address)], word: u32) -> [[u8; OWNERS * MOST]; 2] {
    let mut letters = [[0u8; OWNERS * MOST]; 2];
    for (place, own) in things.iter().enumerate() {
        let next = things[(place + 1) % things.len()].1.runtime;
        let [given, x4s] = answers::both(own.2, word % ANOTHER, (word >= ANOTHER).then_some(next));
        letters[0][place] = letter(given);
        letters[1][place] = letter(x4s);
    }
    letters
}

/// One letter for the answer with the number `answer`: the same for the same answer.
pub(super) fn letter(answer: u64) -> u8 {
    const LETTERS: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    match answer {
        answers::NONE => b'.',
        answers::LONG => b'+',
        _ => LETTERS[(lockstep::mix(answer) % LETTERS.len() as u64) as usize],
    }
}

/// Lines on their way into the log.
struct Page {
    /// Their text
    text: [u8; PAGE],
    /// and its length.
    used: usize,
}

impl Page {
    /// One more line, with what `fill` writes into it.
    fn line(&mut self, fill: impl FnOnce(&mut Row<'_>)) {
        if PAGE - self.used < LINE {
            self.write();
        }
        let mut row = Row::begin(&mut self.text[self.used..]);
        row.append_text("[X4LAN] NATIVE_GATE ");
        fill(&mut row);
        row.append_text("\r\n");
        self.used += usize::try_from(row.end()).unwrap_or(0);
    }

    /// All of them go into the log, by the watch's thread.
    fn write(&mut self) {
        note_aside::write(&self.text[..self.used]);
        self.used = 0;
    }
}
