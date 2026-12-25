/* Hit claims: the rules that decide hits on players' ships as lockstep inputs; the input blob's container.
 * A slot ship's owner proposes its hits as claims in its per-tick input. Every client admits the same claims,
 * checks them against the simulated state in integer geometry, and applies them in the same order.
 * The input container (one blob per slot and tick, sections by kind) carries them beside other channels.
 * Used by hit_native (on in every session: native_gate_hit_claims = 'victim') and by the input adapter.
 * No X4 access: the world is behind callbacks. History: docs/native/history/hit_claims.md */

#ifndef X4MP_RUST_HIT_CLAIMS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * A blob sealed at report tick s = r-1-k is admitted at tick r (k: the lookahead window). A claim's observe
 * tick lies at most HIT_WINDOW ticks before s. Incoming claims apply at r, outgoing ones at observe + delay.
 * At the apply tick the claims are checked in (rank, observe tick, slot, index) order. The first valid claim
 * consumes its projectile. Under the victim's policy a valid shooter claim on another player's ship waits
 * HIT_DEFER_TICKS + k ticks for the victim's own claim. Integer geometry: the checks agree everywhere. */

/* Entry points (the callers are hit_native.h and its Lua part).
 *   input_mux_decode(blob, n, &sections, &why)   Lua gate.input_split: one blob into its sections
 *   input_mux_encode(&sections, out, capacity)   Lua gate.input_mux: the one canonical blob
 *   hit_payload_fit, hit_payload_encode          the proposal of a hits section: how many go in, and their bytes
 *   hit_payload_decode                           its admission
 *   hit_stage(slot, claims, n, r, delay, k)      the admission: each claim staged for its apply tick
 *   hit_resolve(world, t, ...)                   slot 6 of every tick, every client: check and apply
 *   hit_reset()                                  arming
 *   hit_projectile_key(tick, shooter, 0, n)      a projectile's portable key
 *   hit_result_names, hit_counts, hit_stage_overflow   the HIT_CLAIMS status row */

/* Parts, in include order (each needs only the ones above it):
 *   determinism/physics/hit_claims/types.h      the constants and records of the container and the claims
 *   determinism/physics/hit_claims/container.h  the input blob: its sections in one canonical encoding
 *   determinism/physics/hit_claims/codec.h      one claim's bytes, the hits payload, a projectile's key
 *   determinism/physics/hit_claims/staging.h    admission: each claim staged for its apply tick; consumption
 *   determinism/physics/hit_claims/resolve.h    integer geometry, validation, resolution in rank order */

/* ---- Shared by the parts ---- */

#include "determinism/physics/hit_claims/types.h"
#include "determinism/physics/hit_claims/c_shared.h"

#include "determinism/physics/hit_claims/container.h"
#include "determinism/physics/hit_claims/codec.h"
#include "determinism/physics/hit_claims/staging.h"
#include "determinism/physics/hit_claims/resolve.h"
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/physics/hit_claims/rust_check.h"
#endif
#else
#include "determinism/physics/hit_claims/rust.h"
#endif
