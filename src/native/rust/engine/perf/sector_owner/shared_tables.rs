//! Tables of the whole game: what hangs on a script's `global.$Name`. The script of a ship in an owned sector runs on its
//! owner's PC alone, and so does what it writes there, while scripts every PC runs read it. X4's own ship scripts do so
//! only for what a player is told. Mods do it for what matters: one puts its ships into a queue there that a mission
//! script works off, another keeps what it found out about ways (MEASURED in m65q-host and q66-first: what a trader
//! outside asked for was not the same on both PCs).
//! X4 does not know at a write where a table hangs. So it is seen from the other end: X4 reads `global.$Name` at one place
//! (`on_find`). A script that did so once is watched from then on. While one of an owned sector runs, what stands at each
//! place of a table or list is noted before the script changes it. When it is over, all of it is put back, and the names
//! are walked once: what is found below one is a table of the whole game, anything else is the script's own and gets its
//! new values again. What was written into a table of the whole game is told (`news::send`), and in that record's step
//! every PC writes it, the owner too.
//! So for scripts all PCs run such a table is the same at each step, also in a save. A script finds what it wrote itself
//! while it runs, and later once the record is done.
//! Two owners who write one place within that time: the later record stays, the same on every PC. Not told: a group, a
//! script, an order or a trade as a value, a table within a list, one list or value too long for a record; a table that a
//! script made, hung in there and still holds itself after a wait; names a script read before the game was loaded; what a
//! search within a range, or for a slot, puts to the end of such a list. What a dead pilot's scripts write in another PC's
//! sector is put back and not told.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::value_table::proposed as table;
use x4::data::value_table_node::proposed as node;
use x4::data::{value, value_list, value_text, value_vector};
use x4::{Address, Cell, Row, gate, image, lockstep, mem, os};

use super::commands::{Runs, tells};
use super::events::count;
use super::values::{self, Fresh, Maker, Reader, VALUE, Writer, is_half};
use super::wanted::x4s;
use super::wing_notes::{WRITE, WriteFn};
use super::{Decides, decides, gives, leave, lent, local, news};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::md::script_rng;

/// X4 looks for a name of the whole game: their tree, where the answer goes, the name, its hash first. That place.
pub(super) type FindFn = extern "C" fn(Address, Address, Address) -> Address;
/// What an expression gives, when it is of a kind: the expression, the frame, where it goes, the kind. Whether it is.
pub(super) type AskFn = extern "C" fn(Address, usize, Address, usize) -> u8;
/// The list an expression names, made when there is none: the expression, the frame.
pub(super) type ListFn = extern "C" fn(Address, usize) -> Address;
/// A value goes into a list: its values, where the answer goes, in front of which one, the value. The answer's place.
pub(super) type InsertFn = extern "C" fn(Address, Address, Address, Address) -> Address;
/// A value becomes an empty table.
type TableFn = extern "C" fn(Address) -> Address;
/// A value lets go what it held and holds what another one does.
type CopyFn = extern "C" fn(Address, Address) -> Address;
/// Two values are the same for a script.
type SameFn = extern "C" fn(Address, Address) -> u8;
/// A key stands before another one in a table; the last is 0.
type LessFn = extern "C" fn(Address, Address, u8) -> u8;
/// A value lets go what it holds.
type ReleaseFn = extern "C" fn(Address);
/// The values of a list get this many, the new ones empty.
type ResizeFn = extern "C" fn(Address, usize);

/// See `FindFn`,
pub(super) const FIND: u32 = 0x11_d1f0;
/// `AskFn`,
pub(super) const ASK: u32 = 0xcc_5fe0;
/// `ListFn`,
pub(super) const LIST: u32 = 0xd0_e650;
/// `InsertFn`,
pub(super) const INSERT: u32 = 0xd1_7ab0;
/// `TableFn`,
const TABLE: u32 = 0xcd_3c90;
/// `CopyFn`,
const COPY: u32 = 0xcc_d540;
/// `SameFn`
const SAME: u32 = 0xcc_9e50;
/// and `LessFn`.
const LESS: u32 = 0xcc_a610;
/// All of them with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &core::ffi::CStr); 8] = [
    (FIND, c"251de3d62cfa42bc552d3d9bc22968df5e64140f1bab2eef4f89f17fafe40eb8"),
    (ASK, c"46f1e3ed0f8794d2b9f2468ff6428b7b97974c96bb117f0794077f8c59726442"),
    (LIST, c"d2bbcc9da303e79429068e26d6b89cf8848a64f0aa618b83076d5864cd71830f"),
    (INSERT, c"1233af411c7adb163dbe2b0a95f260a08cbe0a437b20acc364cce44b38648aa1"),
    (TABLE, c"dbd7e242ad2ce1795b1a6664e43ff9aab6fe17fe1a5bbdb3bee7015b1751b7d3"),
    (COPY, c"83f8d80f21cf0f28487fbaf6c98ed0f366891d4a6b729a97f03f766c4491342c"),
    (SAME, c"da63e6d5dfea357192e81e1439e8d1b4484e2d59bde0bb407855395d99f34c30"),
    (LESS, c"810de74d4e8336d0b6d7b6a89ca861cd2548cca2c6ea45e3580450cb84d41c28"),
];

/// Where X4 names their tree to the one look-up of a script (`on_find`): `lea rcx, [rip + ..]`,
const NAMES_AT: u32 = 0xcd_7323;
/// how that begins,
const LOADS: [u8; 3] = [0x48, 0x8d, 0x0d];
/// and its bytes.
const LOAD: usize = 7;

/// The type of a value that is a word of the script language,
const KEYWORD: u32 = 0x18;
/// this word: `global`.
const GLOBAL: u32 = 0x1a2;
/// The type of X4's "none": who writes it takes the place away. No table holds one.
const GONE: u32 = 0x1a;
/// A text: its hash. Its letters stand behind it.
const HASH: usize = value_text::proposed::TEXT - 8;
/// A name of the whole game in X4's tree: its letters,
const NAME: usize = 0x28;
/// and its value.
const HELD: usize = 0x48;

