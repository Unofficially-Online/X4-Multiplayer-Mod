//! Answers ahead: the world questions the UI asked in its last moves, asked again by the main thread at one fixed
//! point (`publish`, no UI move running), so that the next UI move finds the answers without touching the world.
//!
//! A question is an export and its arguments (texts by content). It is kept while the UI asks it at least every
//! `KEEP` steps. `publish` runs on the main thread, everything else on the thread inside the UI move; the two never
//! overlap (the hand-over of the UI move orders them), so nothing here takes a lock or allocates.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::mem::{own_copy, own_slice};
use x4::state::CText;
use x4::wall::{Call, STACK_ARGS, run};
use x4::{Address, Cell, os};

use super::layout::{Answer, Arg, Ask, Layout, low, same};
use super::table::FUNCTIONS;

/// Questions kept at most.
const ALL: usize = 1024;
/// Steps a question is kept after it was asked last.
pub(super) const KEEP: u64 = 24;
/// Integer and float arguments (and the presence of texts) of one question.
const WORDS: usize = 8;
/// Texts of one question.
const TEXTS: usize = 3;
/// Bytes of one text with its 0.
const TEXT: usize = 48;
/// Bytes of answers of one step.
const ROOM: usize = 512 * 1024;
/// Longest text copied out of an answer.
const LONG: usize = 4096;
/// Largest list asked ahead.
const LIST: usize = 512;

/// What was asked.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Question {
    /// The export's number.
    number: u32,
    /// Arguments in order (a text: 1, or 0 for NULL).
    words: [u64; WORDS],
    /// The texts in order.
    texts: [[u8; TEXT]; TEXTS],
}

/// A question and its answer.
#[derive(Clone, Copy)]
struct Entry {
    /// The question.
    question: Question,
    /// Its place in `ASKS`.
    ask: u16,
    /// `publish` answered it.
    ready: bool,
    /// The step it was asked last.
    asked: u64,
    /// rax.
    rax: u64,
    /// xmm0's low half.
    xmm0: u64,
    /// The filled struct or list, 0 none.
    filled: usize,
}

/// No question.
const NOTHING: Entry = Entry {
    question: Question { number: 0, words: [0; WORDS], texts: [[0; TEXT]; TEXTS] },
    ask: 0,
    ready: false,
    asked: 0,
    rax: 0,
    xmm0: 0,
    filled: 0,
};
/// The questions.
static ENTRIES: [Cell<Entry>; ALL] = [const { Cell::new(NOTHING) }; ALL];
/// Questions in use.
static USED: AtomicUsize = AtomicUsize::new(0);
/// Places of the search index (a power of two).
const INDEX: usize = 4 * ALL;
/// Question -> place + 1, open addressing, made anew by `publish`.
static FIND: [Cell<u16>; INDEX] = [const { Cell::new(0) }; INDEX];
/// The answers' memory: this step's half and the last one's (a text the UI still holds stays whole one step more).
static MEMORY: AtomicUsize = AtomicUsize::new(0);
/// Bytes used in this step's half.
static FILLED: AtomicUsize = AtomicUsize::new(0);
/// The half in use (0 or 1).
static HALF: AtomicUsize = AtomicUsize::new(0);

/// Questions answered ahead by `publish`, summed.
pub(super) static ASKED: AtomicU64 = AtomicU64::new(0);
/// Time in `publish`.
pub(super) static PUBLISH_NS: AtomicU64 = AtomicU64::new(0);
/// The longest `publish`.
pub(super) static PUBLISH_MAX: AtomicU64 = AtomicU64::new(0);
/// `publish` calls.
pub(super) static PUBLISHED: AtomicU64 = AtomicU64::new(0);
/// Questions not kept: no room, too long a text, too large a list.
pub(super) static REFUSED: AtomicU64 = AtomicU64::new(0);

/// Reserve the answers' memory, before the first call.
pub(super) fn prepare() -> bool {
    if MEMORY.load(Relaxed) == 0 {
        MEMORY.store(os::alloc(2 * ROOM).map_or(0, Address::value), Relaxed);
    }
    MEMORY.load(Relaxed) != 0
}

/// `bytes` bytes of this step's half, zeroed.
fn take(bytes: usize) -> Option<Address> {
    let at = FILLED.load(Relaxed);
    let end = (at + bytes + 15) & !15;
    if end > ROOM {
        return None;
    }
    FILLED.store(end, Relaxed);
    let start = Address::new(MEMORY.load(Relaxed) + HALF.load(Relaxed) * ROOM + at);
    for word in 0..(end - at) / 8 {
        start.offset(8 * word).store_plain(0u64);
    }
    Some(start)
}

