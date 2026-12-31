//! AN ORDER GIVEN WHILE ITS SHIP'S ORDERS WERE ON THEIR WAY. A ship crosses a border, or its sector goes to another owner: the
//! owner writes down its orders, and 8 to 12 steps later every PC takes away those it has and makes the owner's
//! (`orders::rebuild`). What a player's click or a mission gave the ship in between was taken away with the others and stood
//! in no list: gone on every PC, and nobody heard of it (READING; no game has shown it).
//!
//! So the owner looks, before it takes its own away, for orders all PCs know that are not in its list: those were given since.
//! It tells them once more in a record of their own (`records::NEWER`), as they are now, and in that record's step every PC
//! gives them to the ship, as a click does: one that stood before others goes before as many, one by default takes the place
//! of the other, and the rest go behind. When nothing but such orders was left, the ship had been told to do this INSTEAD, as
//! by a plain click in the map: then those from the list go, but for one with a deal or a building task, or one that has come
//! to a point from which X4 lets nobody take it.
//! The owner alone tells, so whatever its pilot did with them meanwhile, every PC gets the same. One that is done by then is
//! not told again.
//!
//! `sown_oa_again` counts these orders and `sown_oa_steps_max` how long after the owner's word they were given again: equal
//! on every PC, as `sown_oa_instead` and `sown_oa_sum`. 0 in `_unsent`, `_full` and `_lost`. `_told`, `_missing` and
//! `_planned` are each PC's own.
//! What was called off in that time, all of a ship's orders at once, does not come back (`called_off`); one that was called off
//! by itself does, and has to be called off once more.
//! Not covered: the order has a new number: a mission that kept the old one finds it gone. Of two clicks in less than half a second, both behind the
//! owner's word and the second in the very step the list is made anew in, the second is lost when the first said instead. And
//! a ship everybody works out that is put once more (`mend`): what its own pilot gave it since is not to be told from what
//! others did.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{ai_order, controllable};
use x4::{Address, Cell, Row, gate, lockstep};

use super::events::count;
use super::orders::{self, DEFAULT, Head, LAST, Links, Name, READY, X4};
use super::records::{self, Numbers};
use super::values::{Reader, Writer};
use super::wanted::{as_its, x4s};
use super::{Decides, built, decides, launched, leave, local, numbers, pieces};

/// X4 moves an order of a queue to another place and lets it begin: the queue, from where, to where, whether it may begin,
/// whether those before it may, too, 1: only look, and the place of the order at work, all ones: X4 knows it. 0: it can not.
pub(super) type MoveFn = extern "C" fn(Address, u64, u64, u8, u8, u8, u64) -> u64;
/// X4 tells the ship's pilot that an order is ready.
pub(super) type ReadyFn = extern "C" fn(Address);
/// See `MoveFn`
const MOVE: u32 = 0x107_ec60;
/// and `ReadyFn`.
const TELL_READY: u32 = 0x107_a1f0;
/// They with the SHA-256 of their first 16 bytes; `trade::sites` looks at them.
pub(super) const CALLED: [(u32, &CStr); 2] = [
    (MOVE, c"d8ca0afae8e2916a5913f8d79060b0394a1ba7e9dbbad30c7d66e5d8d9b16b8a"),
    (TELL_READY, c"154af8165075b29b958930658c7eb38f4c9058a1b276f7a7cc0f44a4760de7bf"),
];

/// Words of all ships that wait for the end of the step, at most.
const ROOM: usize = 1 << 13;
/// Such orders of one ship, at most.
const MOST: usize = 16;
/// Orders of a ship's queue that are looked at, at most.
const QUEUE: usize = 128;
/// An order that is whole and waits for the word to begin.
const WHOLE: u32 = 3;
/// Of the random words, "X4LORDAG".
const DOMAIN: u64 = 0x5834_4c4f_5244_4147;

/// Where an order goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Goes {
    /// Behind so many of those it is not told with, from the one at work on.
    Behind(u32),
    /// Behind all others.
    Last,
    /// Where the ship looks when it has none.
    Default,
}

