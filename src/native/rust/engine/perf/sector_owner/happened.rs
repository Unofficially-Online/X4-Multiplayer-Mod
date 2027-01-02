//! What happens in a place a player is in, told at once. The events of a sector one PC works out go with the sector's
//! turn, and that is seconds away: far from every player nobody minds. By the rule `near` a player's own place has an
//! owner too, and a mission there is to hear of a kill, a hit, a docking or a scan about as soon as X4 would say it. So the
//! owner tells the events of such a place after each step, as news (`news::send_first`): that goes in the message itself, in
//! front of all that waits to be told, unless something of that is about the same things. In the step of the record every PC, the owner too, hands them to the same
//! scripts in the same order (`events`).
//! X4 tells most events to the same long lists of scripts, so a list goes by a number once every PC has it (`rolls`).
//! What has no room goes with the next turn, as before: an event with very long values, and all that comes while the line is
//! more than half full. The end of a transfer keeps its own way (`travel::say_over`).
//! ONE THAT VERY MANY SCRIPTS HEAR GOES ALONE (`say_wide`, row 611). Those of one step have `STEP` bytes together, the names of all
//! who hear them too, and behind the first one without room all wait, for what happened to one thing keeps its order. One that more
//! than some 800 scripts hear never had room, not even alone: nothing of this PC's sectors was told any more, until that one's
//! sector had its turn. MEASURED (sit603-0595w24): PC 2 told nothing from 7,940 to 8,600, 33 s, with the line free
//! (`sown_hp_full` 0); player 2 sat down in 8,243, and the scripts of both PCs heard of it in 8,612, so their captain flew off with
//! them in the seat. In 7 of 349 games more than 100 came at once behind 12 s and more without one, up to 93 s: this one, and six
//! in the worlds of real sessions. INFERENCE: that it was such an event; `sown_hp_wide` says it.
//! `sown_hp_wide`: so many went alone, `_most`: by how many scripts one of them was heard at most: each PC's own number.
//! IT KEEPS ITS PLACE: what comes behind it waits that one step, so nothing overtakes it. And it goes whole or not at all (`fits`):
//! when the records it needs are not free, or it has more names than `WIDE` has room for, it stays where it is and all behind it
//! wait as before, until there is room or its sector's turn. `sown_hp_wide_not` counts the steps in which one stood so: goal 0.
//! `X4MP_HEARD_WIDE=0`: as before, for the red twin of a test.
//! Not here yet: a script that hears of an object sees it as it was told last, but for its hull and shield (`hurt`) and what
//! a player's station needs (`budgets`), not as it was when the event came (N5's object in front). A condition that looks waits for the next turn (`looks`, which `events::hand` has watch it); what a script
//! does afterwards does not.
//! The events of every sector with an owner go so, by the rule `far` too: with the turns a mission heard of what happens far
//! away one to two minutes late (MEASURED: up to 2,361 steps between two turns of a sector), and nobody allowed that. With
//! `X4MP_SECTOR_SOON=0`, the host's, those of a place without a player wait for the turn as before, for a comparison.
//! And so do those without a sector's name: what comes of a record's work on its owner's PC (`local::carry`, no sector
//! moves then). They waited for the next turn of any sector: MEASURED in near98-rate, 445 steps at most, before the first turns.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate, lockstep, net};

use super::events::{self, HEARER, count};
use super::near::Rule;
use super::rolls::{self, Hearers, Roll};
use super::values::Reader;
use super::{Decides, PLAN, budgets, decides, news, pieces, records, turns};
use crate::determinism::attention::view_points;

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_SOON";
/// The switch of those that go alone: on, if it does not say 0.
const ALONE: &CStr = c"X4MP_HEARD_WIDE";
/// The word news of this kind begins with; 1 to 5 are others' (`news`, `player_news`, `shared_tables`).
pub(super) const CODE: u32 = 6;
/// Words before the event: how many in all, `CODE`, the step it was told in, the lists that hear it (`Hearers::lists`), the
/// number of the new one, a check of all names (`rolls::check`).
const AHEAD: usize = 6;
/// Which of them has the lists: in the first part of the news.
pub(super) const LISTS: usize = 3;
/// Words of an event one piece of news has room for.
const EACH: usize = news::WORDS - AHEAD;
/// Words of an event before its values, as they are sent.
const HEAD: usize = events::HEAD - 1;
/// Words of an event without its scripts, at most: ten of them have room beside it.
const VALUES_MAX: usize = EACH - 10 * HEARER;
/// Bytes of the events of one step with the names of all their scripts, at most: a dozen events for the longest lists. They
/// go by the lists' numbers. (Three had room, and those of a busy second went one step after the other: MEASURED in q89-first,
/// 21.5 steps from an event to its scripts, 18.3 of them on the way.)
const STEP: usize = 16 << 10;
/// Bytes of one that goes alone, with all who hear it, at most: some 4,900 scripts. What it needs of the records: `fits`.
const WIDE: usize = 96 << 10;
/// So many records stay free for all else; the events of one step take 400 at most, when nobody knows their lists.
const SPARE: usize = records::ROOM / 2;
/// Bytes of an event with all who hear it, at most.
const WHOLE: usize = EACH * size_of::<u32>() + rolls::NAMED_BYTES;

