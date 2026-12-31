//! A mission click is asked first (dynamic sector loading). An offer near one player can exist on that PC alone, and
//! an action every other PC finds "gone" parts the worlds. So the clicking PC sends the question who has it; every
//! PC answers through its own input; the action goes out only when all of them have it. The question and the
//! answers change nothing in a world. The waiting actions are this PC's own, never the simulation's state.
//! A click that takes the world's one conversation asks for that too: a talk with a person only one PC has (a trader
//! on a station near that player) keeps that PC's conversation busy and no other's.
use super::c_api::{EVENT_MAX, OP_CONVERSATION, OP_MISSION, OP_SIGNAL};
use super::persons_hand;
use super::types::{
    ALONE, ASK, ASK_HANDOVER, ASK_OFFER, ASK_PERSON, ASK_TALK, BUSY, C_START, CONTENT, HAVE, OBJECTS, REF,
    YES,
};

/// The Lua core's number of SignalObject among the events family's calls (its K.GLOBALS).
const SIGNAL_OBJECT: u8 = 2;
/// How an event of it begins when it travels without its object (K.offer_signal: an offer's accept or decline): the
/// call, its three arguments, nil.
const WITHOUT_OBJECT: [u8; 3] = [SIGNAL_OBJECT, 3, 0];
/// The Lua core's tags of an event's values (its TAG): nil, false and true end with the tag; a number; a string with its
/// length; an object under its Lua or its plain ID; a cue under either.
const TAG_NUMBER: u8 = 3;
/// A string.
const TAG_STRING: u8 = 4;
/// Objects.
const TAG_OBJECTS: [u8; 2] = [5, 6];
/// Cues.
const TAG_CUES: [u8; 2] = [8, 9];
/// Actions that may wait at once.
const WAITING: usize = 16;
/// Names every other player's PC is known to have, the oldest forgotten.
const AGREED: usize = 16;
/// Steps after which a missing answer counts as no (an answer takes two input delays, under 20 steps).
pub const ANSWER_STEPS: u64 = 300;
/// Steps an agreement holds from its question on. Later the question is asked anew: with dynamic sector loading a
/// mission can end on one PC alone, minutes after everybody had it.
const AGREED_STEPS: u64 = 300;

/// The way out: an event of this PC's slot, and a refusal's row.
pub trait Wire {
    /// The event into this PC's input; false when it was refused.
    fn push(&mut self, op: u32, data: &[u8]) -> bool;
    /// The action of `op` does not go out.
    fn refuse(&mut self, op: u32, data: &[u8], why: &'static core::ffi::CStr);
    /// What the offer of `reference` holds on this PC (names_find's `content`).
    fn content(&self, _reference: &[u8; REF]) -> u32 {
        0
    }
}

/// One action that waits.
#[derive(Clone, Copy)]
struct Action {
    /// The replay op.
    op: u32,
    /// The event.
    data: [u8; EVENT_MAX],
    /// The event's length.
    length: usize,
    /// The mission or offer it names.
    reference: [u8; REF],
    /// The question's number.
    number: u8,
    /// The slots that were asked (bit k - 1).
    asked: u8,
    /// The slots whose answer is missing.
    missing: u8,
    /// The step of the question.
    step: u64,
}

/// No action.
const NONE: Action = Action {
    op: 0,
    data: [0; EVENT_MAX],
    length: 0,
    reference: [0; REF],
    number: 0,
    asked: 0,
    missing: 0,
    step: 0,
};

/// This PC's waiting actions and what the others have.
#[derive(Clone, Copy)]
pub struct Asks {
    /// The waiting actions, the oldest first.
    waiting: [Action; WAITING],
    /// How many wait.
    count: usize,
    /// Names the slots in the mask had at the step of the question.
    agreed: [([u8; REF], u8, u64); AGREED],
    /// The next place in `agreed`.
    agreed_next: usize,
    /// The last question's number.
    number: u8,
    /// Questions sent, actions sent after an answer, actions refused: the status row.
    pub counts: [u64; 3],
}

impl Asks {
    /// Nothing waits.
    pub const fn new() -> Self {
        Self {
            waiting: [NONE; WAITING],
            count: 0,
            agreed: [([0; REF], 0, 0); AGREED],
            agreed_next: 0,
            number: 0,
            counts: [0; 3],
        }
    }

