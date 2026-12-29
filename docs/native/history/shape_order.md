# Shape order: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/physics/shape_order.h`
(parts in `shape_order/`). Newest last.

## 29 Oct: one SubShapeID apart

A physics trace (native_gate_physics_trace) of diverging battle runs put the first difference in the first step
after a fixture spawn. BodyIDs, flags, inputs and every contact's bodies, manifold and settings agreed; only the
SubShapeID on one destroyer's hull differed (child 0 of its compound on one client, child 8 on the other), and with it
Jolt's contact sort key, so the two colliding destroyers were solved in another order. Passing runs agreed.

Child shapes of a part whose collision file is not loaded when the body is built start as stand-ins and wait in the
system's request maps (`+0x6c0` / `+0x700`, keyed by file). The loader thread appends each finished file to a ready
list (`+0x740` / `+0x1750`); the next Scene::Step pre-pass `0xbdc80` hands every request of a ready file to `0xc7e30`
-> `0xc7f30`, which removes the stand-in (RemoveShape `0x140ce60` at `0xc8044`) and appends the real child (AddShape
`0x140cb10` at `0xc8290`, always at the end), then calls NotifyShapeChanged. A part whose file is already cached is
built in place. So whether the load finished before the ship was built decided the child index, and the loader
thread's timing differs between processes.

Fix ('place'): on the MoveWorker after arming the two calls go through stubs; the removal's index is kept and the
appended child moved back to it (the sub-shapes in between shift up by one 0x28-byte entry, references moved as they
are) and CalculateSubShapeBounds `0x140c5c0` recomputes the bounds from that index, so the child order is the build
order whether or not the file was cached. The mode is 'place' (also `true`).

## 29 Oct: 'wait'

