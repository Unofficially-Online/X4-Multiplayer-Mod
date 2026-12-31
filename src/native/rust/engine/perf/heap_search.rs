//! X4's two walks over its free graphics memory, four places at a time (`X4MP_HEAP_SEARCH`: 0 or unset off, 1 X4's own
//! walks with ours held against them, 2 ours).
//!
//! In a battle X4 makes about a hundred buffers a step for meshes that changed, at the head of its frame and with the
//! simulation held (`VideoBase::FlushDynamicMeshUploads`), and gives as many back when the picture is drawn. For each it
//! walks a list of all free pieces of its graphics memory: 10,000 to 15,000 places (memory of two running games), three
//! in four of them slivers left over by alignment. Sampled in a battle of 186 ships: 57 in 100 of the call's time is
//! that walk. What it finds stays the same, place for place (`x4::heap_search`).
//!
//! Nothing of the simulation, not even of the picture: each PC may have it or not. Without AVX2 the walks stay X4's.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::facts::{Site as Fact, SiteKind};
use x4::heap_search::{self, Way};
use x4::patch::{self, CodePage, Frozen, Site};
use x4::thread::{self, CONTROL};
use x4::{Cell, Row, image};

use super::ab::{self, Change};
use super::switches;

/// The jumps to the thunks, near X4's code.
type Page = CodePage<4096>;
/// Room for each.
const STRIDE: u32 = 16;
/// The most places changed at once.
const MOST: usize = 3;
/// Tries to hold the other threads outside those places.
const ATTEMPTS: u32 = 50;
/// On: the last instructions before each loop, from `x4::heap_search`'s thunks done there.
static BEFORE: [Fact; 2] = [
    here(0x102_0ab3, &[0x4d, 0x8b, 0xf5, 0x49, 0xf7, 0xd6]), // mov r14, r13; not r14
    here(0x102_1029, &[0x49, 0x8b, 0xcf, 0x0f, 0x1f, 0x40, 0x00]), // mov rcx, r15; nop
];
/// Compared: the first question behind each loop.
static BEHIND: [Fact; MOST] = [
    here(0x102_0b30, &[0x48, 0x83, 0xff, 0xff, 0x0f, 0x84, 0x09, 0x02, 0x00, 0x00]), // a close one?
    here(0x102_1051, &[0x49, 0x83, 0xfa, 0xff, 0x0f, 0x84, 0xf5, 0x00, 0x00, 0x00]), // with one behind it: one before?
    here(0x102_10e4, &[0x4d, 0x3b, 0xd1, 0x0f, 0x84, 0x98, 0x00, 0x00, 0x00]), // with none behind it: one before?
];
/// Where the thunks go on.
const WAYS: [(Way, u32); heap_search::WAYS] = [
    (Way::SearchLoop, 0x102_0ab9),
    (Way::SearchOver, 0x102_0b30),
    (Way::SearchClose, 0x102_0b3a),
    (Way::SearchNone, 0x102_0d43),
    (Way::ReturnLoop, 0x102_1030),
    (Way::ReturnOver, 0x102_10da),
    (Way::ReturnBoth, 0x102_105b),
    (Way::ReturnBehind, 0x102_1150),
    (Way::ReturnBefore, 0x102_10ed),
    (Way::ReturnNone, 0x102_1185),
];

/// Whole instructions in the middle of a function of X4's; a jump in them stays inside it.
const fn here(rva: u32, bytes: &'static [u8]) -> Fact {
    Fact::new(rva, bytes, None, 0, SiteKind::Entry, 0)
}

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's walks, ours held against them.
const COMPARE: u32 = 1;
/// Ours.
const OURS: u32 = 2;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// 0 not tried, 1 the thunks are in, 2 refused, 3 no AVX2.
static STATE: AtomicU32 = AtomicU32::new(0);
/// The thunks are in.
const IN: u32 = 1;
/// The patches.
static SITES: [Site; MOST] = [const { Site::new() }; MOST];
/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);

/// The switch's value from its text.
const fn mode_of(text: &[u8]) -> u32 {
    match text {
        b"1" => COMPARE,
        b"2" => OURS,
        _ => 0,
    }
}

/// The switch.
fn mode() -> u32 {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let used = switches::setting(c"X4MP_HEAP_SEARCH", &mut text) as usize;
    let read = mode_of(text.get(..used).unwrap_or(&[]));
    MODE.store(read, Relaxed);
    read
}

