//! X4MP_PERSON_SIZE (default `1`, `stations`): a script is told the same size of a person on every PC.
//!
//! A script can ask how large a thing is (`size`, `safesize`, `length`, `width`, `height`, the distance between two boxes).
//! Of a person X4 answers with the box of the body it has loaded and moves for the picture, and with an empty box while
//! there is none. So the answer hangs on where this PC's player stands and on how far the figure's movement has come
//! here. In four games of players a mod asked for a safe place beside a gate with the size of its pilot; with a player
//! aboard, the place lay some metres elsewhere on each PC, and the ship parted in the step it set off.
//!
//! Here the answer is the one X4 gives for everybody nobody stands near: the empty box. Only the seven places where the
//! scripts ask are answered so; pictures, guns and people on foot keep X4's box.
//!
//! 0: X4's own, only counted; 1: ours. The same value on every client. A client that cannot put it in ends the session
//! (`stations::refused`).
//! History: docs/native/history/person_size.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::hook::Code;
use x4::{Address, Cell, Row, gate, image, patch};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_PERSON_SIZE";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch not set: nothing of this is put in.
const UNSET: u32 = 2;

/// X4's answer to who asks a thing for its box: whatever its class says.
const BOX: u32 = 0x0034_ee10;
/// The tables of the people with a body: the world's, the players' own figures.
const TABLES: [u32; 2] = [0x02b3_8a48, 0x02b3_29a8];
/// The answer's place in them.
const PLACE: u32 = 662 * size_of::<usize>() as u32;
/// The box of a person without a body.
const EMPTY: u32 = 0x06b6_6000;

/// The seven places in the scripts' look at a thing (0xcedeb0) that ask for its box: two distances between boxes, then
/// `size`, `safesize`, `width`, `height`, `length`.
const ASKS: [u32; 7] =
    [0x00cf_24d7, 0x00cf_2979, 0x00d0_8b9b, 0x00d0_8bb8, 0x00d0_8bdd, 0x00d0_8c11, 0x00d0_8c4c];
/// What stands there: a call through the thing's table.
const ASK: [u8; 6] = [0xff, 0x92, 0xb0, 0x14, 0x00, 0x00];

/// [box]: its radius.
const RADIUS: usize = 0x20;

/// X4's own answer: the thing.
type BoxOf = extern "C" fn(Address) -> Address;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// Where the seven calls come back to in this build of X4 (written before the first call can come).
static BACK: [Cell<Address>; ASKS.len()] = [const { Cell::new(Address::NULL) }; ASKS.len()];

/// How often a script asked in a step.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// How often this PC had a body there.
static BODIES: AtomicU64 = AtomicU64::new(0);
/// The step of the last of those, and its radius' bits.
static LAST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The switch: 0, 1, or `UNSET` (no build of ours: the native Linux X4).
fn requested() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = read(text.get(..length).unwrap_or(&[]));
    SWITCHED.store(value, Relaxed);
    value
}

/// The switch's value for its text.
fn read(text: &[u8]) -> u32 {
    match text {
        b"0" => 0,
        b"1" => 1,
        _ => UNSET,
    }
}

/// A step begins (frame thread): the entries are ours before its first script runs, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if requested() != UNSET => {
            let is_taken = arm();
            if !is_taken {
                let _ = entries(false);
            }
            ARMED.store(if is_taken { 1 } else { 2 }, Relaxed);
        }
        1 if !TABLES.iter().all(|table| entry(*table).load_plain::<Address>() == ours()) => {
            ARMED.store(2, Relaxed);
        }
        _ => {}
    }
}

/// This client could not take X4's answer, or lost it: the others go on with ours.
pub(crate) fn refused() -> bool {
    requested() == 1 && ARMED.load(Relaxed) == 2
}

/// Both entries ours, or false.
fn arm() -> bool {
    for (ask, back) in ASKS.iter().zip(&BACK) {
        if !image::bytes_are(*ask, &ASK) {
            return false;
        }
        back.set(image::address(*ask).offset(ASK.len()));
    }
    entries(true)
}

/// The place of the answer in `table`.
fn entry(table: u32) -> Address {
    image::address(table + PLACE)
}