impl Goes {
    /// As a word.
    const fn word(self) -> u32 {
        match self {
            Self::Behind(others) => others,
            Self::Last => u32::MAX,
            Self::Default => u32::MAX - 1,
        }
    }

    /// The one with this word.
    const fn from(word: u32) -> Self {
        match word {
            u32::MAX => Self::Last,
            0xffff_fffe => Self::Default,
            others => Self::Behind(others),
        }
    }
}

/// X4's functions for an order that is there.
#[derive(Clone, Copy)]
pub(super) struct Begins {
    /// See `MoveFn`.
    pub(super) to: MoveFn,
    /// See `ReadyFn`.
    pub(super) ready: ReadyFn,
}

/// What this PC's own ships were ordered, one after the other, as `write` has it.
static WORDS: [Cell<u32>; ROOM] = [const { Cell::new(0) }; ROOM];
/// So many words.
static USED: AtomicUsize = AtomicUsize::new(0);
/// The key of the first of these ships.
static FIRST: AtomicU64 = AtomicU64::new(0);

/// Orders this PC told once more.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Steps in which the record did not go: it is tried again.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Ships whose orders had no room: they are gone, on every PC alike.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Records that are none. More than 0: out of step.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Orders given once more: the same on every PC.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Ships that were to do them instead of the others: the same on every PC.
static INSTEAD: AtomicU64 = AtomicU64::new(0);
/// The longest time from the owner's word to that, in steps: the same on every PC.
static STEPS_MAX: AtomicU64 = AtomicU64::new(0);
/// What was told: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Ships that are not here any more.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Orders X4 did not let begin: they stand in the queue as a player's plan.
static PLANNED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
    [&TOLD, &UNSENT, &FULL, &LOST, &AGAIN, &INSTEAD, &STEPS_MAX, &SUM, &MISSING, &PLANNED]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Records that could not be read. More than 0: this PC has other orders than the others.
pub(super) fn lost() -> u64 {
    LOST.load(Relaxed)
}

/// Every PC in the step of an owner's record, before the orders of `ship` (its key `key`) are made anew from `words`: its
/// owner notes those that are not in them.
pub(super) fn note(ship: Address, key: u64, words: &[u8]) {
    if decides(local::sector_key(ship.value())) != Decides::Here {
        return;
    }
    let Some(sent) = Head::read(&mut Reader(words)) else { return };
    let is_newer = |order: Address| {
        let number = orders::number(order);
        numbers::given_in(number) != 0 && !sent.has(number) && orders::is_sent(order)
    };
    let used = USED.load(Relaxed);
    match write(ship, [key, gate::tick()], sent.count > 0, is_newer, &WORDS[used..]) {
        None => count(&FULL),
        Some((0, _)) => {}
        Some((words, orders)) => {
            if used == 0 {
                FIRST.store(key, Relaxed);
            }
            USED.store(used + words, Relaxed);
            TOLD.fetch_add(orders as u64, Relaxed);
        }
    }
}

/// Write the orders of `ship` that are newer into `room`: how many words follow, the ship's key, the step, whether these are
/// instead of the others (`had_some`: it had others), how many, and for each where it goes and what `orders::write_order`
/// writes. How many words, 0 when there are none, and orders; None: no room.
pub(super) fn write(
    ship: Address,
    [key, tick]: [u64; 2],
    had_some: bool,
    is_newer: impl Fn(Address) -> bool,
    room: &[Cell<u32>],
) -> Option<(usize, usize)> {
    let current = ship.offset(controllable::CURRENT_ORDER_INDEX).load_plain::<u64>() as usize;
    let is_old = |(at, order): &(usize, Address)| *at >= current && !is_newer(*order);
    let others = orders::queue(ship).enumerate().filter(is_old).count();
    let mut all = [(Goes::Last, Address::NULL); MOST];
    let (mut many, mut ahead) = (0, 0);
    for own in orders::queue(ship).enumerate() {
        if is_newer(own.1) {
            let goes = if ahead < others { Goes::Behind(ahead as u32) } else { Goes::Last };
            *all.get_mut(many)? = (goes, own.1);
            many += 1;
        } else if own.0 >= current {
            ahead += 1;
        }
    }
    let is_instead = had_some && many > 0 && many == orders::queue(ship).count();
    if let Some(order) = orders::default_of(ship).filter(|&order| is_newer(order)) {
        *all.get_mut(many)? = (Goes::Default, order);
        many += 1;
    }
    let all = &all[..many];
    if all.is_empty() {
        return Some((0, 0));
    }
    let mut to = Writer::new(room, leave::key_told, |_| ());
    to.word(0);
    to.long(key);
    to.long(tick);
    to.word(is_instead.into());
    to.word(many as u32);
    let place = |asked: u64| all.iter().position(|&(_, order)| orders::number_here(order) == asked);
    for &(goes, order) in all {
        to.word(goes.word());
        orders::write_order(order, place, &mut to)?;
    }
    let words = to.end()?;
    room[0].set(words as u32 - 1);
    Some((words, many))
}

