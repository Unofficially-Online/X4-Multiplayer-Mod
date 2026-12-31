//! A claimed call's record at the capture (C's uibuild_xmm, uibuild_plot_faction, uibuild_encode): its arguments
//! taken from the guard's frame one spec letter at a time and written by the record writer; a component tagged, a
//! token or the plot of this batch bound to the earlier record that makes it, the stock structs read whole.
use x4::{Address, CText};

use super::c_api::{self, Claim, Writer};
use super::loadout_write::{loadout_write, transfer2_write, type_ids_write};
use super::record_write::{self, Text, component, count, put, read, read_bytes, string, u8, u16, u32, u64};
use super::state::STATE;
use super::types::{
    Actor, FACTION_ID, PRED_BIND, REF_RESULT, REF_ZERO, SLOTS, Task6Info, Transfer, TransferInfo2,
};

/// Where the guard's shared routine saved xmm0, below the integer registers of `frame`.
const XMM_BELOW_FRAME: usize = 0x40;
/// The bytes between two saved xmm registers.
const XMM_STRIDE: usize = 16;
/// The bytes of a UIPosRot ('P').
const POS_ROT_BYTES: usize = 24;
/// The bytes of a Coord3D ('C').
const COORD_BYTES: usize = 12;
/// The register arguments that can carry a float (xmm0..3).
const FLOAT_REGISTERS: usize = 4;

/// The float argument `i` (xmm0..3) as the guard's shared routine saved it at `frame`, as its bits.
pub fn xmm(frame: Address, i: u32) -> u32 {
    let at = frame.value().wrapping_sub(XMM_BELOW_FRAME).wrapping_add(XMM_STRIDE * i as usize);
    Address::new(at).load_plain::<u32>()
}

/// ReserveBuildPlot's faction argument (`i` 1) in factions mode for slots 2+: "player" or the slot's own ID become
/// the slot's own ID; anything else is "faction". Every other argument stays `given`.
fn plot_faction(claim: &Claim, i: usize, given: Address, w: &mut Writer) -> Address {
    let slot = c_api::capture_slot() as usize;
    if !claim.name.is(c"ReserveBuildPlot")
        || i != 1
        || STATE.factions.get() == 0
        || !(2..=SLOTS).contains(&slot)
    {
        return given;
    }
    let own_at = c_api::faction_id_address(slot - 1);
    let own_id = c_api::faction_id_text(slot - 1);
    let mut text: Text = [0; _];
    // C reads the given text into a 49-byte buffer (FOUND-BUGS: a longer text overruns it); here into a whole
    // string's room, with the same answer
    let read =
        if own_id.is_empty() || given.is_null() { None } else { record_write::string_read(given, &mut text) };
    let Some(n) = read.filter(|&n| n <= FACTION_ID) else {
        w.why = CText::of(c"faction");
        return given;
    };
    let text = &text[..n];
    if text == b"player" || text == own_id {
        return own_at;
    }
    w.why = CText::of(c"faction");
    given
}

/// The last open record (from the end) whose claim binds the plot ('B': ReserveBuildPlot of this batch).
fn plot_record() -> Option<u32> {
    (0..STATE.open_records.get()).rev().find(|&r| {
        let k = STATE.open_claim.at(r as usize);
        k != 0 && c_api::claim(u32::from(k) - 1).pred == PRED_BIND
    })
}

/// The last open record whose predicted token is `token` ('t': AddBuildTask6 of this batch).
fn token_record(token: u64) -> Option<u32> {
    (0..STATE.open_records.get())
        .rfind(|&r| STATE.tokens.at(r as usize) == token && STATE.open_claim.at(r as usize) != 0)
}

/// An array of `n` entries of `size` bytes at `array`: entry `index`'s address.
fn entry_at(array: Address, size: usize, index: u32) -> Address {
    Address::new(array.value().wrapping_add(size * index as usize))
}

