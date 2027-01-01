//! A pilot who is told to attack somebody who is no enemy first makes them one, for himself, and asks in the same
//! breath whether he may shoot now. In an owned sector that change is a record's (`standing`), some steps later, and
//! the order would fail. So the scripts of the owner's sectors see it at once: such a person gets a second store of
//! standings, X4's own kind, with what the record is going to change, and has it for as long as one of these scripts
//! runs. Everything else on this PC sees the first one, as the other PCs do. The record changes that one, and the
//! second is thrown away. What only shoots (X4's own flight and fire between the scripts) waits for the record.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, memory, thread_state};
use x4::facts::CFn;
use x4::{Address, Cell, gate, image, registry, tls};

use super::events::count;
use super::{Decides, decides, local};

/// The passing standings of a person, in the person.
pub(super) const STORE: usize = 0x2f8;
/// Bytes of a store,
const BYTES: usize = 0x90;
/// and the words that point to a list of their own while it is empty: the lasting standings, the passing ones.
const LISTS: [usize; 2] = [2, 10];
/// In a store: how many lasting standings there are,
const LASTING: usize = 0x38;
/// the first of the passing ones, a tree,
const FIRST: usize = 0x58;
/// and in one of these the two below it
const BELOW: usize = 8;
/// and whom it is about.
const ABOUT: usize = 0x20;

/// X4's allocator: bytes, three words nobody reads, the alignment.
type AllocateFn = extern "C" fn(usize, u64, u64, u64, u32) -> Address;
/// A store, the person's runtime ID, a faction, the standing, how fast it fades, after how long, the game time.
type SetFn = extern "C" fn(Address, u64, Address, f32, f32, f64, f64);
/// A store, a faction.
type EraseFn = extern "C" fn(Address, Address);
/// A store, a faction, the game time, what it says when there is none. The standing.
type ValueFn = extern "C" fn(Address, Address, f64, f32) -> f32;
/// A store, how fast it fades (out), in how long (out), a faction. Whether there is one.
type RestFn = extern "C" fn(Address, *mut f32, *mut f64, Address) -> u8;
/// A store, whether its memory goes too.
type EndFn = extern "C" fn(Address, u32) -> Address;

/// X4's functions we call, with the SHA-256 of their first 16 bytes. See `SetFn`,
const SET: (u32, &CStr) = (0x58_3ac0, c"6121ba7cfa1833efc4c00f276890cbc6252d4e2a526454d4e37ecdc991cd2566");
/// `EraseFn`,
const ERASE: (u32, &CStr) = (0x46_67b0, c"7b7909970a4f3f31ddd4aa541a2fc50d84de0b9c400ef7656a9f9e3a5adcee87");
/// `ValueFn`
const VALUE: (u32, &CStr) = (0x47_5650, c"04d853b4f365c8e91fd74651013714141876e3cad9e7acf840b43d64ca11292e");
/// and `RestFn`.
const REST: (u32, &CStr) = (0x58_39a0, c"450a4d82009c6084190c5e7215732595323878d670541976d74caa6be91db871");
/// All of them.
pub(super) const CALLED: [(u32, &CStr); 4] = [SET, ERASE, VALUE, REST];
/// Where X4 takes the table of a store's functions from: `lea rax, [rip + how far]`.
const TABLE_AT: u32 = 0x55_6526;
/// What `ValueFn` says of a faction without one: no standing is that low.
const NO_STANDING: f32 = -2.0;

/// People at once, at most.
const PEOPLE: usize = 16;
/// Factions a store is looked through for, at most.
const FACTIONS: usize = 64;

/// What becomes of a standing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Change {
    /// It is this, fades so fast, and begins to after so long.
    Set(f32, f32, f64),
    /// It is over.
    Over,
}

/// A person with a second store.
#[derive(Clone, Copy)]
struct Ahead {
    /// The person's runtime ID; 0: this place is free.
    runtime: u64,
    /// The second store,
    own: Address,
    /// and X4's, while the person has the second; NULL is one of X4's too: it has none.
    x4s: Address,
    /// The person has the second one now.
    is_in: bool,
    /// The step the last record about it was told in.
    told: u64,
}

impl Ahead {
    /// Nobody.
    const NOBODY: Self = Self { runtime: 0, own: Address::NULL, x4s: Address::NULL, is_in: false, told: 0 };
}

