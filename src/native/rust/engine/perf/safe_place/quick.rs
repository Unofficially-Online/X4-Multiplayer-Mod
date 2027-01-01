//! A question for a safe place whose answer is the place itself (X4MP_QUICK_PLACE: 0 or unset off, 1 X4's own answer with ours
//! compared beside it, 2 on).
//!
//! WHY. X4 makes a list for each question: a box of everything in the zone and its neighbours, then a copy of all that stands still
//! there, then the places kept for somebody; its solver goes through the whole list. When nothing of it reaches the place, the
//! answer is the place, and the list goes away again. Here the same things are asked first, one after the other, whether they can
//! reach it at all. When none can, X4 is handed an empty list: it throws its two dice as ever and answers the place.
//!
//! IT IS X4'S ANSWER, to the last bit, so nothing hangs on who has the switch. `boxes::touches` never says no when X4's solver says
//! yes; where a thing is, and how large, X4 itself says, at the time it is asked for; nothing is kept from one question to the next.
//! Whatever could come out otherwise is X4's: somebody reaches the place, or perhaps does; the zone has no list of what stands
//! still yet, for X4 makes it then; a place kept for somebody has run out, for X4 takes it away and tells so; there is nobody but
//! the asker, for then X4 throws no dice; a question of another kind.
//!
//! THE ORDER is by what an answer costs: the kept places and what stands still are there to be read, the others X4 has to be asked for.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state};
use x4::{Address, Cell, Row, image, os, tls};

use super::asked::{self, Question};
use super::boxes::{self, BYTES, Block, FLOATS};
use super::sites::X4;
use super::{add, lists};

/// X4's place of a thing in a space above it at a time: the thing, where it goes, the time, the space, 0.
type PlaceIn = extern "C" fn(usize, usize, f64, usize, u8) -> usize;
/// The table's place for a thing's box: twelve floats, half its size, its middle, its radius.
const BOX_OF: usize = 0x14b0;
/// A ship's second box, which some questions add to the first.
const SECOND: usize = 0xbb0;
/// Floats of a box without its place.
const OWN: usize = 12;
/// Something with docks: some questions make its box wider by what X4 works out for them.
const HAS_DOCKS: u32 = 0x23;
/// More than any of them is made wider: who is as near as that is X4's.
const WIDE: f32 = 20_000.0;
/// A ship.
const SHIP: u32 = 0x62;
/// A zone's kept places: a tree, by its end; its first one; when the next one runs out (below 0: none does).
const KEPT: [usize; 3] = [0x3b0, 0x3d0, 0x3f0];
/// Of a node: up, left, right; for whom; the box.
const NODE: [usize; 5] = [0, 0x8, 0x10, 0x20, 0x30];
/// More kept places, or levels of their tree, than a zone ever had.
const MOST: usize = 1 << 14;
/// Nothing is turned or moved: what X4 puts a thing's place on top of.
const NOWHERE: [f32; 16] = [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// Why a question is X4's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum Why {
    /// It is asked in another way.
    Odd,
    /// X4 has no list yet of what stands still in the zone.
    Unmade,
    /// A kept place has run out.
    RanOut,
    /// Somebody's kept place reaches it,
    Kept,
    /// something that stands still,
    Still,
    /// something else,
    Thing,
    /// or something with docks may.
    Docks,
    /// There is nobody but the asker.
    Alone,
}

/// As many as `Why` has.
const WHYS: usize = 8;
/// Questions answered here.
static CLEAR: AtomicU64 = AtomicU64::new(0);
/// Those left to X4, by `Why`.
static LEFT: [AtomicU64; WHYS] = [const { AtomicU64::new(0) }; WHYS];
/// Looked at: kept places, what stands still, things.
static SEEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// The nanoseconds of each, in this order, and of X4's walk that says which things there are.
static LAPS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Where X4 puts the place of a thing.
static PLACE: Cell<[f32; 16]> = Cell::new(NOWHERE);

/// The place `from` as somebody in the frame `frame` has it: where that one stands, then the rows of its turn.
fn seen_from(frame: &[f32; 16], from: [f32; 3]) -> [f32; 3] {
    let way: [f32; 3] = core::array::from_fn(|i| from[i] - frame[i]);
    core::array::from_fn(|axis| (0..3).map(|i| way[i] * frame[4 + 4 * axis + i]).sum())
}

/// The box round both: each is half its size, its middle, its radius.
fn joined(one: &[f32; OWN], two: &[f32; OWN]) -> [f32; OWN] {
    let mut both = *one;
    for axis in 0..3 {
        let low = (one[4 + axis] - one[axis]).min(two[4 + axis] - two[axis]);
        let high = (one[4 + axis] + one[axis]).max(two[4 + axis] + two[axis]);
        (both[axis], both[4 + axis]) = ((high - low) * 0.5, (high + low) * 0.5);
    }
    both
}

