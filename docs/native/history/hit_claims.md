# Hit claims: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/physics/hit_claims.h`;
its user is `src/native/engine/determinism/physics/hit_native.h`. The design is reports/LOCKSTEP-PREDICTION-20261029.txt,
part B. Newest last.

## 29 Oct: the design

Hit claims as lockstep inputs. The owning client's ahead instance decides every hit that involves its own predicted
slot ship, incoming (a projectile hits it) and outgoing (its projectile hits something). It proposes those decisions
as claims in its per-tick input blob; every client admits the same blobs in the same tick and applies the same
claims at the same apply tick, after the same validation, in the same order. Native hit detection for any pair
involving a predicted slot ship is suppressed on every client (a rule over the agreed slot manifest, so it is
identical everywhere); a projectile that no valid claim consumes flies on. All other simulation keeps reacting to
the delayed, authoritative lockstep state. Geometry is integer only (millimetres, Q30 rotation rows), so validation
is bit-identical across compilers and platforms.

### The input blob container

One protocol-3 blob per slot and tick, at most 240 bytes. Legacy single-channel blobs stay valid and canonical: 28
bytes starting with 0x01 (pilot record v1 alone), or starting with 0x50 'P' (player orders v1 alone). Everything else
uses the container: byte 0 'M' (0x4d), byte 1 version 1, then sections (kind u8, length u8, payload), kinds strictly
ascending, each at most once. Unknown kinds, empty sections, trailing bytes and a container holding only a channel
that has a legacy form are refused, so there is one canonical encoding. Sections added over time: pilot record
(0x01), chat (0x43, presentation only: the Lua multiplexer leaves it out of the declared state, the gate never reads
it), hit claims (0x48), hot join records (0x4a), nav mesh report (0x4e, the 'agreed' release), nav octree report
(0x4f), player orders (0x50), stock piloting record (0x53), UI replay events (0x55), periodic save report (0x56),
relayed UI FFI calls (0x58), hybrid sector record (0x59), map view sectors (0x5a).

Section payloads the container checks: the pilot record is 28 bytes with its version first; the nav mesh report 4
bytes and the octree report 20; the stock piloting record, UI replay events, relayed FFI calls, hybrid sector record,
hot join records and chat each start with their own version byte; player orders start with 0x50, their own v1 bytes.
The periodic save report is 9 bytes: its version, the save's tick (u32, little endian) and the X4 save call's time in
ms (u32, little endian), from tools/dev/native_gate_probe.lua. The map view sectors (the sectors a player's map shows,
tools/dev/native_gate_map_fresh_core.lua) are a version byte and then 1 to 4 changes of 6 bytes.

### Hit claim v1 (26 bytes; since 25 Dec only read, see the end)

The hits payload is a count u8 (1..8) and the claims, little endian:

| bytes | field |
|---|---|
| 0 | version 1 << 4, kind (1 incoming, 2 outgoing) |
| 1 | flags, 0 (reserved) |
| 2..3 | low 16 bits of the observe tick: the presentation frame in which the claimant's ahead instance saw the impact |
| 4..11 | projectile key (portable, nonzero) |
| 12..19 | target portable identity (saved or created ID, nonzero) |
| 20..25 | impact point in the target's local frame, 3 x int16 in 1/8 m (-32768 invalid) |

A projectile key appears at most once per payload.

### Timing

A blob proposed with report tick r-1-k is admitted at tick r (k = the protocol 4 lookahead window, 0 for protocol
3). The observe tick o is rebuilt from its low 16 bits relative to the sealing tick s = r-1-k and must satisfy
s-8 <= o <= s. Incoming claims apply at r (the first tick every client can apply them); outgoing claims apply at o+d,
when the claimant's projectile, simulated d ticks behind its own presentation, is where the claimant saw it hit;
o+d < r is late.

### Resolution

At apply tick t (every client, identical data): all staged claims of t in (rank, observe tick, slot, index) order,
where rank puts the policy's preferred side of a player-versus-player projectile first. Each claim is validated
against the simulated state at t; the first valid claim consumes its projectile; later claims for it are refused.
Results fold into an order-independent receipt for the declared state.

## 29 Nov: the victim's policy

Under 'victim' a valid shooter claim on another player's ship is not refused but deferred: it is staged again for
t + 4 + k with a deferred flag (never on the wire), outcome 'deferred'. The victim's own claim for that projectile is
admitted 1+k ticks after the shooter's apply tick, at most two later (in a player-versus-player run with k = 1, 182 of
216 refused shooter claims had the victim's applied 1..3 ticks later; the other 34 hits were lost). It still wins: it
consumes the projectile, and at t+D the deferred claim is refused as consumed (a victim claim of t+D itself ranks
first). With no victim claim the deferred claim applies at t+D. Its geometry was validated at t, so t+D checks
everything but the distance (the projectile flew on, its native hit on a slot ship blanked); a projectile gone by
then (lifetime, a native hit elsewhere) is refused as 'projectile'. Never two hits for one projectile.

## 25 Dec: a lot of hits, 16 bytes each

A burst names the same ship again and again. A hits section is now a lot (version 2): how many hits, how many ships and
parts they name and the tick of the oldest (4 bytes); each ship or part once (8 bytes); then the hits, 16 bytes each: how
many ticks after the oldest, which target and the kind in one 16-bit word, the projectile's key, the point. Up to 14 go in
one blob (8 before), 12 beside a firing player's own record (7 before). The encoding is one per content: targets in the
order in which the hits name them, none twice or unnamed, the oldest hit at 0.

Clients with version 1 cannot read it, so they must not join. The first form is still read: recorded games have it.
112 hits may be staged for one tick (64 before: 8 slots with a full lot each), and a tick's receipt has 8,192 bytes.

## 30 Dec: version 3, hits named by their touch

A section may begin with up to 32 hits of 2 bytes each, which hit_native reads (hit_native.md, 30 Dec); a lot of version 2 may
follow. 368 hits may be staged for one tick (112 before), and a tick's receipt has 20,480 bytes.
