//! THE LAST WORD ABOUT WHAT A FIELD HAS STREWN (row 476): no sector opens as unlike for a rock.
//! Before a sector opens all PCs look whether it is equal there (`equal`), and what one PC alone has is asked for, told once
//! more or gets a turn more (`region_things`). When all that is over the sector opened as it was. MEASURED in three of five
//! long games of 31 December (share-audit's rows out of both logs each), every time with one thing of a field alone and nothing
//! else apart:
//! - count95v-busy-w (0595v), 9e573 in 111,342: a CRYSTAL, ffffff676f44f217 on a rock of ice both PCs had. Player 2's PC hung it in
//!   111,060, as that player came near; the owner, who was elsewhere, had none.
//! - hull95u2-w (0595u2), aaf in 90,551: a ROCK OF THE OWNER'S, ffffffa81bb73d8b. It hung in no zone on the other PC
//!   (`sown_rr_odd_last`), which had laid it into X4's store (READING). He had told it long before, and what was told once was not
//!   told again.
//! - count94-busy-w (0594), 9e573 in 51,592: a ROCK THE OWNER HAD PUT BACK into its field. The others do so, too, since.
//! A CRYSTAL THAT COMES BY THE NAME OF ITS ROCK IS NO DIFFERENCE (`leaves_out`). Which one a rock has, and where, each PC works out
//! of the rock's name, and hangs it when the rock has a body there (`strewn`); what became of it since all PCs keep by records
//! (`crystals`). So no look counts it, nor does the count of children at an opening (`kids`). It is NOT taken from whoever came to
//! mine it: THE OTHERS HANG IT, TOO. For that no PC could rely on X4, which rolls for a crystal only when it makes the rock. MEASURED
//! (count95v-busy-w): the owner's crystal had ended in 96,672, and he hung none from the opening until 118,400, though player 2 was
//! there. So behind an opening every PC looks for ten seconds at each rock there without one, and hangs by its name what it is to
//! have (`strewn::opens_without`). What hangs on a rock without such a name, and what a ship has aboard, counts as before.
//! A ROCK THAT WAS TOLD BEFORE IS TOLD ONCE MORE by the first look that finds it on its owner's PC alone (`region_things::takes`).
//! And before the owner opens a sector as unlike he says for each thing one PC alone had in the last look what holds:
//! - HE HAS IT: he tells it once more, in full, and who lacks it makes it, whatever was told of it before.
//! - HE HAS IT NOT: whoever has it lets it go, in the record's step. A rock goes back into its field, from where X4 brings it
//!   out again on all PCs alike; a piece of a rock and a wreck out of a region end, and nothing falls out of them. A crystal
//!   without such a name is said to be gone as if somebody had mined it (`crystals`), for a PC that has not hung it yet would do
//!   so later.
//! Behind these records all look once more. What is alone even then goes by a second word, the last one: EVERY PC LETS IT GO,
//! its owner, too. It is for what he could not tell, as his own crystal, or the others could not make. Behind it comes one look
//! more, and then the sector opens, equal or not.
//! IN A SECTOR THAT FLIES HE SAYS IT FROM ROUND `EARLY` ON, for what is alone holds every look, and its rounds were used up by then. MEASURED (six
//! games of kits 0595w25 to 0595w28, both logs each, by the counters): 321 openings were alike in the first look, 51 in a later one, and three
//! opened as unlike. Two of these three had used up their rounds, in 9 and 10, where none of the others is seen beyond the third, and in
//! both one PC alone had a thing of a field in every look. In r60on-dayCr-0595w28-1 it was six crystals, made in
//! 16,245 and 16,246 in bdb48, two on PC 1 alone and four on PC 2 alone, on rocks that have a number of the step and not the name of their
//! place. Nobody asks for such a one. They went by the two words, in 17,296 and by 18,380, and the sector had no round left. Not while it
//! has not had its one whole turn more, and a flight of up to three rounds is as before. WHAT MAY GO IS WHAT MIGHT GO BEFORE: rocks, crystals
//! and what else is out of a region; never a ship, whoever flies it, nothing that is in a ship and nothing on a ship's rope
//! (`lets_go`); and no ship is told again for it. Each thing that goes is counted and named: `sown_sl_here` and `sown_sl_went`, each PC's
//! own, the last four: step, key, and 1 a rock, 2 a crystal, 3 anything else.
//! IT IS NOT THE ONLY WAY TO LOSE THEM: in r60on-server4-0595w28-1 a player's ship used up all eight, with nothing alone behind the first look (row 627).
//! `sown_sl_early`, the owner's own: words said so,
//! above 0 this was needed and stands. `X4MP_EARLY_WORD=0`, the host's: only behind the last round, as before.
//! The records go by the key alone, for who lacks a thing can not know what it is. Whoever has it decides: only what is out of
//! a field or hangs on a rock goes so, and nothing that a ship has aboard or on its rope.
//! WHAT A PLAYER SEES OF IT: a rock or a crystal near them may go in that step, once in a long game. The other way would be a
//! sector in which one PC has a thing more, and there what is shot off it falls on one PC alone.
//! A look takes some 50 steps, so patience has to last for that: see `patient_from`.
//! `X4MP_LAST_WORD=0`, the host's: a sector opens as it is, as before. `X4MP_TEST_MUTE_ROCKS=1`, tests only: what this PC is
//! asked for it does not tell. With `X4MP_TEST_ROCKS_GO` and `X4MP_ROCKS_BACK=0` a rock stands on one PC alone then, and
//! nothing else helps. Two more for tests only, for what three long games met by themselves, each while another PC's player is in a
//! sector with an owner: `X4MP_TEST_CRYSTALS_GO=n`, n crystals of the owner's end there on his PC alone, as if nobody were near, and
//! `X4MP_TEST_ROCKS_AWAY=n`, n rocks the owner has told go back into their field on that player's PC alone. `sown_sl_test`, each PC's
//! own, counts both.
//! In `PERF_NEXT`: `sown_sl_crystals`, crystals the looks left out, and `sown_sl_crystals_sum`, made of them and of the steps of the
//! looks, are each PC's own: where the sums are unlike one PC had one the others lacked. `sown_sl_hung`, each PC's own, too:
//! crystals hung behind an opening for that; above 0 this was needed and stands. `sown_sl_goes`, records by which a thing goes, and
//! `sown_sl_sum`, made of them, are the same on every PC; above 0 the word was needed and stands. Each PC's own: `sown_sl_last`,
//! those of them by the second word, which its owner told; `sown_sl_kept`, things the owner told once more, by a look or as his
//! word; `sown_sl_here`, things that went here; `sown_sl_stays`, things that are out of no field, as a mine or a crate, or a ship's, and
//! stay. Goal 0: `sown_sl_lost`, words there was no room for; `sown_sl_full`, more were alone than have room.
//! Not covered: a crystal somebody mines behind an opening before the others have hung it: what falls out of it is on one PC alone;
//! a laser tower, a mine or a crate one PC alone has (`lone`), and ships.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep};

