//! X4MP_TALK_WAITS (default `1`, `stations`; `0` the rule before it): a talk that waits stays its own player's.
//! X4 has one conversation for the world: a script's start puts a talk in a line, and X4 begins the next one when
//! the talk before it is over. Every talk a script queues is kept with its person and the player whose frame
//! queued it (0 nobody's); the one of ours that is no longer in X4's line is the one that began. Alike on every
//! PC. UI thread only. C twin: conversation_owner/talk_waits.h.
//! History: docs/native/history/conversation_owner.md
use core::ffi::CStr;

use x4::{Address, Cell, Row};

use super::c_api;
use super::owner_take::manager_idle;
use super::state::{STATE, bump, clear};
use super::types::MD_PENDING;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_TALK_WAITS";
/// So many talks of scripts are kept (CVO_WAITS).
pub const KEPT: usize = 16;
/// The longest line we believe (CVO_WAIT_LINE).
pub const LINE: usize = 64;

/// The words in a waiting talk that name the called person (cvo_person).
type Person = [u64; 3];

/// Who waits in X4's line, the next one first (cvo_line).
#[derive(Clone, Copy)]
#[repr(C)]
struct Line {
    /// How many of them.
    count: u32,
    /// Their persons.
    person: [Person; LINE],
}

/// A talk one of our scripts queued.
#[derive(Clone, Copy)]
pub struct Talk {
    /// The called person.
    person: Person,
    /// The player whose frame queued it, 0 nobody's.
    owner: u32,
    /// The tick of the queueing.
    tick: u64,
}

impl Talk {
    /// An unused place.
    pub const NONE: Self = Self { person: [0; 3], owner: 0, tick: 0 };
}

/// X4's line of now; `None` without a manager or for a line we do not believe.
fn line(manager: Address) -> Option<Line> {
    let mut line = Line { count: 0, person: [[0; 3]; LINE] };
    let read = c_api::line_read((&raw mut line).cast(), manager);
    (read && line.count as usize <= LINE).then_some(line)
}

impl Line {
    /// The waiting persons.
    fn persons(&self) -> &[Person] {
        self.person.get(..self.count as usize).unwrap_or(&[])
    }
}

/// How often `who` stands among `persons`.
fn times(persons: &[Person], who: &Person) -> usize {
    persons.iter().filter(|person| *person == who).count()
}

/// Which of `ours` is no longer in the line; of two for one person the older one went.
fn gone(ours: &[Talk], persons: &[Person]) -> Option<usize> {
    ours.iter().enumerate().position(|(i, talk)| {
        ours.iter().skip(i).filter(|later| later.person == talk.person).count() > times(persons, &talk.person)
    })
}

/// X4 sets a talk up before it takes it out of the line: whose is the one that begins now or next.
fn next(ours: &[Talk], persons: &[Person]) -> Option<u32> {
    let at = gone(ours, persons).or_else(|| {
        let first = persons.first()?;
        ours.iter().position(|talk| talk.person == *first)
    })?;
    ours.get(at).map(|talk| talk.owner)
}

/// The person who stands in the line more often than before.
fn added(before: &[Person], now: &[Person]) -> Option<Person> {
    now.iter().find(|who| times(now, who) > times(before, who)).copied()
}

/// What we keep, the oldest first.
fn with_ours<R>(read: impl FnOnce(&[Talk]) -> R) -> R {
    let talks = STATE.waits_talk.get();
    read(talks.get(..STATE.waits_count.get() as usize).unwrap_or(&[]))
}

/// The switch is on.
pub fn on() -> bool {
    STATE.waits_on.get() != 0
}

/// Nothing kept, nothing counted.
pub fn reset(on: bool) {
    STATE.waits_on.set(i32::from(on));
    STATE.waits_count.set(0);
    STATE.waits_runs.set(false);
    for counter in [
        &STATE.waits_queued,
        &STATE.waits_begun,
        &STATE.waits_late,
        &STATE.waits_mended,
        &STATE.waits_first,
        &STATE.waits_lost,
        &STATE.waits_held,
        &STATE.waits_handed,
        &STATE.waits_followed,
    ] {
        clear(counter);
    }
}

/// The switch as the session set it.
pub fn asked() -> bool {
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    text.get(..length) == Some(b"1")
}

/// X4's line before a script's action.
pub struct Before(Option<Line>);

/// The line as it is, when the switch is on.
pub fn before(manager: Address) -> Before {
    Before(if on() { line(manager) } else { None })
}

/// Player 1's own click runs in nobody's frame while player 1 holds the talk.
fn asker(frame: u32, holder: u32, started: bool) -> u32 {
    if frame == 0 && holder == 1 && !started { 1 } else { frame }
}

/// The line before a talk that was told to every PC (cvo_told_line); None: not noted.
static TOLD: Cell<Option<Line>> = Cell::new(None);

/// Such a talk goes into the line of `manager` next (starts_queue::told); null: we are not armed.
pub fn note(manager: Address) {
    TOLD.set(if manager.is_null() { None } else { before(manager).0 });
}

