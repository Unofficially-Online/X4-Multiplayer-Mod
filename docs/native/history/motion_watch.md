# Motion watch: history

What the motion watch reads in X4, why each part was added, and what it found. The module:
`src/native/engine/diagnostics/watches/motion_watch.h` and its parts in `diagnostics/watches/motion_watch/`.
Newest last.

## The first rows (29 Oct 2026)

With one client's camera held 70 km off, the only difference through tick 540 was one low-attention ship whose motion
bytes parted at the 240 capture in the last mantissa bits only, after a turn; 14 more low-attention ships followed by
600. Its NavigationController upkeep (vfunc 33, where the nav cadence rows come from) never ran, so the nav watch showed
nothing. Each admitted frame in slot 6, after the pathing join, the watch reads: attention (`+0x1ec`), the
NavigationController at object `+0x200` (vtable, back pointer `+0x28` checked), both pathing state slots at
`[ctrl+0x30] + i*0x1a0` (pose and linear and angular velocity, `0x60` bytes each) and the current index `0x38f4ee4`,
the controller's cached transform (`+0x60`, `0x40` bytes), the agent's flight control model (agent = ctrl `+0x40`,
back pointer `+0xef0` checked; model agent `+0xf10`: vtable, target transform `+0x20..+0x60`, target reference ID
`+0x60`, path point count and flags `+0x68..+0x70`), and the agent's path (FlightPoints of `0x90` bytes in the vector
at agent `+0x6a8`/`+0x6b0`: count and the first point's reference, connection and transform).

- The two pathing state slots print as `cur=` (the state the frame produced) and `prev=`: the double-buffer index
  parity differed between clients from tick 1 while the current slot agreed.
- Rows carry no local pointers or runtime IDs: a reference prints as the portable key of the component or its nearest
  keyed ancestor, the depth walked and the component's type. A target's reference ID had differed by the creation
  offset of the two processes, a false difference from tick 2.
- Objects resolve once per run through the saved-ID map and X4's component lookup `0xced70`.

## The Linear step's inputs (29 Oct 2026)

The remaining roots changed their Linear model acceleration on one client only with the same target, path and prior
state. The rows added what the Linear step `0xeb27c0` reads besides them: the model's plan `+0x70..+0xe0`
(`model_ext=`), 16 agent fields (`agent_ext=`), and the formation (agent `+0xf20`) leader `**(formation+0x48)`, whose
speed the step matches.

Then: no formations; one ship entered travel mode (agent `+0x4d2` = 1, `+0x364` = the travel speed `+0x4d8`) at 574 on
one client and 598 on the other. Agent_UpdatePathing `0xe8f250` decides boost and travel mode: after the last
decision's cooldown (`+0xf38` boost, `+0xf40` travel; -1 at creation) it asks the model (Linear slot 25: the heading
error `+0x98` against a config threshold) and posts StartBoost, StopBoost, StartTravelMode and StopTravelMode events to
the ship. The ship (StartTravelMode `0x6d8bf0`) starts at once or posts a charge-started and a travel-started event at
now + charge time, from its forward speed against `+0x3b0`.

Then: no traced event near those ticks. The agent's `+0x364`, `+0x4d0`.. fields are not agent fields but the third copy
(agent `+0x340`) of the flight parameter slots at agent + i*`0x1a0` (i = `g_PathingStateBufferIndex` for the read slot,
`g_PathingStateBufferIndex2 0x2f4b6f4` for the written one): `+0x24` max speed, `+0x191` boost, `+0x192` travel,
`+0x193` a pending ship event, `+0x194`, `+0x198` travel speed. `0xea1e80` refreshes a slot from the ship and its
engine; it is called from OnUpdateEngineParameters, NavigationController slots 33, 35 and 36, `0xea4e90` and
`0xd8ddb0`. `fp=` prints those fields for the read slot, the written slot and the third copy. The Linear step also
slows a formation leader for its wingmen (agent `+0xf18`: the formation it leads, wingman agents at `+0x48..+0x50`).

## Order, target, event and refresh rows (29 Oct 2026)

- Orders: a model's new target differed in the last bits of its position while every earlier field agreed. Targets of
  AI move actions reach the agent as AddTargetPointToPathOrders: AI::MoveToAction, MoveGateAction and
  MoveTargetPointsAction build a FlightPoint (`0x6e0810`, `0x6e09a0`, `0x6e0b20`, `0x6e0cb0`) and queue it through
  `0xeadf30(manager, ship runtime ID, point, 0)`. Those four calls go through stubs that record a watched ship's point.
  A point that already differs names the AI-side computation; one that agrees moves the search into the pathing.
