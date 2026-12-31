//! The way out of a mission action: straight into this PC's input, or after the question who has it (asks_run) when
//! dynamic sector loading is on.
use core::ffi::CStr;

use x4::{CText, Cell};

use super::asks_run::{Asks, Talk, Wire, answer};
use super::c_api::{self, OP_CONVERSATION, OP_MISSION, PLAYER_SLOTS};
use super::names_compute::Name;
use super::talks_verify::{CANCEL, verify_choice};
use super::types::{
    ALONE, BUSY, C_ANSWER, C_HIRE_MONEY, C_OFFER, C_START, CONV_KINDS, NO, QUESTION, REF, YES,
};
use super::{managers_read, names_find};
use crate::players::factions::{company_books, players_property};
use crate::players::slots::{pilot_places, ship_fittings, ship_health, ship_hold, ship_lost, ship_put};
use crate::presentation::ui::menus::md_media;
use crate::presentation::ui::replay::ui_replay;

/// This PC's waiting actions (the UI thread's).
static ASKS: Cell<[Asks; 1]> = Cell::new([Asks::new()]);
/// The last question for the conversation (the UI thread's).
static TALK: Cell<Talk> = Cell::new(Talk::NONE);

/// The game's own input and refusal rows.
struct Game;

impl Wire for Game {
    fn push(&mut self, op: u32, data: &[u8]) -> bool {
        c_api::push(op, data) != 0
    }

    fn refuse(&mut self, op: u32, data: &[u8], why: &'static CStr) {
        let what = match op {
            OP_MISSION => c_api::export_name(data[0]),
            OP_CONVERSATION if data[0] < CONV_KINDS as u8 => c_api::conversation_name(data[0]),
            OP_CONVERSATION if data[0] == C_HIRE_MONEY => CText::of(c"TransferPlayerMoneyTo"),
            OP_CONVERSATION => CText::of(c"RaisePlayerInteractionEvent"),
            _ => CText::of(c"mission_offer"),
        };
        c_api::note_refusal(what, CText::of(why));
    }

    fn content(&self, reference: &[u8; REF]) -> u32 {
        names_find::content(Name::from_reference(reference))
    }
}

/// The other players' slots (bit k - 1) that are in the game now.
fn others() -> u8 {
    let own = c_api::capture_slot();
    let all = c_api::played_slots() & ((1 << PLAYER_SLOTS) - 1);
    if (1..=PLAYER_SLOTS).contains(&own) { (all & !(1 << (own - 1))) as u8 } else { all as u8 }
}

/// An action of this PC's player into its input, false when it was refused. `reference`: the mission, offer,
/// notification's question or person it names.
pub fn send(op: u32, data: &[u8], reference: Option<&[u8; REF]>) -> bool {
    if !names_find::on() {
        return c_api::push(op, data) != 0;
    }
    // A talk with a person whom not every PC has: a choice that would change the world ends the talk in its place.
    let refused = op == OP_CONVERSATION
        && c_api::talk_is_alone(c_api::capture_slot()) != 0
        && !verify_choice(data, managers_read::read_section);
    if refused {
        Game.refuse(op, data, c"person_not_everywhere");
    }
    let data = if refused { &CANCEL[..] } else { data };
    // When sectors have owners every PC has the people near a player, and their talks: only an offer is asked for, and a
    // talk's click just waits for its turn.
    let reference = reference
        .filter(|_| names_find::loading() || op != OP_CONVERSATION || data.first() == Some(&C_OFFER));
    let talk = op == OP_CONVERSATION
        && names_find::loading()
        && c_api::conversation_owners() != 0
        && matches!(data.first(), Some(&(C_START | C_ANSWER | C_OFFER)));
    ASKS.with_mut(|asks| asks[0].send(&mut Game, (op, data), reference, talk, others(), c_api::issued()))
        && !refused
}

/// Slot `slot`'s question for the conversation at its step, on every PC: free here, and nobody asked just before. The
/// replay core takes it for the slot at the apply (conversation_owner's take_for).
fn talk_free(slot: u32, number: u8) -> bool {
    let mut talk = TALK.get();
    let first = talk.take(slot, number, c_api::issued());
    TALK.set(talk);
    if first {
        c_api::next_talk_alone(0);
    }
    first && c_api::talk_is_free() != 0
}

