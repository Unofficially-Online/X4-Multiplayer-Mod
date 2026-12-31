//! EVERY EVENT X4 RAISES BY ITSELF AND THE SCRIPTS OF ALL PCs HEAR AT ONCE, COUNTED IN EVERY GAME, by its kind.
//! Where a place is everybody's each PC's scripts hear their own X4. That is right only as long as every X4 raises the same in the
//! same step, and it does not where it goes by something one PC has for itself: who is near its player, a plan a helper thread
//! has just made, what a player was told a minute ago. Each such kind was found by a game that parted, hundreds or thousands of
//! steps behind the first event that was heard on one PC alone (`rooms_ready`, `come_near`, `theirs`).
//! MEASURED, 40 sharing games of kits 0545 to 0553 with SECTOR_OWNER_WROTE (check=true), 207,000 steps: X4 raised 67 kinds in this
//! way, 59 of them alike in every step of every game. 8 were not: in six games one was heard otherwise long before anything parted, or
//! though nothing did, each time by a true hole; and in five of the seven that parted it was so before the parting or in its step.
//! That row needs a test's switches. These numbers are in every game's log, also as players have it.
//!
//! Not here: what a script raises while it runs, for that is as alike as the script; what an owner tells (`events`); a course this
//! PC's player sets on their map (`clicks`). Which event, and what it said, only SECTOR_OWNER_WROTE names.
//! The same on every PC: `sown_hx_many`, how many; `_sum`, a number of their kinds, the scripts that heard them and the steps; `_by`,
//! how many of each kind (`keyword:count`, hexadecimal and decimal, in the order of the keywords). Unlike is a hole, whether the worlds
//! part by it or not. `_else` above 0: a keyword outside the table, counted in the first two alone.
//! `_said`: the last signals X4 itself gave to an object, `step:name:scripts that heard it`, the name as the number
//! `wing_notes` makes of its letters. MEASURED (row130-0557-20, 12,644): one signal more on the PC of a player who lost their
//! ship, and no row said which.
//! WHO HAS ENDED A WALK stands in `PERF_FRESH`: `sown_hx_walks`, the last of these events, `step:who:in:lies:from`: the person's key,
//! that of what they are in, the sector they lie in, and the one the event's source lies in, by which it was taken for everybody's;
//! 0: none. MEASURED (tow159-0562 in 1,027, oneway-owned-0563 in 1,036, walk148-0564 behind 12,020): in the step behind a border
//! that player 1's ship crossed one PC alone heard of one to three more, and no row said who. The same on every PC, as `_by` is.
//! THE END OF A WALK OF SOMEBODY WHO IS NOT THERE ANY LONGER IS HEARD BY NOBODY (`is_of_one_gone`). MEASURED, the same
//! games: the people around the player whose ship leaves are taken away on every PC in the same two steps, and just then the one PC
//! heard more; whom the event was about lay in no sector with an owner (`SECTOR_OWNER_WROTE`). READING (0x6bd080, 0x6c2410): when
//! X4 takes somebody out of the room they are in it ends their walk, and says so only if they still were on it here. That is each
//! PC's own where a sector has an owner, whose player alone has the people walk step by step. INFERENCE: X4 hands the event out a
//! step later, when the person is dead and in no sector, and so it was taken for everybody's. READING of X4's scripts: who waits
//! for it is the person's own course of doings, which ends with them, so nothing is missed. `sown_hx_gone`: how many scripts did
//! not hear of one, each PC's own number, above 0 says that this stands; `_gone_last`: `step:who` of the last.
//! Not covered: another event of somebody who is gone; no game has shown one on one PC alone.
//! A SCRIPT OF A COURSE ON A PLAYER'S MAP IS NOT COUNTED (`is_a_courses`): that course is one PC's own, in any session
//! (determinism/creation/guidance_local.h). MEASURED (hl-0584): player 2 set one in 10,059 and ended it in 10,172; between them each
//! signal to their figure was heard by 38 scripts on their PC and by 37 on the other, in 10,138 by 75 and 73, and `sown_hx_many`
//! stayed two apart to the end at 13,100, with nothing amiss. So it was with their course of 8,118, and not without one.
//! READING of X4's script: once a course stands, it waits for the next one, for a signal to the player's figure.
//! `sown_hx_courses`: how often a script heard something that is such a course's, each PC's own number, above 0 says that this
//! stands.
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, event, script_event_handler};
use x4::{Address, Row, gate, lockstep, registry};

use super::events::{self, count};
use super::values::VALUE;
use super::{asked, clicks, leave, local, looks, wing_notes, wrote};
use crate::determinism::scripts::md::script_rng;

