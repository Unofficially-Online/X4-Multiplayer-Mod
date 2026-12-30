//! Whose a hold is, by the calls on X4's stack.
//!
//! A mission has two records of a way: the one its script made (+0x2c0 of its entry, the same on every PC), and the
//! guidance's (+0x420), which X4 fills on the PC where the mission is the active one. Both go through the same few
//! functions, so whose it is shows in who called them. READ in X4 9.00, each place by hand.
use core::ops::Range;

use x4::{Address, image, os};

use super::super::c_api;
use crate::determinism::creation::guidance_local;

/// Functions whose every hold and letting go is this PC's own, first and behind the last byte: the guidance's update
/// (the script's record copied, a way looked for, the two exchanged, the old way let go), the same when a script asks for
/// it, and the map's picture (the missions it draws, copied and let go again).
const FUNCTIONS: [Range<u32>; 3] =
    [0x0113_cbd0..0x0113_cf4b, 0x0113_fb30..0x0113_fd54, 0x00dc_3a00..0x00dc_8db5];

/// A call that does nothing but for the guidance's record: where it returns to, and whom it calls (0: the zone's own
/// virtual function, there and then).
const CALLS: [(u32, u32); 8] = [
    // the entries move to a larger list: the copy, and the old one let go
    (0x0115_50ee, COPY),
    (0x0115_9081, 0),
    // the entries are copied one by one
    (0x0115_a045, COPY),
    // an entry goes, and those behind it move up
    (0x0115_8791, COPY),
    (0x0115_87c2, 0),
    (0x0115_8914, CLEAR),
    // another mission becomes the active one, and a new one that is active at once
    (0x0113_b98a, RESET),
    (0x0113_bcb3, RESET),
];
/// X4 copies a record and holds what the copy names.
const COPY: u32 = 0x0114_3850;
/// X4 lets go what a record names.
const CLEAR: u32 = 0x0114_4560;
/// X4 makes a record empty.
const RESET: u32 = 0x0114_3ff0;

/// X4's code that handles the records, and the map: only from there a hold's calls are looked at.
const RECORDS: [Range<u32>; 2] = [0x0110_0000..0x0116_0000, 0x00db_0000..0x00e8_4000];

/// `call rel32`, and its bytes.
const CALL: (u8, u32) = (0xe8, 5);
/// `call [rax + 0x1350]`: a zone's letting go.
const LETS_GO: [u8; 6] = [0xff, 0x90, 0x50, 0x13, 0x00, 0x00];

/// The call that returns to `back` lies in that code.
pub(super) fn is_record(back: u32) -> bool {
    RECORDS.iter().any(|code| code.contains(&back))
}

/// This PC shows something, between two steps: its menus, its pictures. What a menu's click does on every PC is not that.
pub(super) fn is_shown() -> bool {
    let me = os::thread_id();
    if me == c_api::ui_thread() {
        return c_api::replay_dispatch_depth() == 0
            && (c_api::presentation_open() || c_api::runtime_ids_scope_thread() == me);
    }
    c_api::runtime_ids_scope_thread() == me
}

/// The same by the calls: a way that a menu looks for, or this player's own course.
pub(super) fn is_ui(frames: &[u32]) -> bool {
    c_api::runtime_ids_sealed()
        && c_api::replay_dispatch_depth() == 0
        && (c_api::is_ui_route(frames)
            || (c_api::guidance_local_on() && frames.contains(&c_api::guidance_route_return())))
}

/// The script of this player's own course does it: `Guidance`, which runs on this PC alone, within a step as well, as
/// when it ends the course because the ship is there.
pub(super) fn is_course() -> bool {
    guidance_local::is_script_open()
}

/// These calls are this PC's own.
pub(super) fn is_own(frames: &[u32]) -> bool {
    frames.iter().any(|at| {
        FUNCTIONS.iter().any(|function| function.contains(at)) || CALLS.iter().any(|(back, _)| back == at)
    })
}

/// The running X4 has these calls where they are named here.
pub(super) fn is_known() -> bool {
    CALLS.iter().all(|&(back, whom)| {
        if whom == 0 {
            return image::bytes_are(back - LETS_GO.len() as u32, &LETS_GO);
        }
        let base = Address::new(image::base() as usize);
        let [call, far @ ..] = image::bytes_in::<5>(base, back - CALL.1);
        let behind = image::address(back - CALL.1).value() + CALL.1 as usize;
        call == CALL.0
            && behind.wrapping_add_signed(i32::from_le_bytes(far) as isize) == image::address(whom).value()
    })
}
