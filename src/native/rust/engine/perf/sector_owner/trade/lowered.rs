//! A script of an owned sector lowers a deal that has not begun: its ship has less aboard than it promised, or less room. X4
//! writes that into the deal at once, and the station counts with it when it makes its offers. Nobody was told. So for as
//! long as the ship was on its way the station asked for another amount, at another price, on every other PC (MEASURED,
//! s80-long, step 8,150: 350 of a ware on one PC, 446 on the other, from a deal about 129 or 225).
//! So the owner tells the new amount, and the old one is put back until the record's step, in which every PC writes the new
//! one: a station may renew its offers in between, on all of them. The script goes on with a number of its own.
//! Not told is a deal between two ships: no offer counts with it, and its script asks for the amount again at once.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row};

use super::deal::Trade;
use super::{LOWERED, name, number, script, sides};
use crate::perf::sector_owner::records::Numbers;
use crate::perf::sector_owner::wanted::x4s;

/// X4 asks whether a deal is an offer, and changes none that is.
pub(super) type IsOfferFn = extern "C" fn(Address) -> u8;
/// Its 9.00 address.
pub(super) const IS_OFFER: u32 = 0x89_1240;

/// The deal a script lowers now and what it was about before; 0: none.
static CHANGED: Cell<[u64; 2]> = Cell::new([0; 2]);
/// Deals lowered by a record: the same on every PC.
static DONE: AtomicU64 = AtomicU64::new(0);

/// A script's action is about to write another amount into `deal`, and does so right behind this, unless it is an offer.
pub(super) extern "C" fn on_lower(deal: Address) -> u8 {
    let is_offer = x4s::<IsOfferFn>(IS_OFFER)(deal);
    if is_offer == 0 && script().is_some() {
        let trade = Trade::at(deal);
        if trade.number() != CHANGED.get()[0] {
            tell();
            if !trade.is_between_ships() {
                CHANGED.set([trade.number(), trade.amount().into()]);
            }
        }
    }
    is_offer
}

/// The script has ended or does something else with the deal: tell its new amount.
pub(super) fn tell() {
    let [changed, before] = CHANGED.get();
    if changed == 0 {
        return;
    }
    CHANGED.set([0; 2]);
    let Some(trade) = Trade::find(changed) else {
        return;
    };
    // One that no other PC has been told of yet is told with the amount it has then.
    let Some(name) = name(changed).filter(|_| u64::from(trade.amount()) != before) else {
        return;
    };
    let [seller, buyer] = sides(changed);
    super::tell(LOWERED, Some([name, seller, buyer, trade.amount().into(), 0, 0, 0, 0]));
    trade.set_amount(before as u32);
}

/// Do `LOWERED`.
pub(super) fn go(numbers: &Numbers) -> Option<()> {
    let [name, _, _, amount, ..] = *numbers;
    Trade::find(number(name)?)?.set_amount(amount as u32);
    DONE.fetch_add(1, Relaxed);
    Some(())
}

/// Another session begins.
pub(super) fn forget() {
    CHANGED.set([0; 2]);
    DONE.store(0, Relaxed);
}

/// The part of the `PERF_LAST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_td_lowered", DONE.load(Relaxed));
}