/// It has: it is `owner`'s.
pub fn queue_noted(manager: Address, owner: u32) {
    queue(&Before(TOLD.get()), manager, owner);
    TOLD.set(None);
}

/// The action put one more talk in the line that was `before`: it is `owner`'s.
pub fn queue(before: &Before, manager: Address, owner: u32) {
    let (Some(before), Some(now)) = (&before.0, line(manager)) else {
        return;
    };
    let Some(person) = added(before.persons(), now.persons()) else {
        return;
    };
    bump(&STATE.waits_queued);
    let count = STATE.waits_count.get() as usize;
    let mut talks = STATE.waits_talk.get();
    let Some(place) = talks.get_mut(count) else {
        bump(&STATE.waits_lost);
        return;
    };
    let owner = asker(owner, STATE.owner.get(), started());
    let owner = if owner <= c_api::player_slots() { owner } else { 0 };
    *place = Talk { person, owner, tick: c_api::issued() };
    STATE.waits_talk.set(talks);
    STATE.waits_count.set(count as u32 + 1);
}

/// One of ours leaves the list.
fn drop_one(i: usize) {
    let count = STATE.waits_count.get() as usize;
    let mut talks = STATE.waits_talk.get();
    if i < count && count <= KEPT {
        talks.copy_within(i + 1..count, i);
        STATE.waits_talk.set(talks);
        STATE.waits_count.set(count as u32 - 1);
    }
}

/// X4's line when there is something of ours to look for.
fn line_for_ours(manager: Address) -> Option<Line> {
    if on() && STATE.waits_count.get() != 0 { line(manager) } else { None }
}

/// A talk begins: whose it is, `None` when it is none of ours. `before` is the earlier rule's answer.
pub fn begin(manager: Address, before: u32) -> Option<u32> {
    let line = line_for_ours(manager)?;
    let i = with_ours(|ours| gone(ours, line.persons()))?;
    let talk = with_ours(|ours| ours.get(i).copied())?;
    bump(&STATE.waits_begun);
    if c_api::issued() > talk.tick.wrapping_add(MD_PENDING) {
        bump(&STATE.waits_late);
    }
    if before != if talk.owner >= 2 { talk.owner } else { 0 } {
        bump(&STATE.waits_mended);
    }
    if talk.owner == 1 {
        bump(&STATE.waits_first);
    }
    if STATE.owner.get() != 0 {
        bump(&STATE.waits_held);
    }
    drop_one(i);
    Some(talk.owner)
}

/// The holder's own talk has begun: seen at the last look, or by its start since.
fn started() -> bool {
    STATE.owner_left_idle.get() != 0 || STATE.waits_runs.get()
}

/// A click or an answer holds the talk for its player while nothing runs yet. One of ours that begins meanwhile and is
/// another player's is theirs; the holder's own still waits in the line under the holder's name.
pub fn handed(named: Option<u32>) -> Option<u32> {
    hands(named, STATE.owner.get(), started())
}

/// `named` begins while `holder` has the talk, whose own has `started` or not.
fn hands(named: Option<u32>, holder: u32, started: bool) -> Option<u32> {
    named.filter(|slot| *slot != 0 && holder != 0 && *slot != holder && !started)
}

/// X4 ends a talk late in a step and begins the next one of its line before our look of the step after: no look sees it
/// idle between the two. One of ours that begins under another's name behind a talk that ran tells that it is over.
pub fn followed(named: Option<u32>) -> bool {
    follows(named, STATE.owner.get(), started())
}

/// `named` (0 nobody) begins while `holder` has the talk, whose own has `started` or not.
fn follows(named: Option<u32>, holder: u32, started: bool) -> bool {
    holder != 0 && started && named.is_some_and(|slot| slot != holder)
}

/// The player of the talk that X4 sets up now, `None` when it is none of ours.
pub fn next_owner(manager: Address) -> Option<u32> {
    let line = line_for_ours(manager)?;
    with_ours(|ours| next(ours, line.persons()))
}

/// Once a tick: with no talk running, one that left the line has not begun and never will.
pub fn settle() {
    if !on() || STATE.waits_count.get() == 0 || !manager_idle() {
        return;
    }
    let Some(line) = line(manager()) else {
        return;
    };
    while let Some(i) = with_ours(|ours| gone(ours, line.persons())) {
        drop_one(i);
        bump(&STATE.waits_lost);
    }
}

/// The player whose talk waits while the talk that runs is another player's, 0 none. A talk nobody owns is player
/// 1's (cvo_waits_other).
pub fn other() -> u32 {
    with_ours(|ours| behind(ours, STATE.owner.get())).unwrap_or(0)
}

/// The first of ours that is not the player's who has the talk now.
fn behind(ours: &[Talk], owner: u32) -> Option<u32> {
    ours.iter().map(|talk| talk.owner.max(1)).find(|waits| *waits != owner.max(1))
}

/// X4's conversation manager, null without its accessor.
pub fn manager() -> Address {
    STATE.manager.get().map_or(Address::new(0), |get| get())
}