/// The text at `from`, None for NULL.
fn text(from: u64) -> Option<&'static [u8]> {
    CText::from_c(from as *const _).bytes()
}

/// X4's text at `from` copied into this step's half: its address there, 0 for NULL.
fn keep_text(from: u64) -> Option<u64> {
    let Some(bytes) = text(from) else { return Some(0) };
    let bytes = &bytes[..bytes.len().min(LONG)];
    let at = take(bytes.len() + 1)?;
    own_copy(at.as_c(), bytes);
    Some(at.value() as u64)
}

/// The texts of `count` structs at `at` copied and pointed at the copies.
fn keep_texts(at: Address, layout: &Layout, count: usize) -> Option<()> {
    for i in 0..count {
        for offset in layout.texts {
            let place = at.offset(i * layout.bytes + offset);
            place.store_plain(keep_text(place.load_plain())?);
        }
    }
    Some(())
}

/// Argument `place` (0 = first) of a call, an integer or a float.
fn argument(call: &Call, place: usize, float: bool) -> u64 {
    match place {
        0..=3 if float => call.floats[place][0],
        0..=3 => call.ints[place],
        _ => call.stack_at().offset(8 * (place - 4)).load_plain(),
    }
}

/// The question a call asks; None when it cannot be repeated.
fn question(ask: &Ask, call: &Call) -> Option<Question> {
    let mut q = Question { number: call.number as u32, ..NOTHING.question };
    let mut texts = 0;
    for (i, arg) in ask.args.iter().enumerate() {
        let place = i + ask.first();
        q.words[i] = match arg {
            Arg::Word(bytes) => low(argument(call, place, false), *bytes),
            Arg::Float(bytes) => low(argument(call, place, true), *bytes),
            Arg::Out(_) | Arg::List(_) => 0,
            Arg::Text => match text(argument(call, place, false)) {
                None => 0,
                Some(bytes) => {
                    let room = q.texts.get_mut(texts)?;
                    texts += 1;
                    room[..TEXT - 1].get_mut(..bytes.len())?.copy_from_slice(bytes);
                    1
                }
            },
        };
    }
    Some(q)
}

