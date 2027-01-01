//! HOW MUCH ORE IS IN WHAT FALLS OUT OF A ROCK THAT BREAKS.
//! X4 shares what a rock holds out among its pieces. Before that it multiplies it by a number of its settings, which goes by how
//! skilled the crew of the ship is that hit the rock last (0x36d930, READING). In a sector with an owner a miner shoots on the
//! owner's PC alone. The others hear of the rock's end by a record and break it as well (`mined`, `leave`), but there nobody
//! has hit it: nothing is multiplied.
//! MEASURED (row 472, count94-new2-w, kit 0594, both PCs' saves of 30,262, 37,134 and 43,227): the pieces lay at the same places
//! with 42 ice on the owner's PC and 28 on the other, 2,984 and 1,989, ore 1,552 and 1,035; all pairs but for the rounding by
//! 1.5. All whole rocks held the same, 237 and 369 of them. No look at a hand-over compares what is in a rock. Behind the opening
//! a miner took the piece with 42 and 28 aboard, and its hold was another one on each PC from then on.
//!
//! WHAT IS DONE. The owner says in the record of the rock's end by how much X4 multiplies there (`word_for`), and every PC, the
//! owner too, breaks the rock with that (`breaks`): the one who hit it is not asked, for the owner's rock may be hit by somebody
//! else until the record is done. BEFORE A HAND-OVER the owner's last word on a sector says what is in each piece that lies
//! there (`says_all`), for a piece may have become another one since. Whole rocks have a word of their own (`rock_ore`).
//!
//! In `PERF_NEXT`. THE SAME ON EVERY PC: `sown_yi_told`, rocks whose end said it, and `sown_yi_sum`, made of them and of what was
//! said; `sown_yi_pieces`, pieces told at a hand-over, and `sown_yi_pieces_sum`; `sown_yi_rocks`, rocks and pieces in sectors in
//! the step they opened, and `sown_yi_rocks_sum`, made of what is in each: unlike with `_rocks` alike, a rock holds something
//! else on one PC. EACH PC'S OWN: `sown_yi_broke`, rocks broken with the owner's word; `sown_yi_otherwise`, those of them X4
//! would have multiplied by something else here: ABOVE 0 ON ONE PC THIS WAS NEEDED AND STANDS; `sown_yi_set`, pieces that held
//! something else here at a hand-over. Goal 0: `sown_yi_untold`, rocks that broke in a sector with an owner without a word, and
//! `sown_yi_lost`, pieces there was no room to tell of.
//!
//! `X4MP_BROKEN_ORE=0` leaves all of this out, for the red game: each PC multiplies by what it knows, and tells no piece.
//! Not covered: a rock whose end the owner tells some time ahead (`leave`), counted in `_untold`. And the places on a rock a
//! player shoots at (0x36c7d0): their pieces fall on the owner's PC alone and are told with what is in them (`region_things`).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::call::vtable_entry;
use x4::data::{destructible, game_parameters};
use x4::facts::Slot;
use x4::{Address, Cell, Row, gate, image, lockstep, net, registry};

use super::attention::runtime_of;
use super::events::count;
use super::records;
use super::region_things::{self, WARES};
use super::{laid_out, leave, strewn, takers};
use crate::determinism::creation::world_created;

/// `0`: see the head.
const SWITCH: &CStr = c"X4MP_BROKEN_ORE";
/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);

/// X4's class of what can hit something and has a crew.
const HITS: i32 = 0x70;
/// Its answer to how skilled that crew is in all, 0 to 100 (what `GetShipCombinedSkill` hands on).
const SKILL: Slot = Slot(1078);
/// See `SKILL`.
type SkillFn = extern "C" fn(Address) -> i32;
/// So much skill is one step in the list at `BY_SKILL`.
const STEP: i32 = 20;
/// In X4's settings: where the list begins and ends by which a rock's ore is multiplied, a number for each step.
const BY_SKILL: usize = 0x4f08;
/// Why something falls out of a thing: it ends (`fallen`).
const ENDS: u32 = 1;

/// In the number for the record of a rock's end: something is said.
const SAID: u64 = 1 << 32;
/// In a record of what a rock has left (`records::ORE`): it is a piece, of which no word is kept.
pub(super) const PIECE: u64 = 1;
/// Records that must have room left for others.
const SPARE: usize = 256;
/// Rocks whose end was told last, at most.
const LAST: usize = 1 << 5;
/// The rock breaks in the step of its record. A rock's name comes again, so behind so many steps the word is of another one.
const STANDS: u64 = 8;
/// The random word's domain of the sums, "X4LBROKE".
const DOMAIN: u64 = 0x5834_4c42_524f_4b45;

