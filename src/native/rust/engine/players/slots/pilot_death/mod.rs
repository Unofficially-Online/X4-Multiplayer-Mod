//! Pilot death: a slot ship's death, a spacesuit and a respawn, instead of the end of the session. Every
//! slot's death, airlock exit and way home run alike on every client; X4's player-only paths reach the player
//! they belong to. Turn on: native_gate_pilot_death, _pilot_death_suit = true, _pilot_respawn = 300 ticks
//! (session defaults). Ported in parts: here the pins, the failure and the events' text, the causes of a
//! death, the guard with every site's install and restore, the PILOT_DEATH_STATUS row and the Lua methods;
//! X4's numbers are Rust consts the generated shell gives C by name (#[c_define], numbers.rs); the slot's
//! death record and what C neighbours and tests still read by name stay C views (pilot_death/types.h,
//! c_shared.h, c_kept_*.h). C twin: players/slots/pilot_death.h. History: docs/native/history/pilot_death.md

pub mod c_api;

mod airlock;
mod airlock_pass;
mod airlock_seat;
mod answers;
mod arm;
mod autopilot_bar;
mod bar_sites;
mod callbacks;
mod cause_note;
mod computer_forward;
mod computer_pins;
mod computer_sites;
mod deliver;
mod dock_poll;
mod dying;
mod entry_hooks;
mod entry_sites;
mod forward_calls;
mod guard_install;
mod hazard_sound;
pub(crate) mod in_name;
mod kinds;
mod lua_export;
mod md_events;
mod menu_site;
mod notice_sites;
mod notices;
mod numbers;
mod pass;
mod pins_verify;
mod place;
mod place_sites;
mod respawn;
mod scan;
mod scan_log;
mod scan_view;
mod seat_events;
mod shared_listeners;
mod state;
mod status_write;
pub(crate) mod suit_entry;
mod suit_kit;
mod suit_launch;
mod suit_state;
mod suit_wares;
mod types;
mod vehicle1;
mod wreck;
mod x4_needs;
mod zone;

pub(crate) use arm::suit_die;
pub(crate) use md_events::Event;
