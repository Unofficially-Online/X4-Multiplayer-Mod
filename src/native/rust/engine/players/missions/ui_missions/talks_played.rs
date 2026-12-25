//! Tests only: the question before a talk (asks_run) and the rule in it (talks_verify) played through with dynamic
//! sector loading on. Two to four PCs, each with its own Asks, Talk and conversation; players who click again within a
//! second; people every PC has, people on the clicking player's PC alone, and calls that ask something; in every talk
//! with a person the player hires them. Whatever is clicked, a talk with a person every PC has runs on every PC or on
//! none, and every PC has paid the same.
//! What it guards (24 Dec, found by such a model): a player's second click passed the question while the first talk,
//! with a person only that PC had, had not begun, and started on the other PCs alone; and a hire paid on one PC.
//! Asks, Talk and verify_choice are the DLL's own; who has the conversation is told here as conversation_owner's
//! owner_take does it.
extern crate std;

use std::vec;
use std::vec::Vec;

use x4::lockstep::mix;

use super::asks_run::{Asks, Talk, Wire, answer};
use super::c_api::{OP_CONVERSATION, OP_MISSION};
use super::talks_verify::{CANCEL, verify_choice};
use super::types::{
    ALONE, ASK_PERSON, ASK_TALK, BUSY, C_ANSWER, C_CANCEL, C_SELECT, C_START, CODEC_NUMBER, CODEC_ONE, HAVE,
    REF, YES,
};

/// Whom a click talks to: a person on the clicking player's PC alone.
const LOCAL: u8 = 0;
/// A person every PC has.
const COMMON: u8 = 1;
/// A call's question, answered: its conversation may begin or not, the same on every PC.
const CALL: u8 = 2;
/// Steps a start holds the conversation while nothing begins (conversation_owner's GRACE).
const START_HOLD: u64 = 150;
/// Steps an answer holds it (ANSWER_GRACE).
const ANSWER_HOLD: u64 = 30;
/// Steps of a game; the last click comes before the last third.
const STEPS: u64 = 1500;

/// An event on its way: every PC applies it at `at`.
struct Event {
    /// The step.
    at: u64,
    /// The slot it comes from.
    slot: u32,
    /// The replay op.
    op: u32,
    /// The bytes.
    data: Vec<u8>,
}

/// The way out of one PC.
struct Out<'a> {
    /// The events of all PCs.
    wire: &'a mut Vec<Event>,
    /// This PC's slot.
    slot: u32,
    /// The step its events are applied at.
    at: u64,
}

impl Wire for Out<'_> {
    fn push(&mut self, op: u32, data: &[u8]) -> bool {
        self.wire.push(Event { at: self.at, slot: self.slot, op, data: data.to_vec() });
        true
    }
    fn refuse(&mut self, _op: u32, _data: &[u8], _why: &'static core::ffi::CStr) {}
}

/// A click as it travels: whom, its number, the steps its talk takes (0: none begins).
#[derive(Clone, Copy)]
struct Click {
    /// LOCAL, COMMON or CALL.
    whom: u8,
    /// The clicks' count.
    id: u16,
    /// The steps the talk takes.
    lasts: u16,
}

impl Click {
    /// The event.
    fn data(self) -> [u8; 6] {
        let (id, lasts) = (self.id.to_le_bytes(), self.lasts.to_le_bytes());
        [if self.whom == CALL { C_ANSWER } else { C_START }, self.whom, id[0], id[1], lasts[0], lasts[1]]
    }

    /// The click of an event.
    fn of(data: &[u8]) -> Self {
        Self {
            whom: data[1],
            id: u16::from_le_bytes([data[2], data[3]]),
            lasts: u16::from_le_bytes([data[4], data[5]]),
        }
    }

    /// The person's reference, None for a call: the question names them.
    fn person(self) -> Option<[u8; REF]> {
        (self.whom != CALL).then(|| [self.whom + 1; REF])
    }
}

