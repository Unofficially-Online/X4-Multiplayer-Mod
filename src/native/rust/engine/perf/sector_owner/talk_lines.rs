//! What a pilot adds to a talk that goes on. A player tells the pilot of a freighter to let its cargo go, and the pilot's answer
//! is one line more in that talk (X4's script lib.respond.inspected, the only ship script that adds one).
//! READING: in an owned sector that script runs on the owner's PC alone. There alone X4's manager of talks had a line more to
//! say: the talk went on there while it waited for its player on the others, and a player who talks to a pilot in another PC's
//! sector heard no answer.
//!
//! So the owner tells the line, beside the talk itself (`talks`) and what is said without one (`spoken`). In the step of the
//! record X4 adds it to the talk on every PC, the owner's too, if that talk still goes on; else on none.
//!
//! THE TALK WAITS FOR THE ANSWER (`wait`). X4 ends a talk half a second after its player's word when nobody says anything
//! more. By X4 the pilot's script answers in the next frame; told, the answer comes some steps later. MEASURED
//! (test-drop-0519): the word done in step 3,919, the answer told in 3,920, and on both PCs the talk was over when it came, so
//! nobody ever heard it. So a talk with somebody in a sector one PC works out has `WAITS` seconds more, on every PC, each time
//! X4 sets that end. Whoever answers is heard at once; a talk in which nobody says anything more ends that much later.
//!
//! `sown_tl_done`, `_over`, `_waits` and `_sum` are the same on every PC, and `_done` above 0 says that this stands; `_over`,
//! an answer nobody heard, has the goal 0. `sown_tl_told`, `_left` and `_alone` are each PC's own; `_alone`, a line that could
//! not be told and is on this PC alone, has the goal 0.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{conversation_manager, memory, speak_line};
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::commands::{Runs, runs};
use super::events::count;
use super::spoken::{LINES, WORDS, has_moments, read_line, write_line};
use super::talks::{Speaker, named, who};
use super::values::Reader;
use super::wanted::x4s;
use super::{Decides, decides, local, news};

/// X4 adds lines to a talk: the talk, who speaks (`Speaker`), the list of the lines, which it takes for itself, a text and two
/// more things that go with them (none: null), a mark, and whether each line is to be one by itself.
pub(super) type AddFn = extern "C" fn(Address, Address, Address, Address, Address, Address, u8, u8);
/// X4's manager of talks looks whether there is more to say.
pub(super) type MoreFn = extern "C" fn(Address);
/// X4 gives a piece of its memory back.
type FreeFn = extern "C" fn(usize);
/// X4 looks for a piece of its memory: how large, and four of its own.
type AllocateFn = extern "C" fn(usize, u64, u64, u64, u32) -> Address;

/// See `AddFn`: X4's action add_npc_line calls it.
pub(super) const ADD: u32 = 0x117_6d40;
/// See `MoreFn`: the same action does so behind it.
pub(super) const MORE: u32 = 0x117_87b0;
/// See `FreeFn`.
const FREE: u32 = 0x14b_7100;
/// In X4's manager: who speaks in the talk that goes on (`Speaker`).
const WHO: usize = 0x38;
/// When the talk ends that waits for somebody to say something, in X4's seconds.
pub(super) const ENDS: usize = 0x1b0;
/// The player broke it off: nobody answers any more (X4 reads and writes it as one byte).
pub(super) const IS_BROKEN_OFF: usize = 0x1a9;
/// The state in which it does.
pub(super) const QUIET: u32 = 2;
/// So many seconds more has one with somebody in an owned sector. A record takes 7 to 18 steps, MEASURED, and up to 35 in a
/// busy line: over a second at 25 steps a second.
pub(super) const WAITS: f64 = 1.5;
/// Its states in which X4 adds a line.
const GOES_ON: core::ops::RangeInclusive<u32> = 2..=4;
/// The first word of such news, where that for a script has its `news::Ear`.
pub(super) const CODE: u32 = 20;
/// The random word's domain of `SUM`, "X4LTLINE".
const DOMAIN: u64 = 0x5834_4c54_4c49_4e45;

/// Added lines this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// those of a script that only ends here, whose owner tells them,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and those that could not be told and are on this PC alone.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Told lines that X4 added,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and those whose talk was over: the same on every PC.
static OVER: AtomicU64 = AtomicU64::new(0);
/// Times such a talk got its seconds: the same on every PC, too.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// The end it has since the last time.
static HELD: Cell<f64> = Cell::new(0.0);
/// Made of both: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Nothing was added by the action that runs, so there is not more to say.
static IS_NONE: AtomicBool = AtomicBool::new(false);

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &LEFT, &ALONE, &DONE, &OVER, &WAITED, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
    HELD.set(0.0);
    IS_NONE.store(false, Relaxed);
}

/// X4's action of a script adds lines to the talk that goes on.
pub(super) extern "C" fn on_add(
    talk: Address,
    speaker: Address,
    lines: Address,
    text: Address,
    second: Address,
    third: Address,
    mark: u8,
    splits: u8,
) {
    let own = || x4s::<AddFn>(ADD)(talk, speaker, lines, text, second, third, mark, splits);
    match runs() {
        Runs::Everyone => return own(),
        Runs::Elsewhere => count(&LEFT),
        Runs::Here => {
            let is_plain = [text, second, third].iter().all(|own| own.is_null());
            if !is_plain || !is_told(Speaker::of(speaker), lines, [mark, splits]) {
                count(&ALONE);
                return own();
            }
            count(&TOLD);
        }
    }
    IS_NONE.store(true, Relaxed);
    let [begin, end] = lines.load_plain::<[usize; 2]>();
    // X4 takes the list for itself. One with moments, or a long one, is never told: only of a script that ends it is left.
    if begin != 0 && (end - begin) / speak_line::SIZE as usize <= LINES {
        lines.store_plain::<[usize; 3]>([0; 3]);
        x4s::<FreeFn>(FREE)(begin);
    }
}

