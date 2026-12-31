# Region camera: history

What was found, and why the code is the way it is. Module: `src/native/engine/determinism/attention/region_camera.h`
and its parts in `region_camera/` (before the move `lockstep_region_camera.h`). Newest last. Addresses are X4 9.00
RVAs.

## 2026-10-29: the mechanism: a stand-in camera at the first view point

X4 builds several parts of the simulation around the active camera: the cutscene manager's camera (global `0x3d19900`,
`+0xb0`), else the player camera (g_Universe `0x3d198f8` `+0x3d0`). Each PC's camera is its own, so each PC built a
different world.

A private page near the image holds pointer slots: a stand-in cutscene manager (`+0xb0` the stand-in camera) and a
shadow universe (`+0x230` the view point, `+0x3d0` the stand-in camera). The listed `mov r64,[rip+d32]` loads of
`0x3d19900` read the manager slot, the listed loads of g_Universe (used only for `+0x230` and `+0x3d0` there) read the
universe slot. Some `e8` calls go through stubs on an executable page to replacements that answer for the stand-in and
otherwise call the original. The other callers of those functions stay native.

The stand-in camera: both view banks (`0x2b0` bytes each from the camera's start) parented to the view point with one
cached identity entry (entries of `0x50` bytes inline at bank `+0x40`, capacity at bank `+0x2c0`, count at bank
`+0x2d0`; the bank's parent at `+0x30`), anchor `+0x770` and `+0x778` the view point, mode `+0x868` = 1
(anchor-relative), identity local PosRot (`+0x590` translation, `+0x5a0` rows). Every reader sees a camera at the view
point's origin. Two stand-ins alternate; the pointers are swapped in slot 6 of every admitted frame while the synced
passes are parked and the simulation is not running. Without a view point the manager's camera is NULL, the shadow
universe holds the live player object and camera, and the replacements call the originals (counted, `native_frames=`).

Arming runs before the first admitted frame and needs a pass join (the synced mass traffic or region pass). It checks
the pins (SHA-256, with our own displacements read as the originals) and allocates the pages. The sites are written at
the gate tick after the first frame, right after the synced passes are joined: the MoveWorker is parked in its
frame-start wait and no armed group's pass runs, so nothing executes the patched code. Each displacement is written by
compare-and-swap of every aligned 16-byte block it touches (several straddle two). The pass kicked by the last loading
frame is not joined before the first admitted frame (it was busy at the first frame), so a running pass makes the
install wait for a later gate tick, at most 600 ticks, then stop. Every gate tick re-checks sites, slots and pins (stop
reason 165). The stop withdraws the stand-in at once and restores the sites if no pass runs. Pages are never freed.

## 2026-10-29: region: the region pass

U::Regions::RegionManager::Run `0xef30b0` -> `0xeea8a0` generates region content (asteroid fields and the temp zones
holding them) around the active camera: the parent of its view bank (camera `+0x30 + i*0x2b0`), that parent's
class-0x58 ancestor (`0xcd350`), its region holder (`0x490040`) and the camera position from the bank's cached
transforms (`0x9fcc10` -> `0x979ef0`). Before: only the client whose camera was moved drew region RNG (34 draws at tick
4) and created three temp zones. With the group the region draws and centres were equal on both clients.

## 2026-10-29: fields: Region::Move's field slot 10

U::Region::Move `0x767410` (simulation thread) calls slot 10 of every field of an active region. The base
Field::vfunc10 `0xedc540` removes field objects (asteroids, debris) farther than the field's radius from the camera, in
the camera's zone (`0x9fc950`), at Camera::GetOffset `0x97a300` (anchor `+0x770`, `+0x778`, mode `+0x868`, local PosRot
`+0x590..+0x5cf`). EffectField::vfunc10 `0xee07c0` and VolumetricCloudField::vfunc10 `0xee2740` spawn effects
(U::EffectObject components) when the local player object g_Universe `+0x230` is near them. Before: client 1 alone
connected 15..32 unmapped EffectObjects per effect tick from tick 15 (attention level 9). The player object's position
follows the camera with the view points' 'ship' source.

## 2026-10-29: traffic: mass traffic near the camera

`0x83ef20` (from Zone::Move `0x834950`, MassTrafficUpdateTask::Run `0x8c06d0`, Zone::vfunc693 via `0x82f1e0`) tests a
component against the active camera (bank parent, `0x3e35d0`, the camera's cluster `0x9fcad0`, `0x3e2ca0` -> GetOffset).
`0x8ab1e0` (MassTraffic thread, from `0x831440`) places the camera (`0x9f9eb0`) in the player's zone (g_Universe
`+0x230`). `0x8be450` (Zone::Move) removes a zone's temp components farther from the camera (`0x3e3a60`) unless the
player camera is anchored to them. Before: the mass traffic status still sampled the real camera.

## 2026-10-29: effects: the camera-distance cull at EffectObject creation

Every EffectObject is created by `0xd717a0` (from SpawnEffect `0xd73e00` via `0xd73060`, and from
ActivateEffectEvent::Dispatch via EffectObjectCreator slot 206). A short-lived, non-persistent effect (duration below a
constant) is not created when the active camera is farther from it than the effect's visible distance (`0x9fcb90` ->
GetOffset; counters `0x6adfd28` attempts and `0x6adfd2c` culled). The culled ones never draw their placement RNG, never
get a component ID and never connect. Before: client 1 alone created 9..32 EffectObjects per tick from tick 15 (weapon
fire `0x8185b0` and `0x8132d0`, bullet impacts `0xd519e0`, ActivateEffectEvent). With equal cameras the clients still
parted in the same rows from tick 31, since the camera's local PosRot is rewritten every frame from game and real time.

## 2026-10-29: effect rows (diagnostic)

With the effects group the clients still parted at tick 20: per weapon salvo the same effects were split differently
between immediate creation and an ActivateEffectEvent one tick later. That split is made by `0xd73060` before
`0xd717a0`: an element whose shot time + delay (element `+0x68`) is still ahead of the thread's game time (TLS
`+0x300`) is deferred. The call `0xd74ac6` in SpawnEffect goes through a stub that records one row per element (owner
portable key from the spawn context `+0x38`, delay bits, shot time bits, game time bits, deferred) and calls `0xd73060`
unchanged, so two clients' rows name the input that differs.

## 2026-10-29: highway: the spline parameter

A flight model target (Agent_UpdatePathing `0xe8f250` -> `0xe8c380` -> SetTarget) was a path point (equal on both
clients) expressed in a highway; only its z differed in the last bits on the client whose camera had moved. A
Highway's frame carries its current spline parameter: Highway::GetLocalTransform `0x5f79f0` adds the spline position at
it (`+0x570`, set with the parameter `+0x560` by `0x5f7a50`), and the children's transforms go through the highway's
slot `0x1520`/`0x1530` spline maps, so the conversion's rounding depends on that parameter.

Highway::vfunc674 `0x5f4a40` (Zone::Move of the highway, simulation thread) sets it for a highway in the player
object's sector (g_Universe `+0x230`, load `0x5f4a85`) with attention 5..7, from the spline point closest to the player
camera: Camera::GetOffset `0x97a300` of g_Universe `+0x3d0` (load `0x5f4d30`) relative to the highway at `0x5f4d7a`.
A camera 70 km off moved the parameter on one client. Both loads read the shadow universe.

