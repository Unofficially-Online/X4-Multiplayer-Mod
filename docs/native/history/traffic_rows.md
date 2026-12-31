# Traffic rows: history

What was found, and why the code is the way it is. Module: `src/native/engine/determinism/attention/traffic_rows.h`
(before the move `lockstep_traffic_rows.h`; groups traffic_rows and traffic_pass of the region camera). Newest last.

## 2026-10-30: who queues mass traffic ships (rows, diagnostic)

A traffic object's queue (pending tree `+0x290`, count `+0x2b8`) is what Zone::Move's `0x8be450` makes real ships of
(`0x8bfb40`). In a two-client tour one ship appeared on client 1 alone at tick 208, also with traffic_views = 'block', so
not (only) the render pass's late queue. The writers of a queue: the render pass `0x8aba40` (late `0x91eec0`; early,
inline at `0x8abf46`, for a tracked member), Zone::Move's `0x82d680` -> `0x8bd190` (when the zone's `+0x520` is set),
the switch-on lane builds (`0x8aacb0` -> `0x8ad220`), U::Player::vfunc10 and `0x71bac0` -> `0x8c4550`, and the event
listener `0x82d040` -> `0x8bce50`.

Rows (policy rows; key: the traffic object's station or zone, as the policy rows key traffic objects):
- site 10a: the render pass queues a tracked member early (the jump at `0x8abf2d`): a = its MassTrafficID's low 32 bits;
- site 10b: the render pass's late queue (`0x8ac5af`): a = the record's ID, low 32 bits;
- site 10c: a queue grew inside Zone::Move's `0x82d680` (`0x834c95`): a = before, b = after, pend = the object's ordinal;
- site 10d: a queue grew since the last Zone::Move, outside it (seen at `0x834ca9`): a, b, pend as 10c;
- site 10e: queue growth inside the traffic pass.
A network's objects: `+0x40`, then `+0x370` entries at `+0x48` (inline when `+0x368` is 100). The last count per
object is kept in a table by object pointer (local addresses, never logged). A tour then showed client 1 alone, at tick
195, two 10a rows and at 196 a 10d row a=0 b=2, the ship at 196: the render pass's early queue of a zone client 1
renders.

## 2026-10-30: the traffic pass (group traffic_pass; native_gate_traffic_views = 'observe' | 'view')

The render pass's traffic update for every view point, from the simulation, the same on every client. `0x8aba40`
writes four things the simulation reads: the late queue (`0x91eec0`, a member near a player view), the early queue (a
tracked member in its lane window, any rendered zone), the placement of real traffic ships on their lane (`0x6e59b0`,
two calls) and their collision-ignore pairs (`0x8c0180`).

The pass runs at `0x834ca9`, after the native check and the rows: for every view point latched in the zone's sector
(slot order), `0x82f1e0(network, zone, view)` with a view whose `[0]` is an eye at the anchor's origin (zeros), `[1]` the
view point, and `+0x90` the camera that `0x82f1e0`'s loads find (a player view: the cutscene manager's `+0xb0`, else
the universe's `+0x3d0`, the stand-ins when routed). Zone::vfunc693 calls `0x82f1e0` for every zone it renders, before
its attention limit (8, for the fields); a tour with that limit here visited the view points' own zones only and never
the zone of the render pass's early queue (no pass early, no placement), so the pass takes every zone of a view
point's sector. `0x82f1e0`'s own zone test (`0x83ef20`, routed) keeps the range. Inside that call: `0x3dde10` (three
calls; it reads the published view banks) is answered with the simulation's relative transform at the thread's game time
in the common cluster, and `0xfb36d0` (instances) is skipped.

`0x8aba40` also keeps the object's last update time (`+0xe8`, stored at `0x8acc97`): a member whose window began since
then runs the behaviour's slot-16 hook (`0x8abd76`, welding and build effects) and raises its MassTrafficID's times (the
maximum, at `0x8abe13`).
- 'observe': the pass writes nothing it can avoid (queues answer "not queued", placement, filters and the hook skipped,
  `+0xe8` put back); the render pass is untouched; the raised times are the same maxima the render pass writes for the
  zones it renders. Rows 10a/10b carry b=2 for the pass's would-be queue.
- 'view' (with traffic_views = 'block' routing, so render views are never player views): the pass writes all of it, the
  hook's effects included, on the simulation thread; the render pass's early queue, placement and filters are skipped,
  and as the pass has already moved `+0xe8` to the frame's time, the render pass's hook and raised times find nothing
  new: it only draws.
Not covered: a zone a client renders but no pass visits (attention below 8 in the simulation). No RNG is drawn by any
of these.

## 2026-11-10: every zone's mass traffic restarts in the same tick at a join

A zone's traffic members are not in a save: the session's have run since its start, a joiner makes its own at its load,
and nothing shows it until a player is near and tracked members become ShipExtraSmall. In a hot join five ticks after
the handover the pass queued nine members with IDs from 2142 on the session and eight from 2169 on the joiner. X4 has its
own restart: a traffic object with the byte `+0x28c` set (`0x831319` sets it) is switched off and on again by the next
traffic update (`0x831a3e` / `0x831aa3`: `0x8aae20` then `0x8aacb0`, which clears it), its lane network built anew. In
the Zone::Move of the restart tick (set by the join at the boundary after T+1) every active traffic object (`+0x1d0`)
of every network gets the byte, so the synced pass after that frame rebuilds them all, on every client from the same
world and the same keyed draws. Zone::Move holds g_MassTrafficLock there and the pass is joined. Status
rebuild=tick:objects:networks.

The same day: a policy row where the traffic pass places each traffic ship (site 10f, diagnostic).

## 2026-11-11: the camera step's phase at the restart

The same tick also puts every traffic object's camera step back to its first: `0x8ab1e0` runs it when the pass's time
has passed the last one (`+0x248`) by 0.2 s, and a new object starts at -1.0. The restart kept that time, so the
session's objects kept the phase of their first switch-on and a joiner's had its own (the host's zone: every eight ticks
from 3250 on the session and from 3252 on the joiner); with -1.0 written the steps fall on the same ticks. Active or
not: an object switched on later starts from -1.0 too.

What a switch-on built is dumped as policy rows (diagnostic, in 'view'; written by the region camera's activation for
an object that went from off to on): site 113 the thread's random word (TLS `+0x318`) when X4's switch-on returns (a =
low half, b = high half); site 117 a = the number of lanes (`+0x230..+0x238`, pointers), b = the number of member
entries (`+0x268..+0x270`, 0x28 bytes each), pend = the low half of `+0x160`; site 116 one row per lane: pos = its start
(`+0x10`), a = its ordinal, b = a fold of its end (`+0x20`, three floats), pend = the dword at `+0x110` (float bits 15,
20, 40, 100 seen). Why: after a far-sector join the zone of the joined player's start switches its traffic on in the
same tick on both sides, from the same eight docks and the same random word, and the session built 942 lanes where the
joiner built 909 (the fight start, five runs; the first 431 lanes equal, the rest connect other waypoint pairs inside
the stations); the camera step right after then spawned the lanes' members with 604 against 654 draws, and one XS ship
more appeared on the joiner. Tried without effect and taken out again: the build's eleven inline loads of a cached
parent (object + 0xe0 + bank * 0x80) read as the live parent, its three calls of `0x3dde10` answered from the
simulation, and the thread marked as one with a view (TLS `+0x314`) for the build; with them the build's transform calls
were the same 482 on both sides and the lanes were still 942 and 909. So the difference is not in the published view
caches the build reads directly; open: where a station's waypoints or their pairing come from.

## 2026-11-18: the arrival test of a real traffic ship (site 113, diagnostic)

The temp-component update `0x8be450` asks whether a real traffic ship is at its member's place (within 10 m; only then
can it leave: RemoveTempComponentEvent at its expiry or beyond the traffic distance). Key: the ship. pos = place - ship
in the network's space; a/b/pend = the float bits of the thread's game time, the place's x and the ship's x. The call
`0x8be72a` (the ship's GetTransformRelativeTo; the place, from `0x8bee50`, is the matrix 0x40 bytes below its out matrix
in the caller's frame) passes through. Found: one police traffic ship left at ticks 3019 and 3024 on two clients whose
scripts had drawn the same numbers all the way; these rows say which side of the test differed.

## 2026-11-25: a joiner switches on what the session had on

In a fixture-free session (the host at its start near stations) the restart marked only the objects that were on
(`+0x1d0`). A joiner's load has no traffic members and its objects switch on later by themselves, so at the restart
tick the session rebuilt one object and the joiner none: the session's five XS police ships of that zone went at T+3 and
its new members' pilots started their NPC state machines (+430 runtime IDs by T+8, the joiner's own 100-200 ticks
later); every part of the digest apart from there. X4's own switch-on `0x8aacb0` (called after `0x8aae20` for a marked
object) builds an object that is off and sets `+0x1d0`, so marking an object that is off switches it on in that update.
So every client notes, per network, its zone's portable key, the object count and which are on (in the check, under
X4's traffic lock: one note per network, the last update's); the saver's notes go into the join package (the probe's
'traffic' state, gate.traffic_active_state at its frame T); a joiner restores them (gate.traffic_active_restore) and
its restart marks the objects the session had on as well, by their place in the network's list, where the counts agree
(else mismatch). Status active=notes:rx:switched:extra:mismatch (extra: on here, off on the session; left on).