    /// An action of this PC's player: sent, or held until the slots in `others` said they have `reference` (None: it
    /// names nothing) and, for a `talk`, that their conversation is free. It never overtakes one that waits. False when
    /// it was refused.
    pub fn send(
        &mut self,
        wire: &mut impl Wire,
        action: (u32, &[u8]),
        reference: Option<&[u8; REF]>,
        talk: bool,
        others: u8,
        step: u64,
    ) -> bool {
        let (op, data) = action;
        // An offer's accept needs the person behind the offer as well: asked every time.
        let accept = op == OP_SIGNAL && data.starts_with(&WITHOUT_OBJECT) && reference.is_some();
        // What is handed over, and its length.
        let (objects, handed) = match op {
            OP_SIGNAL if reference.is_some() => {
                let (objects, count) = objects(data);
                (objects, count * REF)
            }
            OP_MISSION => persons_hand::named(data),
            _ => ([0; OBJECTS * REF], 0),
        };
        let known = others == 0
            || !talk
                && !accept
                && handed == 0
                && reference.is_none_or(|r| {
                    self.agreed.iter().any(|(have, slots, asked)| {
                        have == r && others & !slots == 0 && step.saturating_sub(*asked) <= AGREED_STEPS
                    })
                });
        if known && self.count == 0 {
            return wire.push(op, data);
        }
        if self.count == WAITING || data.len() > EVENT_MAX {
            wire.refuse(op, data, c"asks_full");
            return false;
        }
        let mut held = Action { op, length: data.len(), step, ..NONE };
        held.data[..data.len()].copy_from_slice(data);
        if !known {
            let named = reference.copied().unwrap_or_default();
            let person = talk && op == OP_CONVERSATION && data.first() == Some(&C_START) && named != [0; REF];
            // A person or an object is asked for every time, so nothing is kept of the answer.
            held.reference = if person || accept || handed != 0 { [0; REF] } else { named };
            held.number = self.number.wrapping_add(1);
            (held.asked, held.missing) = (others, others);
            let mut question = [0u8; 2 + REF + OBJECTS * REF];
            question[0] = match (talk, person) {
                (_, true) => ASK_PERSON,
                (true, false) => ASK_TALK,
                (false, false) if accept => ASK_OFFER,
                (false, false) if handed != 0 => ASK_HANDOVER,
                (false, false) => ASK,
            };
            question[1] = held.number;
            question[2..2 + REF].copy_from_slice(&named);
            question[2 + REF..].copy_from_slice(&objects);
            let mut length = 2 + REF + handed;
            if question[0] == ASK_OFFER {
                length = 2 + REF + CONTENT;
                question[2 + REF..length].copy_from_slice(&wire.content(&named).to_le_bytes());
            }
            if !wire.push(OP_MISSION, &question[..length]) {
                return false;
            }
            self.number = held.number;
            self.counts[0] += 1;
        }
        self.waiting[self.count] = held;
        self.count += 1;
        true
    }

    /// Slot `slot`'s answer to question `number` of this PC.
    pub fn answered(&mut self, wire: &mut impl Wire, slot: u32, number: u8, answer: u8) {
        let bit = 1u8.checked_shl(slot.wrapping_sub(1)).unwrap_or(0);
        let Some(at) =
            self.waiting[..self.count].iter().position(|a| a.number == number && a.missing & bit != 0)
        else {
            return;
        };
        if answer != YES && answer != ALONE {
            self.drop_at(wire, at, why(answer));
        } else {
            let held = &mut self.waiting[at];
            held.missing &= !bit;
            if held.missing == 0 && held.reference != [0; REF] {
                self.agreed[self.agreed_next] = (held.reference, held.asked, held.step);
                self.agreed_next = (self.agreed_next + 1) % AGREED;
            }
        }
        self.release(wire);
    }

    /// This PC's own answer to its question `number`, at the step every PC answers it: anything but a yes ends it.
    pub fn own(&mut self, wire: &mut impl Wire, number: u8, answer: u8) {
        let asked = |a: &Action| a.asked != 0 && a.number == number;
        if answer != YES
            && let Some(at) = self.waiting[..self.count].iter().position(asked)
        {
            self.drop_at(wire, at, why(answer));
            self.release(wire);
        }
    }