/// The first word of what is told here, where other news has its `news::Ear` or `player_news`' words.
pub(super) const CODE: u32 = 5;
/// The second one: places of a table and what stands there,
pub(super) const PLACES: u32 = 1;
/// values that came to the end of a list,
pub(super) const CAME: u32 = 2;
/// the same, but for those that are in it already,
pub(super) const CAME_ONCE: u32 = 3;
/// values that are to go from a list, the first like it,
pub(super) const WENT: u32 = 4;
/// or all that a list holds.
pub(super) const WHOLE: u32 = 5;
/// Before a step on the way to a table: a key follows,
const BY_KEY: u32 = 1;
/// or a place in a list and how long the list is.
const BY_PLACE: u32 = 2;
/// Behind a key: a value follows,
const VALUE_IS: u32 = 1;
/// the place goes,
const PLACE_GOES: u32 = 2;
/// or it is an empty table, and what it holds is told next.
const TABLE_IS: u32 = 3;

/// Words of one piece of news, one less than there is room for.
const WORDS: usize = 255;
/// Steps from a name to a table, at most.
pub(super) const DEPTH: usize = 6;
/// Names one script reads, at most.
const NAMES: usize = 16;
/// Scripts and names that are watched, at most.
const WATCHED_MAX: usize = 128;
/// Places one script changes while it runs, at most.
const NOTES: usize = 1 << 12;
/// Tables and lists it makes, at most, and what of the lists for both is used; powers of two.
const BORN_MAX: usize = 1 << 12;
/// Values we hold meanwhile, at most.
const ROOM: usize = 1 << 14;
/// Tables and lists one script changes, at most; a power of two.
const TABLES: usize = 1 << 11;
/// Those that hang on a name of the whole game, at most.
const FOUND_MAX: usize = 128;
/// Values that are walked for one script, at most.
const WALKED_MAX: usize = 1 << 16;
/// Scripts that called each other, at most.
const SCOPES: usize = 16;
/// Values that came to the end of a list and are on their way.
const UNDER_WAY: usize = 32;

/// A value of X4's we hold: it counts us among those who do.
#[repr(C, align(16))]
struct Kept(Cell<[u64; 2]>);

impl Kept {
    /// Where it stands.
    fn at(&self) -> Address {
        Address::new(self.0.as_ptr().expose_provenance())
    }
}

/// What a script is about to change: a place of a table, or a list.
#[derive(Clone, Copy)]
struct Note {
    /// Its place in `KEPT`: the table or list, then of a place the key, what stood there and what stands there now, of a
    /// list its values.
    at: usize,
    /// None: a place. The values the list had.
    list: Option<usize>,
    /// What the list has now, once the script is over: where in `KEPT`, how many. None: there was no room for it.
    now: Option<(usize, usize)>,
    /// What came to the list came by an action that puts nothing in twice.
    once: bool,
    /// Its place in `INDEX`.
    index: usize,
    /// The script is over, and it is not as it was before.
    is_new: bool,
}

impl Note {
    /// None yet.
    const NONE: Self = Self { at: 0, list: None, now: None, once: false, index: 0, is_new: false };

    /// The table or list.
    fn whose(&self) -> Address {
        KEPT[self.at].at()
    }

    /// Of a place: its key,
    fn key(&self) -> Address {
        KEPT[self.at + 1].at()
    }

    /// what stood there,
    fn before(&self) -> Address {
        KEPT[self.at + 2].at()
    }

    /// and what stands there now.
    fn after(&self) -> Address {
        KEPT[self.at + 3].at()
    }

    /// What the list held.
    fn had(&self) -> &'static [Kept] {
        &KEPT[self.at + 1..][..self.list.unwrap_or(0)]
    }

    /// What it holds now.
    fn has(&self) -> &'static [Kept] {
        self.now.map_or(&[], |(at, count)| &KEPT[at..][..count])
    }

    /// The note once the script is over, with what is there now.
    fn over(self) -> Self {
        if self.list.is_none() {
            take(self.after(), place(self.whose(), self.key(), less));
            return Self { is_new: ident(self.before()) != ident(self.after()), ..self };
        }
        let (first, count) = cells(Address::new(payload(self.whose()) as usize));
        let own = Self { now: room(count).map(|at| (at, count)), ..self };
        own.has().iter().enumerate().for_each(|(i, held)| copy(held.at(), first.offset(i * VALUE)));
        Self { is_new: own.now.is_some() && own.change() != Change::None, ..own }
    }

    /// What the script did to the list.
    fn change(&self) -> Change {
        let of = |all: &'static [Kept]| all.iter().map(|own| ident(own.at()));
        Change::of(of(self.had()), of(self.has()))
    }
}

/// The script of an owned sector that is watched now.
struct Watched {
    /// The scope that ends it; 0: none is.
    scope: Cell<usize>,
    /// What it does is this PC's to tell.
    tells: Cell<bool>,
    /// The hash of the name of the script that wrote last while it runs: it, or one it called.
    last: Cell<u64>,
    /// The hashes of the names it read, now or before.
    names: Cell<[u64; NAMES]>,
    /// How many.
    named: Cell<usize>,
    /// How many of `NOTED`,
    noted: Cell<usize>,
    /// of `KEPT`
    kept: Cell<usize>,
    /// and of `BORN` are used.
    born: Cell<usize>,
}

/// See `Watched`.
static RUN: Watched = Watched {
    scope: Cell::new(0),
    tells: Cell::new(false),
    last: Cell::new(0),
    names: Cell::new([0; NAMES]),
    named: Cell::new(0),
    noted: Cell::new(0),
    kept: Cell::new(0),
    born: Cell::new(0),
};
/// See `Note`, in the order in which the script changed them.
static NOTED: [Cell<Note>; NOTES] = [const { Cell::new(Note::NONE) }; NOTES];
/// The values they hold.
static KEPT: [Kept; ROOM] = [const { Kept(Cell::new([0; 2])) }; ROOM];
/// Which note is about what, from 1, 0: none; at the next free place behind that of its number.
static INDEX: [Cell<usize>; 2 * NOTES] = [const { Cell::new(0) }; 2 * NOTES];
/// The tables and lists the script made: they are its own, whatever they hang on later. At the next free place.
static BORN: [Cell<usize>; 2 * BORN_MAX] = [const { Cell::new(0) }; 2 * BORN_MAX];
/// The scripts of ships and stations, by the hash of their names, and the names of the whole game each has read.
static READERS: [Cell<(u64, u64)>; WATCHED_MAX] = [const { Cell::new((0, 0)) }; WATCHED_MAX];
/// How many.
static READERS_USED: Cell<usize> = Cell::new(0);
/// X4's tree of the names of the whole game.
static TREE: Cell<usize> = Cell::new(0);
/// Lists told of an object that came to their end: the list, the object, its number among what this PC told.
static ON_THE_WAY: [Cell<(usize, u64, u32)>; UNDER_WAY] = [const { Cell::new((0, 0, 0)) }; UNDER_WAY];
/// The next one's place in it.
static NEXT: Cell<usize> = Cell::new(0);
/// The number of what this PC told last,
static TOLD_LAST: Cell<u32> = Cell::new(0);
/// and of what is done of it.
static DONE_LAST: Cell<u32> = Cell::new(0);
/// Something could not be written for the others.
static IS_REFUSED: Cell<bool> = Cell::new(false);

