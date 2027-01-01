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
//! something else here at a hand-over; `sown_yi_over`, pieces that ended in a sector with an owner without a word, for their time
//! was up: nothing falls out of them. MEASURED (fight480-0595u): all 20 were the smallest pieces, each 6,002 steps old, and no rock
//! was made in those steps. (A piece that is mined has a word; one that lacked it would stand here, too.) Goal 0:
//! `sown_yi_untold`, whole rocks that broke there without a word, and `sown_yi_lost`, pieces there was no room to tell of.
//! A ROCK BREAKS SOME STEPS BEHIND ITS WORD. MEASURED (ore-0595u2-b, both PCs): of 16 rocks that were told six broke without their
//! word, the same six on both, for it stood 8 steps. One of them broke 21 steps behind its word at least, and none 120. Each PC
//! multiplied by what it knew then, until the owner told the pieces before the hand-over. So a word stands `STANDS` steps, until
//! its rock breaks. It keeps the rock's runtime ID on this PC beside the name, for a field may give a place's name out again.
//!
//! A PIECE ENDS IN ONE STEP ON EVERY PC. X4 ends a new piece 300 s after it was made (0x36d930), and forgets that when a ship takes the
//! piece in (0x7d32a0; READING). In a sector with an owner a ship does so on the owner's PC alone. When it lets the piece go again that
//! one lies there without an end, and the others ended it by their own clocks; no turn says that nothing waits for a thing (tows_of.h).
//! MEASURED (row 463, vm2-day0595w5-1, kit 0595w5, both logs): four pieces of a3c ended on the PC that did not work it out 6,002
//! steps after they were made, and lived on at the owner for 198 to 3,328 steps. It had told of two of them whom radars see. The
//! sector opened in 48,358 with 51 rocks and pieces against 53 and with two contacts more on one PC, a miner there took another
//! rock, and the game parted in 49,354. That a ship had taken those four in before is INFERENCE.
//! So while a sector has an owner such an end goes by its word, as a wreck's does (`wreck_ends`, `goes_by_word`). And its last word
//! on a piece says when X4 ends that, or that it never does (`end_word`): every PC sets it so (`end_by`). One whose end is told and
//! not done yet is left as it is. SOME KINDS OF PIECES GET A LOOK AT THAT TIME (0xec) AND NO END: X4 ends them then, or plans the next
//! look when a player is near (0x36e1a0). A ship that takes one in makes X4 forget that as well, so the last word says it, too. A look
//! that came at the owner since that word may have planned another one: every PC looks `SOON` seconds from the record's step then
//! (`look_by`). Before X4 ends a piece at a look it notes in the piece that nothing falls out of it (0x523590). On a PC that only holds
//! such an end that note would stay, and the piece live on: so the last word says what the owner's piece has there (`falls_word`).
//! In `PERF_NEXT`, each PC's own: `sown_yi_ends_told` and `sown_yi_ends_held`, such ends this PC told as the owner and left out as
//! another one; `sown_yi_ends_set`, pieces X4 was to end at another time here than at the owner. Any of the two last above 0: THIS
//! WAS NEEDED AND STANDS, and `sown_yi_over` is 0. `sown_yi_ends_sum` is made of when X4 ends each piece in a sector in the step
//! that opens: the same on every PC, and written in the red game, too. `sown_yi_ends_common`: pieces that ended by X4's clock in a
//! sector every PC works out, the same on every PC. `X4MP_PIECE_ENDS=0` leaves this out: each PC goes by its own clock.
//! `X4MP_TEST_PIECE_FORGETS=1`, for a test only: the owner's X4 forgets the end of every other piece, as behind a ship that took it in
//! and let it go: when its time is up, and before the last word. `sown_yi_forgot` counts that, each PC's own; 0 in every other game.
//! Not covered: a sector whose owner is gone and says no last word; and a piece a drone carries out of an owner's sector into one every
//! PC works out, of which there is no last word: `_common` unlike says that this has come.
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
use super::region_things::{self, WARES};
use super::{ahead, books, fallen, laid_out, leave, records, strewn, takers, zones};
use crate::determinism::creation::world_created;