    /// Once a step: a player who left is not waited for, and an answer that never comes is a no.
    pub fn step(&mut self, wire: &mut impl Wire, others: u8, step: u64) {
        for held in &mut self.waiting[..self.count] {
            held.missing &= others;
        }
        while let Some(at) = self.waiting[..self.count]
            .iter()
            .position(|a| a.missing != 0 && step.saturating_sub(a.step) > ANSWER_STEPS)
        {
            self.drop_at(wire, at, c"no_answer");
        }
        self.release(wire);
    }

    /// The action at `at` does not go out.
    fn drop_at(&mut self, wire: &mut impl Wire, at: usize, why: &'static core::ffi::CStr) {
        let held = self.waiting[at];
        self.remove(at);
        self.counts[2] += 1;
        wire.refuse(held.op, &held.data[..held.length], why);
    }

    /// The oldest actions whose answers are all there go out, in their order.
    fn release(&mut self, wire: &mut impl Wire) {
        while self.count != 0 && self.waiting[0].missing == 0 {
            let held = self.waiting[0];
            self.remove(0);
            self.counts[1] += 1;
            wire.push(held.op, &held.data[..held.length]);
        }
    }

    /// Take the action at `at` out of the row.
    fn remove(&mut self, at: usize) {
        self.waiting.copy_within(at + 1..self.count, at);
        self.count -= 1;
    }
}

/// The objects a SignalObject's event names (call, count, values): their references one behind the other, and how many.
/// Values behind a table or an unknown tag are not looked at.
fn objects(data: &[u8]) -> ([u8; OBJECTS * REF], usize) {
    let (mut found, mut count, mut at) = ([0; OBJECTS * REF], 0, 2);
    if data.first() != Some(&SIGNAL_OBJECT) {
        return (found, 0);
    }
    for _ in 0..data.get(1).copied().unwrap_or(0) {
        let Some(&tag) = data.get(at) else { break };
        at += match tag {
            0..=2 => 1,
            TAG_NUMBER => 1 + 8,
            TAG_STRING => 2 + usize::from(data.get(at + 1).copied().unwrap_or(0)),
            tag if TAG_CUES.contains(&tag) => 1 + REF,
            tag if TAG_OBJECTS.contains(&tag) => {
                if let (Some(object), true) = (data.get(at + 1..at + 1 + REF), count < OBJECTS) {
                    found[count * REF..][..REF].copy_from_slice(object);
                    count += 1;
                }
                1 + REF
            }
            _ => break,
        };
    }
    (found, count)
}

/// The refusal's reason of an answer that is no yes.
fn why(answer: u8) -> &'static core::ffi::CStr {
    if answer == BUSY { c"conversation_busy" } else { c"not_on_every_pc" }
}

/// An answer to slot `asker`'s question `number`: NO, YES, BUSY or ALONE.
pub fn answer(asker: u32, number: u8, answer: u8) -> [u8; 4] {
    [HAVE, asker as u8, number, answer]
}

/// The last question for the conversation, on every PC alike: of two clicks within the same steps, also two of one
/// player, only the first is told yes. It is only ever a reason for BUSY, so a joiner who does not know it parts
/// nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Talk {
    /// The slot that asked, 0 nobody.
    pub slot: u32,
    /// Its question's number.
    pub number: u8,
    /// The step of the question.
    pub step: u64,
}

impl Talk {
    /// Nobody asked.
    pub const NONE: Self = Self { slot: 0, number: 0, step: 0 };

    /// Slot `slot` asks at `step`: false when a question still counts, its own too, else it is this one now. (Its first
    /// click may name a person only its PC has: the talk begins there alone, and the second click would begin on the
    /// others.)
    pub fn take(&mut self, slot: u32, number: u8, step: u64) -> bool {
        if self.slot != 0 && step.saturating_sub(self.step) <= ANSWER_STEPS {
            return false;
        }
        *self = Self { slot, number, step };
        true
    }