/// Scripts of owned sectors that were watched,
static RUNS: AtomicU64 = AtomicU64::new(0);
/// places and lists they changed,
static CHANGES: AtomicU64 = AtomicU64::new(0);
/// how many of those hung on no name of the whole game.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Pieces of news this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// There was no room among the records: no PC has it.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Values that can not be told: no PC has them.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Objects that were on their way to the end of a list already.
static TWICE: AtomicU64 = AtomicU64::new(0);
/// Something was too much for our lists: what a script wrote may stand on its owner's PC alone. None is expected.
static FULL: AtomicU64 = AtomicU64::new(0);
/// A script of an owned sector without a scope of its own: the same.
static LOOSE: AtomicU64 = AtomicU64::new(0);
/// Pieces done, on every PC the same,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and those whose table was not there any more, on no PC.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Every piece and its step: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Values walked, the most for one script.
static WALKED: AtomicU64 = AtomicU64::new(0);
/// Nanoseconds for what is done when a script is over.
static TIME_NS: AtomicU64 = AtomicU64::new(0);

/// X4's functions are the known ones, and so is where the names stand.
pub(super) fn prepared() -> bool {
    let is_known = |&(rva, digest): &(u32, &core::ffi::CStr)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    };
    if !CALLED.iter().all(is_known) || !image::mapped(NAMES_AT) {
        return false;
    }
    let load = image::address(NAMES_AT);
    if load.load_plain::<[u8; 3]>() != LOADS {
        return false;
    }
    let far = load.offset(LOADS.len()).load_plain::<i32>();
    TREE.set(load.offset(LOAD).value().wrapping_add_signed(far as isize));
    true
}

/// Another session begins.
pub(super) fn forget() {
    let_go();
    RUN.scope.set(0);
    READERS_USED.set(0);
    ON_THE_WAY.iter().for_each(|own| own.set((0, 0, 0)));
    TOLD_LAST.set(0);
    DONE_LAST.set(0);
    SUM.store(0, Relaxed);
}

/// The type of the value at `at`.
fn kind(at: Address) -> u32 {
    at.load_plain::<u32>()
}

/// What it holds.
fn payload(at: Address) -> u64 {
    at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>()
}

/// Type and payload, to compare: X4 leaves the bytes between them as they were.
fn raw(at: Address) -> (u32, u64) {
    (kind(at), payload(at))
}

/// It is the word `global`.
fn is_global(at: Address) -> bool {
    kind(at) == KEYWORD && payload(at) as u32 == GLOBAL
}

/// It is a table or a list.
fn is_store(at: Address) -> bool {
    matches!(kind(at), value::proposed::TYPE_TABLE | value::proposed::TYPE_LIST) && payload(at) != 0
}

/// The values of the list at `list`: the first, and how many.
fn cells(list: Address) -> (Address, usize) {
    let [first, last] = list.offset(value_list::proposed::VALUES).load_plain::<[usize; 2]>();
    (Address::new(first), last.saturating_sub(first) / VALUE)
}

/// The value at `at` is a list; null: there is no value.
pub(super) fn is_list(at: Address) -> bool {
    !at.is_null() && is_store(at) && kind(at) == value::proposed::TYPE_LIST
}

/// The values of the list the value at `at` holds; none: it is no list, or `at` is null.
pub(super) fn values_of(at: Address) -> impl Iterator<Item = Address> + Clone {
    let (first, count) = if is_list(at) { cells(Address::new(payload(at) as usize)) } else { (at, 0) };
    (0..count).map(move |i| first.offset(i * VALUE))
}

/// The value `held` comes to the end of the list the value `whose` holds, unless it is in it. How many are in it then.
pub(super) fn comes_once(whose: Address, held: Address) -> usize {
    let list = Address::new(payload(whose) as usize);
    change_list(CAME_ONCE, whose, list, held);
    cells(list).1
}

/// The places of the table at `own`: each key and what stands there, in X4's order.
pub(super) fn places(own: Address) -> impl Iterator<Item = (Address, Address)> + Clone {
    gives::nodes(own).map(|at| (at.offset(node::KEY), at.offset(node::HELD)))
}

/// The place in the tree with its anchor at `tree` of the name with this hash.
fn name_node(tree: Address, hash: u64) -> Option<Address> {
    if tree.is_null() { None } else { values::entry(tree, hash) }
}

/// Where X4 keeps what stands at `key` in `whose`, a table or `global`; None: there is no such place.
pub(super) fn place(
    whose: Address,
    key: Address,
    less: impl Fn(Address, Address) -> bool,
) -> Option<Address> {
    if is_global(whose) {
        let is_text = kind(key) == value::proposed::TYPE_TEXT;
        let hash = is_text.then(|| Address::new(payload(key) as usize).offset(HASH).load_plain::<u64>())?;
        return name_node(Address::new(TREE.get()), hash).map(|at| at.offset(HELD));
    }
    let anchor = Address::new(payload(whose) as usize).offset(table::ANCHOR);
    let mut at = anchor.offset(node::LEFT).load_plain::<Address>();
    let mut found = None;
    while !at.is_null() {
        let is_before = less(at.offset(node::KEY), key);
        if !is_before {
            found = Some(at);
        }
        at = at.offset(if is_before { node::RIGHT } else { node::LEFT }).load_plain::<Address>();
    }
    found.filter(|own| !less(key, own.offset(node::KEY))).map(|own| own.offset(node::HELD))
}

/// X4's order of keys.
fn less(a: Address, b: Address) -> bool {
    x4s::<LessFn>(LESS)(a, b, 0) != 0
}

/// `to` holds what `from` does.
fn copy(to: Address, from: Address) {
    x4s::<CopyFn>(COPY)(to, from);
}

/// `at` holds nothing any more.
fn release(at: Address) {
    if values::is_counted(kind(at)) {
        value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>()(at);
    }
    at.store_plain::<[u64; 2]>([0; 2]);
}