/// One PC.
struct Pc {
    /// Its player's slot.
    slot: u32,
    /// Its player's waiting clicks.
    asks: Asks,
    /// Who asked for the conversation last.
    talk: Talk,
    /// The conversation's owner, 0 nobody.
    owner: u32,
    /// The step the owner took it.
    taken: u64,
    /// The steps the owner may keep it while nothing begins.
    hold: u64,
    /// The owner's talk has begun.
    begun: bool,
    /// X4's conversation runs until this step, 0 none.
    until: u64,
    /// Talks X4 begins at a step: the step, how long, and whether there is somebody to hire.
    starts: Vec<(u64, u64, bool)>,
    /// The slot whose next click names a person whom not every PC has (next_alone).
    next_alone: u32,
    /// The owner's talk is with such a person (alone).
    alone: bool,
    /// The step this PC's player clicks 'hire' in the talk that runs, 0 never.
    hire_at: u64,
    /// The fees paid here.
    paid: u32,
    /// The hires refused before they went out.
    refused: u32,
    /// The slot of the last click that was applied, and its step (clicked_since).
    click: (u32, u64),
    /// The rule before the cure: a player's own second question is asked anew, and the own take counts as free.
    before: bool,
}

impl Pc {
    /// X4's conversation is idle.
    fn idle(&self) -> bool {
        self.until == 0
    }

    /// The conversation is `slot`'s and nothing began yet (own_again).
    fn own_again(&self, slot: u32) -> bool {
        self.owner == slot && !self.begun && self.idle()
    }

    /// A question finds the conversation free (free).
    fn free(&self, slot: u32) -> bool {
        self.owner == 0 && self.idle() || self.before && self.own_again(slot)
    }

    /// The apply of a start or an answer takes the conversation for `slot` (take_for).
    fn take(&mut self, slot: u32, step: u64, hold: u64) -> bool {
        if !(self.owner == 0 && self.idle() || self.own_again(slot)) {
            return false;
        }
        (self.owner, self.begun, self.taken, self.hold) = (slot, false, step, hold);
        true
    }

    /// The apply of a click for the conversation: the click, and whether its talk runs here.
    fn begin(&mut self, slot: u32, step: u64, click: Click, lag: u64) -> Option<(Click, bool)> {
        self.click = (slot, step); // applied, also where the person is not
        let alone = self.next_alone == slot;
        self.next_alone = 0;
        if click.whom == LOCAL && slot != self.slot {
            return None;
        }
        let ran = self.take(slot, step, if click.whom == CALL { ANSWER_HOLD } else { START_HOLD });
        if ran {
            self.alone = alone;
            if click.lasts != 0 {
                self.starts.push((step + lag, u64::from(click.lasts), click.whom != CALL));
            }
        }
        Some((click, ran))
    }

    /// An event of any PC, at its step (sends_push's asked and answered, the replay core's apply). The action's click
    /// and whether it ran here.
    fn apply(&mut self, event: &Event, wire: &mut Vec<Event>, delay: u64, lag: u64) -> Option<(Click, bool)> {
        let (step, slot) = (event.at, event.slot);
        let mut out = Out { wire, slot: self.slot, at: step + delay };
        if event.op == OP_CONVERSATION {
            let running = self.owner == slot && !self.idle();
            match event.data[0] {
                C_SELECT if running => self.paid += 1,
                C_CANCEL if running => self.until = step,
                C_START | C_ANSWER => return self.begin(slot, step, Click::of(&event.data), lag),
                _ => {} // not the owner's
            }
            return None;
        }
        if event.data[0] == HAVE {
            let (asker, number, have) = (u32::from(event.data[1]), event.data[2], event.data[3]);
            if have == ALONE {
                if (self.talk.slot, self.talk.number) == (asker, number) {
                    self.next_alone = asker;
                }
            } else if have != YES {
                self.talk.done(asker, Some(number));
            }
            if asker == self.slot {
                self.asks.answered(&mut out, slot, number, have);
            }
            return None;
        }
        assert!(event.op == OP_MISSION && matches!(event.data[0], ASK_TALK | ASK_PERSON));
        let number = event.data[1];
        if self.before && self.talk.slot == slot {
            self.talk = Talk::NONE;
        }
        let first = self.talk.take(slot, number, step);
        if first {
            self.next_alone = 0;
        }
        let away = event.data[0] == ASK_PERSON && event.data[2] == LOCAL + 1 && slot != self.slot;
        let have = match (first && self.free(slot), away) {
            (false, _) => BUSY,
            (true, true) => ALONE,
            (true, false) => YES,
        };
        if slot == self.slot {
            self.asks.own(&mut out, number, have);
        } else {
            out.push(OP_MISSION, &answer(slot, number, have));
        }
        None
    }

