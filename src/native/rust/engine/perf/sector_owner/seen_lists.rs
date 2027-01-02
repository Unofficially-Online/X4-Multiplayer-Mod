//! WHOM A RADAR NAMED, list by list, in the log of a test (`X4MP_LOOK_RAYS=1`, each PC's own; without it no line is written).
//! MEASURED why (fightin1-0595w16-looks, in step for 22,299 steps): `sown_io_sum` came apart in three lists a script got, behind
//! 19,700, 19,880 and 20,600, and `sown_hn_sum` in six a pilot heard of, while no ship, drone or missile was there on one PC alone.
//! No log said which radar, nor whom it named.
//!
//! `sees step=N s <radar> <many> <sum> <other sum>`, a line for each list of a radar in a sector every PC works out: `s` a script got it
//! (`in_order`), `h` its pilot heard of it (`heard_order`). `many` is how many it named, the first sum that of their keys, the other
//! that of a number of each key. Where one PC's list has one thing more, the difference of the first sums IS ITS KEY; where one
//! stands for another, both differences together tell the two among the keys of the log. The order is in `sown_io_sum` alone.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use x4::{Row, gate, lockstep, net};

use crate::diagnostics::crash_note::note_aside;

/// The switch of the looks ahead (pipe_path/look_rays.rs): one for all such logs.
const SWITCH: &CStr = c"X4MP_LOOK_RAYS";
/// The most bytes of a line.
pub(super) const LINE: usize = 128;
/// A script got the list.
pub(super) const SCRIPT: char = 's';
/// The pilot heard of it.
pub(super) const HEARD: char = 'h';

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(false);

/// How many, the sum of their keys, and that of a number of each.
pub(super) type Sums = [u64; 3];

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(length == 1 && text[0] == b'1', Relaxed);
}

/// The sums of a list with these keys.
pub(super) fn sums(keys: impl Iterator<Item = u64>) -> Sums {
    keys.fold([0; 3], |[many, sum, other], key| {
        [many + 1, sum.wrapping_add(key), other.wrapping_add(lockstep::mix(key))]
    })
}

/// The radar with the key `radar`, in a sector every PC works out, named the list with these `sums`.
pub(super) fn tell(whom: char, radar: u64, sums: Sums) {
    if IS_ON.load(Relaxed) {
        let mut text = [0; LINE];
        let length = line(&mut text, gate::tick(), whom, radar, sums);
        note_aside::write(&text[..length]);
    }
}

/// Its line into `text`; how long it is.
pub(super) fn line(text: &mut [u8], tick: u64, whom: char, radar: u64, [many, sum, other]: Sums) -> usize {
    let mut row = Row::begin(text);
    row.append_text("sees step=").append_u64(tick);
    row.append_text(if whom == SCRIPT { " s " } else { " h " }).append_hex_u64(radar);
    row.append_text(" ").append_u64(many).append_text(" ").append_hex_u64(sum);
    row.append_text(" ").append_hex_u64(other).append_text("\n");
    usize::try_from(row.end()).unwrap_or(0)
}
