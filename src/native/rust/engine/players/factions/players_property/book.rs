//! The book one PC keeps: the changes nobody has settled yet, by the player whose PC decides them, and the settled values
//! of the last common look. Pure: it knows neither X4 nor the wire.
use super::items::{Item, Sort, THE_HOST};
use super::messages::{LOOK, Message, TOLD};

/// Players, and so companies, at most.
pub(super) const PLAYERS: usize = 8;
/// Changes that wait at once, at most; the oldest is then taken as it is.
const ENTRIES: usize = 256;
/// Values of a common look, at most: of eight companies the money and the standing with about 50 factions (400), and 200
/// wares of every player, the used up ones too.
pub(super) const VALUES: usize = 2000;
/// Steps between two messages of a PC that has something to tell.
const TELL_STEPS: u64 = 5;
/// Steps after which a PC says that it has nothing.
const QUIET_STEPS: u64 = 100;
/// Steps between two common looks.
const LOOK_STEPS: u64 = 200;
/// Messages a PC sends after one, one a step; the next look goes on where they ended.
const LOOK_MESSAGES: u32 = 5;
/// A difference of standing that is only its rounding, in our units.
const ROUNDING: i64 = 1 << 9;

/// One change nobody has settled.
#[derive(Clone, Copy)]
struct Entry {
    /// The step it was made in, as `Book::begin` names it.
    step: u64,
    /// What changed.
    item: Item,
    /// By how much, on this PC.
    amount: i64,
    /// The player whose PC decides it.
    player: u8,
    /// This PC decides it and has told the others.
    told: bool,
}

/// Values to be changed, in order.
#[derive(Clone, Copy)]
pub(super) struct Corrections {
    /// The item and by how much.
    items: [(Item, i64); Self::ROOM],
    /// How many.
    count: usize,
}

impl Corrections {
    /// How many fit; what does not stays in the book for the next message.
    const ROOM: usize = 64;

    /// None.
    pub(super) fn none() -> Self {
        Self { items: [(Item::money(THE_HOST), 0); Self::ROOM], count: 0 }
    }

    /// They.
    pub(super) fn items(&self) -> &[(Item, i64)] {
        &self.items[..self.count]
    }

    /// `by` more for `item`; false when there is no room.
    fn add(&mut self, item: Item, by: i64) -> bool {
        if let Some(known) = self.items[..self.count].iter_mut().find(|known| known.0 == item) {
            known.1 = known.1.wrapping_add(by);
            return true;
        }
        let Some(free) = self.items.get_mut(self.count) else { return false };
        *free = (item, by);
        self.count += 1;
        true
    }

    /// Those that change something.
    fn end(mut self) -> Self {
        let mut kept = 0;
        for at in 0..self.count {
            if self.items[at].1 != 0 {
                self.items[kept] = self.items[at];
                kept += 1;
            }
        }
        self.count = kept;
        self
    }
}

/// What the status row shows.
#[derive(Clone, Copy, Default)]
pub(super) struct Counts {
    /// Changes noted.
    pub(super) noted: u64,
    /// Changes and values of a look given up because the book was full (must stay 0).
    pub(super) full: u64,
    /// Items set because their player's PC said something else.
    pub(super) settled: u64,
    /// Items set to the value named at a common look.
    pub(super) healed: u64,
    /// Messages about a look this PC does not have.
    pub(super) late: u64,
}

/// The book.
#[derive(Clone, Copy)]
pub(super) struct Book {
    /// The unsettled changes, the oldest first.
    entries: [Entry; ENTRIES],
    /// How many.
    count: usize,
    /// The step that runs: changes are made in it.
    now: u64,
    /// The step of this PC's last message.
    told_at: u64,
    /// The step of the last common look, 0 none.
    look: u64,
    /// The settled values at it.
    values: [(Item, i64); VALUES],
    /// How many.
    valued: usize,
    /// The next value this PC sends.
    next: usize,
    /// Messages this PC still sends about it.
    left: u32,
    /// For the status row.
    pub(super) counts: Counts,
}

impl Book {
    /// An empty book.
    pub(super) const fn new() -> Self {
        let item = Item::money(THE_HOST);
        Self {
            entries: [Entry { step: 0, item, amount: 0, player: 0, told: false }; ENTRIES],
            count: 0,
            now: 0,
            told_at: 0,
            look: 0,
            values: [(item, 0); VALUES],
            valued: 0,
            next: 0,
            left: 0,
            counts: Counts { noted: 0, full: 0, settled: 0, healed: 0, late: 0 },
        }
    }

    /// `item` changed by `amount` on this PC, `player`'s PC decides.
    pub(super) fn note(&mut self, player: u8, item: Item, amount: i64) {
        self.counts.noted += 1;
        let now = self.now;
        if let Some(same) = self.entries[..self.count]
            .iter_mut()
            .find(|e| e.step == now && e.player == player && e.item == item && !e.told)
        {
            same.amount = same.amount.wrapping_add(amount);
            return;
        }
        if self.count == ENTRIES {
            self.counts.full += 1;
            self.remove(0);
        }
        self.entries[self.count] = Entry { step: now, item, amount, player, told: false };
        self.count += 1;
    }