/// The list at `list` gets `count` values.
fn resize(list: Address, count: usize) {
    let resize = value_vector::proposed::function::RESIZE.as_c_fn::<ResizeFn>();
    resize(list.offset(value_list::proposed::VALUES), count);
}

/// The place `key` of `whose` holds what `held` does from now on, or goes.
fn write(whose: Address, key: Address, held: Address) {
    x4s::<WriteFn>(WRITE)(whose, key, held);
}

/// Room for `count` values we hold; None: there is none.
fn room(count: usize) -> Option<usize> {
    let at = RUN.kept.get();
    if at + count > ROOM {
        FULL.fetch_add(1, Relaxed);
        return None;
    }
    RUN.kept.set(at + count);
    Some(at)
}

/// One note more.
fn add(note: Note) {
    let at = RUN.noted.get();
    NOTED[at].set(note);
    INDEX[note.index].set(at + 1);
    RUN.noted.set(at + 1);
    count(&CHANGES);
}

/// What tells one value from another: its type and what it holds, of a text its hash, of a short one the four bytes X4
/// writes.
fn ident(key: Address) -> (u32, u64) {
    match raw(key) {
        (value::proposed::TYPE_TEXT | value::proposed::TYPE_TEXT_OTHER, text) => {
            (value::proposed::TYPE_TEXT, Address::new(text as usize).offset(HASH).load_plain::<u64>())
        }
        (kind, held) if is_half(kind) => (kind, held & u64::from(u32::MAX)),
        own => own,
    }
}

/// The place in `INDEX` for a note about `whose`, at `key` or, without one, the list: its own or a free one.
fn index(whose: Address, key: Option<Address>) -> usize {
    let own = (raw(whose), key.map(ident));
    let ((kind, held), (of, what)) = (own.0, own.1.unwrap_or((u32::MAX, 0)));
    let is_same = |note: Note| (raw(note.whose()), note.list.is_none().then(|| ident(note.key()))) == own;
    let mut at = lockstep::seed(u64::from(kind), held, u64::from(of), what, 0, 0) as usize % INDEX.len();
    while INDEX[at].get() != 0 && !is_same(NOTED[INDEX[at].get() - 1].get()) {
        at = (at + 1) % INDEX.len();
    }
    at
}

/// Room for a note that holds `count` values; None: there is none.
fn room_for(count: usize) -> Option<usize> {
    if RUN.noted.get() == NOTES {
        FULL.fetch_add(1, Relaxed);
        return None;
    }
    room(count)
}

/// The place in `BORN` of the table or list at `store`: its own or a free one.
fn born(store: usize) -> &'static Cell<usize> {
    let first = lockstep::mix(store as u64) as usize;
    let mut at = first % BORN.len();
    while BORN[at].get() != 0 && BORN[at].get() != store {
        at = (at + 1) % BORN.len();
    }
    &BORN[at]
}

/// The script made the table or list that `whose` holds.
fn is_born(whose: Address) -> bool {
    RUN.born.get() > 0 && born(payload(whose) as usize).get() != 0
}

/// The script writes `held` somewhere: nobody else holds that table or list yet, so it has just been made.
fn notes_new(held: Address) {
    let is_new = |own: Address| Address::new(payload(own) as usize).load_plain::<u32>() == 1;
    if is_store(held) && is_new(held) && RUN.born.get() < BORN_MAX && is_noted() {
        let place = born(payload(held) as usize);
        if place.get() == 0 {
            place.set(payload(held) as usize);
            RUN.born.bump();
        }
    }
}

/// The notes of the script that is watched.
fn notes() -> impl Iterator<Item = Note> + Clone {
    NOTED[..RUN.noted.get()].iter().map(Cell::get)
}

/// We are done with the notes and hold nothing any more.
fn let_go() {
    notes().for_each(|note| INDEX[note.index].set(0));
    if RUN.born.get() > 0 {
        BORN.iter().for_each(|own| own.set(0));
        RUN.born.set(0);
    }
    KEPT[..RUN.kept.get()].iter().for_each(|own| release(own.at()));
    RUN.kept.set(0);
    RUN.noted.set(0);
    RUN.named.set(0);
}

/// Something is owned, and this is the thread scripts run on.
fn is_on() -> bool {
    super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3
}

/// The hashes of the names of the scripts that run now, the innermost first.
fn scripts() -> impl Iterator<Item = u64> {
    script_rng::open_ai_scopes().take(SCOPES).map(|(_, _, script)| script)
}

/// What the scripts read so far.
fn readers() -> impl Iterator<Item = (u64, u64)> {
    READERS[..READERS_USED.get()].iter().map(Cell::get)
}

/// A script of an owned sector runs, and what it writes is noted: this one, or it was already.
fn is_watched() -> bool {
    RUN.scope.get() != 0 || begin()
}

/// See `is_watched`: from now on, when it is one.
fn begin() -> bool {
    let tells = match tells() {
        Runs::Everyone => return false,
        own => own == Runs::Here,
    };
    let is_owned = |context: usize| decides(local::context_sector(context)) != Decides::Everyone;
    let mut scopes = script_rng::open_ai_scopes().take(SCOPES);
    let innermost = scopes.next();
    let owned = innermost.into_iter().chain(scopes).filter(|own| is_owned(own.1)).last();
    let Some((scope, ..)) = owned.or(innermost) else {
        count(&LOOSE);
        return false;
    };
    RUN.scope.set(scope);
    RUN.tells.set(tells);
    RUN.last.set(0);
    count(&RUNS);
    true
}

/// The script that is watched reads the name with this hash, or did before.
fn reads(name: u64) {
    let (names, named) = (RUN.names.get(), RUN.named.get());
    if names[..named].contains(&name) {
        return;
    }
    if named == NAMES {
        return count(&FULL);
    }
    RUN.names.set_at(named, name);
    RUN.named.set(named + 1);
}

/// X4 looks for the name `name` of the whole game in the tree `tree`, for a script.
pub(super) extern "C" fn on_find(tree: Address, to: Address, name: Address) -> Address {
    if is_on() {
        let name = name.load_plain::<u64>();
        if let Some(script) = scripts().next() {
            if !readers().any(|own| own == (script, name)) {
                match READERS.get(READERS_USED.get()) {
                    Some(free) => {
                        free.set((script, name));
                        READERS_USED.bump();
                    }
                    None => count(&FULL),
                }
            }
            if is_watched() {
                reads(name);
            }
        }
    }
    x4s::<FindFn>(FIND)(tree, to, name)
}