/// `waits=on/queued/begun:late:mended:player 1's/lost/held:handed:followed/waiting now`
pub fn status(row: &mut Row) {
    row.int("waits", STATE.waits_on.get());
    for (mark, counter) in [
        ("/", &STATE.waits_queued),
        ("/", &STATE.waits_begun),
        (":", &STATE.waits_late),
        (":", &STATE.waits_mended),
        (":", &STATE.waits_first),
        ("/", &STATE.waits_lost),
        ("/", &STATE.waits_held),
        (":", &STATE.waits_handed),
        (":", &STATE.waits_followed),
    ] {
        row.append_text(mark).append_i64(counter.load(x4::Ordering::SeqCst));
    }
    row.append_text("/").append_uint(STATE.waits_count.get());
}

/// The line and the list alone; the calls through X4's slots are proved by the C test of both builds.
#[cfg(test)]
mod tests {
    use super::*;

    /// A person by one number.
    fn who(n: u64) -> Person {
        [7, n, 0]
    }

    /// A talk with person `n` that belongs to `owner`.
    fn talk(n: u64, owner: u32) -> Talk {
        Talk { person: who(n), owner, tick: 0 }
    }

    /// Two players' talks with one person: the older one begins first, whatever else waits.
    #[test]
    fn the_one_that_left_the_line_began() {
        let ours = [talk(1, 1), talk(2, 2), talk(1, 2)];
        assert_eq!(gone(&ours, &[who(1), who(2), who(1)]), None);
        assert_eq!(gone(&ours, &[who(2), who(1)]), Some(0));
        assert_eq!(gone(&ours, &[who(1), who(1), who(9)]), Some(1));
        assert_eq!(gone(&ours[1..], &[who(2)]), Some(1));
        assert_eq!(gone(&[], &[who(2)]), None);
    }

    /// The setup comes before X4 takes the talk out: the line's first counts, unless one of ours is gone already.
    #[test]
    fn the_next_one_is_known_before_it_leaves() {
        let ours = [talk(1, 1), talk(2, 2)];
        assert_eq!(next(&ours, &[who(2), who(1)]), Some(2));
        assert_eq!(next(&ours, &[who(1)]), Some(2));
        assert_eq!(next(&ours, &[who(9), who(1), who(2)]), None);
        assert_eq!(next(&[talk(3, 0)], &[who(3)]), Some(0));
        assert_eq!(next(&ours, &[]), Some(1));
    }

    /// Nobody's talk is player 1's; a player's own next talk holds nobody up.
    #[test]
    fn another_players_talk_waits_behind_this_one() {
        assert_eq!(behind(&[talk(1, 2), talk(2, 1)], 2), Some(1));
        assert_eq!(behind(&[talk(1, 0)], 2), Some(1));
        assert_eq!(behind(&[talk(1, 3)], 0), Some(3));
        assert_eq!(behind(&[talk(1, 0)], 1), None);
        assert_eq!(behind(&[], 2), None);
    }

    /// Player 2 has clicked, nothing runs yet: player 1's story takes the talk it begins. A talk that runs, the holder's
    /// own and nobody's change nothing.
    #[test]
    fn a_hold_gives_way_to_another_players_beginning() {
        assert_eq!(hands(Some(1), 2, false), Some(1));
        assert_eq!(hands(Some(3), 1, false), Some(3));
        assert_eq!(hands(Some(1), 2, true), None);
        assert_eq!(hands(Some(2), 2, false), None);
        assert_eq!(hands(Some(0), 2, false), None);
        assert_eq!(hands(Some(1), 0, false), None);
        assert_eq!(hands(None, 2, false), None);
    }

    /// Player 1's talk is over and player 2's begins straight behind it. The holder's next one, a bare hold and a talk that
    /// is none of ours change nothing.
    #[test]
    fn the_next_players_talk_follows_without_a_look_between() {
        assert!(follows(Some(2), 1, true));
        assert!(follows(Some(0), 2, true));
        assert!(!follows(Some(1), 1, true));
        assert!(!follows(Some(2), 1, false));
        assert!(!follows(Some(2), 0, true));
        assert!(!follows(None, 1, true));
    }

    /// Nobody's frame in player 1's hold is player 1's click; no other hold names one.
    #[test]
    fn player_1s_click_waits_under_its_own_name() {
        assert_eq!(asker(0, 1, false), 1);
        assert_eq!(asker(0, 1, true), 0);
        assert_eq!(asker(0, 2, false), 0);
        assert_eq!(asker(3, 1, false), 3);
    }

    /// A second talk with a person who waits already counts as new.
    #[test]
    fn the_new_one_is_found_anywhere_in_the_line() {
        assert_eq!(added(&[who(1)], &[who(2), who(1)]), Some(who(2)));
        assert_eq!(added(&[who(1)], &[who(1), who(1)]), Some(who(1)));
        assert_eq!(added(&[who(1)], &[who(1)]), None);
    }
}
