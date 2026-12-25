//! The orders about trades in the queues of the players' ships, step by step: one that is gone was done or given up, and the
//! wares in the ship say which. Pure: it knows neither X4 nor the wire.
use super::book::{Hold, PLAYERS};

/// Orders about trades of one ship that are followed at a time.
pub(super) const ORDERS: usize = 8;
/// Trades of one player's ship remembered that were done on this PC too.
const DONE: usize = 16;
/// Steps after which such a trade is forgotten: nobody tells of it any more.
const FORGET: u64 = 1800;

/// What an order about a trade is about.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Deal {
    /// The ship's key.
    pub(super) ship: u64,
    /// The key of the station or ship it trades with.
    pub(super) other: u64,
    /// The ware's key.
    pub(super) ware: u32,
    /// How much; 0 once the order is over: nothing changed hands.
    pub(super) amount: u32,
    /// The ship sells it, otherwise it buys.
    pub(super) sells: bool,
}

impl Deal {
    /// The same trade, whatever was moved in the end.
    fn is(&self, other: &Self) -> bool {
        (self.ship, self.other, self.ware, self.sells) == (other.ship, other.other, other.ware, other.sells)
    }
}

/// An order about a trade as it stands in a ship's queue.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Order {
    /// This PC's number of the trade.
    pub(super) number: u64,
    /// What it is about.
    pub(super) deal: Deal,
    /// The wares are on their way.
    pub(super) runs: bool,
}

/// What has to be done here about a trade another PC did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Settle {
    /// Nothing: it was done here too, or it was over without wares.
    Right,
    /// Nothing: this PC's copy is about to do it.
    Runs,
    /// This PC's copy still has the order with this number: out with it, then the wares move.
    Drop(u64),
    /// The wares move.
    Move,
}

/// An order that is followed.
#[derive(Clone, Copy)]
struct Seen {
    /// As it stood in the last step.
    order: Order,
    /// How much of the ware the ship had before the wares were on their way.
    held: u32,
    /// It is dealt with already: its end says nothing.
    settled: bool,
}

/// What is known.
#[derive(Clone, Copy)]
pub(super) struct Deals {
    /// Each player's ship.
    ships: [u64; PLAYERS],
    /// Its orders.
    seen: [[Option<Seen>; ORDERS]; PLAYERS],
    /// What this PC's copy of it did, and in which step.
    done: [[Option<(u64, Deal)>; DONE]; PLAYERS],
}

impl Deals {
    /// Nothing is known.
    pub(super) const fn new() -> Self {
        Self { ships: [0; PLAYERS], seen: [[None; ORDERS]; PLAYERS], done: [[None; DONE]; PLAYERS] }
    }

    /// Player `player`'s ship has `hold` and these `orders`: every trade that is over is told to `over`, with 0 for one that
    /// was given up. In another ship than before nothing is over.
    pub(super) fn look(&mut self, player: u32, hold: &Hold, orders: &[Order], mut over: impl FnMut(Deal)) {
        let at = player as usize - 1;
        if self.ships[at] != hold.ship {
            self.ships[at] = hold.ship;
            self.seen[at].fill(None);
        }
        let seen = &mut self.seen[at];
        for slot in seen.iter_mut() {
            let Some(known) = slot else { continue };
            let held = hold.amount(known.order.deal.ware);
            if let Some(order) = orders.iter().find(|order| order.number == known.order.number) {
                known.order = *order;
                if !order.runs {
                    known.held = held;
                }
                continue;
            }
            let Order { deal, runs, .. } = known.order;
            let moved = if deal.sells { known.held.saturating_sub(held) } else { held.saturating_sub(known.held) };
            let amount = if runs { deal.amount } else { moved.min(deal.amount) };
            if !known.settled {
                over(Deal { amount, ..deal });
            }
            *slot = None;
        }
        for order in orders {
            if seen.iter().flatten().any(|known| known.order.number == order.number) {
                continue;
            }
            if let Some(free) = seen.iter_mut().find(|slot| slot.is_none()) {
                *free =
                    Some(Seen { order: *order, held: hold.amount(order.deal.ware), settled: false });
            }
        }
    }

    /// This PC's copy of player `player`'s ship did `deal` in step `step`.
    pub(super) fn did(&mut self, player: u32, step: u64, deal: Deal) {
        if deal.amount == 0 {
            return;
        }
        let done = &mut self.done[player as usize - 1];
        let oldest = (0..DONE).min_by_key(|&at| done[at].map_or(0, |(step, _)| step + 1)).unwrap_or(0);
        done[oldest] = Some((step, deal));
    }

    /// Player `player`'s PC did `deal`, or gave it up; in step `step` the ship's queue here has these `orders`.
    pub(super) fn settle(&mut self, player: u32, step: u64, deal: &Deal, orders: &[Order]) -> Settle {
        let at = player as usize - 1;
        let same = |done: &&mut Option<(u64, Deal)>| {
            done.is_some_and(|(then, own)| own.is(deal) && step.saturating_sub(then) < FORGET)
        };
        if deal.amount != 0
            && let Some(done) = self.done[at].iter_mut().find(same)
        {
            *done = None;
            return Settle::Right;
        }
        let Some(order) = orders.iter().find(|order| {
            order.deal.is(deal) && !self.is_settled(at, order.number)
        }) else {
            return if deal.amount == 0 { Settle::Right } else { Settle::Move };
        };
        for known in self.seen[at].iter_mut().flatten().filter(|known| known.order.number == order.number) {
            known.settled = true;
        }
        if order.runs { Settle::Runs } else { Settle::Drop(order.number) }
    }