/// The scripts that run now write something: note it when one of an owned sector has ever read a name of the whole game.
fn is_noted() -> bool {
    let is_reader = |own: u64| readers().any(|reader| reader.0 == own);
    let is_wanted = READERS_USED.get() > 0
        && is_on()
        && (RUN.scope.get() != 0 || scripts().any(is_reader))
        && is_watched();
    let last = scripts().next().unwrap_or(0);
    if is_wanted && RUN.last.get() != last {
        RUN.last.set(last);
        // It may hold a table since it ran before.
        scripts()
            .for_each(|own| readers().filter(|reader| reader.0 == own).for_each(|reader| reads(reader.1)));
    }
    is_wanted
}

/// A script is about to write `held` at the place `key` of `whose`, or, X4's "none", to take the place away.
pub(super) fn notes_place(whose: Address, key: Address, held: Address) {
    if kind(whose) == value::proposed::TYPE_LIST {
        notes_list(whose, false);
        return notes_new(held);
    }
    notes_new(held);
    let is_name = is_global(whose) && is_on() && is_watched();
    if is_name || is_store(whose) && is_noted() && !is_born(whose) {
        note_place(whose, key);
    }
}

/// What stands at the place `key` of `whose` before a script changes it.
fn note_place(whose: Address, key: Address) {
    let index = index(whose, Some(key));
    if INDEX[index].get() != 0 {
        return;
    }
    let Some(at) = room_for(4) else {
        return;
    };
    let note = Note { at, index, ..Note::NONE };
    copy(note.whose(), whose);
    copy(note.key(), key);
    take(note.before(), place(whose, key, less));
    add(note);
}

/// `to` holds what stands at `place`, or that there is no such place.
fn take(to: Address, place: Option<Address>) {
    release(to);
    match place {
        Some(from) => copy(to, from),
        None => to.store_plain::<[u64; 2]>([u64::from(GONE), 0]),
    }
}

/// A script is about to change the list that the value `whose` holds; `once`: it puts nothing in twice.
fn notes_list(whose: Address, once: bool) {
    if !is_store(whose) || !is_noted() || is_born(whose) {
        return;
    }
    let index = index(whose, None);
    if let Some(noted) = INDEX[index].get().checked_sub(1) {
        let note = NOTED[noted].get();
        return NOTED[noted].set(Note { once: note.once && once, ..note });
    }
    let (first, count) = cells(Address::new(payload(whose) as usize));
    let Some(at) = room_for(1 + count) else {
        return;
    };
    let note = Note { at, list: Some(count), once, index, ..Note::NONE };
    copy(note.whose(), whose);
    for (i, own) in note.had().iter().enumerate() {
        copy(own.at(), first.offset(i * VALUE));
    }
    add(note);
}

/// A script's action asks for the list it is to change. The action begins `BACK` bytes before the expression and says at
/// `ONCE` whether it puts nothing in twice; 0: it does not say.
pub(super) extern "C" fn on_ask<const BACK: usize, const ONCE: usize>(
    expression: Address,
    frame: usize,
    to: Address,
    wanted: usize,
) -> u8 {
    let is_there = x4s::<AskFn>(ASK)(expression, frame, to, wanted);
    if is_there != 0 && kind(to) == value::proposed::TYPE_LIST {
        notes_list(to, is_once::<BACK, ONCE>(expression));
    }
    is_there
}

/// A script's action asks for the table it is to empty: every place of it goes.
pub(super) extern "C" fn on_clear(expression: Address, frame: usize, to: Address, wanted: usize) -> u8 {
    let is_there = x4s::<AskFn>(ASK)(expression, frame, to, wanted);
    let is_table = is_there != 0 && kind(to) == value::proposed::TYPE_TABLE && is_store(to);
    if is_table && is_noted() && !is_born(to) {
        places(Address::new(payload(to) as usize)).for_each(|(key, _)| note_place(to, key));
    }
    is_there
}

/// See `on_ask`: X4 makes the list when there is none. What a search finds goes to a list's end the same way.
pub(super) extern "C" fn on_list<const BACK: usize, const ONCE: usize>(
    expression: Address,
    frame: usize,
) -> Address {
    let list = x4s::<ListFn>(LIST)(expression, frame);
    if !list.is_null() {
        notes_list(holds(value::proposed::TYPE_LIST, list).at(), is_once::<BACK, ONCE>(expression));
    }
    list
}

/// A value goes into a list, between two of its values.
pub(super) extern "C" fn on_insert(cells: Address, to: Address, before: Address, held: Address) -> Address {
    let list = Address::new(cells.value() - value_list::proposed::VALUES);
    notes_list(holds(value::proposed::TYPE_LIST, list).at(), false);
    x4s::<InsertFn>(INSERT)(cells, to, before, held)
}

/// See `on_ask`.
fn is_once<const BACK: usize, const ONCE: usize>(expression: Address) -> bool {
    ONCE != 0 && Address::new(expression.value() - BACK).offset(ONCE).load_plain::<u8>() != 0
}

/// A value that names the table or list at `own` and is not counted: X4 does not get it to keep.
fn holds(kind: u32, own: Address) -> Fresh {
    let mut held = Fresh::new();
    held.at().store_plain::<[u64; 2]>([u64::from(kind), own.value() as u64]);
    held
}

/// The scope `scope` ends, as it always does, also when X4 throws in it.
pub(super) fn script_ends(scope: usize) {
    if RUN.scope.get() != scope || scope == 0 {
        return;
    }
    RUN.scope.set(0);
    if RUN.noted.get() > 0 {
        let from = os::now_ns();
        settle();
        TIME_NS.fetch_add(os::now_ns().saturating_sub(from), Relaxed);
    }
    let_go();
}

/// The script is over: put back what it wrote, give it its own again, and tell the rest.
fn settle() {
    for noted in &NOTED[..RUN.noted.get()] {
        noted.set(noted.get().over());
    }
    let changed = notes().filter(|note| note.is_new);
    changed.clone().for_each(|note| put(&note, false));
    let found = Walk::all(changed.clone());
    WALKED.fetch_max(found.walked as u64, Relaxed);
    for note in changed.clone().filter(|note| found.path(note.whose()).is_none()) {
        count(&OWN);
        put(&note, true);
    }
    if !RUN.tells.get() {
        return;
    }
    let names = changed.clone().filter(|own| is_global(own.whose()));
    tell_places(&Path::of(Address::NULL), names.map(|own| (own.key(), own.after())));
    for path in PATHS[..found.found].iter().map(Cell::get) {
        let is_it = move |own: &Note| is_store(own.whose()) && payload(own.whose()) as usize == path.store;
        let own = changed.clone().filter(is_it);
        if let Some(list) = own.clone().find(|own| own.list.is_some()) {
            tell_list(&path, &list);
        }
        let places = own.filter(|own| own.list.is_none());
        tell_places(&path, places.map(|own| (own.key(), own.after())));
    }
}

