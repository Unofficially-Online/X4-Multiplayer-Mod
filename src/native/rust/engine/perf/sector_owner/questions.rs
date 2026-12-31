//! A ship calls its player: a face on the target monitor, with a line, and often a question they answer with a key (X4's script
//! player.interaction: a lockbox or an abandoned ship was found, somebody attacks, a trade failed, the police wants to look).
//! In an owned sector that script runs on the owner's PC alone. READING, two things came of it. The player who is asked saw
//! nothing when the sector was another PC's: the picture was made there alone, and there it was held back as somebody else's
//! (`md_media`). And the owner's PC had a picture more than the others: it ended a mission's call to the same player, which every
//! PC has, on that PC alone.
//!
//! So the owner tells the call: X4's action with what its script gave it. The notification is made on the owner's PC at once,
//! for the script needs its number, and waits; the others make theirs in the step of the record, and in that step the picture
//! starts on every PC, as that of any other script does. The answer goes to every PC as it always did, by the number the
//! picture has from its step, its scope and who calls (`questions_name`), and the owner's script hears it. The script's word that
//! the call is over is told, too.
//!
//! Each call has a name: the slot of the PC that told it, and that one's count. A call that can not be told, for want of room or
//! of a name for who calls, is on the owner's PC alone as before (`sown_qs_alone`, goal 0).
//!
//! A script that has such a call goes on on every PC when its sector becomes everybody's: the handle X4 gave it for the picture is
//! told by the call's name, and each PC puts its own notification's there (`handle_told`).
//!
//! `sown_qs_done`, `_ended` and `_sum` are the same on every PC, and `_done` above 0 says that this stands.
//! `sown_qs_told`, `_made`, `_left`, `_alone`, `_nameless` and `_lost` are each PC's own, the last three with
//! the goal 0; `_lost`: the notification was gone before its step.
//!
//! The talk behind the answer: `talks`; the menu behind that: `menus_told`; what the caller says: `spoken`.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, guard, lockstep};

pub(crate) use super::commands::Runs;
use super::commands::runs;
use super::events::count;
use super::player_news::{release, with_given};
use super::values::{Fresh, Maker, Reader, Writer};
use super::wanted::x4s;
use super::{leave, local, news, values};
use crate::determinism::attention::view_points;
use crate::presentation::ui::menus::md_media::questions_told::{self, Whose};

/// X4 takes a notification away, with its picture: the notification manager, where its ID stands.
pub(super) type EndFn = extern "C" fn(Address, Address);

/// See `EndFn`. X4's action stop_cutscene calls it at one place, where `trade::sites` stands.
pub(super) const END: u32 = 0x15_7860;
/// The first word of the news of a call, where that for a script has its `news::Ear`,
pub(super) const CODE: u32 = 16;
/// and of its end.
pub(super) const CODE_END: u32 = 17;

/// In X4's action play_cutscene: it is for the monitor.
const MONITOR: usize = 0xc0;
/// What the action asks its script for, for the monitor: the picture's key, the text above it, for how long, the sound, then
/// what the question says, its two parameters and whether it stays, and last who calls by a pattern, and one yes or no.
const PLACES: [usize; 10] = [0x28, 0xc8, 0x100, 0x130, 0x140, 0x150, 0x160, 0x170, 0x180, 0x190];
/// The picture's parameters by name, a tree of X4's: its anchor, and in that the root, the first one and how many there are.
const PARAMETERS: usize = 0x40;
/// See `PARAMETERS`, in words.
const ROOT: usize = 1;
/// See `PARAMETERS`, in words.
const FIRST: usize = 4;
/// See `PARAMETERS`, in words.
const COUNT: usize = 5;
/// The parameters of another kind, a tree of the same shape: a call has none.
const OTHERS: usize = 0x80;
/// In a node of such a tree: what is above it, and on its two sides,
const UP: usize = 0;
/// see `UP`,
const LEFT_SIDE: usize = 1;
/// see `UP`,
const RIGHT_SIDE: usize = 2;
/// the hash of the parameter's name, by which alone X4 finds who calls (0x10d25e0), in bytes,
const HASH: usize = 0x20;
/// the name itself,
const NAME: usize = 0x28;
/// and what the script gives for it.
const GIVEN: usize = 0x48;
/// Parameters of a call that is told, at most: X4's calls have one.
const NODES: usize = 4;
/// Letters of a parameter's name, at most.
const LETTERS: usize = 40;
/// Steps through such a tree, at most.
const STEPS: usize = 64;
/// Words of X4's action, past the last of `PLACES`.
const ACTION: usize = 0x200 / size_of::<u64>();
/// Words of a node.
const NODE: usize = GIVEN / size_of::<u64>() + 2;
/// Calls that are kept, at most: none lasts a minute.
const KEPT: usize = 32;
/// A picture's handle, the whole number X4 gives its script for it: this above, below the notification's ID on this PC.
const HANDLE: u64 = 2;
/// In the ID: it is a call's name instead, which every PC knows. X4 counts its notifications from 1.
const NAMED: u64 = 1 << 31;
/// See `NAMED`: below the slot stands the count.
const COUNTED: u32 = 27;
/// The random word's domain of `SUM`, "X4LCALLS".
const DOMAIN: u64 = 0x5834_4c43_414c_4c53;

