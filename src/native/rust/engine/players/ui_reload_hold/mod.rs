//! UI reload hold: X4's whole-UI reload waits until the session ends. A reload ends the probe's Lua state and the
//! client leaves; in the common wait it leaves the player's ship without its steering. From the scripts' start in
//! the load on X4's branch to the reload is a jump past it; at the stop X4's bytes go back and X4 reloads in its
//! next frame. Turn on: native_gate_ui_reload_hold = true (default; needs
//! native_gate_ui_guard and stock piloting). History: docs/native/history/ui_reload_hold.md
mod branch_swap;
mod c_api;
mod hold_arm;
mod hold_pass;
mod hold_remove;
mod state;
mod status_write;
mod types;
