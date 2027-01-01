# Path transforms: history

The module: `determinism/navigation/path_transforms.h` (before the move `lockstep_path_transforms.h`). Newest last.

## 2026-11-01: a target relative to a wreck
In a two-client tour test, the player's teleport dropped the battle to attention 2 and three ships took the Linear
model on both clients alike. From the next tick one ship's SetTarget (in UpdatePathing) got a target 0.25 m and about
1 degree apart on the two clients; the relay saw a mismatch from then on. Its path point was relative to client 2's
dead slot ship. At that tick the dead ship had no Agent (its controller was a LinearDecelerationController, the wreck's
drift), so the conversion of the point into the agent's frame (through the pathing hierarchy walk) found no pathing
state for it and converted the span with the component hierarchy transform (`0x3dde10`). Off the MoveWorker (TLS
view 0: every pathing batch job) that function composes each link from the PUBLISHED component view cache (object
`+0xe0` + bank * 0x80, pose block `+0x28`): the render's copy, current only where and when a client renders, whose
index the thread without a view switches between two batches of one pass. On a cache miss it takes the link's own
transform (slot `+0x1440`) at the job thread's TLS game time, which jobs never sync (0: the wreck at its start pose).
Either way the reference's pose was client-local and timing-dependent. Agents read each other only through the
pathing read banks, which the pass does not write; the order of the SetTarget calls (job scheduling) is harmless.
Both flight models take this path: the Linear branch's conversions and the Spline's all end in the walk's or their own
call of `0x3dde10`.

'sim': the five calls of `0x3dde10` in the pathing code that batch jobs reach (the walk's two: up to the next agent,
up to the common ancestor; UpdatePathing's point space; another function's agent space; GetTargetPositionForWingMan's)
go through stubs. On a batch job inside a joined pass (thread class PASS, TLS view 0, admitted frame), when a's live
chain up to b holds a class-0x49 object (the class the walk stops at: a ship or its wreck) without an Agent, the call
becomes `U::Component::GetTransformRelativeTo(a, matrix, pass time, b, 0)`: the same composition up the live parent
chain (`+0x70`) from each link's own transform, at the pass's game time (manager `+0x200`, stored by the pathing
thread and handed by UpdateBatch to every Agent update). The serial pathing join keeps the MoveWorker parked while the
jobs run, so those transforms stand still for the pass. The native call stays (counted): outside a joined pass or on a
thread with a view (`outside=`), a flag argument or a == b (`trivial=`), b not a live ancestor of a within 32 links
(`not_ancestor=`), a link that is a class-0x49 object with a NavigationController (`nav=`: its slot `+0x1440`
refreshes the controller from the banks, a write; the walk reads agents through the banks anyway), and spans of spaces
only (`spaces=`: zones and sectors are static, their cached and own transforms agree on every client). Diverted calls:
`diverted=`. 'observe' computes both for every eligible call (spaces too), keeps the native result and counts the calls
where they differ (`differs=`). Rows (PATH_TRANSFORMS_ROW): calls whose span holds a class-0x49 object without an
Agent, and in 'observe' every differing call; at most 256 per tick. Keys are portable. A formation window
(`gate.path_transforms(mode, from, to)`, at most 600 ticks) rows every call of the formation site with its outcome,
the result matrix and the X4 return addresses above the hook.

Not covered: the velocity variant (the target path passes no velocity) and the walk's own choice of stops and common
ancestor, which read the published view's cached parents (the result in b's frame does not depend on it while cached
and live parents agree). Fail closed: pins of the three functions, the argument setup of the three other calls, the
pass time's store and UpdateBatch's read; every site must hold its original rel32 (the step chain's stub at the point
space site excludes this module and the reverse); an unreadable pass time or an exception in the composition counts a
failure (that call runs natively). Sites swapped by compare-and-swap, other modules' pins see the original bytes,
owned and failure-free every gate tick (stop reason 180), restored at stop. Windows only.

