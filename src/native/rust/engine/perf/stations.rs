//! The stations of the parallel step together (X4MP_PIPE_*, X4MP_FIGHT_*): the values a combined build gives them, the
//! host's values for a client whose X4 runs already, and the check that none that changes the order of the simulation's
//! work was refused on this client.
use core::ffi::CStr;

use x4::c::lua_State;
use x4::lua::Lua;
use x4::net;

use crate::determinism::attention::{plot_traffic, traffic_tells};
use crate::determinism::creation::{dead_objects, own_numbers, sign_order};
use crate::determinism::flight::spline_phase::beside;
use crate::determinism::flight::{place_boxes, rope_state};
use crate::determinism::navigation::highway_players::tunnel_rider;
use crate::determinism::navigation::{course_stays, left_leader, observe_speed};
use crate::determinism::physics::{ray_ties, zone_pending};
use crate::determinism::random::{flare_word, money_word, noise_word, tunnel_word, wake_spot};
use crate::determinism::scripts::{offer_order, person_size};
use crate::presentation::ui::scan_long::finds;

use super::{
    bubble_remerge, fight_guns, fight_move, oos_stride, pipe_events, pipe_path, safe_place, sector_owner,
    traffic_early,
};

/// A combined build's stations, for the environment keys nobody set ("0" there turns one off). Empty: all off.
const VALUES: &[(&CStr, &CStr)] = &[
    (c"X4MP_PIPE_EVENTS", c"2"),
    (c"X4MP_PIPE_CHECKS", c"2"),
    (c"X4MP_FIGHT_GUNS", c"70"),
    (c"X4MP_PIPE_FAR", c"2"),
    (c"X4MP_PIPE_FAR_PARTS", c"6"),
    (c"X4MP_FIGHT_MOVE", c"2"),
    (c"X4MP_PIPE_HUD", c"4"),
    (c"X4MP_PIPE_ANIM", c"2"),
    (c"X4MP_PIPE_SOUND", c"2"),
    (c"X4MP_WAKE_SPOT", c"2"),
    (c"X4MP_NOISE_WORD", c"1"),
    (c"X4MP_TUNNEL_WORD", c"1"),
    (c"X4MP_MONEY_WORD", c"1"),
    (c"X4MP_LOOK_NUMBERS", c"1"),
    (c"X4MP_JOIN_NUMBERS", c"1"),
    (c"X4MP_JOIN_VISION", c"1"),
    (c"X4MP_PLACE_BOXES", c"3"),
    (c"X4MP_SECTOR_SPEEDS", c"2"),
    (c"X4MP_V4_MENU", c"2"),
    (c"X4MP_OBSERVE_SPEED", c"2"),
    (c"X4MP_ROPE_LIVE", c"1"),
    (c"X4MP_COPY_COUNTS", c"1"),
    (c"X4MP_LEFT_LEADER", c"2"),
    (c"X4MP_COURSE_STAYS", c"2"),
    (c"X4MP_DOCK_PAUSE", c"1"),
    (c"X4MP_UNDOCK_LAST", c"3"),
    (c"X4MP_PATH_SLEEP", c"1"),
    (c"X4MP_PICTURE_STILL", c"2"),
    (c"X4MP_OFFER_ORDER", c"1"),
    (c"X4MP_PROBE_SCANS", c"0"),
    (c"X4MP_SIGN_ORDER", c"1"),
    (c"X4MP_PERSON_SIZE", c"1"),
    (c"X4MP_TALK_WAITS", c"1"),
    (c"X4MP_TALK_MENUS", c"1"),
    (c"X4MP_RAY_TIES", c"1"),
    (c"X4MP_PLOT_TRAFFIC", c"3"),
    (c"X4MP_TRAFFIC_TELLS", c"1"),
    (c"X4MP_SCOPE_ORDERS", c"1"),
    (c"X4MP_REQUEST_LIVES", c"1"),
    (c"X4MP_ZONE_HOLDS", c"1"),
    (c"X4MP_DEAD_OBJECTS", c"2"),
];