/// A call's name, and its notification's ID on this PC.
type Call = (u64, i32);

/// Calls this PC told whose step has not come.
static WAITING: Cell<[Call; KEPT]> = Cell::new([(0, 0); KEPT]);
/// The last calls: the same ones at the same places on every PC.
static CALLS: Cell<[Call; KEPT]> = Cell::new([(0, 0); KEPT]);

/// Calls this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// calls of others whose notification was made here,
static MADE: AtomicU64 = AtomicU64::new(0);
/// calls and ends of a script that only ends here, whose owner tells them,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// calls and ends that could not be told, and happened on this PC alone,
static ALONE: AtomicU64 = AtomicU64::new(0);
/// handles without a name, of calls a script began while its sector was everybody's: told as this PC's own number,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// and calls whose notification was gone, or could not be made, in their step.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Calls whose step came,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and those whose script said that they are over: the same on every PC.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Made of both: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    WAITING.set([(0, 0); KEPT]);
    CALLS.set([(0, 0); KEPT]);
    questions_told::forget();
    for own in [&TOLD, &MADE, &LEFT, &ALONE, &NAMELESS, &LOST, &DONE, &ENDED, &SUM] {
        own.store(0, Relaxed);
    }
}

/// A script comes to X4's action `node`, which shows a picture: who runs it, when it is one for the monitor.
pub(crate) fn runs_of(node: Address) -> Runs {
    if !super::requested() || !gate::on_frame_thread() || node.offset(MONITOR).load_plain::<u8>() == 0 {
        return Runs::Everyone;
    }
    let who = runs();
    if who == Runs::Elsewhere {
        count(&LEFT);
    }
    who
}

/// The word at `at`, counted in words, of the anchor or the node `of`.
fn word(of: Address, at: usize) -> Address {
    of.offset(at * size_of::<usize>()).load_plain::<Address>()
}

/// The node behind `node` in its tree, or the anchor.
fn behind(node: Address) -> Address {
    let mut at = word(node, RIGHT_SIDE);
    if !at.is_null() {
        for _ in 0..STEPS {
            match word(at, LEFT_SIDE) {
                left if left.is_null() => break,
                left => at = left,
            }
        }
        return at;
    }
    let mut from = node;
    at = word(node, UP);
    for _ in 0..STEPS {
        if word(at, LEFT_SIDE).value() == from.value() {
            break;
        }
        (from, at) = (at, word(at, UP));
    }
    at
}

/// The parameters of X4's action `node`, `NODES` at most.
pub(super) fn parameters(node: Address) -> impl Iterator<Item = Address> + Clone {
    let anchor = node.offset(PARAMETERS);
    let is_one = move |at: &Address| at.value() != anchor.value();
    let first = Some(word(anchor, FIRST)).filter(|first| !first.is_null() && is_one(first));
    core::iter::successors(first, move |&at| Some(behind(at)).filter(is_one)).take(NODES)
}

/// X4's action, made of what was told: its words, then the nodes of its parameters.
#[repr(C, align(16))]
pub(super) struct Action([u64; ACTION + NODES * NODE]);

impl Action {
    /// Nothing is given yet.
    pub(super) const fn new() -> Self {
        Self([0; ACTION + NODES * NODE])
    }

    /// Where it stands.
    pub(super) fn at(&mut self) -> Address {
        Address::new(self.0.as_mut_ptr().expose_provenance())
    }
}

/// Where the node `i` stands of the action at `at`.
pub(super) fn node_of(at: Address, i: usize) -> Address {
    at.offset((ACTION + i * NODE) * size_of::<u64>())
}

