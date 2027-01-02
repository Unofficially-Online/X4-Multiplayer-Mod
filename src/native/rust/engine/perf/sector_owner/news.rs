//! What happens in a sector one PC works out, and the script of a ship or a station elsewhere waits for: a wing man
//! outside hears that his leader inside is shot at. X4 raises it on the owner's PC alone, so there X4 does not hand it
//! over; the owner writes it down and tells it (`records`), and in the record's step every PC that runs the script, the
//! owner too, hands it over. X4 lets such a script hear in two places: its call stack, for what it always watches, and
//! the script itself, for what it waits for now. How mission scripts hear is `events`.
//! The other way, a script of an owned sector hears what happens outside, but only on its owner's PC. On the others it
//! stands still and hears nothing at all: X4 would run what it does then as the work of a script all PCs run. (MEASURED,
//! s61-new, step 997: a yard outside had built a miner for a station inside; the station's manager claimed it and told so
//! on its owner's PC, and on the other PC too, where the ship got an order more.)
//! In the step of a record X4's functions run as they are, on every PC alike. A script of an owned sector that hears of
//! that, or of news out of another owner's sector, still does its sector's work: what it does is told as ever. (Before, it
//! passed for a script all PCs run. MEASURED, three games: up to seven commands of such scripts came on one PC alone.)
//! How near a player is to a thing in a sector with an owner is that owner's to tell, in a record's step too, for each PC
//! has it from its own views (`events::nearness`).
//! In a sector that is handed over nobody hears anything, on its owner's PC neither, from the step in which its people are told
//! for the last time until it opens: what a script did then no turn would tell, and all of them begin anew behind it.
//! What a script outside reads of an object inside is only counted here: it sees what its PC has.
//! What a ship tells its player goes the same way (`player_news`).
//! Goal: a ship outside behaves the same on every PC, whatever goes on in a sector one of them works out.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{ai_call_stack_context, ai_script_context, script_event_handler};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry};

use super::events::{self, FIRST, Kinds, VALUES, count};
use super::records::{self, Numbers};
use super::values::{Maker, Reader, VALUE, Writer};
use super::{
    Decides, afoot, answers, asked, asks, attention, budgets, builders, clicks, come_near, crossed, decides,
    failed, first_answers, hangs, happened, hulls, jams, kinds, learned, leave, less, listed, local, menus_told, persons,
    pilot, player_news, props, questions, rooms_ready, scans, shared_tables, spoken, struck, takers,
    talk_lines, talks, travel, truths, wing_notes,
};
use crate::determinism::scripts::interrupt;
use crate::determinism::scripts::md::{script_rng, script_rng_hooks};

/// Words of one piece of news at most: an event's four values are objects and numbers, seldom a short list.
pub(super) const WORDS: usize = 256;
/// Words one record holds.
pub(super) const EACH: usize = 16;
/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// More scripts than X4 ever ran: a list this long does not end.
const SCRIPTS_MAX: usize = 1 << 18;

/// Where a script hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ear {
    /// Its call stack: what the script always watches.
    Stack = 1,
    /// Itself: what it waits for now.
    Script = 2,
}

/// What becomes of an event a script was to hear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fate {
    /// X4 hands it over: every PC that runs the script does.
    X4s,
    /// This PC tells it.
    Told,
    /// Its owner tells it.
    Dropped,
    /// The script stands still here: nobody lets it hear.
    Deaf,
}

/// The fate of an event out of a sector `raised` works out, for a script `hears` runs. A death (`is_death`) happens on
/// every PC in the same step, and needs no telling.
pub(super) fn fate(raised: Decides, hears: Decides, is_death: bool) -> Fate {
    match (raised, hears) {
        (Decides::Here, Decides::Elsewhere) if !is_death => Fate::Told,
        (_, Decides::Elsewhere) => Fate::Deaf,
        (Decides::Everyone, _) | (Decides::Here, Decides::Here) => Fate::X4s,
        (Decides::Here, _) => Fate::Told,
        (Decides::Elsewhere, _) => Fate::Dropped,
    }
}

/// The parts of one PC's news that are here.
struct Heard {
    /// Its words.
    room: [Cell<u32>; WORDS],
    /// How many.
    count: Cell<usize>,
}