/// C's `x4station_values` (core/gate.c `DllMain`); the two others for determinism/physics/tests/test_zone_pending.h.
mod to_c {
    use super::lua_State;
    x4::c_api_function! { [] x4station values() = super::values() }
    x4::c_api_function! { [] x4station begins() = super::begins() }
    x4::c_api_function! { [] x4station half_lost() -> i32 = i32::from(super::zone_pending::lost()) }
    x4::c_api_function! { [] x4station lua_host_switch(state: *mut lua_State) -> i32 = super::lua_host_switch(state) }
}

/// The DLL's start, before anything reads a switch: C and Rust read the same environment.
fn values() {
    let mut text = [0u8; 2];
    for (name, value) in VALUES {
        if net::environment_variable(name, &mut text) == 0 {
            let _ = net::set_environment_variable(name, Some(value));
        }
    }
}

/// At the session's arm: what went wrong in an earlier session of the same game is over.
pub(crate) fn begins() {
    zone_pending::session_begins();
}

/// The longest name and value of a switch, and the 0 behind it: a list of 160 sectors (`X4MP_SECTOR_OWNER`) fits.
const TEXT: usize = 2048;
/// How the name of a switch begins (hostswitches.py's SIMULATION has both).
const PREFIXES: [&[u8]; 2] = [b"X4MP_", b"X4LS_"];

/// `text` as a C string in `room`, when it is not empty, fits and has only bytes that `fits` allows.
fn c_text<'a>(text: &[u8], room: &'a mut [u8; TEXT], fits: fn(&u8) -> bool) -> Option<&'a CStr> {
    if text.is_empty() || text.len() >= TEXT || !text.iter().all(fits) {
        return None;
    }
    room[..text.len()].copy_from_slice(text);
    room[text.len()] = 0;
    CStr::from_bytes_until_nul(room).ok()
}

/// One switch of the host (launcher/hostswitches.py) for this process; no `value`: unset at the host, so `defaults` (a
/// combined build's) has it, as in an X4 whose player set nothing. Some(true): it had another value. None: no switch,
/// no value, or the system refused. A switch that is right already is not written: another thread may read it.
fn host_switch(name: &[u8], value: Option<&[u8]>, defaults: &[(&CStr, &CStr)]) -> Option<bool> {
    let (mut name_room, mut value_room, mut here) = ([0u8; TEXT], [0u8; TEXT], [0u8; TEXT]);
    let name = c_text(name, &mut name_room, |b| b.is_ascii_alphanumeric() || *b == b'_')?;
    if !PREFIXES.iter().any(|prefix| name.to_bytes().starts_with(prefix)) {
        return None;
    }
    let wanted = match value {
        Some(value) => Some(c_text(value, &mut value_room, |b| (b' '..=b'~').contains(b))?),
        None => defaults.iter().find(|(key, _)| *key == name).map(|(_, value)| *value),
    };
    let length = net::environment_variable(name, &mut here) as usize;
    if wanted.map_or(&[][..], CStr::to_bytes) == here.get(..length).unwrap_or(b"\0") {
        return Some(false);
    }
    net::set_environment_variable(name, wanted).then_some(true)
}

/// gate.host_switch(name, value or nil): the probe hands every simulation switch of config.lua over, before this
/// library or a copy of it reads one. X4's own Lua cannot (ffi.C has X4's functions alone, ffi.load is taken away).
/// 1: it had another value here, 0: it was right, -1: refused.
fn lua_host_switch(state: *mut lua_State) -> i32 {
    let mut lua = Lua::from_c(state.cast());
    let done = lua.text(1).and_then(|name| host_switch(name, lua.text(2), VALUES));
    lua.push_number(done.map_or(-1.0, |changed| f64::from(u8::from(changed))));
    1
}