/// The record of `claim` called with the arguments in `frame`: false when it cannot be encoded (`w.why` says why).
pub fn encode(claim: &Claim, frame: Address, w: &mut Writer) -> bool {
    let spec = claim.spec.bytes().expect("uibuild_claim spec");
    for (i, &letter) in spec.iter().enumerate() {
        if !w.why.is_null() {
            break;
        }
        let a = c_api::arg(frame, i);
        let at = Address::new(a as usize);
        match letter {
            b'h' | b'k' | b'n' => {}
            b'Q' => c_api::plan_out(w, c_api::arg(frame, 0), a),
            b'I' => component(w, a, false),
            b'i' => component(w, a, true),
            b'B' => {
                if a != 0 {
                    component(w, a, false);
                } else if let Some(r) = plot_record() {
                    u8(w, REF_RESULT);
                    u8(w, r);
                } else {
                    u8(w, REF_ZERO);
                }
            }
            b't' => match token_record(a) {
                Some(r) => {
                    u8(w, REF_RESULT);
                    u8(w, r);
                }
                None => w.why = CText::of(c"token"),
            },
            b'K' => {
                let container = c_api::component_of(c_api::arg(frame, 0));
                if let Some((list, index)) = super::tasks_find::find(container, a) {
                    // the task's mark (its macro and faction): the place alone without it
                    // a factions slot 2+ sees its own faction as "player": the mark names it by its ID
                    let slot = c_api::capture_slot() as usize;
                    let own = STATE.factions.get() != 0
                        && (2..=SLOTS).contains(&slot)
                        && !c_api::faction_id_text(slot - 1).is_empty();
                    let player_as = if own {
                        c_api::faction_id_address(slot - 1).value() as *const u8
                    } else {
                        core::ptr::null()
                    };
                    let mark = c_api::task_mark(a, player_as);
                    u8(w, if mark != 0 { list | super::x4_needs::TASK_MARKED } else { list });
                    u32(w, index);
                    if mark != 0 {
                        u32(w, mark);
                    }
                } else {
                    w.why = CText::of(c"task");
                }
            }
            b'U' if c_api::unit_company(a).is_null() => w.why = CText::of(c"unmapped"),
            b'U' | b'u' => u64(w, a),
            b'b' => u8(w, (a & 0xff) as u32),
            b's' => string(w, at, false),
            b'z' => {
                let text = plot_faction(claim, i, at, w);
                string(w, text, true);
            }
            b'f' => {
                if i >= FLOAT_REGISTERS {
                    w.why = CText::of(c"float");
                } else {
                    u32(w, xmm(frame, i as u32));
                }
            }
            b'F' => u32(w, a as u32),
            b'P' => bytes_out::<POS_ROT_BYTES>(at, w),
            b'C' => bytes_out::<COORD_BYTES>(at, w),
            b'L' => loadout_write(w, at),
            b'T' => {
                if let Some(t) = read::<TransferInfo2>(at, w) {
                    // removed, added, transferred
                    for list in t.lists {
                        transfer2_write(w, list.at, list.count);
                    }
                }
            }
            b'X' => {
                if a == 0 {
                    u8(w, 0);
                } else if let Some(x) = read::<Task6Info>(at, w) {
                    u8(w, 1);
                    // blacklists, fight rules
                    for list in x.lists {
                        type_ids_write(w, list.at, list.count);
                    }
                    string(w, x.paint, true);
                }
            }
            b'G' => {
                if let Some(g) = read::<Actor>(at, w) {
                    component(w, g.entity, true);
                    component(w, g.person_controllable, true);
                    u64(w, g.seed);
                }
            }
            b'N' => {
                let n = count(c_api::arg(frame, i + 1), w);
                u16(w, n);
                for e in 0..n {
                    if !w.why.is_null() {
                        break;
                    }
                    if let Some(seed) = read::<u64>(entry_at(at, 8, e), w) {
                        u64(w, seed);
                    }
                }
            }
            b'W' | b'w' => {
                // 32-bit values; the count is the spec's next n (from this letter on)
                let Some(count_at) = spec[i..].iter().position(|&l| l == b'n') else {
                    w.why = CText::of(c"spec");
                    continue;
                };
                let n = count(c_api::arg(frame, i + count_at), w);
                u16(w, n);
                for e in 0..n {
                    if !w.why.is_null() {
                        break;
                    }
                    if let Some(value) = read::<u32>(entry_at(at, 4, e), w) {
                        u32(w, value);
                    }
                }
            }
            b'R' => {
                let n = count(c_api::arg(frame, i + 1), w);
                u16(w, n);
                for e in 0..n {
                    if !w.why.is_null() {
                        break;
                    }
                    let Some(x) = read::<Transfer>(entry_at(at, size_of::<Transfer>(), e), w) else {
                        break;
                    };
                    string(w, x.role, true);
                    u64(w, x.seed);
                    u32(w, x.amount);
                }
            }
            _ => w.why = CText::of(c"spec"),
        }
    }
    w.why.is_null()
}

/// `N` bytes at `at`, read whole, into the record (nothing when the read fails).
fn bytes_out<const N: usize>(at: Address, w: &mut Writer) {
    let mut v = [0u8; N];
    if read_bytes(at, &mut v, w) {
        put(w, &v);
    }
}