- Targets: Spline, Linear, Forced and MassTraffic keep the base FlightControlModel::SetTarget `0xeaf620` in vtable slot
  3; the four entries swap to a forwarder that records the transform, reference and the first four return addresses
  (SetTarget's caller first: an earlier version skipped it).
- Events: each boost and travel mode event class's Dispatch (vtable slot 2) swaps to a forwarder.
- Refreshes: the calls of `0xea1e80` that no other module pins: `0xd8ddde` (in `0xd8ddb0`), `0xea1d9a`
  (OnUpdateEngineParameters) and `0xea94ac` (slot 36). The others are not routed because other modules hash the code
  around them every tick or at a capture: with all eight, the nav cadence's tick check of its pin stopped the gate at
  boot (`0xea791a` slot 33, the nav cadence pin; `0xea50ec`/`0xea50fc` in `0xea4e90`, the world hash's nav pins;
  `0xea8f82`/`0xea8f91` in `0xea8cf0`, the creation trace contract and registry origin pins).

## Cause B: zone members, digests, doors, splines (1 Nov 2026)

In four-client long runs, with every random number, event, script, allocation and view row equal, a few ships of the
slot ships' sector parted in motion only, on one client alone: a miner, a courier after undocking from a station, and
created S ships after undocking from that station's pads. The odd client differed between runs, so it was not one
client's camera, and it was intermittent. The watch list cannot name such ships ahead, so at every world capture each
S, M, L and XL ship whose parent chain (8 levels: docked ships through their dock and station) reaches a watched zone
joins the watch by its portable key, until it is gone or a later capture no longer finds it there. Rows add `parent=`
and `dock=` (the dock or undock controller's state while one moves the ship).

Digests: one MOTION_DIGEST row per watched ship and tick, FNV-1a 32 per field group, so census_cadence.py names the
first tick and field group that part, at about 270 bytes a row.

Dock doors: in one run clients parted at 12782 by one shared allocation more on two of four clients, a
`U::Animation::DockDoorStateListener` (ctor `0x116e9d0`) made by Container::Move (vfunc 674 `0x41a430`, call
`0x41a7f1`); the other two made it at 12783, then the courier parted in motion. Each container keeps a door map at
`+0x9d0` (node key `+0x20`: the door's ID; entry `+0x28`: the ships using the door, inline when `+0x20` == 4, count
`+0x28`; a hold-open deadline `+0x30`; the state `+0x38`: 1 opening, 2 open, 3 closing, 4 closed). Container::Move asks
`0x4154f0(entry)` for a door in state 2 or 4 (call `0x41a62e`): true keeps it open (a listed ship's crew test, slot
1003, is still false, or the deadline is ahead). State 4 and true posts TriggerAnimationEvent `0x3e` and an opening
listener, state 2 and false `0x16` and a closing one. The listener's slot 570 (`0x116ea70`) sets 1 or 3 when the
animation starts, slot 569 (`0x116eb10`) 2 or 4 when it finishes; an attention change (Container::vfunc701, call
`0x3f7c04`) sets 2 or 4 at once. So only the decisions allocate.

Splines: a courier's second spline step after a path start parted with every covered input equal, and `model_ext`
differed between clients on every spline ship from tick 1. `U::Path::SplineFlightControlModel` (vtable `0x2c4f480`,
ctor `0xeb4f40`, `0x4c0` bytes; Update `0xeb7230` slot 14, request builder `0xeb55a0` slot 4): `model_ext` is two
native deques of route segments, A `+0x70` (the route in flight) and B `+0x98` (the provisional segment the builder adds
before the route arrives), each {proxy, map, map size, offset, size}; proxy and map are heap pointers, the noise. Each
entry holds its segment (`Math::CompositeSpline<5>` `0x2b6c6d0`) and end points, an index and two flags. The Linear
model's `+0xac..+0xb0` is padding (its ctor `0xeb1a00` writes `+0xa4` as one qword). So model_ext zeroes the pointers
and the padding, and spline ships add `segments=`, `spline=`, `requests=` and `obstacles=`. The cause was the spline
route request race: the route calculator ran at different moments on each client (see the spline phase).

Request rows (`native_gate_motion_watch_splines`, with the spline hook): each spline update of a watched ship with a
request pending before or after it writes a MOTION_SPLINE row at once: the request's ordinal per ship, the deque size
before and after, the front's status and flags as the native update sees them (after any join), its result hash when
published, whether the update consumed it, the segments hash and progress the update left, and apart `waited=` (the
join had to wait; wall-clock). census_cadence.py compares the rows as per-ship sequences without `waited=`. A front
request's status is not in the digest: at slot 6 it is wall-clock, since the calculator may still run.

Starts (1 Nov): an occupied ship's controller is the PlayerController, which neither the census nor this watch covered;
a piloted occupied ship parted in position alone. The PlayerController is now read like a NavigationController.

## Hot join (5-10 Nov 2026)

- A fixture's pathing state parted at 1011 by one ulp with every digest group equal before. The Steering model's
  avoidance contacts (time `+0x88`, vector of `0x80`-byte contacts `+0x90`/`+0x98`, constructor draws `+0x33c` and
  `+0x340`) were added raw and as hashes; they are copied from the obstacle publisher `0xeaf660`, whose list the join
  package did not carry.
- A route's result hashes differed at 3722: `req=`, `pts=`, `inp=`, `segs=`, `obs=` and `cmp=` (the request's component
  vector: the children of the ship's class 0x58 ancestor that pass `0x4835e0`, in vector order; the session's order is
  its insertion history, the joiner's its load's). With the route calculator at the phase points `req=` was equal and
  the route still parted after its first segment.
- The segments hash first read the pieces' vector pointers, per process, so it parted between a session and its joiner
  with every route equal. It now walks the composite spline's pieces.
- `wings=`: a formation's members in vector order (a carrier's formation kept different members on the session and the
  joiner at T).
- `native_gate_motion_watch_spline_every`: a row on every spline update, for a container that stepped by almost nothing
  at T+1 on the joiner.

## Later (19-22 Nov 2026)

- 19 Nov: 96 places, since a wharf's zone held 48 S to XL ships at once (and 71 XS); the XS ships as members instead
  (real traffic: police, ships that left their lane), one of which flew apart on one client.
- 22 Nov: the Steering model's raw bytes, its two behaviours, and the first path point's reference agent (through the
  PathingManager's agent tree `0x6cf21c8` `+0x130`), on both gates, for a mixed Windows and Linux split at 1203.

## 2026-12-24: ships nobody steers
A ship on a LinearVelocityController or a LinearAccelerationController was a marker row (flag 16) until now: its place
and speed were in no step's sum. A late join that gave such a ship another speed looked clean for 95 steps, until the
ship was steered again. Its row now has the start place, velocity and spin in `w` and its start time (with the
acceleration) in `aux`. A wreck's LinearDecelerationController stays a marker. Not played yet.
