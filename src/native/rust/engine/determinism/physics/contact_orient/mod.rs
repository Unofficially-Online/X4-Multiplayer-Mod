//! Contact orient: the two bodies of a contact pair are put in an order every client computes alike. Jolt makes
//! the lower BodyID body 1 in five places and a contact's arithmetic is not symmetric in its bodies, so a client
//! with other BodyIDs got other impulses. Each place's BodyID compare jumps to a stub that orders the pair by the
//! owners' portable IDs, then runtime IDs, then BodyIDs. Stop 219. On in every session:
//! native_gate_contact_orient = true (needs native_gate_world_identities). C twin: determinism/physics/contact_orient.h.

pub mod c_api;

mod hook_arm;
mod hook_restore;
mod lua_export;
mod order_compute;
mod site_verify;
mod state;
mod status_write;
mod stub_write;
mod types;

pub use order_compute::rank_body;
pub use types::RANK_BODY_ID;
