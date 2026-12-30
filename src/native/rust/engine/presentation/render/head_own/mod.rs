//! Head own: the camera's cockpit head sways only with this client's own player's ship.
//! X4 gives the camera one head, made for the pilot who sat down last, and every player's seat changes run on every
//! client, so another player's turns, boost and travel drive moved this player's view and map. Here X4 makes a head
//! only for this client's own player and drops only the heads of the controller that ends; each frame a head made for
//! another player, or left by its controller, is swept off. The local Move controls camera reset and speed blur. A
//! change of seat turns only its own player's look back (`own_look`).
//! Display only. Turn on: native_gate_head_own (on in every session; 'observe' only
//! counts). Stop 263 when a hook is lost. History: docs/native/history/head_own.md
mod c_api;
mod camera_owner;
mod heads_filter;
mod heads_find;
mod hooks_install;
mod hooks_restore;
mod lua_export;
mod own_look;
mod owners_resolve;
mod pins_verify;
mod speed_blur;
mod state;
mod status_write;
mod teleport_view;
mod types;
mod x4_needs;
