//! Whether a line through a thing's octree is clear: a cell with nothing in it is not measured (with
//! `X4MP_LANE_WAYS=2`; `1` asks X4 all the same and compares; `X4MP_CLEAR_LINE=0` leaves it to X4).
//!
//! X4 looks for ways in the octree of a station or a ship: for the small traffic round a station, for a dock, for a
//! ship that steers past one. It draws the ways straight, and for that it asks for line after line whether the octree
//! is solid anywhere along it (0x108fb60). The question goes down from cell to cell. In each cell X4 first works out
//! where the cell is, how far it lies from the line and whether the line's box touches it. Only then does it look
//! whether there is anything in the cell, and mostly there is not: it answers "nothing here" whatever it measured.
//!
//! Now that is looked at first. Where a cell alone says that it is empty, the answer is the same without measuring.
//! Nothing else depends on it, for X4 writes nothing down on the way. So a client may do it and another one not.
use core::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::nav_octree::proposed as octree;
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image};

use super::{lane_ways, v3_register};

/// X4's question for one cell and all that is in it.
const LINE: u32 = 0x108_fb60;
/// (octree, the cell, the line's two ends, how wide it is): 1, something solid is in the way.
type Line = extern "C" fn(usize, usize, usize, f32) -> u8;
/// The call with which it asks for each part of a cell.
static CALL: Fact = Fact::new(0x108_ff48, &[], None, LINE, SiteKind::Call, 0);
/// Our patch of it.
static SITE: Site = Site::new();
/// Our jump's bytes.
const PAGE: usize = 4096;
/// The jump (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);
/// Where `LINE` is.
static OWN: AtomicUsize = AtomicUsize::new(0);

/// Not tried in this session.
const UNTRIED: u32 = 0;
/// X4's call is ours.
const ARMED: u32 = 1;
/// It is not: X4 does what it does.
const REFUSED: u32 = 2;
/// X4's call is ours, and X4 is asked all the same.
const COMPARING: u32 = 3;
/// Which.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);

/// The switch, this client's part of it; `v3_register::UNREAD`: not read yet.
static MODE: AtomicU32 = AtomicU32::new(v3_register::UNREAD);

/// The part is asked for: 0 is off.
pub(super) fn requested() -> bool {
    lane_ways::requested() && v3_register::read(c"X4MP_CLEAR_LINE", &MODE) != 0
}

/// Compare: cells asked for, those that said that they are empty, and those of them where X4 found something (must
/// stay 0). Nothing is counted else: many threads ask here at once.
static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// A cell in memory: the key of its place (2 is the whole octree, three bits more a level; its last bit says that a
/// cell without parts is solid), its parent, and the first of its eight parts or, on the last level, a bit for each.
type Words = [u32; 3];
/// A cell without parts.
const NO_PARTS: u32 = u32::MAX;
/// Which part of a cell is meant: 0 to 7, or this one, the cell as a whole.
const WHOLE: u8 = 8;

/// Nothing solid is in `part` of a cell, and the cell alone says so. `last`: the octree's last level.
fn is_empty([key, _, below]: Words, part: u8, last: u8) -> bool {
    match below {
        _ if part < WHOLE => (below >> part) & 1 == 0,
        NO_PARTS => key & 1 == 0,
        0 => key > 1 && (key.ilog2() - 1) / 3 == u32::from(last),
        _ => false,
    }
}

/// The cell at `place`, as X4 finds it: its words and the part. A number behind the last cell is X4's to answer.
fn cell(tree: Address, place: Address) -> Option<(Words, u8)> {
    let index: u32 = place.load_plain();
    let part: u8 = place.offset(size_of::<u32>()).load_plain();
    let [first, end]: [usize; 2] = tree.offset(octree::CELLS).load_plain();
    let at = index as usize * size_of::<Words>();
    (at + size_of::<Words>() <= end.wrapping_sub(first))
        .then(|| (Address::new(first + at).load_plain(), part))
}

/// In the place of X4's call for a part of a cell.
extern "C" fn part_of_cell(tree: usize, place: usize, line: usize, wide: f32) -> u8 {
    let ask = || {
        let own = Address::new(OWN.load(Relaxed)).as_c_fn::<Line>();
        own.map_or(0, |own| own(tree, place, line, wide))
    };
    let last = || Address::new(tree).offset(octree::DEPTH).load_plain();
    let empty = cell(Address::new(tree), Address::new(place))
        .is_some_and(|(words, part)| is_empty(words, part, last()));
    if STATE.load(Relaxed) != COMPARING {
        return if empty { 0 } else { ask() };
    }
    let solid = ask();
    COUNTS[0].fetch_add(1, Relaxed);
    COUNTS[1].fetch_add(u64::from(empty), Relaxed);
    COUNTS[2].fetch_add(u64::from(empty && solid != 0), Relaxed);
    solid
}