/// Every sector with an owner, not only a player's place: unless the switch says 0.
static ALL: AtomicBool = AtomicBool::new(false);
/// Events this PC told at once,
static SENT: AtomicU64 = AtomicU64::new(0);
/// and those that could not go though they had been taken, which must be none.
static LOST: AtomicU64 = AtomicU64::new(0);
/// See `ALONE`.
static IS_ALONE: AtomicBool = AtomicBool::new(true);
/// Events that went alone, the scripts that heard one of them, at most, and the steps in which one had no room to do so.
static WIDES: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Steps in which the line had no room for them.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Events of no named sector among them: this PC's own number,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// and those that went with a turn all the same, by their kind.
static WITH_TURNS: events::Kinds = events::Kinds::new();
/// Pieces of such news done: the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and a sum over all that stood in them.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Steps from the telling to the hearing, at most, and of all together.
static STEPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Lists that got a number: the same on every PC,
static NEW_LISTS: AtomicU64 = AtomicU64::new(0);
/// and so are the pieces of such news that said one.
static BY_NUMBER: AtomicU64 = AtomicU64::new(0);
/// Those with a number that has no list here, or another one: a fault of ours, always 0.
static UNKNOWN: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ALL.store(text.get(..length) != Some(b"0"), Relaxed);
    let length = net::environment_variable(ALONE, &mut text) as usize;
    IS_ALONE.store(text.get(..length) != Some(b"0"), Relaxed);
    WIDES.iter().for_each(|own| own.store(0, Relaxed));
    SUM.store(0, Relaxed);
    rolls::forget();
}

/// What happens in the sector `key`, which this PC works out, is told at once; 0: in one nobody could name.
fn is_soon(key: u64) -> bool {
    at_once(key, ALL.load(Relaxed), turns::is_played(key), decides(key) == Decides::Here)
}

/// See `is_soon`: `all` sectors tell so, a player is in this one, it is this PC's. Only its owner keeps back an event of none.
pub(super) fn at_once(key: u64, all: bool, played: bool, own: bool) -> bool {
    if key == 0 { all } else { (all || played) && own }
}

/// A turn of the sector `key` is written: what goes with it is counted.
pub(super) fn is_written(key: u64) {
    events::for_each_kept(|sector, keyword| {
        if sector == key || sector == 0 {
            WITH_TURNS.add(keyword);
        }
    });
}

/// An event of the kind `keyword` with `words` words before its scripts may go so.
pub(super) fn goes(keyword: u32, words: usize) -> bool {
    !events::OVER.contains(&keyword) && words <= VALUES_MAX
}

/// The owner, after a step: what happened in it goes now.
pub(super) fn say() {
    let is_full = records::free() < SPARE;
    if !is_full {
        budgets::say(); // what the scripts that hear of it ask then
    }
    if !(ALL.load(Relaxed) || PLAN.rule() == Some(Rule::Near)) || !events::is_some_kept() {
        return;
    }
    if is_full {
        count(&FULL);
        return;
    }
    let mut room = [0u8; STEP];
    let bytes = events::take_some(&mut room, which);
    if bytes != 0 {
        tell(&room[..bytes]);
    } else if IS_ALONE.load(Relaxed)
        && let Some((own, words, scripts)) = events::first(which)
    {
        if fits(words, scripts, records::free()) {
            say_wide(own, scripts);
        } else {
            count(&WIDES[2]);
        }
    }
}

/// What may go so.
fn which(sector: u64, keyword: u32, words: usize) -> bool {
    goes(keyword, words) && is_soon(sector)
}

/// An event with `words` words before its `scripts` scripts can go alone while `free` records are: whole, and `SPARE` stay. By
/// what it takes when nobody knows their lists.
pub(super) fn fits(words: usize, scripts: usize, free: usize) -> bool {
    let some = rolls::SCRIPTS.min(EACH.saturating_sub(words) / HEARER).max(1);
    let pieces = scripts.div_ceil(rolls::SCRIPTS) * rolls::SCRIPTS.div_ceil(some);
    let records = pieces * (AHEAD + words + some * HEARER).div_ceil(news::EACH);
    (1 + words + scripts * HEARER) * size_of::<u32>() <= WIDE && records + SPARE <= free
}

/// The oldest one has no room among those of one step: it goes alone.
#[cold]
#[inline(never)]
fn say_wide(own: &[Cell<u32>], scripts: usize) {
    let mut room = [0u8; WIDE];
    let bytes = events::take_this(&mut room, own);
    if bytes != 0 {
        count(&WIDES[0]);
        WIDES[1].fetch_max(scripts as u64, Relaxed);
        tell(&room[..bytes]);
    }
}

