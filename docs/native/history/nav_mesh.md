# Nav meshes: history

The module: `determinism/navigation/nav_mesh.h` (before the move `lockstep_nav_mesh.h`). Newest last.

## 2026-11-01: a station's people appeared on per-PC ticks; 'sync' and 'observe'
On-foot test runs with both ships 3 km from a wharf: the relay's digest differed at ticks 65-66 and 68-71 and agreed
again at 67 and 72, while every logged row agreed. The runtime-ID census parted at tick 70: one allocation more on
client 2, from NPCSlotsValidatedEvent (cue OnNPCSlotsValidated in md/npc_instantiation.xml, whose InstantiateNPCs
places the station's people). The digest carries the next runtime ID, so the same NPCs created two ticks apart are a
passing difference; their scripts start two ticks apart for good.

What X4 does (9.00, pinned):
- Request: an object that gets its props (GeneratePropsEvent, Positional slot 521, also WalkableModule slot 521) asks
  AI::NavMeshCache for its interior nav helper. The cache puts the ID into one of four priority sets (0 the player's
  own container, 1, 2; sizes at `+0x248 + 0x40*i`). A rebuild request appends to the list `+0x320` (size `+0x328`).
  Both run under the lock `+0x1f0` and release the cache's semaphore (`+0x58`) once per call.
- Debounce: a request that adds its ID, and every rebuild request, also put the ID into the busy set `+0x170` (lock
  `+0x148`). The cache's frame update (primary vtable slot 1) clears `+0x1b0` and swaps it with `+0x170`. It runs only
  from the view-cache publish on the MoveWorker, once per UniverseFrameUpdate. The busy test reads both sets, so an ID
  stays busy until the second UniverseFrameUpdate after its request.
- Thread: the cache's own thread (secondary vtable slot 1) waits on the semaphore through the WaitForSingleObject
  import, then takes the lowest ID of each set in turn and builds it (the generate), then the rebuild list (the
  rebuild). An ID is erased from its set only after its build returned. Both builds take the build lock `+0x30` and
  sleep 10 ms while their ID is busy, so natively a helper is built at wall-clock time, 10 ms after the busy sets let
  it go.
- Publish: the build stores the helper with the thread's TLS game time (`+0x18` of the record), publishes it in the
  map `+0xd0` (lock `+0xa0`) and posts NavHelperGeneratedEvent to the object at the thread's TLS game time; a rebuild
  posts NavHelperRegeneratedEvent. Their dispatch (listener slots 454/455): NavContext posts NPCSlotsValidatedEvent to
  the interior and its station.
- Stop: the thread runs while the byte `+0x60` is set; the cache's shutdown clears it, releases the semaphore and
  waits for the thread.
So when the people of a station appear, and when a walking NPC or the player finds the interior's nav helper, was the
cache thread's wall-clock time on each client.

'sync': three call sites of the thread loop go through our code: the two builds (5-byte calls, through jump stubs) and
the thread's wait on its semaphore (the 6-byte import call keeps its length: its displacement points at our pointer
cell, so the return address is X4's own). From the thread's first arrival at its wait after arming, it neither takes
an ID nor builds outside the gate's joins.
- Take: after the semaphore wait returns, the thread waits while the builds are closed. So it takes IDs only inside a
  join, from the sets as the joined world left them, in X4's own loop order.
- Build: a build waits while the builds are closed. Inside a join a busy ID is not built (the thread would sleep in
  X4's build until a UniverseFrameUpdate the join holds back): it is held and deferred to a later join, and the join
  does not wait for it. The busy sets change only by requests and UniverseFrameUpdates, so which join builds an ID is
  the same on every client.
- Join: the gate's main-thread join (MoveWorker joined, before FrameTick, right after the nav octree join) opens the
  builds, waits until the thread holds nothing it can build (no build running; no ID left in the sets or the list, or
  the held ID deferred) and closes them. Inside the join the builder's TLS game time is the join's (the frame thread's
  TLS time), so the record's time and the event's are the same on every client; it is put back after the build.
Before the first join (the snapshot load and the boot) nothing is built. The boot runs one UniverseFrameUpdate, so
the load's requests are still busy at join 0 (one deferral) and are built at join 1, at tick 1's game time; requests
made later in the boot frame follow at join 2. Arming releases the semaphore once so an idle thread comes round to its
(now ours) wait in the menu. A build taken before that runs natively while the menu lasts (`pre_gate=`); once the
load is requested (boot phase 1) the builds close whether or not the thread came round (`cycled=0`).

A test build stopped at boot with join_timeout: the builds were open until the first join, the thread took a load ID
at once and slept in X4's build on the busy sets, and the join held back the UniverseFrameUpdate that would clear
them. Since then nothing waits on the busy sets inside a join, and a build found sleeping on them there (it entered
X4's build outside a join) stops the module at once (`build_busy`) instead of after the 30 s timeout.

The receipt `NMESH_1:<builds>:<hash>` joins the declared state. Per join with builds the hash folds the tick, the
count and an order-independent sum over (portable key, class, kind) of what the join built, so a helper built at
another join on one client, or another set, differs at once. 'observe' installs the same sites without waiting:
NAV_MESH_ROW per finished build with the tick read on the builder thread.

Residual: a thread that does not come round to its wait before the load (`cycled=0`: it was in a native build of the
menu's world when the load was requested) holds the first ID it takes after that from wall-clock time. An ID taken in
the menu and destroyed by the load is built (a no-op) at the first join it is not busy at (see 3 Dec). The order of
the builds inside a join follows X4's loop; events posted at the same time keep that order.

Stop reason 186: a site or stub no longer ours, a changed pin, a join timeout (a build that does not end, left open),
a build sleeping on the busy sets inside a join (`build_busy`), a full join list, the cache's shutdown while the gate
runs (`shutdown`: the thread is let go). The stop opens the builds before the sites go back; a take or build waiting
in our code then runs as natively.

## 2026-11-04: hot join (section 54)
The saver's package carries the receipt, its build count and every build term the receipt folded (sorted, each once).
A joiner's load builds the helpers the session built long before (the session's sixteen at ticks 1..3 and 366, the
joiner's twelve of them at 634), so its receipt started from the FNV basis and folded them. With the session's receipt
adopted and those builds left out once each up to the catch-up bound, it reads as the session's; a later build folds
on both.

## 2026-11-27: 'async'
A busy wharf made 228 builds inside ticks by tick 4,729 (80 s; single rebuilds of the wharf 0.4 to 2.3 s, its generate
13.3 s) while the session ran at about 6 ticks a second. 'async' is 'sync' with the work off the tick.

What a build reads (9.00). The generate and the rebuild look the object up by its ID (a counted handle), read its
bounds (two component vfuncs) and the static nav config, and then gather, under the view-cache readers' read lock: the
object's components, each one's transform to the root, its template geometry and every model part with collision
geometry, at its static transform or, for an animated component, its current animated one (dock-bay fences, doors),
copied by value into two vectors (0x90 and 0x70 bytes an entry). That is all the simulation state a build reads. After
it come the collision meshes through the AssetManager, one Recast tile per (x, z) from the gathered vector, and
Detour's navmesh, query and crowd: private memory. The generate's record (its time `+0x18` the TLS time) goes to the
publish (into the map if the ID is still wanted; NavHelperGeneratedEvent). The rebuild finds the published record
before the gather, builds the tiles under its request's box and swaps each into the live navmesh as it goes, under the
record's lock `+0x20`, then posts NavHelperRegeneratedEvent. The loop builds the four sets dry, then one rebuild from
the list, and so on. The list is a list: every DockingBayFenceStateListener change asks for a whole-station rebuild
with the fence's box.

So in 'async':
- Take: as in 'sync', only inside a join, in X4's loop order, a busy ID deferred.
- Snapshot: the lookup and the gather run inside the take's join T; the join waits until the gather returned.
- Background: the rest runs on the cache's thread while the next ticks run; nothing it does is seen by the simulation.
- Release at the join R = T + K: the generate's publish (the record's `+0x18` and the TLS time are R's game time), the
  rebuild's tile swaps (each tile the build made is taken at its tile call and handed back as none, so the rebuild
  swaps nothing; they are swapped at R, in X4's order, into the record the map holds then, under its lock) and its
  event (R's time). The build returns only at R, so the loop's erase and its next take are inside R too. Join R waits
  only while a client's build is not done (a stall, counted).
- K from the snapshot only: est = base + geom x parts + tile x tiles (the generate's grid, the rebuild's boxes);
  K = ceil(est x safety / tick), clamped to [kmin, kmax]; 0 means built inside its join, as in 'sync'. The model is
  `native_gate_nav_mesh_model`; its hash is in the receipt `NMESH_A1:<model>:<builds>:<hash>`, so clients on another
  model or mode part at once.
- Coalesce: when a rebuild is taken, every later list entry of the same ID merges into it (the box the union, the
  entries unlinked and freed as X4's unregister does). Inside the union only the tiles near one of the merged boxes
  are built, so a merge never builds more than the boxes asked for.
- Window: at a hot join's T (every session client at the save; the joiner from its package) a build in flight is
  released at T, and builds taken from T to T + 10 are built inside their join, so the save holds nothing in flight
  and the joiner's catch-up is as in 'sync'.
- Escapes: a build waiting for its R holds X4's build lock, which the cache clear of a world reset takes. The wait
  lets go when the reset's flag is up (appStateFlags & 8, set first by the world reset; stage `reset`), when the
  builds are open for good (a stop), when the module failed, or when the cache shuts down.

The release model's terms: base + geom x parts + tile x tiles + pair x tiles x parts, since a tile is rasterised
against the object's parts and a dense station costs more a tile (the busy wharf's generate 44 ms a tile with 482
parts, a smaller station's 2.3 ms with 92). Built in, fitted to 136 builds of those two stations: 150 ms + 1 ms a tile
+ 70 us a tile and part, at 150%. 7 of 136 releases waited (at most 0.1 s, 0.5 s together); a mesh came late by
0.18 s at the median, 0.28 s at p90 and 13 s at most (the wharf's 703-part rebuild). The first fit (100 ms + 70 ms a
tile, the wharf only) put the smaller station's first helper 28 s after its 0.6 s build, after its player had docked.

The probe arms a second time after the UI reload; the same model is accepted then.

Rows (every mode): `take=`, `release=`, `gather_us=` (inside the join in 'async'), `prep_us=` (the meshes), `us=` (the
work), `wait_us=` (ready to R), `stall_us=` (join R waited), `tiles=`/`kept=`/`skipped=`, `geoms=`, `est_us=`, `k=`,
`merged=`, `snap=`. The snap hash covers what the gather copied, without process addresses, so it is equal on every
client unless an animated part's transform differs. It hashes only the lanes the gather writes as floats: each
vector's w and a few words of each entry are stack bytes or a per-process value (one word was 0x2a4 on one client and
0x29c on the other, where everything else of 5,096 entries of 48 builds was equal).

## 2026-11-27: simulation poses in the gather; the watch
A two-client run split at tick 8,641 in the digest's navmesh part, everything else equal. Client 1 alone rebuilt a
frigate's interior nav mesh (taken at 8,631), and the rebuild taken at 8,447 on both had gathered the same 36 parts
with another `snap=` on each client. The gather reads the client's published view caches (the banks `object+0xe0 +
i*0x80`, i the view-cache index or, on the MoveWorker, its own): the components through their cached children (bank
`+0xf0`/`+0xf8`), each one's transform to the object composed from the cached poses, and an animated component's
parts at their published poses (the bank's part array `+0x110` if this client published one, else the part's own
`+0xf0`). The banks are what a client's cache build (from its cameras' cache specifications) and its display layers
wrote, so the input of a build was per client.

With `native_gate_nav_mesh_pose` 'sim' (the default with 'async'):
- Where: the gather of a build taken inside a join runs on the join's thread (the gate's, MoveWorker parked); the
  cache's thread hands it over and waits (`gathers=`). Nothing else runs then, and what it samples (an animated part's
  sequence going on, the listeners it serves) happens at that join on every client.
- Links: X4's GetTransformRelativeTo at the join's game time instead: the live parent chain from each link's own
  transform (the composition body_pose's 'sim' takes), not the cached poses.
- Parts: GetNodeTransform at the join's game time (the call the part's physics shape makes): the part's animation
  sampled at that time in the component's frame, its rows (translation first) put in the published layout
  (translation last) the gather reads.
- Children: the gather still walks the cached children. In that run the cached lists were the same on both clients for
  every owner, but the live child containers were not (one child more on one client for the frigate and the Xenon
  ships: a client's own objects), so the cached list stays what the gather walks.
The 'pose' bit joins the model's hash (NMESH_A1), so clients on another rule part at once.

The request one client made alone came from the frigate's docking bay fence listener, served on one client inside a
cache build; the animation clock module closed that (see its history). The differing content was one part's pose from
each client's published bank. The watch (`native_gate_nav_mesh_watch`, diagnostic) named all three differences: a
NAV_MESH_REQ_ROW per rebuild request (an entry hook on the request: tick, thread, scope, the nav owner's key, the box,
the calling site and, for the listener sites, the listener's class and component; X4's frames) and a NAV_MESH_GEOM_ROW
per gathered geometry (the build's take and key, the geometry's owner component through a hook of the per-component
bounds call, its kind, name and transform hash, and for an animated part where its stock pose came from and how far
the simulation's pose is from it). The live children are read from a component's two child containers, the walk X4's
attention pass makes.

## 2026-11-29: the 'agreed' release
`native_gate_nav_mesh_release` 'agreed' (protocol 3 wire): R is not T + K but the first admission at which every
playing slot has reported the build done, as the nav octrees' 'agreed' mode shows an octree. It replaces stalls: in a
two-PC flight test 11 builds of 390 to 890 ms against K = 8 to 10 ticks made the join wait 68 to 350 ms each, on both
clients. The meshes' asset loads (`prep_us`) are most of the work, and the model has no term for them, nor for a
slower PC. In flight there is one build (X4's build lock), named by its take T. Takes are inside joins, so T is the
same on every client, and a later build has a later T.
- Report: while a build waits for agreement, a client whose build of T arrived at its release wait sends T in its
  'navmesh' input section (4 bytes, cumulative: a dropped tick loses nothing).
- Agree: on admission of tick A (every client, the identical blobs, each slot's latest report kept) the build of T is
  released at A when every slot covers T or does not play at those blobs' proposal tick (the same silent slots as the
  nav octrees). The join of A releases it; a playing client's build is done by then, so no join waits for it. A silent
  client's build may be late: its join waits (a stall).
- Cap: a build not agreed by T + max(K, 900) (36,000 since 26 Dec, below) is released there (the model's rule then: the join waits for a late
  build), so a build no other client takes, or a report lost for good, never holds the meshes back longer than that.
The hot join's window releases a waiting build at T as before; a joiner starts with no report and no build waiting.
The section's receipt is the constant NMA_1: the agreement only moves R, and the NMESH_A1 receipt folds each join's
builds, so clients that released at another join part at once. The 'agreed' bit joins the model's hash.

The test knob `native_gate_nav_mesh_slow_ms` with `_slot` makes one client's background builds wait longer before
their release wait, as a slow PC's would (a hot join arriving while a build is in flight; 'agreed' with one late
client). Only wall clock changes.

## 2026-12-02: both X4 builds
Addresses and compared code map through the build table.

## 2026-12-03: builds of objects X4 no longer has
A client that loads the session save while its cache thread still holds IDs of the start menu's scene (asked for
there, the objects torn down by the load) builds them at its first joins as no-ops: X4's build finds no object by that
ID. Another client, whose thread had come round before the load, has none. Folded, they parted the receipt from tick 1
for the whole session while the world, the runtime IDs and the census stayed equal (client 2 built seven such IDs at
ticks 0 and 9, client 1 none; all 168 keyed builds equal). So at the join that closes a build, an ID with no object in
X4's component map (the lookup X4's own build makes) is counted (`gone=`) and left out of the fold and of the hot
join's terms. A build of an object that exists, keyed or not, folds as before: the world is the same on every client
at a join, so whether its object exists is too.

## 2026-12-04: a call whose displacement crosses a 16-byte block
Two call sites have a displacement that crosses a 16-byte block (in 9.00 the thread's call of the generate and the
gather's link). One aligned 16-byte compare-and-swap cannot change it, and two in turn leave a torn displacement that
X4's builder can call through: in a three-client test run, at the gate's stop, the thread faulted executing the
generate's address plus 0x10000000 (the low three bytes X4's again, the high byte still the stub's). Such a site is
now rewritten the way code is patched under running threads: a jump to itself over the call's first two bytes (a
thread arriving waits there), every processor of the process serialized, the far block's bytes, serialized again, then
the call with its new near bytes. A thread that read the old call before the jump has its whole old call; one after it
waits. The stub page stays executable while it is written, since sites may already point at it.

## 2026-12-24: a joiner's floor plans and the scripts
When a helper is done, its interior tells the scripts so (NPCSlotsValidatedEvent, to the interior and to its station
or ship: two calls in NavContext's answer to NavHelperGeneratedEvent, two in that of a station's walkable module).
X4's own script then puts people on a new floor. A joiner builds every floor again in its catch-up, floors the session
built long ago, and the event made three or four people of a visiting ship's crew two steps after the save at the
joiner alone (two games with a late join parted there). Now a plan that is among the session's terms and was built by
the catch-up sends no such event: it is freed the way X4 frees one it cannot post, and counted (`slots_quiet=`; 0 on
the host). The interior's own update after the two calls runs as before. The event goes out for a rebuilt plan (its
flag at +0x20; the session sends that one too), for a plan the session did not have, for an interior without a
portable key, when the same plan is asked for once more inside the window, and after the window. Not covered: a plan
the session itself finished in the save's own step, whose event the session still sends one step later.

## 2026-12-27: agreed where sectors are loaded by need
With sector loading on, each PC asks for the plans of what is near its own player, so 'agreed' was off there: a plan only
one PC makes would have waited for its cap. Released at T + K instead, a plan held the step of T + K up until the slowest
PC had it, and most of a first build is loading the meshes, which K has no term for. Measured in games of kits 0514 to
0516: single steps stood 0.1 to 1.1 seconds in most of them, one 3.0 and one 11.4.

- 'apart' (`NMESH_APART`, chosen by the probe when `native_gate_nav_mesh_release` is 'agreed' and sector loading is on): a
  report is the last step whose plans this client is through with: the last join's, or the step before the take of a plan
  that is not built yet. It goes out in every step (4 bytes), also from a client that has nothing.
- A plan taken at T is released at the first admission at which every playing slot is through with T, in one step on every
  client that has it, and on one that has it alone some eight to thirteen steps behind its take, once it is built.
- A plan of a sector this client alone works out is left out of the report and released when it is built, as before. One
  of a sector between its hand-over and its opening is agreed on like those of everybody's.
- Still a stall: a client's own plan in hand when one of everybody's is asked for (`owned=N:M`, M), and a build longer than
  the cap of 900 steps. The first of them went a kit later, see below.
- Green: `stalls=0`, `release_mode=apart`, `agreed=` above 0, `capped=0`.

## No step waits for a client's own plan ('apart')

In kit 0519 three games stood 6 to 13 seconds in one step: docks19-walk in 902 on both PCs, docks19-own1 in 2,061 and
docks19-start1 in 2,072 on one. A client had a station's plan in hand (338 tiles, 14 to 16 seconds to build) as its own, and
the station's sector opened. Seven games stood 0.1 to 1.2 seconds as the players met, for the plan of a player's own ship.

- A plan in hand as a client's own is agreed on from the step on in which its sector is handed over, or opens without that:
  all clients that have one in hand then release it at one admission (`plans_handed=`).
- The 4 bytes of the report have the highest bit set while the cache's thread has a plan in hand. Everybody's plans are set
  aside on every client in the step they are asked for, and go back into X4's sets at the first admission at which no playing
  slot has one in hand; from then on they follow each other as before, and nobody begins one of its own before the last is
  out (`turns=runs:steps:longest:capped`). While no sector has an owner nothing waits.
- A plan a client took as its own does not hold a run, though its sector has opened since: the others have it not in hand.
- X4's rebuilds take the same turns: a node leaves X4's list and comes back to its end.
- The cost: the first plan of such a run comes the steps later that a word takes to all clients.
- Still a stall: a plan the other clients had before, in a sector that opens before it is built here (`owned=N:M`, M).
- Green: `stalls=0`, `turns=` with runs and `capped` 0, the same on every client; `aside_full=0`.

## 2026-12-28: where the PCs have other plans of a sector two players meet in

MEASURED (kit 0521, near21-fly-shot, both logs): at the look at step 2,060 76 plans were under way on one PC and 88 on the
other. A plan takes some six steps, and one row was some twelve plans ahead of the other for good. The sector waited 178
steps, until its patience was over (kit 0520: 423), opened with 40 and more plans to come, and those came in other steps on
each PC until step 3,600. X4's scripts put people on a floor when its plan comes, so the people parted from step 3,200 on.

The PCs told each other of 64 bits what they had. With 76 plans nearly every bit was set, and only one plan was found that
the other PC did not have.

- From the step in which every PC knows that the plans are not the same, none of the handed-over sectors goes on
  (`nmesh_handed_rests`), and each PC tells its whole row: for each interior a number of its key, the set it waits in and how
  many rebuilds of it wait (`nmesh_row_of`, `perf/sector_owner/plans.rs`).
- What not every PC has so hurries: it goes at once, before this PC's own, and is let out as it is built.
- The sector opens when nobody has one of those left. All that is left is the same on every PC, and goes on as everybody's.
- Counters: `sown_fp_rows`, `sown_fp_common` (alike), `sown_fp_odd` (each PC's own), `sown_fp_unsent`, `sown_fp_stale` (0).
- FORECAST: some 60 steps instead of 178. Not covered: X4 asks again for a plan that hurries on one PC and was made on the
  other already.

## 2026-12-26: an object that ends while its mesh is made
A players' game on 0.29.4 (new game, two Windows PCs) went out of sync at step 3,753 with the navmesh part of the digest
alone: all 33 builds of both PCs were alike (step, object, take, tiles, geometry, input), and motion, runtime IDs and world
stayed alike to the last common step. A dock area had ended between its build's take (3,733) and its release (3,752). The
fold asked X4's component map at the release whether the object exists (3 Dec, above); a dead object leaves that map when
the last thing that holds it lets go, on one PC sooner than on another. One PC counted the build as `gone=` and left it out.
So the object's key, its class and whether it is in the map are now asked at the take, inside that join: there the object is
alive on every client, or X4's build finds none on every client. The created identities had the same fault: a dead object's
key goes with it. `ended=` counts builds whose object this PC's map had let go by the release (they fold); it may differ
between the PCs.

## 2026-12-26: a mesh that takes minutes on one PC
In a players' game one mesh took 192.9 s on one PC, by the look of the other files of that minute because of its disk (usual:
under a second). At T + 900 every client released it, the slow one stood in its join for 148 s, and the relay dropped that
player after 120 s, 28 s before the mesh was done. The cap is 36,000 steps now (eight minutes at 75 steps a second): the game
goes on without that mesh, on every client alike, and it comes at the step the last client is done. X4's cache makes one mesh
at a time, so the meshes asked for behind it wait as well. The status row shows it while it lasts (`waiting=` the take) and
afterwards (`agreed=` count, sum and longest wait in steps; `stalls=` and `capped=` stay 0). A hot join still releases a mesh
in the making at its save, and there a slow client stands as before.