/// At the session's arm, before the load: what the hooks of players apart need is there. Those hooks go in at the first
/// step only, so a refusal showed no earlier than in the running game.
pub(crate) fn unprepared() -> Option<&'static CStr> {
    if !oos_stride::prepared() {
        Some(c"far_sectors")
    } else if !bubble_remerge::prepared() {
        Some(c"apart_ids")
    } else if !own_numbers::prepared() {
        Some(c"look_numbers")
    } else if !rope_state::prepared() {
        Some(c"rope_state")
    } else if sector_owner::unreadable() {
        Some(c"sector_owner")
    } else if sector_owner::requested() && !sector_owner::hold::prepared() {
        Some(c"sector_owner_wake")
    } else if sector_owner::requested() && !sector_owner::numbers::prepared() {
        Some(c"sector_owner_numbers")
    } else if sector_owner::requested() && !sector_owner::events::prepared() {
        Some(c"sector_owner_events")
    } else if sector_owner::requested() && !sector_owner::trade::prepared() {
        Some(c"sector_owner_trade")
    } else if sector_owner::requested() && !sector_owner::orders::prepared() {
        Some(c"sector_owner_orders")
    } else if sector_owner::requested() && !sector_owner::built::prepared() {
        Some(c"sector_owner_built")
    } else if sector_owner::requested() && !sector_owner::who_asks::prepared() {
        Some(c"touch_order")
    } else {
        None
    }
}