/// By slot,
static HEARD: [Heard; 9] =
    [const { Heard { room: [const { Cell::new(0) }; WORDS], count: Cell::new(0) } }; 9];
/// and of news that came in front of all that waited: its parts may come between those of another.
static HEARD_FIRST: [Heard; 9] =
    [const { Heard { room: [const { Cell::new(0) }; WORDS], count: Cell::new(0) } }; 9];
/// What is written now, on the frame thread.
static WRITTEN: [Cell<u32>; WORDS] = [const { Cell::new(0) }; WORDS];
/// Whose script read last, a ship or a station, the step, and whether that is one outside. Not by the script's own place in
/// memory: X4 may give the place of one that ended to the next in the same step, on some PCs only, and an owner's script
/// then passes for one all PCs run, or one all PCs run for the owner's. MEASURED in q66-first, steps 1,616 and 2,039: on one
/// PC alone a pilot's script counted as one from outside while it asked for its own ship.
static READER: Cell<(usize, u64, bool)> = Cell::new((0, 0, false));

/// Events and news for a script of a sector this PC hands over, which nobody lets it hear any more: each PC's own.
static HANDED: AtomicU64 = AtomicU64::new(0);
/// News this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Events of another PC's sector: its owner tells them.
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// Events of what this PC does after a sector's owner, in the step of a record (`leave::as_owner`): the owner tells them.
/// Its number for the step is that of the owner's `TOLD`.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Events for a script of another PC's sector, which stands still here.
static DEAF: AtomicU64 = AtomicU64::new(0);
/// Of those, the ones X4 raised in the step of a record, on every PC.
static DEAF_IN_STEP: AtomicU64 = AtomicU64::new(0);
/// Such events, and news, that a script of this PC's own sectors heard: its owner's work, in the step of a record.
static WORKED: AtomicU64 = AtomicU64::new(0);
/// Such events that a script all PCs run heard while the record's own things had numbers of its teller's list.
static SHARED: AtomicU64 = AtomicU64::new(0);
/// Events X4 raised while an owner's state was written into this PC's world (`local::written`): no script hears them.
static QUIET: AtomicU64 = AtomicU64::new(0);
/// Deaths handed over at once: every PC lets them go in the same step.
static DEATHS: AtomicU64 = AtomicU64::new(0);
/// Events about a thing only the owner has: nobody outside hears of them, on no PC.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Too long, no room among the records, or a script without a name: nobody hears of them, on no PC.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Events asked for on another thread, which X4 hands over.
static OTHER_THREAD: AtomicU64 = AtomicU64::new(0);
/// News handed over here.
static DONE: AtomicU64 = AtomicU64::new(0);
/// News for a script another PC runs.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// Their script was gone.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Words that were no news. More than 0 is a fault of ours.
static BROKEN: AtomicU64 = AtomicU64::new(0);
/// Made of every script all PCs run that heard, with its step: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Kinds of news there are (its second word), with one place for all above.
const CODES: usize = 26;
/// How much of each kind this PC told: the pieces of news and their parts.
static TOLD_OF: [(AtomicU64, AtomicU64); CODES] = [const { (AtomicU64::new(0), AtomicU64::new(0)) }; CODES];
/// Keywords told.
static KEYWORDS: Kinds = Kinds::new();
/// Types of values that could not be sent.
static REFUSED: Kinds = Kinds::new();
/// Times a script outside read an object inside.
static READS: AtomicU64 = AtomicU64::new(0);
/// The properties it asked for.
static READ_PROPERTIES: Kinds = Kinds::new();
/// Times a script outside searched and found something inside.
static SEARCHES: AtomicU64 = AtomicU64::new(0);
/// Times a script outside asked how far something outside is from another thing, inside or not.
static FAR_ENDS: AtomicU64 = AtomicU64::new(0);
/// X4's properties that ask for a distance: `bboxdistanceto`, `distance`, `distanceto`, `gatedistance`, `safetydistance`.
const DISTANCES: [u32; 5] = [0x53, 0x130, 0x131, 0x19c, 0x47d];

/// Another session begins.
pub(super) fn forget() {
    HEARD.iter().chain(&HEARD_FIRST).for_each(|heard| heard.count.set(0));
}

