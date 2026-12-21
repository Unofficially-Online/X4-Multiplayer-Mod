//! The script table comparator's answer (C's oc_less): X4's address order, or the ID order for wares and macros.
use x4::Address;
use x4::data::{r#macro, value, ware};

use super::ids_read::read_id;
use super::state::STATE;
use super::types::{Mode, TYPE_FACTION, TYPE_MACRO, TYPE_WARE};

/// C's memcmp over `length` bytes read in place: the first differing bytes' difference, 0 when equal.
fn compare_bytes(a: Address, b: Address, length: usize) -> i32 {
    for i in 0..length {
        let x = a.offset(i).load_plain::<u8>();
        let y = b.offset(i).load_plain::<u8>();
        if x != y {
            return i32::from(x) - i32::from(y);
        }
    }
    0
}

/// Whether ware, faction or macro `a` sorts before `b` by ID (C's oc_id_less): None when either ID is unreadable or
/// both IDs are the same text.
fn resolve_id_less(kind: i32, a: Address, b: Address) -> Option<bool> {
    let at = if kind == TYPE_WARE || kind == TYPE_FACTION { ware::ID } else { r#macro::NAME };
    let (text_a, length_a) = read_id(a, at)?;
    let (text_b, length_b) = read_id(b, at)?;
    let c = compare_bytes(text_a, text_b, length_a.min(length_b));
    if c == 0 && length_a == length_b {
        return None;
    }
    Some(if c != 0 { c < 0 } else { length_a < length_b })
}

/// Called through the comparator's stub with two script values of the same type: 1 when `a` sorts before `b`.
/// X4's payload order, or for two different wares/factions/macros their ID order in 'canonical'.
pub fn resolve_less(a: Address, b: Address) -> u64 {
    let x = a.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
    let y = b.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
    let native = x < y;
    let kind = a.offset(value::proposed::SCRIPT_VALUE_TYPE).load_plain::<i32>();
    let is_ware = kind == TYPE_WARE;
    let is_macro = kind == TYPE_MACRO;
    if (is_ware || is_macro || kind == TYPE_FACTION) && x != y {
        if is_ware {
            STATE.less_ware.bump();
        } else if is_macro {
            STATE.less_macro.bump();
        }
        let by_id = resolve_id_less(kind, Address::new(x as usize), Address::new(y as usize));
        if let Some(by_id) = by_id
            && by_id != native
        {
            if is_ware {
                STATE.inverted_ware.bump();
            } else if is_macro {
                STATE.inverted_macro.bump();
            }
            if STATE.mode.get() == Mode::CANONICAL {
                return u64::from(by_id);
            }
        }
    }
    u64::from(native)
}