/// Every PC after each step: what was noted is told.
pub(super) fn look() {
    let used = USED.load(Relaxed);
    if used == 0 {
        return;
    }
    let sent = pieces::post(records::NEWER, gate::tick(), [FIRST.load(Relaxed), 0], |room| {
        let room = room.get_mut(..used * size_of::<u32>())?;
        for (to, word) in room.chunks_exact_mut(size_of::<u32>()).zip(&WORDS) {
            to.copy_from_slice(&word.get().to_le_bytes());
        }
        Some(used * size_of::<u32>())
    });
    if sent.is_some() {
        USED.store(0, Relaxed);
    } else {
        count(&UNSENT);
    }
}

/// Every PC in the record's step: these orders are given once more.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let Some(bytes) = pieces::fetch(slot, numbers) else {
        return count(&LOST);
    };
    let told = numbers[pieces::WRITTEN_AT];
    STEPS_MAX.fetch_max(gate::tick().saturating_sub(told), Relaxed);
    SUM.store(built::more(SUM.load(Relaxed), slot.into(), told, pieces::digest(bytes)), Relaxed);
    let begins = Begins { to: x4s::<MoveFn>(MOVE), ready: x4s::<ReadyFn>(TELL_READY) };
    let mut from = Reader(bytes);
    while let Some(words) = from.word() {
        let block = from.bytes(words as usize * size_of::<u32>());
        if block.and_then(|block| of_ship(&mut Reader(block), &begins)).is_none() {
            return count(&LOST);
        }
    }
}

/// Every PC in the same step: `ship`, which has the key `key`, gets the order `name` with X4's own first parameters, behind all
/// others, and begins it when it comes to it. False: X4 made none, or it stays a plan.
pub(super) fn one_more(ship: Address, key: u64, name: &[u8]) -> bool {
    let mut begins = false;
    launched::drawn(lockstep::seed(DOMAIN, gate::tick(), key, 1, 0, 0), || {
        as_its(ship, || {
            let order = X4::ours().last(ship, name);
            let queue = ship.offset(controllable::ORDERS);
            let Some(at) = orders::queue(ship).position(|own| own == order).map(|at| at as u64) else {
                return;
            };
            let current = ship.offset(controllable::CURRENT_ORDER_INDEX).load_plain::<u64>();
            order.offset(ai_order::proposed::ACTIVE).store_plain::<u8>((at == current).into());
            order.offset(ai_order::STATE).store_plain::<u32>(WHOLE);
            begins = x4s::<MoveFn>(MOVE)(queue, at, at, 1, 1, 0, u64::MAX) != 0;
        });
    });
    begins
}

/// The next ship in `from`. None: these are no orders.
fn of_ship(from: &mut Reader<'_>, begins: &Begins) -> Option<()> {
    let [key, noted] = [from.long()?, from.long()?];
    let is_instead = from.word()? != 0;
    let many = from.word().filter(|&many| many as usize <= MOST)?;
    AGAIN.fetch_add(many.into(), Relaxed);
    INSTEAD.fetch_add(is_instead.into(), Relaxed);
    let Some(ship) = leave::here(key) else {
        // It died on this PC first, and the others hear of it soon: they take numbers for these orders now, and give them back
        // with the ship.
        count(&MISSING);
        (0..many).for_each(|_| numbers::skip());
        return Some(());
    };
    let mut made = None;
    launched::drawn(lockstep::seed(DOMAIN, gate::tick(), key, 0, 0, 0), || {
        as_its(ship, || {
            let x4 = X4::ours();
            if is_instead {
                clear(&x4, ship, |order| numbers::given_in(orders::number(order)) <= noted);
            }
            made = give(&x4, ship, many, from, begins);
        });
    });
    made
}