/// The first keyword of the table; X4's events lie between 0x497 and 0x5e0 (READING of its list of keywords),
const FIRST: u32 = 0x480;
/// and how many it holds.
const KINDS: usize = 0x180;
/// Kinds shown at most. MEASURED: 67 in 40 games together.
const SHOWN: usize = 96;
/// Signals remembered; the row is written every 60 steps. MEASURED in six games: behind step 1,200 X4 gave some by itself in 2 to
/// 170 of 6,000 to 15,000 steps.
const SIGNALS: usize = 6;
/// Ends of walks remembered,
const WALKS: usize = 6;
/// and X4's keyword for one: somebody has ended a walk (READING of its list of keywords).
const WALK_ENDED: u32 = 0x5b0;

/// What was heard since the session began.
pub(super) struct Heard {
    /// Of each kind.
    by: [AtomicU32; KINDS],
    /// See `sown_hx_many`,
    many: AtomicU64,
    /// `sown_hx_sum`
    sum: AtomicU64,
    /// `sown_hx_else`
    others: AtomicU64,
    /// and `sown_hx_said`: the step, the name and how many heard it,
    said: [[AtomicU64; 3]; SIGNALS],
    /// and how many signals there were.
    signals: AtomicUsize,
    /// `sown_hx_walks`: the step, who, in what, the sector they lie in and the source's,
    walked: [[AtomicU64; 5]; WALKS],
    /// and how many there were.
    walks: AtomicUsize,
}

impl Heard {
    /// Nothing.
    pub(super) const fn new() -> Self {
        Self {
            by: [const { AtomicU32::new(0) }; KINDS],
            many: AtomicU64::new(0),
            sum: AtomicU64::new(0),
            others: AtomicU64::new(0),
            said: [const { [const { AtomicU64::new(0) }; 3] }; SIGNALS],
            signals: AtomicUsize::new(0),
            walked: [const { [const { AtomicU64::new(0) }; 5] }; WALKS],
            walks: AtomicUsize::new(0),
        }
    }

    /// The script with the number `hearer` heard an event `keyword` in step `tick`.
    pub(super) fn add(&self, keyword: u32, hearer: u32, tick: u64) {
        count(&self.many);
        self.sum.fetch_add(lockstep::seed(keyword.into(), hearer.into(), tick, 0, 0, 0), Relaxed);
        match keyword.checked_sub(FIRST).and_then(|place| self.by.get(place as usize)) {
            Some(own) => {
                own.fetch_add(1, Relaxed);
            }
            None => count(&self.others),
        }
    }

    /// One more script heard the signal `name` in step `tick`. Those that hear one signal do it one behind the other.
    pub(super) fn signal(&self, name: u32, tick: u64) {
        let many = self.signals.load(Relaxed);
        let is_that =
            |own: &&[AtomicU64; 3]| own[0].load(Relaxed) == tick && own[1].load(Relaxed) == name.into();
        if let Some(last) = many.checked_sub(1).map(|last| &self.said[last % SIGNALS]).filter(is_that) {
            return count(&last[2]);
        }
        for (own, number) in self.said[many % SIGNALS].iter().zip([tick, name.into(), 1]) {
            own.store(number, Relaxed);
        }
        self.signals.store(many + 1, Relaxed);
    }

    /// One more script heard that somebody has ended a walk: `end` is the step, who, in what, the sector they lie in and the
    /// source's. Those that hear of one do it one behind the other.
    pub(super) fn walk(&self, end: [u64; 5]) {
        let many = self.walks.load(Relaxed);
        let last =
            many.checked_sub(1).map(|last| self.walked[last % WALKS].each_ref().map(|own| own.load(Relaxed)));
        if last == Some(end) {
            return;
        }
        self.walked[many % WALKS].iter().zip(end).for_each(|(own, number)| own.store(number, Relaxed));
        self.walks.store(many + 1, Relaxed);
    }

    /// The last ends of walks, for a row.
    pub(super) fn show_walks(&self, row: &mut Row<'_>) {
        row.key("sown_hx_walks");
        let walks = self.walks.load(Relaxed);
        for one in walks.saturating_sub(WALKS)..walks {
            let [step, end @ ..] = self.walked[one % WALKS].each_ref().map(|own| own.load(Relaxed));
            row.append_u64(step);
            for number in end {
                row.append_char(b':').append_hex_u64(number);
            }
            row.append_char(b',');
        }
    }

    /// Nothing any longer.
    pub(super) fn clear(&self) {
        self.by.iter().for_each(|own| own.store(0, Relaxed));
        [&self.many, &self.sum, &self.others].iter().for_each(|own| own.store(0, Relaxed));
        self.signals.store(0, Relaxed);
        self.walks.store(0, Relaxed);
    }

