# Flight: history

The module: `determinism/flight/flight.h` (before the move `lockstep_flight.h`). Newest last.

## 2026-10-27: a fixture diagnostic that became the keyed steering update
The module began as a disposable diagnostic of the twelve MD fixture actors of the battle snapshot: their steering
models are registered at frame end, or through the validated snapshot preparation before the first pathing release,
and the worker callbacks observe only those models. The Steering update (SteeringFlightControlModel's Update) is
swapped in its virtual table. Each fixture call records the slot it writes before and after, the model, the Agent's
limits and parameters, the behaviour's vtable, and the avoidance obstacles before and after (a diagnostic copy:
unknown fields and padding are not portable hashes; pointer fields are cleared).

The optional keying (`native_gate_flight_rng`) changes only the owning thread's random state for this one call, keyed
by tick, ship and call number, and puts it back before returning to X4, also when X4 throws (since 28 Oct, through
`__finally`; the write obligation belongs to the invocation even if the stop changes the options before the
exception arrives). `native_gate_flight_full` clears the cheap flag. `native_gate_avoidance_refresh` rebuilds contact
geometry on each admitted full update: wrecks have no live pathing cache, so their stale geometry depended on
asynchronous Gravidar publication. Contact membership stays X4's and is not claimed deterministic here.

`native_gate_steering_init`: the model constructor draws two angles from its thread's stream; for a fixture model
they are redrawn from a keyed stream with the constructor's own float limits (2 pi and pi), only those two, not the
model or its orders. A placement construction at the same address is a new lifetime.

A model that is not a fixture's runs inside an excluded solver scope (kind 0), so nested unregistered models cannot
inherit a saved owner's solver or request bracket; with native_gate_actor_rng_all (29 Oct) it is keyed by its
portable ID through actor_all.

## 2026-10-29: crowded battles
A crowded battle may list more obstacles than the diagnostic copy holds: the first 64 are kept and the truncation is
counted, instead of stopping.

## 2026-10-30: a dead fixture's recycled address is no fault
Reason 55 had no row. Two test runs stopped on client 2 only, at ticks 642 and 1194, after a fixture ship had died.
The fixture table holds the Agent and model of each fixture by address, and nothing clears them when the ship goes.
A new ship's Agent can get a dead fixture's address on one client only: the heap's state is per process. Its model
constructor then matched the old entry and failed the identity check that follows (the Agent constructor sets
`+0xef0` before any model exists, so it reads the new ship). That is no fault of the game: the entry is stale. It is
retired, and the ship goes on as what it is, a ship that is no fixture, exactly as on the client whose heap did not
reuse the address. The same check guards the update, because a keyed fixture path on one client would be a real
desync (agent_identity has always done this for the Agent's own update). The avoidance copies are diagnostics: a
failed read loses a row. Still reason 55, as they decide a result: a constructor that does not leave what the keyed
initial values need on a live fixture, and an X4 exception through a keyed scope. The faults are named rows now.

## 2026-11-06: the step's place
After a race where one fixture's step differed with its inputs, step length and avoidance equal, each fixture record
gained the call's other inputs: the double time argument, the calling thread's TLS game time and view, the cheap and
player flags. Then, for a lead pursuit that read its target's live velocity as if the target had stepped first (the
diverged result was the session's plus about 1% of the target's own change in that tick): the call's place among all
Steering updates of the process (a counter at entry and at exit), the thread, the read and write bank selectors at
entry, and the slot's offset from the Agent.

## 2026-11-19 .. 2026-11-22: which update a thread is in
`flight_current_model` / `flight_current_slot` name the Steering update the thread is in (nested updates, such as a
docked ship moved by its carrier, put the outer one back): the path transforms' dock rows name the ship whose step
made a dock site's call. A diagnostic observer sees every Steering update before and after (FIT rows).

## 2026-12-06: every steering model starts its wander alike
After a split in a user's game: the constructor draws two angles from its thread's stream (azimuth `+0x33c`, polar
`+0x340`). Only the wander reads them (its callers: MineSteeringBehaviour and RunAwayBehaviour); each wandering step
steers by them and then moves both by a draw. The models of a loaded save are built during the load, where no random
stream is the session's, so every process had its own angles; the keyed ones are for fixture actors alone, which a
played session does not have. Seen: a tracker mine whose save holds its navigation controller woke at tick 2126 on
both clients for the same target and flew two curves (angles 1.757/0.560 against 6.057/2.272 from tick 1 on, nothing
else of the model apart); it ended 64, 572 or more ticks apart and once hit a station on one client only. So both
angles start at 0 (straight ahead), whoever builds the model and when; X4's own two draws are still made, and the
later ones are the Agent's keyed stream. A fixture actor gets its keyed angles after this. A hot joiner's model in
mid-wander is the join's to carry (join_world's JOIN_STEER_LOCAL; found by reading on 25 Dec that the record still held
zeros there and the joiner kept its own 0: a mine or a fleeing ship would have flown another curve on the joiner).

## 2026-12-02: both X4 builds.