/// `0`: see the head.
const SWITCH: &CStr = c"X4MP_BROKEN_ORE";
/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
/// `0`: see the head.
const ENDS_SWITCH: &CStr = c"X4MP_PIECE_ENDS";
/// See `ENDS_SWITCH`.
static ENDS_OFF: AtomicBool = AtomicBool::new(false);
/// `1`, for a test: see the head.
const FORGETS_SWITCH: &CStr = c"X4MP_TEST_PIECE_FORGETS";
/// See `FORGETS_SWITCH`.
static FORGETS: AtomicBool = AtomicBool::new(false);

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
/// In such a record, of when X4 ends the piece: nothing is said,
const UNSAID: u64 = 0;
/// or that nothing waits for it. Any other number is a game time, by its bits.
const NEVER: u64 = 1;
/// Seconds from a record until every PC looks at a piece whose look was over by then.
const SOON: f64 = 1.0;
/// Records that must have room left for others.
const SPARE: usize = 256;
/// Rocks whose end was told last, at most.
const LAST: usize = 1 << 5;
/// A rock breaks some steps behind its record, see the head. Its name comes again, so behind so many steps the word is of another.
const STANDS: u64 = 256;
/// The random word's domain of the sums, "X4LBROKE".
const DOMAIN: u64 = 0x5834_4c42_524f_4b45;

/// What was said of a rock that ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Word {
    /// Its key; 0: none, or it is done.
    pub(super) key: u64,
    /// Its runtime ID on this PC; 0: it was not here.
    pub(super) runtime: u64,
    /// In which step,
    pub(super) step: u64,
    /// and what its ore is multiplied by.
    pub(super) by: f32,
}

impl Word {
    /// Nothing was said.
    pub(super) const NONE: Self = Self { key: 0, runtime: 0, step: 0, by: 1.0 };
}

/// Those told last: the same on every PC, but for the runtime IDs.
static WORDS: [Cell<Word>; LAST] = [const { Cell::new(Word::NONE) }; LAST];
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
static OVER: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static LOST: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static ENDS_TOLD: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static ENDS_HELD: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static ENDS_SET: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static ENDS_SUM: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static ENDS_COMMON: AtomicU64 = AtomicU64::new(0);
/// See `FORGETS_SWITCH`.
static FORGOT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [
        &TOLD,
        &SUM,
        &PIECES,
        &PIECES_SUM,
        &ROCKS,
        &ROCKS_SUM,
        &BROKE,
        &OTHERWISE,
        &SET,
        &UNTOLD,
        &OVER,
        &LOST,
        &ENDS_TOLD,
        &ENDS_HELD,
        &ENDS_SET,
        &ENDS_SUM,
        &ENDS_COMMON,
        &FORGOT,
    ];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    COUNT.store(0, Relaxed);
    WORDS.iter().for_each(|own| own.set(Word::NONE));
    let all = [(SWITCH, &IS_OFF, b'0'), (ENDS_SWITCH, &ENDS_OFF, b'0'), (FORGETS_SWITCH, &FORGETS, b'1')];
    for (switch, is_so, by) in all {
        let mut text = [0u8; 8];
        let length = net::environment_variable(switch, &mut text);
        is_so.store(length == 1 && text[0] == by, Relaxed);
    }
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
    let runtime = leave::here(key).map_or(0, runtime_of);
    WORDS[COUNT.fetch_add(1, Relaxed) % LAST].set(Word { key, runtime, step: gate::tick(), by });
    count(&TOLD);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, number, 0, 0), Relaxed);
}

