//! Own predict HUD: the HUD's markers are placed for the camera the picture is drawn with.
//! The own ship and its cockpit camera are drawn ahead of the simulation; the UI's screen projections must use the
//! same displayed pose, so the displayed poses are put in place around X4's UI step and taken out at its return.
//! Display only. Turn on: native_gate_own_predict_hud (on in every session; needs native_gate_own_predict =
//! 'present'). Limits: render-only frames run no UI step. History: docs/native/history/own_predict_hud.md
mod c_api;
mod entry_arm;
mod entry_restore;
mod scope_apply;
mod scope_restore;
mod state;
mod status_write;

pub(crate) use scope_restore::lua_leave;