    /// This PC's player clicks 'hire' (sends_push's send): out it goes, or the talk ends in its place.
    fn hire(&mut self, wire: &mut Vec<Event>, others: u8, step: u64, delay: u64) {
        let mut choice = [C_SELECT, CODEC_ONE, CODEC_NUMBER, 0, 0, 0, 0, 0, 0, 0, 0];
        choice[3..].copy_from_slice(&2f64.to_le_bytes());
        let may = self.before
            || !self.alone
            || verify_choice(&choice, |_, out| {
                out[..6].copy_from_slice(b"g_hire");
                Some(6)
            });
        self.refused += u32::from(!may);
        let data = if may { &choice[..] } else { &CANCEL[..] };
        let mut out = Out { wire, slot: self.slot, at: step + delay };
        self.asks.send(&mut out, (OP_CONVERSATION, data), None, false, others, step);
    }

    /// The rest of a step: X4 begins and ends talks, the owner is kept or let go (conversation_owner's frame).
    fn step(&mut self, wire: &mut Vec<Event>, others: u8, step: u64, delay: u64) {
        while let Some(at) = self.starts.iter().position(|(from, ..)| *from <= step) {
            let (_, lasts, hires) = self.starts.remove(at);
            if self.idle() {
                self.until = step + lasts;
                self.hire_at = if hires && self.owner == self.slot { step + lasts / 2 } else { 0 };
            }
        }
        if self.hire_at == step && !self.idle() {
            self.hire(wire, others, step, delay);
        }
        if step >= self.until {
            self.until = 0;
        }
        if self.owner != 0 {
            if !self.idle() {
                self.begun = true;
            } else if self.begun || step > self.taken + self.hold {
                (self.owner, self.begun) = (0, false);
            }
        }
        if self.click.1 > self.talk.step {
            self.talk.done(self.click.0, None);
        }
        self.asks.step(&mut Out { wire, slot: self.slot, at: step + delay }, others, step);
    }
}

/// Draws from a seed.
struct Dice(u64);

impl Dice {
    /// 0 up to `below`, without it.
    fn roll(&mut self, below: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix(self.0) % below
    }
}

/// What came of a game's clicks.
#[derive(Default)]
struct Played {
    /// Talks with a person or a call every PC has: on every PC.
    everywhere: u32,
    /// On some PCs and not on others.
    parted: u32,
    /// Talks with a person only one PC has.
    alone: u32,
    /// Hires paid, on the first PC.
    paid: u32,
    /// Hires refused before they went out.
    refused: u32,
    /// Games after which the PCs have not paid the same.
    unequal: u32,
}