/// The action at `at` is for the monitor, and has the parameters with these names and their hashes, each to the right of the
/// one before.
pub(super) fn lay_out(at: Address, names: &[(u64, &[u8])]) {
    let put =
        |of: Address, word: usize, is: usize| of.offset(word * size_of::<usize>()).store_plain::<usize>(is);
    at.offset(MONITOR).store_plain::<u8>(1);
    let anchor = at.offset(PARAMETERS);
    let first = if names.is_empty() { anchor } else { node_of(at, 0) };
    put(anchor, ROOT, if names.is_empty() { 0 } else { first.value() });
    put(anchor, FIRST, first.value());
    put(anchor, COUNT, names.len());
    for (i, &(hash, name)) in names.iter().enumerate() {
        let node = node_of(at, i);
        node.offset(HASH).store_plain::<u64>(hash);
        put(node, UP, if i == 0 { anchor } else { node_of(at, i - 1) }.value());
        put(node, RIGHT_SIDE, if i + 1 < names.len() { node_of(at, i + 1).value() } else { 0 });
        node.offset(NAME).store_plain::<[u64; 4]>(values::string(name));
    }
    put(at.offset(OTHERS), FIRST, at.offset(OTHERS).value()); // an empty tree begins with its anchor
}

/// Every PC can make the value at `at`: it is there, and an object in it has a name they know.
fn is_common(at: Address) -> bool {
    match at.load_plain::<u32>() {
        0 => false,
        x4::data::script_value::proposed::KIND_COMPONENT => {
            let runtime = at.offset(x4::data::value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
            leave::key_told(runtime).is_some()
        }
        _ => true,
    }
}

/// A script's whole number on its way to the others: a call's handle goes by the call's name.
pub(super) fn handle_told(held: u64) -> u64 {
    if held >> 32 != HANDLE {
        return held;
    }
    let is_it = |call: Call| call.0 != 0 && call.1 == held as i32;
    let name = [WAITING.get(), CALLS.get()].into_iter().find_map(|all| Some(all[place(&all, is_it)?].0));
    if name.is_none() && held & NAMED == 0 {
        count(&NAMELESS);
    }
    name.map_or(held, handle)
}

/// The handle by which the call `name` is told.
pub(super) const fn handle(name: u64) -> u64 {
    HANDLE << 32 | NAMED | (name >> 32) << COUNTED | name & ((1 << COUNTED) - 1)
}

/// See `handle_told`: this PC's own handle. That of a call that is over long ago stays a name, the same on every PC.
pub(super) fn handle_here(told: u64) -> u64 {
    if told >> 32 != HANDLE || told & NAMED == 0 {
        return told;
    }
    let is_it = |call: Call| call.0 != 0 && handle(call.0) == told;
    [WAITING.get(), CALLS.get()]
        .into_iter()
        .find_map(|all| Some(all[place(&all, is_it)?].1))
        .map_or(told, |id| HANDLE << 32 | u64::from(id as u32))
}

/// The place of the first call in `all` for which `is_it` holds.
fn place(all: &[Call], is_it: impl Fn(Call) -> bool) -> Option<usize> {
    all.iter().position(|&call| is_it(call))
}

/// This PC's script has made the notification `made` by X4's action `node` in `frame`. True: every PC hears of it, and its
/// picture starts in that step; else it starts now, here alone.
pub(crate) fn tells(node: Address, frame: Address, made: Address, whose: &Whose) -> bool {
    let is_told = tell(node, frame, questions_told::id_of(made), whose).is_some();
    count(if is_told { &TOLD } else { &ALONE });
    is_told
}

/// See `tells`.
fn tell(node: Address, frame: Address, id: i32, whose: &Whose) -> Option<()> {
    let frame = frame.value();
    let is_whole = |at: Address| {
        let mut is = false;
        with_given(at.offset(GIVEN), frame, |given| is = is_common(given));
        is
    };
    let all = parameters(node);
    let count_of = |at: usize| node.offset(at).load_plain::<usize>();
    if count_of(PARAMETERS + COUNT * size_of::<usize>()) != all.clone().count()
        || count_of(OTHERS + COUNT * size_of::<usize>()) != 0
        || !all.clone().all(is_whole)
    {
        return None;
    }
    let mut waiting = WAITING.get();
    let free = place(&waiting, |call| call.0 == 0)?;
    // This PC's own count, above 0: its slot stands above it.
    let name =
        u64::from(view_points::local_slot_now()) << 32 | (TOLD.load(Relaxed) + 1) & u64::from(u32::MAX);
    if !questions_told::hold(id) {
        return None;
    }
    let is_sent = news::send(|out| {
        out.word(CODE);
        out.long(name);
        write_whose(out, whose);
        out.word(all.clone().count() as u32);
        for at in all {
            out.long(at.offset(HASH).load_plain::<u64>());
            out.letters(values::first_letters(at.offset(NAME), LETTERS).bytes());
            with_given(at.offset(GIVEN), frame, |given| out.value(given));
        }
        PLACES.into_iter().for_each(|at| with_given(node.offset(at), frame, |given| out.value(given)));
    });
    if !is_sent {
        questions_told::let_go(id);
        return None;
    }
    waiting[free] = (name, id);
    WAITING.set(waiting);
    Some(())
}

/// The three slots of `whose`, in one word.
pub(super) fn write_whose(out: &mut Writer<'_>, whose: &Whose) {
    out.word(whose.owner & 0xff | (whose.show & 0xff) << 8 | (whose.scope & 0xff) << 16);
}

/// See `write_whose`; the call with the name `name` stands for who calls.
pub(super) fn read_whose(from: &mut Reader<'_>, name: u64) -> Option<Whose> {
    let word = from.word()?;
    Some(Whose { owner: word & 0xff, show: word >> 8 & 0xff, scope: word >> 16 & 0xff, caller: Some(name) })
}

/// Every PC: the call that `from` tells begins, or is over. None: it is not whole.
pub(super) fn go(mut from: Reader<'_>, is_end: bool) -> Option<&'static AtomicU64> {
    let name = from.long().filter(|&name| name != 0)?;
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), name, is_end.into(), 0, 0);
    SUM.store(sum, Relaxed);
    if is_end {
        let calls = CALLS.get();
        if let Some(at) = place(&calls, |call| call.0 == name) {
            questions_told::end(calls[at].1);
        }
        return Some(&ENDED);
    }
    let whose = read_whose(&mut from, name)?;
    let mut waiting = WAITING.get();
    let id = match place(&waiting, |call| call.0 == name) {
        Some(at) => {
            let own = waiting[at].1;
            waiting[at] = (0, 0);
            WAITING.set(waiting);
            own
        }
        None => {
            count(&MADE);
            made_of(from)?
        }
    };
    if !questions_told::begin(id, &whose) {
        count(&LOST);
    }
    let mut calls = CALLS.get();
    calls[DONE.load(Relaxed) as usize % KEPT] = (name, id);
    CALLS.set(calls);
    Some(&DONE) // and there it counts
}