/// The switch asks for it.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// The places `mode` changes.
fn places(mode: u32) -> &'static [Fact] {
    if mode == COMPARE { &BEHIND } else { &BEFORE }
}

/// Frame thread, a step begins: the thunks in once, then on or off for this step.
pub(crate) fn step_begin() {
    if !requested() {
        return;
    }
    if STATE.load(Relaxed) == 0 {
        STATE.store(
            if !heap_search::wide() {
                3
            } else if take_over(mode()) {
                IN
            } else {
                2
            },
            Relaxed,
        );
    }
    heap_search::set(mode() == OURS && ab::on(Change::HeapSearch));
}

/// The jumps to the thunks on a page near X4's code, and X4's places aimed at them.
fn prepare(mode: u32) -> Option<Page> {
    let (places, thunks) = (places(mode), heap_search::thunks(mode == COMPARE));
    if !places.iter().all(|place| image::mapped(place.rva))
        || !WAYS.iter().all(|&(_, rva)| image::mapped(rva))
    {
        return None;
    }
    for (way, rva) in WAYS {
        heap_search::set_way(way, image::address(rva));
    }
    let page = Page::near(&places[0], |page: Page| {
        places.iter().enumerate().all(|(i, place)| {
            SITES[i].aim_entry(place, c"heap_search", page.address_at(i as u32 * STRIDE));
            SITES[i].aimed()
        })
    })?;
    let written = page.write(|writer| {
        (0..places.len()).all(|i| thunks[i].is_some_and(|thunk| writer.jump(i as u32 * STRIDE, thunk)))
    });
    written.then_some(page)
}

/// Frame thread, between two steps: X4's places jump to the thunks, all or none.
fn take_over(mode: u32) -> bool {
    let page = PAGE.get().or_else(|| prepare(mode));
    PAGE.set(page);
    let ok = page.is_some() && swap(mode, true);
    if !ok {
        swap(mode, false); // those that were taken
    }
    ok
}

/// `rip` stands behind the first byte of a changed place: these are two instructions in the middle of functions that
/// other threads run too, and a thread held between them would go on inside our jump (or inside X4's instruction).
fn inside(places: &[Fact], start_of: impl Fn(u32) -> u64, rip: u64) -> bool {
    places.iter().any(|place| {
        let start = start_of(place.rva);
        rip > start && rip < start + place.original().len() as u64
    })
}

/// Every other thread held and none inside a place; None after `ATTEMPTS` tries (all go on).
fn freeze_clear(places: &[Fact]) -> Option<Frozen> {
    let clear = |rip| !inside(places, |rva| image::address(rva).value() as u64, rip);
    for _ in 0..ATTEMPTS {
        let frozen = patch::freeze()?;
        if frozen.threads().all(|(t, _)| t.context(CONTROL).is_some_and(|c| clear(c.rip()))) {
            return Some(frozen);
        }
        frozen.thaw();
        thread::sleep(1);
    }
    None
}

/// The places of `mode` ours, or X4's again, with every other thread held outside them; false: at least one refused.
fn swap(mode: u32, on: bool) -> bool {
    let places = places(mode);
    let Some(frozen) = freeze_clear(places) else { return false };
    let ok = SITES[..places.len()].iter().fold(true, |ok, site| {
        let done = if on { site.installed() || site.install() } else { !site.installed() || site.restore() };
        done && ok
    });
    frozen.thaw();
    ok
}

/// X4's instructions back at the gate's stop; false when one stayed ours.
pub(crate) fn restore() -> bool {
    heap_search::set(false);
    STATE.swap(0, Relaxed) != IN || swap(mode(), false)
}