    /// Slot `asker`'s question `number` got a no, or its click was applied (None).
    pub fn done(&mut self, asker: u32, number: Option<u8>) {
        if self.slot == asker && number.is_none_or(|n| n == self.number) {
            *self = Self::NONE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::types::{NO, has_identity};
    use super::*;

    const CLICK: u32 = 0x47;
    const OFFER: [u8; REF] = [7; REF];

    /// What went out: (op, first byte, length), and the refusals.
    #[derive(Default)]
    struct Out {
        sent: [(u32, u8, usize); 16],
        count: usize,
        refused: usize,
        why: Option<&'static core::ffi::CStr>,
    }

    impl Out {
        fn sent(&self) -> &[(u32, u8, usize)] {
            &self.sent[..self.count]
        }
    }

    impl Wire for Out {
        fn push(&mut self, op: u32, data: &[u8]) -> bool {
            self.sent[self.count] = (op, data[0], data.len());
            self.count += 1;
            true
        }
        fn refuse(&mut self, _op: u32, _data: &[u8], why: &'static core::ffi::CStr) {
            self.refused += 1;
            self.why = Some(why);
        }
    }

    const QUESTION: (u32, u8, usize) = (0x48, ASK, 2 + REF);

    /// The click goes out only after both other players' PCs said they have the offer; the next one goes at once.
    #[test]
    fn a_click_waits_for_every_other_pc() {
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (CLICK, &[1, 2]), Some(&OFFER), false, 0b110, 10));
        assert_eq!(out.sent(), [QUESTION]);
        asks.answered(&mut out, 2, 1, YES);
        asks.answered(&mut out, 2, 1, YES); // the same slot twice is one answer
        assert_eq!(out.count, 1);
        asks.answered(&mut out, 3, 1, YES);
        assert_eq!(out.sent(), [QUESTION, (CLICK, 1, 2)]);
        assert!(asks.send(&mut out, (CLICK, &[5]), Some(&OFFER), false, 0b110, 20));
        assert_eq!(out.sent()[2..], [(CLICK, 5, 1)]);
    }

