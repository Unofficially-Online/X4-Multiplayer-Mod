//! Answers ahead for X4's Lua C functions (`answers` does the exports): the arguments and the results stay in Lua's
//! registry. The main thread asks again through Lua itself (`publish`, no UI move running, so Lua is its own), the UI
//! move gets the results pushed on its stack.
//!
//! A question is a function and its arguments: numbers, texts, booleans and IDs by value, a table by its content.
//! Every result table is handed out once (the UI may keep and change it); a second ask in the same move is a miss.
//!
//! X4 runs several Lua states (the HUD's scenes have one of their own): an entry belongs to the registry it was asked in
//! and is asked again there, until X4 closes that state (`closed`).
use core::ffi::{CStr, c_int};
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::lua::{self, LuaState};
use x4::{Address, Cell, Global, os, registry};

use super::answers::{ASKED, KEEP, REFUSED};
use super::table::FUNCTIONS;

/// Questions kept at most.
const ALL: usize = 512;
/// Arguments of one question.
const ARGS: c_int = 12;
/// Results of one question.
const RESULTS: c_int = 32;
/// LUA_REGISTRYINDEX.
const REGISTRY: c_int = -10000;
/// LUA_REFNIL: no reference (Lua leaves it alone).
const NO_REF: c_int = -1;
/// LUA_MULTRET.
const EVERY: c_int = -1;
/// Depth of a table argument or result looked at.
const DEEP: u32 = 4;

/// Lua's type numbers used here.
mod kind {
    use core::ffi::c_int;
    /// nil
    pub(super) const NIL: c_int = 0;
    /// boolean
    pub(super) const BOOLEAN: c_int = 1;
    /// light userdata
    pub(super) const LIGHT: c_int = 2;
    /// number
    pub(super) const NUMBER: c_int = 3;
    /// string
    pub(super) const STRING: c_int = 4;
    /// table
    pub(super) const TABLE: c_int = 5;
    /// userdata (X4's LuaID: the 8-byte ID)
    pub(super) const USERDATA: c_int = 7;
    /// LuaJIT's cdata (a 64-bit ID)
    pub(super) const CDATA: c_int = 10;
}

/// `f(L)`.
type OfState = extern "C" fn(LuaState) -> c_int;
/// `f(L, index)`.
type OfIndex = extern "C" fn(LuaState, c_int) -> c_int;
/// `f(L, index)` without a result.
type AtIndex = extern "C" fn(LuaState, c_int);
/// `f(L, index, n)` without a result.
type AtPlace = extern "C" fn(LuaState, c_int, c_int);

/// The part of Lua's interface used here.
#[derive(Clone, Copy)]
struct Api {
    /// lua_gettop
    gettop: OfState,
    /// lua_settop
    settop: AtIndex,
    /// lua_type
    kind: OfIndex,
    /// lua_toboolean
    toboolean: OfIndex,
    /// lua_tonumber
    tonumber: extern "C" fn(LuaState, c_int) -> f64,
    /// lua_topointer
    topointer: extern "C" fn(LuaState, c_int) -> Address,
    /// lua_pushvalue
    pushvalue: AtIndex,
    /// lua_pushnil
    pushnil: extern "C" fn(LuaState),
    /// lua_next
    next: OfIndex,
    /// lua_rawgeti
    rawgeti: AtPlace,
    /// lua_rawseti
    rawseti: AtPlace,
    /// lua_createtable
    createtable: AtPlace,
    /// lua_checkstack
    checkstack: OfIndex,
    /// luaL_ref
    make_ref: OfIndex,
    /// luaL_unref
    drop_ref: AtPlace,
    /// lua_pushcclosure
    pushcclosure: extern "C" fn(LuaState, Address, c_int),
    /// lua_pcall
    pcall: extern "C" fn(LuaState, c_int, c_int, c_int) -> c_int,
}

/// Lua's interface, once found.
static API: Global<Option<Api>> = Global::new(None);
/// Lua states alive at most.
const HOMES: usize = 64;
/// The states X4 registered its functions in, by their registry table.
static STATES: [Cell<Option<(Address, LuaState)>>; HOMES] = [const { Cell::new(None) }; HOMES];

/// What was asked.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Question {
    /// The registry of the state that asks.
    home: Address,
    /// The function's number.
    number: u32,
    /// Arguments.
    count: c_int,
    /// Their types and values.
    values: [(c_int, u64); ARGS as usize],
}