/// Our answer.
fn ours() -> Address {
    Code::of::<unsafe extern "C" fn()>(x4psize_box_of).address()
}

/// Both tables' entries ours (`on`), or X4's again; false: one was somebody else's.
fn entries(on: bool) -> bool {
    let x4s = image::address(BOX);
    let (from, to) = if on { (x4s, ours()) } else { (ours(), x4s) };
    TABLES.iter().fold(true, |all, table| {
        let entry = entry(*table);
        let holds = entry.load_plain::<Address>();
        // on the way back an entry that never was ours stays as it is
        (holds == to || !on && holds != from || patch::swap_entry(entry, from, to)) && all
    })
}

/// At the gate's stop; the counts begin anew with the next session.
pub(crate) fn restore() -> bool {
    let is_back = ARMED.swap(0, Relaxed) == 0 || entries(false);
    for count in [&ASKED, &BODIES].into_iter().chain(&LAST) {
        count.store(0, Relaxed);
    }
    is_back
}

/// The box of `person` for the caller behind `back`.
extern "C" fn box_of(person: Address, back: Address) -> Address {
    let x4s = image::address(BOX).as_c_fn::<BoxOf>().map_or(Address::NULL, |x4s| x4s(person));
    if !BACK.iter().any(|ask| ask.get() == back) {
        return x4s;
    }
    let empty = image::address(EMPTY);
    note(x4s, empty);
    answer(requested(), x4s, empty)
}

/// What a script gets: the empty box, or X4's own answer while the switch only counts.
fn answer(switch: u32, x4s: Address, empty: Address) -> Address {
    if switch == 1 { empty } else { x4s }
}

/// Counts an ask of a script in a step.
fn note(x4s: Address, empty: Address) {
    if !(gate::active() && gate::boot_phase() == 3 && gate::tick() != 0 && gate::on_frame_thread()) {
        return;
    }
    ASKED.fetch_add(1, Relaxed);
    if x4s != empty && !x4s.is_null() {
        BODIES.fetch_add(1, Relaxed);
        LAST[0].store(gate::tick(), Relaxed);
        LAST[1].store(x4s.offset(RADIUS).load_plain::<u32>().into(), Relaxed);
    }
}

x4::return_address_hook!(x4psize_box_of, box_of, 1);

/// The status row's fields. `ps_armed` 1 ours, 2 refused; `ps_on` 1 the empty box, 0 X4's own. Alike on every PC:
/// `ps_asks`. A PC's own: how often it had a body there (`ps_bodies`), the last as step:radius (its bits; `ps_last`).
/// A body on one PC alone, or another radius = here two PCs would have parted without us.
pub(crate) fn fields(row: &mut Row<'_>) {
    if requested() == UNSET {
        return;
    }
    row.uint("ps_armed", ARMED.load(Relaxed)).uint("ps_on", requested());
    row.u64("ps_asks", ASKED.load(Relaxed)).u64("ps_bodies", BODIES.load(Relaxed));
    let [step, radius] = [0, 1].map(|at: usize| LAST[at].load(Relaxed));
    row.u64("ps_last", step).append_text(":").append_hex64(radius);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its two values, and nothing for any other text.
    #[test]
    fn the_switch_has_two_values() {
        assert_eq!([&b"0"[..], b"1", b"", b"2", b"11"].map(read), [0, 1, UNSET, UNSET, UNSET]);
    }

    /// Two PCs, one with a body and one without: a script is told the same, and with the switch off it is not.
    #[test]
    fn a_body_changes_nothing() {
        let (body, empty) = (Address::new(0x5000), Address::new(0x6000));
        assert_eq!(answer(1, body, empty), answer(1, empty, empty));
        assert_eq!(answer(1, body, empty), empty);
        assert_ne!(answer(0, body, empty), answer(0, empty, empty));
    }

    /// The call X4 makes there goes through the very place of the tables that is ours.
    #[test]
    fn the_call_is_the_entry() {
        assert_eq!(u32::from_le_bytes([ASK[2], ASK[3], ASK[4], ASK[5]]), PLACE);
    }
}
