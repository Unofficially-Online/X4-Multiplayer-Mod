//! The game's side: once a step the floors and what this PC tells, and the messages as they are applied, on every PC in
//! the same step.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::{Cell, Row, perf_hooks};

use super::asked;
use super::message::Message;
use super::world::{self, End};
use crate::players::slots::pilot_death;

/// Puts an event into this PC's input; false when it had no room.
type Push<'a> = &'a dyn Fn(&[u8]) -> bool;

/// The mode of `X4MP_SPLIT_ATTENTION` in which every PC works out its own player's surroundings only.
const SECTOR_LOADING: u32 = 2;
/// Players at most.
const PLAYERS: usize = 8;
/// Steps after which a loss is told again when nothing came of it.
const AGAIN: u64 = 120;

/// What this PC has to tell and has told.
#[derive(Clone, Copy)]
struct Tells {
    /// The last message, and the step it was told in.
    last: Option<(Message, u64)>,
    /// The end of this player's spacesuit, not told yet.
    suit: Option<Message>,
}

impl Tells {
    /// Nothing.
    const NONE: Self = Self { last: None, suit: None };

    /// Whether `message` has to go out in step `now`: a new one at once, the same one again after a while.
    fn is_due(&self, message: Message, now: u64) -> bool {
        self.last.is_none_or(|(last, told)| last != message || now.saturating_sub(told) >= AGAIN)
    }

    /// The end of the spacesuit, seen again and again until it comes: only the first counts.
    fn suit_ends(&mut self, message: Message, now: u64) {
        let known =
            matches!(self.last, Some((Message::Suit { .. }, told)) if now.saturating_sub(told) < AGAIN);
        if self.suit.is_none() && !known {
            self.suit = Some(message);
        }
    }
}

/// X4's function is the one we know: 0 not asked, 1 yes, 2 no.
static KNOWN: AtomicU32 = AtomicU32::new(0);
/// This PC's player; 0 while fewer than two play.
static ME: AtomicU32 = AtomicU32::new(0);
/// The ships that have our floor, player k's at k - 1, by runtime ID.
static HELD: Cell<[u64; PLAYERS]> = Cell::new([0; PLAYERS]);
/// What this PC tells (one).
static TELLS: Cell<[Tells; 1]> = Cell::new([Tells::NONE; 1]);
/// Messages sent; ships ended, gone already, left whole (must stay 0); spacesuits ended, not to be ended.
static COUNTS: Cell<[u64; 6]> = Cell::new([0; 6]);

/// Whether this is needed at all.
fn on() -> bool {
    perf_hooks::satt_mode() == SECTOR_LOADING
}

/// Whether X4's function is the one we know.
fn is_known() -> bool {
    if KNOWN.load(Relaxed) == 0 {
        KNOWN.store(if world::is_known() { 1 } else { 2 }, Relaxed);
    }
    KNOWN.load(Relaxed) == 1
}

/// Once a step, before the step's world moves: player `me`'s PC, the players in the game (bit k - 1), the step. `push`
/// puts an event into this PC's input, None while it takes none.
pub(crate) fn step(me: u32, there: u8, now: u64, push: Option<Push<'_>>) {
    if !on() {
        return;
    }
    let several = there.count_ones() > 1 && is_known();
    ME.store(if several { me } else { 0 }, Relaxed);
    let mut down = None;
    for player in 1..=PLAYERS as u32 {
        let there = several && there >> (player - 1) & 1 == 1;
        let ship = if there { world::ship_of(player) } else { None };
        let runtime = ship.map_or(0, |(_, runtime)| runtime);
        let at = player as usize - 1;
        if HELD.at(at) != 0 && HELD.at(at) != runtime {
            world::let_go_of(HELD.at(at));
        }
        HELD.set_at(at, runtime);
        let Some((ship, runtime)) = ship else { continue };
        world::hold(ship);
        asked::stands();
        if player == me {
            down = world::is_down(ship, runtime);
        }
    }
    let lost = down.map(|(ship, killer, method)| Message::Lost { ship, killer, method });
    let suit = TELLS.at(0).suit;
    if let (Some(message), Some(push)) = (suit.or(lost), push) {
        tell(message, now, push);
    }
}

/// Tells `message`, when it is due.
fn tell(message: Message, now: u64, push: Push<'_>) {
    if !TELLS.at(0).is_due(message, now) {
        return;
    }
    let (bytes, length) = message.bytes();
    if push(&bytes[..length]) {
        TELLS.set_at(0, Tells { last: Some((message, now)), suit: None });
        COUNTS.bump_at(0);
    }
}