/// Those orders in the queue of `ship` that `is_older` says yes to go, as a plain click has it.
pub(super) fn clear(x4: &X4, ship: Address, is_older: impl Fn(Address) -> bool) {
    let is_free = |order: Address| {
        [ai_order::proposed::TRADE, ai_order::proposed::BUILD_TASK, ai_order::proposed::OPERATION]
            .into_iter()
            .all(|at| order.offset(at).load_plain::<u64>() == 0)
    };
    let mut all = [Address::NULL; QUEUE];
    let goes = |&order: &Address| is_older(order) && is_free(order) && !orders::is_critical(order);
    let many = all.iter_mut().zip(orders::queue(ship).filter(goes)).map(|(to, order)| *to = order).count();
    for &order in &all[..many] {
        (x4.remove)(ship, order, 0, 0, 0);
    }
}

/// `ship` gets the next `many` orders in `from`. None: they are none.
pub(super) fn give(x4: &X4, ship: Address, many: u32, from: &mut Reader<'_>, begins: &Begins) -> Option<()> {
    let queue = ship.offset(controllable::ORDERS);
    let place_at_work = || ship.offset(controllable::CURRENT_ORDER_INDEX).load_plain::<u64>();
    let mut links = Links::new();
    let mut begun = [(Address::NULL, Goes::Last); MOST];
    for to in begun.get_mut(..many as usize)? {
        let goes = Goes::from(from.word()?);
        if goes != Goes::Default {
            let order = x4.order(ship, from, LAST, &Name::default(), &mut links)?;
            links.made(order);
            *to = (order, goes);
            continue;
        }
        if let Some(last) = orders::default_of(ship) {
            (x4.remove)(ship, last, 0, 0, 0);
        }
        let order = x4.order(ship, from, DEFAULT, &Name::default(), &mut links)?;
        links.made(order);
        *to = (order, goes);
    }
    links.tie();
    let mut before = 0; // those that went before others
    for (order, goes) in begun.into_iter().filter(|(order, _)| !order.is_null()) {
        let state = order.offset(ai_order::STATE);
        if goes == Goes::Default {
            if state.load_plain::<u32>() == READY {
                (begins.ready)(order);
            }
            continue;
        }
        let Some(at) = orders::queue(ship).position(|own| own == order).map(|at| at as u64) else {
            continue;
        };
        let current = place_at_work();
        order.offset(ai_order::proposed::ACTIVE).store_plain::<u8>((at == current).into());
        if state.load_plain::<u32>() != READY {
            continue; // a plan, for its player to begin
        }
        state.store_plain::<u32>(WHOLE);
        // An order that X4 does not let stand back stays before it.
        let wish = match goes {
            Goes::Behind(others) => (current + u64::from(others) + before).min(at),
            _ => at,
        };
        let begins_at = |to: u64| (begins.to)(queue, at, to, 1, 1, 0, u64::MAX) != 0;
        if [wish, (wish + 1).min(at), at].into_iter().any(begins_at) {
            before += u64::from(goes != Goes::Last);
        } else {
            count(&PLANNED);
        }
    }
    Some(())
}

/// The part of the `PERF_UNLIKE` row. `sown_oa_again`, `_instead`, `_steps_max` and `_sum` are the same on every PC,
/// `_unsent`, `_full` and `_lost` 0.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_oa_again", &AGAIN),
        ("sown_oa_instead", &INSTEAD),
        ("sown_oa_steps_max", &STEPS_MAX),
        ("sown_oa_told", &TOLD),
        ("sown_oa_missing", &MISSING),
        ("sown_oa_planned", &PLANNED),
        ("sown_oa_unsent", &UNSENT),
        ("sown_oa_full", &FULL),
        ("sown_oa_lost", &LOST),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex64("sown_oa_sum", SUM.load(Relaxed));
}