U::UniverseFrameUpdate (slot 3) sets the parameter of a highway with attention >= 8 that holds the camera anchor's
controllable (`0x9f9da0`: the outermost class-0x75 object with the anchor, through class-0x6f parents) from that
controllable's position (`0x9fe3fd`). Its two calls of `0x9f9da0` (`0x9fe2e0`, `0x9fe337`) go through stubs that answer
the same walk for the view point while the stand-in is set, else call the original. Its other callers, HighwayScene
and the render, stay native.

## 2026-10-29: scenes: physics scenes A and B

XPhys::CreateGlobalScenes `0x83f7d0` always creates physics scenes A and B (and a third); U::UniverseFrameUpdate steps
A and B every frame. A zone's scene is U::Zone::vfunc943 `0x83fe70` (U::Highway::vfunc943 `0x5f9680` for highways): A
when the player object (g_Universe `+0x230`; slot 1's ship on every client) is in the zone's class-0x58 ancestor, B
when a cutscene camera (`[0x3d19900]+0xb0`, other than the player camera) is there (`0x9fca10` / `0x9fc950` /
`0x9f9eb0`: the active camera's class-0x58 and class-0x6d ancestors, the active camera), else none. Natively B is never
used, so nothing near slot 2's ship had physics on any client. With the group the three cutscene-manager loads of the
two functions read a second stand-in manager whose camera is a stand-in at view point 2 while it is latched, NULL
otherwise, and their five active-camera calls (`0x83ff84`, `0x5f975e`, `0x5f97fa`, `0x5f9809`, `0x5f9923`) answer for
view point 2 or call the original. Scene A follows slot 1, scene B slot 2, on every client. Rendering and the real
cutscene manager stay native, so a presentation camera on one client does not change any scene.

## 2026-10-29: context: camera events at a re-parent

U::Object::SetParent `0x6cdab0` tests whether the re-parented object is the player camera's anchor or one of the
anchor's ancestors (g_Universe `+0x3d0`, `+0x770`, walked up `+0x70`; load `0x6ce5cc`) and if so calls `0x97dff0`
(`0x6ce60d`: camera, old parent, new parent). That posts CameraLeftEvent and CameraEnteredEvent immediately, not
through the schedule, to the old and new parents' ancestors. The handlers re-evaluate attention (Ship slots 366/367
also start and stop the ship's sounds, Zone/Highway `0x83a3d0` also its class-6 children, Sector/Space/Galaxy
`0x6b8540` by tail call, Cluster `0x3ba8b0`). Before: with client 2's camera anchored at slot 2's ship, that ship's
start warp at tick 22 (WarpEvent, re-parented into sector001) posted them on client 2 alone; 12 objects started their
attention timers at tick 22 there and at tick 23 (the next view point latch) on client 1, and the world parted from
tick 22.

With the group the load reads the shadow universe, so the test walks up from view point 1 on every client, and the
call goes through a stub that hands `0x97dff0` the live player camera when the test read a stand-in. `0x97dff0`
compares it with the cutscene manager's cameras and the player camera and puts its `+0x874` into the events. No live
camera: no call (counted). Native camera changes (view switches through `0x97de40`) still post per client;
native_gate_view_triggers = 'block' keeps their attention out.

## 2026-10-29: policy: the view point of the object's sector

The traffic and highway groups answered for view point 1 everywhere, so nothing near slot 2's ship in another sector
got camera-centred mass traffic or highway parameters on any client. With the policy each camera read of those groups
that has its object at hand answers for the view point in the object's sector: view point 2 when the object's
class-0x58 ancestor (Sector; `0x6d` is Zone, `0xf` Cluster, `0x57` any Space) is view point 2's and view point 1's is
another, else view point 1, identically on every client:
- the ten loads of the traffic and highway groups (`0x83ef20` component r12; `0x8ab1e0` traffic object r12 through its
  zone `+0x108`, else `+0x100`; `0x8be450` component rdi; Highway::vfunc674 highway rdi) become `call rel32` + `66 90`
  into a thunk that saves rax..r11, the flags and xmm0..xmm5, calls `rc_pick(object, site)` and returns the chosen
  slot's value in the load's register;
- the camera-cluster call `0x83f2ff` and the active-camera call `0x8ab40a` get the object through their stubs
  (`mov r8, r12` / `mov rcx, r12`).

In one sector both view points answer as view point 1 (one parameter per highway, one camera per traffic test). View
point 2 is the first view point in slot order in another sector than view point 1's, else the second. Asteroid fields
stayed on view point 1: RegionManager keeps a single holder (the camera's sector, `0xeea8a0` -> `0x490040`), a changed
holder unloads the regions (`0xeeb530`), and region content exists only in that holder's sector, so alternating would
unload and regenerate both sectors' fields every tick.

Policy rows (diagnostic) log one row per decision: tick, site (the site table index; `0x100` + call index for the
stub calls), the choice, the object's portable key and runtime ID (a mass traffic object: its zone's) and the thread
(1 MoveWorker, 2 main thread, 3 any other). The picks first parted by 3/3 at tick 93: one client made one extra
`0x8ab1e0` and one extra `0x83ef20` camera test, all for view point 2, and mass traffic's first spawn draws came at
tick 93 on one client and 96 on the other.

## 2026-10-29: view point 2 from the simulation's transforms, and the switch-on

The rows showed only one zone (view point 2's) differing: its traffic object's 0.2 s update (`0x8ab1e0`'s camera step,
last update `+0x248`, which starts at -1.0) ran one mass traffic pass earlier on one client. A zone's traffic is
activated by the pass when `0x83ef20(zone, 1)` finds it within 150 km of the camera (`0x82ed50` work item, `0x8aacb0`
sets `+0x1d0`). That test (`0x83f26f` -> `0x3e35d0`) and the lane camera (`0x8ab419` -> `0x979ef0`) take positions
from the published component view caches (`0x3dde10` / `0x979ef0`: g_ComponentViewCacheIndex off the MoveWorker), the
render's double-buffered copies, not the simulation's transforms. For view point 2's sector, which no client renders,
the cached transform of a moving ship was not the same frame's on both clients. With the policy the two calls go
through stubs: for view point 2 they compute from the simulation's transforms at the pass's game time
(U::Component::GetTransformRelativeTo `0x3db8a0`, TLS `+0x300`; the sync pass runs while the MoveWorker is parked).
The zone test is the zone's minus view point 2's position in their common cluster (only the length is used); the lane
camera is view point 2's transform in the frame zone. View point 1 keeps the original calls.

GetTransformRelativeTo composes each object's local transform (slot `0x1440`) into the matrix it is given, up the
`+0x70` chain to the ancestor, so the matrix must start as the identity PosRot its callers set (translation 0, then the
rows of `0x22c01d0..0x22c01f0`). A position of 3e10 came from an uninitialised stack matrix.

After that the zone test's vectors agreed (about 84 km), yet the traffic object was still switched on at tick 88 on
one client and 90 on the other. Per pass, for a zone within range, `0x82ed50(network, 0)` takes the first inactive
traffic object of the network (`+0x40`, else the list `+0x48`, count `+0x370`) and calls `0x8aacb0`, which builds its
lane network (`0x8ad220`) and sets `+0x1d0` when that succeeds; a failed build that leaves `+0x228` set moves the
object to the end of the list. The build starts from the zone's objects that have cached waypoints (`0x8afaf0`:
ComponentFilterByHasCachedWaypoints -> object slot 670), and a station's waypoints come from its loaded model.
Suspected: those are ready at a wall-clock time (asynchronous asset loading), so the build succeeds one or two passes
apart. Activation rows: site `0x105` the pass's call `0x82ee9e`, `0x106` and `0x107` the traffic update's two
(`0x831a54`, `0x831ab9`), with `+0x1d0` before and after and `+0x228`; site `0x108` the build's object collection
(`0x8ad25d` -> `0x8afaf0`) with the number of objects with cached waypoints.

## 2026-10-29: shape refresh

With three clients (2 and 3 anchored in other sectors) fighters near client 1's camera took collision damage on client
1 alone, motion equal everywhere. The physics trace (scene A: the same 37 bodies) parted on the compound child poses
(tick 2, client 1 alone) and Jolt's shape-changed flag. Each step XPhys::Scene::Step `0xba600` calls Body_UpdateShape
`0xbff80` per body, which calls `0xc2c00(holder = record+0x20, owner, force)`: once the holder's due time (`+0x28`) has
passed, or for the player's own chain, it moves every compound child to its part's current pose (NotifyShapeChanged)
and sets the next due time to now + `0xc2810(holder, owner)`. That interval reads the published view caches: the
player object's and the body's class-0x58 ancestors through the cached parents (another sector: 5 s), and the body's
position relative to the player's class-0x49 ancestor (`0x9fc7b0` -> `0x3dde10`); then
clamp((distance - size) / size, 0.5, 5) - Random::FloatState(TLS `+0x318`, 0.1) with size the compound's bounds
diagonal. Where clients render differently the children move at different steps and the thread RNG draws differ.

With the group the interval call (`0xc2dac`) goes through a stub to the same rule on the simulation: `+0x70` parents,
GetTransformRelativeTo at the thread's game time in the common sector, measured from the nearest view point latched in
the body's sector (no view point: the player object's class-0x49 ancestor), exact square roots. The macro flag
(`0x7ad890`, macro `+0x278`: 0 s) and the bounds (shape slot 3) stay native. Body_UpdateShape's call (`0xbffb7`) goes
through a stub that, at the first call per object after the install, sets the due time to the thread's game time, so
the due times set while loading (per client) give way to one refresh at the same step on every client.

