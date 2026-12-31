//! The gate.* methods of the player timer (C: players/lua/player_timer_lua.h).
use x4::lua::Lua;

use super::c_api;
use super::status_write::status;
use super::timer_arm::arm;

/// Bytes of the status row's buffer. MEASURED: the row filled 469 of 512 in games of up to 12,000 steps (kit 0562), and with five
/// more numbers (kit 0563) it was cut from step 37 on, which is an error row in the log.
const STATUS_BYTES: usize = 2048;

/// gate.player_timer(): arming, before the first admitted frame; 1 armed.
pub fn player_timer(lua: &mut Lua) -> i32 {
    let armed = arm();
    lua.push_number(f64::from(armed));
    1
}

/// gate.player_timer_status(): the module's status row, or nil.
pub fn player_timer_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    lua.push_status_row(c"player_timer_status", &mut out, |row| {
        if c_api::accept_ui() != 0 {
            status(row);
            row.end()
        } else {
            0
        }
    });
    1
}

#[cfg(test)]
mod tests {
    use super::STATUS_BYTES;
    use crate::players::player_timer::{fleet_pass, memory_pass, status_write};

    /// The row has room for every number as long as a number gets, 20 letters, whatever the session does.
    #[test]
    fn the_row_has_room_for_the_longest_numbers() {
        let mut out = [0u8; 2 * STATUS_BYTES];
        let mut row = x4::Row::begin(&mut out);
        status_write::timer(&mut row);
        fleet_pass::written(&mut row);
        memory_pass::written(&mut row, [0; 5]);
        let length = row.finish();
        let numbers = out[..length].iter().filter(|&&letter| letter == b'=').count();
        assert!(numbers > 30, "{numbers}: the row is not whole");
        assert!(length + 19 * numbers < STATUS_BYTES, "{length} letters, {numbers} numbers");
    }
}
