//! How much of X4's map is the same as in the picture before (`X4MP_MAP_LAYERS=1`, a test's: it only looks, and it
//! costs time of its own; unset for players).
//!
//! X4 lays the map out anew in every picture (0xdb8580): eight layers of sprites, by material, and beside them things
//! with a model and a place. At its end each layer's sprites become draw items (0xda3420) and the layer goes to the
//! screen (0xfa1410), from the fog of war (layer 1) to the priority texts (layer 8).
//!
//! Every sprite and every thing gets a number made of all its bytes. Counted for each layer: how many there are, how
//! many were there in the picture before, and the pictures in which all were the same ones. Where the sprites of two
//! pictures are as many, it is counted too which of their twenty words differ. And the time of X4's own work between
//! five places of the layout.
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{render, render_frame_data};
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image, lockstep, os};

use super::v3_register;

/// X4's calls in the layout that are ours: four in which it stands at the beginning of a part, a layer's sprites
/// made draw items, and the layer handed over.
static CALLS: [Fact; 6] = [
    call(0xdb_88ba, 0xdc_2bf0),
    call(0xdb_8925, 0xdc_2900),
    call(0xdb_adad, 0xe4_d880),
    call(0xdb_b76b, 0xc_ac80),
    call(0xdb_e2b4, 0xda_3420),
    call(0xdb_e2c9, 0xfa_1410),
];
/// The call that makes a layer's sprites draw items.
const SPRITES: usize = 4;
/// The one that hands it over.
const LAYER: usize = 5;
/// X4's functions there, as far as they have words to hand on: most have one or two.
type Call = extern "C" fn(usize, usize, usize, usize) -> usize;

/// One of them.
const fn call(rva: u32, target: u32) -> Fact {
    Fact::new(rva, &[], None, target, SiteKind::Call, 0)
}

/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(v3_register::UNREAD);
/// The calls were tried in this session.
static TRIED: AtomicU32 = AtomicU32::new(0);
/// Our patches of them.
static SITES: [Site; CALLS.len()] = [const { Site::new() }; CALLS.len()];
/// Our jumps' bytes.
const PAGE: usize = 4096;
/// The jumps (kept across sessions).
static STUBS: [Cell<Option<Stub<PAGE>>>; CALLS.len()] = [const { Cell::new(None) }; CALLS.len()];

/// The layers, from 1 on, and one for what goes to none of them (0).
const LAYERS: usize = 9;
/// A number for each layer.
type Each = [AtomicU64; LAYERS];

/// Pictures; those with the camera of the picture before; those of another map than the one before.
static PICTURES: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Pictures in which a layer was the same as before, and those of them with another camera.
static SAME: [Each; 2] = [const { [const { AtomicU64::new(0) }; LAYERS] }; 2];
/// Sprites: all, and those that were there before.
static SPRITE_COUNTS: [Each; 2] = [const { [const { AtomicU64::new(0) }; LAYERS] }; 2];
/// Things: all, and those that were there before.
static THING_COUNTS: [Each; 2] = [const { [const { AtomicU64::new(0) }; LAYERS] }; 2];
/// Materials.
static MATERIALS: Each = [const { AtomicU64::new(0) }; LAYERS];
/// Sprites compared word by word, and which of their words differed.
static WORDS: [AtomicU64; SPRITE / 4 + 1] = [const { AtomicU64::new(0) }; SPRITE / 4 + 1];
/// Nanoseconds: the four parts, and the making of the draw items with the handing over.
static TIME: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// Numbers known at once: a power of two.
const KNOWN: usize = 1 << 16;
/// What two pictures had, by number.
static SEEN: [[AtomicU32; KNOWN]; 2] = [const { [const { AtomicU32::new(0) }; KNOWN] }; 2];
/// Sprites of a layer that are compared word by word.
const KEPT: usize = 2048;
/// Those of the picture before.
static BEFORE: [[[AtomicU32; SPRITE / 4]; KEPT]; LAYERS] =
    [const { [const { [const { AtomicU32::new(0) }; SPRITE / 4] }; KEPT] }; LAYERS];