/// Where `ear` of the script `context` is; None: it has none now.
fn ear_of(context: Address, ear: Ear) -> Option<Address> {
    if ear == Ear::Script {
        return Some(context);
    }
    let stack = context.offset(ai_script_context::proposed::CALL_STACK).read::<Address>()?;
    is_stack_of(stack, context).then_some(stack)
}

/// `stack` is the call stack of the script `context`.
fn is_stack_of(stack: Address, context: Address) -> bool {
    stack.read::<usize>() == Some(image::address(ai_call_stack_context::global::VTABLE.rva).value())
        && stack.offset(ai_call_stack_context::OWNER).read::<Address>() == Some(context)
}

/// The script that hears at `handler`.
fn script_at(handler: Address, ear: Ear) -> Option<Address> {
    let context = match ear {
        Ear::Stack => handler.offset(ai_call_stack_context::OWNER).read::<Address>(),
        Ear::Script => Some(handler),
    };
    context.filter(|context| !context.is_null())
}

/// The sector of a script that `hears` is one this PC hands over, and its people are told: the script hears nothing.
fn is_handed(hears: (Decides, u64)) -> bool {
    let is = hears.0 == Decides::Here && travel::has_told_people(hears.1);
    HANDED.fetch_add(is.into(), Relaxed);
    is
}

/// X4 is about to let a ship's or a station's script hear, at `handler`, the event written there: `hears` does it. None: X4
/// must not.
pub(crate) fn hear<T>(handler: Address, ear: Ear, hears: impl FnOnce() -> T) -> Option<T> {
    let whose = || script_at(handler, ear).map_or(Decides::Everyone, |own| events::of_script(own.value()).0);
    if builders::is_silent(whose) {
        return None;
    }
    if events::looks() && leave::is_everybodys() {
        return in_step(handler, ear, hears);
    }
    (!hold(handler, ear)).then(hears)
}

/// See `hear`, in the step of a record, while X4's functions run as they are. What a script all PCs run makes then has
/// numbers of the list they share, also where the record's own have not (`local::carry`).
fn in_step<T>(handler: Address, ear: Ear, hears: impl FnOnce() -> T) -> Option<T> {
    if local::is_written() {
        count(&QUIET);
        return None;
    }
    if !gate::on_frame_thread() {
        count(&OTHER_THREAD);
        return Some(hears());
    }
    let who = script_at(handler, ear).map_or((Decides::Everyone, 0), |own| events::of_script(own.value()));
    if is_handed(who) || afoot::is_silent(handler) {
        return None;
    }
    if crossed::is_silent(handler) {
        count(&crossed::SILENCED);
        return None;
    }
    if who.0 == Decides::Everyone
        && let Some((raised, _)) = events::nearness(handler)
    {
        if raised == Decides::Here {
            attention::raised(handler); // the level goes ahead of the event, also when no mission's script listens
        }
        count(match script_at(handler, ear) {
            Some(context) if raised == Decides::Here => tell(handler, context, ear),
            _ => &DROPPED,
        });
        return None;
    }
    match who.0 {
        Decides::Everyone if local::in_sector() => {
            count(&SHARED);
            local::carry(false);
            guard::finally(|| Some(hears()), || local::carry(true))
        }
        Decides::Everyone => Some(hears()),
        Decides::Elsewhere => {
            count(&DEAF);
            count(&DEAF_IN_STEP);
            None
        }
        Decides::Here => work(hears),
    }
}

/// In the step of a record a script of this PC's own sectors hears: `hears` is its owner's work.
pub(super) fn work<T>(hears: impl FnOnce() -> T) -> Option<T> {
    count(&WORKED);
    let mut answer = None;
    leave::as_owner(true, || answer = Some(hears()));
    answer
}

