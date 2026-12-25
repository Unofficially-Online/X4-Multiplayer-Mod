//! The three functions of X4 in which a faction's money and its standings change, ours first: every change of a player's
//! company is noted in the book, then X4's own work goes on as before. Taken in the first step of a game with dynamic
//! sector loading, all or none; given back at the gate's stop.
use core::sync::atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};

use x4::data::faction;
use x4::hook::Code;
use x4::patch::{self, CodePage, Frozen};
use x4::thread::{self, CONTROL};
use x4::{Address, Cell, gate, image};

use super::items::Item;
use super::{decider, steps_run, world};

/// (faction, cents before, cents more, reason, the paying or paid object, for X4's log) -> cents more: the end of every
/// change of a faction's account.
type MoneyChanged = extern "C" fn(usize, i64, i64, u32, usize, usize) -> i64;
/// (ship or station, cents before, cents more, reason, the paying or paid object, for X4's log) -> cents more: the end of
/// every change of a ship's or station's account. One without an account of its own pays from its company's.
type PaidThrough = extern "C" fn(usize, i64, i64, u32, usize, usize) -> i64;
/// (faction, other, standing, reason, 1: for both sides).
type SetStanding = extern "C" fn(usize, usize, f32, i32, u8);
/// Our jump, and what it takes the place of.
type Head = [u8; 5];
/// A jump to ours and a trampoline for each.
type Page = CodePage<4096>;
/// Room for each.
const STRIDE: u32 = 64;
/// The trampoline's place in it.
const BACK: u32 = 32;
/// The doors.
const DOORS: usize = 3;
/// The door of the money.
const MONEY: usize = 0;
/// The door of the standings.
const STANDINGS: usize = 1;
/// The door of the money that goes from ship to ship.
const SHIPS: usize = 2;
/// Where, and X4's first whole instructions there, five bytes or more, none with a reference in it. The second is nine
/// bytes into its function: before it X4 only leaves when there is no other faction, and stack and arguments are as at
/// the entry.
const SITES: [(u32, &[u8]); DOORS] = [
    (0x9d_c7a0, &[0x40, 0x56, 0x57, 0x48, 0x83, 0xec, 0x48]), // push rsi; push rdi; sub rsp, 0x48
    (0x9d_a589, &[0x4c, 0x8b, 0xdc, 0x53, 0x57]),             // mov r11, rsp; push rbx; push rdi
    (0x3f_8b30, &[0x40, 0x53, 0x56, 0x41, 0x54]),             // push rbx; push rsi; push r12
];

/// Tries to stop the other threads with none of them inside a head, a millisecond apart.
const ATTEMPTS: u32 = 50;

/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// 0 not tried, 1 ours, 2 refused.
static STATE: AtomicU32 = AtomicU32::new(0);
/// The players in the game now (bit k - 1).
static THERE: AtomicU8 = AtomicU8::new(0);
/// The last payment between two ships of one company on the frame thread.
static LAST: Cell<Half> = Cell::new(Half { paid: 0, other: 0, more: 0, decides: 0 });

/// One half of a payment between two ships that pay from one company's account: X4 changes the account of the one, then of
/// the other.
#[derive(Clone, Copy)]
struct Half {
    /// The one whose account changed.
    paid: usize,
    /// The other one.
    other: usize,
    /// How much, in cents.
    more: i64,
    /// Whose PC decides it, 0: this was the second half.
    decides: u8,
}

impl Half {
    /// Whose PC decides the payment, when `next` is its second half: the same one, so that the company's account stays as it
    /// was, whoever saw the payment.
    fn decides_too(&self, next: &Self) -> Option<u8> {
        let is_second =
            (self.paid, self.other) == (next.other, next.paid) && self.more.wrapping_add(next.more) == 0;
        Some(self.decides).filter(|&decides| is_second && decides != 0)
    }
}

/// Ours.
fn ours() -> [Code; DOORS] {
    [
        Code::of::<MoneyChanged>(money_changed),
        Code::of::<SetStanding>(set_standing),
        Code::of::<PaidThrough>(paid_through),
    ]
}

/// X4's five bytes at door `i`.
fn original(i: usize) -> Head {
    core::array::from_fn(|at| SITES[i].1[at])
}

/// Door `i` holds X4's code.
fn x4s(i: usize) -> bool {
    let (at, head) = SITES[i];
    image::mapped(at)
        && head
            .iter()
            .enumerate()
            .all(|(byte, &value)| image::address(at).offset(byte).read::<u8>() == Some(value))
}

