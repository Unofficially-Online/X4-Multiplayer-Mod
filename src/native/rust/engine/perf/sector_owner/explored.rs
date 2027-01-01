//! A PLAYER'S SHIP THAT EXPLORES ASKS THE SAME MAP ON EVERY PC (row 506). The script of the order "explore" asks X4 for the nearest
//! cell of the sector that nobody has discovered, flies there and asks again, until there is none. X4 answers from the cells its
//! radar has marked around the ships of all players. Those are in the same places on every PC, but not in a sector with an owner:
//! there the others have copies that are somewhere else for some steps, and mark other cells at the edge. That stays when the sector
//! is everybody's again. Then every PC runs that script, each with a map of its own, and the ship flies two ways.
//! MEASURED (try7-yard-0594, both PCs' saves of the parting): of 23 sectors with such a map two were unlike, one of them the sector of
//! the ship that parted the worlds: 36 cells known on PC 1 alone, 12 on PC 2 alone. Its script had everything alike but the
//! place X4 had answered with.
//!
//! So here every PC keeps a second map of such a sector, made of records alone. The first question about a sector is told (`EXPLORES`).
//! From then on the PC that works the sector out, or the lowest slot where all do, tells which cells its X4 knows that
//! the second map has not (`CELLS`), 64 in a number. X4's own search answers the question out of that map (`on_search`): as in X4, the
//! order ends when no cell is left. Until the first words have come the map is `BLANK`: nothing is known, the same on every PC, so the
//! ship flies one leg more and no order ends by it. A cell that is known stays so, as in X4. What the players see on their maps is
//! X4's own, as ever.
//! Who joins begins without second maps and works out every step since the save they load. So the others forget theirs right
//! before that save (`joiners::step`), and from there on all hear the same words. An answer hangs on nothing but the words that were
//! done, never on whether sectors have owners just now: the one who joins may learn that later.
//! `X4MP_EXPLORED=0`: X4 answers from each PC's own map, as before; the same on every PC, for the red game.
//!
//! In `PERF_NEXT`: `sown_ec_maps`, sectors that were told to be explored, `sown_ec_words`, records with cells, and `sown_ec_cells`, made
//! of them; `sown_ec_all`, questions that every PC asked, and `sown_ec_sum`, made of the answers: the same everywhere, but who
//! joined late has other ones with no fault.
//! `sown_ec_x4s` is made of what X4's own maps would have answered to those: unlike between two PCs, this was needed. Each PC's own:
//! `sown_ec_asked`, all questions; `sown_ec_blank`, those among them that found no map yet; `sown_ec_told`, records told. Goal 0:
//! `sown_ec_full`, maps given up for another sector's while ships still asked for them; `sown_ec_big`, sectors too wide, or a map of
//! too many pieces; `sown_ec_off`, questions of another thread, which X4 answered.
//! Not covered: games without owners of sectors need none of this, for there all maps are alike (INFERENCE from the same saves).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::gravidar;
use x4::{Address, Cell, Row, gate, image, lockstep};

use super::attention::runtime_of;
use super::commands::{Runs, tells};
use super::events::count;
use super::records::{self, Numbers};
use super::trade::sites::{Site, original};
use super::{Decides, decides, is_shared, leave, requested, turns};
use crate::determinism::attention::view_points;

/// (the radar worker, where the cell's two numbers go, the sector, the place to be near to, the middle of the circle the cell has to lie
/// in, how wide that is, 1: also cells in which something is in the way): X4 looks for the nearest undiscovered cell. 0: there is none.
pub(super) type SearchFn = extern "C" fn(usize, usize, usize, Address, usize, usize, f32, u8) -> u8;