use super::events::count;
use super::lasts::Lasts;
use super::{crystals, equal, hangs, leave, local, region_things, takers, turns};

/// The switch.
const SWITCH: &CStr = c"X4MP_LAST_WORD";
/// That of the word behind round `EARLY`.
const EARLY_SWITCH: &CStr = c"X4MP_EARLY_WORD";
/// The test's.
const MUTE: &CStr = c"X4MP_TEST_MUTE_ROCKS";
/// Tests only: crystals that end on their owner's PC alone,
const CRYSTALS_GO: &CStr = c"X4MP_TEST_CRYSTALS_GO";
/// and rocks that go back into their field on another one.
const ROCKS_AWAY: &CStr = c"X4MP_TEST_ROCKS_AWAY";
/// So often the owner has something to say of one sector.
const WORDS: u32 = 2;
/// From this round on he says it in a sector that flies.
pub(super) const EARLY: u32 = 4;
/// Things one look finds on one PC alone, at most. `singled` names no more.
const ROOM: usize = 64;
/// Steps that are left behind a word, at least, before patience is over. MEASURED (hull95u2-w): the looks of one opening came every
/// 44 steps.
const STEPS: u64 = 200;
/// The domain of `SUM`, "X4LSLAST".
const DOMAIN: u64 = 0x5834_4c53_4c41_5354;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `EARLY_SWITCH`.
static IS_EARLY: AtomicBool = AtomicBool::new(true);
/// Words said behind such a round.
static EARLY_WORDS: AtomicU64 = AtomicU64::new(0);
/// See `MUTE`.
static IS_MUTE: AtomicBool = AtomicBool::new(false);
/// How many crystals are to end,
static CRYSTALS_LEFT: AtomicU64 = AtomicU64::new(0);
/// how many rocks are to go back,
static ROCKS_LEFT: AtomicU64 = AtomicU64::new(0);
/// and how many did here.
static TESTED: AtomicU64 = AtomicU64::new(0);
/// The owner's: the keys of what one PC alone had in the last look at each sector that stands; 0: no more.
static LONE: [[Cell<u64>; ROOM]; equal::SIDE] = [const { [const { Cell::new(0) }; ROOM] }; equal::SIDE];
/// Crystals the looks left out,
static CRYSTALS: AtomicU64 = AtomicU64::new(0);
/// and made of them: each PC's own.
static CRYSTALS_SUM: AtomicU64 = AtomicU64::new(0);
/// Records by which a thing goes,
static GOES: AtomicU64 = AtomicU64::new(0);
/// and made of them: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The owner's: those of his second word,
static LAST: AtomicU64 = AtomicU64::new(0);
/// and things he told once more.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// Things that went here,
static HERE: AtomicU64 = AtomicU64::new(0);
/// and those that stayed.
static STAYS: AtomicU64 = AtomicU64::new(0);
/// Words there was no room for.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Things there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    IS_ON.store(turns::number(SWITCH) != Some(0), Relaxed);
    IS_EARLY.store(turns::number(EARLY_SWITCH) != Some(0), Relaxed);
    EARLY_WORDS.store(0, Relaxed);
    WENT.clear();
    IS_MUTE.store(turns::number(MUTE) == Some(1), Relaxed);
    CRYSTALS_LEFT.store(turns::number(CRYSTALS_GO).unwrap_or(0), Relaxed);
    ROCKS_LEFT.store(turns::number(ROCKS_AWAY).unwrap_or(0), Relaxed);
    TESTED.store(0, Relaxed);
    LONE.iter().for_each(begins);
    [&GOES, &SUM, &LAST, &KEPT, &HERE, &STAYS, &LOST, &FULL].iter().for_each(|own| own.store(0, Relaxed));
    [&CRYSTALS, &CRYSTALS_SUM].iter().for_each(|own| own.store(0, Relaxed));
}