/// The nodes of the tree that ends at `end`, from `first` on, in X4's order.
fn nodes(first: usize, end: usize) -> impl Iterator<Item = usize> {
    let to = |node: usize, at: usize| Address::new(node).offset(NODE[at]).load_plain::<usize>();
    let next = move |&node: &usize| {
        let right = to(node, 2);
        let next = if right != 0 {
            let down = |own: &usize| Some(to(*own, 1)).filter(|&own| own != 0);
            core::iter::successors(Some(right), down).take(MOST).last()?
        } else {
            let mut below = node;
            let up = core::iter::successors(Some(to(node, 0)), |&own| Some(to(own, 0)));
            up.take(MOST).find(|&own| {
                let is_left = to(own, 1) == below;
                below = own;
                is_left
            })?
        };
        Some(next).filter(|&own| own != end && own != 0)
    };
    core::iter::successors(Some(first).filter(|&own| own != end && own != 0), next).take(MOST)
}

/// What is asked, and the time of it.
struct Asked<'a> {
    /// X4's functions.
    x4: &'a X4,
    /// The question,
    question: &'a Question,
    /// its place,
    from: [f32; 3],
    /// and how much room it wants.
    size: f32,
    /// X4's place of a thing.
    place_in: PlaceIn,
}

impl Asked<'_> {
    /// Where `thing` stands in the zone at `time`.
    fn place_of(&self, thing: usize, time: f64) -> [f32; 16] {
        PLACE.set(NOWHERE);
        (self.place_in)(thing, PLACE.as_ptr() as usize, time, self.question.zone, 0);
        PLACE.get()
    }

    /// A kept place of `zone` but the asker's own reaches ours, which is at `from` there.
    fn is_kept(&self, zone: usize, from: [f32; 3]) -> bool {
        let first = lists::word(zone, KEPT[1]);
        nodes(first, zone + KEPT[0]).any(|node| {
            add(&SEEN[0], 1);
            let own = Address::new(node);
            own.offset(NODE[3]).load_plain::<u64>() != self.question.more[asked::OWN_PLACE]
                && boxes::touches(&own.offset(NODE[4]).load_plain::<Block>(), from, self.size)
        })
    }

    /// The kept places of the zone and its neighbours.
    fn kept(&self, now: f64) -> Result<(), Why> {
        let ran_out = |zone: usize| {
            let next = Address::new(zone).offset(KEPT[2]).load_plain::<f64>();
            next > -0.9999 && next <= now
        };
        let look = |zone: usize, is_own: bool| {
            if ran_out(zone) {
                return Err(Why::RanOut);
            }
            if lists::kept(zone) == 0 {
                return Ok(());
            }
            let from = if is_own { self.from } else { seen_from(&self.place_of(zone, now), self.from) };
            if self.is_kept(zone, from) { Err(Why::Kept) } else { Ok(()) }
        };
        let mut found = look(self.question.zone, true);
        lists::neighbours(self.x4, self.question.zone, |zone| {
            if found.is_ok() {
                found = look(zone, false);
            }
        });
        found
    }

    /// What stands still in the zone.
    fn still(&self, vector: usize) -> Result<(), Why> {
        let [first, end] = Address::new(vector).load_plain::<[usize; 2]>();
        add(&SEEN[1], (end.wrapping_sub(first) / BYTES) as u64);
        let mut all = (first..end).step_by(BYTES).map(|at| Address::new(at).load_plain::<Block>());
        if all.any(|own| boxes::touches(&own, self.from, self.size)) { Err(Why::Still) } else { Ok(()) }
    }

    /// The box of `thing` and where it stands.
    fn block(&self, thing: usize, time: f64) -> Option<Block> {
        let table = Address::new(lists::word(thing, 0));
        let box_of =
            table.offset(BOX_OF).load_plain::<Address>().as_c_fn::<extern "C" fn(usize) -> usize>()?;
        let mut own = Address::new(box_of(thing)).load_plain::<[f32; OWN]>();
        if self.question.flag(asked::JOINED) && lists::is(thing, lists::IS_A, SHIP) {
            own = joined(&own, &Address::new(thing).offset(SECOND).load_plain());
        }
        let place = self.place_of(thing, time);
        let mut block = [0.0; FLOATS];
        block[..OWN].copy_from_slice(&own);
        block[OWN..].copy_from_slice(&place);
        Some(block)
    }

    /// Everything with a body of its own in the zone and its neighbours, but the asker and the ship at whose dock it stands.
    fn things(&self, count: usize, time: f64) -> Result<(), Why> {
        let asker = self.question.more[asked::ASKER] as usize;
        let dock = if asker == 0 { 0 } else { lists::dock_of(self.x4, asker) };
        let mut others = 0;
        for thing in (0..count).map(lists::walked).filter(|&own| own != asker && own != dock) {
            others += 1;
            let block = self.block(thing, time).ok_or(Why::Odd)?;
            let has_docks = self.question.flag(asked::WIDER) && lists::is(thing, lists::IS_A, HAS_DOCKS);
            if boxes::touches(&block, self.from, self.size) {
                return Err(Why::Thing);
            }
            if has_docks && boxes::touches(&block, self.from, self.size + WIDE) {
                return Err(Why::Docks);
            }
        }
        add(&SEEN[2], others);
        if others == 0 { Err(Why::Alone) } else { Ok(()) }
    }
}