/// 0: X4 answers from each PC's own map. On without it.
const SWITCH: &CStr = c"X4MP_EXPLORED";
/// The two maps of sectors in the radar worker, of which one is read and one written,
const MAPS: usize = 0x69d0;
/// and how far they lie apart.
const MAP_BYTES: usize = 0x40;
/// In a map: its first node.
const ROOT: usize = 8;
/// In a node: the nodes with lower IDs, those with higher ones, the sector's ID, and its tree.
const NODE: [usize; 4] = [8, 0x10, 0x20, 0x28];
/// In a tree behind its first square: how deep it is, and its lowest cell.
const TREE: [usize; 3] = [8, 0xc, 0x10];
/// In a square of a tree: its four parts.
const PARTS: [usize; 4] = [8, 0x10, 0x18, 0x20];
/// Which half of the square each of them is, across and up.
const HALVES: [[i32; 2]; 4] = [[0, 1], [1, 1], [0, 0], [1, 0]];
/// Nodes on the way to a sector at most: X4's map is a balanced tree.
const WAY: usize = 64;

/// A second map has so many cells in a row, counted around: X4's squares are no wider,
const WIDE: i32 = 512;
/// and so deep is a tree of that width.
const DEEPEST: u32 = 10;
/// Cells of one word in a row,
const EDGE: i32 = 8;
/// and words of one map.
const WORDS: usize = ((WIDE / EDGE) * (WIDE / EDGE)) as usize;
/// Sectors that have a second map, at most.
pub(super) const SECTORS: usize = 32;
/// Squares of the tree that X4 searches: four for each that is not all one.
const SQUARES: usize = 1 << 14;
/// A square has five words.
type Square = [AtomicU64; 5];

/// Words that one record has room for.
const A_RECORD: usize = 3;
/// Records that one look tells at most.
const A_LOOK: usize = 32;
/// Room that stays for other records.
const SPARE: usize = 256;
/// Every second map is compared with X4's so often,
const EVERY: u64 = 32;
/// as long as somebody has asked for it in so many steps, about an hour: a slow ship's leg takes many minutes;
const LONG: u64 = 36_000;
/// and a question is told once more when the last one is so old.
const AGAIN: u64 = 2000;
/// The random word's domain of the sums, "X4LMAPPD".
const DOMAIN: u64 = 0x5834_4c4d_4150_5044;

/// What a tree covers: how deep it is, and its lowest cell. 0 deep: nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Bounds {
    /// A tree of this depth is 1 << (deep - 1) cells wide.
    pub(super) deep: u32,
    /// Its lowest cell, across and up.
    pub(super) low: [i32; 2],
}

impl Bounds {
    /// Cells in a row.
    pub(super) fn width(self) -> i32 {
        if self.deep == 0 { 0 } else { 1 << (self.deep - 1) }
    }

    /// In one number, with `is_last` and how many words the record has.
    pub(super) fn packed(self, is_last: bool, words: usize) -> u64 {
        let [x, y] = self.low.map(|at| u64::from(at as i16 as u16));
        u64::from(self.deep) | x << 16 | y << 32 | u64::from(is_last) << 48 | (words as u64) << 56
    }

    /// The way back.
    pub(super) fn unpacked(all: u64) -> (Self, bool, usize) {
        let low = [16, 32].map(|by| i32::from((all >> by) as u16 as i16));
        (Self { deep: (all & 0xff) as u32, low }, all >> 48 & 1 != 0, (all >> 56) as usize)
    }

    /// X4's tree at `tree`. None: it is wider than a second map.
    fn of(tree: Address) -> Option<Self> {
        let [deep, x, y] = TREE.map(|at| tree.offset(at).load_plain::<i32>());
        if tree.load_plain::<usize>() == 0 || deep == 0 {
            return Some(Self::default());
        }
        let deep = u32::try_from(deep).ok().filter(|deep| (1..=DEEPEST).contains(deep))?;
        let fits = [x, y].into_iter().all(|at| i16::try_from(at).is_ok());
        fits.then_some(Self { deep, low: [x, y] })
    }
}

/// Cells of one sector, a bit each: known.
pub(super) struct Cells([AtomicU64; WORDS]);

