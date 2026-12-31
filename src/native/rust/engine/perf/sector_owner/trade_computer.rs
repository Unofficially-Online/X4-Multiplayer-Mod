//! THE COMPUTER THAT TRADES FOR A PLAYER. When a player buys or sells at a dock, a mission script puts a computer at a
//! post of their ship. It carries the orders out, and the last action of its own script destroys it. The mission
//! script runs on every PC, but the computer's own one, in a sector with an owner, on the owner's PC alone, and nobody
//! told the others that the computer was gone. While a ship has one X4 does not let it start, and the next trade gets
//! no other one.
//! MEASURED (b1-0557b-trade, both logs): player 1 landed in a sector of PC 1's, bought something and asked to take off
//! some 700 steps later. Both PCs did the press in step 5,202, and only PC 1 began the take-off; there the worlds
//! parted. READING of X4's 0x72fe40 and of its scripts: that PC 2 still had the computer. Of 356 games with sectors
//! shared 19 had a press to take off; in the 18 others both PCs did it.
//! So the end of whoever is at a post of a ship is told as other actions are (`doings`), and every PC, the owner too,
//! has X4 do it in the record's step: a press before that step hears no on every PC, and one behind it yes.
//! `sown_tc_ended`, `_starts` and `_no` (what X4 said to a press to take off: yes, or anything else) and `_said`, its
//! last other answer, are the same on every PC. `sown_tc_waits`, the teller's own, goal 0, is what is not covered: a
//! trade ordered in the few steps between the end of the script and the record. It waits until the next one is
//! ordered.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{ai_order, class_id, value};
use x4::{Address, Row, registry};

use super::events::count;
use super::gives::seen;
use super::{hangs, orders, pilot};

/// What X4 says to a press to take off when the ship starts.
const STARTS: u32 = 1;

/// Computers that ended by a record: the same on every PC.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Those whose ship had another trade before it by then.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Presses to take off that X4 followed, and those it did not: the same on every PC.
static SAID: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The last answer of the second kind.
static LAST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ENDED, &WAITS, &SAID[0], &SAID[1], &LAST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What the expression at `at` names, which a script is about to destroy, is somebody at a post of a ship. X4's scripts
/// destroy ships, crates and parts with the same action: how those end the others hear otherwise.
pub(super) fn is_at_post(at: Address, frame: usize) -> bool {
    seen(at, frame, |kind, held| {
        let own = Some(held).filter(|_| kind == value::TYPE_COMPONENT).and_then(registry::find);
        let person = own.filter(|own| own.is_class(class_id::proposed::ENTITY as i32) == Some(true));
        person.map(Address::of).is_some_and(|person| {
            let ship = hangs::ship_over(person);
            ship.is_some_and(|ship| pilot::posts(ship).any(|(_, own)| own == person))
        })
    })
}

/// Every PC in the record's step: `does` has X4 destroy `person`.
pub(super) fn ends(person: Address, is_teller: bool, does: impl FnOnce()) {
    count(&ENDED);
    if is_teller && hangs::ship_over(person).is_some_and(has_trades) {
        count(&WAITS);
    }
    does();
}

/// One of the orders of `ship` is about a trade.
fn has_trades(ship: Address) -> bool {
    let is_trade = |own: Address| own.offset(ai_order::proposed::TRADE).load_plain::<u64>() != 0;
    orders::queue(ship).filter(|own| !own.is_null()).any(is_trade)
}

/// X4 said `said` to a player's press to take off, which every PC does in the same step.
pub(crate) fn takes_off(said: u32) {
    count(&SAID[usize::from(said != STARTS)]);
    if said != STARTS {
        LAST.store(said.into(), Relaxed);
    }
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_tc_ended", ENDED.load(Relaxed));
    row.u64("sown_tc_waits", WAITS.load(Relaxed));
    row.u64("sown_tc_starts", SAID[0].load(Relaxed));
    row.u64("sown_tc_no", SAID[1].load(Relaxed));
    row.u64("sown_tc_said", LAST.load(Relaxed));
}

/// What presentation/ui/replay/ui_replay/apply.h tells.
mod to_c {
    x4::c_api_function! { [] x4sown takes_off(said: u32) = super::takes_off(said) }
}
