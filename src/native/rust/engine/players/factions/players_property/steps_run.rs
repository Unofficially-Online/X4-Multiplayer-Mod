//! The book in the game: once a step what this PC tells, and the messages as they are applied, on every PC in the same step.
use x4::sync::SrwLock;
use x4::{Cell, Row, perf_hooks};

use super::book::{Book, Corrections};
use super::items::Item;
use super::messages::{LOOK, Message};
use super::{doors, gains, inventory, world};

/// Puts an event into this PC's input; false when it had no room.
type Push<'a> = &'a dyn Fn(&[u8]) -> bool;

/// The mode of `X4MP_SPLIT_ATTENTION` in which every PC works out its own player's surroundings only.
const SECTOR_LOADING: u32 = 2;

/// This PC's book (one).
static BOOK: Cell<[Book; 1]> = Cell::new([const { Book::new() }; 1]);
/// It is written by any thread on which a company is paid.
static LOCK: SrwLock = SrwLock::new();

/// Messages this PC sent, messages applied, items of them that could not be set here (must stay 0).
static MESSAGES: Cell<[u64; 3]> = Cell::new([0; 3]);

/// The book, for this thread alone.
fn with_book<R>(body: impl FnOnce(&mut Book) -> R) -> R {
    LOCK.with_exclusive(|| BOOK.with_mut(|book| body(&mut book[0])))
}

/// Whether the players' property needs this at all.
fn on() -> bool {
    perf_hooks::satt_mode() == SECTOR_LOADING
}

/// `item` changed by `more` in the step that runs; player `decides`' PC decides.
pub(super) fn note(decides: u8, item: Item, more: i64) {
    with_book(|book| book.note(decides, item, more));
}

/// Once a step, before the step's world moves: player `me`'s PC, the players in the game (bit k - 1), the step. `push`
/// puts an event into this PC's input, None while it takes none.
pub(crate) fn step(me: u32, there: u8, now: u64, push: Option<Push<'_>>) {
    if !on() || !doors::ensure() {
        return;
    }
    world::refresh();
    doors::set_there(there);
    let own = (1..=8).contains(&me) && there >> (me - 1) & 1 == 1;
    inventory::changes(there, |item, more| note(item.owner, item, more));
    gains::changes(now, |item| {
        if own {
            note(me as u8, item, 1);
        }
    });
    if Book::looks(now) {
        with_book(|book| book.look(now));
        // X4 is asked without our lock: it may hold one of its own while it pays, and then waits for ours
        let value = |item, value| with_book(|book| book.value(item, value));
        world::values().for_each(|(item, has)| value(item, has));
        inventory::values(value);
    }
    if let Some(push) = push.filter(|_| own && there.count_ones() > 1) {
        tell(me as u8, now, push);
    }
    with_book(|book| book.begin(now, there));
}

/// At most one message of this PC.
fn tell(me: u8, now: u64, push: Push<'_>) {
    if let Some(message) = with_book(|book| book.tell(me, now)) {
        if send(&message, push) {
            with_book(|book| book.told(me, &message, now));
        }
    } else if let Some((message, next)) = with_book(|book| book.look_tells(me))
        && send(&message, push)
    {
        with_book(|book| book.look_told(next));
    }
}

/// `message` into this PC's input; false when it had no room.
fn send(message: &Message, push: Push<'_>) -> bool {
    let (bytes, length) = message.bytes();
    let is_sent = push(&bytes[..length]);
    MESSAGES.set_at(0, MESSAGES.at(0) + u64::from(is_sent));
    is_sent
}

/// The message in `data` when player `from` may send it.
fn read(from: u32, data: &[u8]) -> Option<Message> {
    let from = u8::try_from(from).ok().filter(|from| (1..=8).contains(from))?;
    Message::read(data).filter(|message| message.is_from(from))
}

/// Whether player `from` may send `data`.
pub(crate) fn is_valid(from: u32, data: &[u8]) -> bool {
    on() && read(from, data).is_some()
}

/// Player `from`'s message at its step, on every PC; what it did in `row` (the UI replay redraws no open menu for a text
/// that begins with "known "). False when it cannot be one.
pub(crate) fn apply(from: u32, data: &[u8], row: &mut Row<'_>) -> bool {
    let Some(message) = read(from, data) else { return false };
    let mut corrections = Corrections::none();
    if doors::are_ours() {
        corrections = with_book(|book| {
            if message.kind == LOOK { book.heal(&message) } else { book.settle(from as u8, &message) }
        });
        MESSAGES.set_at(1, MESSAGES.at(1) + 1);
    }
    let failed = corrections.items().iter().filter(|&&(item, by)| !world::change(item, by)).count();
    MESSAGES.set_at(2, MESSAGES.at(2) + failed as u64);
    row.append_text(if message.kind == LOOK { "known Look(" } else { "known Told(" });
    row.append_uint(message.step).append_text(",").append_uint(message.items().len() as u32);
    row.append_text(")=").append_uint(corrections.items().len() as u32);
    if failed != 0 {
        row.append_text(" failed=").append_uint(failed as u32);
    }
    if let Some((item, by)) = corrections.items().first() {
        row.append_text(" first=").append_uint(u32::from(item.owner)).append_text(":");
        row.append_uint(item.sort as u32).append_text(":");
        row.append_hex(item.key).append_text(":").append_i64(*by);
    }
    true
}

/// A new world: every PC has the host's, nothing is unsettled.
pub(crate) fn forget() {
    LOCK.with_exclusive(|| BOOK.fill(Book::new()));
    MESSAGES.fill(0);
    world::forget();
    inventory::forget();
    gains::forget();
}

/// The status row's fields: the doors; messages sent and applied; changes noted; items set to what their player's PC said
/// and to what was named at a look; given up in a full book, looks missed, items that could not be set here and inventories
/// that could not be read (these four must stay 0 but for a late join).
pub(crate) fn fields(row: &mut Row<'_>) {
    if !on() {
        return;
    }
    let counts = with_book(|book| book.counts);
    row.key("property").append_uint(doors::state());
    let shown = [
        MESSAGES.at(0),
        MESSAGES.at(1),
        counts.noted,
        counts.settled,
        counts.healed,
        counts.full,
        counts.late,
        MESSAGES.at(2),
    ];
    for count in shown {
        row.append_text("/").append_u64(count);
    }
    inventory::fields(row);
}