/// Nothing reaches the place `question` asks for.
fn is_clear(x4: &X4, question: &Question) -> Result<(), Why> {
    let now =
        tls::block_load::<f64>(thread_state::GAME_TIME).filter(|_| question.is_plain()).ok_or(Why::Odd)?;
    let place_in = image::address(component::function::TRANSFORM_RELATIVE_TO.rva).as_c_fn::<PlaceIn>();
    let [x, y, z, _] = Address::new(question.from).load_plain::<[f32; 4]>();
    let asked = Asked {
        x4,
        question,
        from: [x, y, z],
        size: f32::from_bits(question.more[asked::SIZE] as u32),
        place_in: place_in.ok_or(Why::Odd)?,
    };
    let still = lists::still(question.zone, question.flag(asked::SHORTER));
    if lists::word(question.zone, lists::STILL[0]) == 0 || still == 0 {
        return Err(Why::Unmade);
    }
    let mut since = os::now_ns();
    let mut lap = |at: usize| {
        let now = os::now_ns();
        add(&LAPS[at], now.saturating_sub(since));
        since = now;
    };
    let kept = if question.flag(asked::KEPT) { asked.kept(now) } else { Ok(()) };
    lap(0);
    kept?;
    let found = asked.still(still);
    lap(1);
    found?;
    let count = lists::walk(x4, question.zone);
    lap(3);
    let found = asked.things(count, f64::from_bits(question.more[asked::TIME]));
    lap(2);
    found
}

/// The answer's place, when it is the place asked for; None: the question is X4's.
pub(super) fn answer(x4: &X4, question: &Question) -> Option<usize> {
    match is_clear(x4, question) {
        Ok(()) => {
            add(&CLEAR, 1);
            Some(asked::untouched(x4, question))
        }
        Err(why) => {
            add(&LEFT[why as usize], 1);
            None
        }
    }
}

/// The row's part: answered here; left to X4, by `Why`; `SEEN`; the microseconds of `LAPS`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("qpl_clear", CLEAR.load(Relaxed));
    let mut all = |name: &str, numbers: &[AtomicU64], parts: u64| {
        row.key(name);
        for (i, number) in numbers.iter().enumerate() {
            if i != 0 {
                row.append_char(b':');
            }
            row.append_u64(number.load(Relaxed) / parts);
        }
    };
    all("qpl_left", &LEFT, 1);
    all("qpl_seen", &SEEN, 1);
    all("qpl_us", &LAPS, 1000);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter turn about the height: what lies before the one who is turned lies to the side of the zone.
    #[test]
    fn a_place_is_seen_from_a_turned_frame() {
        let turned = [100.0, 0.0, 50.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
        assert_eq!(seen_from(&turned, [110.0, 3.0, 50.0]), [0.0, 3.0, 10.0]);
        assert_eq!(seen_from(&NOWHERE, [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    }

    /// Two boxes become the one round both.
    #[test]
    fn two_boxes_are_one_round_both() {
        let one = [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 9.0, 0.0, 0.0, 0.0];
        let two = [2.0, 0.5, 1.0, 0.0, 5.0, 0.0, 0.0, 0.0, 9.0, 0.0, 0.0, 0.0];
        let both = joined(&one, &two);
        assert_eq!([both[0], both[4]], [4.0, 3.0]);
        assert_eq!([both[1], both[5]], [1.0, 0.0]);
    }

    /// The tree is gone through as X4 does, left to right, and a single or no node is no trap.
    #[test]
    fn the_tree_of_kept_places_is_gone_through_in_order() {
        // 0 the end, 1 the root, 2 left of it, 3 right of it, 4 left of 3: [up, left, right]
        static TREE: Cell<[[usize; 3]; 5]> = Cell::new([[0; 3]; 5]);
        let at = |i: usize| TREE.as_ptr() as usize + i * size_of::<[usize; 3]>();
        TREE.set([
            [at(1), at(1), at(1)],
            [at(0), at(2), at(3)],
            [at(1), 0, 0],
            [at(1), at(4), 0],
            [at(3), 0, 0],
        ]);
        assert!(nodes(at(2), at(0)).eq([at(2), at(1), at(4), at(3)]));
        assert_eq!(nodes(at(0), at(0)).count(), 0);
    }
}