## 2026-11-10: the steering step's dock sites
After a far-sector hot join, a fighter parted from the session by 0.0003 m in one tick, at another tick each run,
with every input of its model equal (found by the hot-join session's write watch). The Steering step has a branch for
a ship that flies to a dock (agent `+0xf5c` and `+0xac8`, a time gate at model `+0x378`). It looks the dock object up
and asks `0x3dde10` twice for its transform in the frame of a second component (the dock's position, compared with a
range; its frame for the approach), flag 0, the matrix set to the identity first. The same published-cache read as
above; the dock was a bay of a carrier, so the chain held a flying ship (its cached pose the last one this client
published for drawing) and animated parts. Sites dock_point and dock_frame: on a batch job in a joined pass, with b a
live ancestor of a, the call becomes X4's own pathing hierarchy walk, the conversion the pathing code uses for a path
point: up to each object with an Agent through that Agent's pathing read bank, the spans between through the walk's
two calls of `0x3dde10`, which are sites of this module. Inside a dock site's walk (a thread-local depth) those two
divert spans of spaces and parts too and always compose, in 'observe' as well, so 'observe' compares the dock sites'
whole result with the cache's. `dock_agents=` counts the dock calls whose chain holds an Agent's object.

## 2026-11-10: 'all' (an experiment for far-sector joins; 'sim' stays the default)
Two more cases leave the published caches. (1) A span of spaces and parts only is composed like the others: a client
that never drew a zone has no cached parents for its objects, so "static, the same on every client either way" does
not hold there. (2) b is not above a: `0x3dde10` with flag 0 then lists b's cached parents, composes a's chain up to the
first of them and applies the inverse of b's chain from there. That is the formation site's usual case (a wingman's
slot from its leader's zone into its own: in one session 173,409 formation calls, 173,838 not_ancestor, all native),
and both open far-join cases were a formation leader that parts with its escorts a tick behind. Here the first live
parent of b that is also above a is the common ancestor c; a's chain up to c is composed into the matrix, b's into an
identity, and the result is the first in the second's frame. An object with a NavigationController on either chain:
native. `siblings=` counts the composed calls.

## 2026-11-11: published against live parents
'observe' also measures the hierarchy itself (`parents=calls/differing`): for every call of a site on a pass job it
walks a's and b's chains and compares each link's published parent with the live one. The pathing code walks
published parents inline in 98 places (four in GetTargetPositionForWingMan before this site's call); whether those can
differ from the live parents on a client, for example for a zone it never drew, was a guess: this counts it.

## 2026-11-19: dock rows and dock gate rows (diagnostics)
The refit and trade splits (police mass-traffic ships near a wharf or station) all parted first in these sites'
counts: one client made the dock_point call two or three steps more before the dock_frame call that starts a dock path
(and the keyed timer draw after it). In the Steering step that is the range test between the two calls: the ship's
position against the approach point (the agent's vector at `+0xaa0` + bank * 0x10 put through dock_point's result),
within the length of the model's `+0x2c0`; then the dock's navigation octree. A dock row per call of either dock site
inside a Steering update (the flight module keeps the update's model and slot per thread) gives the ship, the
outcome, the thread class, the result, and the range test's raw inputs; two clients' rows compare as sequences per
ship. With the option every other row names the stepping ship too, and the probe writes every row on every tick (a
trade split had parted first between two status ticks, whose rows were never written).

Dock gate rows: in a refit test, client 2 made a ship's dock_point call against a wharf at a tick when client 1 made
none, while both pathing walks agreed; 35 ticks later a police ship near it flew apart. Client 1's step had not entered
the dock branch that tick, so no dock row said why. The branch's entry in the Steering step (not a cheap update): no
dock path pending (`+0x388`), agent `+0xf5c`, the dock frame, agent `+0xac8`, the dock's ID at agent `+0xa90` + read
bank * 8, model `+0x68`, and model `+0x360 == +0x368` or the step's time past the next check (`+0x378`). It is read at
the start of every Steering update: one row per ship whenever that tuple changes, from its first update with agent
`+0xf5c` set to the first without; ships with no update for 600 ticks are forgotten at the next multiple of 600, the
same on every client.

## 2026-11-27 .. 2026-11-28
The stub pages carry unwind frames for the gate's stack walks. `native_gate_path_transforms_rows_all` (diagnostic):
in the row window every call of any site that keeps the native composition from the published view caches is a row,
with its outcome, a, b, the result and the return addresses above the hook: in one observe battle a body's input parted
with every physics step digest equal before it and one ship's published banks apart, and these rows name a simulation
read of a client's bank, its caller and what it returned.

## 2026-12-02: both X4 builds.

## 2026-12-17: 'all+outside', the default in 0.27.0
After a player's ship was destroyed and attackers re-targeted the wreck, the pathing sites' calls outside a joined
pass read X4's per-PC view cache: one PC composed the wreck from the render's pose, the other from its transform,
and the game split 7 ticks after the death (every replay within four deaths; 'all' alone split too). 'all+outside'
composes those calls from live transforms at the thread's game time: replay dd11a4 stayed in sync to its cap through
8 deaths, 5 with a re-target, counters equal on both PCs (outside_composed_view=112116, failures=0).

## 2026-12-18: the route calculator's two calls
Two splits of the 0.27.2 candidate (After the Fall with own companies at tick 6469, and the same world continued at
9367) were each one ice miner of player 2's sector (M solid miner, MiningCollect, flight behaviour 'pickup') whose
motion parted in its last bits within one step, while it collected an ice fragment (lineardeceleration, keepangular:
spinning) and every other ship stayed equal. The route calculator's job reads its components and obstacles through
the hierarchy transform at 0xec13db and 0xec1ebd on its own thread, that is from each PC's published view cache, and
no module routed those calls. They are sites 5 and 6 now: a chain holding an object without an Agent (a drifting
wreck or fragment) is composed from live transforms at the pass's game time, every other call stays X4's (ships keep
their bits). The calculator runs at the spline phase's points, where every client has the same pass.

## 2026-12-24: the part a region's wave runs from
A region whose strength is a wave (a component's sequence with a wave speed and a part it runs out from) works out
`(time since the start) - (distance from the part) / speed` at 0xeddf00, and damage, push and radar cover of regions ask
it. The part's place came from 0x74ccb0 at 0xede103: the picture's table of moving parts where this PC draws the
component, the part's own place where it does not. So a part that moves would hurt other ships on one PC than on the
other. Found by reading every caller of 0x74ccb0 (nine: three draw, one is a screen position, one a sound, the path
mesh and the nav octree have their own cure, 0x74c545 is site 23); no game has shown it. It is site 29, `wave_part`,
by the rule of site 23: the simulation gets the part at rest, the picture keeps X4's answer.

## 2027-01-01: the ships to give way to, each worked out once in a pass (X4MP_PLACES_KEPT)
A round of players: one of them had 500 and more small ships standing together beside another player. From then on the
pass took 25 to 45 ms a step instead of 0.8, 196 ms of work on eight threads (MEASURED, all counters of all rows before and
after). Some 340 to 550 ships bring their list of what to give way to up to date in every step: 99,600 entries a step, and
they are the same 500 ships. For each entry X4's loop (0xeaf920 to 0xeafbf5) asks 0xeadc70 for the other ship's place, which
takes and gives back the pathing manager's lock, and has some five references on the one space they all stand in taken and
given back; then site 16 (`avoid_fast`), two walks up the parents with two more calls each. Eight threads, two words of
memory (READING).
Now each worker keeps the places it has worked out while it takes groups of a pass (`places_kept.rs`). The loop's first call
is ours: it writes the entry, with X4's sums in X4's order, and says "no such ship", so X4's loop does nothing more for it.
The read bank and the spaces stand still for the pass, so the entry is the same to the bit, and one PC may do it alone. Mode
1 lets X4 work and compares each entry with ours: `kp_unlike` must be 0. Calls from inside another call's walk leave no
update mark any more: whether they are made hangs on what this worker has kept. Not played yet.