impl Cells {
    /// None is known.
    pub(super) const fn new() -> Self {
        Self([const { AtomicU64::new(0) }; WORDS])
    }

    /// Where the cell `at` has its bit.
    fn place(at: [i32; 2]) -> (usize, u32) {
        let [x, y] = at.map(|at| at.rem_euclid(WIDE));
        ((y / EDGE * (WIDE / EDGE) + x / EDGE) as usize, (y % EDGE * EDGE + x % EDGE) as u32)
    }

    /// The cell `at` is known.
    pub(super) fn has(&self, at: [i32; 2]) -> bool {
        let (word, bit) = Self::place(at);
        self.word(word) >> bit & 1 != 0
    }

    /// The word `at`; 0 behind the last.
    pub(super) fn word(&self, at: usize) -> u64 {
        self.0.get(at).map_or(0, |own| own.load(Relaxed))
    }

    /// What `bits` says is known, too, in the word `at`.
    pub(super) fn add(&self, at: usize, bits: u64) {
        if let Some(own) = self.0.get(at) {
            own.fetch_or(bits, Relaxed);
        }
    }

    /// The square with the lowest cell `low` is known.
    pub(super) fn add_square(&self, [x, y]: [i32; 2], width: i32) {
        for up in y..y + width {
            let mut across = x;
            while across < x + width {
                let many = (EDGE - across.rem_euclid(EDGE)).min(x + width - across);
                let (word, bit) = Self::place([across, up]);
                self.add(word, ((1 << many) - 1) << bit);
                across += many;
            }
        }
    }

    /// None is known any longer.
    pub(super) fn clear(&self) {
        self.0.iter().for_each(|own| own.store(0, Relaxed));
    }

    /// The square is all known, or not at all; None: it is not seen at one glance at the words it lies in.
    fn glance(&self, [x, y]: [i32; 2], width: i32) -> Option<bool> {
        let words =
            |from: i32| (from.div_euclid(EDGE)..=(from + width - 1).div_euclid(EDGE)).map(|at| at * EDGE);
        let mut all =
            words(y).flat_map(|up| words(x).map(move |across| self.word(Self::place([across, up]).0)));
        let first = all.next().filter(|&word| word == 0 || word == u64::MAX)?;
        all.all(|word| word == first).then_some(first != 0)
    }
}

/// What a square of a tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// All known, or all not.
    One(bool),
    /// Neither: its four parts lie from there on.
    Four(usize),
}

/// A tree as X4 searches it, made from `Cells`.
pub(super) struct Tree {
    /// Its squares,
    squares: [Square; SQUARES],
    /// and how many it has.
    count: Cell<usize>,
}

impl Tree {
    /// Nothing.
    pub(super) const fn new() -> Self {
        Self { squares: [const { [const { AtomicU64::new(0) }; 5] }; SQUARES], count: Cell::new(0) }
    }

    /// Where the square `at` is in memory.
    fn address(&self, at: usize) -> u64 {
        self.squares.get(at).map_or(0, |own| core::ptr::from_ref(own).addr() as u64)
    }

    /// The square `at` is `part`, as X4 has it.
    fn write(&self, at: usize, part: Part) {
        let words = match part {
            Part::One(is_known) => [is_known.into(), 0, 0, 0, 0],
            Part::Four(from) => [0, 1, 2, 3, 4].map(|i| if i == 0 { 0 } else { self.address(from + i - 1) }),
        };
        if let Some(own) = self.squares.get(at) {
            own.iter().zip(words).for_each(|(own, word)| own.store(word, Relaxed));
        }
    }

