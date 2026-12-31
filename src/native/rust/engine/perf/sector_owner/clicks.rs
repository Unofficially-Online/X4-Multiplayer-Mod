//! What a player does is done on every PC in the same step (presentation/ui/replay), so what a mission script hears of it
//! is everybody's, wherever the person is it is done to: a menu's signal to somebody, with which an offer is taken, and a
//! talk with them. Yet such an event has that person for its source, and no script runs around it, so it was taken for
//! something that came out of the sector: the owner kept it back until the sector's next turn, and the others threw theirs
//! away.
//! MEASURED (s74-offers-b): a player took the offer of a station in the other PC's sector. The click was done on both PCs
//! at 3,455, the mission began at 4,406, the step behind the sector's turn: 48 seconds in which nothing seemed to happen.
//! Between two turns of a sector lay 1,549 steps, and 2,361 at most.
//! So the scripts hear of it at once, as they do when a mission script that every PC runs signals the same person. What
//! they then do is no other than what they do on their own clock at any time (`looks`).
//! A person only one PC has is not everybody's, and a talk with them is told as before.
//! WHO ANSWERS A TALK ASKS FIRST, WHO THAT IS. X4 closes a talk nobody has anything to say in after half a second. And a
//! condition that looks into an owned sector waits for its turn (`looks`). MEASURED (s77-offers): a player called the manager
//! of a station far away; the talk was closed after 11 steps, and X4's script (Conversations.DefaultComm) had its answer 631
//! steps after the call, in the step of the sector's turn; 920 steps the second time. So the conditions of a script that hears
//! of a talk never wait. In X4's 405 of them they ask whether somebody is there, what they are and whose, and in which room.
//! Nearly all of it is the same on every PC between two turns: people and posts come by record in one step, and a room counts
//! only with the player beside them. LEFT OPEN: a pilot or a member of a crew who dies at the owner between two turns while a
//! player calls them. The script then begins on one PC alone.
//! WHAT A MENU TELLS A MISSION (event_ui_triggered) has the player for its source, and stands for a click every PC does in the
//! same step, or for one no other PC knows of. X4 delivers it from its queue, when our frame is long over, so no `is_command`
//! is asked for. By the rule 'near' the player stands in a sector with an owner. MEASURED (near90-first): a Resync's press asks
//! for the save so; it was told with the sector's turn, 10 steps late, and without its table (`values`): no save was written.
//! WHAT A PLAYER ANSWERS A SHIP THAT CALLS (event_player_interaction) has the player for its source, too, and every PC does the
//! answer in one step (`md_media`), from X4's queue like a menu's word. READING: a ship of player 2 in player 1's sector asked,
//! and the answer came out of player 2's own sector: player 1's PC, where the ship's script waits, threw it away.
//! A COURSE ON THE MAP IS NOBODY ELSE'S (`is_a_course`). X4 signals the player when they set one or take it back, and its script
//! `Guidance` makes a mission of it. No other PC does that click, in any session (determinism/creation/guidance_local.h), so the
//! signal is no command here, and in a sector with an owner it was told to all. MEASURED (fly-rehearse-0550h, 0550h): player 2
//! set a course in step 741 and it came in 750, on both PCs. Their autopilot, switched on in 748, began for the course before
//! that and was off again in the same step. And player 1, who had set one of their own in 741, had player 2's from 750 on.
//! Now the script hears of it at once, on that player's PC alone, in the player's own scope, and nobody is told.
//! Not covered: other commands of a menu that X4 answers with an event only when something changed by them. Whether it did
//! can differ on the others' copy of a sector, so those are told with its turn as before.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::script_event_record::proposed as keyword;
use x4::data::{event, script_event_handler};
use x4::{Address, Row};

use super::events::{FIRST, about, count};
use super::reached::{Place, reached};
use super::values::VALUE;
use super::{asked, leave};
use crate::determinism::attention::view_points::c_api::probe_frame;

/// Signals of a menu to somebody in an owned sector that were heard at once,
static SIGNALS: AtomicU64 = AtomicU64::new(0);
/// and what happened in a talk with one: each once for every script that listened.
static TALKS: AtomicU64 = AtomicU64::new(0);
/// What menus told while their player stood in an owned sector, heard at once: each once for every mission script that
/// listened. A pilot who waits for a player listens as well, in an owned sector on its owner's PC alone (`news` leaves it out).
pub(super) static MENUS: AtomicU64 = AtomicU64::new(0);
/// Answers to a ship that called, heard at once: each once for every script that listened.
static ANSWERS: AtomicU64 = AtomicU64::new(0);
/// A player's own course was set or taken back: each once for every script that listened.
static COURSES: AtomicU64 = AtomicU64::new(0);
/// Looks into an owned sector of those who answer a talk, which did not wait.
static LOOKS: AtomicU64 = AtomicU64::new(0);