/// See `MUTE`.
pub(super) fn is_mute() -> bool {
    IS_MUTE.load(Relaxed)
}

/// See `SWITCH`.
pub(super) fn is_on() -> bool {
    IS_ON.load(Relaxed)
}

/// The live `own` is a crystal that comes by the name of its rock: the others may hang it later.
pub(super) fn is_by_name(own: Address) -> bool {
    crystals::hangs_by_name(own) && is_on()
}

/// See `is_by_name`: the look that begins in step `tick` leaves it out.
pub(super) fn leaves_out(own: Address, tick: u64) -> bool {
    let is_out = is_by_name(own);
    if is_out {
        let key = leave::key_by_all(hangs::runtime_of(own)).unwrap_or(0);
        count(&CRYSTALS);
        CRYSTALS_SUM.fetch_add(lockstep::seed(DOMAIN, tick, key, 0, 0, 0), Relaxed); // in any order
    }
    is_out
}

/// The owner has the live `thing`, which he told before, and some PC lacks it: he tells it once more. False: not now.
pub(super) fn tells_again(thing: Address) -> bool {
    let is_told = IS_ON.load(Relaxed) && region_things::tells_again(thing);
    KEPT.fetch_add(is_told.into(), Relaxed);
    is_told
}

/// See `CRYSTALS_GO`: the crystals the owner of a sector is to lose.
pub(super) fn crystals_to_go() -> u64 {
    CRYSTALS_LEFT.load(Relaxed)
}

/// See `ROCKS_AWAY`: the rocks another PC is to lose.
pub(super) fn rocks_to_go() -> u64 {
    ROCKS_LEFT.load(Relaxed)
}

/// One of them went.
pub(super) fn went(is_crystal: bool) {
    let left = if is_crystal { &CRYSTALS_LEFT } else { &ROCKS_LEFT };
    left.store(left.load(Relaxed).saturating_sub(1), Relaxed);
    count(&TESTED);
}

/// What was `lone` is forgotten.
pub(super) fn begins(lone: &[Cell<u64>; ROOM]) {
    lone.iter().for_each(|own| own.set(0));
}

/// The next look at the sector that stands at `at` begins.
pub(super) fn looks(at: usize) {
    LONE.get(at).into_iter().for_each(begins);
}

/// The thing with the key `key` is among those that are `lone`, once. False: there is no room.
pub(super) fn notes(lone: &[Cell<u64>; ROOM], key: u64) -> bool {
    let to = lone.iter().find(|own| [0, key].contains(&own.get()));
    to.map(|own| own.set(key)).is_some()
}

/// The owner: one PC alone has the thing with the key `key` in this look at the sector that stands at `at`.
pub(super) fn sees(at: usize, key: u64) {
    let has_room = LONE.get(at).is_some_and(|lone| notes(lone, key));
    FULL.fetch_add((!has_room).into(), Relaxed);
}

/// What the owner says of a thing one PC alone has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Word {
    /// Nothing: it is out of no field.
    Nothing,
    /// He has it: the others make it.
    Stays,
    /// Whoever has it lets it go.
    Goes,
}

/// See `Word`: the owner has it in space, and whether it is a field's then; None: he lacks it. `is_last`: it is his second one.
pub(super) const fn word(has: Option<bool>, is_last: bool) -> Word {
    match has {
        Some(false) => Word::Nothing,
        Some(true) if !is_last => Word::Stays,
        _ => Word::Goes,
    }
}