    /// The square of `cells` with the lowest cell `low`. None: there is no room for its parts.
    fn part(&self, cells: &Cells, low: [i32; 2], width: i32) -> Option<Part> {
        if width <= 1 {
            return Some(Part::One(cells.has(low)));
        }
        if let Some(is_known) = cells.glance(low, width) {
            return Some(Part::One(is_known));
        }
        let half = width / 2;
        let mut four = [Part::One(false); 4];
        for (to, [across, up]) in four.iter_mut().zip(HALVES) {
            *to = self.part(cells, [low[0] + across * half, low[1] + up * half], half)?;
        }
        if matches!(four[0], Part::One(_)) && four.iter().all(|own| *own == four[0]) {
            return Some(four[0]);
        }
        let from = self.count.get();
        if from + four.len() > SQUARES {
            return None;
        }
        self.count.set(from + four.len());
        (from..).zip(four).for_each(|(at, own)| self.write(at, own));
        Some(Part::Four(from))
    }

    /// The tree of `cells` in `bounds`: where its first square is, 0 for none. None: there is no room.
    pub(super) fn of(&self, cells: &Cells, bounds: Bounds) -> Option<u64> {
        if bounds.deep == 0 {
            return Some(0);
        }
        self.count.set(1);
        let first = self.part(cells, bounds.low, bounds.width())?;
        self.write(0, first);
        Some(self.address(0))
    }
}

/// The known cells of X4's tree whose first square is at `square`, into `cells`.
pub(super) fn read(square: Address, low: [i32; 2], width: i32, cells: &Cells) {
    if square.is_null() || width < 1 {
        return;
    }
    let parts = PARTS.map(|at| Address::new(square.offset(at).load_plain::<usize>()));
    if parts[0].is_null() {
        if square.load_plain::<u8>() != 0 {
            cells.add_square(low, width);
        }
        return;
    }
    let half = width / 2;
    for (part, [across, up]) in parts.into_iter().zip(HALVES) {
        read(part, [low[0] + across * half, low[1] + up * half], half, cells);
    }
}

/// The second map of a sector.
struct Second {
    /// The sector's key; 0: this place is free.
    sector: Cell<u64>,
    /// The step of the last word that somebody explores it.
    since: Cell<u64>,
    /// What it covers. None: the first words are not all there.
    bounds: Cell<Option<Bounds>>,
    /// The cells.
    cells: Cells,
}

/// They: the same on every PC.
static ALL: [Second; SECTORS] = [const {
    Second { sector: Cell::new(0), since: Cell::new(0), bounds: Cell::new(None), cells: Cells::new() }
}; SECTORS];
/// What X4's own map knows, while this PC looks at it.
static OWN: Cells = Cells::new();
/// The tree of the map that was asked last,
static TREE_ASKED: Tree = Tree::new();
/// and of which place in `ALL`, with its first square. None: it is to be made anew.
static MADE: Cell<Option<(usize, u64)>> = Cell::new(None);
/// The tree of a sector of which nothing is known: one square in four parts.
static BLANK: [Square; 5] = [const { [const { AtomicU64::new(0) }; 5] }; 5];
/// What it covers.
const ALL_BLANK: Bounds = Bounds { deep: DEEPEST, low: [-WIDE / 2; 2] };
/// What X4's search takes for its worker's two maps: each leads to the one node behind them.
static STAND_IN: [AtomicU64; 24] = [const { AtomicU64::new(0) }; 24];
/// The node's place in there.
const STANDS: usize = 16;

/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
static NEW: AtomicU64 = AtomicU64::new(0);
static DONE: AtomicU64 = AtomicU64::new(0);
static CELLS_SUM: AtomicU64 = AtomicU64::new(0);
static BY_ALL: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static X4S_SUM: AtomicU64 = AtomicU64::new(0);
static ASKED: AtomicU64 = AtomicU64::new(0);
static FOUND_NONE: AtomicU64 = AtomicU64::new(0);
static TOLD: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static BIG: AtomicU64 = AtomicU64::new(0);
static OFF: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all =
        [&NEW, &DONE, &CELLS_SUM, &BY_ALL, &SUM, &X4S_SUM, &ASKED, &FOUND_NONE, &TOLD, &FULL, &BIG, &OFF];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    IS_OFF.store(turns::number(SWITCH) == Some(0), Relaxed);
    forget_maps();
}