## 2026-10-29: mining, XS detail and the camera probe

Mining: AI mining's region object search `0x7884a0` (from Scripts::FindRegionObjectWithYieldInSectorAction and
`0x7880c0`) returns nothing when the region's class-0xf ancestor is the player object's (found through the player's
cached view-cache parents) and the cutscene camera, else the player camera, is within 50 km (2.5e9 squared) of the
requested position (the camera's bank transform in the caller's frame, `0x979ef0`). So each client's camera picked the
AI miners' asteroids. With the group the block from the player load (`0x78854a`) to the answer is a jump to a thunk
that calls `rc_mining_near(cluster rdi, position r13, frame rsi)` and resumes at `0x788720` in the state of the native
no-reference path (bl the answer, r12d 2, r14d `0x17` also in the frame's `+0x1e8`, `[rsp+0x60]` 0): near when a view
point latched in that cluster is within 50 km, from GetTransformRelativeTo at the thread's game time. A frame outside
the cluster answers not near (counted foreign). Stop reason 166.

XS detail: ShipExtraSmall::vfunc876 `0x7e5310` (slot 876 for XS ships, attention above 8) keeps a body beyond 2 km of
the player when IsExternalViewActive (`0x7e5412` -> `0x9fc0e0`) and the ship is within 2 km of the camera (`0x7e541e`
-> GetCachedDistanceSqToCamera `0x3e40a0`). So XS ships near each client's camera had bodies on that client alone.
With the group the external view answers yes and the distance is the squared distance to the nearest view point
latched in the ship's sector (none: 3e38). Every XS ship within 2 km of a player's ship keeps its body on every client.
Stop reason 167.

Camera probe (diagnostic): pass-through stubs count, by thread (MoveWorker, main, other), the camera reads of the
highway scene's anchor walks (`0x9f9da0` from HighwayScene 674/684, HighwaySceneController and HighwayShipController
6/7, `0x5ec543`, `0x5ef2c0`, `0x5f1110`), HighwayBooster::vfunc779's two camera vectors (`0x5ec3d1` -> `0x3e35d0`,
`0x5ec414` -> `0x3e3d80`) and Zone::vfunc921's camera offset (`0x8408a0` -> GetOffset). Two clients' counts name which
of them run in the simulation and depend on the camera. Stop reason 168.

The XS group in a stock session (the virtual players' per-slot view, pilot_stock_view): the soft target call
(`0x7e5346` -> `0x9fcd70`, the ship moved into rcx by its stub) answers the ship when it is some slot's soft target
(portable IDs; a part of the ship as target does not match), the external view answers whether any slot is in external
view, and the distance is to the nearest such slot's ship in the ship's sector. The player terms (`0x3e1d00`,
`0x55aeb0`) stayed the canonical player's until 24 Dec (below).

## 2026-10-29: the Crystal pass, and Zone::vfunc921 is the HUD's

The mining group also routes the Crystal pass (`0x73f3e0`, from Crystal::vfunc9): for an object of the sector whose
crystal is due it respawns the crystal (`0x9082c0`: kill, reason `0xd`, then Random::U64 picks the replacement from a
list and spawns it at the same spot) only when the object is more than 3 km from the camera (`0x73f6a3` -> `0x3e3a60`,
squared distance against 9e6). Each client's camera decided which crystals respawned, and drew the thread RNG. The
distance is now the squared distance to the nearest view point latched in the object's sector (none: 3e38), so a
crystal respawns only out of every player's sight.

The probe found only Zone::vfunc921 running (MoveWorker, 981 calls on client 1, 6 on clients 2 and 3). It is the
HUD's line-of-sight test (callers UI::ICom::VisibilityData::IsObstructed and Scene::vfunc921; camera offset,
GetTransformRelativeTo and ray queries `0x8401f0` -> `0xbc4d0`, no draw), cached per object for the HUD only:
presentation.

## 2026-10-30: highway rows (diagnostic) and highway speed

A frigate on Patrol (NavigationController) parted between ticks 900 and 1200 while it rode a highway at attention 7;
in other runs from the same start it rode it at attention 5 and stayed equal. The highway scene's traffic was ruled
out (its walks and stub counts were identical). A ship in a highway moves in the highway's frame, whose spline
parameter (`+0x560`; `+0x570` the spline position at it) `0x5f7a50` sets from Highway::vfunc674 (call `0x5f4fee`) and
from UniverseFrameUpdate (`0x9fe3fd`). The census does not cover the player ship's own state (its controller is not a
NavigationController), so a difference of the view point's position would first show in a covered ship moving in such
a frame. With the rows group the three calls go through stubs that call the originals and, for a tick window, record
one row each: tick, site (offset / move / frame), thread class, the highway's portable key and attention, its
parameter before the call, and the GetOffset translation or the new parameter and the spline position it set. Stop
reason 169. All 4075 rows were identical on both clients: the parameter was not the difference.