Marking is not enough for an object that is off. Zone::Move's ready check `0x831390` is true only when the network's
first object is on, so with it off the pass never runs and the mark stays; X4's own update task (`0x82ed50`, the first
object off, in a time budget) did not switch it on in 800 ticks. So the joiner switches those objects on itself with
X4's switch-on `0x8aacb0` (the pass calls it in this same Zone::Move under the traffic lock; it builds the lane network
through `0x8ad220` and sets `+0x1d0`, or switches off again when the build fails), then marks them: the check is ready
and the pass takes the session's path, off then on (`0x831440`'s mark handling).

Then the joiner's switch-on ran and its build failed. `0x8ad220` needs every large object under the object's zone
(`0x8afaf0`: ComponentFilterByHasCachedWaypoints) to have its cached waypoints: Positional::vfunc891 -> `0x1092300`
looks them up in the cache at `DAT_146cf19f8` (by macro, or by ID for some objects) and on a miss queues the object
(`0x1092870`: a request set and the cache thread's semaphore) and gives nothing, so the build fails and `0x8aacb0`
switches the object off again (`0x8aae20` with 1: for an object that is off it clears its own lists and the bytes, no
IDs, no draws). The session filled those caches long ago; a joiner fresh from its load has not. Each failed build
queues the first missing one, so the joiner retried the switch-on, a few ms apart, for at most 4 s: the cache thread
fills them meanwhile (it is not this thread and takes no traffic lock). The catch-up waits, the world does not change.
Status built:unbuilt:tries:wait_ms.

## 2026-11-26: the quiet window and one try

Every client keeps mass traffic off from T-6 to T+2 (mass_traffic's quiet window), so the join save holds no traffic
members: inside it the check switches a network with any object on off with X4's own switch-off (`0x82f110`, as
Zone::Move `0x834cc7` and MassTrafficUpdateTask do), which removes the members its own way, and runs no pass. The joiner
now carries and waits for the nav octrees at its first join, so they are there at the restart: the switch-on is tried
once (wait 0 ms).

## 2026-12-02: one gate for both X4 builds

The sites and pins (in the region camera's tables) are mapped to the hotfix build through the build table.

## 2026-12-23: deterministic BuildLanes waypoint and station-octree ordering

The open 2026-11-11 lane-count mismatch ("942 lanes vs 909; first 431 equal, rest connect other waypoint pairs inside the
stations") and a live `v0.28.17.1` desync on one `ShipExtraSmall` (`80e41131aed1412a`) in zone `0x3e00b` at tick 58,433
came from raw heap-pointer ordering inside `MassTraffic::BuildLanes` (`0x8ad220`):

- `0x8b38b0` (station NavOctree waypoint pairing) inserts station waypoints into two local RB-trees via `0x966d90`
  (`0x8b3aca`, `0x8b3bce`, `0x8b3c9a`), whose comparator sorts by raw `(Component* heap pointer, WaypointDef*, idx)`.
  `0x8b38b0` then iterates the in-map in raw `Component*` pointer order, calling `0x8b2a90 -> 0x108cc00` (NavOctree A*)
  and assigning sequential synthetic node IDs (`(*counter)++`) and inserting graph edges in pointer order. Downstream,
  `0x8b09c0` walks graph nodes in `(RuntimeID, WaypointDef*, idx)` order — which for synthetic nodes is pointer-ordered
  `synth_id` — breaking distance ties differently, and `0x8ae7b0` runs Dijkstra and enforces per-station/per-pair lane
  caps in graph-edge insertion order, building different station lanes and spawning XS ships on different lanes.
- `0x8afaf0` (`RC_COLLECT_CALL`, call 17) collects zone objects in view-bank children order, and `0x8b04f0` (`0x8b0276`
  in `0x8aff80`, `0x8b3a3f`/`0x8b3a4c` in `0x8b38b0`, `0x8b45eb`/`0x8b45f7` in `0x8b4140`) leaves collected waypoints in
  module-children order.

Under `RC_POLICY`, call 17 now sorts the collected `Component*` vector in-place by `Component->RuntimeID`, calls 91..95
(`0x8b04f0`) sort collected `Waypoint` vectors in-place by `(Component->RuntimeID, WaypointDef*, idx)`, and calls 96..98
(`0x966d90`) perform the exact RB-tree emplace using X4's node allocator (`0xd03d0`), constructor (`0x96aa80`), and
rebalance leaf (`0xb32e0`) but ordered by `(Component->RuntimeID, WaypointDef*, idx)`.

## 2026-12-24: the picture writes nothing into the traffic's objects (X4MP_PICTURE_STILL = 2)

A player's log of 0.29.0.3 showed the traffic's random numbers one apart between two PCs long before the split, each time
in rows where the picture and the simulation had also met in a traffic lock (`TRAFFIC_SIGNAL signalled`).

READING of X4 9.00 and of our own code: in 'view' the picture may neither start a member's window nor write its time, so
`tp_render` wrote 1e300 into every object's last update time (+0xe8), ran X4's update (0x8aba40) and put the old times
back. Our own pass runs on the traffic's thread at the same time and takes no lock against that. In the same network it
read 1e300, so no window had "just started" (0x8abdab), the group's end times stayed, and with them the choice of the next
group and its draw; or its own new time was lost under the old one. Which of it, and when, hung on that PC's pictures.

0x8aba40 uses the field in three places: the argument of the start hook (0x8abd66, already skipped for the picture), the
start test (0x8abdab) and the write at the end (0x8acc97). The last two are now jumps of the region camera (group
traffic_pass): while `only` is above 0, a thread that is not the pass starts no window and writes no time. So the picture
touches nothing the pass reads; there is no lock and nobody waits.

The status `traffic_pass=` has `still:mode/kept/met` and `own` (28 Dec, below): `kept` = times the picture did not write (it shows the cure runs),
`met` = passes that began in a network the picture was in at that moment. Both are a PC's own and differ between PCs.
`0` is the old way; `t` and a number behind the mode (`0t3`) keep the picture in each network that many milliseconds
longer, for tests: they bring the moment about on purpose.

PROOF: unit test `test_tp_meet` (two threads in one network, the two stubs' own machine code: with the old way the pass
starts nothing and its time is lost, with the new one neither). No game has shown it yet.

CORRECTION (the same evening): this is a race less, and NOT the cause of the split above. MEASURED: `met` stayed 0 in every
game, also with the picture kept 3 ms longer in each network, and a game with this cure on parted in the draws all the
same (14,544 and 14,543 at step 9,020). READING: the thread that throws the dice (0x8ab1e0, 0x8a7040) never reads +0xe8.
That game had the path trees of stations and ships built the old way on purpose; its twin with the trees made from one
agreed object had them and the draws equal in all 288 rows. X4 lays a station's traffic lanes through those trees
(0x8ad220, 0x8ada60), so two PCs with other trees have other lanes. The note on that cure is in nav_octree.md; whether it
was the cause in the player's game is not shown by this pair alone.

## 2026-12-28: a stub knows the pass by its stack, not by the thread's number (the Mac's own partings)

Two games of 0.29.5.4 with a Mac among four players parted at steps 6,670 and 4,836, the Mac alone, in one craft of a
station's or ship's lane traffic: that PC had one member of the traffic less. No random number, no rounding, no count of
passes differed.

MEASURED: `kept` of the row above grew by 19 of 19 (another game: 8 of 8) in steps 3 to 4, where the picture had not run
once, on every Mac and on no Windows or Linux PC. The three stubs asked `cmp eax,gs:[0x48]` (is this the pass's thread),
and there the answer was no for the pass itself; the same word read by a `mov` in compiled code was right on the same PC.
Why that compare fails there is not known (CrossOver or Rosetta); nothing may rest on it.

READING: the start stub (0x8abdab) then skipped "this member's window has started" for every member, so the group's word
+0x48, the end of its started members, was never raised. When a traffic object or a group ends (0x8bb3c0, from a trade
done, a repair ended, a module finished) X4 throws out the members that fly longer than that word: on the Mac also those in
the air. Until such an end nothing differs, which is why the PCs went on alike for thousands of steps.

CURE: the pass leaves a mark, the address of a local of its own, in `skip` and `only`, and a stub asks whether it runs less
than 64 KiB below it on the stack. Another thread's stack cannot lie there, and nothing of Windows is read. 0 is nobody, 1
is above no stack, as before.

`own` counts the times written, only ever by the pass in 'view': the same number on every PC of a session at the same step,
and 0 where the pass is refused. The number behind it (`own:written/refused`) counts the pass's own writes kept back; it is
taken only in passes no picture was near, and must be 0 on every PC. We have no Mac: the unit test shows a stub that
refuses by the mark alone, and the next report of a Mac must show `own` above 0 with 0 behind it.

## Whether a zone's traffic runs: ask the zone (24 Dec)

Two late joins parted because one PC ran the small traffic of a zone and the other did not, though the zone's level was the
same on both (MEASURED: lj-fight4, one zone, from the first step on). READING of X4: a component keeps its level and parents
three times: its own (+0x1ec, +0x70) and two copies for the threads that must not wait, swapped with the pictures. The
drawing's visit of a zone (call `0x82f207` of `0x83ef20`) and the traffic's task (call `0x8c0b0b`) ask with "from the
copy"; Zone::Move itself asks with "from the zone". How often the copies are swapped differs between PCs, and after a load
the joiner's second copy still had the level of the load. Both calls now ask the zone itself while the traffic is ours;
the task runs while the ships' thread is parked and the step waits for it, so nothing changes the level under it. The
status row's `near:asked/apart` counts the questions and those the copy would have answered otherwise: that second number
may differ between two PCs, for it is about the copies.

## 2026-12-24: a running sum over the traffic's members (X4MP_TRAFFIC_SUM, on)

A test game of the build before the cure above parted by itself: the traffic's draws of the two PCs were 0, 1, 3, 2, 1, 0
and 0 apart in seven rows, 60 steps from row to row, with everything else equal. The count comes level again, the members do
not have to: a group that is chosen in a later pass gets another seed, so other lanes and other start times, and one of
its ships becomes real beside a player much later, at another place on each PC (the shape of a player's report).

So `traffic_rows/members.h` sums the members themselves: at Zone::Move's ready check, in every 16th step (until 25 Dec every
4th: 0.045 ms a step, `traffic_members_us` of a game of 5,600 steps with 1,500 members), each member of the
zone's network by X4's own key (0x8bd190: its way's place in the object's list, ten times the start time), the zone's world identity
and the object's place in its network. The order in a list and the addresses do not count. REGION_CAMERA has
`traffic_members=FROM/COUNTED/SUM` (a running sum: once apart it stays apart) and `traffic_members_now=STEP/MEMBERS/SUM`
(that step alone: are they level now), `traffic_members_bad` (lists that could not be read) and `traffic_members_us` (its
own time). It starts again 64 steps behind a join's restart. It only reads and stops nothing.

`traffic_rows/lanes.h` (the same switch) says one step earlier whether two PCs part: at every switch-on of a traffic object
(0x8aacb0, seen from off to on) it sums the lanes X4 just laid: start, end and speed of each. REGION_CAMERA has
`traffic_lanes=SWITCH-ONS/LANES/SUM/ORDER` (SUM does not know the order in the list, ORDER does), `traffic_lanes_last=
STEP/LANES` and `traffic_lanes_bad`. Members apart with the lanes equal: look at the times and the dice. Lanes apart: look
at the path trees and at what the lane builder reads of the objects. It reads some views that follow a PC's own pictures
(0x8aae20 and the builder's helpers read the published component views); in November the lane builder was given the
simulation's own instead and nothing changed, so that is a place to look and no finding.

## 2026-12-25: SUM and ORDER of traffic_lanes read the word behind a lane until now

A lane is 0x90 bytes long. The sum also took the word at +0x110, which is the next lane's speed, and for the last lane of
a list whatever the PC has there. So SUM and ORDER came apart by chance: at 11 of 17 switch-ons of a game whose world,
members and dice were equal to its end. The counts were right. In the memory of three running games all 2,878 lanes had
the same start and end on both PCs, to the last bit and in the same order. The speed is the lane's own now (+0x80), and
the lane's size stands beside it as a check of the compiler. Rows of builds before this one: only the counts say anything.
The word at +0x110 the members' sum takes is right: a member points to its way, which is longer and has
its place in the object's list of ways there (called a count of lanes here until later that day). A member that is apart for
fewer than 16 steps can be missed; one on another way stays apart as long as it is there.

## A craft's target, turned twice (25 Dec)

Players' games lost X4 through a small craft of a station's traffic that was thrown out of its sector, twice as far at each
change of its zone, until its place was no number a save can write. In one of our own saves that craft stands with the 17
zones it had been given: every one of the 18 rungs behind the first lies at 'true place + old zone - new zone', within 3
to 69 m at distances up to 3.2e7 m (MEASURED). That is a target turned from the old zone into the new one although it was in
the new one's numbers already.

READING of X4. 0x6e59b0 writes the target counted in the zone the craft hangs in. In a change of zone the craft hangs in the
new one from the event on; the agent (+0xef8) follows by an order (SetContextOrder) at the step's end, which turns both
banks, the target too. X4 places from the picture, behind that end. Since 'view' (October) we place inside Zone::Move,
between the two, in every sector with a player.

CURE (settle.h, targets_settle.rs): a target written for a craft whose agent counts in another zone is kept, and written
again behind the orders and before the pathing pass, into the same bank. Not a turn of our own: a warp to a given place
orders the change without turning, and there X4's numbers are right as they were written. The row `traffic_pass=` has
`turned:righted/kept/left/full/metres@step`: targets put right, targets kept, those whose craft was gone or never told,
those the list had no room for (0 wanted), the longest way one was wrong by, and the last step one was. The first two and
the last are the same on every PC.

Changes of zone nearer than 50 km gave no row and no crash, but the craft was wrong for a step all the same; they count
too. PROOF: unit test `test_rc_traffic_settle`. No game has shown it yet.

## 2026-12-24: a running sum over the traffic's members (X4MP_TRAFFIC_SUM, on)

A test game of the build before the cure above parted by itself: the traffic's draws of the two PCs were 0, 1, 3, 2, 1, 0
and 0 apart in seven rows, 60 steps from row to row, with everything else equal. The count comes level again, the members do
not have to: a group that is chosen in a later pass gets another seed, so other lanes and other start times, and one of
its ships becomes real beside a player much later, at another place on each PC (the shape of a player's report).

So `traffic_rows/members.h` sums the members themselves: at Zone::Move's ready check, in every 16th step (until 25 Dec every
4th: 0.045 ms a step, `traffic_members_us` of a game of 5,600 steps with 1,500 members), each member of the
zone's network by X4's own key (0x8bd190: its way's place in the object's list, ten times the start time), the zone's world identity
and the object's place in its network. The order in a list and the addresses do not count. REGION_CAMERA has
`traffic_members=FROM/COUNTED/SUM` (a running sum: once apart it stays apart) and `traffic_members_now=STEP/MEMBERS/SUM`
(that step alone: are they level now), `traffic_members_bad` (lists that could not be read) and `traffic_members_us` (its
own time). It starts again 64 steps behind a join's restart. It only reads and stops nothing.

`traffic_rows/lanes.h` (the same switch) says one step earlier whether two PCs part: at every switch-on of a traffic object
(0x8aacb0, seen from off to on) it sums the lanes X4 just laid: start, end and speed of each. REGION_CAMERA has
`traffic_lanes=SWITCH-ONS/LANES/SUM/ORDER` (SUM does not know the order in the list, ORDER does), `traffic_lanes_last=
STEP/LANES` and `traffic_lanes_bad`. Members apart with the lanes equal: look at the times and the dice. Lanes apart: look
at the path trees and at what the lane builder reads of the objects. It reads some views that follow a PC's own pictures
(0x8aae20 and the builder's helpers read the published component views); in November the lane builder was given the
simulation's own instead and nothing changed, so that is a place to look and no finding.

## 2026-12-25: SUM and ORDER of traffic_lanes read the word behind a lane until now

A lane is 0x90 bytes long. The sum also took the word at +0x110, which is the next lane's speed, and for the last lane of
a list whatever the PC has there. So SUM and ORDER came apart by chance: at 11 of 17 switch-ons of a game whose world,
members and dice were equal to its end. The counts were right. In the memory of three running games all 2,878 lanes had
the same start and end on both PCs, to the last bit and in the same order. The speed is the lane's own now (+0x80), and
the lane's size stands beside it as a check of the compiler. Rows of builds before this one: only the counts say anything.
The word at +0x110 the members' sum takes is right: a member points to its way, which is longer and has
its place in the object's list of ways there (called a count of lanes here until later that day). A member that is apart for
fewer than 16 steps can be missed; one on another way stays apart as long as it is there.