/// What was said of a rock that ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Word {
    /// Its key; 0: none, or it is done.
    pub(super) key: u64,
    /// In which step,
    pub(super) step: u64,
    /// and what its ore is multiplied by.
    pub(super) by: f32,
}

/// Those told last: the same on every PC.
static WORDS: [Cell<Word>; LAST] = [const { Cell::new(Word { key: 0, step: 0, by: 1.0 }) }; LAST];
/// How many there were in all.
static COUNT: AtomicUsize = AtomicUsize::new(0);

/// See the head for all of these.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static PIECES: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static PIECES_SUM: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static ROCKS: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static ROCKS_SUM: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static BROKE: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static SET: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static LOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all =
        [&TOLD, &SUM, &PIECES, &PIECES_SUM, &ROCKS, &ROCKS_SUM, &BROKE, &OTHERWISE, &SET, &UNTOLD, &LOST];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    COUNT.store(0, Relaxed);
    WORDS.iter().for_each(|own| own.set(Word { key: 0, step: 0, by: 1.0 }));
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_OFF.store(text.get(..length) == Some(b"0"), Relaxed);
}

/// Which of the `many` numbers of X4's list goes with so much `skill`. None: there is none, and nothing is multiplied.
pub(super) fn place_of(skill: i32, many: usize) -> Option<usize> {
    let nth = usize::try_from((skill / STEP).cast_unsigned()).ok()?;
    (nth < many).then_some(nth)
}

/// What X4 would multiply the ore of the live `rock` by here and now.
fn here(rock: Address) -> f32 {
    let hit_by = rock.offset(destructible::ATTACKER).load_plain::<u64>();
    let Some(ship) = Some(hit_by).filter(|&own| own != 0).and_then(registry::find) else { return 1.0 };
    let at = Address::of(ship);
    let settings = image::address(game_parameters::global::INSTANCE.rva).load_plain::<Address>();
    if settings.is_null() || !laid_out::is(at, HITS) {
        return 1.0;
    }
    let [first, end] = settings.offset(BY_SKILL).load_plain::<[usize; 2]>();
    let skill = vtable_entry::<SkillFn>(ship, SKILL).map(|asks| asks(at));
    let nth = skill.and_then(|skill| place_of(skill, end.saturating_sub(first) / size_of::<f32>()));
    nth.map_or(1.0, |nth| Address::new(first).offset(nth * size_of::<f32>()).load_plain::<f32>())
}

/// The number that says a rock's ore is multiplied `by` that much.
pub(super) const fn word(by: f32) -> u64 {
    SAID | by.to_bits() as u64
}

/// What such a number says. None: nothing.
pub(super) fn said(word: u64) -> Option<f32> {
    let by = f32::from_bits(word as u32);
    (word & SAID != 0 && by.is_finite()).then_some(by)
}

/// The owner is about to tell the end of the live `rock`: the number for its record.
pub(super) fn word_for(rock: Address) -> u64 {
    if IS_OFF.load(Relaxed) { 0 } else { word(here(rock)) }
}

/// Every PC, in the step of the record: the rock with the key `key` ends now, and `number` says the rest.
pub(super) fn notes(key: u64, number: u64) {
    let Some(by) = said(number) else { return };
    WORDS[COUNT.fetch_add(1, Relaxed) % LAST].set(Word { key, step: gate::tick(), by });
    count(&TOLD);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, number, 0, 0), Relaxed);
}

/// Which of `words` is about the rock with the key `key`, which breaks in step `now`.
pub(super) fn of(words: impl Iterator<Item = Word>, key: u64, now: u64) -> Option<usize> {
    let is_its = |own: Word| key != 0 && own.key == key && now.wrapping_sub(own.step) < STANDS;
    words.enumerate().filter(|&(_, own)| is_its(own)).max_by_key(|&(_, own)| own.step).map(|(nth, _)| nth)
}

/// The key of the live `thing`.
fn key_of(thing: Address) -> Option<u64> {
    leave::key_by_all(runtime_of(thing))
}