/// Which of `words` is about the rock with the key `key`, 0: it has none now, and the runtime ID `runtime`, which breaks in step
/// `now`.
pub(super) fn of(words: impl Iterator<Item = Word>, key: u64, runtime: u64, now: u64) -> Option<usize> {
    let is_its = |own: Word| {
        let is_it = key != 0 && own.key == key || runtime != 0 && own.runtime == runtime;
        own.key != 0 && is_it && now.wrapping_sub(own.step) < STANDS
    };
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
    let key = key_of(rock).unwrap_or(0);
    let nth = of(WORDS.iter().map(Cell::get), key, runtime_of(rock), gate::tick());
    let Some(own) = nth.map(|nth| &WORDS[nth]) else {
        if has_owner && region_things::is_rock(rock) {
            count(if is_piece(key) { &OVER } else { &UNTOLD });
        }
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

/// The live `thing` is a piece all PCs have, and its end goes by the word of its sector's owner.
pub(super) fn goes_by_word(thing: Address) -> bool {
    !ENDS_OFF.load(Relaxed) && region_things::is_rock(thing) && key_of(thing).is_some_and(is_piece)
}

/// The time of such a piece is up in a sector with an owner: this PC, the owner, told that (`is_told`), or leaves it out.
pub(super) fn is_up(is_told: bool) {
    count(if is_told { &ENDS_TOLD } else { &ENDS_HELD });
}

/// The test: the live `thing` is one of the pieces whose end the owner's X4 forgets, every other one by its key.
pub(super) fn is_tested(thing: Address) -> bool {
    FORGETS.load(Relaxed)
        && region_things::is_rock(thing)
        && key_of(thing).is_some_and(|key| is_piece(key) && lockstep::mix(key) & 1 == 0)
}

/// The test: the time of such a piece is up in a sector this PC works out, and X4 is to have forgotten it.
pub(super) fn has_forgotten() {
    count(&FORGOT);
}

/// The test: X4 forgets when it ends the live `piece`, and when it looks at it, before the owner says so.
fn forgets(piece: Address) {
    let Some(now) = ahead::now().filter(|_| is_tested(piece)) else { return };
    for kind in [leave::ENDS, zones::CHECK] {
        if books::due(piece, kind).is_some_and(|due| due > now) {
            books::cancel(piece, &[kind]);
            count(&FORGOT);
        }
    }
}

/// Such a piece ends by X4's own clock in a sector every PC works out.
pub(super) fn ends_for_all() {
    count(&ENDS_COMMON);
}

/// The number that says when X4 ends a piece, or looks at it: at the game time `due`, or never.
pub(super) fn end_word(due: Option<f64>) -> u64 {
    due.map_or(NEVER, f64::to_bits)
}

/// What a PC does about the end of a piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum End {
    /// It stays as it is.
    Stays,
    /// X4 does not end the piece.
    Never,
    /// X4 ends it at this game time.
    At(f64),
}

/// See `End`: the owner says `word`, X4 ends the piece at `mine` here (None: never), and it is `now`. A time that is over by now
/// was the owner's, too: it has told that end by a record of its own.
pub(super) fn end_by(word: u64, mine: Option<f64>, now: f64) -> End {
    if word == UNSAID || word == end_word(mine) {
        return End::Stays;
    }
    if word == NEVER {
        return End::Never;
    }
    let at = f64::from_bits(word);
    if at > now { End::At(at) } else { End::Stays }
}

/// The same of X4's look at a piece. One that is over by now has come at the owner, and X4 may have planned the next one there.
pub(super) fn look_by(word: u64, mine: Option<f64>, now: f64) -> End {
    let is_over = word != UNSAID && word != NEVER && f64::from_bits(word) <= now;
    if is_over { End::At(now + SOON) } else { end_by(word, mine, now) }
}

/// The number that says what X4 has noted in a piece of whether something falls out of it.
pub(super) fn falls_word(noted: u8) -> u64 {
    1 + u64::from(noted)
}

/// What such a number says; None: nothing.
pub(super) fn falls_by(word: u64) -> Option<u8> {
    u8::try_from(word.checked_sub(1)?).ok()
}

/// When X4 ends the live `piece`, when it looks at it, and whether something falls out of it then.
fn ends_now(piece: Address) -> [u64; 3] {
    let [end, look] = [leave::ENDS, zones::CHECK].map(|kind| end_word(books::due(piece, kind)));
    [end, look, falls_word(piece.offset(fallen::MAY_FALL).load_plain::<u8>())]
}

/// The same for the owner's last word on the piece, whose key is `key`.
fn ends_of(piece: Address, key: u64) -> [u64; 3] {
    let mut is_told = false;
    records::each_told(records::DEATH, |own| is_told |= own[0] == key);
    if is_told || ENDS_OFF.load(Relaxed) { [UNSAID; 3] } else { ends_now(piece) }
}

/// Every PC, in the step of the owner's last word: X4 ends the live `piece`, and looks at it, when `words` say, and what it noted
/// of what falls out is the same.
fn sets_ends(piece: Address, words: [u64; 3]) {
    let Some(now) = ahead::now() else { return };
    let [end, look, falls] = words;
    let noted = piece.offset(fallen::MAY_FALL);
    let other = falls_by(falls).filter(|&falls| falls != noted.load_plain::<u8>());
    if let Some(falls) = other {
        noted.store_plain(falls);
    }
    let end = end_by(end, books::due(piece, leave::ENDS), now);
    let look = look_by(look, books::due(piece, zones::CHECK), now);
    match end {
        End::Stays => (),
        End::Never => books::cancel(piece, &[leave::ENDS]),
        End::At(time) => leave::ends_at(piece, time),
    }
    match look {
        End::Stays => (),
        End::Never => books::cancel(piece, &[zones::CHECK]),
        End::At(time) => zones::looks_at(piece, time),
    }
    ENDS_SET.fetch_add((end != End::Stays || look != End::Stays || other.is_some()).into(), Relaxed);
}

/// The live rocks among `objects`, runtime IDs, each with its key and with how much is in it.
fn rocks(objects: &[Cell<u64>]) -> impl Iterator<Item = (Address, u64, u32)> {
    let live = objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    live.filter(|&own| region_things::is_rock(own) && !strewn::is_shot_at(own))
        .filter_map(|own| Some((own, key_of(own)?, takers::most_of(own.offset(WARES)).1)))
}

/// The owner is about to say its last word on the sector with the key `sector`, in which these `objects` are.
pub(super) fn says_all(sector: u64, objects: &[Cell<u64>]) {
    if IS_OFF.load(Relaxed) {
        return;
    }
    for (piece, key, much) in rocks(objects).filter(|&(_, key, _)| is_piece(key)) {
        forgets(piece);
        let [end, look, falls] = ends_of(piece, key);
        let numbers = [key, much.into(), sector, PIECE, end, look, falls, 0];
        if records::free() <= SPARE || !records::tell(records::ORE, &numbers) {
            count(&LOST);
        }
    }
}

/// Every PC, in the step of such a record: the piece with the key `key` has `much` in it, and X4 ends it when `ends` say.
pub(super) fn has(key: u64, much: u32, ends: [u64; 3]) {
    count(&PIECES);
    let [end, look, falls] = ends;
    let has = u64::from(much) | falls << 32;
    let sum = lockstep::seed(PIECES_SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, has, end, look);
    PIECES_SUM.store(sum, Relaxed);
    if let Some(piece) = leave::here(key).filter(|&own| region_things::is_rock(own)) {
        SET.fetch_add(takers::set_most(piece.offset(WARES), much).into(), Relaxed);
        sets_ends(piece, ends);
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
    let (many, sum) = sum_of(rocks(objects).map(|(_, key, much)| (key, much)));
    let pieces = rocks(objects).filter(|&(_, key, _)| is_piece(key));
    let ends = pieces.fold(0_u64, |all, (piece, key, _)| {
        let [end, look, falls] = ends_now(piece);
        all.wrapping_add(lockstep::seed(DOMAIN, 0, key, end, look, falls))
    });
    if ends != 0 {
        let sum = lockstep::seed(ENDS_SUM.load(Relaxed) ^ DOMAIN, gate::tick(), sector, ends, 0, 0);
        ENDS_SUM.store(sum, Relaxed);
    }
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
    row.u64("sown_yi_over", OVER.load(Relaxed)).u64("sown_yi_lost", LOST.load(Relaxed));
    row.u64("sown_yi_ends_told", ENDS_TOLD.load(Relaxed)).u64("sown_yi_ends_held", ENDS_HELD.load(Relaxed));
    row.u64("sown_yi_ends_set", ENDS_SET.load(Relaxed)).hex_u64("sown_yi_ends_sum", ENDS_SUM.load(Relaxed));
    row.u64("sown_yi_ends_common", ENDS_COMMON.load(Relaxed)).u64("sown_yi_forgot", FORGOT.load(Relaxed));
}