/// Slot `slot`'s question at its step, on every PC: this one's answer goes out; the cue's ID here (1 for a
/// notification's question, or for the conversation alone), 0 for none; and the answer.
pub fn asked(slot: u32, number: u8, name: Name, talk: bool) -> (u64, u8) {
    let id = if name.alike == QUESTION {
        u64::from(u32::try_from(name.key).is_ok_and(md_media::asks))
    } else if talk && name == (Name { key: 0, alike: 0 }) {
        1
    } else {
        names_find::own_id(name)
    };
    let free = !talk || talk_free(slot, number);
    let have = match (id, free) {
        (0, _) => NO,
        (_, false) => BUSY,
        _ => YES,
    };
    give(slot, number, have);
    (id, have)
}

/// Slot `slot`'s question for a talk with the person of `reference`, at its step on every PC: the person's ID here, 0
/// for none, and the answer.
pub fn asked_person(slot: u32, number: u8, reference: &[u8]) -> (u64, u8) {
    let free = talk_free(slot, number);
    let id = c_api::component_here(reference);
    let have = match (id, free) {
        (_, false) => BUSY,
        (0, _) => ALONE,
        _ => YES,
    };
    give(slot, number, have);
    (id, have)
}

/// This PC's answer to slot `slot`'s question: into its input, or its own question's end.
pub fn give(slot: u32, number: u8, have: u8) {
    if slot != c_api::capture_slot() {
        c_api::push(OP_MISSION, &answer(slot, number, have));
    } else {
        ASKS.with_mut(|asks| asks[0].own(&mut Game, number, have));
    }
}

/// Slot `slot`'s answer to slot `asker`, on every PC: only the one that asked takes it.
pub fn answered(slot: u32, asker: u32, number: u8, have: u8) {
    if have == ALONE {
        let talk = TALK.get();
        if (talk.slot, talk.number) == (asker, number) {
            c_api::next_talk_alone(asker);
        }
    } else if have != YES {
        talk_done(asker, Some(number));
    }
    if asker == c_api::capture_slot() {
        ASKS.with_mut(|asks| asks[0].answered(&mut Game, slot, number, have));
    }
}

/// The question for the conversation of slot `asker` is over.
fn talk_done(asker: u32, number: Option<u8>) {
    let mut talk = TALK.get();
    talk.done(asker, number);
    TALK.set(talk);
}

/// Once a step.
pub fn step() {
    company_books::step();
    if names_find::on() {
        talk_done(c_api::talk_clicked_since(TALK.get().step), None);
        ASKS.with_mut(|asks| asks[0].step(&mut Game, others(), c_api::issued()));
    }
    if names_find::loading() {
        let push = |data: &[u8]| c_api::push(OP_MISSION, data) != 0;
        let live = ui_replay::is_live().then_some(&push as &dyn Fn(&[u8]) -> bool);
        let there = (c_api::played_slots() & ((1 << PLAYER_SLOTS) - 1)) as u8;
        players_property::step(c_api::capture_slot(), there, c_api::issued(), live);
        pilot_places::step(c_api::capture_slot(), there, c_api::issued(), live);
        ship_health::step(c_api::capture_slot(), there, c_api::issued(), live);
        ship_hold::step(c_api::capture_slot(), there, c_api::issued(), live);
        ship_fittings::step(c_api::capture_slot(), there, c_api::issued(), live);
        ship_lost::step(c_api::capture_slot(), there, c_api::issued(), live);
    }
}

/// A new world: nothing waits, nothing is agreed.
pub fn forget() {
    ASKS.fill(Asks::new());
    TALK.set(Talk::NONE);
    names_find::forget();
    company_books::forget();
    players_property::forget();
    pilot_places::forget();
    ship_health::forget();
    ship_hold::forget();
    ship_fittings::forget();
    ship_lost::forget();
    ship_put::forget();
}

/// Questions sent, actions sent after their answers, actions refused.
pub fn counts() -> [u64; 3] {
    let mut counts = [0; 3];
    ASKS.with_mut(|asks| counts = asks[0].counts);
    counts
}