/// See `hear`. True: X4 must not.
fn hold(handler: Address, ear: Ear) -> bool {
    let again = leave::is_again();
    if !events::looks() {
        return false;
    }
    if !gate::on_frame_thread() {
        count(&OTHER_THREAD);
        return false;
    }
    if afoot::is_silent(handler) {
        return true;
    }
    if crossed::is_silent(handler) {
        count(&crossed::SILENCED);
        return true;
    }
    let mut raised = Decides::Elsewhere;
    if !again {
        let known = events::nearness(handler);
        events::uncounted([&clicks::MENUS, &persons::AT_BEGINNINGS], || {
            raised = known.unwrap_or_else(|| events::raised_by(handler)).0
        });
    }
    let Some(context) = script_at(handler, ear) else {
        return false;
    };
    let whose = events::of_script(context.value());
    let hears = whose.0;
    if (raised, hears) == (Decides::Everyone, Decides::Everyone) {
        return false; // nearly all of them
    }
    if is_handed(whose) {
        return true;
    }
    let is_death = events::is_death(handler);
    let fate = fate(raised, hears, is_death);
    if fate == Fate::X4s {
        return false;
    }
    if is_death && fate != Fate::Deaf {
        count(&DEATHS);
        return false;
    }
    count(match fate {
        Fate::Deaf => &DEAF,
        Fate::Told => tell(handler, context, ear),
        _ if again => &AGAIN,
        _ => &DROPPED,
    });
    true
}

/// Tell the event at `handler`, which `ear` of the script `context` was to hear; what came of it.
fn tell(handler: Address, context: Address, ear: Ear) -> &'static AtomicU64 {
    KEYWORDS.add(handler.offset(script_event_handler::EVENT_ID).read::<u32>().unwrap_or(0));
    if events::about(handler).is_some_and(|(runtime, _)| leave::key_of(runtime).is_none()) {
        return &STRANGERS;
    }
    if events::nearness(handler).is_some() {
        attention::raised(handler); // the level goes ahead of the event here, too
    }
    let written = write(&WRITTEN, handler, context, ear);
    if post(written) { &TOLD } else { &UNSENT }
}

/// The records news of `words` words takes.
pub(super) const fn parts_of(words: usize) -> usize {
    words.div_ceil(EACH)
}

/// The news of `words` words that is written is told: note its kind.
fn count_parts(words: usize) {
    let code = WRITTEN[1].get().min(CODES as u32 - 1) as usize;
    count(&TOLD_OF[code].0);
    TOLD_OF[code].1.fetch_add(parts_of(words) as u64, Relaxed);
}

/// The words that are written, when there are any and there is room for them among the records.
fn with_room(written: Option<usize>) -> Option<usize> {
    written.filter(|&words| parts_of(words) + SPARE <= records::free())
}

/// Tell the words that are written; false: there are none, or no room for them among the records.
fn post(written: Option<usize>) -> bool {
    let Some(words) = with_room(written) else {
        return false;
    };
    count_parts(words);
    for (kind, numbers) in parts(&WRITTEN[..words]) {
        records::tell(kind, &numbers);
    }
    true
}

