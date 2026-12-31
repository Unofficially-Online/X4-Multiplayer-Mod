//! Hit claims: the rules that decide hits on players' ships as lockstep inputs, and the input blob's container.
//! A slot ship's owner proposes hits as claims in its per-tick input; every client admits the same claims, checks
//! them against the simulated state in integer geometry and applies them in the same order. No X4 access: the
//! world is behind the callbacks of `World`. Used by hit_native (on in every session) and the input adapter.
//! Limits: 14 claims per blob and 32 named by their touch (C's hit_native/names.h), 368 staged per tick, 4096 consumed projectile keys.
//! History: docs/native/history/hit_claims.md
mod claims_encode;
mod claims_resolve;
mod claims_stage;
mod hits_measure;
mod sections_encode;
mod types;

// The C boundary also supplies the section record used by hit_native.
pub mod c_api;

pub use claims_encode::{
    claim_decode, claim_encode, payload_decode, payload_encode, payload_fit, projectile_key,
};
pub use claims_resolve::{claims_resolve, defer_ticks, reset};
pub use claims_stage::{stage, was_consumed};
pub use hits_measure::{norm1, within, world_point};
pub use sections_encode::{Decoded, mux_decode, mux_encode};
pub use types::*;