/// What the note is about gets what stood there before the script, or (`now`) what stood there after it.
fn put(note: &Note, now: bool) {
    let whose = note.whose();
    if note.list.is_none() {
        return write(whose, note.key(), if now { note.after() } else { note.before() });
    }
    let held = if now { note.has() } else { note.had() };
    let list = Address::new(payload(whose) as usize);
    resize(list, held.len());
    let (first, _) = cells(list);
    held.iter().enumerate().for_each(|(i, own)| copy(first.offset(i * VALUE), own.at()));
}

/// A step on the way to a table: the key under which the next one stands, or its place in a list and how long that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// The key.
    Key(Address),
    /// The place, from 0, and the length.
    Place(usize, usize),
}

/// The way to a table or a list: the place of its name in X4's tree, none for the names themselves, and the steps.
#[derive(Clone, Copy, Debug)]
pub(super) struct Path {
    /// The name's place.
    name: Address,
    /// The table or list it leads to.
    store: usize,
    /// The steps.
    steps: [Step; DEPTH],
    /// How many.
    depth: usize,
}

impl Path {
    /// The way to what stands at the name at `name`.
    pub(super) const fn of(name: Address) -> Self {
        Self { name, store: 0, steps: [Step::Place(0, 0); DEPTH], depth: 0 }
    }

    /// One step further; None: it is too far.
    fn and(&self, step: Step) -> Option<Self> {
        let mut own = *self;
        *own.steps.get_mut(own.depth)? = step;
        own.depth += 1;
        Some(own)
    }

    /// The steps.
    pub(super) fn steps(&self) -> &[Step] {
        &self.steps[..self.depth]
    }
}

/// Where the way to a table or list of the notes stands in `PATHS`, from 1, 0: none yet. By the address of the table or
/// list, at the next free place.
static LOOKED: [Cell<(usize, usize)>; TABLES] = [const { Cell::new((0, 0)) }; TABLES];
/// The ways to those that hang on a name of the whole game.
static PATHS: [Cell<Path>; FOUND_MAX] = [const { Cell::new(Path::of(Address::NULL)) }; FOUND_MAX];

/// A walk from the names to the tables and lists of the notes.
pub(super) struct Walk {
    /// Ways found.
    found: usize,
    /// Tables and lists without one.
    left: usize,
    /// Values walked.
    pub(super) walked: usize,
}

impl Walk {
    /// All names the script read, for these notes.
    fn all(notes: impl Iterator<Item = Note>) -> Self {
        let mut own = Self::to(notes.map(|note| note.whose()).filter(|&whose| is_store(whose)).map(payload));
        let (names, named) = (RUN.names.get(), RUN.named.get());
        let tree = Address::new(TREE.get());
        for at in names[..named].iter().filter_map(|&name| name_node(tree, name)) {
            own.look(at.offset(HELD), Path::of(at));
        }
        if own.walked > WALKED_MAX {
            count(&FULL);
        }
        own
    }

    /// A walk to the tables and lists at `stores`, not begun.
    pub(super) fn to(stores: impl Iterator<Item = u64>) -> Self {
        LOOKED.iter().for_each(|own| own.set((0, 0)));
        let mut left = 0;
        for store in stores {
            match Self::entry(store as usize) {
                Some(free) if free.get().0 == 0 => {
                    free.set((store as usize, 0));
                    left += 1;
                }
                Some(_) => {}
                None => count(&FULL),
            }
        }
        Self { found: 0, left, walked: 0 }
    }

    /// The place for `store` in `LOOKED`: its own or a free one; None: all are taken.
    fn entry(store: usize) -> Option<&'static Cell<(usize, usize)>> {
        let first = lockstep::mix(store as u64) as usize;
        let mut each = (0..TABLES).map(|i| &LOOKED[(first.wrapping_add(i)) % TABLES]);
        each.find(|own| own.get().0 == store || own.get().0 == 0)
    }

    /// Look at the value at `at`, to which `path` leads, and at all it holds.
    pub(super) fn look(&mut self, at: Address, path: Path) {
        self.walked += 1;
        if !is_store(at) || self.left == 0 || self.walked > WALKED_MAX {
            return;
        }
        let store = Address::new(payload(at) as usize);
        if let Some(own) = Self::entry(store.value()).filter(|own| own.get() == (store.value(), 0)) {
            match PATHS.get(self.found) {
                Some(to) => {
                    to.set(Path { store: store.value(), ..path });
                    self.found += 1;
                    self.left -= 1;
                    own.set((store.value(), self.found));
                }
                None => count(&FULL),
            }
        }
        if kind(at) == value::proposed::TYPE_TABLE {
            for (key, held) in places(store) {
                if let Some(path) = path.and(Step::Key(key)) {
                    self.look(held, path);
                }
            }
        } else {
            let (first, count) = cells(store);
            for i in 0..count {
                if let Some(path) = path.and(Step::Place(i, count)) {
                    self.look(first.offset(i * VALUE), path);
                }
            }
        }
    }

    /// The way to the table or list that the value `whose` holds, or to `global`; None: the script's own.
    pub(super) fn path(&self, whose: Address) -> Option<Path> {
        if is_global(whose) {
            return Some(Path::of(Address::NULL));
        }
        let own = Self::entry(payload(whose) as usize)?.get();
        PATHS.get(own.1.checked_sub(1)?).filter(|_| own.0 as u64 == payload(whose)).map(Cell::get)
    }
}

/// See `IS_REFUSED`.
fn refuse(_: u32) {
    IS_REFUSED.set(true);
}