    /// The red game's kind: an offer the other PC does not have. Nothing goes out, so nothing can part.
    #[test]
    fn an_offer_one_pc_lacks_is_refused() {
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (CLICK, &[1]), Some(&OFFER), false, 0b110, 10));
        asks.answered(&mut out, 2, 1, YES);
        asks.answered(&mut out, 3, 1, NO);
        assert_eq!((out.sent(), out.refused, out.why), (&[QUESTION][..], 1, Some(c"not_on_every_pc")));
        asks.step(&mut out, 0b110, 1000);
        assert_eq!(out.count, 1);
    }

    /// An action never overtakes one that waits, even one that names nothing or is known already.
    #[test]
    fn the_order_of_the_clicks_stays() {
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (0x48, &[4]), Some(&OFFER), false, 0b10, 1));
        assert!(asks.send(&mut out, (0x48, &[2]), None, false, 0b10, 2));
        assert_eq!(out.count, 1);
        asks.answered(&mut out, 2, 1, YES);
        assert_eq!(out.sent()[1..], [(0x48, 4, 1), (0x48, 2, 1)]);
    }

    /// A talk with a person: the question names them, and "free, but not here" lets it begin. The clicking PC's own
    /// "not here" ends it, and the answer is asked for anew with every talk.
    #[test]
    fn a_person_only_one_pc_has_may_be_talked_to() {
        let (mut asks, mut out) = (Asks::new(), Out::default());
        for number in 1..=2 {
            assert!(asks.send(&mut out, (0x49, &[C_START, 0]), Some(&OFFER), true, 0b10, 1));
            assert_eq!(out.sent().last(), Some(&(0x48, ASK_PERSON, 2 + REF)));
            asks.answered(&mut out, 2, number, ALONE);
            assert_eq!(out.sent().last(), Some(&(0x49, C_START, 2)));
        }
        assert!(asks.send(&mut out, (0x49, &[C_START, 0]), Some(&OFFER), true, 0b10, 1));
        asks.own(&mut out, 3, ALONE);
        assert_eq!((out.count, out.refused, out.why), (5, 1, Some(c"not_on_every_pc")));
    }

    /// An offer's accept is asked for with the offer's person, every time, whatever was agreed about the offer before.
    #[test]
    fn an_accept_asks_for_the_person_too() {
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (0x48, &[4]), Some(&OFFER), false, 0b10, 1));
        asks.answered(&mut out, 2, 1, YES);
        for number in [2, 3] {
            assert!(asks.send(&mut out, (OP_SIGNAL, &WITHOUT_OBJECT), Some(&OFFER), false, 0b10, 5));
            assert_eq!(out.sent().last(), Some(&(0x48, ASK_OFFER, 2 + REF + CONTENT)));
            asks.answered(&mut out, 2, number, if number == 2 { YES } else { NO });
        }
        assert_eq!((out.sent()[3], out.count), ((OP_SIGNAL, SIGNAL_OBJECT, 3), 5));
        assert_eq!((out.refused, out.why), (1, Some(c"not_on_every_pc")));
    }

    /// Wares or a person handed over for a mission: every object the signal names is asked for with the mission, every
    /// time; the answer about the mission alone does not do.
    #[test]
    fn a_handover_asks_for_its_objects_too() {
        let mut data = [0u8; 2 + 1 + REF + 2 + 4 + 1 + REF + 1 + REF];
        data[..3].copy_from_slice(&[SIGNAL_OBJECT, 4, 6]);
        data[3..3 + REF].fill(0xaa);
        data[3 + REF..9 + REF].copy_from_slice(&[TAG_STRING, 4, 5, 6, 8, 9]);
        data[9 + REF] = 8; // the mission's cue
        data[10 + 2 * REF] = 5;
        data[11 + 2 * REF..].fill(0xbb);
        let (found, count) = objects(&data);
        assert_eq!((count, &found[..REF], &found[REF..2 * REF]), (2, &[0xaa; REF][..], &[0xbb; REF][..]));
        assert_eq!(objects(&WITHOUT_OBJECT).1, 0);
        assert_eq!(objects(&[SIGNAL_OBJECT, 9, 6, 1]).1, 0);
        // an object sent without its identity: only the sender's number, which names another one elsewhere
        assert!(has_identity(&found[..REF]) && !has_identity(&found[2 * REF..]) && !has_identity(&found));
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (0x48, &[4]), Some(&OFFER), false, 0b10, 1));
        asks.answered(&mut out, 2, 1, YES);
        assert!(asks.send(&mut out, (OP_SIGNAL, &data), Some(&OFFER), false, 0b10, 5));
        assert_eq!(out.sent().last(), Some(&(0x48, ASK_HANDOVER, 2 + 3 * REF)));
        asks.answered(&mut out, 2, 2, NO);
        assert_eq!((out.refused, out.why), (1, Some(c"not_on_every_pc")));
    }

    /// A person of a ship's crew handed over: the question names the object, the ship and the person's number.
    #[test]
    fn a_persons_handover_asks_for_the_person_too() {
        let call =
            persons_hand::Handover { mission: OFFER, object: [1; REF], ship: [2; REF], person: 3 }.encode();
        let (mut asks, mut out) = (Asks::new(), Out::default());
        for number in [1, 2] {
            assert!(asks.send(&mut out, (0x48, &call), Some(&OFFER), false, 0b10, 1));
            assert_eq!(out.sent().last(), Some(&(0x48, ASK_HANDOVER, 2 + REF + persons_hand::NAMED)));
            asks.answered(&mut out, 2, number, if number == 1 { YES } else { NO });
        }
        assert_eq!((out.sent()[1], out.count), ((0x48, call[0], call.len()), 3));
        assert_eq!((out.refused, out.why), (1, Some(c"not_on_every_pc")));
    }

    /// Alone nobody is asked; a player who left is not waited for; an answer that never comes ends the wait.
    #[test]
    fn nobody_waits_for_ever() {
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (CLICK, &[1]), Some(&OFFER), false, 0, 1));
        assert_eq!(out.sent(), [(CLICK, 1, 1)]);
        assert!(asks.send(&mut out, (CLICK, &[2]), Some(&OFFER), false, 0b10, 1));
        asks.step(&mut out, 0b10, 1 + ANSWER_STEPS);
        assert_eq!(out.count, 2);
        asks.step(&mut out, 0, 2 + ANSWER_STEPS);
        assert_eq!(out.sent()[2..], [(CLICK, 2, 1)]);
        assert!(asks.send(&mut out, (CLICK, &[3]), Some(&[8; REF]), false, 0b10, 500));
        asks.step(&mut out, 0b10, 501 + ANSWER_STEPS);
        assert_eq!((out.count, out.why), (4, Some(c"no_answer")));
    }

    /// A mission everybody had can be gone on one PC later: after AGREED_STEPS the question is asked anew.
    #[test]
    fn an_old_answer_does_not_count() {
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (CLICK, &[1]), Some(&OFFER), false, 0b10, 1));
        asks.answered(&mut out, 2, 1, YES);
        assert!(asks.send(&mut out, (CLICK, &[2]), Some(&OFFER), false, 0b10, 1 + AGREED_STEPS));
        assert_eq!(out.sent()[2..], [(CLICK, 2, 1)]);
        assert!(asks.send(&mut out, (CLICK, &[3]), Some(&OFFER), false, 0b10, 2 + AGREED_STEPS));
        assert_eq!(out.sent()[3..], [QUESTION]);
        asks.answered(&mut out, 2, 2, NO);
        assert_eq!((out.count, out.refused), (4, 1));
    }

    /// A joiner who came after the answers is asked too.
    #[test]
    fn a_new_player_is_asked() {
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (CLICK, &[1]), Some(&OFFER), false, 0b10, 1));
        asks.answered(&mut out, 2, 1, YES);
        assert!(asks.send(&mut out, (CLICK, &[1]), Some(&OFFER), false, 0b110, 9));
        assert_eq!(out.sent()[2..], [QUESTION]);
    }

    /// The start of a talk: every PC's conversation must be free, each time; it names nothing and nothing is agreed.
    #[test]
    fn a_talk_asks_every_time() {
        const TALK: (u32, u8, usize) = (0x48, ASK_TALK, 2 + REF);
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (0x49, &[1]), None, true, 0b10, 1));
        asks.own(&mut out, 1, YES);
        asks.answered(&mut out, 2, 1, YES);
        assert_eq!(out.sent(), [TALK, (0x49, 1, 1)]);
        assert!(asks.send(&mut out, (0x49, &[1]), None, true, 0b10, 9));
        asks.answered(&mut out, 2, 2, BUSY);
        assert_eq!((out.sent()[2..].len(), out.refused, out.why), (1, 1, Some(c"conversation_busy")));
        // an answer to a question whose name every PC was known to have still asks for the conversation
        assert!(asks.send(&mut out, (CLICK, &[1]), Some(&OFFER), false, 0b10, 20));
        asks.answered(&mut out, 2, 3, YES);
        assert!(asks.send(&mut out, (0x49, &[19]), Some(&OFFER), true, 0b10, 21));
        assert_eq!(out.sent()[5..], [TALK]);
        // alone nobody is asked
        asks.step(&mut out, 0, 22);
        assert!(asks.send(&mut out, (0x49, &[1]), None, true, 0, 23));
        assert_eq!(out.sent()[6..], [(0x49, 19, 1), (0x49, 1, 1)]);
    }

    /// The asking PC's own no ends its question, whatever the others say later; an action without a question stays.
    #[test]
    fn the_own_pc_answers_too() {
        let (mut asks, mut out) = (Asks::new(), Out::default());
        assert!(asks.send(&mut out, (0x49, &[1]), None, true, 0b10, 1));
        assert!(asks.send(&mut out, (0x48, &[2]), None, false, 0b10, 1));
        asks.own(&mut out, 0, NO); // the second has no question
        assert_eq!(out.refused, 0);
        asks.own(&mut out, 1, BUSY);
        assert_eq!((out.refused, out.sent()[1..].len()), (1, 1));
        asks.answered(&mut out, 2, 1, YES);
        assert_eq!(out.sent()[1..], [(0x48, 2, 1)]);
    }

    /// Two clicks within the same steps, of two players or of one: the first is told yes, the second no, on every PC,
    /// until the first one was applied, was refused, or ANSWER_STEPS passed.
    #[test]
    fn two_talks_at_once() {
        let mut talk = Talk::NONE;
        assert!(talk.take(2, 7, 100));
        assert!(!talk.take(1, 3, 104) && !talk.take(2, 8, 105));
        talk.done(2, Some(8)); // the second question's no
        assert!(!talk.take(1, 4, 106));
        talk.done(2, Some(7));
        assert!(talk.take(1, 5, 107));
        talk.done(2, None);
        assert!(!talk.take(3, 1, 107 + ANSWER_STEPS) && talk.take(3, 1, 108 + ANSWER_STEPS));
        talk.done(3, None);
        assert_eq!(talk, Talk::NONE);
    }
}
