//! A PC that joins a running session reads a save of it, and X4 gives each loaded order, trade, build task, fleet unit
//! and operation the next free number: another one than it has on the PCs that play, and an owner tells orders and
//! build tasks by number. The save holds the numbers these things have there. So here each gets the one from the
//! file, just before X4 notes which loaded thing is which: all that names it, in the file and later, finds it by that
//! number. While the file is read, new numbers come from a spare bank, which X4 itself would reach after 196,608
//! numbers in use at once. So nothing without a number in the file can sit on one that the file wants, and what still
//! has a spare number at the end is something only this PC has: then `end` says no, and sharing stays over as without
//! this module. MEASURED, a save of 27,567 numbers: X4 gave 27,582 in its load. Only a PC that joins does this
//! (`arm`). At a Resync all PCs read one save, and X4's own numbers are the same.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::order_registry;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, image};

use super::numbers::{
    self, FIRST, GENERATIONS, LAST, LOCK, OWN_BANK, OWN_FIRST, OWN_LAST, UNUSED, USED, Words, bank_of, entry,
    generation, group, in_use,
};
use crate::determinism::creation::id_maps::x4_needs::{
    BANK_ARRAY, BANK_BYTES, BANK_SLOTS, GROUP_FLAGS, GROUP_GENERATIONS, INSERTS, SLOT_BITS,
};

/// The bank new numbers come from while a file is read: the last one before this PC's own (`OWN_BANK`).
const SPARE_BANK: usize = OWN_BANK - 1;
/// Its first number.
const SPARE_FIRST: u32 = SPARE_BANK as u32 * BANK_SLOTS + 1;
/// Its last number.
const SPARE_LAST: u32 = SPARE_FIRST + BANK_SLOTS - 1;
/// Where a thing with a number keeps it.
const NUMBER: usize = 8;
/// The bits of a number: which one, and how often it was given before.
const HANDLE_BITS: u32 = SLOT_BITS + 16;
/// How many classes of things without a number in the file are named.
const CLASSES: usize = 4;

/// The reading of one file.
pub(super) struct Filing {
    /// The memory of the spare bank; 0: none yet.
    spare: AtomicUsize,
    /// Things that have their number from the file.
    placed: AtomicU64,
    /// Things whose number in the file another one had already.
    twice: AtomicU64,
    /// Things that could not get it: X4 had not given them a spare number, or the file's is none.
    strange: AtomicU64,
    /// Things that still have a spare number at the end.
    left: AtomicU64,
    /// Things that had their number from the file and are gone again at the end: on the PCs that play they are there.
    gone: AtomicU64,
    /// The classes of these, the first few: where their function tables stand.
    classes: Cell<[u32; CLASSES]>,
}

impl Filing {
    /// Nothing read yet.
    pub(super) const fn new() -> Self {
        Self {
            spare: AtomicUsize::new(0),
            placed: AtomicU64::new(0),
            twice: AtomicU64::new(0),
            strange: AtomicU64::new(0),
            left: AtomicU64::new(0),
            gone: AtomicU64::new(0),
            classes: Cell::new([0; CLASSES]),
        }
    }

    /// Another file: nothing is counted yet.
    fn forget(&self) {
        for count in [&self.placed, &self.twice, &self.strange, &self.left, &self.gone] {
            count.store(0, Relaxed);
        }
        self.classes.set([0; CLASSES]);
    }

    /// Placed, twice, strange, left, gone.
    pub(super) fn counts(&self) -> [u64; 5] {
        [&self.placed, &self.twice, &self.strange, &self.left, &self.gone].map(|count| count.load(Relaxed))
    }

    /// The classes of the things that still had a spare number at the end, the first few; 0: no more.
    pub(super) fn classes(&self) -> [u32; CLASSES] {
        self.classes.get()
    }