    /// The order with this number of the ship at `at` is dealt with already.
    fn is_settled(&self, at: usize, number: u64) -> bool {
        self.seen[at].iter().flatten().any(|known| known.order.number == number && known.settled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Player 2's ship buys 10 medical supplies of a station.
    const BUYS: Deal = Deal { ship: 5, other: 9, ware: 3, amount: 10, sells: false };

    /// Ship 5 with so much of ware 3.
    fn hold(amount: u32) -> Hold {
        let mut hold = Hold::new(5);
        hold.add(3, amount).unwrap();
        hold
    }

    /// The order about `deal`.
    fn order(number: u64, deal: Deal, runs: bool) -> Order {
        Order { number, deal, runs }
    }

    /// What `look` says is over.
    fn over(deals: &mut Deals, amount: u32, orders: &[Order]) -> Option<Deal> {
        let mut last = None;
        deals.look(2, &hold(amount), orders, |deal| {
            assert!(last.is_none());
            last = Some(deal);
        });
        last
    }

    /// Bought, sold, seen under way or not, and given up.
    #[test]
    fn an_order_that_is_gone_is_over() {
        let mut deals = Deals::new();
        assert_eq!(over(&mut deals, 4, &[order(70, BUYS, false)]), None);
        assert_eq!(over(&mut deals, 4, &[order(70, BUYS, false)]), None);
        assert_eq!(over(&mut deals, 14, &[]), Some(BUYS));
        assert_eq!(over(&mut deals, 14, &[]), None);
        // under way: the wares may come later than the order goes
        over(&mut deals, 0, &[order(71, BUYS, true)]);
        assert_eq!(over(&mut deals, 0, &[]), Some(BUYS));
        // only part of it found room
        over(&mut deals, 0, &[order(72, BUYS, false)]);
        assert_eq!(over(&mut deals, 6, &[]), Some(Deal { amount: 6, ..BUYS }));
        let sells = Deal { sells: true, ..BUYS };
        over(&mut deals, 25, &[order(73, sells, false)]);
        assert_eq!(over(&mut deals, 15, &[]), Some(sells));
        over(&mut deals, 25, &[order(74, BUYS, false)]);
        assert_eq!(over(&mut deals, 25, &[]), Some(Deal { amount: 0, ..BUYS }));
    }

    /// The player takes another ship: its queue says nothing about the first one's.
    #[test]
    fn another_ship_ends_nothing() {
        let mut deals = Deals::new();
        over(&mut deals, 4, &[order(70, BUYS, false)]);
        deals.look(2, &Hold::new(6), &[], |deal| panic!("{deal:?}"));
        assert_eq!(over(&mut deals, 14, &[]), None);
    }

    /// Together: both PCs did it, and once is once.
    #[test]
    fn what_was_done_here_too_is_right() {
        let mut deals = Deals::new();
        deals.did(2, 100, BUYS);
        assert_eq!(deals.settle(2, 110, &BUYS, &[]), Settle::Right);
        assert_eq!(deals.settle(2, 111, &BUYS, &[]), Settle::Move);
        deals.did(2, 100, BUYS);
        assert_eq!(deals.settle(2, 100 + FORGET, &BUYS, &[]), Settle::Move);
        assert_eq!(deals.settle(3, 110, &BUYS, &[]), Settle::Move);
        // given up on both
        assert_eq!(deals.settle(3, 110, &Deal { amount: 0, ..BUYS }, &[]), Settle::Right);
    }

    /// Apart: the copy's order that never ended is taken out, and its end is no trade of its own afterwards, although the ship
    /// has its wares by then.
    #[test]
    fn the_copys_order_goes() {
        let mut deals = Deals::new();
        let open = [order(70, BUYS, false)];
        over(&mut deals, 0, &open);
        assert_eq!(deals.settle(2, 110, &BUYS, &open), Settle::Drop(70));
        assert_eq!(over(&mut deals, 10, &[]), None);
        over(&mut deals, 10, &[order(71, BUYS, false)]);
        let gone = Deal { amount: 0, ..BUYS };
        assert_eq!(deals.settle(2, 120, &gone, &[order(71, BUYS, false)]), Settle::Drop(71));
    }

    /// The copy is about to do it itself: it does, and its end is not taken for the next one's.
    #[test]
    fn a_copy_under_way_goes_on() {
        let mut deals = Deals::new();
        let runs = [order(70, BUYS, true)];
        over(&mut deals, 0, &runs);
        assert_eq!(deals.settle(2, 110, &BUYS, &runs), Settle::Runs);
        assert_eq!(over(&mut deals, 10, &[]), None);
        // the same trade a second time, with an order that is not settled
        let next = [order(70, BUYS, true), order(71, BUYS, false)];
        let mut deals = Deals::new();
        over(&mut deals, 0, &next);
        assert_eq!(deals.settle(2, 110, &BUYS, &next), Settle::Runs);
        assert_eq!(deals.settle(2, 111, &BUYS, &next), Settle::Drop(71));
    }
}