/// A question and its answer.
#[derive(Clone, Copy)]
struct Entry {
    /// The question.
    question: Question,
    /// The step it was asked last.
    asked: u64,
    /// Registry reference: a table of the arguments.
    args: c_int,
    /// Registry reference: a table of the results.
    results: c_int,
    /// Results, -1 while there is no answer.
    count: c_int,
    /// A result is a table.
    tables: bool,
    /// Handed out since the last `publish`.
    given: bool,
}

/// No question.
const NOTHING: Entry = Entry {
    question: Question { home: Address::NULL, number: 0, count: 0, values: [(0, 0); ARGS as usize] },
    asked: 0,
    args: NO_REF,
    results: NO_REF,
    count: -1,
    tables: false,
    given: false,
};
/// The questions.
static ENTRIES: [Cell<Entry>; ALL] = [const { Cell::new(NOTHING) }; ALL];
/// Questions in use.
static USED: AtomicUsize = AtomicUsize::new(0);

/// Lua's function `name` as type `F`.
fn function<F: x4::facts::CFn>(name: &CStr) -> Option<F> {
    lua::export(name)?.as_c_fn::<F>()
}

/// Find Lua's interface.
fn find_api() -> Option<Api> {
    Some(Api {
        gettop: function(c"lua_gettop")?,
        settop: function(c"lua_settop")?,
        kind: function(c"lua_type")?,
        toboolean: function(c"lua_toboolean")?,
        tonumber: function(c"lua_tonumber")?,
        topointer: function(c"lua_topointer")?,
        pushvalue: function(c"lua_pushvalue")?,
        pushnil: function(c"lua_pushnil")?,
        next: function(c"lua_next")?,
        rawgeti: function(c"lua_rawgeti")?,
        rawseti: function(c"lua_rawseti")?,
        createtable: function(c"lua_createtable")?,
        checkstack: function(c"lua_checkstack")?,
        make_ref: function(c"luaL_ref")?,
        drop_ref: function(c"luaL_unref")?,
        pushcclosure: function(c"lua_pushcclosure")?,
        pcall: function(c"lua_pcall")?,
    })
}

/// Before the first call: Lua's interface.
pub(super) fn prepare() -> bool {
    if API.get().is_none() {
        API.set(find_api());
    }
    API.get().is_some()
}

/// The state with registry `home`, None for one X4 never registered in or has closed.
fn at_home(home: Address) -> Option<LuaState> {
    STATES.iter().filter_map(Cell::get).find(|(registry, _)| *registry == home).map(|(_, state)| state)
}

/// X4 registers functions in `state`: a state to ask in from now on.
pub(super) fn opened(state: LuaState) {
    let Some(api) = API.get() else { return };
    let home = (api.topointer)(state, REGISTRY);
    if at_home(home).is_none()
        && let Some(free) = STATES.iter().find(|place| place.get().is_none())
    {
        free.set(Some((home, state)));
    }
}

/// X4 is about to close `state`: what was kept in it is gone with it.
pub(super) fn closed(state: LuaState) {
    let Some(api) = API.get() else { return };
    let home = (api.topointer)(state, REGISTRY);
    for place in &STATES {
        if place.get().is_some_and(|(registry, _)| registry == home) {
            place.set(None);
        }
    }
}

/// States alive.
pub(super) fn states() -> u64 {
    STATES.iter().filter(|place| place.get().is_some()).count() as u64
}

/// The value of an 8-byte ID in Lua's memory.
fn payload(at: Address) -> u64 {
    if at.is_null() { 0 } else { at.load_plain() }
}

