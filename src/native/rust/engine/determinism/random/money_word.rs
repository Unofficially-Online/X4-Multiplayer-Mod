//! X4MP_MONEY_WORD (default `1`, `stations`): what X4 says of the money of a faction without an account is rolled by a word of
//! its own.
//!
//! Most factions have no account. X4 has one for all of them that stands for nothing (`DummyAccount`, 0x96e0a0): who asks for its
//! money gets three quarters of a big number and a random part of the rest, rolled anew at every look, from the word that
//! everybody in the step throws from. And `FactionClass::AddMoney` (0x9dc550) looks there first, for what it notes, whenever
//! something is paid to such a faction, be it nothing at all. (READING)
//! IN A SECTOR WITH AN OWNER THAT IS ON ONE PC ALONE. MEASURED (row 402; crates2-0595u and its twin, every step's word of both PCs):
//! in 49 and 38 steps PC 1 threw once more, never PC 2, only while its player stood in a sector of PC 1's own, and as often as
//! a ship of the owner's took a crate. word402d-0595u named the place, with a watch on every write of the word (X4MP_WORD_WATCH):
//! a ship touches a crate, X4 empties it and pays what is in it to the ship's faction, 2 throws on PC 1 and none on PC 2, and
//! just these two steps were unlike. Whoever throws behind it in such a step gets another number on that PC.
//!
//! So the look has a word made of the step alone. All looks of one step get the same number then, on every PC, however often one
//! of them looks; X4 has nobody who needs two. Outside of a step, in a menu, X4's own word is left as it is.
//! Not `1`: X4's own, on every PC. The same value on every client. A client that can not put it in ends the session
//! (`stations::refused`), for a payment every PC makes would cost the word a number there alone.
//!
//! In the PERF_NEXT row, each PC's own: `sown_yc_on` 1 it stands, 2 it could not be put in; `sown_yc_looks`, looks in a step, each of
//! which would have cost the common word a number: unlike on two PCs says that this was needed and stands.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::facts::{Site, SiteKind};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, Row, gate, lockstep, tls};

use super::noise_word::around;
use super::wake_spot::in_step;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_MONEY_WORD";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;

/// X4 says how much money the account has that stands for nothing.
type Balance = extern "C" fn(Address) -> i64;

/// `push rbx; sub rsp, 0x20`: how it begins.
const HEAD: &[u8] = &[0x40, 0x53, 0x48, 0x83, 0xec, 0x20];
/// Where it is.
static PLACE: Site = Site::new(0x0096_e0a0, HEAD, None, 0, SiteKind::Entry, 0);

/// The domain of these words, "X4LMONEY".
const DOMAIN: u64 = 0x5834_4c4d_4f4e_4559;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The one.
static DOORS: Doors<1> = Doors::untaken();
/// See the head of the file.
static LOOKS: AtomicU64 = AtomicU64::new(0);

/// The switch's value for its text; unset (no build of ours: the native Linux X4) is X4's own.
fn read(text: &[u8]) -> u32 {
    u32::from(text == b"1")
}

/// Ours is wanted.
fn is_wanted() -> bool {
    if SWITCHED.load(Relaxed) == UNREAD {
        let mut text = [0; 8];
        let length = switches::setting(SWITCH, &mut text) as usize;
        SWITCHED.store(read(text.get(..length).unwrap_or(&[])), Relaxed);
    }
    SWITCHED.load(Relaxed) == 1
}

/// The word of all looks in `step`.
const fn word(step: u64) -> u64 {
    lockstep::seed(DOMAIN, step, 0, 0, 0, 0)
}

/// In X4's place.
extern "C" fn on_balance(account: Address) -> i64 {
    let x4s = || DOORS.x4::<Balance>(0).map_or(0, |x4| x4(account));
    if !in_step() {
        return x4s();
    }
    let kept = |threw: bool| _ = LOOKS.fetch_add(threw.into(), Relaxed);
    around(word(gate::tick()), tls::random_word, |word| _ = tls::set_random_word(word), kept, x4s)
}

/// Where, and what stands there.
fn doors() -> [Door; 1] {
    [Door { at: PLACE.rva, head: HEAD, ours: Code::of::<Balance>(on_balance) }]
}

/// At the start of a step, on the frame thread: it is ours, tried once a session.
pub(crate) fn step_begin() {
    if is_wanted() {
        DOORS.take(&PLACE, doors);
    }
}

/// This client could not take X4's function: the others throw otherwise.
pub(crate) fn refused() -> bool {
    is_wanted() && DOORS.state() == 2
}

/// X4's function back, at the gate's stop; the count begins anew with the next session.
pub(crate) fn restore() -> bool {
    LOOKS.store(0, Relaxed);
    DOORS.give_back(doors)
}

/// The part of the PERF_NEXT row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("sown_yc_on", DOORS.state()).u64("sown_yc_looks", LOOKS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use super::*;

    /// X4's next number of a word.
    fn thrown(word: &Cell<u64>) -> u64 {
        let next = word.get().wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        word.set(next.rotate_right(30));
        word.get()
    }

    /// One look at the account in `step`, as X4 has it, but by the word of the step's looks.
    fn look(common: &Cell<u64>, step: u64) -> u64 {
        around(
            word(step),
            || Some(common.get()),
            |to| common.set(to),
            |threw| assert!(threw),
            || thrown(common),
        )
    }

    /// THE FAULT: one PC pays for a crate and the other does not. Whoever throws next has the same number on both now.
    #[test]
    fn a_payment_on_one_pc_costs_nobody_a_number() {
        let begin = || [const { Cell::new(0x27ca_1daa_0b93_34e6_u64) }; 2];
        let [here, there] = begin();
        thrown(&here);
        assert_ne!(thrown(&here), thrown(&there), "as X4 has it");
        let [here, there] = begin();
        look(&here, 1074);
        assert_eq!(thrown(&here), thrown(&there));
    }

    /// All looks of a step say the same, those of the next one something else.
    #[test]
    fn the_looks_of_a_step_are_alike() {
        let [here, there] = [const { Cell::new(1_u64) }, const { Cell::new(2_u64) }];
        assert_eq!(look(&here, 1074), look(&there, 1074));
        assert_ne!(look(&here, 1074), look(&here, 1078));
    }

    /// Only `1` is ours.
    #[test]
    fn the_switch_has_one_value() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"11"].map(read), [0, 0, 1, 0, 0]);
    }

    /// Our jump fits into the head.
    #[test]
    fn the_head_is_whole() {
        assert!(doors().iter().all(|door| (5..=16).contains(&door.head.len())));
    }
}
