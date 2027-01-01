/* Hit native: hits on a player's ship are decided by claims of its owner, alike on every client.
 * The gate takes over a bullet's nearest-hit ray cast. A keyed projectile's own hit on a slot ship is blanked
 * on every client. The ship's owner casts again from what its player sees and proposes the hit as a claim.
 * The agreed claims (hit_claims.h) run X4's own hit handler on every client, in the same order.
 * On in every session: native_gate_hit_claims = 'victim'. Hits on other ships stay X4's own.
 * X4MP_HIT_THROUGH=2: behind a blanked hit the ray looks on, so another ship there is hit on every client alike.
 * In a sector one PC works out for all X4's own hit stands and nobody claims (hit_native/own_place.h).
 * History: docs/native/history/hit_native.md */

#ifndef X4MP_RUST_HIT_NATIVE /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c unless named).
 *   hitn_arm(policy)                Lua gate.hit_claims (determinism/physics/hit_native/hit_native_lua.h), UI thread, before loading
 *   hitn_cast(system, result, ...)  X4, through the stub at UpdateFlight's cast; acts on the UI thread only
 *   hitn_proposal(tick, ...)        Lua gate.hit_claims_proposal, slot 6: this client's hits section
 *   hitn_admit(slot, payload, ...)  Lua gate.hit_claims_admit, slot 6: every slot's section, every client
 *   hitn_resolve(tick, out, size)   Lua gate.hit_claims_resolve, slot 6: apply the claims due, HITS_1
 *   hitn_check()                    every gate tick: the call block and the stub unchanged, else stop 111
 *   hitn_restore()                  at the stop, before the claims' slot ships are released
 *   hitn_status(out, size)          Lua gate.hit_claims_status: the HIT_CLAIMS row
 *   hitn_apply_depth                presentation/ui/replay/ui_replay.h,
 *                                   determinism/navigation/nav_local_hold.h
 *   hitn_runtime_of(portable)       also players/slots/pilot_bomb.h */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_hit_claims   'victim' (default) | 'shooter' (also true) | 'first'; 'carry': Lua test carrier
 *   X4MP_HIT_HOLD            0 (default) | 1..200: a test's, hits wait until so many are there (resolve.h)
 *   X4MP_HIT_KEPT            1 (default) | 0 (kept.h); the same on every client
 *   X4MP_HIT_BORDER          1 (default) | 0 (own_place.h); the same on every client
 *   X4MP_HIT_NAMES           1 (default) | 0 (names.h); the same on every client
 *   X4MP_HIT_THROUGH         0 (default) | 1 verify | 2 on (through.h); the same on every client
 * Needs native_gate_pilot_inputs with native_gate_pilot_source = 'wire', native_gate_world_identities and
 * native_gate_bullet_cadence = 'every'. Refused while the combat DLL is loaded.
 * Stop 111 (HITN_STOP_REASON): the call block, the stub or its handler changed, or an injection unwound. */

/* Parts, in include order (each needs only the ones above it):
 *   determinism/physics/hit_native/access.h      X4 reads: bullets, ships, their read banks, the game clock
 *   determinism/physics/hit_native/identities.h  projectile keys, the same on every client
 *   determinism/physics/hit_native/owner.h       the owner's view of its ship, claim geometry, claim queue
 *   determinism/physics/hit_native/names.h       X4MP_HIT_NAMES: a hit is told by its shot's touch, in 2 bytes
 *   determinism/physics/hit_native/through.h     X4MP_HIT_THROUGH: what is behind a player's ship on the ray
 *   determinism/physics/hit_native/kept.h        X4MP_HIT_KEPT: a shot that touched a player's ship is that hit's alone
 *   determinism/physics/hit_native/hit_log.h     X4MP_HIT_LOG=1: a row per ray at a player's ship (diagnostic)
 *   determinism/physics/hit_native/cast.h        the cast wrapper: blanking and the owner's extra casts
 *   determinism/physics/hit_native/site.h        the patched call: pins, stub, install, check, restore, arm
 *   determinism/physics/hit_native/resolve.h     proposal, admission, the world for validation, resolution
 *   determinism/physics/hit_native/status.h      the HIT_CLAIMS status row
 *   determinism/physics/hit_native/forget.h      every client forgets the shots' names (a round's start, a join)
 * The Lua methods are determinism/physics/hit_native/hit_native_lua.h, which core/gate.c includes later. */

#include "determinism/physics/hit_native/types.h"
#include "determinism/physics/hit_native/c_shared.h"

#include "determinism/physics/hit_native/access.h"
#include "determinism/physics/hit_native/identities.h"
#include "determinism/physics/hit_native/owner.h"
#include "determinism/physics/hit_native/names.h"
#include "determinism/physics/hit_native/through.h"
#include "determinism/physics/hit_native/own_place.h"
#include "determinism/physics/hit_native/kept.h"
#include "determinism/physics/hit_native/hit_log.h"
#include "determinism/physics/hit_native/cast.h"
#include "determinism/physics/hit_native/site.h"
#include "determinism/physics/hit_native/resolve.h"
#include "determinism/physics/hit_native/status.h"
#include "determinism/physics/hit_native/forget.h"
#else
#include "determinism/physics/hit_native/rust.h"
#endif