/// What a player does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// A menu signals somebody.
    Signal,
    /// A talk begins, goes on or ends.
    Talk,
    /// A menu tells what was pressed.
    Menu,
    /// A ship that called has its answer.
    Answer,
}

/// X4's number of event_player_interaction.
const PLAYER_INTERACTION: u32 = 0x551;
/// What X4 signals to the player who sets a course on their map, and who takes it back.
pub(super) const COURSE: [&[u8]; 2] = [b"set guidance", b"end guidance"];

/// The act of a player an event with this keyword, which no script and no sector's Move has raised, tells of; `is_command`:
/// our own frame between two steps runs, in which every PC does the players' commands. None: it comes from the sector.
pub(super) fn act_of(kind: u32, is_command: bool) -> Option<Act> {
    match kind {
        event::MD_OBJECT_SIGNALLED if is_command => Some(Act::Signal),
        keyword::CONVERSATION_STARTED
        | keyword::CONVERSATION_NEXT_SECTION
        | keyword::CONVERSATION_RETURNED_TO_SECTION
        | keyword::CONVERSATION_FINISHED => Some(Act::Talk),
        keyword::UI_TRIGGERED => Some(Act::Menu),
        PLAYER_INTERACTION => Some(Act::Answer),
        _ => None,
    }
}

/// The script `handler` is about to hear of a thing in an owned sector. Is that what a player did, to somebody every PC
/// has, or in a menu or to a call, which is about nobody else? Then it hears of it at once.
pub(super) fn is_everybodys(handler: Address) -> bool {
    let kind = handler.offset(script_event_handler::EVENT_ID).read::<u32>();
    let is_command = probe_frame() != 0;
    if kind == Some(event::MD_OBJECT_SIGNALLED) {
        reached(Place::Signals);
        if is_command {
            reached(Place::Commands);
        }
    }
    let Some(act) = kind.and_then(|kind| act_of(kind, is_command)) else {
        return false;
    };
    let is_known = matches!(act, Act::Menu | Act::Answer)
        || about(handler).is_some_and(|(runtime, _)| leave::key_of(runtime).is_some());
    if is_known {
        count(match act {
            Act::Signal => &SIGNALS,
            Act::Talk => &TALKS,
            Act::Menu => &MENUS,
            Act::Answer => &ANSWERS,
        });
    }
    is_known
}

/// The event `handler` hears is X4's signal that this PC's player has set a course on their map, or taken it back.
pub(super) fn is_a_course(handler: Address) -> bool {
    let said = handler.offset(FIRST + VALUE);
    handler.offset(script_event_handler::EVENT_ID).read::<u32>() == Some(event::MD_OBJECT_SIGNALLED)
        && COURSE.iter().any(|word| asked::is_note(said, word))
}

/// So it is, and is counted: it is heard here at once and told to nobody.
pub(super) fn is_ones_own(handler: Address) -> bool {
    let is_own = is_a_course(handler);
    COURSES.fetch_add(is_own.into(), Relaxed);
    is_own
}

/// A condition of `script` looks into an owned sector. Does the script hear of a talk? Then the look does not wait.
pub(super) fn answers_talk(script: Address) -> bool {
    let kind = script.offset(script_event_handler::EVENT_ID).load_plain::<u32>();
    let is_talk = act_of(kind, false) == Some(Act::Talk);
    if is_talk {
        count(&LOOKS);
    }
    is_talk
}

/// Another session begins.
pub(super) fn forget() {
    let own = [&SIGNALS, &TALKS, &LOOKS, &MENUS, &ANSWERS, &COURSES];
    own.iter().for_each(|counter| counter.store(0, Relaxed));
}

/// The part of the PERF_MORE row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_act_signals", SIGNALS.load(Relaxed));
    row.u64("sown_act_talks", TALKS.load(Relaxed));
    row.u64("sown_act_looks", LOOKS.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row: the same on every PC.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_act_menus", MENUS.load(Relaxed));
}

/// The part of the `PERF_HANDS` row: this PC's own numbers.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_act_answers", ANSWERS.load(Relaxed));
    row.u64("sown_act_courses", COURSES.load(Relaxed));
}