/// Player `player`'s spacesuit is at its end on this PC, by X4's `method`, and should end in step `due`. None: this PC
/// does as ever. Else its player's own PC tells everybody, and the answer is whether this is that PC.
pub(crate) fn suit_ends(player: u32, due: u64, method: u32, now: u64) -> Option<bool> {
    let me = ME.load(Relaxed);
    if !on() || me == 0 {
        return None;
    }
    if player == me {
        TELLS.with_mut(|tells| tells[0].suit_ends(Message::Suit { due: due as u32, method }, now));
    }
    Some(player == me)
}

/// Whether player `from` may send `data`.
pub(crate) fn is_valid(from: u32, data: &[u8]) -> bool {
    on() && (1..=PLAYERS as u32).contains(&from) && Message::read(data).is_some()
}

/// Player `from`'s message at its step `now`, on every PC. What it did in `row` (the UI replay redraws no open menu for a
/// text that begins with "known "). False when it cannot be one.
pub(crate) fn apply(from: u32, data: &[u8], now: u64, row: &mut Row<'_>) -> bool {
    let Some(message) = Message::read(data).filter(|_| is_valid(from, data)) else { return false };
    match message {
        Message::Lost { ship, killer, method } => {
            let end = world::end(ship, killer, method);
            COUNTS.bump_at(1 + end as usize);
            row.append_text("known Lost(").append_hex_u64(ship).append_text(",").append_hex_u64(killer);
            row.append_text(",").append_uint(method).append_text(")=").append_text(match end {
                End::Down => "down",
                End::Gone => "gone",
                End::Whole => "whole",
            });
        }
        Message::Suit { due, method } => {
            // the message may be later than its step: then the next one, on every PC
            let due = u64::from(due).max(now + 1);
            let ends = pilot_death::suit_die(from, due, method, false);
            COUNTS.bump_at(if ends { 4 } else { 5 });
            row.append_text("known Suit(").append_u64(due).append_text(",").append_uint(method);
            row.append_text(if ends { ")=ends" } else { ")=no" });
        }
    }
    true
}

/// Takes all our floors away: X4 is about to write a save, or the session ends. The next step puts them back.
pub(crate) fn lift() {
    for held in HELD.get() {
        if held != 0 {
            world::let_go_of(held);
        }
    }
    HELD.fill(0);
}

/// The gate stops: no floor of ours is left, and X4 has its function back.
pub(crate) fn restore() -> bool {
    lift();
    asked::restore()
}

/// A new world: no floor of ours is in it, nothing is told.
pub(crate) fn forget() {
    HELD.fill(0);
    TELLS.fill(Tells::NONE);
    COUNTS.fill(0);
    ME.store(0, Relaxed);
}

/// The status row's fields: X4's function is known (1); messages sent; ships ended by a message, gone here already, left
/// whole (must stay 0); spacesuits ended, not to be ended.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !on() {
        return;
    }
    row.key("ships_lost").append_uint(KNOWN.load(Relaxed));
    for count in COUNTS.get() {
        row.append_text("/").append_u64(count);
    }
    asked::fields(row);
}

/// What session/join asks before X4 writes a save.
mod to_c {
    x4::c_api_function! { [] x4lost lift() = super::lift() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A loss goes out at once, and again when nothing came of it; another ship's at once.
    #[test]
    fn a_loss_is_told_until_it_comes() {
        let lost = |ship| Message::Lost { ship, killer: 0, method: 8 };
        let mut tells = Tells::NONE;
        assert!(tells.is_due(lost(5), 100));
        tells.last = Some((lost(5), 100));
        assert!(!tells.is_due(lost(5), 101) && !tells.is_due(lost(5), 219));
        assert!(tells.is_due(lost(5), 220) && tells.is_due(lost(6), 101));
    }

    /// The watch over a spacesuit sees its end every second until it comes: one message.
    #[test]
    fn a_suit_ends_once() {
        let suit = |due| Message::Suit { due, method: 15 };
        let mut tells = Tells::NONE;
        tells.suit_ends(suit(115), 100);
        tells.suit_ends(suit(145), 130);
        assert_eq!(tells.suit, Some(suit(115)));
        tells = Tells { last: Some((suit(115), 101)), suit: None };
        tells.suit_ends(suit(145), 130);
        assert_eq!(tells.suit, None);
        tells.suit_ends(suit(245), 230);
        assert_eq!(tells.suit, Some(suit(245)));
    }

    /// With sector loading off (as here) nothing is told, taken or shown, and a suit ends as ever.
    #[test]
    fn off_nothing_happens() {
        let push = |_: &[u8]| -> bool { panic!("told") };
        step(1, 0b11, 7, Some(&push));
        assert_eq!(suit_ends(1, 22, 15, 7), None);
        assert!(!is_valid(1, &Message::Suit { due: 22, method: 15 }.bytes().0[..6]));
        let mut text = [0; 32];
        fields(&mut Row::begin(&mut text));
        assert_eq!(text[0], 0);
    }
}