/// `hs_n` walks for a piece, `hs_places` the places in their lists, `hs_diff` X4 found another; `hs_back_*` the same for
/// pieces that come back.
pub(crate) fn fields(row: &mut Row<'_>) {
    let [search, back] = heap_search::counts();
    row.uint("hs", mode());
    row.uint("hs_in", STATE.load(Relaxed));
    row.u64("hs_n", search[0]);
    row.u64("hs_places", search[1]);
    row.u64("hs_diff", search[2]);
    row.u64("hs_back_n", back[0]);
    row.u64("hs_back_places", back[1]);
    row.u64("hs_back_diff", back[2]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only 1 and 2 are values.
    #[test]
    fn the_switch_reads_two_values() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"3", b"21"].map(mode_of), [0, 0, COMPARE, OURS, 0, 0]);
    }

    /// Off: nothing is touched, nothing is put back. Then every thunk with X4's registers and stack: each kind of
    /// answer, on, off and looking only (one test: both use the walks' own switch).
    #[test]
    fn off_touches_nothing_and_the_thunks_answer() {
        assert!(!requested());
        step_begin();
        assert_eq!(STATE.load(Relaxed), 0);
        assert!(restore());
        assert!(SITES.iter().all(|site| !site.installed()));
        assert_eq!(x4::selftest::heap::thunks(), 0, "the number of the case that went wrong");
    }

    /// The thunks go on behind the instructions they do, and every way of X4's is named once and in the thunks' order.
    #[test]
    fn the_ways_meet_x4s_instructions() {
        let behind = |place: &Fact| place.rva + place.original().len() as u32;
        let way = |way: Way| WAYS[way as usize].1;
        assert!(WAYS.iter().enumerate().all(|(i, &(way, _))| way as usize == i));
        assert_eq!([&BEFORE[0], &BEFORE[1]].map(behind), [way(Way::SearchLoop), way(Way::ReturnLoop)]);
        assert_eq!(BEHIND[0].rva, way(Way::SearchOver));
        let after = BEHIND.each_ref().map(behind);
        assert_eq!(after, [way(Way::SearchClose), way(Way::ReturnBoth), way(Way::ReturnBefore)]);
        // each question's jump: its last four bytes, from its end
        let jumps = BEHIND.each_ref().map(|place| {
            let bytes = place.original();
            let far = bytes.last_chunk::<4>().map_or(0, |last| u32::from_le_bytes(*last));
            behind(place) + far
        });
        assert_eq!(jumps, [way(Way::SearchNone), way(Way::ReturnBehind), way(Way::ReturnNone)]);
    }

    /// A thread may be held in front of a place or behind it, not between its two instructions.
    #[test]
    fn no_thread_is_held_inside_a_place() {
        let start_of = |rva: u32| 0x1_4000_0000 + u64::from(rva);
        for places in [&BEFORE[..], &BEHIND] {
            for place in places {
                let (start, long) = (start_of(place.rva), place.original().len() as u64);
                let held = |rip| inside(places, start_of, rip);
                assert!(!held(start - 1) && !held(start) && !held(start + long));
                assert!((start + 1..start + long).all(held));
            }
        }
        // between the two instructions of each
        let between = |places: &[Fact], rva| inside(places, start_of, start_of(rva));
        assert!([0x102_0ab6, 0x102_102c].iter().all(|&rva| between(&BEFORE, rva)));
        assert!([0x102_0b34, 0x102_1055, 0x102_10e7].iter().all(|&rva| between(&BEHIND, rva)));
    }

    /// No place, in an answer.
    const NONE: u32 = u32::MAX;

    /// X4's walk for a piece, one place after the other: the close one and the largest.
    fn piece_plain(list: &[[u64; 3]], need: u64, mask: u64) -> [u32; 2] {
        let (mut close, mut largest) = (None::<(u32, u64)>, None::<(u32, u64)>);
        for (i, &[start, size, _]) in (0..).zip(list) {
            let pad = ((start + mask) & !mask) - start;
            if pad == 0 && size == need {
                close = Some((i, size));
                break;
            }
            if need + pad > size {
                continue;
            }
            if size <= mask + need && close.is_none_or(|(_, best)| size < best) {
                close = Some((i, size));
            }
            if largest.is_none_or(|(_, most)| size > most) {
                largest = Some((i, size));
            }
        }
        [close, largest].map(|found| found.map_or(NONE, |(i, _)| i))
    }

    /// X4's walk for a returned piece's neighbours: the one before it and the one behind it.
    fn neighbours_plain(list: &[[u64; 3]], start: u64, end: u64) -> [u32; 2] {
        let mut found = [NONE; 2];
        for (i, &[at, size, _]) in (0..).zip(list) {
            let which = if at + size == start { 0 } else { 1 };
            if size == 0 || which == 1 && at != end {
                continue;
            }
            found[which] = i;
            if found[1 - which] != NONE {
                break;
            }
        }
        found
    }

    /// A small generator (xorshift): the same numbers in every run.
    struct Numbers(u64);
    impl Numbers {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % n
        }
    }

    /// Room for the longest list.
    const LONGEST: usize = 700;

    /// `count` pieces of one heap in any order, many slivers, some places empty.
    fn heap(numbers: &mut Numbers, places: &mut [[u64; 3]]) {
        let mut at = 0;
        for place in places.iter_mut() {
            at += 16 * numbers.below(40); // 0: right behind the one before
            let size = match numbers.below(8) {
                0 => 0,
                1 => 256 * (1 + numbers.below(64)),
                2 => 16 * (1 + numbers.below(4096)),
                _ => 4 * (1 + numbers.below(31)),
            };
            *place = if size == 0 { [0; 3] } else { [at, size, numbers.below(1 << 60)] };
            at += size;
        }
        for i in (1..places.len()).rev() {
            places.swap(i, numbers.below(i as u64 + 1) as usize);
        }
    }

    /// The length of list number `round`: every short one, then any.
    fn length(numbers: &mut Numbers, round: usize) -> usize {
        if round < 200 { round / 4 } else { numbers.below(LONGEST as u64) as usize }
    }

    /// Four at a time finds what one at a time finds, in lists of every length and for every kind of wish.
    #[test]
    fn a_piece_is_found_as_x4_finds_it() {
        if !heap_search::wide() {
            return;
        }
        let (mut numbers, mut room, mut kinds) =
            (Numbers(0x9e37_79b9_7f4a_7c15), [[0; 3]; LONGEST], [0u32; 3]);
        for round in 0..6_000 {
            let count = length(&mut numbers, round);
            let list = &mut room[..count];
            heap(&mut numbers, list);
            let mask = [0, 15, 63, 255, 4095][numbers.below(5) as usize];
            let need = match numbers.below(3) {
                // a wish that a piece meets to the byte
                0 if count > 0 => list[numbers.below(count as u64) as usize][1].max(1),
                1 => 1 + numbers.below(300),
                _ => 256 * (1 + numbers.below(300)),
            };
            let plain = piece_plain(list, need, mask);
            let quick = heap_search::piece_for(list, need, mask).unwrap_or([0; 2]);
            assert_eq!(quick[0], plain[0], "round {round}, {count} places, {need} bytes, mask {mask}");
            if plain[0] == NONE {
                assert_eq!(quick[1], plain[1], "round {round}, {count} places, {need} bytes, mask {mask}");
            }
            kinds[if plain[0] != NONE { 0 } else { 1 + usize::from(plain[1] == NONE) }] += 1;
        }
        assert!(kinds.iter().all(|&n| n > 200), "{kinds:?}");
    }

    /// Of pieces of one size the first; a size beyond the signed numbers is the largest of all.
    #[test]
    fn equal_and_odd_sizes_are_x4s_too() {
        if !heap_search::wide() {
            return;
        }
        let mut list = [[0; 3]; 23];
        for (i, place) in (0..).zip(&mut list) {
            *place = [i * 0x1000 + 16, 0x800, 0];
        }
        assert_eq!(heap_search::piece_for(&list, 0x701, 0xff), Some([0, 0]));
        assert_eq!(heap_search::piece_for(&list, 0x700, 0x7ff), Some([NONE; 2]));
        assert_eq!(heap_search::piece_for(&list, 0x700, 0xf).map(|found| found[1]), Some(0));
        list[10][1] = u64::MAX - 5;
        assert_eq!(heap_search::piece_for(&list, 0x700, 0xf), Some([NONE, 10]));
        list[21] = [21 * 0x1000, 0x700, 0];
        assert_eq!(heap_search::piece_for(&list, 0x700, 0xf).map(|found| found[0]), Some(21));
    }

    /// A returned piece finds the neighbours X4 finds: both, one or none, wherever they stand.
    #[test]
    fn neighbours_are_found_as_x4_finds_them() {
        if !heap_search::wide() {
            return;
        }
        let (mut numbers, mut room, mut kinds) =
            (Numbers(0x2545_f491_4f6c_dd1d), [[0; 3]; LONGEST], [0u32; 4]);
        for round in 0..6_000 {
            let count = length(&mut numbers, round);
            let list = &mut room[..count];
            heap(&mut numbers, list);
            let (mut start, mut end) = (numbers.below(1 << 20) | 1, 1 << 40);
            if count > 0 {
                let mut any = || list[numbers.below(count as u64) as usize];
                let ([at, size, _], [behind, ..]) = (any(), any());
                if round % 4 != 0 {
                    start = at + size;
                }
                if round % 3 != 0 {
                    end = behind;
                }
            }
            let plain = neighbours_plain(list, start, end);
            assert_eq!(
                heap_search::neighbours_of(list, start, end),
                Some(plain),
                "round {round}, {count} places"
            );
            kinds[usize::from(plain[0] != NONE) + 2 * usize::from(plain[1] != NONE)] += 1;
        }
        assert!(kinds.iter().all(|&n| n > 200), "{kinds:?}");
    }
}