/// Everybody who has one.
static ALL: [Cell<Ahead>; PEOPLE] = [const { Cell::new(Ahead::NOBODY) }; PEOPLE];
/// There is somebody.
static ANY: AtomicBool = AtomicBool::new(false);
/// The outermost scope of the script that runs now, when it is of a sector this PC decides for; 0: none.
static SCOPE: Cell<usize> = Cell::new(0);
/// Second stores made.
pub(super) static MADE: AtomicU64 = AtomicU64::new(0);
/// Changes a script did not see at once: too many people, or a store that is not as we know it.
pub(super) static LATER: AtomicU64 = AtomicU64::new(0);

/// X4's function `called`.
fn x4s<F: CFn>(called: (u32, &CStr)) -> F {
    image::address(called.0).as_c_fn::<F>().expect("sector_owner: a passing standing")
}

/// The game time; None: this thread has none.
pub(super) fn now() -> Option<f64> {
    let block = tls::x4_block();
    (!block.is_null()).then(|| block.offset(thread_state::GAME_TIME).load_plain::<f64>())
}

/// What `store` says of `faction`, how fast that fades and in how long. None: nothing.
pub(super) fn said(store: Address, faction: Address, now: f64) -> Option<(f32, f32, f64)> {
    if store.is_null() {
        return None;
    }
    let value = x4s::<ValueFn>(VALUE)(store, faction, now, NO_STANDING);
    let (mut fades, mut rest) = (0.0f32, 0.0f64);
    let is_there = value > NO_STANDING && x4s::<RestFn>(REST)(store, &mut fades, &mut rest, faction) != 0;
    is_there.then_some((value, fades, rest))
}

/// X4's store of `person` has no passing standing of `faction` from now on, and nobody hears of it.
pub(super) fn wipe(person: Address, faction: Address) {
    let store = person.offset(STORE).load_plain::<Address>();
    if !store.is_null() {
        x4s::<EraseFn>(ERASE)(store, faction);
    }
}

/// End `store`, as X4 does with a person's.
pub(super) fn end(store: Address) {
    if !store.is_null() {
        let table = store.load_plain::<Address>();
        table.load_plain::<Address>().as_c_fn::<EndFn>().expect("sector_owner: a store's table")(store, 1);
    }
}

/// The person with the runtime ID `runtime`.
fn person(runtime: u64) -> Option<Address> {
    registry::find(runtime).map(Address::of)
}

/// The table of a store's functions, out of X4's own instruction.
fn table() -> Option<Address> {
    let at = image::address(TABLE_AT);
    let [a, b, c, far @ ..] = at.read::<[u8; 7]>()?;
    ([a, b, c] == [0x48, 0x8d, 0x05]).then(|| {
        Address::new(at.value().wrapping_add(7).wrapping_add_signed(i32::from_le_bytes(far) as isize))
    })
}

/// The words of an empty store at `at`, as X4 makes one.
pub(super) fn empty(at: usize, table: usize) -> [usize; BYTES / 8] {
    let mut words = [0; BYTES / 8];
    words[0] = table;
    for list in LISTS {
        // Its first and its last are the list itself.
        words[list] = at + list * 8;
        words[list + 4] = at + list * 8;
    }
    words
}

/// The factions the passing standings of `store` are about, and how many. None: there are more, or it is no tree.
pub(super) fn factions(store: Address) -> Option<([Address; FACTIONS], usize)> {
    let mut nodes = [Address::NULL; FACTIONS];
    let mut found = 0;
    let mut below = [store.offset(FIRST).read::<Address>()?, Address::NULL];
    for next in 0.. {
        for node in below.into_iter().filter(|node| !node.is_null()) {
            *nodes.get_mut(found)? = node;
            found += 1;
        }
        if next == found {
            break;
        }
        below = nodes[next].offset(BELOW).read::<[Address; 2]>()?;
    }
    for node in &mut nodes[..found] {
        *node = node.offset(ABOUT).read::<Address>()?;
    }
    Some((nodes, found))
}

/// A second store that says what `store` says now. None: X4 has no room, or `store` holds lasting standings.
fn copy(store: Address, runtime: u64, now: f64) -> Option<Address> {
    let table = table()?;
    let (about, found) = if store.is_null() {
        ([Address::NULL; FACTIONS], 0)
    } else {
        store.offset(LASTING).read::<u64>().filter(|&count| count == 0)?;
        factions(store)?
    };
    let own = memory::function::ALLOCATE.as_c_fn::<AllocateFn>()(BYTES, 0, 0, 0, 16);
    if own.is_null() {
        return None;
    }
    own.store_plain::<[usize; BYTES / 8]>(empty(own.value(), table.value()));
    for faction in &about[..found] {
        if let Some((value, fades, rest)) = said(store, *faction, now) {
            x4s::<SetFn>(SET)(own, runtime, *faction, value, fades, rest, now);
        }
    }
    MADE.fetch_add(1, Relaxed);
    Some(own)
}