    /// The old world is gone and nothing of the new one is there: `map` gives numbers of the spare bank from now on.
    /// False: X4 uses that bank itself, or there is no memory.
    pub(super) fn begin(&self, map: Address, memory: impl FnOnce() -> usize) -> bool {
        let word = bank_word(map, SPARE_BANK);
        if word.load_plain::<usize>() != 0 {
            return false;
        }
        if self.spare.load(Relaxed) == 0 {
            self.spare.store(memory(), Relaxed);
        }
        let bank = self.spare.load(Relaxed);
        if bank == 0 {
            return false;
        }
        word.store_plain::<usize>(bank);
        for number in SPARE_FIRST..=SPARE_LAST {
            let (group, which) = group(map, number);
            if which == 0 {
                group.offset(GROUP_GENERATIONS).store_plain::<[u32; 2]>([0, 0]);
            }
            let before = if number == SPARE_FIRST { 0 } else { number - 1 };
            let after = if number == SPARE_LAST { 0 } else { number + 1 };
            group.offset(which * 8).store_plain::<[u32; 2]>([before, after]);
        }
        let mut words = words(map);
        (words[FIRST], words[LAST], words[UNUSED]) = (SPARE_FIRST, SPARE_LAST, BANK_SLOTS);
        set_words(map, words);
        true
    }

    /// `object`, which X4 has just given a spare number, has the number `wanted` of the file from now on. `bank` sees
    /// to it that a bank is there. False: it keeps the spare one.
    pub(super) fn place(
        &self,
        map: Address,
        object: Address,
        wanted: u64,
        bank: impl FnOnce(usize) -> bool,
    ) -> bool {
        let number_at = object.offset(NUMBER);
        let (spare, number) = (slot(number_at.load_plain::<u64>()), slot(wanted));
        let has_spare = (SPARE_FIRST..=SPARE_LAST).contains(&spare)
            && in_use(map, spare)
            && entry(map, spare).load_plain::<usize>() == object.value();
        let is_number = number != 0 && wanted >> HANDLE_BITS == 0;
        let of = (number.wrapping_sub(1) / BANK_SLOTS) as usize;
        if !has_spare || !is_number || of == SPARE_BANK || !bank(of) {
            self.strange.fetch_add(1, Relaxed);
            return false;
        }
        if in_use(map, number) {
            self.twice.fetch_add(1, Relaxed);
            return false;
        }
        mark(map, number, (wanted >> SLOT_BITS) as u16, bits(map, spare));
        entry(map, number).store_plain::<usize>(object.value());
        number_at.store_plain::<u64>(wanted);
        take_back(map, spare);
        self.placed.fetch_add(1, Relaxed);
        true
    }

    /// The file is read. All free numbers of X4's banks are in the list again, in rising order, and the spare bank is
    /// out of it when nothing has a number there. True: each loaded thing has the file's number, and nothing else has
    /// one.
    pub(super) fn end(&self, map: Address, class: impl Fn(usize) -> u32) -> bool {
        let mut classes = [0; CLASSES];
        let mut left = 0;
        for number in (SPARE_FIRST..=SPARE_LAST).filter(|&number| in_use(map, number)) {
            left += 1;
            let its = class(entry(map, number).load_plain::<usize>());
            if let Some(room) = classes.iter_mut().find(|room| **room == 0 || **room == its) {
                *room = its;
            }
        }
        let own = (OWN_FIRST..=OWN_LAST).filter(|_| bank_of(map, OWN_FIRST) != 0);
        let there = (1..SPARE_FIRST).filter(|&number| bank_of(map, number) != 0).chain(own);
        let there = there.filter(|&number| in_use(map, number)).count() as u64;
        let gone = self.placed.load(Relaxed).saturating_sub(there);
        self.gone.store(gone, Relaxed);
        self.left.store(left, Relaxed);
        self.classes.set(classes);
        if left == 0 {
            bank_word(map, SPARE_BANK).store_plain::<usize>(0);
        }
        link_free(map, left as u32);
        left == 0 && gone == 0 && self.strange.load(Relaxed) == 0
    }
}

