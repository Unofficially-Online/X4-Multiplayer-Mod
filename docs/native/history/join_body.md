# Join body: history

Why a joiner's physics bodies are overwritten with the session's. The module:
`src/native/engine/session/join/join_body.h`. Oldest first.

## Bodies the census does not read (4 Nov 2026)

In late-join tests every census row was equal at the step after the join, but the declared state still differed on
two fixture actors' physics bodies, which the census does not read. One actor's first body had the session's inverse
mass but another inverse inertia diagonal and inertia rotation, about 1% apart. A body's mass properties are made
once from the compound shape where its parts were when the body was made: on the session at boot, on the joiner at
its load. The wreck actor's body had another pose (z 2 ulp, and the rotation), other velocities and another
pre-step transform. A body the joiner's load made from the component's transform sits where the shape and the pose
were at the load, not where the session's integration took it.

## What is captured and written (package version 13, section 50)

Every `U::Destructible` (its census class has a hull) with an XPhys record at `+0x260` / `+0x268` (record 0 / 1)
gives one record. The body is found by the chain of `determinism/physics/body.h`: record owner, scene, system
`+0x1b8`, body interface `+8`, manager, body by BodyID, and the body's ID and user data checked. The record holds the
body's position and rotation (body `+0x00`, 32 bytes), the first 92 bytes of the motion properties (linear and
angular velocity, inverse inertia diagonal, inertia rotation, force, torque, inverse mass; the process-local active
and island indices after them are left out), and the record's pre-step and delta transforms (`+0x40`, `+0x60`, 32
bytes each). Records are sorted by portable ID and record number.

At the admission (main thread, no physics step running) each record's body is found the same way on the joiner's
object and written where it differs: pose, motion, and the record's transforms (counted apart). The broad phase
bounds stay the joiner's: the writes move a body by ulps, inside every bound. No body on the joiner counts as
missing; motion properties on one side only count as shape.

## Bodies the joiner has not made yet (10 Nov 2026)

Joining a new-session save, the open slot's hull sat in a sector that the joiner's load held at low attention, so
the session's record named a body the joiner's object did not have. X4 makes an object's two XPhys records from its
Move (`U::Destructible` slot 904, `0x51bb90`) once its own test and its zone's scene allow it; on the joiner that
was in the first step after the join. Those two IDs came from the shared ID route, which the session had taken long
before, so the joiner's next ID ran 2 ahead for good and the runtime IDs parted from that step on, while every later
step's allocations were equal.

Calling the maker at the admission made nothing (its test or the scene was not there yet). So the admission only
names the object, and the ID allocator routes those two IDs when X4 makes the bodies
(`determinism/creation/runtime_ids.h`, `rid_body_route`). The body's state is then X4's own from the object's
transform, not the session's, and it is still counted missing.

## A dock's third body (25 Dec 2026)

Some objects have a third XPhys record at `+0x270` (made by `0x51c8d0`): a field that finds the ships beside it, a
carrier's dock for one. X4 calls the object with every ship that touches it. The record was not carried.

MEASURED, in seven late joins into a battle: in step T+1 the ship on the carrier's dock touched that field otherwise on
the joiner than in the session (another normal, other points), with equal shapes and equal places after the step. In
one of them a second ship touched the field with 3 points in the session and 4 on the joiner, while its two touches
with the carrier were equal; its shield was 44 apart after that step. In the four of these joins looked at, the load
had put nearly every carried body elsewhere than the session had it (484 of 492 to 542 of 546); BODY put those right.
READ: X4 puts a body to its object's place after each step, not before, so step T+1 still casts from where the load
made the body. That the field's touch cost the ship its shield is not shown.

So BODY has the records 0, 1 and 2. Only the first two name a missing body's object for the ID allocator: X4 makes
them together, and the route is theirs. The relay's check of a package takes the third.

## The boxes (25 Dec 2026)

The page of 4 Nov says of the bodies' boxes that they stay the joiner's, since the writes move a body by ulps. The reader
of the change above asked how far they really move, with nearly every body elsewhere after the load, and nobody had
measured it. READ: a body's box in the world is made anew when X4 sets its place and when its shape has changed
(`0x14061e0`: from the place and turn it has then, and the scene's tree is told). The forced refresh of every shape at the
admission does that for nearly every body, but it ran before BODY, so the boxes of step T+1 stood where the load had put
the bodies, and that step finds touches and hits by them.

So the places are written first (`join_body_place`), then the shapes are refreshed, then BODY writes all as before. The
crash note JOIN_BODY_PLACE says how many bodies stood elsewhere and how far. In the JOIN status `pose=` counts since then
only what the refresh itself moved. Played on 25 Dec in two battles: 4 of 253 and 4 of 270 objects stood elsewhere, at
most 2.89 m (one big ship and what rides on it), and at T+1 every ship's body stood where the session had it.

## A gate's disc (25 Dec 2026)

The same two games showed two bodies still elsewhere at T+1, a third body of two of three gates. READ: that is the trigger
(`+0x410` of U::TriggerObject), the thin disc whose touch takes a ship through. X4 makes it where it makes the gate's own
body (`0x64fd10`: the same call for the place) and moves it never, only its shape is refreshed. BODY put the gate where the
session has it and left the disc where the load had made it. How far is not measured, the rows have a hash alone; a ship
that passes could be taken a step apart. Now a disc that stood exactly where its gate stood goes with it (`discs=` in
JOIN_BODY_PLACE). The package stays as it is: at the session's PC the disc and the gate stand at one place (MEASURED for
all three gates in both games). Not played yet.

## A ship that touches without being pushed (27 Dec 2026)

A friend joined a busy game (late-dockseat-0296m9, joined at 2,342) while a medium ship lay against a large one. In
his first step his X4 pushed the medium ship away by 1.26 m/s and noted the two as stuck in each other; at the host
the same two touched, step after step, and nothing pushed.

X4's docking script (`order.dock.xml`, on the dock path) switches a ship's answer to touches off
(`disable_collision_response`) and on again when it has landed; `move.undock.xml` does so for a ship out of a launch
tube, and boarding pods, claiming spacesuits and collecting drones have it off for good. The action (`0xbf8090`) sets
one bit, Jolt's sensor bit, in the byte `+0x79` of the ship's first body (`0xbf780`; `0xbf820` clears it). The save
does not hold it and the script has passed the line, so a loaded ship is solid again. A touch of a sensor stays in
Jolt's list of touches, with no push and no island: this is why every row of touches looked alike.

The record's `flags` word carries X4's three flag bytes from `+0x38` on. The fourth byte is X4's padding, whatever lies
there; the saver now puts the body's sensor bit in it (`JOIN_BODY_SENSOR`), and the admission writes the bit where the
joiner's body has it otherwise (status `body_sensor=`, world row `sensor=1`). No reader of a package looked at that
word, so the package keeps its version.