/// Every PC in the same step, right before a save for somebody who joins: no sector has a second map any longer.
pub(super) fn forget_maps() {
    ALL.iter().for_each(|own| own.sector.set(0));
    MADE.set(None);
}

/// The place in `ALL` of the sector with the key `sector`.
fn find(sector: u64) -> Option<usize> {
    ALL.iter().position(|own| sector != 0 && own.sector.get() == sector)
}

/// Which place the next sector gets, when those that are taken were asked for last `since` these steps (None: free): a free one, or
/// the one nobody has asked for the longest.
pub(super) fn next_place(since: impl Iterator<Item = Option<u64>>) -> usize {
    let first = since.enumerate().min_by_key(|&(at, since)| (since.map_or(0, |since| since + 1), at));
    first.map_or(0, |(at, _)| at)
}

/// Every PC in the same step: somebody explores the sector.
pub(super) fn explores(_: u32, _: u8, numbers: &Numbers) {
    let (sector, tick) = (numbers[0], gate::tick());
    if let Some(own) = find(sector).map(|at| &ALL[at]) {
        return own.since.set(tick);
    }
    let at = next_place(ALL.iter().map(|own| (own.sector.get() != 0).then(|| own.since.get())));
    let own = &ALL[at];
    if own.sector.get() != 0 && tick < own.since.get() + LONG {
        count(&FULL);
    }
    own.sector.set(sector);
    own.since.set(tick);
    own.bounds.set(None);
    own.cells.clear();
    MADE.set(None);
    count(&NEW);
}

/// Every PC in the same step: cells of a sector are known.
pub(super) fn cells(_: u32, _: u8, numbers: &Numbers) {
    let &[sector, head, places, ..] = numbers;
    let Some(own) = find(sector).map(|at| &ALL[at]) else { return };
    let (bounds, is_last, words) = Bounds::unpacked(head);
    for (at, &bits) in numbers[3..].iter().enumerate().take(words.min(A_RECORD)) {
        own.cells.add((places >> (16 * at) & 0xffff) as usize, bits);
        let sum = lockstep::seed(CELLS_SUM.load(Relaxed) ^ DOMAIN, gate::tick(), sector, places, bits, head);
        CELLS_SUM.store(sum, Relaxed);
    }
    if is_last || own.bounds.get().is_some() {
        own.bounds.set(Some(bounds));
    }
    MADE.set(None);
    count(&DONE);
}

/// X4's own tree of the sector with the ID `runtime`, in the map that is read now.
fn x4s_tree(runtime: u64) -> Option<Address> {
    let worker = image::load_global(&gravidar::global::INSTANCE);
    if worker.is_null() {
        return None;
    }
    let now = image::address(gravidar::global::MAPPED_BOUNDS_READ_SELECTOR.rva).load_plain::<u32>();
    let [lower, higher, id, tree] = NODE;
    let mut at = Address::new(worker.offset(MAPS + now as usize * MAP_BYTES + ROOT).load_plain::<usize>());
    for _ in 0..WAY {
        if at.is_null() {
            return None;
        }
        let way = match at.offset(id).load_plain::<u64>().cmp(&runtime) {
            core::cmp::Ordering::Equal => return Some(at.offset(tree)),
            core::cmp::Ordering::Less => higher,
            core::cmp::Ordering::Greater => lower,
        };
        at = Address::new(at.offset(way).load_plain::<usize>());
    }
    None
}

/// This PC tells for the sector with the key `sector`.
fn is_ours(sector: u64) -> bool {
    match decides(sector) {
        Decides::Here => true,
        Decides::Everyone => is_lowest(),
        Decides::Elsewhere => false,
    }
}

/// This PC is the one of the lowest slot.
fn is_lowest() -> bool {
    let first = records::first_there();
    first != 0 && first == view_points::local_slot_now()
}