/// One more word into a content hash.
fn mix(hash: u64, word: u64) -> u64 {
    (hash ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
}

/// The value at `index` as a type and a word, a table as the hash of its content; None for what has no value to
/// compare (a function, a thread, a table too deep).
fn value(api: &Api, state: LuaState, index: c_int, deep: u32) -> Option<(c_int, u64)> {
    let kind = (api.kind)(state, index);
    let word = match kind {
        c_int::MIN..=kind::NIL => return Some((kind::NIL, 0)),
        kind::BOOLEAN => (api.toboolean)(state, index) as u64,
        kind::NUMBER => (api.tonumber)(state, index).to_bits(),
        // one text = one address while someone holds it, and the entry's argument table does
        kind::LIGHT | kind::STRING => (api.topointer)(state, index).value() as u64,
        kind::USERDATA | kind::CDATA => payload((api.topointer)(state, index)),
        kind::TABLE if deep < DEEP => {
            let table = if index < 0 { (api.gettop)(state) + 1 + index } else { index };
            let mut all = 1u64;
            (api.pushnil)(state);
            while (api.next)(state, table) != 0 {
                // a sum: the order of a hash part does not count
                let pair = value(api, state, -2, deep + 1).zip(value(api, state, -1, deep + 1));
                let Some(((a, b), (c, d))) = pair else {
                    (api.settop)(state, -3);
                    return None;
                };
                all = all.wrapping_add(mix(mix(mix(mix(7, a as u64), b), c as u64), d));
                (api.settop)(state, -2);
            }
            all
        }
        _ => return None,
    };
    Some((kind, word))
}

/// The question the function on top asks: its arguments are the whole stack of its call.
fn question(api: &Api, state: LuaState, number: u32) -> Option<Question> {
    let count = (api.gettop)(state);
    if count > ARGS || (api.checkstack)(state, 16) == 0 {
        return None;
    }
    let home = (api.topointer)(state, REGISTRY);
    let mut q = Question { home, number, count, ..NOTHING.question };
    for i in 0..count {
        q.values[i as usize] = value(api, state, i + 1, 0)?;
    }
    Some(q)
}

/// How a call was met.
pub(super) enum Met {
    /// An answer is ready (its place).
    Ready(usize),
    /// No answer yet.
    New,
    /// Cannot be asked ahead.
    Never,
}

/// The UI asks function `number` in step `tick`: keep the question and look for its answer.
pub(super) fn meet(number: u32, state: LuaState, tick: u64) -> Met {
    let Some(api) = API.get() else { return Met::Never };
    let Some(question) = question(&api, state, number).filter(|question| at_home(question.home).is_some())
    else {
        REFUSED.fetch_add(1, Relaxed);
        return Met::Never;
    };
    let used = USED.load(Relaxed);
    for (at, place) in ENTRIES[..used].iter().enumerate() {
        let mut entry = place.get();
        if entry.question != question {
            continue;
        }
        entry.asked = tick;
        place.set(entry);
        return if entry.count >= 0 && !(entry.tables && entry.given) { Met::Ready(at) } else { Met::New };
    }
    if used == ALL {
        REFUSED.fetch_add(1, Relaxed);
        return Met::Never;
    }
    (api.createtable)(state, question.count, 0);
    for i in 1..=question.count {
        (api.pushvalue)(state, i);
        (api.rawseti)(state, -2, i);
    }
    let args = (api.make_ref)(state, REGISTRY);
    ENTRIES[used].set(Entry { question, asked: tick, args, ..NOTHING });
    USED.store(used + 1, Relaxed);
    Met::New
}

/// Push the answer at `at`; how many results.
pub(super) fn give(at: usize, state: LuaState) -> u64 {
    let (Some(api), mut entry) = (API.get(), ENTRIES[at].get()) else { return 0 };
    (api.checkstack)(state, entry.count + 2);
    (api.rawgeti)(state, REGISTRY, entry.results);
    let table = (api.gettop)(state);
    for i in 1..=entry.count {
        (api.rawgeti)(state, table, i);
    }
    // Lua takes the topmost `count` values
    entry.given = true;
    ENTRIES[at].set(entry);
    entry.count as u64
}

/// An ID among the arguments names nothing any more: X4 would only log an error.
fn gone(question: &Question) -> bool {
    question.values[..question.count as usize].iter().any(|(kind, word)| {
        matches!(*kind, kind::USERDATA | kind::CDATA) && *word != 0 && registry::find(*word).is_none()
    })
}

/// Ask X4's function through Lua: with the arguments kept in the table `args`, or (none) with those at the bottom of
/// the stack. The results are left above `top + 1`; None after an error.
fn call(api: &Api, state: LuaState, question: &Question, args: c_int, top: c_int) -> Option<c_int> {
    let target = FUNCTIONS[question.number as usize].target.load(Relaxed);
    if args == NO_REF {
        (api.pushnil)(state);
    } else {
        (api.rawgeti)(state, REGISTRY, args);
    }
    (api.pushcclosure)(state, Address::new(target), 0);
    for i in 1..=question.count {
        if args == NO_REF {
            (api.pushvalue)(state, i);
        } else {
            (api.rawgeti)(state, top + 1, i);
        }
    }
    let failed = (api.pcall)(state, question.count, EVERY, 0) != 0;
    let count = (api.gettop)(state) - top - 1;
    if failed || count > RESULTS || (api.checkstack)(state, 16) == 0 { None } else { Some(count) }
}

/// The UI may have changed a table it asked with: the kept question follows it (the next ask will be with the new
/// content); false when it cannot.
fn follow(api: &Api, state: LuaState, entry: &mut Entry, top: c_int) -> bool {
    let question = &mut entry.question;
    let mut whole = true;
    for i in 0..question.count {
        if question.values[i as usize].0 == kind::TABLE {
            (api.rawgeti)(state, REGISTRY, entry.args);
            (api.rawgeti)(state, -1, i + 1);
            match value(api, state, -1, 0) {
                Some(now) => question.values[i as usize] = now,
                None => whole = false,
            }
            (api.settop)(state, top);
        }
    }
    whole
}

/// Time in `publish`.
pub(super) static LUA_NS: AtomicU64 = AtomicU64::new(0);

/// The main thread, no UI move running: forget what is not asked any more, ask the rest again.
pub(super) fn publish(tick: u64) {
    let from = os::now_ns();
    again(tick);
    LUA_NS.fetch_add(os::now_ns() - from, Relaxed);
}

/// `publish` itself.
fn again(tick: u64) {
    let Some(api) = API.get() else { return };
    let mut kept = 0;
    for place in &ENTRIES[..USED.load(Relaxed)] {
        let mut entry = place.get();
        let Some(state) = at_home(entry.question.home) else { continue };
        let top = (api.gettop)(state);
        if (api.checkstack)(state, ARGS + RESULTS + 8) == 0 {
            continue;
        }
        // no result at all: X4 refused the arguments (an element that is gone), and said so in its log
        let refused = entry.count == 0 && entry.asked + 1 < tick;
        if refused
            || entry.asked + KEEP < tick
            || gone(&entry.question)
            || !follow(&api, state, &mut entry, top)
        {
            (api.drop_ref)(state, REGISTRY, entry.args);
            (api.drop_ref)(state, REGISTRY, entry.results);
            continue;
        }
        entry.given = false;
        entry.tables = false;
        entry.count = -1;
        if let Some(count) = call(&api, state, &entry.question, entry.args, top) {
            (api.createtable)(state, count, 0);
            for i in 1..=count {
                entry.tables |= (api.kind)(state, top + 1 + i) == kind::TABLE;
                (api.pushvalue)(state, top + 1 + i);
                (api.rawseti)(state, -2, i);
            }
            (api.drop_ref)(state, REGISTRY, entry.results);
            entry.results = (api.make_ref)(state, REGISTRY);
            entry.count = count;
        } else {
            REFUSED.fetch_add(1, Relaxed);
        }
        (api.settop)(state, top);
        ENTRIES[kept].set(entry);
        kept += 1;
    }
    USED.store(kept, Relaxed);
    ASKED.fetch_add(kept as u64, Relaxed);
}

/// Verify: ask X4 now, compare with the answer at `at`, leave X4's results on the stack: their count and whether they
/// agree. None after an error (the stack as it was).
pub(super) fn agrees(at: usize, state: LuaState) -> Option<(u64, bool)> {
    let (api, mut entry) = (API.get()?, ENTRIES[at].get());
    entry.given = true;
    ENTRIES[at].set(entry);
    let top = (api.gettop)(state);
    if (api.checkstack)(state, ARGS + 2 * RESULTS + 8) == 0 {
        return None;
    }
    let Some(count) = call(&api, state, &entry.question, NO_REF, top) else {
        (api.settop)(state, top);
        return None;
    };
    // the results lie above top + 1
    let mut same = count == entry.count;
    for i in 1..=count.min(entry.count) {
        (api.rawgeti)(state, REGISTRY, entry.results);
        (api.rawgeti)(state, -1, i);
        same &= value(&api, state, -1, 0) == value(&api, state, top + 1 + i, 0);
        (api.settop)(state, -3);
    }
    Some((count as u64, same))
}

/// Questions in use now.
pub(super) fn used() -> u64 {
    USED.load(Relaxed) as u64
}