/// The words `write` writes; None: something in it can not be told.
fn measure(write: impl FnOnce(&mut Writer<'_>)) -> Option<usize> {
    IS_REFUSED.set(false);
    let mut out = Writer::new(&[], leave::key_told, refuse);
    write(&mut out);
    (!IS_REFUSED.get()).then(|| out.count())
}

/// What is told of the table or list `path` leads to: `what` it is, its number, the way.
fn head(out: &mut Writer<'_>, what: u32, number: u32, path: &Path) {
    out.word(CODE);
    out.word(what);
    out.word(number);
    let name = Some(path.name).filter(|own| !own.is_null()).and_then(|own| values::letters(own, NAME));
    out.letters(name.as_ref().map_or(&[], |name| name.bytes()));
    out.word(path.depth as u32);
    for step in path.steps() {
        match *step {
            Step::Key(key) => {
                out.word(BY_KEY);
                out.value(key);
            }
            Step::Place(at, count) => {
                out.word(BY_PLACE);
                out.word(at as u32);
                out.word(count as u32);
            }
        }
    }
}

/// It is a table whose places are told one by one.
fn is_new_table(at: Address) -> bool {
    kind(at) == value::proposed::TYPE_TABLE
        && payload(at) != 0
        && lent::name_of(Address::new(payload(at) as usize)).is_none()
}

/// A place of a table: its key and what stands there now.
fn pair(out: &mut Writer<'_>, (key, held): (Address, Address)) {
    if is_store(key) {
        refuse(kind(key)); // X4 orders such keys by their address
    }
    out.value(key);
    if kind(held) == GONE {
        out.word(PLACE_GOES);
    } else if is_new_table(held) {
        out.word(TABLE_IS);
    } else {
        out.word(VALUE_IS);
        out.value(held);
    }
}

/// The number of the next piece of news: who tells it, and which of theirs.
fn number() -> u32 {
    view_points::local_slot_now() << 24 | TOLD_LAST.get().wrapping_add(1) & 0xff_ffff
}

/// Tell `each` about the table or list `path` leads to, as many at once as there is room for. Whether anything was told.
fn tell<T: Copy>(
    what: u32,
    path: &Path,
    each: impl Iterator<Item = T> + Clone,
    write: impl Fn(&mut Writer<'_>, T),
) -> bool {
    let Some(first) = measure(|out| head(out, what, 0, path)) else {
        count(&REFUSED);
        return false;
    };
    let mut is_told = false;
    let words = |own: T| measure(|out| write(out, own)).filter(|&words| first + words <= WORDS);
    REFUSED.fetch_add(each.clone().filter(|&own| words(own).is_none()).count() as u64, Relaxed);
    let mut rest = each.filter(|&own| words(own).is_some());
    loop {
        let mut used = first;
        let fits = |own: &T| {
            used += words(*own).unwrap_or(0);
            used <= WORDS
        };
        let now = rest.clone().take_while(fits).count();
        if now == 0 {
            return is_told;
        }
        let number = number();
        TOLD_LAST.set(number & 0xff_ffff);
        let is_sent = news::send(|out| {
            head(out, what, number, path);
            rest.clone().take(now).for_each(|own| write(out, own));
        });
        count(if is_sent { &TOLD } else { &UNSENT });
        is_told |= is_sent;
        rest.by_ref().take(now).for_each(drop);
    }
}

/// Tell what stands at these places of the table `path` leads to, and all that new tables there hold.
fn tell_places(path: &Path, each: impl Iterator<Item = (Address, Address)> + Clone) {
    _ = tell(PLACES, path, each.clone(), pair);
    for (key, held) in each.filter(|own| is_new_table(own.1) && !is_store(own.0)) {
        match path.and(Step::Key(key)) {
            // The names themselves have no way: what stands at one begins its own.
            Some(_) if path.name.is_null() => tell_name(key, held),
            Some(further) => tell_table(&further, held),
            None => count(&REFUSED),
        }
    }
}

/// See `tell_places`: all of the table `held` holds.
fn tell_table(path: &Path, held: Address) {
    tell_places(path, places(Address::new(payload(held) as usize)));
}

/// See `tell_table`: it stands at the name `key`, a text, of the whole game. X4 does not have that place while the
/// script's table is not there, so it is written like one of X4's tree.
fn tell_name(key: Address, held: Address) {
    let mut place = NamePlace::new();
    let text = Address::new(payload(key) as usize);
    place.0[NAME / 8..HELD / 8]
        .copy_from_slice(&text.offset(value_text::proposed::TEXT).load_plain::<[u64; 4]>());
    tell_table(&Path::of(place.at()), held);
}

/// A place in X4's tree of names, as far as we read one.
#[repr(C, align(16))]
struct NamePlace([u64; HELD / 8]);

impl NamePlace {
    /// Nothing yet.
    const fn new() -> Self {
        Self([0; HELD / 8])
    }

    /// Where it stands.
    fn at(&self) -> Address {
        Address::new(core::ptr::from_ref(self).expose_provenance())
    }
}

/// What a script did to a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    /// Nothing.
    None,
    /// The values from here on came to its end.
    Came(usize),
    /// Some went, the others stayed in their order.
    Went,
    /// Anything else.
    Whole,
}

impl Change {
    /// From `had` to `has`.
    pub(super) fn of<T: PartialEq + Copy>(
        had: impl ExactSizeIterator<Item = T> + Clone,
        has: impl ExactSizeIterator<Item = T> + Clone,
    ) -> Self {
        let (before, after) = (had.len(), has.len());
        if before <= after && had.clone().eq(has.clone().take(before)) {
            return if before == after { Self::None } else { Self::Came(before) };
        }
        let mut stays = has.clone().peekable();
        had.for_each(|own| _ = stays.next_if_eq(&own));
        if stays.next().is_none() { Self::Went } else { Self::Whole }
    }
}

/// Tell what the script did to the list of `note`, to which `path` leads.
fn tell_list(path: &Path, note: &Note) {
    let (had, has) = (note.had(), note.has());
    let write = |out: &mut Writer<'_>, own: &Kept| out.value(own.at());
    match note.change() {
        Change::None => {}
        Change::Came(from) => {
            let list = payload(note.whose()) as usize;
            let what = if note.once { CAME_ONCE } else { CAME };
            let came = has[from..].iter().filter(move |own| !is_under_way(list, own.at()));
            TWICE.fetch_add((has.len() - from - came.clone().count()) as u64, Relaxed);
            if tell(what, path, came, write) {
                has[from..].iter().for_each(|own| goes_under_way(list, own.at()));
            }
        }
        Change::Went => {
            let mut stays = has.iter().peekable();
            let went =
                |own: &&'static Kept| stays.next_if(|other| ident(other.at()) == ident(own.at())).is_none();
            let mut gone = [None; WORDS];
            if had.len() - has.len() > gone.len() {
                count(&FULL);
            }
            had.iter().filter(went).zip(&mut gone).for_each(|(own, to)| *to = Some(own));
            _ = tell(WENT, path, gone.iter().map_while(|own| *own), write);
        }
        // Behind a first part only what came to its end can follow.
        Change::Whole => match measure(|out| has.iter().for_each(|own| write(out, own))) {
            Some(words) if words < WORDS / 2 => {
                let all = |out: &mut Writer<'_>, has: &[Kept]| has.iter().for_each(|own| write(out, own));
                _ = tell(WHOLE, path, core::iter::once(has), all);
            }
            _ => count(&REFUSED),
        },
    }
}

/// The object `held` was told for the end of `list` already, and that is not done yet: a script that looks whether it is
/// in the list does not find it.
fn is_under_way(list: usize, held: Address) -> bool {
    let is_this = |own: (usize, u64, u32)| (own.0, own.1) == (list, payload(held)) && own.2 > DONE_LAST.get();
    kind(held) == value::TYPE_COMPONENT && ON_THE_WAY.iter().map(Cell::get).any(is_this)
}

/// See `is_under_way`.
fn goes_under_way(list: usize, held: Address) {
    if kind(held) == value::TYPE_COMPONENT {
        let at = NEXT.get();
        ON_THE_WAY[at % UNDER_WAY].set((list, payload(held), TOLD_LAST.get()));
        NEXT.set(at.wrapping_add(1));
    }
}

/// Every PC: do what `from` says; what came of it, None when it says nothing.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let words = values::hash(from.0);
    let (what, number) = (from.word()?, from.word()?);
    if number >> 24 == view_points::local_slot_now() {
        DONE_LAST.set(number & 0xff_ffff);
    }
    let mut whose = Fresh::new();
    let whose = whose.at();
    let maker = Maker::of_x4(leave::runtime_of);
    let is_there = lead(&mut from, &maker, whose)?;
    let done = if is_there { &DONE } else { &MISSING };
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), words, u64::from(is_there), 0, 0), Relaxed);
    let is_whole = if is_there { change(what, &mut from, &maker, whose) } else { Some(()) };
    release(whose);
    is_whole.map(|()| {
        count(done);
        done
    })
}