/// The same action has the manager look whether there is more to say.
pub(super) extern "C" fn on_more(manager: Address) {
    if !IS_NONE.swap(false, Relaxed) {
        x4s::<MoreFn>(MORE)(manager);
    }
}

/// X4's manager of talks.
fn manager() -> Address {
    image::load_global(&conversation_manager::global::INSTANCE)
}

/// Every PC after a step: a talk with somebody in a sector one PC works out waits for what comes from there.
pub(super) fn wait() {
    let manager = manager();
    if manager.is_null() {
        return;
    }
    let held = HELD.get();
    if let Some(later) = longer(manager, held, || is_apart(Speaker::of(manager.offset(WHO)))) {
        HELD.set(later);
        count(&WAITED);
    }
}

/// The talk of `manager` ends later when `is_apart` and X4 has set its end since it got the end `held`; not when its player has
/// broken it off. The end it has now.
pub(super) fn longer(manager: Address, held: f64, is_apart: impl FnOnce() -> bool) -> Option<f64> {
    let is_quiet = manager.offset(conversation_manager::STATE).load_plain::<u32>() == QUIET;
    let is_broken_off = manager.offset(IS_BROKEN_OFF).load_plain::<u8>() != 0;
    let ends = manager.offset(ENDS).load_plain::<f64>();
    if !is_quiet || is_broken_off || ends.to_bits() == held.to_bits() || !is_apart() {
        return None;
    }
    let later = ends + WAITS;
    manager.offset(ENDS).store_plain::<f64>(later);
    Some(later)
}

/// Who speaks is in a sector that is not worked out by every PC.
fn is_apart(speaker: Speaker) -> bool {
    let object = match speaker.object {
        0 => registry::find(speaker.aboard).map_or(0, |ship| Address::of(ship).value()),
        own => own,
    };
    object != 0 && decides(local::sector_key(object)) != Decides::Everyone
}

/// The lines of the list at `lines` are on their way to every PC. Only those of who speaks in the talk already.
fn is_told(speaker: Speaker, lines: Address, marks: [u8; 2]) -> bool {
    let [begin, end] = lines.load_plain::<[usize; 2]>();
    let many = (end - begin) / speak_line::SIZE as usize;
    let line = |i: usize| Address::new(begin + i * speak_line::SIZE as usize);
    if speaker != Speaker::of(manager().offset(WHO))
        || !(1..=LINES).contains(&many)
        || (0..many).any(|i| has_moments(line(i)))
    {
        return false;
    }
    let Some((key, member)) = named(speaker) else { return false };
    news::send(|out| {
        out.word(CODE);
        out.long(key);
        out.long(member);
        out.word(u32::from_le_bytes([marks[0], marks[1], many as u8, 0]));
        (0..many).for_each(|i| write_line(out, &line(i).load_plain::<[u32; WORDS]>()));
    })
}

/// Every PC: what `from` tells is added to the talk of who speaks. None: it is not whole.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (key, member) = (from.long()?, from.long()?);
    let [mark, splits, many, _] = from.word()?.to_le_bytes();
    let many = usize::from(many);
    let mut lines = [[0u32; WORDS]; LINES];
    for line in lines.get_mut(..many).filter(|all| !all.is_empty())? {
        *line = read_line(&mut from)?;
    }
    let first = u64::from(lines[0][0]) << 32 | u64::from(lines[0][1]);
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, member, first, many as u64);
    SUM.store(sum, Relaxed);
    let manager = manager();
    let talk = manager.offset(conversation_manager::CURRENT).load_plain::<Address>();
    let goes_on = GOES_ON.contains(&manager.offset(conversation_manager::STATE).load_plain::<u32>());
    if !goes_on || talk.is_null() || who(key, member) != Some(Speaker::of(manager.offset(WHO))) {
        return Some(&OVER);
    }
    let size = many * speak_line::SIZE as usize;
    let own = memory::function::ALLOCATE.as_c_fn::<AllocateFn>()(size, 0, 0, 0, 16);
    lines[..many].iter().enumerate().for_each(|(i, line)| {
        own.offset(i * speak_line::SIZE as usize).store_plain::<[u32; WORDS]>(*line);
    });
    let end = own.value() + size;
    let mut list = [own.value(), end, end];
    x4s::<AddFn>(ADD)(
        talk,
        manager.offset(WHO),
        Address::new(list.as_mut_ptr().expose_provenance()),
        Address::NULL,
        Address::NULL,
        Address::NULL,
        mark,
        splits,
    );
    x4s::<MoreFn>(MORE)(manager);
    Some(&DONE)
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_tl_told", &TOLD),
        ("sown_tl_left", &LEFT),
        ("sown_tl_alone", &ALONE),
        ("sown_tl_done", &DONE),
        ("sown_tl_over", &OVER),
        ("sown_tl_waits", &WAITED),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_tl_sum", SUM.load(Relaxed));
}
