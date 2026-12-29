//! X4's readers of a rule (a blacklist, a fight rule, a trade rule), asked for a number one of our creates answered: they
//! are asked for X4's own once it is known. A page that keeps the number of the rule it made finds it again (C's
//! uifac_read_decide). Each is a claim on a guard entry of the group `reads`, which refuses nothing.
use x4::Ordering::SeqCst;
use x4::c::Word;
use x4::{Address, CText};

use super::c_api::{self, GUARD_ENTRIES_MAX};
use super::state::STATE;
use super::tokens_resolve::{find, is_token};
use super::types::{KIND_BLACKLIST, KIND_FIGHT, KIND_TRADE};

/// One of X4's readers.
struct Read {
    /// Its export's name.
    name: CText,
    /// What it reads.
    kind: u8,
    /// Which argument the number is.
    id_at: u32,
}

/// A row of the table.
const fn read(name: &'static core::ffi::CStr, kind: u8, id_at: u32) -> Read {
    Read { name: CText::of(name), kind, id_at }
}

/// Readers in the table.
pub const COUNT: usize = 6;
/// The table, in C's order.
const READS: [Read; COUNT] = [
    read(c"GetBlacklistInfo2", KIND_BLACKLIST, 1),
    read(c"GetBlacklistInfoCounts", KIND_BLACKLIST, 0),
    read(c"GetFightRuleInfo", KIND_FIGHT, 1),
    read(c"GetFightRuleInfoCounts", KIND_FIGHT, 0),
    read(c"GetTradeRuleInfo", KIND_TRADE, 1),
    read(c"GetTradeRuleInfoCounts", KIND_TRADE, 0),
];
/// No guard entry: the table lacks the reader (Linux), it stays X4's.
const NONE: u16 = GUARD_ENTRIES_MAX as u16;

/// Behind the claims, at the arming.
pub fn claim() {
    for (r, read) in READS.iter().enumerate() {
        STATE.read_of.set_at(r, NONE);
        let name = read.name.bytes();
        for i in 0..c_api::guard_count().min(GUARD_ENTRIES_MAX) {
            let is_it =
                c_api::guard_group(i) == c_api::GUARD_GROUP_READS && c_api::guard_name(i).bytes() == name;
            if is_it && c_api::guard_claim(i) != 0 {
                STATE.read_of.set_at(r, i as u16);
            }
        }
    }
    STATE.reads_mapped.store(0, SeqCst);
    STATE.friends_rules.store(0, SeqCst);
    STATE.owners_calls.store(0, SeqCst);
}

/// One of X4's readers in a local phase. 0: nothing of ours, or not known yet: X4's function is asked as it was.
pub fn resolve(index: u32, frame: Address, ret: Option<Word<u64>>) -> i32 {
    let Some(read) = (0..COUNT).find(|&r| u32::from(STATE.read_of.at(r)) == index).map(|r| &READS[r]) else {
        return 0;
    };
    let token = c_api::guard_arg(frame, read.id_at) as i32;
    let real = if is_token(token) { find(u32::from(read.kind), token as u32) } else { None };
    let Some(real) = real else { return 0 };
    let real = u64::from(real as u32);
    let at = x4::image::address_in(c_api::image_base(), c_api::guard_rva(index));
    let Some(ask) = at.as_c_fn::<extern "C" fn(u64, u64) -> u64>() else { return 0 };
    let answer = if read.id_at == 0 { ask(real, 0) } else { ask(c_api::guard_arg(frame, 0), real) };
    ret.expect("uifac_claim_decide ret").set(answer);
    STATE.reads_mapped.fetch_add(1, SeqCst);
    1
}