/// The owner is about to open the sector that stands at `at` as unlike: what he has to say first, for the `nth` time. So many
/// things it is about; 0: it opens as it is.
pub(super) fn says(at: usize, nth: u32) -> usize {
    if !IS_ON.load(Relaxed) || nth > WORDS {
        return 0;
    }
    let keys = LONE.get(at).into_iter().flatten().map(Cell::get).take_while(|&key| key != 0);
    keys.filter(|&key| says_of(key, nth == WORDS)).count()
}

/// In a sector that `flies`, in this `round`, one PC alone has so many things (`alone`), and it had its whole turn more (`is_whole`): he
/// says it now.
pub(super) const fn is_early(flies: bool, round: u32, alone: usize, is_whole: bool) -> bool {
    flies && round >= EARLY && alone != 0 && is_whole
}

/// The owner is about to put what is otherwise in the sector that stands at `at`, and it is as `is_early` says (`is_now`): what he says
/// instead, for the `nth` time. False: nothing, and it is put.
pub(super) fn says_early(at: usize, nth: u32, is_now: bool) -> bool {
    let is_said = is_now && IS_EARLY.load(Relaxed) && says(at, nth) != 0;
    EARLY_WORDS.fetch_add(is_said.into(), Relaxed);
    is_said
}

/// See `says`: of the thing `key`. False: there is nothing to say of it.
fn says_of(key: u64, is_last: bool) -> bool {
    // What a ship has aboard here is in no zone: the others' one is to go.
    let own = region_things::present(key).filter(|&own| hangs::ship_over(own).is_none());
    let word = word(own.map(is_a_fields), is_last);
    match (word, own) {
        (Word::Nothing, _) => return false,
        // What can not be told now goes by the second word.
        (Word::Stays, Some(own)) => _ = tells_again(own),
        _ => {
            let is_told = region_things::tells_to_go(key);
            LAST.fetch_add((is_told && is_last).into(), Relaxed);
            LOST.fetch_add((!is_told).into(), Relaxed);
        }
    }
    true
}

/// The live `thing` is out of a field, or hangs on a rock.
fn is_a_fields(thing: Address) -> bool {
    region_things::is_of_a_rock(thing) || region_things::has_source(thing)
}

/// What went here last: the step, its key, and what it was (`lets_go`).
static WENT: Lasts<3, 4> = Lasts::new();

/// Every PC in the record's step: the thing with the key `key` goes where it is.
pub(super) fn goes(key: u64) {
    count(&GOES);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, 0, 0, 0), Relaxed);
    let is_live = |own: &Address| own.offset(component::LIFECYCLE).load_plain::<u8>() == 0;
    let own = region_things::present(key).filter(is_live);
    region_things::forgets(key);
    match own.map(lets_go) {
        Some(Some(what)) => {
            count(&HERE);
            WENT.add([gate::tick(), key, what]);
        }
        Some(None) => count(&STAYS),
        None => {}
    }
}

/// See `goes`: the live `thing`, and what it was: 1 a rock, 2 a crystal, 3 anything else out of a region. None: it stays. No ship goes
/// so, whoever flies it, for a ship is over itself, nor what is in one, a player's or another, nor what one has on its rope.
fn lets_go(thing: Address) -> Option<u64> {
    if hangs::ship_over(thing).is_some() || takers::ropes(thing) != 0 {
        return None;
    }
    if region_things::is_rock(thing) {
        return region_things::rock_goes(thing).then_some(1);
    }
    if crystals::is_one(thing) {
        return crystals::ends_alone(thing).then_some(2);
    }
    let goes = region_things::has_source(thing);
    if goes {
        local::by_some(|| leave::ends(thing, component::proposed::KILL_METHOD_REMOVED));
    }
    goes.then_some(3)
}

/// The step from which the owner's patience, which began in `from` and lasts so many steps (`lasts`), is counted behind a word
/// of step `tick`: enough is left for a look.
pub(super) fn patient_from(tick: u64, from: u64, lasts: u64) -> u64 {
    from.max((tick + STEPS).saturating_sub(lasts))
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_sl_goes", GOES.load(Relaxed)).hex_u64("sown_sl_sum", SUM.load(Relaxed));
    row.u64("sown_sl_last", LAST.load(Relaxed)).u64("sown_sl_kept", KEPT.load(Relaxed));
    row.u64("sown_sl_here", HERE.load(Relaxed)).u64("sown_sl_stays", STAYS.load(Relaxed));
    row.u64("sown_sl_lost", LOST.load(Relaxed)).u64("sown_sl_full", FULL.load(Relaxed));
    row.u64("sown_sl_crystals", CRYSTALS.load(Relaxed)).u64("sown_sl_test", TESTED.load(Relaxed));
    row.hex_u64("sown_sl_crystals_sum", CRYSTALS_SUM.load(Relaxed));
    row.u64("sown_sl_early", EARLY_WORDS.load(Relaxed));
    WENT.field(row, "sown_sl_went");
}