The ship's motion parted at tick 1154, when it entered the highway at attention 7 and got a
HighwayFlightControlModel (`0xe87cf0` -> vfunc8 `0xeb07a0`): model `+0x80` was 0.00844616 on one client and 0.0294471
on the other, with target, reference and path equal. `+0x80` is an AI ship's tube speed jitter: the ship's runtime
component ID (`+8`) through one PCG step (`id * 0x5851f42d4c957f2d + 0x14057b7ef767814f`, ror 30, low word * 2^-32)
times the tube's aifactor speed (0.05 for local highways), and runtime IDs differ between processes. With the group
the jump at `0xeb0a2c` (the multiplier's load) replaces that ID with the ship's portable key before the same PCG step;
a ship without one (its creation frame) seeds 0, on every client. A model built while loading keeps its native seed
until the ship's next model change. The player branch (`+0x80` = 1) and the acceleration factor stay native.

With `+0x80` keyed the ship still parted at tick 1155 in x and x velocity. The flight step vfunc14 `0xeb0b70` seeds two
more draws from the same ID: the lateral wobble (`0xeb0f19`: FloatState on a local state set to the ID, for period and
phase) and the bump's sign (`0xeb1092`: ID as a double times the bump's start time, one PCG step). The same group
replaces both with the key.

## 2026-10-30: sound_rng

The frame-level draws include eight XSfx stacks: engines (U::Engine::vfunc1025 -> `0x3e7ee0`), attention
(U::Positional::vfunc868), effect creators (`0xd798a8`), speech, Lua::PlaySound. All pass `0x14e8ec0` -> `0x14eed60`
(its only caller), which draws at two calls, both presentation (pitch, sample choice): FloatState on TLS `+0x318` at
`0x14eefdf` and `0x14f2550` (Random::I32 inside) at `0x14eeee5`. Whether a sound starts is the client's: local input,
sound voices, the UI. Keyed ship scopes drew 20 at a time on one client only, at ticks that differed between clients,
the static candidate being PlayerController::vfunc33's manual-flight branch into this path. A draw there moves every
later draw of that scope; one at frame level moves every later consumer of the frame. Both calls go through stubs: the
float call draws from a private word, the choice runs with TLS `+0x318` holding one and puts the caller's back, also
when an exception unwinds. The words are seeded from a call counter, never the simulation's, so a sound consumes no
simulation draw whichever client plays it. It covers what native_gate_ship_sound_rng covers (slot 1143) and the rest.

The same day the shape refresh's draw moved to its own word keyed by the tick and the object's portable key: a draw of
the frame's word made one refresh's jitter every later consumer's in the frame, and each due time depended on what drew
before it in the step. One client's word differed by one draw on 46 of 1800 ticks; this group's draws were 4626 of
13411 frame-level draws.

## 2026-10-30: field_fill: field objects from view point 1

The RegionManager keeps generated content as records by cell (store at manager `+0x60`: entries holding a tree of
field -> list of `0xa0`-byte nodes, the record at node `+0x10`, consumed flag `+0x90`; `+0x8a0` a tree of dirty
fields; `+0x8e0` the cell's zone, `0x785db0` at the cell's centre from `0xee7290`; `+0x8f0` lock), drawn as instances.
They become real objects in the render pass: Zone::vfunc693 `0x8429a0`, per view, zone attention >= 8 -> `0xeeb650`
tests each node of an active field against the view. A node within the field's radius (the table Field::vfunc10
removes by) with the view's camera being g_Universe `+0x3d0` goes into the field's pending tree (`+0x50`, under the
lock `+0x20`, keyed by the cell's zone), and Field::vfunc10 calls slot 21 for the pending ones in the next Region::Move.
So each client's real camera decided which field objects exist. When slot 1 warped to another cluster at tick 150
(client 1's camera followed, client 2's stayed in Argon Prime), client 1 alone made 46 U::Asteroid at tick 156
(`0xedee30` -> `0xedfaf0` -> the factory; region RNG draws 232 against 84, inside Region::Move); then the pool
(`0xedfaf0` keeps removed ones, parent 0) and everything after diverged. Any player near a field does this.

The site's universe load (`0xeec6f0`) reads the shadow universe, whose camera is the stand-in, so the render pass never
inserts. 'view' fills instead at the frame's slot 6 (MoveWorker) from view point 1, the holder of the region content
and the centre Field::vfunc10 removes around, entries in store order: the dirty fields refreshed (`0xee6a80`, which
sets the nodes' ware and yield the AI's search reads; the render pass's call now does nothing, so no client's render
pass does it first), then with the same zone tests (not class `0x33`, attention >= 8) and the cell's zone active, each
field's list in order: a node within the radius is inserted as natively and freed at once (natively it stays flagged
until the client's next render pass, and the AI's search does not look at the flag). The tree walks fields by pointer,
so a field's decision may not depend on another's: a field takes nodes only while its pending tree is empty, one cell
per pass, because Field::vfunc10 walks pending by zone pointer and two cells' nodes would spawn in a per-process order.
The refresh walks its dirty fields by pointer too and `0x78a690` draws the thread word when several resource areas fit,
so that call runs on a word keyed by the node's position. A node outside its cell's box is left to slot 21, which finds
or makes its zone. 'block' only closes the render pass's insert, to tell the two apart in a run. The same day an entry
was found to hold a cell's zone, not a region.

## 2026-10-30: traffic_views

Mass traffic becomes real ships in the render pass. Zone::vfunc693 `0x8429a0` (per view of each rendered zone) calls
`0x82f1e0(network, zone, view)` for a zone with a traffic network (`+0x4f0`); for every traffic object that calls
`0x8aba40(object, view, player view, time)`, which, when the view's camera (`+0x90`) is the player camera (`0x82f224`:
the cutscene manager's `+0xb0`, else `0x82f23c`: g_Universe `+0x3d0`), puts each member within the distance setting
(`0x6cf1538` `+0x5358`) of the view, inside its lane window, into the object's pending tree (`+0x290`, `0x91eec0`).
U::Zone::Move's temp-component update `0x8be450` then makes it a real ship (`0x8bfb40` -> MassTrafficBehavior::vfunc20,
ship, weapons, engines, AI script). So each client's camera decided which mass traffic ships exist: the first
difference was one ship (15 component rows, all through `0x8be450` -> `0x8bfb40`) on the client whose camera followed
slot 1. With the group both loads read the stand-ins: the view's camera is never the stand-in camera, so no view makes
a mass traffic ship real; the rest of the render update (instances, the collision filters of ships already real,
`0x8c0180`) is unchanged. Ships the simulation asks for (`0x8bd190` from Zone::Move) still become real. Cost: a mass
traffic ship near a player stays mass traffic (no target, no collision), on every client. Residual: `0x8c0180`'s filter
updates for real traffic ships still run only in rendered zones. traffic_rows and traffic_pass (the traffic rows
module) then queue and place them from the simulation's pass per view point.

## 2026-10-30: more than two stand-ins