/// A station that is asked for and could not be put in, of those that move ships, fire guns, plan paths or deliver
/// events in another order than X4: this client would leave the others without a word, so the session ends (stop 242).
/// The same for the hooks that pace the far sectors and keep apart the IDs of players apart, and for a half of the frame's
/// physics pass that this PC had to leave out.
pub(crate) fn refused() -> Option<&'static CStr> {
    if pipe_path::refused() {
        Some(c"station_path")
    } else if pipe_events::refused() {
        Some(c"station_events")
    } else if sector_owner::numbers::refused() {
        Some(c"sector_owner")
    } else if sector_owner::looks::refused() {
        Some(c"sector_owner_looks")
    } else if sector_owner::told::refused() {
        Some(c"sector_owner_told")
    } else if sector_owner::late::refused() {
        Some(c"sector_owner_late")
    } else if sector_owner::climbs::refused() {
        Some(c"sector_owner_climbs")
    } else if sector_owner::exits::refused() {
        Some(c"sector_owner_exits")
    } else if sector_owner::road_signs::refused() {
        Some(c"sector_owner_road_signs")
    } else if sector_owner::beyond::refused() {
        Some(c"sector_owner_beyond")
    } else if sector_owner::lead_on::refused() {
        Some(c"sector_owner_lead_on")
    } else if sector_owner::facing::refused() {
        Some(c"sector_owner_facing")
    } else if sector_owner::goals::refused() {
        Some(c"sector_owner_goals")
    } else if sector_owner::cell_rows::refused() {
        Some(c"sector_owner_cell_rows")
    } else if sector_owner::bailed::refused() {
        Some(c"sector_owner_bailed")
    } else if sector_owner::ends_stay::refused() {
        Some(c"sector_owner_ends_stay")
    } else if sector_owner::wrecks::refused() {
        Some(c"sector_owner_wrecks")
    } else if sector_owner::last_near::refused() {
        Some(c"sector_owner_last_near")
    } else if sector_owner::fallen::refused() {
        Some(c"sector_owner_fallen")
    } else if sector_owner::strewn::refused() {
        Some(c"sector_owner_strewn")
    } else if sector_owner::rock_ore::refused() {
        Some(c"sector_owner_rock_ore")
    } else if sector_owner::claim_marks::refused() {
        Some(c"sector_owner_claim_marks")
    } else if sector_owner::crystals::refused() {
        Some(c"sector_owner_crystals")
    } else if sector_owner::duties::refused() {
        Some(c"sector_owner_duties")
    } else if sector_owner::errands::refused() {
        Some(c"sector_owner_errands")
    } else if sector_owner::starts::refused() {
        Some(c"sector_owner_starts")
    } else if sector_owner::commands::refused() {
        Some(c"sector_owner_commands")
    } else if sector_owner::safe::refused() {
        Some(c"sector_owner_safe")
    } else if sector_owner::trade::refused() {
        Some(c"sector_owner_trade")
    } else if traffic_early::refused() {
        Some(c"station_traffic")
    } else if beside::refused() {
        Some(c"station_routes")
    } else if fight_move::refused() {
        Some(c"station_move")
    } else if fight_guns::refused() {
        Some(c"station_guns")
    } else if oos_stride::refused() {
        Some(c"far_sectors")
    } else if bubble_remerge::refused() {
        Some(c"apart_ids")
    } else if wake_spot::refused() {
        Some(c"wake_spot")
    } else if noise_word::refused() {
        Some(c"noise_word")
    } else if tunnel_word::refused() {
        Some(c"tunnel_word")
    } else if flare_word::refused() {
        Some(c"flare_word")
    } else if money_word::refused() {
        Some(c"money_word")
    } else if offer_order::refused() {
        Some(c"offer_order")
    } else if sign_order::refused() {
        Some(c"sign_order")
    } else if person_size::refused() {
        Some(c"person_size")
    } else if ray_ties::refused() {
        Some(c"ray_ties")
    } else if own_numbers::refused() {
        Some(c"look_numbers")
    } else if safe_place::refused() {
        Some(c"safe_pos")
    } else if observe_speed::refused() {
        Some(c"observe_speed")
    } else if tunnel_rider::refused() {
        Some(c"tunnel_rider")
    } else if left_leader::refused() {
        Some(c"left_leader")
    } else if course_stays::refused() {
        Some(c"course_stays")
    } else if place_boxes::refused() {
        Some(c"place_boxes")
    } else if plot_traffic::refused() {
        Some(c"plot_traffic")
    } else if traffic_tells::refused() {
        Some(c"traffic_tells")
    } else if finds::refused() {
        Some(c"scan_finds")
    } else if dead_objects::refused() {
        Some(c"dead_objects")
    } else if zone_pending::lost() {
        Some(c"zone_lock")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    fn here(name: &CStr) -> std::vec::Vec<u8> {
        let mut text = [0u8; TEXT];
        let length = net::environment_variable(name, &mut text) as usize;
        text[..length].to_vec()
    }

    #[test]
    fn a_running_x4_gets_the_hosts_value_and_loses_its_own() {
        const NAME: &CStr = c"X4MP_test_host_switch";
        assert!(net::set_environment_variable(NAME, Some(c"0")));
        assert_eq!(host_switch(NAME.to_bytes(), Some(b"2"), &[]), Some(true));
        assert_eq!(here(NAME), b"2");
        assert_eq!(host_switch(NAME.to_bytes(), Some(b"2"), &[]), Some(false));
        // unset at the host: gone here, and gone it stays
        assert_eq!(host_switch(NAME.to_bytes(), None, &[]), Some(true));
        assert_eq!(here(NAME), b"");
        assert_eq!(host_switch(NAME.to_bytes(), None, &[]), Some(false));
    }

    /// A list of sectors is long: 149 of them are 1,489 letters.
    #[test]
    fn a_long_list_goes_through() {
        const NAME: &CStr = c"X4MP_test_host_list";
        let list = b"0x64ab3:1,".repeat(160);
        assert_eq!(host_switch(NAME.to_bytes(), Some(&list), &[]), Some(true));
        assert_eq!(here(NAME), list);
        assert_eq!(host_switch(NAME.to_bytes(), Some(&list), &[]), Some(false));
    }

    #[test]
    fn unset_at_the_host_is_the_builds_own_default() {
        const NAME: &CStr = c"X4MP_test_host_default";
        let build = [(c"X4MP_test_other", c"1"), (NAME, c"2")];
        assert!(net::set_environment_variable(NAME, Some(c"0")));
        assert_eq!(host_switch(NAME.to_bytes(), None, &build), Some(true));
        assert_eq!(here(NAME), b"2");
        assert_eq!(host_switch(NAME.to_bytes(), None, &build), Some(false));
        // the host's own value goes before it
        assert_eq!(host_switch(NAME.to_bytes(), Some(b"0"), &build), Some(true));
        assert_eq!(here(NAME), b"0");
    }

    #[test]
    fn only_a_switch_and_only_a_plain_value() {
        let long = [b'1'; TEXT];
        assert_eq!(host_switch(b"X4LS_test_host_none", None, &[]), Some(false));
        for name in [&b"PATH"[..], b"", b"X4LAN_CONFIG", b"X4MP_a=b", b"X4MP_a\0b", b"X4MP_a b"] {
            assert_eq!(host_switch(name, Some(b"1"), &[]), None);
        }
        for value in [&b""[..], b"1\0", b"1\n", &long] {
            assert_eq!(host_switch(b"X4MP_test_host_value", Some(value), &[]), None);
        }
        assert_eq!(here(c"X4MP_test_host_value"), b"");
    }
}