/// Every PC after step `tick`: one second map in turn is compared with X4's, and what it lacks is told.
pub(super) fn go(tick: u64) {
    let each = EVERY / SECTORS as u64;
    if IS_OFF.load(Relaxed) || !is_shared() || !tick.is_multiple_of(each) {
        return;
    }
    let own = &ALL[(tick / each) as usize % SECTORS];
    let sector = own.sector.get();
    if sector == 0 || tick > own.since.get() + LONG || !is_ours(sector) {
        return;
    }
    if records::waits_here(records::CELLS, sector) || records::free() <= SPARE + A_LOOK {
        return;
    }
    let Some(tree) = leave::here(sector).and_then(|own| x4s_tree(runtime_of(own))) else { return };
    let Some(bounds) = Bounds::of(tree) else { return count(&BIG) };
    OWN.clear();
    read(Address::new(tree.load_plain::<usize>()), bounds.low, bounds.width(), &OWN);
    let is_told = own.bounds.get() == Some(bounds);
    let sent = tell(&OWN, &own.cells, bounds, is_told, |head, places, words| {
        records::tell(records::CELLS, &[sector, head, places, words[0], words[1], words[2], 0, 0])
    });
    TOLD.fetch_add(sent as u64, Relaxed);
}

/// What `x4s` knows and `own` does not goes to `send`, with the head and the places of the words, in as many records as one look may
/// tell. Nothing when there is nothing new and the bounds were told (`is_told`). How many records.
pub(super) fn tell(
    x4s: &Cells,
    own: &Cells,
    bounds: Bounds,
    is_told: bool,
    mut send: impl FnMut(u64, u64, [u64; A_RECORD]) -> bool,
) -> usize {
    let mut new =
        (0..WORDS).map(|at| (at, x4s.word(at))).filter(|&(at, word)| word & !own.word(at) != 0).peekable();
    if is_told && new.peek().is_none() {
        return 0;
    }
    for sent in 0..A_LOOK {
        let (mut places, mut words, mut many) = (0, [0; A_RECORD], 0);
        for (i, (at, word)) in new.by_ref().take(A_RECORD).enumerate() {
            places |= (at as u64) << (16 * i);
            words[i] = word;
            many = i + 1;
        }
        let is_last = new.peek().is_none();
        if !send(bounds.packed(is_last, many), places, words) {
            return sent;
        }
        if is_last {
            return sent + 1;
        }
    }
    A_LOOK
}

/// A question about the sector with the key `sector`, which has the second map `at`: all hear of it, when that is new to them.
fn note(sector: u64, at: Option<usize>) {
    let is_known = at.is_some_and(|at| gate::tick() < ALL[at].since.get() + AGAIN);
    let is_teller = match tells() {
        Runs::Here => true,
        Runs::Everyone => is_lowest(),
        Runs::Elsewhere => false,
    };
    if is_teller && !is_known && !records::waits_here(records::EXPLORES, sector) {
        records::tell(records::EXPLORES, &[sector, 0, 0, 0, 0, 0, 0, 0]);
    }
}

/// The first square of the second map `at`, and what it covers. None: its words are not there yet, or it has too many pieces.
fn made(at: usize) -> Option<(u64, Bounds)> {
    let own = &ALL[at];
    let bounds = own.bounds.get()?;
    if let Some((_, first)) = MADE.get().filter(|&(which, _)| which == at) {
        return Some((first, bounds));
    }
    let first = TREE_ASKED.of(&own.cells, bounds);
    if first.is_none() {
        count(&BIG);
    }
    MADE.set(first.map(|first| (at, first)));
    first.map(|first| (first, bounds))
}

/// The first square of `BLANK`.
fn blank() -> (u64, Bounds) {
    let at = |square: &Square| core::ptr::from_ref(square).addr() as u64;
    let [first, parts @ ..] = &BLANK;
    first[1..].iter().zip(parts).for_each(|(to, part)| to.store(at(part), Relaxed));
    (at(first), ALL_BLANK)
}