/// Which number `handle` is, without how often it was given.
fn slot(handle: u64) -> u32 {
    handle as u32 & ((1 << SLOT_BITS) - 1)
}

/// The word of bank `bank` in `map`.
fn bank_word(map: Address, bank: usize) -> Address {
    map.offset(BANK_ARRAY + bank * 8)
}

/// The list's counts and ends.
fn words(map: Address) -> Words {
    map.offset(INSERTS).load_plain::<Words>()
}

/// See `words`.
fn set_words(map: Address, words: Words) {
    map.offset(INSERTS).store_plain::<Words>(words);
}

/// The four bits of `number`: it is in use, it is a trade's, and two X4 does not set. Who asks X4 for a trade gets
/// nothing when the second is missing, and X4 sets it before it notes the loaded trade.
fn bits(map: Address, number: u32) -> u32 {
    let (group, which) = group(map, number);
    group.offset(GROUP_FLAGS).load_plain::<u32>() >> (0x10 + which * 4) & 0xf
}

/// `number` was given `times` times before, and has these `bits` (0: it is free).
fn mark(map: Address, number: u32, times: u16, bits: u32) {
    let (group, which) = group(map, number);
    group.offset(GROUP_GENERATIONS + which * 2).store_plain::<u16>(times);
    let (flags, at) = (group.offset(GROUP_FLAGS), 0x10 + which * 4);
    let others = flags.load_plain::<u32>() & !(0xf << at);
    flags.store_plain::<u32>(others | bits << at);
}

/// The spare `number` is the next one again: so its bank never ends. Who still has its handle finds nobody.
fn take_back(map: Address, number: u32) {
    let mut words = words(map);
    mark(map, number, generation(map, number).wrapping_add(1) as u16, 0);
    entry(map, number).store_plain::<[u32; 2]>([0, words[FIRST]]);
    match words[FIRST] {
        0 => words[LAST] = number,
        first => entry(map, first).store_plain::<u32>(number),
    }
    words[FIRST] = number;
    words[UNUSED] = words[UNUSED].wrapping_add(1);
    set_words(map, words);
}

/// The free numbers of X4's own banks, in rising order, are the list again; `more` numbers of another bank are in use.
fn link_free(map: Address, more: u32) {
    let mut words = words(map);
    (words[FIRST], words[LAST], words[UNUSED], words[USED]) = (0, 0, 0, more);
    for number in 1..SPARE_FIRST {
        if bank_of(map, number) == 0 {
            continue;
        }
        words[GENERATIONS] = words[GENERATIONS].max(generation(map, number));
        if in_use(map, number) {
            words[USED] += 1;
            continue;
        }
        entry(map, number).store_plain::<[u32; 2]>([words[LAST], 0]);
        match words[LAST] {
            0 => words[FIRST] = number,
            last => entry(map, last).offset(4).store_plain::<u32>(number),
        }
        words[LAST] = number;
        words[UNUSED] += 1;
    }
    set_words(map, words);
}

/// One of X4's texts: its letters, or where they stand when they are more than `SHORT`; how many; room for how many.
const TEXT_LENGTH: usize = 0x10;
/// See `TEXT_LENGTH`.
const TEXT_ROOM: usize = 0x18;
/// See `TEXT_LENGTH`.
const SHORT: usize = 15;
/// The longest number: "[0x", sixteen digits, "]".
const LONGEST: usize = 20;