/// The events in `all`, one after the other, are told.
fn tell(all: &[u8]) {
    let Some(roll) = rolls::of(view_points::local_slot_now()) else { return };
    let mut rest = Reader(all);
    while let Some(event) = rest.word().and_then(|words| rest.bytes(words as usize * size_of::<u32>())) {
        if Reader(event).long() == Some(0) {
            count(&NAMELESS);
        }
        let is_sent = in_parts(event, roll, |event, whom| send(event, whom, roll)).is_some();
        count(if is_sent { &SENT } else { &LOST });
    }
}

/// Tell `event` to `whom`. What happened to one thing, and what one script hears, keeps its order.
fn send(event: &[u8], whom: Hearers<'_>, roll: &Roll) -> bool {
    let mut names = [0u8; WHOLE];
    let Some(length) = roll.names(whom, &mut names) else {
        return false;
    };
    let hearers = whom.scripts.chunks(HEARER * size_of::<u32>()).filter_map(|own| Reader(own).long());
    let is_sent = news::send_first(hearers, |out| {
        let ahead = [CODE, gate::tick() as u32, whom.lists, whom.new, rolls::check(&names[..length])];
        ahead.into_iter().for_each(|word| out.word(word));
        for words in [event, whom.scripts] {
            let mut words = Reader(words);
            while let Some(word) = words.word() {
                out.word(word);
            }
        }
    });
    if is_sent {
        roll.told(whom, gate::tick());
    }
    is_sent
}

/// The words of `own` (`events::Event::read`) before its scripts, and those. None: it is no event.
fn cut(own: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut from = Reader(own);
    from.bytes((HEAD - 1) * size_of::<u32>())?;
    let values = from.word()? as usize;
    own.split_at_checked((HEAD + values) * size_of::<u32>())
}

/// The event `own` in parts that each have room in one piece of news: the event, and some of its scripts, in their order.
/// `send` tells one. None: it is no event, or one could not be told.
pub(super) fn in_parts(
    own: &[u8],
    roll: &Roll,
    mut send: impl FnMut(&[u8], Hearers<'_>) -> bool,
) -> Option<()> {
    let (event, scripts) = cut(own)?;
    let room = EACH.checked_sub(event.len() / size_of::<u32>())?;
    let mut at = 0;
    while let Some(whom) = roll.next(scripts, &mut at, room) {
        send(event, whom).then_some(())?;
    }
    Some(())
}

/// Every PC in the same step: the scripts hear of what the PC in `slot` told.
pub(super) fn go(slot: u32, mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let steps = (gate::tick() as u32).wrapping_sub(from.word()?);
    STEPS[0].fetch_max(steps.into(), Relaxed);
    STEPS[1].fetch_add(steps.into(), Relaxed);
    let (lists, new, check) = (from.word()?, from.word()?, from.word()?);
    let (event, scripts) = cut(from.0)?;
    let whom = Hearers { lists, new, scripts };
    let roll = rolls::of(slot)?;
    let mut whole = [0u8; WHOLE];
    let (own, names) = whole.split_at_mut_checked(event.len())?;
    own.copy_from_slice(event);
    let length = roll.names(whom, names).filter(|&length| rolls::check(&names[..length]) == check);
    roll.done(whom, slot == view_points::local_slot_now());
    NEW_LISTS.fetch_add((new != 0).into(), Relaxed);
    BY_NUMBER.fetch_add((lists != 0).into(), Relaxed);
    let Some(length) = length else {
        count(&UNKNOWN);
        return None;
    };
    let whole = &whole[..event.len() + length];
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), pieces::digest(whole), 0, 0, 0), Relaxed);
    events::tell_event(whole);
    Some(&DONE)
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_hp_all", ALL.load(Relaxed).into());
    row.u64("sown_hp_sent", SENT.load(Relaxed));
    row.u64("sown_hp_lost", LOST.load(Relaxed));
    row.u64("sown_hp_full", FULL.load(Relaxed));
    row.u64("sown_hp_done", DONE.load(Relaxed));
    row.hex64("sown_hp_sum", SUM.load(Relaxed));
    row.u64("sown_hp_steps_max", STEPS[0].load(Relaxed));
    row.u64("sown_hp_steps", STEPS[1].load(Relaxed));
}

/// The part of the `PERF_NEXT` row, each PC's own.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_hp_wide", WIDES[0].load(Relaxed));
    row.u64("sown_hp_wide_most", WIDES[1].load(Relaxed));
    row.u64("sown_hp_wide_not", WIDES[2].load(Relaxed));
}

/// The part of the `PERF_NEWER` row, each PC's own.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_hp_nameless", NAMELESS.load(Relaxed));
    WITH_TURNS.show(row, "sown_hp_with_turns");
}

/// The part of the `PERF_FRESH` row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_hp_lists", NEW_LISTS.load(Relaxed));
    row.u64("sown_hp_by_number", BY_NUMBER.load(Relaxed));
    row.u64("sown_hp_unknown", UNKNOWN.load(Relaxed));
}