/// The map that is laid out, since when, and in which part X4 is.
static NOW: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Things in X4's list when the layout began, and when its sprites began to follow.
static THINGS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// This picture: each layer's list, sum and sprites.
static LISTS: [AtomicUsize; LAYERS] = [const { AtomicUsize::new(0) }; LAYERS];
/// The sums, of this picture and the one before.
static SUMS: [Each; 2] = [const { [const { AtomicU64::new(0) }; LAYERS] }; 2];
/// The sprites, the same.
static COUNTS: [Each; 2] = [const { [const { AtomicU64::new(0) }; LAYERS] }; 2];
/// The camera's sum, the same.
static CAMERA: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Bytes of a sprite.
const SPRITE: usize = 0x50;
/// A layer's materials: the tree's own node, its first node; a node's parent, left and right one; a material's
/// order, itself, its sprites from here to there.
const TREE: usize = 0xa0;
const FIRST: usize = 0x20;
const NODE: usize = 8;
/// More materials or sprites are no layer of X4's.
const MOST: usize = 1 << 17;
/// A list's camera, and as much of it as says from where the map is seen.
const VIEW: [usize; 2] = [0x10, 0x200];
/// X4's lists of things in the half it writes: each one's layer, its model, its place.
const OF_LAYER: usize = 0x78;
const MODEL: usize = 0x90;
const PLACE: usize = 0x30;
/// Bytes of a place.
const PLACE_BYTES: usize = 0x40;

/// The part is asked for.
pub(super) fn requested() -> bool {
    v3_register::read(c"X4MP_MAP_LAYERS", &MODE) != 0
}

/// Frame thread, a step begins: X4's calls are ours from the first one on, or none.
pub(super) fn step_begin() {
    if !requested() || TRIED.swap(1, Relaxed) != 0 {
        return;
    }
    if !(0..CALLS.len()).all(take_over) {
        put_back();
    }
}

/// What stands in the place of call `n`.
fn ours(n: usize) -> Code {
    match n {
        0 => Code::of::<Call>(part::<0>),
        1 => Code::of::<Call>(part::<1>),
        2 => Code::of::<Call>(part::<2>),
        3 => Code::of::<Call>(part::<3>),
        SPRITES => Code::of::<Call>(sprites),
        _ => Code::of::<Call>(layer),
    }
}