/// The number that X4's text at `text` is, as X4 reads it: "[0x1f]"; 0: none.
pub(super) fn number_in(text: Address) -> u64 {
    let length = text.offset(TEXT_LENGTH).load_plain::<usize>();
    let is_far = text.offset(TEXT_ROOM).load_plain::<usize>() > SHORT;
    if !(5..=LONGEST).contains(&length) {
        return 0;
    }
    let letters = if is_far { Address::new(text.load_plain::<usize>()) } else { text };
    let mut read = [0u8; LONGEST];
    for (at, letter) in read[..length].iter_mut().enumerate() {
        *letter = letters.offset(at).load_plain::<u8>();
    }
    let digits = read[..length].strip_prefix(b"[0x").and_then(|rest| rest.strip_suffix(b"]"));
    digits
        .and_then(|digits| {
            digits.iter().try_fold(0u64, |number, &digit| {
                Some(number << 4 | u64::from(char::from(digit).to_digit(16)?))
            })
        })
        .unwrap_or(0)
}

/// Where a node of the file keeps its attributes: in itself, or where its first word says when they are more than four.
const ATTRIBUTES: usize = 0x18;
/// The room for them: 4 is that in the node.
const ATTRIBUTES_ROOM: usize = 0xb8;
/// How many there are.
const ATTRIBUTES_COUNT: usize = 0xc0;
/// The bytes of one: its name's number, then its text.
const ATTRIBUTE: usize = 0x28;
/// See `ATTRIBUTE`.
const ATTRIBUTE_TEXT: usize = 8;
/// The number of the name "id", in both builds of X4.
const ID: u32 = 0x1fe;

/// The number a node of the file has as its "id"; 0: none.
pub(super) fn number_of(node: Address) -> u64 {
    let own = node.offset(ATTRIBUTES);
    let is_far = node.offset(ATTRIBUTES_ROOM).load_plain::<usize>() != 4;
    let first = if is_far { Address::new(own.load_plain::<usize>()) } else { own };
    (0..node.offset(ATTRIBUTES_COUNT).load_plain::<usize>())
        .map(|i| first.offset(i * ATTRIBUTE))
        .find(|attribute| attribute.load_plain::<u32>() == ID)
        .map_or(0, |attribute| number_in(attribute.offset(ATTRIBUTE_TEXT)))
}

/// The file being read.
static FILING: Filing = Filing::new();
/// How far a joining PC's load is.
static STATE: AtomicU32 = AtomicU32::new(IDLE);
/// No file is read that this module has to do with.
const IDLE: u32 = 0;
/// The next load is a joining PC's.
const ARMED: u32 = 1;
/// It runs, and new numbers are spare ones.
const READING: u32 = 2;
/// What `end` said of the last file.
static WORD: AtomicBool = AtomicBool::new(false);

/// `read_order_id(object, text)`: X4 notes that the loaded order or trade `object` is the one with that number in the
/// file.
const NOTE: u32 = 0x47_3670;
/// The makers of a build task, a fleet unit, an operation out of the file; X4 notes the first two behind these calls.
const TASK: u32 = 0x3a_afc0;
/// See `TASK`.
const UNIT: u32 = 0x56_9c00;
/// See `TASK`.
const OPERATION: u32 = 0x6e_b650;

/// See `NOTE`.
type NoteFn = extern "C" fn(Address, Address) -> u8;
/// See `TASK`: its memory and the node; the thing.
type MakeFn = extern "C" fn(Address, Address) -> Address;
/// See `OPERATION`: the node; the thing, or nothing.
type OperationFn = extern "C" fn(Address) -> Address;

/// X4's calls that lead to us while a joining PC reads the file, and whom they call.
const CALLS: [(u32, u32); 5] = [
    (0x88_fd97, NOTE),  // a trade
    (0x107_b787, NOTE), // an order
    (0x3a_de82, TASK),
    (0x56_c9df, UNIT),
    (0x6f_411f, OPERATION),
];
/// Between two jumps on our page.
const STRIDE: u32 = 16;
/// Our page: the jumps.
type Page = CodePage<256>;
const _: () = assert!(CALLS.len() * STRIDE as usize <= 256, "a larger page, please");