/// What X4's search takes for its worker, with the tree from `first` on as the one of the sector with the ID `runtime`.
pub(super) fn stand_in(runtime: u64, first: u64, bounds: Bounds) -> usize {
    let at = |word: usize| core::ptr::from_ref(&STAND_IN[word]).addr();
    let node = at(STANDS) as u64;
    for map in 0..2 {
        STAND_IN[(map * MAP_BYTES + ROOT) / 8].store(node, Relaxed);
    }
    let [x, y] = bounds.low.map(|at| u64::from(at as u32));
    let words = [(NODE[2], runtime), (NODE[3], first), (NODE[3] + 8, u64::from(bounds.deep) | x << 32)];
    for (place, word) in words.into_iter().chain([(NODE[3] + 16, y)]) {
        STAND_IN[STANDS + place / 8].store(word, Relaxed);
    }
    at(0).wrapping_sub(MAPS)
}

/// X4 looks for the nearest undiscovered cell, for a script.
pub(super) extern "C" fn on_search(
    worker: usize,
    across: usize,
    up: usize,
    sector: Address,
    near: usize,
    middle: usize,
    wide: f32,
    anywhere: u8,
) -> u8 {
    let asks = |worker: usize, across: usize, up: usize| {
        original::<SearchFn>(Site::NextCell)(worker, across, up, sector, near, middle, wide, anywhere)
    };
    if IS_OFF.load(Relaxed) || !requested() || sector.is_null() {
        return asks(worker, across, up);
    }
    if !gate::on_frame_thread() {
        count(&OFF);
        return asks(worker, across, up);
    }
    count(&ASKED);
    let runtime = runtime_of(sector);
    let key = leave::key_by_all(runtime).unwrap_or(0);
    let at = find(key);
    if is_shared() && key != 0 {
        note(key, at);
    }
    let known = at.and_then(made).filter(|&(first, _)| first != 0);
    let (first, bounds) = known.unwrap_or_else(|| {
        count(&FOUND_NONE);
        blank()
    });
    let answer = asks(stand_in(runtime, first, bounds), across, up);
    if tells() == Runs::Everyone {
        let own = [const { Cell::new(0i32) }; 2];
        let [x, y] = [&own[0], &own[1]].map(|own| core::ptr::from_ref(own).addr());
        let x4s = asks(worker, x, y);
        let cell = [across, up].map(|at| Address::new(at).load_plain::<i32>());
        adds(&SUM, key, answer, cell);
        adds(&X4S_SUM, key, x4s, own.map(|own| own.get()));
        count(&BY_ALL);
    }
    answer
}

/// An answer about the sector with the key `key` goes into `sum`: the cell, when there `is_one`.
fn adds(sum: &AtomicU64, key: u64, is_one: u8, cell: [i32; 2]) {
    let [x, y] = if is_one == 0 { [0; 2] } else { cell.map(|at| u64::from(at as u32)) };
    sum.store(
        lockstep::seed(sum.load(Relaxed) ^ DOMAIN, gate::tick(), key, x << 32 | y, is_one.into(), 0),
        Relaxed,
    );
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ec_maps", NEW.load(Relaxed)).u64("sown_ec_words", DONE.load(Relaxed));
    row.hex64("sown_ec_cells", CELLS_SUM.load(Relaxed)).u64("sown_ec_all", BY_ALL.load(Relaxed));
    row.hex64("sown_ec_sum", SUM.load(Relaxed)).hex64("sown_ec_x4s", X4S_SUM.load(Relaxed));
    row.u64("sown_ec_asked", ASKED.load(Relaxed)).u64("sown_ec_blank", FOUND_NONE.load(Relaxed));
    row.u64("sown_ec_told", TOLD.load(Relaxed)).u64("sown_ec_full", FULL.load(Relaxed));
    row.u64("sown_ec_big", BIG.load(Relaxed)).u64("sown_ec_off", OFF.load(Relaxed));
}