/// The jump from door `i` to the page.
fn jump(page: Page, i: usize) -> Option<Head> {
    let rel = patch::rel32(image::address(SITES[i].0), page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    Some(patch::jump_bytes(rel))
}

/// The page with a jump to ours and a trampoline for each door.
fn prepare() -> Option<Page> {
    if !(0..DOORS).all(x4s) {
        return None;
    }
    let page = Page::near(&faction::proposed::function::SET_RELATION, |page| {
        (0..DOORS).all(|i| jump(page, i).is_some())
    })?;
    let written = page.write(|writer| {
        ours().into_iter().zip(SITES).enumerate().all(|(i, (code, (at, head)))| {
            let start = i as u32 * STRIDE;
            writer.jump(start, code)
                && writer.trampoline(start + BACK, head, image::address(at).offset(head.len()))
        })
    });
    written.then_some(page)
}

/// `rip` stands behind the first instruction of X4's head at a door: resumed there after the swap, it would run the
/// middle of our jump.
fn inside_head(rip: u64) -> bool {
    SITES.iter().any(|&(at, head)| {
        let at = image::address(at).value() as u64;
        rip > at && rip < at + head.len() as u64
    })
}

/// Every other thread stopped and none of them inside a head; None after `ATTEMPTS` tries (all go on).
fn freeze_clear() -> Option<Frozen> {
    for _ in 0..ATTEMPTS {
        let frozen = patch::freeze()?;
        if frozen.threads().all(|(t, _)| t.context(CONTROL).is_some_and(|c| !inside_head(c.rip()))) {
            return Some(frozen);
        }
        frozen.thaw();
        thread::sleep(1);
    }
    None
}

/// Swap the heads, X4's for ours or back; false: at least one was neither, the other is done.
fn swap(page: Page, on: bool) -> bool {
    let Some(frozen) = freeze_clear() else { return false };
    let base = Address::new(image::base() as usize);
    let ok = (0..DOORS).fold(true, |ok, i| {
        jump(page, i).is_some_and(|ours| {
            let x4 = original(i);
            let (from, to) = if on { (&x4, &ours) } else { (&ours, &x4) };
            patch::swap_block(base, SITES[i].0, from, to)
        }) && ok
    });
    frozen.thaw();
    ok
}

/// Frame thread: all doors ours (tried once a game).
pub(super) fn ensure() -> bool {
    if STATE.load(Relaxed) == 0 {
        let page = PAGE.get().or_else(prepare);
        PAGE.set(page);
        let all = page.is_some_and(|page| swap(page, true));
        if let (false, Some(page)) = (all, page) {
            swap(page, false); // those that were taken
        }
        STATE.store(if all { 1 } else { 2 }, Relaxed);
    }
    are_ours()
}

/// Whether the doors are ours.
pub(super) fn are_ours() -> bool {
    STATE.load(Relaxed) == 1
}

/// 0 not tried, 1 ours, 2 refused: the status row.
pub(super) fn state() -> u32 {
    STATE.load(Relaxed)
}

/// The gate stops: X4's heads back.
pub(crate) fn restore() -> bool {
    STATE.swap(0, Relaxed) != 1 || PAGE.get().is_some_and(|page| swap(page, false))
}

/// The players in the game from now on.
pub(super) fn set_there(there: u8) {
    THERE.store(there, Relaxed);
}

/// X4's own code behind door `i`.
fn x4<F: x4::facts::CFn>(i: usize) -> Option<F> {
    PAGE.get()?.address_at(i as u32 * STRIDE + BACK)?.as_c_fn::<F>()
}

/// A faction's account has changed, on any thread of the simulation.
extern "C" fn money_changed(
    faction: usize,
    before: i64,
    more: i64,
    reason: u32,
    place: usize,
    rest: usize,
) -> i64 {
    note_money(Address::new(faction), more, Address::new(place), None);
    x4::<MoneyChanged>(MONEY).map_or(more, |x4| x4(faction, before, more, reason, place, rest))
}

/// The account a ship or station pays from has changed, on any thread of the simulation. When it is its company's, X4
/// changes that one without a word to the company. A payment between the two of them comes through both doors, once as
/// more and once as less.
extern "C" fn paid_through(
    object: usize,
    before: i64,
    more: i64,
    reason: u32,
    other: usize,
    rest: usize,
) -> i64 {
    let place = Address::new(object);
    if more != 0
        && let Some(company) = world::pays_from(place)
    {
        let mut half = Half { paid: object, other, more, decides: 0 };
        let is_half = gate::on_frame_thread() && world::pays_from(Address::new(other)) == Some(company);
        let first = if is_half { LAST.get().decides_too(&half) } else { None };
        let decides = note_money(company, more, place, first);
        if is_half {
            half.decides = decides.filter(|_| first.is_none()).unwrap_or(0);
            LAST.set(half);
        }
    }
    x4::<PaidThrough>(SHIPS).map_or(more, |x4| x4(object, before, more, reason, other, rest))
}

/// The account of `company` has `more` cents by something at `place`: noted when it is a player's. `decided`: whose PC
/// decides it, when that is known. Whose PC does.
fn note_money(company: Address, more: i64, place: Address, decided: Option<u8>) -> Option<u8> {
    let player = world::company_of(company).filter(|_| more != 0 && !world::correcting())?;
    decider::note_place(place);
    let decides = decided.unwrap_or_else(|| decider::decide(place, company, THERE.load(Relaxed)));
    steps_run::note(decides, Item::money(player), more);
    Some(decides)
}

/// X4 sets a standing. It sets the other side's by calling itself, with `both` 0.
extern "C" fn set_standing(faction: usize, other: usize, standing: f32, reason: i32, both: u8) {
    let Some(x4) = x4::<SetStanding>(STANDINGS) else { return };
    let (one, two) = (Address::new(faction), Address::new(other));
    let item = if both == 0 || world::correcting() { None } else { world::standing_item(one, two) };
    let Some((company, with, item)) = item else {
        return x4(faction, other, standing, reason, both);
    };
    let before = world::standing(company, with);
    x4(faction, other, standing, reason, both);
    let more = world::standing(company, with) - before;
    if more != 0 {
        let decides = decider::decide(Address::NULL, company, THERE.load(Relaxed));
        steps_run::note(decides, item, more);
    }
}

#[cfg(test)]
mod tests {
    use super::Half;

    /// The same two the other way round, the same money back: the first half's decider. Anything else is a payment of its own.
    #[test]
    fn both_halves_have_one_decider() {
        let first = Half { paid: 7, other: 9, more: 500, decides: 2 };
        let second = Half { paid: 9, other: 7, more: -500, decides: 0 };
        assert_eq!(first.decides_too(&second), Some(2));
        assert_eq!(first.decides_too(&Half { more: -400, ..second }), None);
        assert_eq!(first.decides_too(&Half { paid: 8, ..second }), None);
        assert_eq!(first.decides_too(&first), None);
        assert_eq!(second.decides_too(&first), None);
    }
}