The policy answered for two view points only, for any client count. Stand-ins 3 and 4 (then 8 on 2026-11-08) take the
first view point of each further sector in slot order (native_gate_viewpoint_standins). A view point in a sector no
stand-in covers gets no scene, no camera-centred traffic and no highway parameter, the same on every client (status
`uncovered=`). Page layout: stand-ins 0..3 keep their places in the first `0xa000` bytes; 4..7 follow in blocks of
`0x3000` (manager at +0, shadow universe at `+0x400`, the two cameras at `+0x1000`).

## 2026-11-01: hybrid sectors and the stop reason

The hybrid module's owned view point counts only inside its own sector for the sector-filtered consumers; the
cluster-filtered one (mining) skips it outside that sector. The stop reason moved from 130 to 165 when the runtime IDs
module took 130.

## 2026-11-04: a hot joiner installs at its admission

A hot joiner admits its first frame T+1 straight after its load, whose last frame's passes are not joined before it.
The join point after step T+1 found them busy and installed after T+2, so the joiner's steps T+1 and T+2 ran with the
local camera where the session's ran with the stand-in (region pass, mass traffic and travel snapshot apart at the
next tick). Calling the install in the frame of T+1 waited in vain: the frame runs on the MoveWorker, which is never
parked there. Now the join passes module calls it at the admission on the main thread (the MoveWorker parked, the
loading frame's passes waited out), after the stand-ins of T. It never waits; which condition stood in the way is
counted (not parked / busy).

## 2026-11-24: effects near players 2..N

The effects group answered EffectObject creation's camera with view point 1's stand-in on every client. So no muzzle
flash, impact or short explosion near a player 2..N away from player 1 was ever created, on any client, and with it no
sound: a shot's sound is its launch effect's element (214 creations in 8 s of firing, 199 culled). With the policy the
call `0xd723e8` goes through a stub (`mov r8, rbp`: `0xd717a0`'s frame; X4 has the effect's owner in r9 from
`0xd723d9`): an owner that lies in a seated player 2..N's ship (its guns, its hull) answers the effect's own position
(never culled: in stock the player's camera is at its own ship); else an owner in another view point's sector answers
that stand-in camera's GetOffset (`0x97a300`, as `0x9fcb90` does); else X4's `0x9fcb90` (view point 1's stand-in).

## 2026-11-25: shape refresh per body record; sound_rng before frame 1

Shape refresh was aligned per object, so only the first body record called was aligned. An object has a holder per
body record (its main `+0x260` and second `+0x268` record, and others such as the sensor body of a build module). A
station's build module (buildmodule_ter_ships_m_dockarea_01) has a third record, a sensor with one child whose
loading-time pose lay 67.8 km off; its refresh kept the loading-time due time, came at tick 2 on one client and later on
the other, and its NotifyShapeChanged moved the body to the module. The record (0: `+0x260`, 1: `+0x268`, 2: another)
now goes into the table key. The key table is insert-only; full stops the gate (reason 165). Not every owner has the
pair there: reading through a word that is no pointer took a first-chance exception in read_local's guard at ticks
300/301 and 330/332 of every session, so a record pointer is first checked to be aligned and in the user address range.

sound_rng's two calls need no stand-in and no pass runs them, so they go in at the first join point whatever the
stand-in: the gate tick before the first admitted frame, the MoveWorker parked. Written with the others after frame 1,
frame 1 ran them native: a two-PC continue split at tick 1 (the census motion part) on every try. One client made 261
draws at frame level before the probe's update, the last one a UI sound of the load (Lua::PlaySound `0xb13210` ->
`0x14e94b1` -> `0x14eed60` -> FloatState at `0x14eefdf`); the other, whose X4 started no sound at all, made the first
260 alike and not that one, so every later frame-level draw of frame 1 came one step apart. With the calls written
before frame 1, 117 sound starts pass them before the probe's update of frame 1.

## 2026-11-27: unwind entries for the stubs

Every stub that calls has its unwind entry (the unwind module): the policy thunks (called by the site: rax..r11 and the
flags pushed, `0x88` below), the jump thunks (in their function's frame: `sub rsp,0x20`, `0x30` or `0x40` first). The
traffic rows' early stub moves nothing; the traffic pass hook and the view scenes' FPC frame stubs only jump.

## 2026-12-01: effects in view point 1's sector (replaced the next day)

An effect in view point 1's sector was never culled while a seated player 2..N's ship was there. It made every short
effect of that sector, also those far from every player, and covered view point 1's sector only.

## 2026-12-02: effects near every player

One stand-in per sector left out effects of objects in a sector with two or more players far from the one the stand-in
follows: NPC fighters fighting 1-2 km from player 2 while player 1 sat 60 km away in the same sector (25.0 of 25.7
effect creations a frame culled at the battle against 9.1 of 20.9 for player 1 at the same spot; muzzle and impact
sounds missing, 13 dB quieter). Now the effect's camera is the latched view point of the owner's sector nearest to the
effect: its transform in the owner's frame at the effect's own time (`0xd717a0`'s seventh argument, `[rbp+0x3f0]`,
what X4 hands GetOffset in xmm2), from GetTransformRelativeTo as GetOffset computes a stand-in camera's. The effect's
position is at `[rbp-0x80]`. So an effect is created when it lies within its visible distance of any player of its
sector, as stock X4 creates it near its one player. No latch or no view point in the owner's sector: the stand-ins and
X4's camera as before. Ties go to the lower view point index.

## 2026-12-02: region 'sim', region_sim, EffectField distance, field_fill 'views', field_stores

region 'sim': the region pass's view point, its sector, its cluster (the region holder) and its position in that
cluster from the simulation, not from the published component view caches. `0xeea8a0` asks for them with three calls:
`0xeea9c2` `0xcd350`(the stand-in camera's bank parent, &sector, 1), `0xeeaa15` `0x490040`(sector, &cluster, 0) (both
walk the cached parents, object `+0xe0 + bank*0x80`, from `0x3d91e0`) and `0xeeaa3d` `0x9fcc10`(-, &position, cluster).
A component's cache is published when a cache specification of it is due, and what a client draws adds its own. With
player 1 put into Sol's asteroid belt at tick 1040 while client 2's camera was still at Mars, client 2's region thread
asked again 127 times for cell zones its pass had made and not yet seen active, its fill walked other cells, and it
made an asteroid at tick 1051 that client 1 made at 1052. With 'sim' the three calls go through stubs: the sector and
the cluster by the `+0x70` parents (the same class test and reference as `0x3d91e0`: state `+0x44` 1 -> 2, count
`+0x40` up), the position by GetTransformRelativeTo at the pass's game time (TLS `+0x300`, set by RegionManager::Run
from TimerBase at its wake). Each pass also reads the cached answers and counts where they differ. The pass's answers
then agreed with the caches, yet the clients still parted at 1052 with the same two asteroids: those inputs were not
the cause. Not covered: the pass's other branch (a camera with no class-0x58 ancestor: X4's cached walk for a highway,
inline).

EffectField distance (region 'sim'): EffectField::vfunc10 `0xee07c0` draws a random point of its region and spawns its
effect, and the temporary zone it needs, when the player object is within the field's distance of it: `0x3e0e70` at
`0xee096d`, GetCachedDistanceSqTo, the player's cached pose. With 'sim' it is the squared distance of the player
object's simulation transform to the point; counted where the cached answer differed by more than 1 m.

region_sim: in `0xee7290`, an entry's generation on the region thread, X4 first tests the sector of the entry's cell
zone (`+0x8e0`, not flagged `0x20000`) through that zone's published view cache: when the bank's `+0x11c` has flag
`0x10000` it walks the cached parents to the class-0x58 ancestor and resets the entry (`0xee5eb0`) when that is not the
pass's sector (r14); without the flag it keeps the entry untested; a tested zone whose cache has flag `0x40000`
(`0xee7df4`) gets no generation (left at `0xee9f3b`). The two flags are the zone's connection to its sector and its
removal as the client's last publish saw them (tempzone_order's active view), so they follow what a client draws.
region_sim answers both from the simulation (attached to its sector, not destroyed): the jump at `0xee799f` rejoins X4
where its walk ends with that sector (`0xee7a6f`, rbx, r12b 1; X4 takes its references there), or X4's untested
(`0xee7aaf`); the jump at `0xee7df4` goes on (`0xee7e05`) or leaves (`0xee9f3b`). Every point rejoined follows a call
or several paths, so only the non-volatile registers carry over (r9 for the answer; rax rcx rdx r8 kept for X4's own
tests).

