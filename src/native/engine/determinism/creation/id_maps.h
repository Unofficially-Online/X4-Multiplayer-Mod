/* Reset X4's order and account ID allocators at load. The accounts X4 keeps for good keep their IDs; what
 * else outlives its world has none any longer (idm_let_go).
 * The order of past sessions must not change the identifiers issued by the next world.
 * native_gate_id_maps arms this once per load. It is on for a multiplayer session. */
#ifndef X4MP_RUST_ID_MAPS /* the C module; Rust: src/native/rust/engine */
#pragma once
#include "determinism/creation/id_maps/types.h"
#include "determinism/creation/id_maps/c_shared.h"
#include "determinism/creation/id_maps/c_kept.h"
#else
#include "determinism/creation/id_maps/rust.h"
#endif
