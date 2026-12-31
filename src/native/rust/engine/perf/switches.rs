//! The perf switches: environment keys read at arming (X4MP_BACKGROUND, X4MP_BACKGROUND_WORKERS, X4MP_PICTURE).
//! A module keeps its own default for an unset key; '=0' turns a default-on switch off.
use core::ffi::CStr;

use x4::{AtomicU32, Ordering, Row, net};

use super::sector_owner;

/// Our bank writer (perf/bank_writer): 1 (unset: the default) the view-cache pass's objects written on X4's job
/// threads, 2 the same walk on the frame thread alone; '=0' (the off switch): X4's pass.
pub(crate) const BANK_PAR: &CStr = c"X4MP_BANK_PAR";

/// The parts a game whose sectors have owners cannot have: there each of them reads as '0', on every PC, for the plan
/// of the owners is every PC's. They are the two passes made before their step: what another PC tells of a ship is
/// carried out between two steps, and such a pass has seen that ship where it was before.
///
/// Our trade search and our safe places see to it themselves (`sector_owner::safe::on_one_side`).
const NOT_WITH_OWNERS: [&CStr; 2] = [c"X4MP_PATH_EARLY", c"X4MP_TRAFFIC_EARLY"];
/// Which of them were asked for and are off for that reason: bit i is NOT_WITH_OWNERS[i].
static LEFT_OFF: AtomicU32 = AtomicU32::new(0);

/// The value of the environment key `name` into `out`; its length, 0 when unset (or longer than `out`).
pub(crate) fn setting(name: &CStr, out: &mut [u8]) -> u32 {
    let length = net::environment_variable(name, out);
    match NOT_WITH_OWNERS.iter().position(|part| *part == name) {
        Some(part) if sector_owner::requested() => without(part, length, out),
        _ => length,
    }
}

/// Part `part` of NOT_WITH_OWNERS, whose key has `length` bytes in `out`, in a game with owners: '0', and noted when
/// it was asked for.
fn without(part: usize, length: u32, out: &mut [u8]) -> u32 {
    if length == 0 || out.get(..length as usize) == Some(b"0") {
        return length;
    }
    LEFT_OFF.fetch_or(1 << part, Ordering::Relaxed);
    out[0] = b'0';
    1
}

/// The parts that were asked for and are off because sectors have owners (`sown_without`).
pub(crate) fn owner_fields(row: &mut Row<'_>) {
    row.uint("sown_without", LEFT_OFF.load(Ordering::Relaxed));
}

#[cfg(test)]
mod tests {
    use super::{LEFT_OFF, Ordering, without};

    #[test]
    fn a_part_that_owners_exclude_reads_as_off_and_is_noted() {
        LEFT_OFF.store(0, Ordering::Relaxed);
        let mut text = *b"\0\0\0\0";
        assert_eq!(without(0, 0, &mut text), 0, "unset stays unset");
        text = *b"0\0\0\0";
        assert_eq!((without(1, 1, &mut text), text[0]), (1, b'0'));
        assert_eq!(LEFT_OFF.load(Ordering::Relaxed), 0, "nobody asked for them");
        text = *b"1/2\0";
        assert_eq!((without(0, 3, &mut text), text[0]), (1, b'0'));
        text = *b"2\0\0\0";
        assert_eq!((without(1, 1, &mut text), text[0]), (1, b'0'));
        assert_eq!(LEFT_OFF.load(Ordering::Relaxed), 0b11);
    }
}
