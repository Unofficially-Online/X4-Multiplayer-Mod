//! Every call once in the log: who sees it and why. MD_MEDIA's `calls=` holds the calls since the row before, each as
//! step:player/reason/ship/company/order/script. Numbers only, no name of a person or a ship.
use x4::{Address, Cell, Row};

use crate::players::missions::mission_owners::{Caller, caller_of_person, caller_of_script};

use super::c_api;
use super::x4_needs;

/// Calls kept between two rows.
const KEPT: usize = 12;

/// Why this player sees the call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Their own mission or script.
    Own,
    /// Their conversation.
    Talk,
    /// The caller's ship: its last order was theirs, or else its company is theirs.
    Command,
    /// The scope that is open.
    Scope,
    /// A story of the world: player one.
    World,
    /// A pilot nobody has given an order: player one.
    Pilot,
    /// Nobody was chosen: every player sees it.
    All,
}

/// One call.
#[derive(Clone, Copy)]
struct Call {
    /// The step it was made in.
    step: u64,
    /// The player who sees it; 0 every player.
    show: u32,
    /// Why them.
    why: Why,
    /// Whose ship calls.
    caller: Caller,
    /// The script or cue that made it, as `script_number`.
    script: u32,
}

/// A place nothing was written to.
const EMPTY: Call = Call { step: 0, show: 0, why: Why::All, caller: Caller::NONE, script: 0 };
/// The last calls, in a ring (the frame thread).
static CALLS: Cell<[Call; KEPT]> = Cell::new([EMPTY; KEPT]);
/// Calls made.
static MADE: Cell<usize> = Cell::new(0);
/// Calls the rows have shown.
static TOLD: Cell<usize> = Cell::new(0);

/// A script's name as a number: FNV-1a, 32 bits; 0 for no name.
fn script_number(name: &[u8]) -> u32 {
    if name.is_empty() {
        return 0;
    }
    name.iter().fold(0x811c_9dc5, |hash, &byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

/// A call was made: `show` sees it.
pub fn note(made: Address, show: u32, why: Why) {
    let by_script = caller_of_script(c_api::ai_context());
    let caller = if by_script == Caller::NONE {
        x4_needs::actor(made).map_or(Caller::NONE, caller_of_person)
    } else {
        by_script
    };
    let script = c_api::script_name().bytes().map_or(0, script_number);
    let made = MADE.get();
    CALLS.set_at(made % KEPT, Call { step: c_api::step(), show, why, caller, script });
    MADE.set(made + 1);
}

/// The word of a reason: a ship's last order, or else its company.
fn word(call: &Call) -> &'static str {
    match call.why {
        Why::Own => "own",
        Why::Talk => "talk",
        Why::Command if call.caller.ordered == call.show => "order",
        Why::Command => "company",
        Why::Scope => "scope",
        Why::World => "world",
        Why::Pilot => "pilot",
        Why::All => "all",
    }
}

/// One call's words.
fn put(row: &mut Row, call: &Call) {
    row.append_u64(call.step).append_text(":").append_uint(call.show);
    row.append_text("/").append_text(word(call)).append_text("/");
    let caller = &call.caller;
    // The number every PC knows the ship by; without one this PC's own.
    match (caller.ship, c_api::portable_of(caller.ship)) {
        (0, _) => row.append_text("-"),
        (own, 0) => row.append_text("r").append_hex_u64(own),
        (_, portable) => row.append_hex_u64(portable),
    };
    row.append_text("/").append_uint(caller.company);
    row.append_text("/").append_uint(caller.ordered).append_text(if caller.outer { "^" } else { "" });
    row.append_text("/").append_hex(call.script);
}

/// The calls since the row before; `+n` for those the ring no longer holds.
pub fn write(row: &mut Row) {
    row.key("calls");
    let (made, told) = (MADE.get(), TOLD.get());
    let first = told.max(made.saturating_sub(KEPT));
    if made == told {
        row.append_text("-");
    }
    for at in first..made {
        if at != first {
            row.append_text(",");
        }
        put(row, &CALLS.at(at % KEPT));
    }
    if first != told {
        row.append_text("+").append_u64((first - told) as u64);
    }
    TOLD.set(made);
}

/// The words and numbers of a call.
#[cfg(test)]
mod tests {
    use super::*;

    /// An order names the player who gave it; a call for another player came by the company.
    #[test]
    fn order_or_company() {
        let caller = Caller { ship: 5, company: 2, ordered: 0, outer: false };
        let call = Call { step: 9, show: 2, why: Why::Command, caller, script: 0 };
        assert_eq!(word(&call), "company");
        assert_eq!(word(&Call { caller: Caller { ordered: 2, ..caller }, ..call }), "order");
        assert_eq!(word(&Call { why: Why::World, show: 1, ..call }), "world");
    }

    /// The number of a script's name, as a reader computes it from X4's list of names.
    #[test]
    fn script_numbers() {
        assert_eq!(script_number(b""), 0);
        assert_eq!(script_number(b"a"), 0xe40c_292c);
        assert_eq!(script_number(b"foobar"), 0xbf9c_f968);
    }
}