/// `whose` holds the table or list `from` leads to; false: it is not there, or no table and no list any more.
fn lead(from: &mut Reader<'_>, maker: &Maker, whose: Address) -> Option<bool> {
    let name = from.letters()?;
    let steps = from.word()?;
    if name.is_empty() {
        whose.store_plain::<[u64; 2]>([u64::from(KEYWORD), u64::from(GLOBAL)]);
        return Some(true);
    }
    let mut at = name_node(Address::new(TREE.get()), values::hash(name)).map(|own| own.offset(HELD));
    for _ in 0..steps {
        let held = at.filter(|&own| is_store(own));
        if from.word()? == BY_KEY {
            let mut key = Fresh::new();
            maker.value(from, key.at())?;
            let is_table = |own: &Address| kind(*own) == value::proposed::TYPE_TABLE;
            at = held.filter(is_table).and_then(|own| place(own, key.at(), less));
            release(key.at());
        } else {
            let (own, long) = (from.word()? as usize, from.word()? as usize);
            let is_list = |own: &Address| kind(*own) == value::proposed::TYPE_LIST;
            let list = held.filter(is_list).map(|own| cells(Address::new(payload(own) as usize)));
            at = list
                .filter(|&(_, count)| count == long && own < count)
                .map(|(first, _)| first.offset(own * VALUE));
        }
    }
    let found = at.filter(|&own| is_store(own));
    if let Some(own) = found {
        copy(whose, own);
    }
    Some(found.is_some())
}

/// Do `what` to the table or list that `whose` holds, once more than X4 needs: it writes into none that nobody holds. An
/// object that is gone here is no key, and none that comes to a list or goes from one.
fn change(what: u32, from: &mut Reader<'_>, maker: &Maker, whose: Address) -> Option<()> {
    if (what == PLACES) != (is_global(whose) || kind(whose) == value::proposed::TYPE_TABLE) {
        return Some(()); // it is of another kind by now, on every PC
    }
    let list = Address::new(payload(whose) as usize);
    if what == WHOLE {
        resize(list, 0);
    }
    while !from.0.is_empty() {
        let mut held = Fresh::new();
        let held = held.at();
        maker.value(from, held)?;
        if what == PLACES {
            let mut stands = Fresh::new();
            let stands = stands.at();
            match from.word()? {
                VALUE_IS => maker.value(from, stands)?,
                TABLE_IS => _ = x4s::<TableFn>(TABLE)(stands),
                _ => stands.store_plain::<[u64; 2]>([u64::from(GONE), 0]),
            }
            if kind(held) != values::NOTHING {
                write(whose, held, stands);
            }
            release(stands);
        } else if kind(held) != values::NOTHING {
            change_list(what, whose, list, held);
        }
        release(held);
    }
    Some(())
}

/// The value `held` comes to the end of the list at `list`, which `whose` holds, or the first like it goes.
fn change_list(what: u32, whose: Address, list: Address, held: Address) {
    let (first, count) = cells(list);
    let mut same = (0..count).filter(|&i| x4s::<SameFn>(SAME)(first.offset(i * VALUE), held) != 0);
    match what {
        WENT => {
            if let Some(i) = same.next() {
                let mut place = holds(value::proposed::TYPE_INTEGER, Address::new(i + 1));
                write(whose, place.at(), holds(GONE, Address::NULL).at());
            }
        }
        CAME_ONCE if same.next().is_some() => {}
        _ => {
            resize(list, count + 1);
            copy(cells(list).0.offset(count * VALUE), held);
        }
    }
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_gt_runs", &RUNS),
        ("sown_gt_changes", &CHANGES),
        ("sown_gt_own", &OWN),
        ("sown_gt_told", &TOLD),
        ("sown_gt_unsent", &UNSENT),
        ("sown_gt_refused", &REFUSED),
        ("sown_gt_twice", &TWICE),
        ("sown_gt_full", &FULL),
        ("sown_gt_loose", &LOOSE),
        ("sown_gt_done", &DONE),
        ("sown_gt_missing", &MISSING),
        ("sown_gt_walked", &WALKED),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.u64("sown_gt_us", TIME_NS.load(Relaxed) / 1000);
    row.hex_u64("sown_gt_sum", SUM.load(Relaxed));
}