/// One call's bytes: X4's and ours.
type Pair = [[u8; 5]; 2];
/// Prepared once; the page is never written again after a call can reach it.
static READY: Cell<Option<(Page, [Pair; CALLS.len()])>> = Cell::new(None);
/// The calls lead to us.
static IN_PLACE: AtomicBool = AtomicBool::new(false);

/// Who answers the calls of `called`.
fn hook(called: u32) -> Code {
    match called {
        NOTE => Code::of::<NoteFn>(note),
        TASK => Code::of::<MakeFn>(task),
        UNIT => Code::of::<MakeFn>(unit),
        _ => Code::of::<OperationFn>(operation),
    }
}

/// The call at `at` that leads to `to`; None: too far.
fn call(at: u32, to: Address) -> Option<[u8; 5]> {
    let rel = patch::rel32(image::address(at), to);
    i32::try_from(rel).ok()?;
    Some(patch::call_bytes(rel))
}

/// X4's calls are as known, and the page is there.
fn prepare() -> Option<(Page, [Pair; CALLS.len()])> {
    let mut pairs = [[[0; 5]; 2]; CALLS.len()];
    for (pair, (at, called)) in pairs.iter_mut().zip(CALLS) {
        if !image::mapped(at) || !image::mapped(called) {
            return None;
        }
        pair[0] = call(at, image::address(called))?;
        if image::address(at).read::<[u8; 5]>()? != pair[0] {
            return None;
        }
    }
    let ours = |page: Page, i: usize| call(CALLS[i].0, page.address_at(i as u32 * STRIDE)?);
    let page = Page::near(&order_registry::proposed::function::LOOKUP, |page| {
        (0..CALLS.len()).all(|i| ours(page, i).is_some())
    })?;
    for (i, pair) in pairs.iter_mut().enumerate() {
        pair[1] = ours(page, i)?;
    }
    let written = page
        .write(|w| CALLS.iter().enumerate().all(|(i, &(_, called))| w.jump(i as u32 * STRIDE, hook(called))));
    written.then_some((page, pairs))
}

/// The calls lead to us (`install`), or where X4 had them; all or none.
fn exchange(install: bool) -> bool {
    if IN_PLACE.load(Acquire) == install {
        return true;
    }
    let Some((_, pairs)) = READY.get() else {
        return false;
    };
    let Some(frozen) = patch::freeze() else {
        return false;
    };
    let swap = |i: usize, install: bool| {
        let [x4s, ours] = &pairs[i];
        let (old, new) = if install { (x4s, ours) } else { (ours, x4s) };
        patch::cas_bytes(CALLS[i].0, old, new)
    };
    let done = (0..CALLS.len()).take_while(|&i| swap(i, install)).count();
    let ok = done == CALLS.len();
    if ok {
        IN_PLACE.store(install, Release);
    } else {
        for i in 0..done {
            swap(i, !install);
        }
    }
    frozen.thaw();
    ok
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.store(IDLE, Relaxed);
    exchange(false)
}

/// Before the load of a PC that joins: its things are to have the file's numbers. False: they get X4's, as without this
/// module, and `end` says no.
fn arm() -> bool {
    WORD.store(false, Relaxed);
    FILING.forget();
    if READY.get().is_none() && super::requested() {
        READY.set(prepare());
    }
    let ready = super::requested() && exchange(true);
    STATE.store(if ready { ARMED } else { IDLE }, Relaxed);
    ready
}

/// The list of orders and what shares their numbers, under its lock.
fn with_map<R>(run: impl FnOnce(Address) -> R) -> R {
    let map = image::load_global(&order_registry::global::INSTANCE);
    X4Lock::at(map.offset(LOCK)).plain(|| run(map))
}

/// X4 has thrown away the old world and its numbers, on the thread that loads.
fn begin() {
    if STATE.load(Relaxed) == ARMED {
        let is_begun = with_map(|map| FILING.begin(map, numbers::new_bank));
        STATE.store(if is_begun { READING } else { IDLE }, Relaxed);
    }
}