/// What `write` writes, behind its length; its words, None: it had no room, or no name for something.
fn written(write: impl FnOnce(&mut Writer<'_>)) -> Option<usize> {
    let mut out = Writer::new(&WRITTEN, leave::key_told, |kind| REFUSED.add(kind));
    out.word(0);
    write(&mut out);
    let words = out.end()?;
    WRITTEN[0].set(words as u32);
    Some(words)
}

/// Tell what `write` writes, which is for the players (`player_news`); false: there is no room.
pub(super) fn send(write: impl FnOnce(&mut Writer<'_>)) -> bool {
    post(written(write))
}

/// The same for what somebody waits for: it goes in front of all that waits to be told, when nothing of that is about the
/// objects it speaks of, nor about one of `also`, the scripts it is for; else it keeps its place, as with `send`.
pub(super) fn send_first(also: impl Iterator<Item = u64>, write: impl FnOnce(&mut Writer<'_>)) -> bool {
    let Some(words) = with_room(written(write)) else {
        return false;
    };
    let word = |at: usize| WRITTEN[..words].get(at).map(Cell::get);
    if !records::may_go_first(words, word, also) {
        return post(Some(words));
    }
    count_parts(words);
    for (kind, numbers) in parts(&WRITTEN[..words]) {
        records::tell_first(records::FIRST_NEWS[usize::from(kind == records::NEWS[1])], &numbers);
    }
    true
}

/// Write the event into `room`: how many words, where it is heard, the script's number and names, the keyword, the
/// values. The words; None when there is no room, or no name for the script.
fn write(room: &[Cell<u32>], handler: Address, context: Address, ear: Ear) -> Option<usize> {
    let names = script_rng::ship_script(context.value())?;
    if ear == Ear::Stack && ear_of(context, ear) != Some(handler) {
        return None;
    }
    let mut out = Writer::new(room, leave::key_told, |kind| REFUSED.add(kind));
    out.word(0);
    out.word(ear as u32);
    for long in [context.offset(ai_script_context::ID).read::<u64>()?, names[0], names[1]] {
        out.long(long);
    }
    out.word(handler.offset(script_event_handler::EVENT_ID).read::<u32>()?);
    for i in 0..VALUES {
        out.value(handler.offset(FIRST + i * VALUE));
    }
    let words = out.end()?;
    room.first()?.set(words as u32);
    Some(words)
}

/// `words` cut into records, each with its kind.
pub(super) fn parts(words: &[Cell<u32>]) -> impl Iterator<Item = (u8, Numbers)> + '_ {
    let count = words.len().div_ceil(EACH);
    words.chunks(EACH).enumerate().map(move |(i, part)| {
        let mut numbers = Numbers::default();
        for (at, word) in part.iter().enumerate() {
            numbers[at / 2] |= u64::from(word.get()) << (at % 2 * 32);
        }
        (records::NEWS[usize::from(i + 1 == count)], numbers)
    })
}

/// A part of `slot`'s news is here: put it to those before. After the last one the bytes of all, behind their count.
pub(super) fn joined(slot: u32, kind: u8, numbers: &Numbers) -> Option<([u8; WORDS * 4], usize)> {
    let came_first = records::FIRST_NEWS.contains(&kind);
    let heard = if came_first { &HEARD_FIRST } else { &HEARD }.get(slot as usize)?;
    let start = heard.count.get();
    for (at, to) in heard.room.iter().skip(start).take(EACH).enumerate() {
        to.set((numbers[at / 2] >> (at % 2 * 32)) as u32);
    }
    let end = (start + EACH).min(WORDS);
    if kind != records::NEWS[1] && kind != records::FIRST_NEWS[1] {
        heard.count.set(end);
        return None;
    }
    heard.count.set(0);
    let mut bytes = [0; WORDS * 4];
    for (to, word) in bytes.chunks_exact_mut(size_of::<u32>()).zip(&heard.room[1..end]) {
        to.copy_from_slice(&word.get().to_le_bytes());
    }
    let words = (heard.room[0].get() as usize).clamp(1, end);
    Some((bytes, (words - 1) * size_of::<u32>()))
}

/// Do a record of `slot`, on every PC between two steps: the script hears once the last part is here.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    if let Some((bytes, length)) = joined(slot, kind, numbers) {
        let code = Reader(&bytes[..length]).word().unwrap_or(0);
        let came = kinds::timed_news(code, || hand_over(slot, Reader(&bytes[..length])));
        count(came.unwrap_or(&BROKEN));
    }
}