field_fill 'views': the nodes near every latched view point whose zone takes them, each entry in its cell's own frame.
In Field::vfunc10 `0xedc540` X4 keeps a field object only within the field's radius (x 1.0201, the constant at
`0x2cbe600`) of the camera's offset in the camera's zone and removes every other one (`0xedc9a0`). Two calls go
through stubs: GetOffset at `0xedc629` (kept for the loop; while view point 1 rides a highway and the zone is another
view point's, an offset no object is near: X4 keeps nothing for a player in a highway) and GetTransformRelativeTo at
`0xedc734` (the stub gets the field in r8 from rsi): an object X4 would remove that lies within the same distance of
another latched view point in its cluster, whose zone is not a highway, gets the camera's offset as its position, so
X4's own test keeps it.

field_stores: X4 keeps one RegionManager store (`+0x60`: per level of region_lodvalues.xml a pool of (2n+1)^3 entries,
one per cell of a window around the camera, made by `0xeea060`) and generates region content only around that one
camera (`0xeea8a0`: the camera's cluster is the holder `+0x58`; a new holder unloads the store, `0xeeb530`). Players
2..N away from player 1 (60 km in Sol's belt) had no asteroid objects near them and drew fewer field instances. Now
RegionManager::Run's call of `0xeea8a0` at `0xef325e` runs X4's generation again for a store of each further latched
view point, in slot order, region 'sim' answering for that view point. A store is X4's own (`0xeea060` on memory of
ours, `0x1000` bytes for its `0x90`), made at the first pass that needs it, unloaded when its view point goes and at
the stop. What X4 does with its one store goes for every store:
- generation adds an entry with content to the manager's active list (`+0xa0`, `0xee7290` at `0xee7d46`) and its reset
  takes it out (`0xee5eb0`): the render, the fill and the AI's region search see every store's cells;
- a cell two stores hold is generated by the first that holds it (`0xeeb350` stub, a table of the cells with content of
  every store, made before each pass and kept as entries get content), so no two objects stand where X4 makes one;
- a big object's exclusion of the smaller levels' cells (`0xeed4c0` from `0xee7290` at `0xee9029`) goes to every store
  of the generating store's holder;
- an object leaving its field returns its record to the store of its cluster that holds the cell (`0xeed700` from
  `0xedc9a0` at `0xedca2f`: X4's store first, then the others);
- a removed field leaves the extra stores' entries too (Run's call of `0xef2e90` at `0xef324a`: `0xee66a0` per entry).
Not covered: AI mining's search (`0x7884a0`) and FindRegionObjectWithYieldInSector read X4's store and the active list
as they are; a hot joiner's extra stores start empty.

Relisting: X4's store unload (`0xeeb530`, from the pass at a new holder) resets X4's own entries and then empties X4's
active list (store `+0x40` = `+0x48`, the manager's `+0xa0`). The other stores' entries kept their zones but left the
list, and the generation adds an entry only when the entry gets its zone (`0xee7d46`), so they were never walked again:
with player 2 in the belt at tick 1000 and player 1 into the same cluster at 1005, nothing of player 2's store was drawn
or filled (164 cells a frame against 379). After X4's pass every extra store's entry with a zone that the list does not
hold goes to its end, in store, level and pool order, under the list's lock, X4's vector insert (`0xb2a30`) where it is
full.

The fields work's 9.00 addresses are one table (RC_FA_TABLE) for a port to another X4 build; the same day the gate
became one gate for both X4 builds (the pins mapped through the build table).

## 2026-12-03: every player's highway frame

Riding superhighways as player 3 stuttered, and highway ships flashed in the map. A highway's frame is its spline
position at its parameter, and the ships in it are posed relative to that frame. Until then the stand-ins took
UniverseFrameUpdate's one controllable by turns, one per tick, so a player's highway frame stayed put for one or two
ticks and then jumped two or three steps of the ride (1-1.4 km at 11-14 km/s) along the tube, and every ship in it
jumped back by as much in the highway's frame while its world position went on smoothly: 200 jump resets per 600 ticks
of the own-ship prediction for each riding player with three view points in three sectors. Now the first stub
(`0x9fe2e0`) runs X4's own block for each further stand-in before X4 runs it for view point 1: the stand-in's
controllable, its class-0x33 ancestor (the highway) when its attention (`+0x1ec`) is 8 or more, the controllable's
controller (`+0x200`) slot 6 (vtable `+0x30`) pose at the thread's game time into an identity PosRot, its z clamped to
0..1 as X4 does (min against 1, then max against 0, a NaN kept), `0x5f7a50(highway, parameter)`. A highway already set
this frame is skipped. Status `highway_others=`.

## 2026-12-03: effect distance

The cull's visible distance is the player's "Effect distance" setting (X4's settings object `[0x6cf1910]`, `+0x24`,
0.0..1.0): `0xd715e0` loads the settings and `0xd715fe` reads it, as (100 + 4900 * setting) x the effect's own, or a
named effect's distance x setting, kept on the effect (`+0x80`/`+0x84`); nothing else of X4 reads that field. A player
whose setting differed culled other effects, and an effect that is created draws placement RNG inside a due event's
delivery: a live game parted with one player at 0.30 against the host's 0.50 (121 fewer drawing deliveries by tick
27920, the first census split at 30600). The options menu writes the field at any time (the slider, a graphics preset,
restoring the defaults), so a launcher-side value cannot hold it. Now the site loads the page's fourth slot, a settings
stand-in whose `+0x24` is 0.5 (X4's value for a profile without the setting, `0x121efb7`): the simulation creates every
client's effects at that one level; the player's own value stays in X4's settings and no longer reaches the simulation.

The load window: the site is in from the install, after the first admitted frame, but the session's save loads before
that, and an effect made then keeps the visible distance of the player's own value (the replay still parted at tick
9140). So the effects group's arm, which runs before the load, puts 0.5 into X4's own field and keeps the player's
value; the install gives it back once the site reads the stand-in, unless the menu set another value meanwhile, and
the restore gives it back when the session ends before the install.

## 2026-12-04: effect_views (on by default after its census)

EffectField::vfunc10 `0xee07c0` asks only X4's player (view point 1 here) whether it is within the field's distance of
the point it drew (the call at `0xee096d`), and makes the effect in that player's sector: after the call rbx is still
the sector of the player load at `0xee086a`, and the near branch walks `[rbx+0x70]` to the cluster (`0xee09ae`),
FindZoneAt(rbx), CreateTempZone in it, three FloatState draws and SpawnEffect. So the Boron lightning regions flashed
only around player 1, and in player 1's sector. Now the call goes through an entry with its own frame and unwind entry:
it hands the distance function the call's six arguments and the address of rbx's copy; view point 1's answer is the
simulation's transform, then every latched view point 2..N whose cluster is the region's. The smallest wins (ties: the
lowest index) and its sector goes back into rbx, so the effect is made where that player is. Its census (2 clients,
150 ms, players apart then together) stayed in sync, and it became a session default.

## 2026-12-04: region_reader

X4's generation (`0xee7290`) is called for every cell of every level of a store on every pass, and for every region of
the sector it registers as a view cache reader around one transform read (g_ComponentViewCacheReaders `0x3d79110`:
with no other reader the registration takes the readers' lock, and the release of the last reader calls SetEvent). In
plain X4 that runs beside the simulation on the region thread and costs nobody a frame. Under the gate the pass is
joined at the gate tick with every other reader parked, so every pair was the first and the last reader: a lock and a
kernel call per cell and region, 83 ms a pass with three players in three sectors with fields (42 ms a step, half the
step rate). Registered once around all its stores, those registrations only count up and down; nothing the pass
computes changes.

Writers keep their turn: after a live game of the first version split in the runtime IDs at a view point's sector
change (one cell zone found on one client and made again on the other). Every writer of the view caches (the publish
`0xef41e0`, the camera anchor `0x979dc0`, `0x8e7c90`, `0x8d5090`, ShotCamera `0x10d7f60`) takes the readers' lock
`0x3d79118` first and then waits for the readers to go. Held over the whole pass, the registration kept a writer out to
the pass's end, so what the rest of the pass read hung on who came first. So before every cell's generation call and
between the stores the pass looks at that lock's owner: when a thread holds it, the registration is given up and taken
again, as X4's own next registration would have. A writer waits one cell at most.

## 2026-12-04: pass threads read the view points' poses from a copy

The MoveWorker copies, for each latched view point, its transform in each object of its `+0x70` chain at its game time
(the mass traffic module says why and when). GetTransformRelativeTo asked on a thread other than the MoveWorker and the
UI thread, when the object or its frame has a view point on its chain below their common ancestor, answers from the
copy: the view point's part from the copy, only the parts without a view point from X4, composed as path_transforms
composes. Two copies: the latch writes the one not published.

## 2026-12-05: the world going: no stand-in after Exit to main menu

X4's teardown under way (appStateFlags & 8, set by `0x122b360` and `0x9ec1d0` while they run), or g_Universe no longer
the universe the stand-ins were latched in. In three leave runs, after the teardown had returned, X4's camera update
`0x9fdef0` asked `0x9f9da0` at `0x9fe2e0` through the stub, whose stand-in camera still held the view point the
teardown had freed (a handled fault in read_local), and X4 ended with code 574 instead of reaching the start menu. The
flag alone is not enough (it is down again by then), hence the universe and the latch. From the first sight on no
stand-in answers, every stub asks X4, the shadow universes hold X4's own player and camera again, and the pose copy
stops too. The main thread's frame wait looks every 16 ms while a frame runs.

The stop's end of the field stores: once the world went X4 frees its stores with the world, and its unload (`0xeeb530`)
of an extra store resets entries whose zones went with it: X4's own fatal check ends the process (`0xeeb530` >
`0xee5eb0` > `0x85e170` > CrashRpt's exception `0xcce17002`, X4 gone with code 574). The extra stores stay as they are
then (status `abandoned=`).

## 2026-12-28: no camera behind the stop

A friend left in the middle of a game and their X4 crashed three seconds later, while it took its world down: `0x6ce5fc`,
on the frame thread, in SetParent's test of the camera's anchor (`0x6ce5cc`, one of our sites). The gate had stopped while
the world was whole. Our sites come out at the stop only when X4's region pass and traffic pass rest, and the mass
traffic's stop hands both back to X4 right before; with one of them running the stop said "restore_busy", and our sites
stayed for the rest of that X4's life. Behind the stop nobody renews the shadow universes. X4 deletes the player's camera
first (`0x8d5090`, `0x702da0`) and clears its own pointer to it (`0x8e74e0`), not our copy; then every ship that loses its
parent walked up from the dead camera's anchor. The stop now waits for the passes, at most half a second, as X4's own
teardown waits for them there, and says so in the crash note (`CAMERA_STOP out= waited_us=`). What cannot come out, and a
world already going, has no camera in any shadow: X4 passes the test then, as it does behind its own camera's end. Nor
has what cannot come out a player: X4 clears that pointer too when it ends its own, and the four that ask our copy
(`0x5f4a85`, `0xee086a`, `0xee28e5`, `0x8ab2a7`) go on without one.

## 2026-12-05: a store level is an int32

A field's objects are generated in its radii row's level, as `0xeed700` looks it up (`0xeed780..0xeed792`). The level
is an int32 (`mov r15d, [row+0x10]`), and so is a store level's key (`0xeead5c`: `mov r13d, [level+0x20]`, then
`cvtdq2ps`; `0xeed7a6`: `cmp [level+0x20], r15d; jl`). Read as floats until then, both were denormals and every level
came out as 0: the record return's store choice never found a cell, and a returned record always went by X4's order.

## 2026-12-06: field fill: the same answers for less

An empty list has nothing to take: its count lies beside the key, its head a cache miss away (0.27 ms of a busy step
was that miss, for some 500 cells' lists, nearly all empty). A record that lies clearly out of every point's reach
skips X4's placement: its place in the cell's own axes is position + drift * age (`0xee5b30`, which then also turns the
record's axes with two trigonometric calls and, for another zone, composes through the view caches; 0.25 ms of a busy
step, 3,000 records). 0.2% of the squared radius is kept as a margin, metres against rounding of centimetres. Every
256th answer is compared with X4's; a difference ends the shortcut and X4 places them all (status `far_bad`).

## 2026-12-24: XS ships' bodies: how far the player is

Two reports of one round (0.28.15): the check parted at step 421 in the numbers alone. Player 1 had gone to the outside
view, and in step 419 his PC took the bodies of the seven XS ships beside his ship away and made them anew a step later
(two numbers each); the other PC had kept them. Measured with this row's own counters: his PC asked "is the outside
view on" for those seven in every step from then on (`xs=` 161, 641, 1069..), the other PC not once in 620 steps, so the
question before it had two answers. That question is X4's player within 2 km (`0x7e5391` -> `0x3e1d00`, then `0x7e5404`
from the ship he steers from elsewhere), and `0x3e1d00` with its last argument 1 measures in the picture's copies
(`+0xe0`, `0x80` apart), which each PC's camera writes. That the outside view is what moved the copy is inferred.

Both calls now answer the squared distance to the nearest view point latched in the ship's sector, where the simulation
has them (none, or a ship in no sector: 3e38); before the first latch X4's. So the XS ships beside every player have
bodies on every PC, in the cockpit too, not only beside player 1 (`xs_player=` calls, calls, near).

## 2026-12-24: repair drones: where on the ship the damage is

Two of three games of one line parted in the step in which a freighter's repair drones were made: their lane ended at one
of two places at the freighter's stern, 17 m apart, always the same one on the PC that drew the ship and the other one on
the PC that did not. Everything before it was equal, the freighter too. X4 seeks that end in the ship's own path tree,
inside a box: when the repair begins, the drones' behaviour (`0x8985b0`) lays the box of each part to be mended into the
ship's frame and keeps it. It asked the part's place with `0x3dde10` (`0x8987a0`), which answers from the picture's copy;
it was the one such call of the mass traffic without a rule of ours. It now gives the answer calls 75 to 90 give, from
the simulation's transforms. Read, not proven to be the cause: the path tree is the other thing the two PCs can have
apart. `repair_box=` parts asked / X4's place elsewhere, the sum of X4's answers and of ours: X4's sum apart between two
PCs with ours equal proves it. Policy rows 0x123 (X4's place) and 0x124 (ours).

## 2026-12-25: the places scripts ask about

A game with two players parted in the place of one small ship with a pilot of its own. All that its pilot drew was the
same on both PCs, the flight order was the same, and yet they flew to two different places, 11 degrees apart. X4's
flight order `move_to` (`0x109c1a0`) works its goal out with `0x3dde10`: from the space given into the sector, from
the sector into the zone there (made in that moment when there is none), and points ahead of the ship or beside the
thing it flies to from the ship's own turn. That question is answered from the picture's copy, which holds a new zone,
or a far ship's turn, on the PC that has drawn since and not yet on the other. A list of every script word that comes
to that copy by one call gave 31 such calls: the search for a free place (3), a place reserved (1), a line of sight
(2), a point on a surface (3), the flight orders `move_to`, `move_docking` and `move_approach_path` (11), places to
dock and to park (5), and attach, detach, quadrant, obstructed area, free building place and a place in the traffic
(6). With them go the two calls of the search for a free place in a zone (`0x835b80`) that a drop, a pod or a wreck
makes. They are calls 107 to 139 and answer from the simulation's transforms, by way of the nearest parent both things
share, so a sector's far place in its cluster costs no precision. Read, not proven to be that game's cause. Left as
they were: two calls that name no space (`0xbb2854`, `0xbe42e1`), and X4's choice between two zones of one place
(`0x7858e0` asks `0x3e0960` for a cached distance). On in every session; `X4MP_SCRIPT_PLACE=0` (the host's choice, for
all) gives the scripts X4's own answers, still counted: a test game's twin. `script_place=` for each kind in this
order: asked / X4's place more than 1 cm elsewhere, then the sum of our answers and `on` or `off`. A desync's damage
(`0x7858e0` asks `0x3e0960` for a cached distance). At first it only counted, for no game had shown the fault.
`script_place=` for each kind in this order: asked / X4's place more than 1 cm elsewhere, then the sum of X4's
answers, the sum of ours, and `on` or `off`. Where the sum of X4's is another one on two PCs that asked as often and whose
sums of ours are the same, the fault is shown. A desync's damage
file ends with the last 4,096 of these questions (rows `P`: step, which of the 33 calls, whose script and its name,
the thing, the space, the place given, our answer, X4's where it was another), so two players' reports name the first
question or answer that was not the same. The thunks on the stub page moved from 0x1000 to 0x1180, the jump thunks from
0x1700 to 0x1800.

## 2026-12-24: a trade's traffic: where a docked ship stands

Found while looking for the cause of two repair drones that were 17 m apart (that was another place: they flew along
their own ship, and no dock was near). No game has shown this one; it is closed because X4's answer hangs on something
two PCs need not have alike.

Read in X4: a trade makes a traffic network of its own (`0x83cd60`) and works out the seller's and the buyer's place
once, at that moment; the lanes are laid between these two kept places. For a docked ship that is `0x7d3030`: the
ship's place at the time its ride into the bay is over. The ride's length comes from comparing the bay's platform as it
stands with the platform at rest (`0x53ff50`), and the ride's own place adds the platform's movement at the thread's
clock. So the platform's state in this one step goes into a place that is kept. The rows below say whether two PCs'
platforms ever stand apart in such a step.

The three calls of `0x7d3030` now answer the bay's place with the platform at rest (`0x53f280`, not animated, in the
bay's own frame, then the bay's place in the zone). That is the end X4 itself gives the ride, and what X4 answers for a
docked ship without a ride. It needs neither the platform nor the ride. X4's own answer is still asked and compared:
`trade_place=` asked / X4's more than 1 cm away, and the sums over both answers (`x4:`, `rest:`; the order of the calls
does not matter). `x4:` may differ between two PCs, `rest:` must not. With the policy's rows on, three rows per
question: 120 X4's place, 121 ours, 122 how far the platform is from its rest (`two` = seller, buyer, put right).

## 2026-12-27: whose highway frame while the PCs share the sectors out

With shared sectors (the rule `near`) the view points, and so the stand-ins, are each PC's own. A player on a super
highway is in no sector and gets no stand-in unless they are view point 1, so the first stub laid their highway's frame
on some PCs only, and on the rider's own PC one step before all others. Measured with four players (sr11b-ride,
sr12-ride): the frames parted as player 2 entered the highway, and a ship on that highway was a last bit apart some 90
steps later. While that rule holds the first stub now asks `perf/sector_owner/rides.rs`, which lays every ridden
highway's frame through `rc_hw_follow`, the same on every PC in the same step; X4's block is then told of no
controllable and sets nothing. Status: `sown_hy_laid=`, `sown_hy_laid_sum=` (PERF_HANDS).
question or answer that was not the same. The thunks on the stub page moved from 0xd00 to 0x1120, the jump thunks from
0x1400 to 0x1780.

## 2026-12-26: the places scripts ask about, switched on

Test games forced the fault: with an old place written into the picture's copy of eight far ships on one PC, the flight
orders of exactly those ships went to another place there and the session parted some 20 steps later. With the simulation's
places both PCs stayed together to the end while X4's own answers differed in 129 of 237 rows. X4 does not refresh that
copy for ships far from every player, so its age can differ between two PCs. No game without the force has shown it (146
test games with both sums alike), and no player's report either: possible, never seen. The simulation's places are the
default now; `X4MP_SCRIPT_PLACE=0` (the host's choice, for all) gives the scripts X4's own again, counted as before. X4's own
answer stays in two cases, both counted behind the sums: `none:` the two things share no parent (its answer goes into both
sums, so a difference between two PCs shows in ours as well), and `helper:` another thread than the one that runs the steps
asks, where a transform may be half written by a helper of the walk (in no sum, and it may differ between two PCs).

The first form of that second case asked for the thread of X4's main loop. The steps and their scripts run on another one,
the MoveWorker, so every question counted as a helper's and X4's own answer stayed everywhere: two kits held the change and
it did nothing (`helper:` 144,485 and all else 0, in a game that stayed together as it had before). The C test had called
its own thread the main loop's. It asks for the MoveWorker now, and the test keeps the two apart as X4 does. In a good
game `helper:` is 0 and the kinds are counted.