/// One game: `players` PCs, clicks at random steps, often two or three within a second; `before`: without the cure.
fn play(seed: u64, players: u32, before: bool) -> Played {
    let mut dice = Dice(mix(seed));
    let (delay, lag) = (4 + dice.roll(7), dice.roll(3));
    let mut clicks: Vec<(u64, u32, Click)> = Vec::new();
    for _ in 0..14 {
        let mut step = 1 + dice.roll(STEPS * 2 / 3);
        for _ in 0..=dice.roll(3) {
            let whom = [LOCAL, COMMON, CALL][dice.roll(3) as usize];
            let lasts = if whom == CALL && dice.roll(2) == 0 { 0 } else { 5 + dice.roll(250) as u16 };
            let slot = 1 + dice.roll(u64::from(players)) as u32;
            clicks.push((step, slot, Click { whom, id: clicks.len() as u16, lasts }));
            step += 1 + dice.roll(35);
        }
    }
    let pc = |slot| Pc {
        slot,
        asks: Asks::new(),
        talk: Talk::NONE,
        owner: 0,
        taken: 0,
        hold: 0,
        begun: false,
        until: 0,
        starts: Vec::new(),
        next_alone: 0,
        alone: false,
        hire_at: 0,
        paid: 0,
        refused: 0,
        click: (0, 0),
        before,
    };
    let mut pcs: Vec<Pc> = (1..=players).map(pc).collect();
    let mut wire: Vec<Event> = Vec::new();
    let mut ran = vec![0u32; clicks.len()];
    let mut met = vec![false; clicks.len()];
    let all = (1u8 << players) - 1;
    for step in 1..STEPS {
        for (_, slot, click) in clicks.iter().filter(|(at, ..)| *at == step) {
            let mut out = Out { wire: &mut wire, slot: *slot, at: step + delay };
            let others = all & !(1 << (slot - 1));
            pcs[*slot as usize - 1].asks.send(
                &mut out,
                (OP_CONVERSATION, &click.data()),
                click.person().as_ref(),
                true,
                others,
                step,
            );
        }
        let (mut now, later): (Vec<Event>, Vec<Event>) = wire.drain(..).partition(|event| event.at == step);
        wire = later;
        now.sort_by_key(|event| event.slot); // stable: every PC applies them in this order
        for pc in &mut pcs {
            for event in &now {
                if let Some((click, here)) = pc.apply(event, &mut wire, delay, lag) {
                    met[usize::from(click.id)] = true;
                    ran[usize::from(click.id)] += u32::from(here);
                }
            }
            let others = all & !(1 << (pc.slot - 1));
            pc.step(&mut wire, others, step, delay);
        }
    }
    let mut played = Played {
        paid: pcs[0].paid,
        refused: pcs.iter().map(|pc| pc.refused).sum(),
        unequal: u32::from(pcs.iter().any(|pc| pc.paid != pcs[0].paid)),
        ..Played::default()
    };
    for (_, _, click) in &clicks {
        let id = usize::from(click.id);
        match (click.whom, ran[id]) {
            (LOCAL, n) => played.alone += n,
            (_, n) if n == players => played.everywhere += 1,
            (_, 0) => {}
            _ => played.parted += 1,
        }
        assert!(met[id] || ran[id] == 0);
    }
    played
}

/// No click of anybody begins a talk on some PCs and not on others, or is paid on some and not on others; and the
/// talks do begin, and people are hired.
#[test]
fn a_talk_begins_on_every_pc_or_on_none() {
    for players in 2..=4 {
        let mut all = Played::default();
        for seed in 0..300 {
            let one = play(seed, players, false);
            assert_eq!(one.parted, 0, "{players} players, game {seed}: a talk runs on some PCs only");
            assert_eq!(one.unequal, 0, "{players} players, game {seed}: a hire was paid on some PCs only");
            all.everywhere += one.everywhere;
            all.alone += one.alone;
            all.paid += one.paid;
            all.refused += one.refused;
        }
        // far fewer would mean that nearly every click is refused
        assert!(all.everywhere > 300 && all.alone > 150, "{} and {}", all.everywhere, all.alone);
        assert!(all.paid > 100 && all.refused > 100, "{} and {}", all.paid, all.refused);
    }
}

/// The model sees the faults it was made for: without the cure talks run on some PCs only, and so are hires paid.
#[test]
fn without_the_cure_talks_part() {
    let games = (0..300).map(|seed| play(seed, 2, true));
    let (parted, unequal) = games.fold((0, 0), |sum, one| (sum.0 + one.parted, sum.1 + one.unequal));
    assert!(parted > 0 && unequal > 0, "{parted} and {unequal}");
}