/// Let the script, or the player, hear what `from` says, which the PC in `slot` told; what came of it, None when it says
/// nothing.
fn hand_over(slot: u32, mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let ear = match from.word()? {
        word if word == Ear::Stack as u32 => Ear::Stack,
        word if word == Ear::Script as u32 => Ear::Script,
        shared_tables::CODE => return shared_tables::go(from),
        happened::CODE => return happened::go(slot, from),
        attention::CODE => return attention::go(from),
        scans::CODE => return scans::go(from),
        persons::CODE => return persons::go(from),
        budgets::CODE => return budgets::go(from),
        truths::CODE => return truths::go(from),
        hulls::CODE => return hulls::go(from),
        props::CODE => return props::go(from),
        talks::CODE => return talks::go(from),
        questions::CODE => return questions::go(from, false),
        questions::CODE_END => return questions::go(from, true),
        menus_told::CODE => return menus_told::go(from),
        spoken::CODE => return spoken::go(from),
        talk_lines::CODE => return talk_lines::go(from),
        jams::CODE => return jams::go(from),
        failed::CODE => return failed::go(slot, from),
        rooms_ready::CODE => return rooms_ready::go(slot, from),
        learned::CODE => return learned::go(from),
        come_near::CODE => return come_near::go(from),
        word => return player_news::go(word, from),
    };
    let (runtime, names) = (from.long()?, [from.long()?, from.long()?]);
    let keyword = from.word()?;
    let Some(context) = find(runtime, names) else {
        return Some(&GONE);
    };
    let whose = events::of_script(context.value());
    let hears = whose.0;
    if hears == Decides::Elsewhere || is_handed(whose) {
        return Some(&ASIDE);
    }
    let handler = ear_of(context, ear);
    if hears == Decides::Everyone {
        let found = u64::from(handler.is_some());
        let sum =
            lockstep::seed(SUM.load(Relaxed), gate::tick(), names[0], names[1], u64::from(keyword), found);
        SUM.store(sum, Relaxed);
    }
    let Some(handler) = handler else {
        return Some(&GONE);
    };
    let maker = Maker::of_x4(leave::runtime_of);
    events::clear(handler);
    let whole = (0..VALUES).try_for_each(|i| maker.value(&mut from, handler.offset(FIRST + i * VALUE)));
    if whole.is_none() {
        events::clear(handler);
        return None;
    }
    handler.offset(script_event_handler::EVENT_ID).store_plain::<u32>(keyword);
    let hand = || match ear {
        Ear::Stack => script_rng_hooks::hand_to_stack(handler),
        Ear::Script => interrupt::hand_to_script(handler),
    };
    match hears {
        Decides::Here => work(hand).unwrap_or(()),
        _ => hand(),
    }
    Some(&DONE)
}

/// The script with this runtime ID on the PC that told it and these names; one whose number is that PC's own is looked for
/// by its names among those of its ship or station. That one is found first: the names of all thousands of scripts asked
/// for each such piece of news were a quarter of the owners' work (MEASURED, s89-save).
fn find(runtime: u64, names: [u64; 2]) -> Option<Address> {
    let is = |own: &Address| script_rng::ship_script(own.value()) == Some(names);
    let by_number = || registry::find_in(registry::map()?, runtime, 0).map(Address::of).filter(is);
    let own = if leave::only_here(runtime) { None } else { by_number() };
    own.or_else(|| {
        let entity = Some(names[0]).filter(|&key| key != 0).and_then(leave::here)?;
        let is_its = |own: &Address| {
            own.offset(ai_script_context::ENTITY).read::<Address>() == Some(entity) && is(own)
        };
        let in_all = || scripts().find(is_its);
        less::answer(less::Part::News, || listed::first_of(entity, is_its, in_all), in_all)
    })
}

/// All scripts of ships and stations, in X4's order.
pub(super) fn scripts() -> impl Iterator<Item = Address> {
    let next = |at: Address| at.read::<Address>().filter(|own| !own.is_null());
    let first = next(image::address(ai_script_context::global::LIST_HEAD.rva));
    core::iter::successors(first, move |own| next(own.offset(ai_script_context::LIST_NEXT))).take(SCRIPTS_MAX)
}

/// Whether every PC runs the script `context`: it belongs to a ship outside.
fn is_outside(context: usize) -> bool {
    remembered(entity_of(context), gate::tick(), |own| decides(local::sector_key(own)) == Decides::Everyone)
}

/// Whether the scripts of `entity` are from outside in the step `now`: what `ask` says, asked once for a run.
pub(super) fn remembered(entity: usize, now: u64, ask: impl FnOnce(usize) -> bool) -> bool {
    let (last, step, outside) = READER.get();
    if (last, step) == (entity, now) {
        return outside;
    }
    let outside = ask(entity);
    READER.set((entity, now, outside));
    outside
}

/// On the frame thread: X4 begins a script. Its ship may have crossed a border since the last one.
pub(super) fn script_begins() {
    READER.set((0, 0, false));
}