    /// The part of a row.
    pub(super) fn show(&self, row: &mut Row<'_>) {
        row.u64("sown_hx_many", self.many.load(Relaxed)).hex64("sown_hx_sum", self.sum.load(Relaxed));
        row.u64("sown_hx_else", self.others.load(Relaxed)).key("sown_hx_by");
        let kinds = (FIRST..).zip(&self.by).map(|(kind, own)| (kind, own.load(Relaxed)));
        for (place, (kind, many)) in kinds.filter(|&(_, many)| many != 0).take(SHOWN).enumerate() {
            if place != 0 {
                row.append_char(b',');
            }
            row.append_hex(kind).append_char(b':').append_uint(many);
        }
        row.key("sown_hx_said");
        let signals = self.signals.load(Relaxed);
        for one in signals.saturating_sub(SIGNALS)..signals {
            let [step, name, many] = self.said[one % SIGNALS].each_ref().map(|own| own.load(Relaxed));
            row.append_u64(step)
                .append_char(b':')
                .append_hex_u64(name)
                .append_char(b':')
                .append_u64(many)
                .append_char(b',');
        }
    }
}

/// This session's.
static ALL: Heard = Heard::new();

/// Another session begins.
pub(super) fn forget() {
    ALL.clear();
    GONE_LAST.iter().chain([&GONE, &COURSES]).for_each(|own| own.store(0, Relaxed));
}

/// What the scripts of a course on this PC's map heard.
static COURSES: AtomicU64 = AtomicU64::new(0);

/// What the mission script `script` is about to hear is this PC's own: that its player sets a course on their map or takes it
/// back, or anything that a script of such a course hears.
pub(super) fn is_a_courses(script: Address) -> bool {
    clicks::is_a_course(script) || looks::is_of_a_course(script)
}

/// The mission script `script` hears its event at once.
pub(super) fn heard(script: Address) {
    if script_rng::running().is_some() {
        return;
    }
    if is_a_courses(script) {
        return count(&COURSES);
    }
    let keyword = script.offset(script_event_handler::EVENT_ID).load_plain::<u32>();
    ALL.add(keyword, wrote::hearer(script), gate::tick());
    if keyword == event::MD_OBJECT_SIGNALLED {
        let name = asked::note(script.offset(events::FIRST + VALUE));
        ALL.signal(name.map_or(0, |name| wing_notes::number(name.bytes())), gate::tick());
    }
    if keyword == WALK_ENDED {
        ALL.walk(end_of_walk(script));
    }
}

/// Scripts that did not hear of the end of a walk, for whoever walked is gone,
static GONE: AtomicU64 = AtomicU64::new(0);
/// and the last one's step and key.
static GONE_LAST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// `script` is about to hear that somebody has ended a walk who is not there any longer: nobody hears that.
pub(super) fn is_of_one_gone(script: Address) -> bool {
    let keyword = script.offset(script_event_handler::EVENT_ID).load_plain::<u32>();
    if keyword != WALK_ENDED {
        return false;
    }
    let Some(who) = events::thing(script) else { return false };
    let life = registry::find(who).and_then(|own| Address::of(own).offset(component::LIFECYCLE).read::<u8>());
    if !is_over(life) {
        return false;
    }
    count(&GONE);
    let last = [gate::tick(), leave::key_by_all(who).unwrap_or(0)];
    GONE_LAST.iter().zip(last).for_each(|(own, number)| own.store(number, Relaxed));
    true
}

/// Somebody of whom X4 says `life` (`component::LIFECYCLE`) is not there any longer: X4 finds them no more (None), or they are
/// dying or dead.
pub(super) fn is_over(life: Option<u8>) -> bool {
    life != Some(0)
}

/// What `Heard::walk` notes of the event in `script`.
fn end_of_walk(script: Address) -> [u64; 5] {
    let who = events::thing(script).and_then(leave::key_by_all).unwrap_or(0);
    let person = events::about(script).map(|(_, person)| person);
    let lies = person.map_or(0, |person| local::sector_key(person.value()));
    let held_by = person.map(|person| person.offset(component::PARENT.offset).load_plain::<Address>());
    let runtime = |own: Address| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let is_in =
        held_by.filter(|own| !own.is_null()).and_then(|own| leave::key_by_all(runtime(own))).unwrap_or(0);
    [gate::tick(), who, is_in, lies, local::source_sector()]
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    ALL.show_walks(row);
    row.u64("sown_hx_gone", GONE.load(Relaxed)).key("sown_hx_gone_last");
    row.append_u64(GONE_LAST[0].load(Relaxed)).append_char(b':').append_hex_u64(GONE_LAST[1].load(Relaxed));
}

/// The part of the PERF_NOW row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_hx_courses", COURSES.load(Relaxed));
}

/// The part of the PERF_YOUNG row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    ALL.show(row);
}