/// X4 is about to let fall what falls out of the live `rock`, or of another thing, for `why`, when it is asked to (`run`). Its
/// sector `has_owner`.
pub(super) fn breaks(rock: Address, why: u32, has_owner: bool, run: impl FnOnce()) {
    if why != ENDS || IS_OFF.load(Relaxed) {
        return run();
    }
    let nth = key_of(rock).and_then(|key| of(WORDS.iter().map(Cell::get), key, gate::tick()));
    let Some(own) = nth.map(|nth| &WORDS[nth]) else {
        UNTOLD.fetch_add((has_owner && region_things::is_rock(rock)).into(), Relaxed);
        return run();
    };
    let by = own.get().by;
    own.set(Word { key: 0, ..own.get() });
    count(&BROKE);
    OTHERWISE.fetch_add((here(rock).to_bits() != by.to_bits()).into(), Relaxed);
    // Nobody has hit it: X4 multiplies by nothing of its own then.
    let hit_by = rock.offset(destructible::ATTACKER);
    let was = hit_by.load_plain::<u64>();
    hit_by.store_plain(0_u64);
    takers::multiply(rock.offset(WARES), by);
    run();
    hit_by.store_plain(was);
}

/// What has the key `key` was made in this session, and by no place of a field: a rock with it is a piece of another one.
pub(super) fn is_piece(key: u64) -> bool {
    key >> 63 != 0 && !world_created::is_by_place(key)
}

/// The live rocks among `objects`, runtime IDs, each with its key and with how much is in it.
fn rocks(objects: &[Cell<u64>]) -> impl Iterator<Item = (u64, u32)> {
    let live = objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    live.filter(|&own| region_things::is_rock(own) && !strewn::is_shot_at(own))
        .filter_map(|own| Some((key_of(own)?, takers::most_of(own.offset(WARES)).1)))
}

/// The owner is about to say its last word on the sector with the key `sector`, in which these `objects` are.
pub(super) fn says_all(sector: u64, objects: &[Cell<u64>]) {
    if IS_OFF.load(Relaxed) {
        return;
    }
    for (key, much) in rocks(objects).filter(|&(key, _)| is_piece(key)) {
        let numbers = [key, much.into(), sector, PIECE, 0, 0, 0, 0];
        if records::free() <= SPARE || !records::tell(records::ORE, &numbers) {
            count(&LOST);
        }
    }
}

/// Every PC, in the step of such a record: the piece with the key `key` has `much` in it.
pub(super) fn has(key: u64, much: u32) {
    count(&PIECES);
    let sum = lockstep::seed(PIECES_SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, much.into(), 0, 0);
    PIECES_SUM.store(sum, Relaxed);
    if let Some(piece) = leave::here(key).filter(|&own| region_things::is_rock(own)) {
        SET.fetch_add(takers::set_most(piece.offset(WARES), much).into(), Relaxed);
    }
}

/// One number made of what is in each of `rocks`, in no order, and how many these are.
pub(super) fn sum_of(rocks: impl Iterator<Item = (u64, u32)>) -> (u64, u64) {
    rocks.fold((0, 0), |(many, sum), (key, much)| {
        (many + 1, sum.wrapping_add(lockstep::seed(DOMAIN, 0, key, much.into(), 0, 0)))
    })
}

/// Every PC, in the step the sector with the key `sector` opens, with the runtime IDs of all that is in it.
pub(super) fn opens(sector: u64, objects: &[Cell<u64>]) {
    let (many, sum) = sum_of(rocks(objects));
    if many != 0 {
        ROCKS.fetch_add(many, Relaxed);
        let sum = lockstep::seed(ROCKS_SUM.load(Relaxed) ^ DOMAIN, gate::tick(), sector, sum, many, 0);
        ROCKS_SUM.store(sum, Relaxed);
    }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_yi_told", TOLD.load(Relaxed)).hex_u64("sown_yi_sum", SUM.load(Relaxed));
    row.u64("sown_yi_pieces", PIECES.load(Relaxed));
    row.hex_u64("sown_yi_pieces_sum", PIECES_SUM.load(Relaxed));
    row.u64("sown_yi_rocks", ROCKS.load(Relaxed)).hex_u64("sown_yi_rocks_sum", ROCKS_SUM.load(Relaxed));
    row.u64("sown_yi_broke", BROKE.load(Relaxed)).u64("sown_yi_otherwise", OTHERWISE.load(Relaxed));
    row.u64("sown_yi_set", SET.load(Relaxed)).u64("sown_yi_untold", UNTOLD.load(Relaxed));
    row.u64("sown_yi_lost", LOST.load(Relaxed));
}