    /// Take the entry at `at` out, the others keep their order.
    fn remove(&mut self, at: usize) {
        self.entries.copy_within(at + 1..self.count, at);
        self.count -= 1;
    }

    /// Step `now` begins; the players in `there` (bit k - 1) are in the game. What a player who is not decided stays as
    /// this PC worked it out: from the next look on the host's word holds. A player alone has nobody to tell.
    pub(super) fn begin(&mut self, now: u64, there: u8) {
        if there.count_ones() < 2 {
            self.count = 0;
        }
        let mut at = 0;
        while at < self.count {
            if there >> (self.entries[at].player - 1) & 1 == 0 {
                self.remove(at);
            } else {
                at += 1;
            }
        }
        self.now = now;
    }

    /// What player `me`'s PC has to tell before step `now` begins, None when it is not time.
    pub(super) fn tell(&self, me: u8, now: u64) -> Option<Message> {
        let mut open = self.entries[..self.count].iter().filter(|e| e.player == me && !e.told).peekable();
        let since = now.saturating_sub(self.told_at);
        if since < if open.peek().is_some() { TELL_STEPS } else { QUIET_STEPS } {
            return None;
        }
        let mut message = Message::new(TOLD, now as u32);
        for entry in open {
            message.last &= message.add(entry.item, entry.amount);
        }
        Some(message)
    }

    /// `message` of player `me`'s PC is on its way.
    pub(super) fn told(&mut self, me: u8, message: &Message, now: u64) {
        for entry in &mut self.entries[..self.count] {
            entry.told |= entry.player == me && message.items().iter().any(|(item, _)| *item == entry.item);
        }
        self.told_at = now;
    }

    /// Player `from`'s PC says what it decided before the message's step, on every PC in the same step: what has to
    /// change here, where this PC had worked out something else.
    pub(super) fn settle(&mut self, from: u8, message: &Message) -> Corrections {
        let mut corrections = Corrections::none();
        for &(item, amount) in message.items() {
            corrections.add(item, amount);
        }
        let mut at = 0;
        while at < self.count {
            let entry = self.entries[at];
            let named = message.last || message.items().iter().any(|(item, _)| *item == entry.item);
            let ended = entry.player == from && entry.step < u64::from(message.step) && named;
            if ended && corrections.add(entry.item, entry.amount.wrapping_neg()) {
                self.remove(at);
            } else {
                at += 1;
            }
        }
        let corrections = corrections.end();
        self.counts.settled += corrections.items().len() as u64;
        corrections
    }

    /// Whether every PC looks at its values before step `now`.
    pub(super) fn looks(now: u64) -> bool {
        now != 0 && now.is_multiple_of(LOOK_STEPS)
    }

    /// The look before step `now` begins; `value` then gets everything this PC has.
    pub(super) fn look(&mut self, now: u64) {
        self.look = now;
        self.valued = 0;
        self.left = LOOK_MESSAGES;
    }

    /// This PC's `value` of `item` at the look: kept without what nobody has settled.
    pub(super) fn value(&mut self, item: Item, value: i64) {
        let open = self.entries[..self.count]
            .iter()
            .filter(|e| e.item == item)
            .fold(0i64, |sum, e| sum.wrapping_add(e.amount));
        if let Some(free) = self.values.get_mut(self.valued) {
            *free = (item, value.wrapping_sub(open));
            self.valued += 1;
        } else {
            self.counts.full += 1;
        }
    }

    /// Player `me`'s next message about the last look, with the value to go on at after it; None when they are out.
    pub(super) fn look_tells(&self, me: u8) -> Option<(Message, usize)> {
        if self.left == 0 {
            return None;
        }
        let mine = |from: usize| {
            let values = self.values[..self.valued].iter().enumerate().skip(from);
            values.filter(move |(_, (item, _))| item.speaker() == me)
        };
        let from = if mine(self.next).next().is_some() { self.next } else { 0 };
        let mut message = Message::new(LOOK, self.look as u32);
        for (at, &(item, value)) in mine(from) {
            if !message.add(item, value) {
                return Some((message, at));
            }
        }
        (!message.items().is_empty()).then_some((message, self.valued))
    }

    /// A message about the look is on its way, the next goes on at `next`.
    pub(super) fn look_told(&mut self, next: usize) {
        (self.next, self.left) = if next < self.valued { (next, self.left - 1) } else { (0, 0) };
    }

    /// The settled values another PC names at a look, on every PC: what has to change here. (On that PC itself nothing
    /// does.) A ware this PC never saw is none of it; but when its look was full, it may be one that did not fit.
    pub(super) fn heal(&mut self, message: &Message) -> Corrections {
        let mut corrections = Corrections::none();
        if self.look == 0 || message.step != self.look as u32 {
            self.counts.late += 1;
            return corrections;
        }
        for &(item, value) in message.items() {
            let known = self.values[..self.valued].iter_mut().find(|own| own.0 == item);
            let own = match known {
                Some(own) => core::mem::replace(&mut own.1, value),
                None if item.sort == Sort::Ware && self.valued < VALUES => 0,
                None => continue,
            };
            let by = value.wrapping_sub(own);
            if item.sort != Sort::Standing || by.abs() > ROUNDING {
                corrections.add(item, by);
            }
        }
        let corrections = corrections.end();
        self.counts.healed += corrections.items().len() as u64;
        corrections
    }
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;