/// Another session begins: X4 has thrown everybody away.
pub(super) fn forget() {
    ALL.iter().for_each(|own| own.set(Ahead::NOBODY));
    ANY.store(false, Relaxed);
    SCOPE.set(0);
}

/// Everybody who has one, with the place.
fn each() -> impl Iterator<Item = (&'static Cell<Ahead>, Ahead)> {
    ALL.iter().map(|at| (at, at.get())).filter(|(_, own)| own.runtime != 0)
}

/// Give the person of `at` the second store, or X4's back. A person who is gone loses the place: X4 ended the store it
/// had with it, and the other one ends here.
fn put(at: &Cell<Ahead>, is_in: bool) {
    let mut own = at.get();
    if own.is_in == is_in {
        return;
    }
    let Some(person) = person(own.runtime) else {
        end(if own.is_in { own.x4s } else { own.own });
        at.set(Ahead::NOBODY);
        return;
    };
    let store = person.offset(STORE);
    if is_in {
        own.x4s = store.load_plain::<Address>();
        store.store_plain::<Address>(own.own);
    } else {
        // X4 may have made it another one.
        own.own = store.load_plain::<Address>();
        store.store_plain::<Address>(own.x4s);
    }
    own.is_in = is_in;
    at.set(own);
}

/// All of them, if there are any.
fn put_all(is_in: bool) {
    if ANY.load(Relaxed) {
        each().for_each(|(at, _)| put(at, is_in));
    }
}

/// X4 begins a script, see `script_begins` of the module above: one of a sector this PC decides for sees what is to
/// come.
pub(super) fn script_begins(scope: usize, context: usize) {
    if context != 0 && decides(local::context_sector(context)) == Decides::Here {
        SCOPE.set(scope);
        put_all(true);
    }
}

/// The scope `scope` ends: that script is over, or only a part within it.
pub(super) fn script_ends(scope: usize) {
    if SCOPE.get() == scope {
        SCOPE.set(0);
        put_all(false);
    }
}

/// A script of an owner's sector changes what `person` thinks of `faction`, and the record of it was told in this step.
/// The scripts of these sectors see it from now on.
pub(super) fn sees(person: Address, faction: Address, change: Change, now: f64) {
    if !change_now(person, faction, change, now).unwrap_or(false) {
        count(&LATER);
    }
}

/// See `sees`. False or None: it was not possible.
fn change_now(person: Address, faction: Address, change: Change, now: f64) -> Option<bool> {
    let runtime = person.offset(component::RUNTIME_ID.offset).read::<u64>().filter(|&own| own != 0)?;
    let known = each().find(|(_, own)| own.runtime == runtime).map(|(at, _)| at);
    let at = match known {
        Some(at) => at,
        None => {
            let free = ALL.iter().find(|at| at.get().runtime == 0)?;
            let own = copy(person.offset(STORE).read::<Address>()?, runtime, now)?;
            free.set(Ahead { runtime, own, ..Ahead::NOBODY });
            ANY.store(true, Relaxed);
            free
        }
    };
    let mut own = at.get();
    own.told = gate::tick();
    at.set(own);
    let store = if own.is_in { person.offset(STORE).load_plain::<Address>() } else { own.own };
    if store.is_null() {
        return Some(false);
    }
    match change {
        Change::Set(value, fades, rest) => {
            x4s::<SetFn>(SET)(store, runtime, faction, value, fades, rest, now);
        }
        Change::Over => x4s::<EraseFn>(ERASE)(store, faction),
    }
    if SCOPE.get() != 0 {
        put(at, true);
    }
    Some(true)
}

/// This PC's record told in step `told` is done now: who has a second store because of it has X4's alone again.
pub(super) fn is_over(told: u64) {
    if !ANY.load(Relaxed) {
        return;
    }
    for (at, own) in each().filter(|(_, own)| own.told <= told) {
        put(at, false);
        if at.get().runtime == own.runtime {
            end(at.get().own);
            at.set(Ahead::NOBODY);
        }
    }
    ANY.store(each().next().is_some(), Relaxed);
}

/// Run X4's own change of `person` on X4's store.
pub(super) fn on_x4s(person: Address, run: impl FnOnce()) {
    let runtime = person.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let at = if ANY.load(Relaxed) {
        each().find(|(_, own)| own.runtime == runtime && own.is_in).map(|(at, _)| at)
    } else {
        None
    };
    if let Some(at) = at {
        put(at, false);
    }
    run();
    if let Some(at) = at {
        put(at, true);
    }
}