/// X4 makes the notification of the call that `from` tells, behind its name and whose it is. Its ID, 0: X4 made none.
fn made_of(mut from: Reader<'_>) -> Option<i32> {
    let count = from.word()? as usize;
    if count > NODES {
        return None;
    }
    let mut action = Action::new();
    let at = action.at();
    let gives = |i: usize| node_of(at, i).offset(GIVEN);
    let maker = Maker::of_x4(leave::runtime_of);
    let make = || {
        let mut names: [(u64, &[u8]); NODES] = [(0, b""); NODES];
        for (i, name) in names.iter_mut().enumerate().take(count) {
            *name = (from.long()?, from.letters()?);
            maker.value(&mut from, gives(i))?;
        }
        PLACES.into_iter().try_for_each(|place| maker.value(&mut from, at.offset(place)))?;
        lay_out(at, &names[..count]);
        let mut frame = Fresh::new(); // X4 asks it whose script this is, for a line in its log
        Some(local::by_some(|| questions_told::make(at, frame.at())))
    };
    guard::finally(make, || {
        (0..NODES).map(gives).chain(PLACES.into_iter().map(|place| at.offset(place))).for_each(release);
    })
}

/// X4's action of a script takes the notification away whose ID stands at `id`.
pub(super) extern "C" fn on_end(notes: Address, id: Address) {
    let own = || x4s::<EndFn>(END)(notes, id);
    match runs() {
        Runs::Everyone => return own(),
        Runs::Elsewhere => return count(&LEFT),
        Runs::Here => {}
    }
    let number = id.load_plain::<i32>();
    let is_it = |call: Call| call.0 != 0 && call.1 == number;
    let named = [WAITING.get(), CALLS.get()].into_iter().find_map(|all| Some(all[place(&all, is_it)?].0));
    let Some(name) = named else { return own() };
    let is_sent = news::send(|out| {
        out.word(CODE_END);
        out.long(name);
    });
    if !is_sent {
        count(&ALONE);
        own();
    }
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_qs_told", &TOLD),
        ("sown_qs_made", &MADE),
        ("sown_qs_left", &LEFT),
        ("sown_qs_alone", &ALONE),
        ("sown_qs_nameless", &NAMELESS),
        ("sown_qs_lost", &LOST),
        ("sown_qs_done", &DONE),
        ("sown_qs_ended", &ENDED),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_qs_sum", SUM.load(Relaxed));
}