/// Where the search for `question` starts.
fn start(question: &Question) -> usize {
    let mut hash = u64::from(question.number);
    let mix = |hash: u64, word: u64| (hash ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    for word in question.words {
        hash = mix(hash, word);
    }
    for text in &question.texts {
        for part in text.chunks_exact(8).take_while(|part| part[0] != 0) {
            hash = mix(hash, part.iter().fold(0, |all, byte| all << 8 | u64::from(*byte)));
        }
    }
    (hash >> 20) as usize % INDEX
}

/// The place of `question`, or the free place of the index where it belongs.
fn find(question: &Question) -> Result<usize, usize> {
    let mut at = start(question);
    loop {
        match FIND[at].get() {
            0 => return Err(at),
            found if ENTRIES[found as usize - 1].get().question == *question => return Ok(found as usize - 1),
            _ => at = (at + 1) % INDEX,
        }
    }
}

/// How a call was met.
pub(super) enum Met {
    /// An answer is ready (its place).
    Ready(usize),
    /// Not asked lately: kept now, answered from the next `publish` on.
    New,
    /// Cannot be asked ahead.
    Never,
}

/// The UI asks in step `tick`: keep the question and look for its answer.
pub(super) fn meet(place: u16, ask: &Ask, call: &Call, tick: u64) -> Met {
    let Some(question) = question(ask, call) else {
        REFUSED.fetch_add(1, Relaxed);
        return Met::Never;
    };
    match find(&question) {
        Ok(at) => {
            let mut entry = ENTRIES[at].get();
            if entry.asked != tick {
                entry.asked = tick;
                ENTRIES[at].set(entry);
            }
            if entry.ready { Met::Ready(at) } else { Met::New }
        }
        Err(free) => {
            let at = USED.load(Relaxed);
            if at == ALL {
                REFUSED.fetch_add(1, Relaxed);
                return Met::Never;
            }
            ENTRIES[at].set(Entry { question, ask: place, asked: tick, ..NOTHING });
            FIND[free].set(at as u16 + 1);
            USED.store(at + 1, Relaxed);
            Met::New
        }
    }
}

/// Ask X4 on the main thread; None when the answer does not fit.
fn answer(ask: &Ask, entry: &mut Entry) -> Option<()> {
    let mut call = Call::default();
    let mut stack = [0u64; STACK_ARGS];
    let mut texts = 0;
    let list = ask.args.iter().position(|arg| matches!(arg, Arg::List(_)));
    let room = list.map_or(0, |i| entry.question.words[i + 1] as usize);
    let each = list.map_or(0, |i| if let Arg::List(layout) = &ask.args[i] { layout.bytes } else { 0 });
    if room > LIST {
        return None;
    }
    let whole = ask.place(ask.args.len()) + room * each;
    entry.filled = if whole == 0 { 0 } else { take(whole)?.value() };
    if ask.first() != 0 {
        call.ints[0] = entry.filled as u64;
    }
    for (i, arg) in ask.args.iter().enumerate() {
        let word = entry.question.words[i];
        let value = match arg {
            Arg::Word(_) | Arg::Float(_) => word,
            Arg::Text if word == 0 => 0,
            Arg::Text => {
                let at = take(TEXT)?;
                own_copy(at.as_c(), &entry.question.texts[texts]);
                texts += 1;
                at.value() as u64
            }
            Arg::List(_) if room == 0 => 0,
            Arg::Out(_) | Arg::List(_) => (entry.filled + ask.place(i)) as u64,
        };
        match i + ask.first() {
            place @ 0..=3 => {
                call.ints[place] = value;
                call.floats[place][0] = value;
            }
            place => *stack.get_mut(place - 4)? = value,
        }
    }
    let target = Address::new(FUNCTIONS[entry.question.number as usize].target.load(Relaxed));
    if !run(&mut call, target, &stack) {
        return None;
    }
    entry.rax = call.rax;
    entry.xmm0 = call.xmm0[0];
    let filled = Address::new(entry.filled);
    match &ask.answer {
        Answer::Word(bytes) => entry.rax = low(call.rax, *bytes),
        Answer::Float(bytes) => entry.xmm0 = low(call.xmm0[0], *bytes),
        Answer::Text => entry.rax = keep_text(call.rax)?,
        Answer::Struct(layout) => keep_texts(filled, layout, 1)?,
    }
    for (i, arg) in ask.args.iter().enumerate() {
        let at = filled.offset(ask.place(i));
        match arg {
            Arg::Out(layout) => keep_texts(at, layout, 1)?,
            Arg::List(layout) => keep_texts(at, layout, (entry.rax as usize).min(room))?,
            _ => {}
        }
    }
    Some(())
}

/// The main thread, no UI move running, the world at rest: forget what is not asked any more, ask the rest again.
pub(super) fn publish(asks: &[Ask], tick: u64) {
    let from = os::now_ns();
    HALF.store(1 - HALF.load(Relaxed), Relaxed);
    FILLED.store(0, Relaxed);
    for place in &FIND {
        if place.get() != 0 {
            place.set(0);
        }
    }
    let mut kept = 0;
    for place in &ENTRIES[..USED.load(Relaxed)] {
        let mut entry = place.get();
        if entry.asked + KEEP < tick {
            continue;
        }
        entry.filled = 0;
        entry.ready = asks.get(entry.ask as usize).is_some_and(|ask| answer(ask, &mut entry).is_some());
        if !entry.ready {
            REFUSED.fetch_add(1, Relaxed);
        }
        if let Err(free) = find(&entry.question) {
            FIND[free].set(kept as u16 + 1);
        }
        ENTRIES[kept].set(entry);
        kept += 1;
    }
    USED.store(kept, Relaxed);
    let spent = os::now_ns() - from;
    ASKED.fetch_add(kept as u64, Relaxed);
    PUBLISHED.fetch_add(1, Relaxed);
    PUBLISH_NS.fetch_add(spent, Relaxed);
    PUBLISH_MAX.fetch_max(spent, Relaxed);
}

/// Hand the answer at `at` to the caller of `call`.
pub(super) fn give(at: usize, ask: &Ask, call: &mut Call) {
    let entry = ENTRIES[at].get();
    call.rax = entry.rax;
    call.xmm0 = [entry.xmm0, 0];
    let copy = |to: u64, place: usize, bytes: usize| {
        if to != 0 && bytes != 0 {
            own_copy(
                Address::new(to as usize).as_c(),
                own_slice(Address::new(entry.filled + place).as_c(), bytes),
            );
        }
    };
    if let Answer::Struct(layout) = &ask.answer {
        copy(call.ints[0], 0, layout.bytes);
        call.rax = call.ints[0];
    }
    for (i, arg) in ask.args.iter().enumerate() {
        match arg {
            Arg::Out(layout) => copy(argument(call, i + ask.first(), false), ask.place(i), layout.bytes),
            Arg::List(layout) => {
                let count = (entry.rax as usize).min(entry.question.words[i + 1] as usize);
                copy(argument(call, i + ask.first(), false), ask.place(i), count * layout.bytes);
            }
            _ => {}
        }
    }
}

/// The texts at `a` and `b` read the same.
fn same_text(a: u64, b: u64) -> bool {
    text(a) == text(b)
}

/// `count` structs at `a` and `b` hold the same values.
fn same_structs(layout: &Layout, a: u64, b: u64, count: usize) -> bool {
    if count == 0 {
        return true;
    }
    if a == 0 || b == 0 {
        return a == b;
    }
    let (a, b) = (Address::new(a as usize), Address::new(b as usize));
    (0..count).all(|i| {
        let (a, b) = (a.offset(i * layout.bytes), b.offset(i * layout.bytes));
        same(layout, own_slice(a.as_c(), layout.bytes), own_slice(b.as_c(), layout.bytes))
            && layout.texts.iter().all(|at| same_text(a.offset(*at).load_plain(), b.offset(*at).load_plain()))
    })
}

/// Verify: X4 answered `call` itself (its registers after the call); whether the answer at `at` says the same.
pub(super) fn agrees(at: usize, ask: &Ask, call: &Call) -> bool {
    let entry = ENTRIES[at].get();
    let filled = entry.filled as u64;
    let result = match &ask.answer {
        Answer::Word(bytes) => entry.rax == low(call.rax, *bytes),
        Answer::Float(bytes) => entry.xmm0 == low(call.xmm0[0], *bytes),
        Answer::Text => same_text(entry.rax, call.rax),
        Answer::Struct(layout) => same_structs(layout, filled, call.ints[0], 1),
    };
    result
        && ask.args.iter().enumerate().all(|(i, arg)| match arg {
            Arg::Out(layout) => {
                same_structs(layout, filled + ask.place(i) as u64, argument(call, i + ask.first(), false), 1)
            }
            Arg::List(layout) => {
                let count = (entry.rax as usize).min(entry.question.words[i + 1] as usize);
                same_structs(
                    layout,
                    filled + ask.place(i) as u64,
                    argument(call, i + ask.first(), false),
                    count,
                )
            }
            _ => true,
        })
}

/// The words the caller's fifth and later arguments hold.
pub(super) fn stack_of(call: &Call) -> [u64; STACK_ARGS] {
    let mut stack = [0u64; STACK_ARGS];
    for (i, word) in stack.iter_mut().enumerate() {
        *word = call.stack_at().offset(8 * i).load_plain();
    }
    stack
}

/// Questions in use now.
pub(super) fn used() -> u64 {
    USED.load(Relaxed) as u64
}

#[cfg(all(test, windows))]
mod tests {
    use core::sync::atomic::Ordering::SeqCst;

    use super::*;
    use crate::perf::pipe_copy::table;

    /// What X4 answers now.
    static WORLD: AtomicU64 = AtomicU64::new(7);

    /// A struct with a text, as X4 returns one through the caller's memory.
    extern "C" fn details(out: *mut u8, id: u64, name: *const core::ffi::c_char) -> *mut u8 {
        let at = Address::new(out as usize);
        at.store_plain(name as usize as u64);
        at.offset(8).store_plain(id + WORLD.load(SeqCst));
        out
    }

    /// The export's layout.
    const ASK: Ask = Ask {
        name: c"details",
        args: &[Arg::Word(8), Arg::Text],
        answer: Answer::Struct(Layout { bytes: 16, texts: &[0], pads: &[] }),
    };

    /// Asked once, answered at the next publish, handed out without the function, forgotten when not asked.
    #[test]
    fn a_question_is_answered_ahead() {
        assert!(prepare());
        let number = table::add_export(details as *const () as usize, 0).expect("room");
        let mut out = [0u64; 2];
        let mut call = Call { number: u64::from(number), ..Call::default() };
        call.ints = [out.as_mut_ptr() as u64, 5, c"shield".as_ptr() as u64, 0];
        assert!(matches!(meet(0, &ASK, &call, 100), Met::New));
        publish(&[ASK], 101);
        let Met::Ready(at) = meet(0, &ASK, &call, 101) else { panic!("not answered") };
        WORLD.store(8, SeqCst);
        give(at, &ASK, &mut call);
        assert_eq!((out[1], call.rax), (12, out.as_ptr() as u64));
        assert_eq!(text(out[0]), Some(&b"shield"[..]));
        assert_ne!(out[0], c"shield".as_ptr() as u64);
        assert!(agrees(at, &ASK, &call));
        out[1] = 13;
        assert!(!agrees(at, &ASK, &call));
        call.ints[1] = 6;
        assert!(matches!(meet(0, &ASK, &call, 101), Met::New));
        publish(&[ASK], 101 + KEEP + 1);
        assert_eq!(used(), 0);
    }
}