'wait' also closes the window in which a stand-in is still in place on one client only: 60 children were replaced a
tick apart on two clients (their files finished a frame apart). The files finish on XLib::AssetLoadThread:
CollisionShapeFile / CollisionMeshFile slot 1 (`0xc85f0`, `0xc8a30`) -> `0xb2380` / `0xb25f0` -> `0xbdac0` / `0xbdba0`,
which under system `+0x698` append the file to the ready list when the request map (root `+8`, count `+0x28`) holds
requests for it; the pre-pass erases a file's requests when it applies them. Scene::Step's call of the pre-pass
(`0xba65d`) goes through the gate: after the original pass it repeats the pass until both request maps of the step's
system are empty, so every request made before a step is applied in that step on every client (a cached file's
child is in place from the build; the stand-in's request carries the build-time pose). A file that never finishes
stops the gate after 5 s (`SORDER_WAIT_MS`, stop 135).

## 29 Oct: 'sync'

'sync' also takes the stand-ins away in admitted frames: children were appended without a stand-in (118 appends a
tick apart) whose index was the order their files finished, and a cached file depends on the cache's own collection
(Scene::Step collects unreferenced files under TryEnterCriticalSection). The shape builder `0xc0240` asks the file cache
(`*0x6cf1518`: lock at `+0`, shape files `+0x30`, mesh files `+0x70`, keyed by the asset key's 24-bit index and byte 4)
through `0xb1d40` (call `0xc0dca`, key at desc `+0x28`) or `0xb2060` (`0xc0dc3`, desc `+0x20`); a miss asks
AssetManager::GetAssetIntern `0x14bab90` (manager `*0x391bd78`, key, 0, 1) to load it and leaves a request. A null key
(`0x2f529d8` / `dc`) makes the original use the key at desc `+0x30` and load it through `0xf522d0`; a no-load key
(`0x31beb00` / `04`) loads nothing.

GetAssetIntern(.., 0, 1) never loads during play: with the manager's loading flag (`+0x104660`) clear it queues the
file (`0x14bb1d0`, flags |0x40, the asset's own priority queue, skipped if already queued) and returns NULL. The first
'sync' run showed every one of 576 misses returning NULL, so nothing waited and the children were still appended late.
The gate now uses the engine's own synchronous load (GetAssetIntern's r8b=1 branch, `0x14bad57..0x14bad9d`) with a
bounded wait: under its lock `0x6b60ec0` it queues the key with flags 0x21 (0x20: queue 3, which the loader `0x14dc750`
takes first, never skipped as already queued) and waits on the loader's semaphore `*0x6b60ee8`
(CreateSemaphoreW(0, 0, 1) at `0x933c0`), released after each 0x20 file (`0x14dc8c5`). The file is then in the cache
(`0xc85f0` inserts it before the asset is published) and the original builds the child in place. A key outside the
manager's table (type byte 1..15, index below `0x297b7e0`[type], as GetAssetIntern checks), or an asset already
resident, is not queued; a load that ends without the file in the cache counts as unloaded. No-load keys pass. A wait
past 5 s stops the gate (the semaphore's late release then wakes the next native synchronous load early).

## 29 Oct: mass of the final shape

A body keeps the mass properties of the shape it was built with. The apply's NotifyShapeChanged (`0x14061e0` at
`0xc7efe`) asks for new mass properties only for feedback bodies (record `+0x39` and `+0x3a` both 0); the second
(layer-3, dynamic) bodies of three frigates whose children were stand-ins on one client parted with the same final
children but a different inverse mass and inertia. The call goes through the gate, which always asks for them: the
body creation's CalculateMassAndInertia (multiplier 1.0) of the final shape, which is what a body built without
stand-ins has; NotifyShapeChanged itself skips a body without motion properties.

The in-place move and the mass request also run in the boot frames after arming (MoveWorker only): one client kept,
from tick 2, a rounding-level different inverse inertia (`39704e01` against `39704e20`) on the second body of two
saved fixtures while body 0 agreed (the sum over children in another order). Waiting stays in admitted frames. Without this module the race stays live,
at about 2 in 100 client boots, also with no diagnostics on; in one boot five values on later fixtures moved further
from the usual one as the files finished while the fixtures were built (the same on body 0 would part the
simulation: contacts sort by sub-shape ID).

## 25 Nov: boot frames

Synchronous loads also in the snapshot's boot frames after X4's own loading. While the asset manager's loading flag is
set, GetAssetIntern loads a file synchronously itself; from LeaveLoadingMode to the first admitted frame (boot event
pass 2, the first UniverseFrameUpdate, attention changes) it queues the file and returns NULL, so a part built then is
a stand-in or a pending append, put in place when the loader thread happens to finish its file (removals 298 or 299
and appends 1,737 or 2,121 on the two clients of one boot). At tick 1 six bodies
next to player 1 (a station's build module and storages, two L container ships) had their compound children in
another order on each client (the step's shape digest apart); a collision of those bodies would be solved in another
order on each client, since contacts sort by sub-shape ID. So in boot phase 2 with the loading flag clear the builder's lookups load as in admitted
frames (boot_loads=; with the flag set X4 loads synchronously itself: boot_native=); boots then had no removals and no
appends on either client.

## 25 Nov: every body's pose at the first step

Scene::Step's post-step write-back `0xbfb00` (each body, call at `0xbb03d`) syncs a static body (record `+0x39` set) to
its owner's transform (GetTransformRelativeTo at the thread's time, then SetPositionAndRotation `0x14066f0`) only when
the scene's flag `+0x4b` is set; the loop clears it (`0xbb04f`). The scene anchor routine `0xbd410` sets it (`0xbda10`)
after a re-anchor, and the load anchors the scenes in its own frames, so whether a static body loaded off its owner
was put right at tick 1 depended on whether a boot step had already used the flag on that client. A station's build
module had such a body, a sensor loaded 67.8 km off; continued sessions parted from it. So the pre-pass of each scene's
first admitted step sets the flag (the engine's own full sync, the one every re-anchor asks for), on every client at
the session's first tick (a hot joiner's first tick is not its present clients', so not there). Counted
`scene_syncs=`; at most 16 scenes (`SORDER_SCENES`).

## 5 Dec: keep

Arrivals in a sector at high attention made thousands of synchronous loads (4,913 loads, 5.7 s in total, steps of 150
to 372 ms).
The cache holds one reference on each file object (node `+0x28`, intrusive count at `+8`; the builder takes one per
built part, `0xc0e17`); the collector `0xb2b90`, called by every Scene::Step after its pre-pass (`0xba67a` / `0xba683`,
under TryEnterCriticalSection) and when a scene goes (`0xba297` / `0xba2a0`), erases each node whose file's count is 1
(`0xb2bd0..0xb2bde`) and drops that reference. With keep the gate takes one more reference, under the cache's lock, on
every file the builder asked for in a synchronous frame, once per file: the collector never erases it, so a file loads
once a session. The two builder calls are the cache's only lookups, and in 'sync' a build's result does not depend on
whether the file was cached, so keeping is a client's own choice (native_gate_shape_keep_slot: the mixed proof). The
references are never given back (the process ends with the session).

The set of files asked for holds one entry per file: the cache map in bit 32 of the entry, index and type as the
cache compares them in the low 32 bits, bit 40 set so no entry is 0; each with flags (1 asked for, 2 held). It is
the MoveWorker's alone. Counters (every 'sync'): `files=` distinct files asked for, `first_loads=` loads of a file
not asked for before, `repeat_loads=` loads of one asked for before (what keep saves), `held=` references held,
`held_full=` files past the table (not held).

Keep relies on three code facts it checks when it is turned on and every tick (`keep_layout`): the collector's test
of the file's count at `0xb2bd0` (node `+0x28`, count `+8` compared with 1), the shape lookup's hit reading the
node's file at `0xb1e22`, and the builder's reference `lock xadd [rdi+8], eax` with eax = 1 at `0xc0e17`.

## 8 Dec: the step watch's look

A 55 s step was 204 synchronous loads here, about 270 ms each, while the process read about 8 GB. The step watch now asks this module for the asset
loader's state during a hang: the depth of the loader's four queues, this module's synchronous loads since the last
look, the key it waits for, and the asset manager's count per type (16 uint32 at `0x6b60ef0`, raised by the item
load `0x14ba980` when it publishes an asset) since the last look. The row's keys: `queues=` the depth of queues
0/1/2/3 (only with the 'sync' pins in place, the queue `0x14bb1d0` and the loader's loop among them; '-'
otherwise), `sync_loads=+` and `sync_load_ms=+`, `waiting=` type:index ('-' none), `assets=` the types that changed
('-' none). Queue i's record is the 0x28-byte record number i * 0x199b + 0x1b38 of the manager; its count is at
`+0x10`.

## 25 Dec: a file X4 cannot read

A player's game ended by reason 135, `load_timeout`: a ship of a mod broke up, X4 could not read the collision file of
its wreck, and the step waited 5 s for it and stopped, on every PC. X4 takes a request away only for a file it could
read (the pre-pass goes through the ready lists), so the request of a broken file stays for as long as the scene
lives, and every later step, and the first step after a Resync, would wait for it again.

A request alone is no reason to wait now. The step waits while the loader has a requested file still before it: the
file's entry (`manager` table, 0x58 bytes each) carries the mark 0x40 at `+0x20`, which the load queue sets and the
item load `0x14ba980` takes away at its end, after a good file went into the cache and on the ready lists, and also
when the file could not be opened or read. The marks are read before a pass, so that pass applies all that was
finished by then; what is asked for after it X4 could not read. The file's bytes decide that, not the time, so it is
the same on every PC. The part stays as X4 leaves it: its stand-in box, or nothing. Row: `given_up=` the most such
files one pass left, `given_up_file=` one of them (type:index as in `waiting=`); X4's own line beside it has the name.

A file the loader really needs longer for than 30 s (5 s before) no longer ends the game either: `late=` and
`late_file=`, the step watch's `waiting=` names it meanwhile, and no step waits again before the loader is through
with it. Such a PC may part from the others; the compare of the worlds finds that.

## 28 Dec: a late join's admission

MEASURED, two games of three players with two sectors apart, the third joining the fast way (third-three-0296m17t2 T
2,371, third-swap-0296m17t2 T 2,260): at T the joiner's shapes had 5,700 parts fewer than the host's (10,874 against
16,574 in 692 against 716 shapes), all in the other player's sector, and step T+1 appended 5,759 (1,590 in the second
game); in every join without another sector 0. The parts stood in another order from then on. The admission lets X4 make
the bodies of the other sectors, and it runs on X4's main thread while the MoveWorker stands; 'sync' and 'place' acted on
the MoveWorker alone, so X4 left every part out whose file nobody had asked for yet and its own thread brought them a
step late. Now a making of the admission (`join_ids_admit_load`, set around each of our calls into X4 there) counts as
the simulation's thread (`step_makes_here`, runtime_ids/c_shared.h), here and in anim_load. In the SHAPE_ORDER row of
T+1 `loads=` is then above `boot_loads=` and `appends=0`. No game yet.

## The stop and the pins

Stop reason 135 (`SORDER_STOP_REASON`): a site no longer ours, a pin change, an append for another compound than
the removal's (`compound_mismatch`), a removal without its append (`removal_unpaired`), a wait timeout
(`sync_timeout`; `load_timeout` until 25 Dec), keep's layout changed, or a fault. Pins: the apply `0xc7f30` and its caller
`0xc7e30`, AddShape, RemoveShape, CalculateSubShapeBounds and NotifyShapeChanged; with 'wait' also the pre-pass,
both ready-list producers, the pre-pass call block and the write-back's flag block; with 'sync' also both cache
lookups, their call block, GetAssetIntern, the load queue and the loader's loop. A pin's hash is taken with every
patched call inside it set back to its original target, so a patched block still matches. Status: the
SHAPE_ORDER row per tick, a SHAPE_ORDER_ROW per moved child.
