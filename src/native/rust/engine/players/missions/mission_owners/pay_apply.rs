//! A script's payment in a slot's name. X4's pay action (Scripts::TransferMoneyAction) takes a constant payer or
//! receiver as it was folded at the load, past both literal hooks (faction_apply), so 'the player's company' alone
//! in it was player 1's in whoever's name the script ran. Its Execute stands in one table, and the entry is ours:
//! inside a slot's faction scope X4's own runs on a copy of the action whose constants name the slot's company.
//! A payer or receiver read from anywhere else (a variable, an object's owner) is no constant and stays as it is.
use x4::hook::Code;
use x4::{Address, Ordering, Row, image, patch};

use super::faction_apply::faction_literal;
use super::state::{STATE, count};
use super::types::{
    FACTION_VALUE_TAG, PAY_ACTION_BYTES, PAY_ENTRY, PAY_EXECUTE, PAY_LAYOUT, PAY_PAYER, PAY_RECEIVER,
};
use crate::presentation::ui::menus::ui_trade::safe_balance;

/// Execute(action, the script's state, its frame).
type Execute = extern "C" fn(usize, usize, usize) -> usize;

/// The action as far as its maker and its Execute know it, aligned as X4's.
#[repr(C, align(16))]
pub struct Action([u64; PAY_ACTION_BYTES / 8]);

impl Action {
    /// Its bytes (the C tests' view).
    pub fn copy_to(&self, out: &mut [u8]) {
        for (to, word) in out.chunks_exact_mut(8).zip(self.0) {
            to.copy_from_slice(&word.to_le_bytes());
        }
    }
}

/// The company `name` gives a constant payer or receiver at `value` (its tag, then its pointer); None: no company's
/// constant, or one that stays.
fn renamed(value: Address, name: fn(usize) -> usize) -> Option<usize> {
    if value.load_plain::<u32>() != FACTION_VALUE_TAG {
        return None;
    }
    let company = value.offset(8).load_plain::<usize>();
    let slots = name(company);
    (slots != company).then_some(slots)
}

/// The action with its constants in the open slot's name; None: X4's own action does (mpp_pay_named).
pub fn named(action: Address) -> Option<Action> {
    named_by(action, faction_literal)
}

/// ...with `name` for the scope's rule.
fn named_by(action: Address, name: fn(usize) -> usize) -> Option<Action> {
    let companies = [PAY_PAYER, PAY_RECEIVER].map(|at| (at, renamed(action.offset(at), name)));
    if companies.iter().all(|(_, company)| company.is_none()) {
        return None;
    }
    let mut copy = Action(action.load_plain());
    for (at, company) in companies {
        if let Some(company) = company {
            copy.0[at / 8 + 1] = company as u64;
        }
    }
    Some(copy)
}

/// One payment in a slot's name: what its company got or gave, in cents (mpp_pay_note).
pub fn note(before: i64, after: i64) {
    let c = &STATE.counts;
    count(&c.pays);
    let sum = if after >= before { &c.pay_in } else { &c.pay_out };
    sum.fetch_add((after - before).abs(), Ordering::SeqCst);
}

/// In the place of the action's Execute.
extern "C" fn execute(action: usize, state: usize, frame: usize) -> usize {
    let own: Execute = image::address(PAY_EXECUTE).as_c_fn().expect("TransferMoneyAction::Execute");
    let Some(copy) = named(Address::new(action)) else {
        return own(action, state, frame);
    };
    let company = Address::new(STATE.faction_put.get().value());
    let before = safe_balance(company);
    let out = own(core::ptr::from_ref(&copy) as usize, state, frame);
    let (before, after) = before.zip(safe_balance(company)).unwrap_or((0, 0));
    note(before, after);
    out
}

/// The table's entry, X4's Execute and ours.
fn places() -> [Address; 3] {
    [image::address(PAY_ENTRY), image::address(PAY_EXECUTE), Code::of::<Execute>(execute).address()]
}

/// The entry ours, on a build whose action is laid out as the copy needs it (frame thread, with the other hooks);
/// otherwise X4's stays and the row's first number says 0.
pub fn install() {
    let [at, own, ours] = places();
    if STATE.pay_installed.get() == 0
        && at.read::<Address>() == Some(own)
        && PAY_LAYOUT.iter().all(|&(rva, bytes)| image::bytes_are(rva, bytes))
        && patch::swap_entry(at, own, ours)
    {
        STATE.pay_installed.set(1);
    }
}

/// X4's entry back, only where ours still is.
pub fn uninstall() {
    let [at, own, ours] = places();
    if STATE.pay_installed.get() != 0 && patch::swap_entry(at, ours, own) {
        STATE.pay_installed.set(0);
    }
}

/// ` pay_word=<the entry is ours>/<payments in a slot's name>/<cents its company got>/<gave>`: the same on every PC.
pub fn status(row: &mut Row<'_>) {
    row.key("pay_word").append_int(STATE.pay_installed.get());
    let c = &STATE.counts;
    for counter in [&c.pays, &c.pay_in, &c.pay_out] {
        row.append_text("/").append_i64(counter.load(Ordering::SeqCst));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An expression's tag: what a script reads from anywhere else.
    const EXPRESSION_TAG: u64 = 0x5b;
    /// A company's constant.
    const COMPANY: u64 = FACTION_VALUE_TAG as u64;
    /// Player 1's company, player 2's and a third.
    const COMPANIES: [u64; 3] = [0x1000, 0x2000, 0x3000];

    /// The rule of slot 2's scope: player 1's company is player 2's.
    fn in_slot_two(company: usize) -> usize {
        if company == COMPANIES[0] as usize { COMPANIES[1] as usize } else { company }
    }

    /// An action paying from `payer` to `receiver`, every other word its own number.
    fn action(payer: [u64; 2], receiver: [u64; 2]) -> Action {
        let mut words: [u64; PAY_ACTION_BYTES / 8] = core::array::from_fn(|i| 0x100 + i as u64);
        words[PAY_PAYER / 8..][..2].copy_from_slice(&payer);
        words[PAY_RECEIVER / 8..][..2].copy_from_slice(&receiver);
        Action(words)
    }

    /// What `named_by` answers for it.
    fn paid(
        payer: [u64; 2],
        receiver: [u64; 2],
        name: fn(usize) -> usize,
    ) -> Option<[u64; PAY_ACTION_BYTES / 8]> {
        let given = action(payer, receiver);
        named_by(Address::new(core::ptr::from_ref(&given) as usize), name).map(|copy| copy.0)
    }

    #[test]
    fn a_constant_payer_or_receiver_is_the_slots_company() {
        let [first, second, third] = COMPANIES;
        let to = paid([COMPANY, third], [COMPANY, first], in_slot_two);
        assert_eq!(to, Some(action([COMPANY, third], [COMPANY, second]).0));
        let from = paid([COMPANY, first], [COMPANY, third], in_slot_two);
        assert_eq!(from, Some(action([COMPANY, second], [COMPANY, third]).0));
    }

    #[test]
    fn a_company_read_from_anywhere_else_stays() {
        let [first, _, third] = COMPANIES;
        // The receiver is an expression whose own pointer happens to be player 1's company.
        assert_eq!(paid([COMPANY, third], [EXPRESSION_TAG, first], in_slot_two), None);
        // Another company's constant.
        assert_eq!(paid([COMPANY, third], [COMPANY, third], in_slot_two), None);
    }

    #[test]
    fn outside_a_slots_scope_the_action_is_x4s_own() {
        let [first, _, third] = COMPANIES;
        assert_eq!(paid([COMPANY, first], [COMPANY, third], |company| company), None);
    }
}