/// X4's call `n` goes there; false: it was not X4's.
fn take_over(n: usize) -> bool {
    let (site, fact) = (&SITES[n], &CALLS[n]);
    if site.installed() {
        return true;
    }
    if !image::mapped(fact.rva) || !image::mapped(fact.target) {
        return false;
    }
    site.aim_call(fact, c"map_layers", None);
    let stub = STUBS[n].get().or_else(|| Stub::near(fact, ours(n), |code| site.reaches(code)));
    let Some(stub) = stub else { return false };
    STUBS[n].set(Some(stub));
    site.aim_call(fact, c"map_layers", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// X4's calls as they were; false: one did not go back.
fn put_back() -> bool {
    SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back)
}

/// At the gate's stop.
pub(super) fn restore() -> bool {
    TRIED.store(0, Relaxed);
    NOW[0].store(0, Relaxed);
    put_back()
}

/// X4's own call `n`, and how long it took.
fn own(n: usize, words: [usize; 4]) -> (usize, u64) {
    let start = os::now_ns();
    let [a, b, c, d] = words;
    let out = image::address(CALLS[n].target).as_c_fn::<Call>().map_or(0, |own| own(a, b, c, d));
    (out, os::now_ns().saturating_sub(start))
}

/// The half X4 writes its things into.
fn half() -> Address {
    let writes = image::address(render::global::READ_INDEX.rva).load_plain::<u32>() ^ 1;
    let size = render_frame_data::proposed::HALF_BYTES as usize;
    image::address(render_frame_data::global::INSTANCE.rva).offset(writes as usize * size)
}

/// Things there.
fn things() -> usize {
    let [first, end]: [usize; 2] = half().offset(OF_LAYER).load_plain();
    end.saturating_sub(first) / size_of::<usize>()
}

/// Part `n` ends here, and the next one begins.
fn passes(n: usize) {
    let now = os::now_ns();
    let last = NOW[1].swap(now, Relaxed);
    if n != 0 {
        TIME[n - 1].fetch_add(now.saturating_sub(last), Relaxed);
    }
}

/// In the place of X4's calls at the beginning of a part; with the first one the layout begins.
extern "C" fn part<const N: usize>(a: usize, b: usize, c: usize, d: usize) -> usize {
    if N == 0 {
        PICTURES[0].fetch_add(1, Relaxed);
        if NOW[0].swap(a as u64, Relaxed) != a as u64 {
            PICTURES[2].fetch_add(1, Relaxed);
        }
        NOW[2].store(0, Relaxed);
        THINGS[0].store(things(), Relaxed);
        LISTS.iter().for_each(|list| list.store(0, Relaxed));
    }
    passes(N);
    own(N, [a, b, c, d]).0
}

/// The number of `words` in `layer`; never 0.
fn number(layer: usize, words: impl Iterator<Item = u64>) -> u64 {
    words.fold(0x9e37_79b9_7f4a_7c15 ^ layer as u64, |sum, word| lockstep::mix(sum ^ word).wrapping_add(1)) | 1
}

/// It is there in this picture; true: it was in the one before.
fn see(number: u64) -> bool {
    let bank = PICTURES[0].load(Relaxed) as usize & 1;
    let short = (number >> 32) as u32 | 1;
    let find = |bank: usize, empty: bool| {
        let rows = (0..KNOWN).map(|step| (number as usize >> 1).wrapping_add(step) & (KNOWN - 1));
        rows.take(64).map(|at| &SEEN[bank][at]).find(|own| {
            let own = own.load(Relaxed);
            own == short || (empty && own == 0)
        })
    };
    if let Some(own) = find(bank, true) {
        own.store(short, Relaxed);
    }
    find(bank ^ 1, false).is_some()
}

/// The node behind `node` in X4's tree, as X4 goes: the first one of its right branch, else the first above it whose
/// left branch it is in.
fn next(node: Address) -> Address {
    let word = |at: Address, n: usize| at.offset(n * size_of::<usize>()).load_plain::<Address>();
    let mut at = word(node, 2);
    if !at.is_null() {
        while !word(at, 1).is_null() {
            at = word(at, 1);
        }
        return at;
    }
    let mut from = node;
    at = word(node, 0);
    while word(at, 1).value() != from.value() {
        from = at;
        at = word(at, 0);
    }
    at
}

/// Every sprite of the layer in `lists`: its sum and how many; `layer`: which one it is.
fn look(lists: Address, layer: usize) -> (u64, u64) {
    let end = lists.offset(TREE);
    let mut node = end.offset(FIRST).load_plain::<Address>();
    let (mut sum, mut count) = (0, 0);
    for _ in 0..MOST {
        if node.value() == end.value() || node.is_null() {
            break;
        }
        let words: [usize; NODE] = node.load_plain();
        let [order, material, first, last] = [words[4], words[5], words[6], words[7]];
        MATERIALS[layer].fetch_add(1, Relaxed);
        for at in (first..last).step_by(SPRITE).take(MOST) {
            let sprite: [u64; SPRITE / 8] = Address::new(at).load_plain();
            let one = number(layer, sprite.into_iter().chain([material as u64, order as u64]));
            SPRITE_COUNTS[1][layer].fetch_add(u64::from(see(one)), Relaxed);
            if let Some(kept) = BEFORE[layer].get(count as usize) {
                let half = |word: usize| (sprite[word / 2] >> (32 * (word & 1))) as u32;
                compare(kept, half, COUNTS[1][layer].load(Relaxed) > count);
            }
            sum = lockstep::mix(sum ^ one);
            count += 1;
        }
        node = next(node);
    }
    SPRITE_COUNTS[0][layer].fetch_add(count, Relaxed);
    (sum, count)
}

/// The sprite at the same place in the picture before (`there`): which of its words differ. Then this one is kept.
fn compare(kept: &[AtomicU32; SPRITE / 4], now: impl Fn(usize) -> u32, there: bool) {
    WORDS[SPRITE / 4].fetch_add(u64::from(there), Relaxed);
    for (word, own) in kept.iter().enumerate() {
        let differs = own.swap(now(word), Relaxed) != now(word);
        WORDS[word].fetch_add(u64::from(there && differs), Relaxed);
    }
}

/// In the place of the call that makes a layer's sprites draw items; the layers come one after the other.
extern "C" fn sprites(lists: usize, b: usize, c: usize, d: usize) -> usize {
    let layer = NOW[2].fetch_add(1, Relaxed) as usize + 1;
    if layer == 1 {
        passes(SPRITES);
        THINGS[1].store(things(), Relaxed);
        SEEN[PICTURES[0].load(Relaxed) as usize & 1].iter().for_each(|own| own.store(0, Relaxed));
    }
    if layer < LAYERS && NOW[0].load(Relaxed) != 0 {
        let (sum, count) = look(Address::new(lists), layer);
        SUMS[0][layer].store(sum, Relaxed);
        COUNTS[0][layer].store(count, Relaxed);
    }
    let (out, time) = own(SPRITES, [lists, b, c, d]);
    TIME[4].fetch_add(time, Relaxed);
    out
}

/// In the place of the call that hands a layer over; with the last one the picture is whole.
extern "C" fn layer(video: usize, target: usize, list: usize, which: usize) -> usize {
    let (out, time) = own(LAYER, [video, target, list, which]);
    TIME[4].fetch_add(time, Relaxed);
    let which = which as u32 as usize;
    if NOW[0].load(Relaxed) != 0 && which < LAYERS {
        LISTS[which].store(list, Relaxed);
        if which == LAYERS - 1 {
            whole(Address::new(list));
        }
    }
    out
}

/// The picture is whole: its things, and what is the same as in the one before.
fn whole(list: Address) {
    let half = half();
    let first = |list: usize| half.offset(list).load_plain::<Address>();
    let [layers, models, places] = [OF_LAYER, MODEL, PLACE].map(first);
    for i in (THINGS[0].load(Relaxed)..THINGS[1].load(Relaxed)).take(MOST) {
        let word = |list: Address| list.offset(i * size_of::<usize>()).load_plain::<usize>();
        let of = word(layers);
        let layer = LISTS.iter().position(|own| own.load(Relaxed) == of).unwrap_or(0);
        let place: [u64; PLACE_BYTES / 8] = places.offset(i * PLACE_BYTES).load_plain();
        let one = number(layer + LAYERS, place.into_iter().chain([word(models) as u64]));
        THING_COUNTS[0][layer].fetch_add(1, Relaxed);
        THING_COUNTS[1][layer].fetch_add(u64::from(see(one)), Relaxed);
        SUMS[0][layer].store(lockstep::mix(SUMS[0][layer].load(Relaxed) ^ one), Relaxed);
    }
    let view: [u64; VIEW[1] / 8] = list.offset(VIEW[0]).load_plain();
    CAMERA[0].store(number(0, view.into_iter()), Relaxed);
    let stands = CAMERA[0].load(Relaxed) == CAMERA[1].swap(CAMERA[0].load(Relaxed), Relaxed);
    PICTURES[1].fetch_add(u64::from(stands), Relaxed);
    for layer in 0..LAYERS {
        let sum = SUMS[0][layer].swap(0, Relaxed);
        let same = sum == SUMS[1][layer].swap(sum, Relaxed);
        SAME[0][layer].fetch_add(u64::from(same), Relaxed);
        SAME[1][layer].fetch_add(u64::from(same && !stands), Relaxed);
        COUNTS[1][layer].store(COUNTS[0][layer].swap(0, Relaxed), Relaxed);
    }
}

/// `name=a/b/c`.
fn list(row: &mut Row<'_>, name: &str, values: &[AtomicU64]) {
    let mut values = values.iter().map(|value| value.load(Relaxed));
    row.u64(name, values.next().unwrap_or(0));
    values.for_each(|value| _ = row.append_text("/").append_u64(value));
}

/// The `PERF_ENGINE` row's fields (cumulative; a layer's from 0, none, to 8).
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("ml", SITES.iter().filter(|site| site.installed()).count() as u32);
    list(row, "ml_pictures", &PICTURES);
    list(row, "ml_same", &SAME[0]);
    list(row, "ml_same_moved", &SAME[1]);
    list(row, "ml_materials", &MATERIALS);
    list(row, "ml_sprites", &SPRITE_COUNTS[0]);
    list(row, "ml_sprites_old", &SPRITE_COUNTS[1]);
    list(row, "ml_things", &THING_COUNTS[0]);
    list(row, "ml_things_old", &THING_COUNTS[1]);
    list(row, "ml_words", &WORDS);
    list(row, "ml_ns", &TIME);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// X4's tree: every node once, from the first to the one behind the last.
    #[test]
    fn the_tree_is_walked_as_x4_does() {
        // The end's left one is the top; 2 is the top, 1 left, 4 right with 3 on its left.
        let mut nodes = [[0usize; NODE]; 5];
        let at: [usize; 5] = core::array::from_fn(|i| nodes[i].as_ptr() as usize);
        nodes[0][1] = at[2];
        nodes[2][..3].copy_from_slice(&[at[0], at[1], at[4]]);
        nodes[1][0] = at[2];
        nodes[4][..2].copy_from_slice(&[at[2], at[3]]);
        nodes[3][0] = at[4];
        let mut node = Address::new(at[1]);
        for expected in [2, 3, 4, 0] {
            node = next(node);
            assert_eq!(node.value(), at[expected]);
        }
    }

    /// Two pictures of one layer: the same sprites are the same picture, one that moved is one that was not there.
    #[test]
    fn a_sprite_that_was_there_is_known() {
        let mut sprites = [[1u32; SPRITE / 4], [2; SPRITE / 4], [3; SPRITE / 4]];
        let mut lists = [0usize; (TREE + FIRST) / 8 + 1];
        let mut node = [0usize; NODE];
        let end = lists.as_ptr() as usize + TREE;
        let first = sprites.as_ptr() as usize;
        [node[0], node[4], node[5]] = [end, 7, 8];
        [node[6], node[7]] = [first, first + size_of_val(&sprites)];
        lists[TREE / 8 + 1] = node.as_ptr() as usize;
        lists[(TREE + FIRST) / 8] = node.as_ptr() as usize;
        let picture = |lists: &[usize]| {
            PICTURES[0].fetch_add(1, Relaxed);
            SEEN[PICTURES[0].load(Relaxed) as usize & 1].iter().for_each(|own| own.store(0, Relaxed));
            let old = SPRITE_COUNTS[1][3].load(Relaxed);
            let (sum, count) = look(Address::new(lists.as_ptr() as usize), 3);
            COUNTS[1][3].store(count, Relaxed);
            (sum, count, SPRITE_COUNTS[1][3].load(Relaxed) - old)
        };
        let before = picture(&lists);
        assert_eq!((before.1, before.2), (3, 0));
        assert_eq!(picture(&lists), (before.0, 3, 3));
        assert_eq!(WORDS.each_ref().map(|word| word.load(Relaxed)).iter().sum::<u64>(), 3);
        sprites[1][5] = 9;
        let moved = picture(&lists);
        assert!(moved.0 != before.0);
        assert_eq!((moved.1, moved.2), (3, 2));
        assert_eq!((WORDS[5].load(Relaxed), WORDS[SPRITE / 4].load(Relaxed)), (1, 6));
        assert_eq!(MATERIALS[3].load(Relaxed), 3);
    }

    /// Off, nothing is taken over.
    #[test]
    fn off_nothing_is_taken_over() {
        assert!(!requested());
        step_begin();
        assert_eq!(TRIED.load(Relaxed), 0);
    }
}