/// The script `context` reads the property `number` of `object`: count it when the script is outside and the object is in
/// a sector one PC works out. How far it is to something is asked of either end, and the other one is not seen here: such
/// a question about a thing outside is counted for itself, whatever its other end is. `property` and `way`: X4's own words
/// for it. The object X4 reads for that (`hangs`, `asked`).
pub(super) fn count_read(
    context: usize,
    object: usize,
    number: u32,
    property: Address,
    way: Address,
) -> usize {
    if wing_notes::stays(pilot::stops(), property) {
        return 0;
    }
    if !is_outside(context) {
        if learned::is_hidden([entity_of(context), object], property, script_rng::running_name) {
            return 0;
        }
        return asked::from_inside(object, number, property);
    }
    learned::is_asked(object, property);
    let mut read = takers::seen(struck::seen(hangs::seen(object, number), number), number);
    let sector = local::sector_key(object);
    if decides(sector) != Decides::Everyone {
        count(&READS);
        READ_PROPERTIES.add(number);
        read = asked::seen(read, number, property);
        asked::by_ship(read, number);
        if asks::wanted() {
            let entity = entity_of(context);
            asks::ship_looked(entity, object, number);
            answers::note(asks::script_of(entity), [object, read], number, property, way);
        }
    } else {
        if DISTANCES.contains(&number) {
            count(&FAR_ENDS);
        }
        if wing_notes::is_turn_void(object, property) {
            read = 0;
        }
        first_answers::note(entity_of(context), sector, [object, read], number, [property, way]);
    }
    read
}

/// The script `context` searched and found something in a sector one PC works out: count it when the script is outside.
/// `found`: each object, and whether it is in such a sector.
pub(super) fn count_search(context: usize, found: impl Iterator<Item = (usize, bool)>) {
    if is_outside(context) {
        count(&SEARCHES);
        if asks::wanted() {
            asks::ship_searched(entity_of(context), found);
        }
    }
}

/// The ship or station whose script has this `context`.
pub(super) fn entity_of(context: usize) -> usize {
    Address::new(context).offset(ai_script_context::ENTITY).load_plain::<usize>()
}

/// See `SHARED`.
pub(super) fn shared() -> u64 {
    SHARED.load(Relaxed)
}

/// The part of the PERF_ENGINE row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("sown_nw_told", TOLD.load(Relaxed));
    row.u64("sown_nw_dropped", DROPPED.load(Relaxed));
    row.u64("sown_nw_deaths", DEATHS.load(Relaxed));
    row.u64("sown_nw_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_nw_unsent", UNSENT.load(Relaxed));
    row.u64("sown_nw_thread", OTHER_THREAD.load(Relaxed));
    row.u64("sown_nw_done", DONE.load(Relaxed));
    row.u64("sown_nw_aside", ASIDE.load(Relaxed));
    row.u64("sown_nw_gone", GONE.load(Relaxed));
    row.u64("sown_nw_broken", BROKEN.load(Relaxed));
    row.hex_u64("sown_nw_sum", SUM.load(Relaxed));
    row.u64("sown_nw_reads", READS.load(Relaxed));
    row.u64("sown_nw_searches", SEARCHES.load(Relaxed));
    row.u64("sown_nw_far_ends", FAR_ENDS.load(Relaxed));
}

/// The part of the PERF_REST row: the other one is full.
pub(super) fn again_fields(row: &mut Row<'_>) {
    row.u64("sown_nw_again", AGAIN.load(Relaxed));
    row.u64("sown_nw_quiet", QUIET.load(Relaxed));
    row.u64("sown_nw_deaf", DEAF.load(Relaxed));
    row.u64("sown_nw_deaf_step", DEAF_IN_STEP.load(Relaxed));
    row.u64("sown_nw_worked", WORKED.load(Relaxed));
    row.u64("sown_nw_shared", SHARED.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_nw_handed", HANDED.load(Relaxed));
    // `kind:pieces of news:their parts`, of those there are.
    row.key("sown_nw_parts");
    let told = TOLD_OF.iter().map(|(many, parts)| (many.load(Relaxed), parts.load(Relaxed)));
    for (i, (code, (many, parts))) in told.enumerate().filter(|(_, (many, _))| *many > 0).enumerate() {
        if i > 0 {
            row.append_char(b'+');
        }
        row.append_uint(code as u32).append_char(b':').append_uint(many as u32);
        row.append_char(b':').append_uint(parts as u32);
    }
}

/// The kinds, a part of their own: they are the first to go when the row has no room.
pub(crate) fn kinds(row: &mut Row<'_>) {
    KEYWORDS.show(row, "sown_nw_kinds");
    REFUSED.show(row, "sown_nw_refused");
    READ_PROPERTIES.show(row, "sown_nw_read_kinds");
}