/// X4's call goes to `part_of_cell`; false: it was not X4's.
fn take_over() -> bool {
    if SITE.installed() {
        return true;
    }
    if !image::mapped(CALL.rva) || !image::mapped(LINE) {
        return false;
    }
    OWN.store(image::address(LINE).value(), Release);
    SITE.aim_call(&CALL, c"clear_line", None);
    let code = Code::of::<Line>(part_of_cell);
    let Some(stub) = STUB.get().or_else(|| Stub::near(&CALL, code, |start| SITE.reaches(start))) else {
        return false;
    };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, c"clear_line", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// Frame thread, a step begins: X4's call is ours from the first one on.
pub(super) fn step_begin() {
    if !requested() || STATE.load(Acquire) != UNTRIED {
        return;
    }
    let state = if lane_ways::remembers() { ARMED } else { COMPARING };
    STATE.store(state, Release);
    if !take_over() {
        STATE.store(REFUSED, Release);
    }
}

/// At the gate's stop.
pub(super) fn restore() -> bool {
    STATE.store(UNTRIED, Release);
    !SITE.installed() || SITE.restore()
}

/// The row's fields: `ll` 1 = empty cells are not measured, 3 = compared.
pub(super) fn fields(row: &mut Row<'_>) {
    let state = STATE.load(Relaxed);
    row.uint("ll", state);
    if state == COMPARING {
        for (name, count) in ["ll_cells", "ll_empty", "ll_wrong"].into_iter().zip(&COUNTS) {
            row.u64(name, count.load(Relaxed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The last level of the tests' octrees.
    const LAST: u8 = 2;

    /// X4's question for a line that touches every cell: what the whole of a cell or a part of it has in it.
    fn solid(cells: &[Words], index: u32, part: u8) -> bool {
        let words = cells.get(index as usize).copied().unwrap_or([0, NO_PARTS, NO_PARTS]);
        let [key, _, below] = words;
        if part < WHOLE {
            return (below >> part) & 1 != 0;
        }
        if below == NO_PARTS {
            return key & 1 != 0;
        }
        let level = key.checked_ilog2().map_or(u32::MAX, |top| top.wrapping_sub(1) / 3);
        (0..8).any(|i| {
            if level as u8 == LAST {
                solid(cells, index, i)
            } else if key == 0 {
                solid(cells, u32::MAX, WHOLE)
            } else {
                solid(cells, below + u32::from(i), WHOLE)
            }
        })
    }

    /// The key of a cell on `level`, solid or not.
    fn key(level: u32, solid: bool) -> u32 {
        (2 << (3 * level)) | u32::from(solid)
    }

    /// An octree with a cell of every kind: its parts on level 1 are empty, solid, two with parts of their own.
    fn octree() -> [Words; 25] {
        core::array::from_fn(|index| match index {
            0 => [key(0, false), NO_PARTS, 1],
            3 => [key(1, false), 0, 9],
            4 => [key(1, false), 0, 17],
            1..=8 => [key(1, index == 2), 0, NO_PARTS],
            9..=16 => [key(2, false), 3, if index == 14 { 0x81 } else { 0 }],
            _ => [key(2, index == 24), 4, NO_PARTS],
        })
    }

    /// A cell that says it is empty is empty for X4 too, and of those that are only the ones with parts don't say so.
    #[test]
    fn an_empty_cell_has_nothing_in_it() {
        let cells = octree();
        let mut said = 0;
        for (index, words) in cells.iter().enumerate() {
            for part in 0..=WHOLE {
                // a part's bits are read on the last level alone
                if part < WHOLE && (words[2] == NO_PARTS || (words[0].ilog2() - 1) / 3 != u32::from(LAST)) {
                    continue;
                }
                let (empty, solid) = (is_empty(*words, part, LAST), solid(&cells, index as u32, part));
                assert!(!(empty && solid), "cell {index} part {part}");
                let has_parts = part == WHOLE && words[2] != NO_PARTS && words[2] != 0;
                assert!(empty || solid || has_parts, "cell {index} part {part}");
                said += u32::from(empty);
            }
        }
        assert!(said > 60);
    }

    /// A cell whose first part is the octree's first cell is not one without bits.
    #[test]
    fn no_bits_is_the_last_levels_alone() {
        assert!(is_empty([key(2, false), 3, 0], WHOLE, LAST));
        assert!(!is_empty([key(1, false), 3, 0], WHOLE, LAST));
        assert!(!is_empty([0, 3, 0], WHOLE, LAST) && !is_empty([1, 3, 0], WHOLE, LAST));
    }

    /// The cell is found by its number, and one behind the last is left to X4.
    #[test]
    fn a_cell_is_found_by_its_number() {
        let cells = octree();
        let mut tree = [0usize; 9];
        let first = cells.as_ptr() as usize;
        tree[octree::CELLS / 8] = first;
        tree[octree::CELLS_END / 8] = first + size_of_val(&cells[..]);
        let find = |index: u32, part: u32| {
            let place = [index, part];
            cell(Address::new(tree.as_ptr() as usize), Address::new(place.as_ptr() as usize))
        };
        assert_eq!(find(1, 8), Some((cells[1], 8)));
        assert_eq!(find(cells.len() as u32 - 1, 3), Some((cells[cells.len() - 1], 3)));
        assert_eq!(find(cells.len() as u32, 8), None);
        assert_eq!(find(u32::MAX, 8), None);
    }
}