/// The file is read. Whether each thing in it has the number it has on the PCs that play, and nothing else has one; the
/// same answer again until the next load.
pub(super) fn end() -> bool {
    if STATE.swap(IDLE, Relaxed) == READING {
        let class = |object: usize| match object {
            0 => 0,
            at => image::rva900_of(Address::new(Address::new(at).load_plain::<usize>())) as u32,
        };
        WORD.store(with_map(|map| FILING.end(map, class)), Relaxed);
    }
    exchange(false);
    WORD.load(Relaxed)
}

/// `object` is loaded, and has the number `wanted` in the file.
fn filed(object: Address, wanted: u64) {
    if STATE.load(Relaxed) != READING {
        return;
    }
    with_map(|map| {
        FILING.place(map, object, wanted, |bank| match bank {
            OWN_BANK => numbers::own_bank(map),
            _ => shared_banks(map, bank, |_| numbers::new_bank()),
        })
    });
}

/// X4's banks up to `last` are in `map`, an empty one where none was. X4 adds one after the other, and who counts them
/// goes by that (`numbers`), so there is none without those before it. False: no memory.
pub(super) fn shared_banks(map: Address, last: usize, memory: impl Fn(usize) -> usize) -> bool {
    (0..=last).map(|bank| (bank, bank_word(map, bank))).all(|(bank, word)| {
        if word.load_plain::<usize>() != 0 {
            return true;
        }
        let made = memory(bank);
        for at in (0..BANK_BYTES).step_by(8).filter(|_| made != 0) {
            Address::new(made + at).store_plain::<u64>(0);
        }
        word.store_plain::<usize>(made);
        made != 0
    })
}

/// See `NOTE`.
extern "C" fn note(object: Address, text: Address) -> u8 {
    filed(object, number_in(text));
    image::address(NOTE).as_c_fn::<NoteFn>().expect("filed: note")(object, text)
}

/// See `TASK`.
extern "C" fn task(memory: Address, node: Address) -> Address {
    made(TASK, memory, node)
}

/// See `UNIT`.
extern "C" fn unit(memory: Address, node: Address) -> Address {
    made(UNIT, memory, node)
}

/// X4's `maker` makes a thing out of `node`, which gets its number.
fn made(maker: u32, memory: Address, node: Address) -> Address {
    let thing = image::address(maker).as_c_fn::<MakeFn>().expect("filed: a maker")(memory, node);
    filed(thing, number_of(node));
    thing
}

/// See `OPERATION`.
extern "C" fn operation(node: Address) -> Address {
    let thing = image::address(OPERATION).as_c_fn::<OperationFn>().expect("filed: an operation")(node);
    if thing.value() != 0 {
        filed(thing, number_of(node));
    }
    thing
}

/// What C calls: session/join/join/joiner_load.h, x4/id_maps/load.h, session/join/join/admit.h.
mod to_c {
    x4::c_api_function! { [] x4sown filed_arm() -> i32 = i32::from(super::arm()) }
    x4::c_api_function! { [] x4sown filed_begin() = super::begin() }
    x4::c_api_function! { [] x4sown filed_end() -> i32 = i32::from(super::end()) }
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    let [placed, twice, strange, left, gone] = FILING.counts();
    row.uint("sown_fi_word", u32::from(WORD.load(Relaxed)));
    row.u64("sown_fi_placed", placed);
    row.u64("sown_fi_twice", twice);
    row.u64("sown_fi_strange", strange);
    row.u64("sown_fi_left", left);
    row.u64("sown_fi_gone", gone);
    let names = ["sown_fi_left_a", "sown_fi_left_b", "sown_fi_left_c", "sown_fi_left_d"];
    for (name, class) in names.into_iter().zip(FILING.classes()).filter(|&(_, class)| class != 0) {
        row.hex(name, class);
    }
}
