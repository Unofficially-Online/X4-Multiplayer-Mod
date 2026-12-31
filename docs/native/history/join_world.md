# Join world: history

What was found, and why the hot join's world side table is the way it is: lines 1..5547 of the old
`lockstep_join_world.h`. Each section names the state a save rounds, resets or leaves out, and the run that showed it.
"T" is the step the session saved at; the joiner is admitted at T and steps T+1 with the session. Oldest first.

## Why the world side table exists (2 Nov)

A joiner loads the session's join save, but the save rounds or omits state that the census hashes. The first
census at T+1 differed in tens of thousands of objects. Each package version since adds sections for one class of
lost state. Records are sorted by portable ID and hold no pointer and no runtime ID. Each section enters the portable
digest as one line (count and SHA-256), so every saver must write the same bytes. The joiner finds each record's
object through its own identity table, checks the class and shape, and writes only what differs. Strict mode refuses
a record it cannot place; report mode counts and samples them.

## HEALTH and POSE (package version 2, 2 Nov)

- HEALTH: hull (+0x280) and the shield group the object reads (+0x290): value +0x68 and changed time +0x70, with the
  maximum +0x40 and the generator count as shape checks. X4's loader gives a shield group without saved state (a full
  shield, such as a station's empty group and its build storage's cargo bays) its own loading clock as changed time,
  so the session and the joiner had different times for the same full shield. A recharging shield is saved with six
  significant digits. Value and changed time are taken in the census's canonical form (a recharge complete at T
  reads value = maximum, changed = 0), so every saver writes the same record whatever its UI read.
- POSE: positional objects whose controller is a plain transform (getter 0x10ba20 at +0x10, or 0x46ff70 at +0x20).
  The save writes a local rotation as rounded Euler degrees and the loader rebuilds another float rotation
  (yaw 180 roll -180 came back as -179.99998 and 179.99998). Every differing turret, shield generator and station
  module had a changed rotation text; every unchanged text was equal.
- POSE form 3 (18 Nov): a U::LinearAccelerationController (a drone on its way out of its ship) keeps its start
  transform at +0x20, start time +0x60 and velocities +0x80/+0x90. The census claims no motion for it, so POSE left
  it out, and one XS ship of 11,676 objects came out of it with seven matrix elements a few bits off. The four vectors
  are now records too; the admission writes them only onto a start transform within 1e-4 (plus 1e-6 of the value).
- 24 Nov: the base U::LinearVelocityController (getter 0xe237c0) the same: low-attention ships drifting on one at T
  took their navigation controller at the same tick on both sides with rotation elements near zero apart
  (-4.94e-7 against -4.01e-7). Then the deceleration and target speed controllers (0xe27580, 0xe25cd0) too.

## NAV, ATTN, KEYS, SHIELD (version 3, 2 Nov)

16,341 objects still differed at T+1 after HEALTH and POSE.
- NAV: RefreshFromPathingState 0xea2a20 refreshes a navigation controller once its refresh time (+0xc0) has passed
  and its cursor (+0xc8) differs from the read selector g_PathingStateBufferIndex 0x38f4ee4. WaitAndSwapBuffers
  0xeac170 flips both selectors in every frame with a non-zero step, so the absolute bank index depends on how many
  such frames a client ran. What matters is the cursor relative to the selector and the banks by role, so the
  record holds the relation and both banks by role, and the joiner writes them relative to its own selectors. The
  relation differed for 9,817 of 10,010 ships; the loader filled both banks with the save's rounded state (mode 27
  where the session had 1); the pending transition count was 0 for 3,157 ships; the parameter due -1 for 58.
- An obstacle probe that is off: its due is per process (set at boot with a per-client spread, never read until the
  probe is re-armed), and two savers disagreed on 9,916 such records while their worlds were equal. Not carried.
- ATTN: level +0x1ec and the attention timer's due +0x2e0. 6,244 objects near the players' ships were at level 2 on
  the joiner where the session had 5 or 3 (zones at level 5 or below are not re-derived by Zone::Move; their level
  is the history of the view points). The level is written directly: SetAttention 0x3d5660 would post
  ChangedAttentionEvent that the session handled long before T. Levels below 7 have the per-level body flags off on
  both sides, so no body differs by level.
- KEYS: the gate's first-call tables (attention_all, the nav cadence's probe and parameter inits, the fixture actors).
  The joiner re-based every due at its first admitted call.
- SHIELD: delay, rate and factor are written; the modifiers (a separate object) are only compared.
- The admission names the joiner's own created identities the package lacks: 85 objects of a test run, seven ships
  with their parts and crew, created at tick 0 and not in the join save.

## PATH and REGION (version 4, 2 Nov)

- PATH: the pathing manager runs every navigating Agent of a batch (UpdateBatch 0xeaecc0). New Agents (CreateAgent
  0xeac530, called by the loader for every ship) go onto the new-agent list +0x170, and the next pass (RunPass
  0xeae3c0) assigns them round-robin (AssignAgentToBatch 0xeaf2b0). The load reset 0xeac1f0 sets the skip flag
  +0x208, so the first wake after a load runs no pass. The joiner's step T+1 updated no Agent: 8,906 low-attention
  ships kept the refresh NAV had written and missed one pathing step, and the batch layout built from the joiner's
  load order never matched the session's. The saver writes both batch vectors, every batch's members by portable ID
  and cursor, and the new-agent list. The joiner moves its list nodes (0x18 bytes: prev, next, Agent; the same
  allocation CreateAgent makes) into the session's batches, parks its own extra Agents on a ring no pass reads, and
  wakes the pathing thread once with the skip flag set, so the pass of T+1 runs with the session's dt.
- REGION: a hazard region's DamageField passes when the thread time exceeds its due +0x10f8. The loader sets every
  due to the loading clock, so every field passed in the joiner's first step: 325 objects of one cluster lost 1/30
  shield at T+1. The saver writes every field's last and due.

## FLIGHT and SPLINE (version 5, 2 Nov)

The Agent update 0xe8f250 copies the read bank into the write bank and, on a full update, steps the flight control
model at Agent +0xf10 (vfunc 14). A linear model is not stepped on a cheap update (0xe848c0), and its dt is the game
time minus its own last step +0x88, so a ship stepped every fifth tick moves five frames at once. The save writes no
model state: the joiner's models were new (+0x88 -1, new-leg flag 1, empty leg spline) and moved one frame from a new
leg where the session's moved five along its leg. Padding in the carried ranges (+0xac..+0xaf after the leg length,
+0x133) is per process: two savers disagreed in 108 records there. Carried as 0.

## AGENT and the T+1 probe (version 6, 2 Nov)

With FLIGHT, 1,790 of 1,804 ships the pass of T+1 updated in full still differed, every formation member and leader
among them. The step's speed and turn inputs are the Agent's (the linear step 0xeb27c0 reads acceleration +0x340,
deceleration +0x344, speed limit +0x364, arrival distance +0x4c8, mode bytes, turn rates +0x518..+0x520, the group it
leads +0xf18 and the formation it follows +0xf20), and the Agent update adds clamps, throttle rates and the
re-target flag +0xf33. The save writes none of them; engine parameters come back through a scheduled, rounded event.
AGENT carries them. The T+1 probe counts on both sides how many linear models stepped, started a new leg, had a
SetState or a new target in step T+1 (the session at T: 9,455 of 9,997 linear models without a SetState since their
leg started), so the two sides' counts show whether the joiner re-targeted.

## ROUTE (version 7, 2 Nov)

With AGENT the joiner's linear models still started a new leg on 2,026 of 2,040 stepped ships (the session's on 37).
The save writes an Agent's waypoint as targetpoints, and the loader queues it as a pending waypoint (+0x6c0) with the
re-target flag set, where the session held it applied (+0x6a8). The update then calls the waypoint follower
0xe8c380, which SetStates the model and starts a new leg. ROUTE carries both vectors' U::Path::FlightPoint entries
(0x90 bytes with an owned U::NavPoint of 0x60 bytes; +0x08 and +0x7f are per process), the Agent's IDs and bytes
derived from the first waypoint, every ID as a portable ID. The joiner clears its own entries with the engine's
vector clear 0xf169e0 and copy-constructs the session's with its push_back 0xe89ed0, so the memory and the waypoint
registrations are the engine's own.

## PARAM and DOCK (version 8, 2 Nov)

- PARAM: with ROUTE, 359 objects still differed at T+1, mostly turning ships: 279 of 289 stepped linear models with a
  heading error of 1e-4 rad or more, 15 of 1,751 of the others. The linear step turns by rate times dt with rates
  passed in registers from Agent +0x378..+0x380 (the decompiler drops those arguments). They sit in the Agent's own
  flight parameter slot +0x340, the third of three 0x1a0-byte slots (the first two by the pathing selectors). PARAM
  carries all three by role. Padding in the slots (+0x5c, +0xe9, +0x13c) held stale heap bytes per process (4,430
  records apart between two savers), and +0xf0..+0xff is a per-process cache. Carried as 0; the joiner keeps its own.
- DOCK: a docking or undocking ship is flown by a DockMovementController or UndockMovementController whose transform
  comes from three poses, two velocities, a start time and an animation. The save writes them rounded (a start of
  13.95, six digits, degrees): all 48 differing dock controllers had a value the text cannot hold.

## STEER and STEERPT (version 9, 2 Nov; behaviours 5 and 10 Nov; draws 5 Dec)

- With PARAM and DOCK, 17 objects differed: 13 ships with a steering or spline model and a ship hit by a projectile
  in flight at T. The save writes a steering model as its type and behaviour types, so the loader builds a new model
  (constructor 0xec40c0: two draws of the thread's RNG into +0x33c/+0x340) and new behaviours (factory 0xec54b0).
  STEER carries the model's scalars and vectors, its two IDs, the behaviours by class and the path's FlightPoints.
  Bytes the constructor never writes are padding or stale heap, per process: learned three times. Not carried.
- 5 Nov: the behaviours whose constructors draw: SpiralBehaviour (+0x20 its creation time, the phase of its weave;
  +0x28 a draw choosing its direction), DogfightBehaviour2, CrazyIvan, EvasiveRandom, ParallelPath,
  FrontalCapitalCombat and Mining. A loaded one has the load's time and its own draw.
- 10 Nov: EvasiveSpiralSteeringBehaviour (start time +0x18 and its parameters): the joiner's had the load's time
  and was gone at T+2 where the session's still flew its spiral.
- 24 Dec: the big ships' attacks (KeepInRangeCapitalCombat, Broadside with its left and right one, BigFight). Their
  constructors set the distance to keep to 2,000 and ask X4 for the turrets' range; the answer (slot 10) puts it at
  +0x18 (BigFight +0x80). A fresh load has 2,000 again. In a test join into a battle exactly four objects of 532,000
  differed, four destroyers with KeepInRange, and the joiner left the lockstep at T+1.
- 24 Dec: every kind of steering X4's factory (0xec54b0) makes, 47 with the 18 above; the two of a docking path are
  UNDK's. In a test join into a battle one object of 530,667 differed: a ship in the middle of an evasive loop
  (EvasiveLoop, 0x2c4d348). Its start time was not carried, so the joiner's ship began the loop at the join. Fields
  that no constructor sets are carried as zeros until the first step has set them (HalfLoop, FullLoop, Observe), and
  EvasiveSpiral's two bytes behind +0x45, which nothing sets, are no longer carried: two savers could have disagreed.
  The player's autopilot (PlayerAutoPilotBehaviour2) keeps its target's runtime ID, which is each process's own: the
  record says only whether it is the model's target, and the joiner writes its own number. A loaded EvasiveRoll takes
  the save's time as its start, as the other kinds with a start time do (load_steer).
- 28 Dec: the point a CrazyIvan (0x2c4dcf0) flies at goes over too. Its step (0xed5aa0, slot 17) chooses it once, at the
  second of its three times: 10,000 m to the ship's left or right from where it is then (+0x40..+0x4b), and sets the phase +0x18
  to 1. The phase went over, the point did not: the joiner's ship flew at what the new behaviour's memory held. Test
  game late-heat-0296m17: one ship of 730,988 objects, apart in the first step, wanted speed alone unlike (at the host
  181.8 m/s ahead and growing, at the friend 178.8 and steady). In phase 0 the point is the memory's: zeros. All 47
  kinds were read again for fields that their steps write and nobody carries: this was the only one.
- 5 Dec: the model's two constructor draws (+0x33c, +0x340) are each process's own: in a three-client session two
  savers' packages differed in exactly these 8 bytes for 55 ships while the present clients stayed in step. The
  record holds zeros there and the joiner keeps its own draws, as each present client does.

## SOLVER and BULLET (version 10, 2 Nov; heap 3 Nov; Wine 6 Dec)

- A steering model with +0xa8 = 1 hands its wanted velocities to the Agent's motion solver +0xf80 (prepared by
  0xe95fb0, stepped by 0x1197fe0). The solver is a flat block of 0x18f60 bytes of JPM controller sub-objects with a
  0.02 s fixed-step clock. The save does not hold it and the loader does not build it. Run under an emulator, the
  constructor 0xd47ac0 wrote 78,114 of 102,240 bytes and 41 pointers, all vtables or into the object itself; its 13
  classes own no heap. So the record is the whole object with its pointers made relative, and the joiner overwrites
  a solver it gets from 0xe95fb0.
- 3 Nov: a solver qword that is an address of the session's own memory means nothing in another process. The saver
  marks it, and the joiner keeps its own value there. A qword that only looks like an address (an int pair) rides
  as it is: an earlier test kept the joiner's value for those too and lost the session's data.
- 6 Dec: under Wine the process heap lies below 4 GiB too. A Wine server's solver held a vector begin below 4 GiB,
  which rode raw; the Windows joiner's solver destructor (from the spline model's step) freed it over a thousand
  ticks later and crashed in SMem's free. A Wine saver now also marks a low qword that can be a heap block's address
  in committed private memory. Measured: 284 low qwords in those solvers were constants and flag bytes, not pointers.
- BULLET: bullets are in no zone's children vector (1,428 zones and 14,044 children walked, none). The capture walks
  the component registry Find 0xced70 reads: 32 blocks of 2^20 slots, 32-byte buckets of three, a live slot has
  bits 0 and 2 of its nibble. The walk is by slot, so the order is the runtime IDs', the same on every client.

## The radar: GRAV, GRAVC, GRAVS, GRAVN, GRAVQ, GRAVD, GRAVB (versions 11..13, 2..9 Nov)

- GRAV: the Gravidar unit table and the units (AI::ActiveGravidarUnit, 0xc8 bytes), captured under the bucket lock
  and the unit's lock; nothing is written from the capture. The unit's +0x10 is the viewer whose player view last
  took it (0x10abc70 posts ObjectEnteredPlayerViewEvent on a change): a joiner's first radar apply posted it for
  every unit the session's had taken at its start, so it is carried as the viewer's portable ID (5 Nov).
- GRAVN (3 Nov): the zone groups' neighbour lists (worker +0x68b8, under the list lock +0x6890).
- GRAVN extra (7 Nov): a temporary zone existed on both sides at T, empty; the session's Gravidar had no group for it
  yet, the joiner's load had made one. When a ship warped into it, the session's Update 0x10b1810 added the group to
  its neighbours' lists and the joiner added nothing, because GRAVN had rewritten every list with the session's of
  T. The joiner's scan never paired that zone, units dropped or missed a contact, and two defence computers ran a
  has_scanned handler on the joiner alone. Now each joiner group the session lacks keeps its place in the lists.
- GRAVQ (3 Nov): ActiveGravidarUnit slot 7 0x10acd70 posts GravidarHasScannedEvent into the worker's private list
  +0x69b0; the next frame's publish 0x10b12c0 splices it into U::g_EventCommandQueue. So the events of the pass of T
  sit in that list at the boundary: the session delivered them at T+1 (137 script rows) and the joiner never had
  them. The capture walks the list under the ready lock; the admission appends rebuilt nodes to the joiner's list.
- GRAVD (3 Nov): every ship's cached parent in both views of the view cache.
- GRAVB (5 Nov): after the load the joiner's three mapped bounds maps were empty where the session's held 153
  sectors; its Gravidar refilled them fifteen sectors a step and posted MappedBoundsChangedEvent to the player for
  each new one. GRAVB carries the maps by role and inserts each entry through the map's own operator[] 0x10beb90.
- grav_dead (9 Nov): the joiner's radar lists keep the session's contacts destroyed shortly before T, so the next
  scan removes them as on the session.
- grav_dead, a contact with a name (24 Dec): the saver marked a contact as destroyed only when it had no portable name.
  An object of the save that was destroyed before T keeps its name in the table, so it travelled as a living one, the
  joiner found no object and left it out. MEASURED in the late join qj3: 128 places of destroyed contacts in the lists of
  48 units, 48 marked and 80 not (the joiner counted grav_unmapped=80). One such object stood in 24 lists, 20 of them due
  for a scan by step T+1; seven of those 20 told 'has scanned' to their scripts at T+2, in the session only. Now the saver asks for the object first and for the name second: a lookup per contact, some 670,000 in a busy save.

## The job engine: JOBE and the job hold (3 Nov)

The load's JobEngine::Init (0xf0b340) runs a full job pass when the global job switch 0x2f4b6de is on, and the
joiner's would spawn job ships the session never had (seven, with parts and crew). UniverseClass::Import sets the
switch from the save's jobs element. The joiner turns it off after every import it sees, so Init passes no job, and
the admission sets the switch and the engine's flags as the session had them, with its schedule. The engine object
outlives the main menu's game with its running flag set, so its update ran on the first frame after the load
without any Init: that flag is held off as well.

- 27 Dec: Init puts every finished ship on its job's active list, also the one that is finished and still on the
  waiting list, where the session has it alone. The job then counts a ship more on the joiner and is full one ship
  too early. Counted in the join at step 5,198: the session has 24 active ships of one job, its save 25 finished ones,
  one of them on the waiting list; all other 1,210 jobs agree. 2 of 30 joins had such a job; in the other one the
  host's war script ordered seven ships 4,100 steps later and the joiner's none (fits, not proven: its save is gone).
  A session that began by a load (every Continue, every Resync) has the double on every PC, and for good: X4 puts the
  ship on the active list again when it leaves its shipyard (`0xf07de0`), without looking. A guest cured alone would
  have one less than they. So every PC takes the waiting ships off the active lists behind every load, before its first
  step or its admission (`join_jobs_once`; status `job_ships=jobs:ships that stood twice:in so many jobs`).

## Pending events: EVQ, EVQT, ANIT (3 Nov; 19 Nov; 5 Dec)

- U::EventSource::PostEvent 0x99a3f0 delivers at once only when asked and due; otherwise the event waits in the
  source's own time-ordered tree, and the source in U::g_EventSourceSchedule. The save keeps none of them: the order
  ready and cancelled events the session's job ships got at T+1 never came on the joiner. EVQ counts them by class.
- EVQT rebuilds the classes without payload that the load schedules for itself: UpdateEngineParameters, UpdateBuild,
  UpdateTradeOffers and KillCheck. A load posts a KillCheck to each wreck an hour after its own time, and the save
  keeps the earlier ones: both clients' saves held the session's two per wreck, and the joiner's 307 wrecks had a
  third that would have fired an hour after the join on the joiner alone (19 Nov). A resource area's KillCheck has a
  source that is no object; the save holds it and both loads keep it, so it is left (removing it lost it).
- NPC created events go to one universe-wide source; the capture names each event's NPC as its own payload record.
- ANIT (5 Dec): a fence or cockpit animation state entered with a listener waiting gives the listener a pending
  AnimationTickedEvent, whose handler asks for the owner's nav mesh rebuild. A load makes neither, and its own docked
  ships' fences made one of their own: the joiner asked for a station rebuild at T+27 the session never asked for,
  and missed the session's at T+4. The capture pairs the k-th tick of a source with its k-th waiting listener.

## Published poses and view caches: GRAVP, VIEWF, VIEWK, GRAVD keep (3..18 Nov)

- 3 Nov: the session keeps a low-attention ship's published pose stale in both views (one attacker 22 km from its
  live position). The joiner's load publishes the live pose into the back view during T+1, the views swap, and from
  T+2 its radar and low-attention combat read the live pose. The engine's publication list was not found, so after
  T+1 and T+2 the joiner puts the session's pose back into every view of an object whose two views the session had
  equal. Then: an object in flight is no sign either (the session publishes high-attention objects every frame and
  the rest on its own occasions), so every object below the kept attention is restored, by view slot.
- 4 Nov: with the joiner writing the session's VIEWF words, its window alternated two camera views every presented
  frame after its STOP and the HUD layer was missing on every other one; without them it did not, and the census
  was the same. The joiner no longer writes VIEWF (native_gate_join_viewf_write stays as a diagnostic, off).
- 5..7 Nov: the restore ran over the engine's own republication. An object changing zone is republished on both
  sides with the new zone as cached parent and its pose relative to it, and the restore put the pose relative to the
  old zone back (the radar position became the new zone plus the old pose). So each entry keeps its view's cached
  parent and drops for good once the view names another one. A fighter that jumped 40 km inside its zone kept the
  parent, and the restore put its pose of T back into one slot: a scan dropped it on the joiner. Distances could not
  tell a jump from a stale pose (the load's first publications lay from under 1 m to beyond 10 km from the settled
  ones), so the rule became: the first publication after the admission that differs is the load's and is mended;
  any later one that is neither the session's pose nor that one is the engine's own, and the entry drops.
- 9 Nov: the load's publications are those of T+1 and T+2 (a zone's due flags of the load can last a frame longer),
  one per view at most, and the state belongs to the (object, slot), shared by its GRAVP and VIEWP entries. An object
  made in a zone at T+9 was republished, and a restore through a second entry put its settled pose back: 6.7 km off.
- GRAVP settled (7..8 Nov, opt-in, a join default): the session keeps the published pose of some objects of
  attention 3..5 stale too (a miner in travel mode 33 km behind its live place). The joiner's radar dropped it, ran
  the fight scripts' has_scanned handlers alone, and escorts parted later. Restored too, but at the boundary after
  T+1 only: through T+10 the restore took the engine's own republication after a fight for the load's (25 objects
  apart at a later census; none without it).
- 18 Nov, stale attention: the published attention word is as stale as the pose. A fighter that left a busy sector
  14 s before T held attention 6 and a pose 33 km behind, at a live attention of 2; the joiner's load published the
  live pose into one view and the views stayed apart for good, so its radar units gained and dropped such ships by
  frame parity, scripts ran has_scanned handlers on the joiner alone from T+5, and runtime IDs parted at about
  T+40. An object whose views the session had equal is now classed by its live attention at T as well.
- 18 Nov, publication in progress: a ship changing zone gets a one-shot cache specification, and the session itself
  completes its two views at T+1. Of 10,820 ships, 8 held different cached parents in their two views; 6 of those
  had such an entry at T. Putting them back to T's parents cost 112 radar posts on the joiner alone in 590 ticks.
  Such objects are left to the engine; a ship whose views stopped half way (a fighter moved from a pad into storage)
  is restored.
- 18 Nov, cached parent: a view's cached parent is a counted reference (PropagateCacheFlags takes one on the new
  parent and gives the old one back). GRAVD's write was a plain store. A late joiner twice stopped in a walk over a
  list holding an object already gone, 470 and 133 ticks after the join; not shown to be this write, but the store
  now takes and gives references as the engine does, and keeps an old parent's last reference rather than freeing
  it under an owner.
- GRAVD keep (18 Nov): the joiner's first publication after its load writes the live parent over the current view's,
  undoing the admission where the session's view was stale (a fighter in a carrier's storage whose one view still
  held the pad: 69 radar posts in 180 ticks; it showed in one join of two, by T's parity). For low live-attention
  ships the session's cached parents are put back after T+1 and T+2 unless the ship really changed its parent.
- 24 Dec, two different poses kept for good: after a late join into a busy save the radar's has-scanned event woke the
  fight scripts of 51 ships on the joiner alone, in two games 23 and 598 steps after T. X4 publishes an object at a low
  live attention no more. Where its attention fell in the middle of a move, the session keeps two DIFFERENT poses, one in
  each view: 51 objects at that T, with a published attention of 5 to 9 and a live one of 2. The rules above called every
  object with two poses "in flight" and left it to the joiner, whose load published one view anew: a ship stood 3.9 km
  off in every second step, 45 units gained or lost contacts with it. Measured with native_gate_gravidar_posts: of 1,313
  objects both radars read at the same steps, 6 stood elsewhere on the joiner, 4 of them of this kind; the session's pose
  of T still stood unchanged 1,771 steps later. So below a live attention of 3 both views come back, equal or not; the
  parents-apart rule of 18 Nov was a part of that and is gone. A publication in progress (the one-shot specification)
  still comes first. Not cured: one ship at a live attention of 5, once, 47 m off, without a changed contact.
- Tried and dropped: taking only some bits of the session's view flag words (native_gate_join_viewf_bits=8), and
  the pending view flags (PEND) with the specification drop: each parted the runtime IDs two ticks after the join.

## PEND, AGTT, AGCB, PBNK, ARES, NAVT (4..8 Nov)

- NAVT (4 Nov): every live fixture actor's pathing banks still differed at T+1 though NAV wrote the rest. The lasting
  word is the +0x80 vector's z lane: the load leaves a default (0.025, 0.05, 0) where the session had a value it
  moves each step, and a ship's velocity parted by 2 m/s in one step.
- AGTT (5 Nov): the Agent's times its load resets. +0x658 holds each side's load time; +0xf40 is the last travel mode
  decision (no new decision while now is within its interval) and +0xf38 the last one posted: the joiner's loaded
  Agents decided at once and posted travel mode events for 168 ships the session had none of.
- AGCB (5 Nov): a pilot slot ship's Agent command and probe block (+0x6e0, 0x400 bytes) came out zero on the joiner.
  For navigation ships the blocks came out byte-equal after a load, so they are left out. With the opt-in
  native_gate_join_agcb_nav they are carried too (8 Nov): a shipyard container launched shortly before T had its
  per-axis limits zero on the joiner, skipped its flight model's update at T+1 and stayed a tick behind.
- PBNK (5 Nov): the pilot slot ships' pathing banks, which NAV carries for navigation controllers only.
- PEND (5 Nov, opt-in, off): after a load every component holds pending view flags (0x19) where the session's hold 0,
  so the joiner republishes everything at T+1. Tried and dropped (see above); the capture stays, keep_stamps reads it.
- ARES (7 Nov, a join default): the Agents' result banks. An escort and its leader held both banks filled at T, the
  joiner's load left them empty, the escorts took fresh splines at T+1 and the formation update came a step late.

## View flags, specifications, live bits: VIEWL, SPEC, LIVEF, NAVC (3..5 Nov)

- LIVEF (3 Nov): the live publication bit 0x20 the session holds from an earlier setup.
- SPEC (3..4 Nov): the view cache specification entries. The session's BuildCache refreshed one object every step
  through its sector's entry; the joiner's zone passed no flags, because the sector entries an attention change adds
  are not made by ATTN's direct write. A missing entry is added through AddCacheSpecification 0x3d5180 (it keeps the
  subtree counts), only for entries without an interval (the engine draws a phase for those) and not the one-shot kind.
- NAVC (4 Nov): the navigation controllers' cached transform and velocity.
- VIEWL (5 Nov, a join default since 10 Nov): an object's live view and player view flags (+0x3c8/+0x3c9) were set on
  the session and clear on the joiner. The radar posts the enter and leave events only on a change, so a joiner never
  got them for an object already in view at T. The admission runs the object's own enter or leave handler.

## Stations, steering solvers, reservations: BNDS, OMGS, RESV, PCSV, UNDK (6..8 Nov)

- BNDS (6..7 Nov, comment only in this half): a station's size comes from bounding structs the session grew module by
  module and the joiner's load rebuilt in one pass: 819 of 855 stations an ulp or more apart, so an AI parking point
  derived from a station's size was an ulp off. Later a route calculator's obstacle volume read the fifth struct
  (+0xd20); all five structs and six floats are carried.
- OMGS (6 Nov): a lead pursuit reads a vector from the motion solver's OmegaSwitched controller, which recomputes each
  axis lazily from history (cached tables, a reversal gate on a 0.001 threshold). The joiner's axis had not run since
  its reset, and the vector it returned parted by 0.03. The object holds no pointers but one std::vector per axis
  sub-object: the first raw write put the session's heap pointers there and the joiner crashed writing through them.
  The admission never writes a vector raw: an empty session vector empties the joiner's, a non-empty one is left.
  Never-written heap residue is masked.
- RESV (6 Nov): Zone::GetSafePos adds every space reservation's stored box. The joiner's load imports each reservation
  with a zeroed box, identity rows and expiry -1, refilled from its own state, so safe positions from about 40 s after
  the join came out 1..3 ulps apart. The record carries every box and expiry.
- PCSV (7 Nov): a slot ship came out of T+1 an ulp apart with every word of its PlayerController equal at T. The
  controller steps its own motion solver (+0x3b0, the same block an Agent keeps at +0xf80). Carried as SOLVER is.
- UNDK (8 Nov): shipyard containers fly an UndockPathBehaviour the joiner's load constructs afresh, so the joiner
  restarted the undock a tick late. Two of its qwords hold an embedded object's vtable only sometimes (on other
  containers a float sits there); they ride as an RVA, as the joiner's own heap pointer, or raw.

## The navigation stamps of the first step (11 Nov)

A navigation controller's stamp is written only while the game time is past it and the read bank differs from the
cursor. The gate's walk stamps every batched Agent with the step's own time; an Agent the simulation refreshed during
T (231 of 10,029) is left alone by it. A load leaves every component pending, so the joiner's first BuildCache
republishes everything and asks each object for its transform, stamping every such Agent at T+1. One created ship
then parted in the census's timing root. The hold (native_gate_join_keep_stamps, a join default): in step T+1 alone,
for such controllers the session had neither pending nor under a due specification, the cursor is set to the read
bank around the engine's call and put back after it. The transforms returned are the same, since the transform
getter reads the bank by the global selector.

## The join watch diagnostics (3..10 Nov)

The watch (native_gate_join_watch, off) prints rows for up to eight objects at the saver's capture, the joiner's
admission and the steps after: what the radar's gather reads per level up to the sector, the published poses, both
view blocks, the radar unit. Each sub-dump served one finding above: WATCHRAW (raw object, request, controller, Agent
and command block, steering model, solver hashes), WATCHPCF (transform publications), WATCHRULE and WATCHAIM (a
weapon ruled clear on the joiner only, the aim origin 1.8 ms of travel apart; led to IKV and SHOOT), WATCHREFS and
REFCOUNTS (an escape pod's references, led to RCNT), REFWATCH (hardware write and execution breakpoints on every
thread; the NPC animation slot, the braking distance, a bullet hit point), OBJSAMPLE and NPCSLOT (times a load resets,
led to AGTT and NPCA), LSTN (a carrier's event listeners in another order, led to LSTN), RSTORE, RGNOBJ and RECYF (a
salvage pilot finding no recyclable on the joiner), BAYS (led to BAYF), BUILDP (build processors' busy test), SHIPCODE
(led to CODE), RPRT (a destroyer's model plan re-expressed at a zone change, an ulp apart).

# The capture walk and the joiner (the second half of the old file)

What was found and why the code is the way it is, for the second half of the module: the capture walk and its worker
pool, the sections captured beside the walk, and the joiner's admission of versions 3 to 13. Oldest first.
T is the join's step; the session's save is written at T and the joiner loads it.

## The first joiner sections: NAV, ATTN, KEYS, SHIELD (version 3, 2 Nov)

- The joiner writes a NAV record relative to its own pathing selectors. It never touches the selectors themselves.
- An obstacle probe that is off keeps a due time per process: it is set at the boot with a spread per client and not
  read until the probe is re-armed. The joiner keeps its own; only a probe that is on takes the session's due.
- 25 Dec 2026, MEASURED in a big save with three players: that is not enough. The third player's join was refused
  (`saver_disagree`), though the two worlds were the same. 58 ships had their probe on; the 32 that had had no guidance
  call yet, all far from every player, still had the due their own load drew, another one on each PC. Such a due is
  not carried either: the first call sets it anew (`native_gate_nav_probe_init`), on the joiner as on the others, for
  KEYS tells it which ships had theirs. A second player's join could not show it: one saver compares nothing.
- ATTN writes the attention level `+0x1ec` directly. Calling `SetAttention 0x3d5660` would post a
  ChangedAttentionEvent that the session handled long before T. The levels the first joins had to fix were 2, 3 and 5,
  below 7, where the per-level work of vfunc 688/689 (bodies, per-frame work) is off on both sides.
- `attn_high` counts the fixes that involve level 7 or more. A late join had a zone at 7 on the session for about
  540 ticks before T. At T+1 only the joiner posted `event_object_changed_attention` for its destroyer, and the escorts
  replaced their steering models with fresh splines. That case led to ATTN set (below).
- KEYS fills the joiner's first-call tables, which are armed before its load and empty until its first admitted
  frame. A fixture actor is found by its index and its saved ID.
- SHIELD writes delay, rate and factor and only compares the modifiers' factors (the modifiers are a separate
  object). A shield group read by several records (a ship and its weapons) is checked again after all writes.

## FLIGHT, AGENT, ROUTE, PARAM, DOCK, STEER (versions 5 to 9, early Nov)

- These run in boot phase 3, when no pass runs. A linear model gets the session's spline first, with this process's
  BezierSpline vtable in each segment, then its state.
- A spline vector is written into the joiner's own buffer when it has room. When the load left the vector empty, a
  buffer comes from the engine's allocator with capacity equal to the count: the engine's free derives the size class
  from the capacity.
- The linear model's word `+0x60` is SetState's third argument: the waypoint follower `0xe8c380` passes its waypoint's
  key (`+0x10`). The linear step does not read it. An early test counted 9,999 "other" records: 13 other models and
  9,986 such words. Version 7 carries it as a portable ID in ROUTE's head.
- AGENT: version 7 writes the flags too. The loader left `+0xf33` set on 9,737 Agents whose session's flag was clear.
  The two vector lengths are left to ROUTE, which rebuilds both vectors through the engine.
- ROUTE and STEER rebuild a path vector through X4's own clear and push. Each destroyed entry releases its reference's
  registration and each copied entry registers its own, so reference bookkeeping stays X4's.
- AGTT records once reached the driver unsorted and its reader refused the package; they are sorted with AGENT now.

## SOLVER: session heap pointers (versions 10 and 12, 3 Nov)

- A session heap pointer copied raw crashed a joiner about 640 ticks after T, when it pushed into a vector the JPM
  controllers allocate on demand (a ship's solver `+0x81c8`).
- Version 12: the saver marks each qword that was an address of its own memory, and the joiner keeps its own value
  there. A package before version 12 keeps the joiner's value for every qword that looks like a user address
  (8-aligned, 4 GiB to 2^47).
- 6 Dec: a saver under Wine marks its heap pointers below 4 GiB too.
- 27 Dec: the pointers into X4 go by their 9.00 RVAs. They went as offsets of the saver's own program, which only another
  PC with the same X4.exe can use: between X4 from Steam and from GOG each would have named the bytes beside a table, and
  X4 calls through it at the first step. In 162 solvers of a played session (a Steam X4) each block names the same thirteen
  tables at the same 34 places, all known to the map both ways. A place the saver's or the joiner's map does not know:
  the solver is not applied (`why=shape check=place`, status `solver_unknown=sent/refused`). The bullets' motion in the
  JOIN row goes by the same numbers; there an unknown place counts as one.
- 28 Dec: a place the map knows is not yet a table: the map knows all of X4's code, so the number of another program
  (native Linux's own) could pass, and X4 calls through it. A record must name the very tables the joiner's own solver
  of that ship has, place by place, none more and none less; where there is none yet, behind X4's own making of it.
  Else it is refused whole (`why=shape check=table`, counted in `solver_unknown`, too). A sharing game's turns carry
  the same records.

## GRAV on the joiner (version 11, 2 to 5 Nov)

- The joiner's load builds every active radar unit empty, and passive units only as its scans reach their objects
  (the sector scan `0x10b34c0` makes them through `0x10b2aa0`). One test had 262 of the session's 2,638 at T+1.
  A missing passive unit is made through `0x10b2aa0`, which takes the bucket lock and queues the object's
  UpdateGravidarAccessEvent as the session's scan did.
- `+0x50..+0x5f` hold the live view (`+0x54`) and player view (`+0x58`) states. The radar's apply `0x10abc70` compares
  them with the viewer's flags (`+0xb8`, `+0xb9`) and posts ObjectEntered/LeftLiveView and PlayerView on a change.
  Before they were written, a joiner's first apply posted ObjectEnteredLiveView for the 15 units the session had in
  live view and ObjectEnteredPlayerView for 14 of them. One was a fixture actor, which made a new decision 16 ticks on.
- The Gravidar round-robin cursor is set in the joiner's thread slot with ai_schedule's own expectation, so the frame
  and the pass of T+1 start where the session's do.

## SPLM: the spline flight models (version 12, 3 Nov)

- Layout, from the constructor `0xeb4f40`, the route push `0xebcad0`, the deque grow `0x7be0e0` and clear `0xf1c960`
  and the step `0xeb7230`: deques {proxy, map, map size (a power of two), offset, count} at `+0x70` and `+0x98`, one
  0x50-byte entry per block (`+0` its CompositeSpline<5> or 0, `+0x10..+0x3f` a transform, `+0x40` a word, `+0x44` and
  `+0x45` flags). Embedded CompositeSpline<5> at `+0x158` and `+0x1a8` (0x50 bytes each: vtable, scale `+8`, segments
  `+0x10`, pairs `+0x28`, length/min/max `+0x40`). The request deque is at `+0x428`, its count at `+0x448`.
- Not carried: pointers, the words the constructor leaves unset (`+8`, `+0x18`, `+0x210`, `+0x268`) and `+0x418`, a
  caller's argument kept for a later SetTarget.
- The avoidance cache's contact vector (`+0xf0`, its time `+0x108`) stays the joiner's. A joiner crashed in the cache
  refresh `0xeaf660` on the session's pointers. With its own empty cache and time -1 it refreshes at its first step,
  as the steering models do.
- The joiner rebuilds each deque as the engine's push does: a map of a power of two entries above the count, one block
  per entry, each entry's spline from the engine's allocator with its own vectors (capacity equal to the count).

## ATTN set, states, leave and arrive (7 to 11 Nov)

- `SetAttention 0x3d5660(object, level)` returns at once only when the level equals `+0x1ec` and vfunc 689 (`0x1588`,
  the object's per-level state) equals vfunc 688 (`0x1580`, the state the level needs). Otherwise it writes the level,
  marks the views, runs the class handler vfunc `0x15e8` (bodies, children) and posts a ChangedAttentionEvent (and a
  ChangedAdjacentZoneAttentionEvent when the level crosses 6).
- ATTN's direct write left the state of the load's level. In a test with 1,305 high fixes, a zone and its objects went
  6 to 7; at T+1 the joiner's attention timer ran the whole change and posted the events, and 29 escort ships were one
  step apart. ATTN set makes that change by the native call at the admission, before FLIGHT, STEER and BODY.
- Its events must not reach a listener: PostEvent `0x99a3f0` dispatches an immediate event at once (`0x99c470`), and
  the AI and MD admissions ran before the world's. The calls alone still re-planned the escorts. So SetAttention's two
  PostEvent sites (`0x3d57d5`, `0x3d584b`) are swapped to the boot event hold's thunk, which destroys the event, and
  every due event the calls queued is dropped unless the session had its source and class due at T.
- 10 Nov: on a new-session save, three such calls (a sector and its zones) ran InitPartAnimations and
  InitTextureAnimations for everything inside: 9,119 SequenceControlUnit IDs on the shared route after the runtime ID
  skip, and the ID part of the digest apart from T+1 for good. Those allocations now go on the load list.
- 10 Nov: ATTN's own write marks no view cache, so a bank kept the load's level. After the handover a cluster's
  background (planet, stars) was drawn in every other frame only. SetAttention marks both caches (`0x3d56f1`,
  `0x3d56f8`: bit 0x40 of `+0x11c` and `+0x19c`) and the publish `0x3d49f0` copies it; the joiner now writes both
  banks' level. Display state only.
- ATTN states (9 Nov, off): a Ship's per-level state is a byte (`+0xaf8`) the load sets for the load's level. In step
  T+1 the joiner's first SetAttention of one object (from ConnectTo `0x3d5bb0`, level 1) found the states apart and
  ran `Positional::InitPartAnimations 0x755110`, making two animation units the session made one tick before its save.
  The saver marks records whose state agrees on the session; the joiner makes the native change for those.
- ATTN leave (11 Nov): level 9 is a level of its own for the class handlers (Positional `0x753480`, Ship `0x7d5270`).
  On the way up an object asks AI::NavMeshCache for its interior nav helper (`0x75b3d0 -> 0x1087df0`), on the way down
  the helper is released (vfunc `0x1be8 -> 0x1088050`), and a Ship registers with two more owners (`0x10b2820`,
  `0x10b2d60`, `0x7d76f0`). The per-level state is the same at 8 and 9, so neither check above sees it. A fixture ship
  at 8 on the session came up at 9 in the joiner's load; the direct write left the helper wanted, the joiner built it
  at T+1, the session at T+4, and the nav mesh part of the digest parted for good. A write down from 9 or more is now
  made by the native call from the load's level.
- ATTN arrive (11 Nov), the mirror: a fixture ship and three parts came up at 8 in every joiner's load where the
  session held 9. The ship's physics compound then had 1 child on the joiner and 28 on the session, so level 9 decides
  what a bullet can hit too. With the native call from the load's level: 28 children on both sides, the helper built,
  the digest equal at the handover and four later censuses equal.

## KEEP STAMPS (11 Nov)

On a join through a remote host, one created XS ship's nav refresh time read T on one side and T+1 on the other at the
census of T+1, and every tick after was a mismatch until the next census. The republication of the joiner's first
step wrote a stamp the session's did not. The admission now lists the navigation controllers the gate's walk of T
stamped and that the session does not republish in T+1 itself (no pending flag, no due cache specification of an
ancestor, the latter mirroring BuildCache `0x3d4a80`), and the first step leaves their stamps. Five controllers were
held; the census and stamps of the next three ticks were equal.

## BULLET at the admission (11 Nov, diagnostic)

On a join through a remote host, the session moved 50 bullets in step T+1 and the joiner 49, and a ship's shield
parted there. The admission pairs the joiner's own bullets with the session's by macro and start time (`+0x278`, which
the save writes with 17 digits) and writes one crash-note line per bullet missing, extra or apart. It writes nothing.
The cause was handled by holding the joiner's bullets between its load and the admission.

## HWCF: highway access points (26 Nov)

A highway keeps a vector of junctions (`+0x650`) that its builder appends once at set-up (`0x5f5200` per zone,
station or gate whose projection falls inside the tube) and never refreshes. The route planner takes the access point
nearest a position (`0x5fb040`). The session held its boot's lists and the joiner the lists its load built from the
zones of T: a highway had five points on the session and six on the joiner, a ship's route took the point at 0.685 on
the session and 0.710 on the joiner, and the ship parted about 1,000 ticks later. The joiner rewrites each list before
the runtime ID skip, because a Junction takes a UniverseID and until the skip the joiner's allocations come from its
load list. Extra junctions are destroyed by their destructor, missing ones built by X4's constructor or insert.

## The joiner's extra identities (4 and 5 Dec, diagnostic)

The rows name where the joiner's own created identities sit: each one's root (its highest ancestor that is extra too)
and the root's parent. A test had 354 at T+1: a docking bay, a connection module and an NPC in the samples. The macro
buffer is cleared first because the macro reader writes only the name's bytes; the rows once ran on into stale bytes.

## ANIT and JOIN_EVQT_DIFF (5 Dec)

- JOIN_EVQT_DIFF lists the joiner's pending events against the session's records after EVQT. Two test runs showed the
  joiner asking for a station's nav mesh rebuild 27 ticks after T (its bay's DockingBayFenceStateListener) where the
  session asked 268 ticks after T.
- ANIT: where a source's pending animation ticks differ, the joiner's ticks go with their fence and cockpit listeners,
  and each session tick is made as `0x1169a90` makes it: the listener registered for type 19, the event with the key of
  the state the listener waits for and the part template's name, posted at the session's time. With ANIT and the
  boot hold changes a late join was equal at the handover and in every census for about 8,400 ticks.
- Storage ticks (on since 27 Dec): a ship that goes into a station's store, or comes out of it, holds its bay until the
  animation's tick; the listener's end (`0x116e8e0` store, `0x116e930` retrieve) sets the bay free. The switch
  native_gate_join_storage_ticks was made in December and stayed off, unplayed. Of our late joins two left a tick with
  no known listener (JOIN_ANIT_OTHER listener=0 why=2), and both split: the bay stayed taken at the guest alone.

# More from the first half's comments

Details the old comments of the module's first part held beyond the sections above. Layouts are X4 9.00's.

## HEALTH, POSE and PATH (2 Nov)

- Navigation, dock and unknown controllers are not in POSE; objects of an unknown class are in neither HEALTH nor
  POSE, since the census claims nothing for them.
- PATH: the joiner's own extra Agents are counted, and strict mode refuses them (the first test's joiner had seven
  ships of its own load). The one wake with the skip flag set copies the game time of T into the pathing thread's
  clock and its last wake time, runs no pass and clears the flag, so the pass of T+1 runs with the session's dt.

## STEER's model and UNDK (2 and 8 Nov)

- The steering model's layout, from the constructor, SetState and the step: the Agent `+0x10`; the target transform
  `+0x20..+0x5f`, the target's runtime ID `+0x60` and its class-0x49 ancestor's `+0x80`; the active and default
  behaviours `+0x70`/`+0x78`; the avoidance cache's time `+0x88` and contacts `+0x90`; four timer triples
  `+0xb8..+0x117`; the current and set target `+0x120..+0x1bf` and SetState's time `+0x1c0`; the step's copy of the
  bank `+0x1f0..+0x24f` and its frames `+0x280..+0x2ff`; `+0x300..+0x31f` rewritten at each step's start; the radius,
  its square, ten times it and the two draws `+0x330..+0x343`; the path `+0x360`, its job's next time `+0x378` and the
  async path job `+0x388`. Never written by the constructor, so each process's own: `+0x18`, `+0xb4`, `+0x118`,
  `+0x1c8`, `+0x274..+0x27f`, `+0x344..+0x34f`, `+0x381..+0x387`, `+0x398`.
- UNDK: the joiner's load constructs the undock behaviour with its start values and its embedded objects' vtables
  zero, where the session's is in the middle of an undock (an ID, progress words, two vectors, two transforms).

## SOLVER and AGTT (2 and 5 Nov)

- The joiner gets its Agent's solver through X4's own prepare call when it has none (no draw, no event; it writes
  only into the solver) and overwrites every byte with the session's. The bytes the constructor leaves unset come
  along: nothing reads them, and a field the constructor skips and a later step sets is kept.
- AGTT's records are read from the Agent AGENT has just pushed: a lookup by portable ID during the capture, before
  the ID list is sorted, found other Agents.

## The radar's layouts: GRAV and GRAVQ (2 and 3 Nov)

- The Gravidar has 256 buckets, each with a lock and a tree of units. An AI::ActiveGravidarUnit (0xc8 bytes) holds
  the owner's runtime ID, its lock, the class word and radar factor, the primary and second contact vectors (runtime
  IDs, sorted), pointers to two more, the last scan, the next due, the last has_scanned post and the flags; an
  AI::GravidarUnit is its first 0x68 bytes. The Gravidar thread is idle at the boundary; the locks only make that
  certain.
- GRAVQ: a unit's scan posts a 0x18-byte GravidarHasScannedEvent into the worker's std::list (a 0x40-byte node: next,
  prev, kind 3, the source's runtime ID, the event, the post time). The publish at the top of the next frame splices
  the list into U::g_EventCommandQueue, which the event system's flush delivers.

## Event and listener layouts: EVQ, LSTN (3 and 8 Nov)

- EVQ: a source's own event tree, made on demand, holds nodes keyed by time with the event; the global event source
  schedule holds nodes keyed by (time, source).
- LSTN: an event source keeps a vector of 0x28-byte entries {type, vector of listeners} sorted by type, which the
  append adds to and DeliverEvent walks in order. AddScriptListener also keeps a tree of (type, listener) and the
  listener's sources.

## View flags and the view switches (4 to 10 Nov)

- PropagateCacheFlags republishes a view's part only while the view's word holds its bit (1 the cached parent from
  the live one, 2 the children, 8 the pose, 0x40 the attention), and clears the bit where the live flags hold it. A
  load leaves the current view's words pending. With only some bits taken from the session, a joiner refreshed an
  object's cached parent at its zone change but not its pose, so its radar position was the new zone plus the old
  pose.
- A joiner's window alternated two camera views after its STOP while ordinary clients' did not. A bank written
  settled that X4 does not republish would alternate once the gate stops; native_gate_join_view_skip leaves each
  kind of view write out to test that.
- VIEWL: the four listener slots are ObjectEnteredLiveView (it registers the object with the live view manager and
  sets the live flag), its leave, ObjectEnteredPlayerView (it sets the player view flag) and its leave. The joiner's
  flags were clear where the session's were set, the slot ships' alike.

## NPC slots and the salvage search (5 and 18 Nov, diagnostic)

- NPC Move skips its whole behaviour block, its stamp included, while the NPC's `+0x5a0` is null. A slot ship's
  pilot held a pointer there on the session and none on the joiner; this led to NPCA.
- The salvage search first walks a region's own object list (by distance, through the published pose), then its
  fields; the region manager's store is searched only at sector attention 5 or more; with nothing found it spawns a
  recyclable. A region field's spawned-object list is a sentinel list.

# The saver's capture beside the walk (session/join/join_world/capture/)

What was found, and why the code is so, for the parts in `session/join/join_world/capture/`: the version 13
sections captured beside the object walk, their admissions where they sit there, and the saver's capture walk and
worker pool. "T" is the step the session saved at; the joiner is admitted at T and
steps T+1 with the session. Oldest first within each section.

## Weapons: SHOOT, ATTK (3 and 9 Nov)

- SHOOT and ATTK carry only what the save's four decimals change. Of 330,224 destructibles 329,857 had their three
  attack times at -1, which the save holds exactly; of 121,464 weapons 971 had a last shot time the save could not
  hold. A record is captured only where a time is not exact.
- ATTK's second kind (24 Dec), a ship's evasion: how far the guns' aim at a ship is off. X4 raises it while somebody
  fires at the player's ship (0.8 a shot, at most 7, or 8 for some ships) and takes 0.5 a second off again. Neither
  X4's save nor the package had it: a load starts at 1.0 with no time, so for up to 14 seconds after a join into a
  fight the joiner's guns aimed at that ship elsewhere than everybody else's. Found by reading. A row holds the time
  and the value of every ship somebody has aimed at; packages without such rows stay readable.
- ATTK's third and fourth kind (24 Dec), what a gun's controller chose. The guns of a small or medium ship hold a list
  of up to about 90 targets, often one battleship and every turret, shield and engine on it, and keep the one they
  chose while it can be hit (controller +0xc0). X4's save has the list and the first target, not the chosen one, and
  SHOOT did not carry it: a fresh joiner's gun takes the first of the list, which is the ship's middle. In a join into
  a battle six guns of two corvettes fired in the joiner's first step that had been silent in the session for 6 to 60
  seconds, and the step was apart. The two target choices as the cause is read from X4's code and the package, not yet
  played. A big ship's gun aims beside its target's middle, at a point found when its target is set (controller
  +0xa0, four floats); a load leaves 0. Each gun with such a controller has a row, "none chosen" too, so the joiner's
  gun ends in the session's state either way. Status: guns=.
- ATTK's fifth kind (24 Dec), who shot at a player lately. A gun that has the player's ship in its line of fire raises
  the ship's evasion (0x7e6a50), but one shooter only once in a while: the player's object keeps a list at +0x73c0, an
  XLib map from the shooter's runtime ID to the game time until which it does not count again (the wait is a value of
  X4's config, +0x1f8). No save has it. MEASURED in gk4 (a join into a battle, player 1 flying by hand): everything
  equal at T+1, the ship's evasion raised at the joiner at T+8 and not at the host, 41 guns aim apart from there on and
  the motion is apart at T+107. That the empty list is the cause is read from X4's code, not yet played. The joiner's
  own entries are made past (X4 takes them out itself) and the session's go in as X4 puts them. Behind the list, at
  +0x7400, stands when X4 last cleaned it: -1.0 in a new player, and with that a player on foot loses the whole list at
  its next Move, so it becomes 0.0 when a shooter goes in. Status: noticed=.
- ATTK's sixth kind (24 Dec), what a gun goes on from. A gun with several barrels fires from them in turn: weapon
  +0x2e8 is the barrel of its last shot, +0x2f0 the next one, and 0x7c6ed0 moves both on after each shot. X4's save
  (0x812fe0) has neither, so after a load every gun starts at its first barrel. MEASURED in lj-fight3a (a join while
  player 1 fought three ships): in the joiner's first step player 1's gun fired from a point 0.5 m beside the host's
  with its joints equal, and every aim of that gun after it was a hair off. The row also has weapon +0x354, 1 once the
  gun has said that it aims: 0x81c580 posts "started aiming" to the gun and to its ship when it is 0, so a joiner's guns
  said it again. No class of X4's reacts to it (slots 482 and 483 are empty everywhere); it is state a load loses, no
  more. The joiner's own guns start over first; a row is there only for a gun that has fired or aims. Status: barrel=.
- The shoot controller's flag byte (+0x84) is a bit set, not a bool: one ship's guns held 0x47. It is written back
  as read.
- shoot_far (9 Nov, on in play sessions with joinable slots): the weapon load delivers an AmmoChangedEvent at once.
  Its reset sets the weapon's last shot time from the load's clock (now less the macro's value), and also the
  controller's word +0x38, the clip and the macro's effect group. The load's own read of the saved last shot time
  repairs the time, but for an engaging gun the reset's time is what the admission sees. SHOOT counted it as far
  and left it, and the joiner's gun held fire: the session's weapon fired a projectile a step after T, the joiner's
  none. The joiner has not stepped at the admission, so the session's time is the gun's, and shoot_far writes it.
- A diagnostic counts SHOOT's records whose controller the joiner lacked at the admission and has after T+1 and T+2.

## View caches: LIVEF, SPEC, NAVC (3 and 4 Nov)

- LIVEF (3 Nov): the live publication bit 0x20 the session holds from an earlier setup. A load computes it afresh
  through the class's slot 646 (U::Positional's own, replicated here by reads of the object, its macro and its
  container). LIVEF lists the objects where the session's bit is not what the setup computes now.
- SPEC (3..4 Nov): the view cache specification entries. The session's BuildCache refreshed one object every step
  through its sector's entry (kind 2, truncated at its zone); the joiner's zone passed no flags. The sector's
  entries are added by Sector::vfunc701 at an attention change, which ATTN's direct write does not run. A missing
  entry is added through AddCacheSpecification (0x3d5180), which keeps the subtree counts up the parent chain, then
  written as the others. Only entries without an interval are carried (the engine draws a phase for one with an
  interval), and not the one-shot kind 7. Only engine components take the add: the Linux gate has no entry for it.
- NAVC (4 Nov): the navigation controllers' cached transform and velocity, which the load overwrites with the
  save's pose.

## Skeleton joints: IKV (5 Nov)

The weapon frames the request check aims from differed on the joiner from T+1: the rest pose there, the gimbals
tracking on the session. The frame slot takes the bone transform of the weapon's skeleton, evaluated at the thread
time. The skeleton (container +0x48) holds a vector of groups, each an array of 0x680-byte joints with their vbtable
and U::IKValue at +0x678. A joint moves toward a target at a limited rate, driven by the weapon's aim: +0x08 the
value, +0x10 the time (a double), +0x18 the rate, +0x1c the target. A dump of every joint of one ship and its weapons
showed the session's two clients equal byte for byte, and the joiner's different only in those four words: the load
leaves every joint at value 0, rate 0 and the time of the load. IKV carries those 24 bytes of every joint of every
object with a skeleton. The admission writes them where the joiner's skeleton has the same joint (same group, index
and vbtable). The walk refuses a skeleton of a shape it does not know before it visits anything, and the status
lists the first few refusals with the reason.

## Part animations: ANIS and ANIL (10 Nov)

- A sequence: an object's container (+0x208) holds an array of 0x90-byte sequences, one per animated part, indexed
  by the part template's +0xe2 (Positional::InitPartAnimations). +0x08 the start time of the first queued stage,
  +0x10 a small vector of stage pointers (inline while its capacity +0x30 is 4, the count +0x38; a stage is a
  0x100-byte entry of the template's array, its length a float at +0xa0), +0x50 its
  U::Animation::SequenceControlUnit (the unit's +0x08 points back), +0x60/+0x68 a cache (stage, time; -1.0: none),
  +0x70 a word the start setter clears with the start, +0x78/+0x80 an offset and a limit, +0x88 flags (bit 0:
  made). A stage's and a state's first word is a key, a hash of its name.
- A save keeps the unit's state and no time. A load's unit queues the state's stage with the start at the load's
  time (less a phase drawn from the owner's ID for some states), so a sequence the session started before T runs
  from another time on the joiner. The TriggerAnimationEvent handler posts U::AnimationTickedEvent at now plus the
  remaining time: two docking bays of one wharf finished at 736 and 742 on the session and at 749 on the joiner, and
  the nav mesh of their dock area was regenerated one tick after each.
- ANIS carries, per made sequence with a unit, the start, +0x78, +0x80 and what identifies its queue: the count,
  the first stage's key and a signature of every stage's key. A stage's length is filled when its animation data is
  there and differed between the sides for 3,057 sequences, so it is no part of the identity.
- The state (native_gate_join_anis_state): a unit is a state machine. +0x28 its state, +0x30 the state to enter
  next, +0x38 the list of its states, +0x40..+0x48 the listeners waiting for a state (U::Animation::*StateListener,
  0x28 bytes: an EventListener with its own runtime ID, a component's ID and a flag), put there through the unit's
  vtable +0x58. X4's state setter queues the state's stage (on restart: the queue emptied, the start now), schedules
  the ticked event for the listeners waiting for it and registers the unit for the events of the state's
  transitions. The unit's import of a save takes the unit off the owner's events, then calls the setter with
  restart; it sets the next state directly.
- A ship docking at T: its save says cockpit_closed for the four cockpit parts and holds the events of the
  docking's end. The session's cockpit unit had a CockpitStateListener waiting (Ship::vfunc1147 makes one with the
  event it posts). When the trigger opened the cockpit the listener got its ticked event and asked for the nav
  rebuild of the ship and of its dock area, on the session only: the first digest mismatch. The joiner's load made
  no listener, had the cockpit open at T (the load treats the ship as docked) and the landing gear's queue at its
  last stage.
- With the option the admission gives a unit whose state, next state or queue differs the session's: the state
  through X4's two calls as its import makes them (their IDs on the load list), then the queue's stages by key from
  the sequence's template (at most eight: the queue emptied and filled through X4's own append, which grows it past
  the four inline places; one eight-player join had 28 queues of five stages), the next state, bit 2 of the flags
  and the times. A unit without a state on both sides takes the queue alone. Where the session's unit has listeners
  waiting and the joiner's none, it makes them (ANIL: class, flag, the component by portable ID; the two classes
  whose constructor is (this, component, flag): Cockpit and DockingBayFence) and puts them into the unit as X4 does.

## Object state a load resets: RCNT, ECOS, TRDN, NPCA, CODE, ENGR (5..20 Nov)

- RCNT (5 Nov): a ship the session created and docked held two more references (+0x40) on the joiner than on the
  session, from the load on: references the load takes that a live docking does not. The joiner never dropped them,
  so such a ship, once destroyed, was never deleted there (the session deleted it in the next step) and its radar
  contacts lingered: the small ships near an escape pod moved apart. Ships and bays were not enough (the escape pods'
  U::Computer pilots outlived theirs on the joiner too), so every created object is carried: any object with a
  portable ID whose top bit says the session created it and whose vtable lies in the image. The admission lowers a
  joiner's count to the session's where it is 1..4 higher (an interlocked add, never to zero: the session's count is
  at least 1); a lower count is kept, since added references only delay a deletion. An experiment: a load holder
  that released its reference after this would free the object early. (24 Dec: one did; no count is written any more,
  see "RCNT writes no count any more".)
- ECOS (5 Nov): a load sets a container's next economy run (+0xa38) from its saved last one (+0xa40) plus a base and
  a spread less a keyed draw (Container::Import; determinism/random/economy_load.h), where the session's came from
  its own economy update's draw. The package carried neither, so a container whose economy ran during the session
  ran it at another time on the joiner, and its trade offers with it: a trader's order stepped a tick late on the
  joiner, and one trade search drew 4 times on the session and 6 on the joiner. Both doubles of every station,
  build storage and ship are carried.
- TRDN (5 Nov): UpdateTradeOffers rebuilds a container's offers only when its next update time (+0x928) is due. The
  save does not hold that time and a load leaves -1, so the first trade query on the joiner rebuilt a station's offers
  that the session would not touch for 88 s, the cargo updates followed, and the script found other offers.
- NPCA (5 Nov, off): an NPC's active flag (+0x370) is evaluated only when its attention changes. On the rising edge X4
  creates its animation state (+0x5a0) and stamps +0x5b0, +0x5b8, +0x5c0 with the time and +0x5d8 with the time and a
  thread draw. NPC Move runs its behaviour block (the stamp, the idle timing, thread draws) only with an animation
  state. The session activated the slot pilots at its own load and kept the flag; the joiner's load evaluates them
  at attention 9, where activation needs 11 or the ship's own flag, so they stayed inactive without an animation
  state (7 of 11,734 NPCs held one on the session, 5 on the joiner). The created pilots were active on both sides
  with the joiner's load time as their stamps. The admission makes a missing state with X4's own call (no draw),
  then writes the flag and the stamps; the animation's index after it is counted.
- NPCA on by default (24 Dec): a late join on a busy save parted some 690 steps after the join. The session had nine
  people aboard player 1's large ship with an animation state and an idle timer due within 0.8 s; the package carried
  them, the admission left them out. A person draws once in 0.9 to 1.0 s inside its ship's Move, on the ship's own
  keyed word: the ship drew in 147 of 480 steps on the session and in 7 on the joiner, and what the ship draws later
  in the same step (the next refresh of its flight parameters) came out differently. The people of a ship no player is
  aboard have no animation state, so a save with player 1 in a small ship does not show it.
- CODE (5 Nov): X4's object codes ("ABC-123") come from a global counter, wrapped at 2^24 and advanced for every new
  code, mixed with the game's code seed. A code seeds more than its name: a ship's vfunc hashes it (FNV-1a) and the
  job quota draws from that hash. After the same first spawn the linked jobs' quotas were 2 and 1 on the session, 1
  and 0 on the joiner: two job ships more and another order. The load starts the counter at 0.
- CODE and the resume (7 Nov): the in-window resume rebuilds the slots' players, seats and modules on the joiner,
  objects the session made at its window start before T, whose codes the session's counter already counts. Every
  ship created after T had another code on the joiner (173 of 501; the 328 made before T equal), and a mining
  fleet's subordinate jobs built four ships more on the joiner. With CODE on the counter is held over the resume.
- ENGR (5 Nov): a destroyer's braking distance at a boost refresh was 1337.98 on the session and 1394.08 on the
  joiner, every input equal but the boost term, which divides by the engine's boost factor (+0x2f8: 4.056 against
  3.576). X4 integrates that factor toward its target at a macro rate over now minus the stamp +0x2f0, then stamps
  now. Before the refresh the factor was 1.0 on both sides, the stamp the ramp's last update on the session and T on
  the joiner (the load's stamp). The stamp belongs to the unintegrated value, so it is carried: a past event's
  stamp, not the base time of a value the save writes as of T.
- ENGR travel (20 Nov): the travel drive ramps the same way. The engine parameter refresh moves the travel factor
  (+0x330) toward its target over now minus +0x338 and stamps now; a fresh engine's stamp makes the first refresh
  stamp without integrating. The save writes the factor as of T and no stamp. Of 26 ships in travel at a join, one's
  factor was 3.37 on the session four ticks later (its first refresh integrated the seconds since its last) and
  8.73 on the joiner, and the world digest parted a tick after T. The record carries the travel stamp and factor.

## Weapons and bays: TURT, BAYF (5 Dec)

- TURT: a ship's update walks its weapons and turrets; a weapon's next weapon-mode update (+0x360) returns while it
  lies ahead and is otherwise set to now + 1 + a draw from the thread's word. The save keeps no such time, so a
  joiner's weapons start with the time they were built with and fall due on other ticks: at tick 1 of a loaded save
  every turret's time already differed. determinism/random/turret_boot.h holds the boot's updates; TURT the join's.
- BAYF: a docking bay's flag (+0x36c) is set where an undock is granted, cleared and set again when a ship docks
  into the bay, and asked by the undock queue before it takes a queued ship for the bay. The save writes only the
  bay's state and a load leaves every flag at 1; 29 of 56,336 bays were 0 on the session, every other field equal.
  The joiner's undock queue parted: a script's undock request granted at once on the session and queued on the
  joiner, and a carrier's queued fighter cleared to a pad at T+1 on the joiner only.

## Wreck parts: SMOV (5 Dec)

- The one object of 532,525 apart at a join's T+1 was the engine of a drifting laser tower wreck (state "wreck",
  drifting under a U::LinearDecelerationController; the only such wreck among the save's 1,365 laser towers). On the
  session the engine held a U::StaticMovementController, as its cockpit and weapon did. The save writes the engine
  with a default offset only, and the joiner's load left it without a controller, the cockpit and weapon with
  theirs. The nav mesh part of the digest followed from T+28. A laser tower deployed during the session is the same:
  towers built during the session hold a static controller on their static engine, a load gives none.
- The capture takes every object whose controller is static and that is an engine (about 21,500) or a part under a
  parent whose controller is a linear deceleration, with the controller's transform (+0x10, 64 bytes).
- Where the joiner's object has none, the admission builds one as X4's constructor does: 0x60 bytes from SMem aligned
  16, the vbtable at +8 and the vtables of the class and its virtual base in the constructor's order, the transform
  at +0x10..+0x4f. It hands it to the object's own setter (vtable slot 0x19e8, called with the controller, 1, 0).
  Pins: the allocator's head and the constructor (its stores of the same vtables).
- X4's setter destroys a static controller at the identity (position zero, rotation the identity): the part keeps
  none. The session's wreck engine holds one all the same, made before the wreck set its transform. So the
  controller goes in with its position x at 1e-20 where it is 0, and the session's transform is written into it
  right after.
- Even with the nudge the controller stayed unset: while the game runs, the setter refuses a part whose +0xd0 is set,
  as a load's own installs never are (its checks are off then), and the wreck engine's controller dates from before
  the wreck. So +0xd0 goes to 0 around the call, on the main thread at the admission, and back right after.

## Stations and steering solvers: BNDS, OMGS (6..8 Nov)

- BNDS (6 Nov): an AI script parks a ship at the station's size / 2 + its own size * 2.5 from the station. One
  station's radius was 3531.08252 on the session and 3531.08276 on the joiner, so a move point was an ulp apart and
  the ship's position followed. A station's size (its vfunc 0x14b0: station +0xc90) comes from bounding structs at
  +0xc90, +0xcc0 and +0xcf0 (0x30 bytes each: centre, extents with w 1, radius +0x20, then three words), which the
  session grew module by module and the joiner's load rebuilt in one pass: 819 of 855 stations were an ulp or more
  apart in centre, extents or radius. The three words after each radius differ between two session clients too
  (per process) and are not carried.
- BNDS (7 Nov): a later split was a large ship's route whose two inner nodes the joiner's route calculator placed
  1..4 ulps off. Every input the request and the calculator read was equal except the stations' box at +0xd20, 1..64
  ulps apart: the calculator's obstacle volume takes it. A station holds five such structs (+0xc60, +0xc90, +0xcc0,
  +0xcf0, +0xd20; the reset fills them from the macro, +0xd20 a copy of +0xc90, and the growth paths widen each) and
  six floats at +0xd50 (-1 at the reset, widened there too). The record carries all five structs, the first three
  in their old places, and the six floats.
- OMGS (6 Nov): a lead pursuit's steer call reads a vector through the Agent's motion block from a
  JPM::OmegaSwitched<JPVec3,double,MapCTC,3,20>, built inside a JPM::Motion; a second one sits further on. Its getter
  recomputes each axis lazily from the axis block, four MapCTC tables per axis (cached on their key within 1.19e-7)
  and a reversal gate on a 0.001 threshold: history. On one joiner axis 1 had not run its computed part since the
  reset where the session and a calm joiner had, and the vector it returned parted by 0.03; the lead pursuit turned
  that into the ship's track.
- The object's data holds doubles, counters and flags, no pointers (its constructors store constants), so the capture
  takes it raw. Never written, so heap residue on every client: each axis sub-object's +0x130..+0x13f and padding, and
  the data block's padding; masked (0 in the record, not written).
- OMGS vectors (8 Nov): one pointer field after all: each sub-object's std::vector<double> (begin +0x168, end +0x170,
  capacity +0x178; its push_back from the recompute is the only vector access among the object's 200 vfuncs). The
  first raw write put the session's heap pointers there and the joiner crashed writing through them. The record
  keeps the saver's triple as captured; the admission never writes it raw. An empty session vector (every one seen)
  empties the joiner's (its end set to its begin); a non-empty one cannot be carried, since its elements live in the
  saver's heap, and the joiner's is left.

## Space reservations: RESV (6 Nov)

Zone::GetSafePos adds each space reservation's stored box to its solver's boxes; X4's walk takes the tree at zone
+0x3b0 and appends each node's box. On the joiner those boxes differed in their rotation rows (1..8 ulps) and w
lanes, the positions equal, so the safe positions from about 40 s after the join came out 1..3 ulps apart. The
session computed the boxes when the ships reserved; the joiner's load imports each node with a zeroed box, identity
rows and expiry -1 (U::Zone::ImportReservation), refilled from its own state. The tree: the header at zone +0x3b0 (a
node: +0 parent, +8 left, +0x10 right; the header's +8 the root), the leftmost node at +0x3d0, the count +0x3d8; a
node's key is the owner's runtime ID (+0x20) and an index (+0x28), its box +0x30..+0x9f, its expiry +0xa0 (X4 drops
nodes past it). The record carries every box raw and its expiry, by the zone's and the owner's portable IDs and the
index.

## The zone reference table: ZREF (17 Nov)

- A join about 100 s into a test world differed from the session in the census's world part from its first tick, and
  at the handover in the runtime IDs. Thousands of ticks later the session's save still held two or three empty
  temporary zones of the join save that the joiner's did not: at their kill checks the session kept them and the
  joiner removed them.
- A temporary zone's kill check keeps an empty zone while the zone reference table holds a count for it, or a time
  less than a hold ago. The table is one tree for the process (the header in the image: +8 the root, +0x20 the
  leftmost node, +0x28 the size; a node: +0 parent, +8 left, +0x10 right, +0x20 the zone's ID, +0x28 the count, +0x30
  the time), under a critical section. X4's add finds or inserts a node, adds one to the count and stamps now; its
  release subtracts one and stamps now, and does nothing for a zone without a node.
- No save holds it: a load builds its own from what it imports. A live pair showed the session with 1,346 entries and
  their own times, the joiner with 622, all stamped with its load; after the handover 25 of 891 common zones had other
  counts. The states the other sections write into the joiner's objects bring no references with them, though their
  holders give them back later.
- The admission makes an entry the joiner lacks with X4's own add, which takes the lock again on the same thread, and
  sets it; an entry it has takes the session's time, and the session's count when that is higher. A count is never
  lowered: a count stands for holders that keep a plain pointer to the zone, the joiner's load may have made holders
  the session does not have, and a zone removed under one of them would leave that pointer behind. A joiner with the
  first form, which wrote the session's count whatever its own, stopped 470 ticks after its join in a script's walk
  over a list that held an object already gone: not shown to come from this, and not to be risked.

**The region cells' holds (25 Dec).** A late join into a running battle kept step for 3,500 steps, then the motion part
of the check differed on every 64th step, with every ship equal: the joiner had one empty temporary zone more. The
session's zone had been held by one cell of X4's region store (a store keeps the zone of each of its cells and takes one
hold in this table for it). The package brought that count over, the joiner's first region run filled its own cells and
took the holds again, and when the players had flown on each cell let go once: the session's zone went to 0 and died, the
joiner's stayed at 1. Counted in that package: 60 or so such holds, nearly all in the players' sector, and 58 cells filled
by the joiner. Now the capture leaves the cells' holds out, a zone that only cells hold is recorded with minus their
number, and the joiner lends such a zone one hold until its first region run has ended. The record's form is the same.
Status `zref_cells=` (left out, the joiner's own cells', lent, given back, zones
the joiner's cells hold more or less often than the session's: must be 0). Tests only, not played. While the join's world
part is Rust this is not there yet.

## NPC connections: CONN (7 Nov)

Three minelayers waiting in their jobs' lists at T launched 44 ticks late on the joiner. The NPC state machine's
pilot entry walks a pilot to its post unless the NPC is controlled, and the NPC's test behind it wants its connection
of kind 2 (the save's room position) connected to its controllable's control post. The joiner's load creates both
U::Connections with the session's IDs but leaves such a waiting ship's pairs unconnected; X4's connect creates the
two and sets each one's partner to the other. A component's connections hang off +0xc0: 0x18-byte buckets by kind,
each a std::list whose nodes embed a U::Connection at +0x10 (+8 its ID, +0x10 the partner connection, +0x18 the
owner component, +0x20 its template). The record maps (owner, ID) to (partner's owner, partner's ID); the admission
only fills a null partner, and counts another partner as a conflict and the NPC connections still without one.

## Pending warps: WARP (7 Nov)

- In a late join a small ship entered a gate at T, its EnteredGateEvent and WarpEvent due at T+1. The save writes
  the warp's destination as an offset with the position in 17 digits and a yaw of 180, so the joiner's event, rebuilt
  from the angle, held a rotation whose near-zero lanes were float sin(pi) (8.742278e-8) where the session's (the
  arrival gate's own rotation) were -2.38e-8. The ship arrived turned by an ulp and its motion parted from T+1: the
  only object the census at T+1 found apart.
- U::WarpEvent: +0x18 the zone's runtime ID, +0x20 a 0x40-byte copy of the destination transform, +0x28 a 0x40-byte
  descriptor, +0x30/+0x31 flags. An event source is its component, with its own event tree (per node the due time
  and the event).
- At first one warp was missing on the joiner: it was due at T's game time, so the joiner's boot event hold had
  swapped it in the source's tree for a stand-in and kept it until the admission's repost. A source's places are
  therefore its held warps first (its earliest, due at or before T), then the warps still in its tree.

## Script listeners: LSTN (8 Nov)

An event source's listeners for one event type sit in its +0x28 table (0x28-byte entries {type, vector of
listeners}, sorted by type) in registration order, and DeliverEvent hands an event to them in that order. The session
built the order over time; the joiner's load registers every script's listeners anew in its own order. A carrier's
defence NPC held its escort pilots' script contexts for ObjectSignalled in one order on the session and ascending on
the joiner, and the first handler of a dock approach signal took the dock slot. AddScriptListener also keeps a tree of
(type, listener) and the listener's own sources (SRCS). The saver records every vector of a keyed source with at
least two script listeners (an AIScriptContext or AICallStackContext with a keyed owner), each listener as (kind,
owner's portable ID, script hash); a listener without a key is flagged. The joiner keys its own vector the same way
and writes the listeners both sides key alike, each key once, into the session's relative order in the slots they
hold; others stay. A key twice on either side leaves the group as it is.

## A listener's sources: SRCS (8 Nov)

A listener keeps the sources it is registered on at +0x10: a vector of 0x50-byte entries {source, a 0x232-type bit
set} sorted by source. X4's append adds the listener to a source's type vector and sets the type's bit in the
listener's entry for the source; its drop erases the listener from every type vector of the source and its entry;
an unregister walks that list. (AddSource's own list is empty for every script context.) A script that listens on its
ship's sector keeps the sector of its start: the session's pilot heard its old sector's signal after its jump into
another, while the joiner's load had registered it on the new sector, whose signal came 13 ticks later. The saver
records each keyed script context's keyed sources by portable ID. The joiner moves a context whose sources differ by
exactly one (the session's S, its own S'): it registers the context on S for every type of its S' entry, as the
engine's registrations do (the source's refusal slot first, the pending listener changes flushed, the type's vector
created), and drops it from S', before LSTN orders the vectors. Components' sources follow the component tree, so only
script contexts are recorded. A source's vectors repeat a listener once per event type: collecting them whole
overran the record limit, so the listeners are gathered through a pointer set.

## Region fields' objects: FOBJ (8 and 18 Nov)

- A region's fields (U::Region +0x288, a vector of field pointers) keep the objects they spawned in a std::list at
  field +0x90 (a sentinel node; node +0 next, +8 prev, +0x10 the object; the size +0x98). The salvage search
  (FindRegionObjectWithYieldInSectorAction) walks a region's own objects, then its fields, and finds a recyclable only
  through those lists; otherwise it spawns one through the field. A load leaves every list empty: one region's four
  fields held one object each on the session and none on the joiner. A tug's search then spawned a recyclable on the
  joiner alone, its object code shifted every later one, and the job quotas drawn from codes parted the world some
  270 ticks later.
- The saver records every list in order (region, field index, place, the object's portable ID; an object without
  one flagged). The joiner appends the session's objects to a list it holds empty (nodes from SMem::Allocate, as
  std::list's), leaves an equal one, and counts any other.
- 18 Nov: an entry is a counted reference (the count at the object's +0x40, as a view's cached parent). The field's
  pass drops an entry whose object has no parent any more and gives its reference back, so a salvaged recyclable stays
  readable for the walks until that pass. The first form stored the bare pointer. A late joiner stopped 322 and 560
  ticks after its handover, once in the salvage search's walk over such a list whose object's first word was 0xb, once
  at an address outside the image; it fitted two earlier stops too. The object went with its last counted owner while
  the list still named it, and each entry the pass dropped gave back a reference nobody had taken, on an object other
  owners still used. The insertion now takes the reference as the engine does.

## Processing modules and resource needs: PMOD, NEED (18 Nov)

- PMOD: a U::ProcessingModule (a scrap works) is updated by X4: nothing while its due time (+0x390) lies ahead, else
  the due time moves on by the macro's interval and the module works (what the time since its last work +0x398
  yields; the state +0x3bc and its time +0x3c0). The save holds the last time and the state, neither the due time nor
  the state's time, so a loaded module is due at once. Both clients' saves 67 ticks after a join showed the five
  stations' scrap works with a last time of 190.42 on the session and 209.89 (two seconds after the load) on the
  joiner. From there the joiner's stations yielded their wares at other ticks; the census hashes no cargo, and about
  4,980 ticks after the join one trader found a trade on the session only.
- NEED: a U::Container keeps what it needs of each resource in two ware maps (+0x940, +0x948), made by X4 (with a
  horizon in seconds from the game's parameters) the first time something asks, and a byte +0x931 that says they are
  up to date; whatever changes the inputs clears the byte and leaves the maps. No save holds them. Container::Update
  brings a container up to the game time whenever something asks: it first settles the build shortages (a ware of the
  build's resources stays in the shortage list while the first map says it is wanted; without a map the list is
  emptied) and only then, the byte clear, makes the maps. So the first question after a load empties the shortage list
  and the next fills it again with the time of that moment, while the session's containers keep theirs. Five resupply
  ships and a station had lost their shortages on the joiner; the maps of 920 stations were unset there. The shortages
  price the buy offers, and a trader's search differed about 5,500 ticks after the join.
- A map: +0x20 capacity (2: the two entries inline at +0, else a pointer at +0), +0x28 count; a 16-byte entry encodes
  the ware as its own address xor the first qword and the amount as the low dword of that qword without bit 31 xor the
  dword at +8; a ware's ID is the std::string at +0x10, recorded by its FNV-1a hash. Where the session had the first
  map and the joiner none, the engine's own call makes the joiner's maps; with the same wares in both maps, the amounts
  and the byte take the session's (a session map left from before its inputs changed is that, not what the joiner
  computes). A container is any object whose vtable holds Container's function in slot 1103, which no class
  overrides.

## Accounts, children, dock doors: ACCT, KIDS, DOOR (18 Nov)

- ACCT: a U::Container trades on an account: a handle at +0x700 (the accounts' table in the image) and a byte +0x708
  that says the account is its own. A ship or build storage the game makes while it runs takes its faction's account;
  a loaded one that does not own its account has the default handle 1, whatever it had when the save was written.
  Read from both clients thousands of ticks after a join: 721 ships and build storages on their faction's account on
  the session, 173 on the joiner (those made after its load); each faction's handle the same on both. The trade code
  makes a deal's money virtual when both sides' accounts are one: a miner made during the session that sells to a
  station of the save is paid on the session and not on the joiner, the station's reference price counts the paid
  deal alone, and budgets and trade searches part (two stations' counts one apart 88 ticks after a join; thirteen
  trade orders with the virtual money flags on the joiner only later). The joiner takes the handle only where it
  names an account of its own table: the index is the handle's low 18 bits less one, in eight blocks of 0x8000 in
  groups of three, with each entry's generation and used bit beside it; the handle's bits 18..30 are the generation.
  JOIN_ACCT_RESOLVE names X4's own resolve, which the test mirrors; it is not called.
- KIDS: an object keeps its children by class in a table at +0xa8 (0x20-byte buckets {begin, end, capacity, count} of
  child pointers), in the order they were attached. A ship the game builds while it runs attaches its parts in the
  build's order; the same ship loaded from a save attaches them in the save's order. One ship's weapons were laser,
  laser, torpedo launcher, laser, laser on the session and four lasers then the launcher on the joiner; 781 of 33,296
  buckets with two or more children were in another order, all on ships, in buckets 0 and 5. Stock scripts read the
  order: the fighter attack script keeps its torpedo flag only when the LAST operational weapon is a torpedo
  launcher. On the session that ship fired a torpedo and its target answered with a flare; on the joiner neither. The
  joiner writes the session's order into the bucket and to the same children in the object's two lists of all
  children (+0xf0, +0x170); a bucket made of the save alone has the same order after a load and is not recorded.
- DOOR: a U::Container sets its dock doors up once (a map at +0x9d0 of its doors, then the byte +0x9c9 = 1) and takes
  them down again (the byte 0) as a state of the container changes (vtable slot 143); the doors' opening (the map's
  close time, saved as the dock doors' close time) asks the byte first. The byte is not saved, and the load calls the
  set-up for every container. A ship the game builds while it runs out of that state has the byte 0 on the session and
  1 on a joiner, so its doors opened at a trade on the joiner alone: the one object whose census differed was the
  storage module of a medium ship the session made, and later saves held a dock door close time on seven small and
  medium ships on the joiner only.
- DOOR map: an entry stands for a door that is open or closing and goes when the door is shut, so a session's map is
  mostly empty, while a load's set-up puts an entry in for the container's own doors (one entry, keyed by the ship
  itself, on the joiner). The byte alone was not enough: other door code found the set-up's entries and the close
  times came back. The joiner takes the map down as the engine's inlined code does (pinned): the map's entries are
  0x70 bytes in blocks {count, next, entries}; an entry: +0 used, +0x10 the free chain, +0x28 a small vector's data
  with its capacity at +0x48 (4 = inline). The first block's entries go back on the free chain, their vectors and the
  further blocks are freed (the engine's free: bytes rounded up to 0x40, alignment 0x40), the map's count becomes 0,
  and the byte 0.

## The body clock's notes: BCLK (20 Nov)

The gate's body clock (determinism/random/move_rng.h, native_gate_body_clock, a session default) answers
BodyClass::Move's questions about a person's running animation from a note it made when the animation was played: the
person's portable ID and the motion, to the play's game time and the animation's whole time, in a table of the gate's
own. The joiner's load plays every person's current animation anew and its table is empty, so those animations end by
X4's own control at the joiner's load time plus their length. Two seated pilots (the save keeps only the animation's
name) played their next animation 65 and 130 ticks after a join on the session and both at 132 on the joiner, and from
then on 2 to 70 ticks apart; NPCA did not change it. The keys are the same in every process (a portable ID; a motion's
key from its asset index) and the slot follows from them and the table's own order, so the saver records every note
with its slot and the joiner's admission replaces its table with them: an animation running at T ends at the
session's tick, and the next play (its pick and start offset keyed by the tick and the person) is the session's. A note
the clock took from X4's answers (native_gate_body_clock_observe: an animation without a noted play) carries
JOIN_BCLK_OBSERVED in its slot word; the joiner keeps it observed (over once spent) and never refines it, since its X4
played the animation anew at its load.

## Deferred events: DEFR (20 Nov)

Work off the main thread posts its events with U::EventSource::PostEventDeferred (listener, event, time): {3, the
listener's runtime ID, event, time} goes onto a pending list in the image (a std::list: node next +0, type +0x10, ID
+0x18, event +0x20, time +0x28), and the next frame's drain moves each event into its listener's own time-ordered queue.
The mass-traffic pass of a frame ends at the boundary, so what its workers posted is still on the list when the join
captures at T: the save keeps none of it and EVQT reads the queues only. When a transport drone's flight ends it posts
a TradeCargoArrivedEvent (0x38 bytes: +0x18 the trade's ID, +0x20 the amount, +0x28 a time) to both ends of the trade,
and a ReturnUnitEvent (0x20 bytes: +0x18 the unit's word, the same in every process) to each end that gets a drone
back. One join caught six flights of a miner's ice sale to a station landing in that frame's pass: 20 posts, 12 cargo
arrivals of the trade's whole rest. The session completed the trade a tick after T and its pilot undocked later; the
joiner's flights were gone, its script began the transfer anew and the ship stayed. The list was empty at every other
boundary around it. A load gives each trade a new ID, and a trade (in the object registry) names its seller, buyer and
partner by runtime ID, so the saver records a trade by its three parties. The joiner finds its one trade of those
parties (none or two: the record is left) and posts each event through the same call at the admission.

## Door keys, drone modes, prices, spawn origins: DKEY, DRON, REFP, SPWN (19 and 20 Nov)

- DKEY (20 Nov): the doors' map at +0x9d0 is a tree keyed by a door's component (node +0 parent, +8 left, +0x10 right,
  +0x20 the component's runtime ID; the root at map +8, the leftmost at +0x20, free nodes chained through +0x10 from
  map +0x10, the count at +0x28). A load's set-up puts in an entry for the container itself, which a session's map
  holds only while that door is open or closing. Where the session's map is not empty DOOR leaves the joiner's, and
  the joiner kept an entry the session did not have: a frigate the session built eight seconds before the join held
  one entry (a bay) on the session and that and the ship's own on the joiner, and later saves held a dock door close
  time on the joiner only. The engine's removal finds the key's node, takes it out of the tree, frees its vector,
  chains the node free and lowers the count; it reads the key at +8 of its argument. Removals run after the walk,
  since a removal rebalances the tree.
- DRON (19 Nov): a Defensible keeps three drone modes (defence +0x688, mining +0x68c, transport +0x690), one pending
  for each (+0x694, +0x698, +0x69c; 0x12 none) and the user's transport mode (+0x6a0). The save writes the current
  modes and, in the places of the pending ones and the user's, the current ones again; the load reads them back. At an
  admission 34 ships and stations on the session had a pending or user mode apart from the current one, 2 on the
  joiner; a docked miner's transport mode was trade with pending and user none on the session, trade on the joiner,
  and later saves held collectselected on the session and trade on the joiner, for it and seven more large ships.
- REFP (19 Nov): a container keeps two price lists, override (+0x798) and reference (+0x808): a small vector (capacity
  +0x60, 4 = the four entries inline at +0, else a pointer there; count +0x68) of 24-byte entries {ware, buy, sell} in
  hundredths of a credit. The save writes each divided by 100 (one price when buy and sell are equal) and the load
  multiplies by 100, so a load drops the hundredths. Two saves differed in 14 reference entries of mined wares, the
  joiner's a credit lower or 0 where the session's were 0. The joiner writes an entry only where it holds what a load
  of the save gives.
- SPWN (19 Nov): an object spawned from a region's field (a wreck, debris) keeps its origin record at +0x3e0, a
  RegionSpawnSource (0x28 bytes): +8 the region, +0x10 the field (a DebrisField of the region's +0x288 vector), +0x18
  the runtime ID of the resource area its yield is from (one of its sector's, the vector at sector +0x3f8; the area's
  sector at area +0x38), +0x20 persistent. The spawn sets all four; the save writes region and persistent only and the
  load leaves field and area zero. When the object enters a space (OnWarpEvent) its recycling wares come off the area
  +0x18 names, so after a load nothing comes off: a wreck's warp took 1,154 from a raw scrap area on the session alone,
  and the yields stayed apart. A resource area is looked up as OnWarpEvent does (the component lookup in mode 0):
  join_object's mode wants a flag the component table gives components only.

## Shield groups of docked ships: SHGR (6 and 19 Nov)

- 6 Nov: a census showed 19 docked ships' children apart in health only. The ships had no shield group (+0x290 null)
  until a docking, then one whose changed time (+0x70) was the session's boot load time on the session and T on the
  joiner, every other field equal. A write watch on +0x290 found X4 giving the ship its parent container's group: it
  first searches the parent's list (+0x5d8..+0x5e0) for a group keyed by the ship's runtime ID (+0) and a second key
  (+8). Those groups were built by each client's own load and stamped then; a new group would read 0. The capture
  writes each group's value (+0x68) and changed time (+0x70) by the container's and the ship's portable IDs and the
  second key.
- 19 Nov, late groups: a container keeps a group for each child that has had one, from the child's first ask on, and
  a loaded container lists only some. A ship under construction in a wharf's build module held a group for its
  storage module (changed at its build) on the session and none on the joiner. When the ship was finished, thousands
  of ticks later, the module asked: the session's found its group, the joiner's made a new one with changed 0, and a
  census told them apart. The joiner cannot make the group at the admission: the engine's lookup keys a group by what
  it derives for the child, the child itself only once it is built. So the admission keeps every record whose group
  the joiner's container lacks while the child exists, and at each tick boundary after it looks for the group again:
  once the engine has made it, untouched (value and changed time 0), it takes the session's value and time, which
  the session's unread group kept since T. One already touched is left and counted. A record waits at most two hours
  of game time.
- 19 Nov, the container test: a container is one by its vtable, not by X4's class test, which for a ship is true only
  while its state (+0x68) is 0: the ship under construction above was in none of the package's 92,333 records. A
  child without a portable ID at T (a part of a ship under construction, keyed only once built) is recorded by its
  runtime ID, which the joiner's load keeps.

- 27 Dec, the second key: it is the number X4 gave the group's name on this PC, in the order names were first met.
  A player's own loadouts are read before X4's station plans, so two PCs number them otherwise. The package carried
  the session's number: a guest wrote the value into another group of the same station, or into none. In a test game
  three turrets of one yard had 0 shield on the host and 9,500 on the guest from the first common step on. The package
  now carries a key made of the name (`slotw_number_key`), and the session's number only for the count: ` shgr_names=`
  in the status row, groups whose name has another number here, and groups without a readable name (0: none).

## Ship words: SHPW (5 Nov, off)

A watch on four traders and miners showed their ship objects apart from the load on in +0x3b0..+0x3bf (four floats:
540/40.64/50.80 on the session, 540 and an equal pair 63.50/63.50 on the joiner), +0xa10/+0xa14 (an int 1 and a float:
19.30 against -1), +0xa18 (the stamp Container::Update writes: the session's boot load time against T), +0xa78 (flags)
and +0xc38 (the first field of the sub-object at +0xc30: 0 against 1500). The five ship classes share that layout.
Carrying them did not bring a trader's order back in step (it was still a step late with ECOS), so SHPW is off. The word
mask (native_gate_join_shpw_words) came from one fixture whose +0x3b0 was 626.8 on the session and 208.9 on the joiner
from T+1 (a float vfunc returns it to the braking loop; the engine parameter refresh rewrites +0x3ac..+0x3b7), parting by
an ulp later: mask 1 carries that word alone, without the stamp +0xa18, and carrying the stamp was wrong.

## RCNT and the kept boot events (11 Nov)

While the boot event hold (native_gate_join_hold_boot_events: the classes the session had due at T) keeps an event,
the event still owns the reference the load's PostEvent took on its source, and the count the admission reads contains
it. For a kept event the session has no counterpart of (its class not due for that source at T) that reference is no
load surplus: the event gives it back once the pass of T+1 has delivered it. Lowered to the session's count with it
inside, the object ended one below the session's. In one join UpdateGravidarAccessEvent was a class the session had due
(2 events), so the joiner kept its load's 15,998 of that class. A created small ship killed on both sides was deleted
at once on the joiner and a few steps later on the session, and a fighter found its target gone five steps earlier
(U::TargetInvalidEvent; the digest's ID part parted soon after). The count compared with the session's is therefore
the own one less those references (join_rcnt_kept_refs in session/join/join.h).

## RCNT writes no count any more; the waiting events (24 Dec)

A reference count belongs to one PC. RCNT lowered a count 1 to 4 higher than the session's to it, and that deleted
objects (C33). MEASURED in a red late join (T = 3,740, red at T+1): 22 pieces of a station part under construction (8
missile turrets, 8 turrets, 6 shield generators) were deleted on the joiner alone in step 3,741, without a kill, by
the joiner's UI: its message pump destroyed a message whose list of actions holds one counted reference on each piece.
READING, from the counts: 4 on the joiner (their parent, the two views, the message), 1 on the session; RCNT lowered
them to 1, VIEWK then cut them out of the two views and gave nothing back, the two real holders were left with a count
of 1, and the message's release took it to 0. Late joins at T = 3,204, 3,584 and 4,468 were red in the same way.

What RCNT was made for (5 Nov: two more references on a docked ship the session created) are most likely the same two
view pointers. VIEWK now gives back one reference for each child it cuts, so the reason is gone; RCNT compares, counts
(rcnt=on:higher:equal:not comparable:missing) and writes nothing. It runs behind every other part.

An event that waits in a source's queue holds one reference on that source (PostEvent takes it, the event's destructor
gives it back), and the two PCs do not wait for the same events. So the counts are compared without them: on the
joiner its queue and every kept boot event (by the events' own handles: a stand-in the holds left in the queue has
none), on the session the package's EVQT records of the object, which hold every class (flags 0: a PAYLOAD record
belongs to another source's event). An object is not comparable when the events alone hold more than the count, when
the queue does not read or is longer than EVQT walks. Status: rcnt_events=objects:refs:alone, the objects with more
waiting events than on the session, how many more, and the objects held by events alone on the session. An earlier text
here named these events as C33's cause; the game showed another.

## The spline flight models: SPLM (version 12, 3 Nov)

- Layout, from the constructor, the route push, the deque grow and clear and the step: deques {proxy, map, map size
  (a power of two), offset, count} at +0x70 and +0x98, one 0x50-byte entry per block (+0 its CompositeSpline<5> or 0,
  +0x10..+0x3f a transform, +0x40 a word, +0x44 and +0x45 flags). Embedded CompositeSpline<5> at +0x158 and +0x1a8
  (0x50 bytes each, as the heap ones: vtable, scale +8, segments +0x10, pairs +0x28, length/min/max +0x40). The request
  deque is at +0x428, its count at +0x448.
- Not carried: pointers (the vtable, the owner +0x10, the deques, the splines' vtables and vectors), the words the
  constructor leaves unset (+8, +0x18, +0x210, +0x268) and +0x418, a caller's argument kept for a later SetTarget. An
  entry's word at +8 is left unset by the push, so savers differed there: it is zeroed in the record too.
- The avoidance cache's contact vector (+0xf0, its time +0x108) stays the joiner's. An early joiner crashed in the
  cache refresh on the session's pointers; with its own empty cache and time -1 it refreshes at its first step, as
  the steering models do.
- A model whose route the record cannot hold is flagged uncarried (its own bytes only), never refused.

## Pilot slot ships' Agents (4 Nov)

A pilot slot ship a player flies has X4's PlayerController (or a slot's copy) and an Agent without a flight model. An
in-window joiner's slot ships loaded their Agents without a solver, with default limits and the load's timestamps, and
none of them was carried: the FLIGHT capture returned before them. They now carry AGENT, PARAM, ROUTE and SOLVER,
paired with a FLIGHT record of the kind "no model" that the FLIGHT admission skips. PBNK carries their pathing banks by
role and AGCB their Agent command blocks. A navigation ship without a model carries nothing.

## Build updates and drifting objects: BUPD, LDC (version 13, early Nov)

- BUPD: a class-0x6f object's last build update is at +0xa58. Ten ticks after a join one faction's ship builder found
  more free build capacity on the joiner (81 draws against 77, the job ships placed the other way, 418 of the 900
  census objects apart after it). The free-processor test (U::BuildFilterByIsBusy) brings the processor's class-0x6f
  ancestor to the frame's time and advances its builds over the interval since +0xa58. The save keeps no such time
  and a load sets it to the load time on every object (8,971 of 10,252 apart: mostly the session's boot load time
  against the joiner's load time), so the first update after T advanced over another interval. The same update run
  at one tick on both sides made the next census equal.
- LDC: a drifting object's U::LinearDecelerationController (+0x200) computes its pose and velocities in closed form
  from the time asked (GetVelocity: v * (1 - tau / D)), from the start transform +0x20, start time +0x60, velocities
  +0x80/+0x90, duration +0xa0 and flag +0xa8; Scene::Step's pre-sync sets the body from them every step. The save
  rounds them (start time and pose to three decimals, velocities to six digits), so a joiner's wreck drifted on
  another path: the fixture wreck parted by a few ulps 16 ticks after T even with BODY written at T, its body set
  again from the loaded controller. LDC is written before BODY and is pinned by GetVelocity's bytes.

## The capture's timing and worker pool (23 Nov to 4 Dec)

- 23 Nov: the JOIN status row names the capture's eight slowest parts in ms (cap_world=): the object walk, its sorts
  and each section after it.
- 3 Dec: BUPD's class test hashes the class stub with BCrypt. Once per object it was a good part of a 971 ms walk on a
  late game, so it is cached per vtable for the capture (main thread's walk only).
- 4 Dec: the world side table held the saver 6.7 s of an 11.5 s stop. An audit of every section found that the
  sections after the walk read only the identity table and write their own arrays and counters, none reading
  another's. So a pool of worker threads runs them while the main thread walks the objects. On the main thread stay
  the walk and its sorts (its scratch buffers, the class caches, the dormant solver cap in ID order), GRAV (it takes
  X4's own critical sections) with JOBE after it (GRAV's fault counter) and VIEWK (GRAV's ID buffer), ZREF (X4's
  lock), and after the workers the sorts of PCSV, OMGS, SPLM and BULLET, the diagnostic watch (it suspends threads),
  KEYS and PATH. Sections that share state run chained on one worker: the EVQ census then EVQT, LSTN then SRCS (the
  context check), JOBS then JOBG (the job nodes). Every result is the sequential capture's: each section's arrays are
  its own and sorted by their keys, whichever thread made them. The pool's threads are made once and kept, each with
  one of the world identity caches' slabs (determinism/creation/world_identity.h); a batch wakes each of them once and
  ends when all are back. native_gate_join_capture_threads caps the workers (at most half the processors and eight;
  0 runs everything on the main thread).

# More from the joiner's comments (session/join/join_world/admit/)

Details the old comments of the joiner's part of the module (the admission of every section) held beyond the
sections above. Layouts and addresses are X4 9.00's. T is the join's step.

## HWCF: the Junction list (26 Nov)

- U::Highway keeps its access points as a vector of U::Junction at `+0x650` ({begin, end, cap}). A Junction is 0x20
  bytes: the vtable, its UniverseID `+8`, the fraction along the spline `+0x10` (a float; `+0x14` is padding the
  constructor leaves) and the highway `+0x18`, counted.
- The builder `0x5f52b0` appends through `0x5f5200`: one Junction per zone, station or gate of the sector whose
  projection falls inside the tube, then the highway's entry and exit connections. It runs when the highway is set
  up (its slots 568 and 578). The route planner `0x5fb040` is called from `0x5c5bf0..0x5c7c40`.
- The saver counts the highways whose list does not read as Junctions of that highway; those are not carried
  (`hwcf_cap`'s unread).
- Until the runtime ID skip the joiner's allocations come from its load list (block 29), so no ID the session hands
  out later moves.
- An extra Junction goes through its destructor, slot 0 with flag 0, as Highway slot 587 clears the list: it
  releases the highway and the ID and frees nothing. A missing one is built by the constructor `0x5bfff0` at the end,
  or by the insert `0x678360` when the vector is full (it moves the list and sets the vector), as `0x5f5200` appends.
- Pinned: the constructor, the insert, the appender, the reader, the destructor and the destructor's body.

## ATTN set, states, leave and arrive: the mechanics (7 to 11 Nov)

- SetAttention's events: a ChangedAttentionEvent (vtable `0x2ba8160`), and a ChangedAdjacentZoneAttentionEvent
  (`0x2ac1748`) when the level crosses 6. Children's calls go through the same two PostEvent sites. The boot event
  hold's thunk slot is idle once the admission has started, so the swapped sites can use it.
- The due events the calls queue are found by counting the schedule's due events before the calls and after
  (`due_before`, `due_after`).
- ATTN states: Component's per-level pair (vfuncs 688 and 689) answers 0 below 7; a Ship's holds a byte (`+0xaf8`).
  In the case that led to the switch the world was equal at T+1 and only the runtime ID part parted, from T+2. Level
  1 with the own-level byte `+0xd1` set is changed only where ComputeAttention (vfunc `0x15f8`) answers 1 too.
- ATTN leave: on the way up to 9 the object asks the nav mesh cache for its helper (`0x75b3d0 -> 0x1087df0`, which
  builds only when the cache holds none); on the way down the helper leaves the wanted set `+0x330` and the map
  `+0xd0` (vfunc `0x1be8 -> 0x1088050`). The joiner puts the load's level back into `+0x1ec` and then calls
  SetAttention with the session's level, so the handler runs from the load's level.
- The load's own helper request stays in the cache's priority sets. Its build runs at the joiner's first join, is
  left out of the fold as a helper the session knows (the nav mesh catch-up, once per term) and is not published;
  `0x108c800` looks for the ID in the wanted set first.
- ATTN arrive: with the three native calls of the first test, the levels ATTN still had to write fell from 41 to 7,
  because the objects' parts follow through X4's own propagation.

## The joiner's first sections: details (2 Nov)

- NAV: a reference the joiner has no object for is written without it and counted as unmapped.
- KEYS: a fixture actor's key is taken only when the joiner bound the same actor at that index at T.
- PATH: the joiner's extra Agents' nodes are parked on a ring of the gate's own. No pass assigns or updates them, and
  RemoveAgent `0xeaeee0` finds them on neither list and frees the Agent without its node.
- AGENT: the rows name every differing field and the first one's two values.
- STEER: a behaviour of a class the record does not carry, a path with a connection pointer and an async path job
  pending at T on the session (the joiner has none) are counted and leave the rest written.
- PCSV: a ship without a PlayerController yet is counted as missing: a slot the resume builds later.

## GRAV on the joiner: details (2 to 5 Nov)

- GRAV runs after the radar deadline admission has set every active unit's times back to -1, with the Gravidar
  thread idle (that admission checked it). A passive unit the joiner lacks is made through `0x10b2aa0`, which takes the
  bucket lock and queues the object's UpdateGravidarAccessEvent as the session's scan did.
- Under the unit's lock: `+0x40..+0x4f` and `+0x60..+0x67`, the live and player view states `+0x50..+0x5f`, the
  player view's viewer `+0x10` by portable ID, an active unit's times `+0xa8..+0xc7` and its four contact lists. A
  list that does not fit its buffer gets a new one from the engine's allocator; the old one is left to the heap, a
  few bytes per unit.
- Every field sector's deadline is written, and for a sector the session's radar deadline table had seen, the
  joiner's table too, so its first Move keeps the deadline.
- The round-robin cursor goes into ai_schedule's slot under the worker's ready lock, with the slot's frame checked and
  the same sector count on both sides.
- A destroyed contact the next scan removes is written by its ID alone; there is no component for it on either side.
- SPEC: an entry the joiner lacks is one an attention handler would have added, which the direct ATTN write skipped.
  Only entries without a random phase are added, never the one-shot kind 7.

## SPLM and EVQT on the joiner (3 Nov)

- 24 Dec: FLIGHT and SPLM go into a player's ship as well. On the autopilot its Agent flies a spline model as any
  other ship's, but both admissions asked for a NavigationController where a player's ship has X4's PlayerController,
  so the session's route was refused (`splm side=joiner why=kind kind=0`, `flight ... check=agent`) and the joiner's
  ship braked in step T+1. The Agent now comes from join_nav_agent, as for AGENT, ROUTE, PARAM, STEER and SOLVER.
- SPLM's deques are rebuilt with a map of a power of two entries above the count (the joiner's own map when it has
  the room), one 0x50-byte block per entry, offset 0. Each entry's CompositeSpline<5> comes from the engine's
  allocator with this process's vtable and its own segment and pair vectors. The T+1 rows show the state word
  `+0x218` of both sides.
- EVQT: an event of a resource area is kept as loaded; an NPC-created event's NPC is read by the boot event hold.

## KEEP STAMPS: the cache specification walk (11 Nov)

- The admission mirrors BuildCache `0x3d4a80` of step T+1: every specification list from the root down to the
  parent is on its stack. An entry (flags `+4`, class `+8`, interval `+0x10`, last `+0x18`) is due when the step's
  time is at or past last + interval.
- An entry for a class goes down until an ancestor is of that class, whose children are the last to get it (it
  marks the entry at its own BuildCache, `0x3d4c63`). So an entry of ancestor A reaches the object when no ancestor
  from A down to the object's grandparent is of the entry's class. Class `0x79` is a specification for every class,
  never stopped (`0x3d4c3d`); the class test is slot `+0x11e8`, as BuildCache asks it (`0x3d4c48`).
- An ancestor without a portable ID has no record. A class question that cannot be asked counts as "not of that
  class": the entry reaches the object and the stamp is not held.
- A controller the gate's walk of T stamped is left out: the walk of T+1 stamps it again.

## ANIT: how a tick is made (5 Dec)

- The joiner's ticks go through the engine's removal of type 19 on the source, with its fence and cockpit listeners of
  type 19 (off the source, then deleted as their handler deletes them). ANIS has given the session's unit states
  before.
- Each session tick is made as `0x1169a90` makes it: the listener (its constructor takes the source and the flag),
  registered for type 19 on the source (the source's refusal slot, the flush, the type's vector, the append), and the
  event posted at the session's time. The event holds at `+0x18` the key of the state the listener waits for (the
  listener's slot `0x11b0`) and at `+0x20` the part template's name: its `+0x140` object's slot 2, else the default
  name, the string copied through `0xd2310`.

## VIEWF and JOIN_EVQT_DIFF: the rows (4 Nov, 5 Dec)

- The VIEWF writes are diagnostic and off: a load leaves its current view pending, and writing every view's flags
  as the session's (or only `join_viewf_bits` of them) was tried and dropped. The histogram line names the most
  common rewrites.
- JOIN_EVQT_DIFF was written to find which pending events of the classes left to the load differ after EVQT.

## BULLET at the admission: the pairing (11 Nov)

The joiner's own bullets after its load are paired with the session's census by macro and start time (`+0x278`), the
shooter first where both sides name one. A pair is "apart" when a word differs outside the pointers and the runtime
ID (`+8`); the flight's words (`+0x260` on) are compared first.

removed by cut group 6a (hot-join closed rows)

## A burning shot's damage clock (24 Dec)

A beam, and a shot that clings to its target, hurts every 0.1 s by its own clock (U::Bullet +0x288, -1 before the
first tick). X4's save writes the shot's start, last test, next test and hit count beside it and leaves the clock
out; the load leaves -1, which means "hurt now". Test game p1-3-01 (a battle of a busy save, join at 7,226): three
beams burned at the save, one with its clock at 4870.8066, the time its target last lost shield in the session; the
joiner's first step hurt that ship again at 4870.8666, and the two were apart at 7,227. The package's BULLET rows
already held the shot's bytes, so the admission writes the clock back onto the shot it pairs (bullet_clock= in the
JOIN status). The package's format is the same. A shot the pairing does not find keeps X4's -1.
The pairing compared every shot with every other and gave up without a word above 16.7 million pairs (about 4,096
shots on each side); it now finds a shot by its start time, at any number, and picks the same partner as before.

## Listeners that stayed in an object's lists after their end (24 Dec)

X4's destructors of a listener (0x9985a0) and of a source (0x998da0) take the object out of the lists only when the
MoveWorker's thread runs them, or when there is no MoveWorker. The admission runs on the main thread while the
MoveWorker waits. Its attention changes take animations down, and each animation unit listens to its object: the
destroyed unit stayed in the object's list. When such an object came near again X4 built its animations and posted a
TriggerAnimationEvent to it, and the delivery, which checks the pointer alone, called the dead unit. Two joiners
crashed that way or alike right after a stop (late joins of 24 Dec: at b26c8, where the call goes through the function
table the destructor leaves behind, and at 991d96, by the look of it the same family); in a session that goes on it
waits until the object comes near.

The whole admission now runs with the MoveWorker's thread identity (session/join/move_worker.h, called by the gate's
frame; the identity is lent by `as_move_worker`, which the event queues use for their helpers). Five places in X4 ask
for that identity: the two destructors, the script expressions' stack, and the two threads' own loops. The gate's frame
and the join's world ship as C, so C calls the Rust function; a build without Rust keeps the plain call. The
PERF_ENGINE row on a joiner: `join_attn_looked` (objects whose attention the admission changed), `join_listeners`
(listeners in their lists afterwards), `join_dead` (destroyed ones: 0). Without `join_attn_looked` the row says
nothing. Not on Linux.

A person that a mission script has ended stays in the script's list of people until the script lets go of it, and X4
saves that list: at the joiner's load the person came back alive. In a late join of 24 Dec (host on autopilot, 13 s
after it had left a station with signal leaks) the two full object lists were the same in 527,406 objects, and the
joiner had six more, all of them such people of the HQ story's script; the worlds parted in the first step after the
save. The package section NPCA now names them too (flag 4 alone) and the admission gives them the session's lifecycle,
dead, and nothing else: they leave when the script lets go of them, as at the host. In the JOIN status row they count
under npca= as written.

## 2026-12-24: towed ships under way (LDC)
A towed ship whose tug is at attention 7 flies on from its controller's own state: pose +0x20, clock +0x60, velocity and
spin +0x80. READING: the join carried none of it; what X4's save keeps of it, and how exactly, was not read. A clock that
is older than the last step starts the load anew behind the tug, with the tug's heading and spin, while the host's goes
on (its spin is never damped). The step check reads such loads since the towing cure, so the join would part at its
first step. TowingMovementController is a LinearDecelerationController with a tug, the same
fields at the same places: LDC now takes both kinds. The record's form is unchanged. Not played yet.

## 2026-12-24: story cues in the session's order (LSTN)
MEASURED in a late join into a busy save (T 7,200, red at 9,612): from 47 steps after the join on, both clients gave the
same new object numbers in another order, seven times in 2,000 steps, each time in a step in which six instances of one
story cue heard the same event. X4 calls an event's listeners in the order they registered; a load registers the cues
anew in its own order. The capture recorded lists of AI scripts only, and of a cue it knew no name.

A cue has a name since its runtime ID goes over (CUEI): kind 4, owner = the ID. Lists with at least two scripts or cues
go over. A cue also keeps a list of the cues that wait for its own events (MD::Cue +0x280, pairs {cue, event ID}, walked
in order by 0x111e370, equal bytes on 9.00 and 634655 but for call distances): the same records, the source by its
runtime ID, type 0xffffffff, script = the event ID. A cue can stand in a list twice; both places are one and the same
listener, so such a list is set too, while a list with a script's key twice stays as it is. The status field `lstn=` has
two numbers more: the cue lists written, and the vectors too long to read (over 1,024 listeners; must stay 0).
Not played yet.

## 2026-12-24: ships nobody steers (LDC, second kind)
A late join into a busy save was equal in every object at T+1 and for 95 steps, then the movement sum differed. In that
game two of 13,177 ships flew on a LinearVelocityController at T: place = start place + (time - start time) x velocity.
READING: X4's save leaves out each part of a velocity below 0.0001 and writes the rest rounded; one of the two had
(-300, 0, 0.0000325), so the joiner flew it with (-300, 0, 0). POSE carries the start place alone, and nobody saw the
rest: neither the comparison at T+1 nor the movement sum of a step reads this kind. It shows when the ship is steered
again and starts from where it is. LDC now carries it (and a LinearAccelerationController): three floats of each vector
and the start time, with the kind in the record's first spare byte. Behind the steady kind's spin (+0xa0) lies X4's
virtual base with a vtable at +0xa8, so the slowing kind's fields must never be written there; a joiner whose object has
another kind is left alone and counted as missing. Not played yet. Not carried: a TargetSpeedController (only a missile
being fired has one).

ATTN writes a level that differs into the object itself. The two copies of it that X4's threads read (see
traffic_rows.md) kept the level of the load, on the joiner alone, until something else wrote the object anew (C50, 24 Dec).
ATTN now sets the level of both copies of every object it names; a parent that is another one in a copy is only counted.
JOIN's row says how many: `attn_view=levels:parents`.

## The speeds beside the settled poses (25 Dec 2026)

VIEWM (since 0.29.1) gives both views of every object the session's published speed and turning. A question of 25 Dec
was whether that holds after the load's own publications. READ: it did not. A load leaves a one-shot publication on every
object it makes (kind 7, flags `0x19`: the cached parent, the pose and the motion). X4 runs it in T+1 for one view and in
T+2 for the other. The restore after those steps put the poses back (about 15,000 views in the joins looked at) and left
the motion, so an object out of sight showed its speed of today on the joiner and the pair of its last publication in the
session, until somebody came near. X4 reads that speed for avoidance, the paths, missiles and a hit's push; the parts of
a ship carry the ship's speed at their place, so they are concerned too.

`join_motion_back` (join_world/motion_back.h) puts it back right after the poses: an object of the poses' set as long as
its pose goes back, any other while the session publishes nothing of it (out of sight at T and now, no request of a parent
for speeds due, the same parents as at the admission). A sector near a player asks for places in every step and for speeds
only with X4MP_SECTOR_SPEEDS=2, so the request's flags count, and one that ran in T+1 is not due again in T+2. The crash note JOIN_MOTION_BACK gives the counts, the greatest
difference and the time. Not played yet: how much of a late parting it explains is not known.

## 2026-12-25: script groups among the listeners (LSTN)

MEASURED in a late join into a battle: the whole world stayed equal for 1,097 steps, then the host started one AI
script more than the joiner. From 279 steps behind the join on, now and then the same new objects had been made in
another order. 25 of the 101,318 listener lists differed in their members, and 73,148 of the 73,236 listeners without a
key were script groups (`Scripts::ScriptGroupRef`).

READING: a group listens on its members (it registers there when the first script listens on the group for that event
type) and hands the event on to its own listeners from a multimap at +0x50, equal types in the order they registered.
A load numbers groups anew, so a group had no key, and its own list was not in the package at all. Both sides now name a
group by its members and its listeners; a name two groups share names neither (`lstn_groups=` second number). The
package carries a group among an object's listeners as kind 0 without a flag, and a group's own list with the name as
its source and `JOIN_LSTN_GROUPED` in its type; no check of the package changes for it. What one side alone has in a
list goes to the crash notes by name (`JOIN_LSTN side=`), at most 64 an admission.

NOT PROVEN: that this order is what parted that game. The next join shows it: `lstn_groups=` written above 0, and the
`JOIN_LSTN` notes name whatever is still unlike.

## 2026-12-27: the mining nodes of an asteroid beside a player

MEASURED in late-field-0296b (player 1 parked in an asteroid field): 15 objects of the host were missing at the player who
came in, all of them `U::MiningNode`, children of two asteroids whose attention was 9. READING: the asteroid's own step
(slot 674, 0x36d5e0) makes nodes at random places while the player pilots and the attention is above 8, and takes them off
otherwise; a save has none, and our admission writes the attention straight into the asteroid. So the joiner made its own
nodes in its first step, with other draws, and the host kept the old ones.

`x4/physics/mining_nodes.h`: the one call in that step which asks whether the player pilots answers "no" while the join is
quiet (`mt_quiet`, T-6 to T+2) on every client. X4 takes the nodes off itself, and in T+3 all of them make new ones. The
crash note `JOIN_NODES in=1` says the call is ours, `held=` in the next join's row how often it said no.
A node somebody is drilling at that moment is gone for a third of a second and comes back whole at another place.

The same day, late-field-0296lj2 and late-dockseat-0296lj2 (both into the busy test world): now the player who came in had
80 and 51 nodes more than the host at the join's first step. MEASURED: `created_extra=80:0` in its row JOIN_ADMITTED, so
they were there before the admission: X4's loading frames step the asteroids with player 1 in the seat, and the call was
ours from the admission on only. `join_load_hold` takes the call before the load now, and while the load is held (the
regions' own hold, until the admission) the answer is "no". JOIN_LOAD_HOLD says `nodes=`, how often. NOT PLAYED when
written.

## 27 Dec: two rocks touched beside a ship (x4/physics/write_back.h)

A test on the busy field save: a friend came in at step 2,334, and in 2,336 one ship steered otherwise there. Both PCs
wrote every body of 2,335 down: all alike but one. Two rocks had touched, and the second body of the faster one stood
where the rock is behind the push at the friend, and where it would have been without the push at the host. Behind the
physics step (0xba600) X4 asks for all bodies (0xb4540, the order of the slots) and writes each back (0xbfb00): for a
body that can be pushed it tells the owner's controller the new speed, then it puts the body where its owner is. The
second body, the one the steering's questions find, has no speed of its own; before the first one in the walk it gets the
place from before the push. Slots are used again as bodies come and go: at the host 94 of 687 objects with two bodies had
the second one first, at the friend, whose load had just made them all, none. A rock pushed by less than X4's own
threshold keeps its second body's place on both.
Now every PC walks the pushed bodies first, by their portable names (a pushed ship also asks for a new path, and those
requests stand in a line), then the others that can be pushed, then all that only follow. X4's own first walk of the step
(0xba6d0) only reads each owner's place and speed and needs no order. It changes a body's place by less than one step's
push, in every session, on every PC alike.

Shots that grow (27 Dec, late-walk-look-0296m13): a railgun's shot is a ray that grows out of its barrel. X4's save
writes as the growth's start the start of the controller inside, which answers 0 for a shot that stands still, so
every load makes a railgun's shot in flight as long as it can get at once. A friend who came in half a second after two
such shots saw them strike a ship in its first step; at the host they were still on their way four steps later, and
that ship was already gone. BULLET's record kept the start all along (motion +0x90) and carries the shot's place and
turn now too (+0x60, 48 bytes that were 0 before); the joiner's shot takes both. `flight=` in JOIN_SHOTS counts them.

Things on their way to the ship that picks them up (27 Dec, x4/join/picked_up.h; first written on 25 Dec by another hand
as a new kind of LDC, which no lobby server lets through). READING, no game has shown it: X4's StopAndAlignController turns
such a thing out in two seconds and glides it beside the ship in two more, and ships steer round it. The save writes where it
began (+0x20), where its stop ended (+0xf0) and its place beside the ship (+0xb0) without coordinates below 0.1 mm and the turns
as angles. The package's text part carries these numbers whole, with the spin, the clock and the byte that says the stop is
over (records c_pickups); the joiner writes them over its load's. Until the stop is over X4's own getter writes +0xf0 anew
with every question. Crash rows JOIN_PICKUPS_SAVED (host) and JOIN_PICKUPS (joiner): `other=` above 0 says that the case was
there. C tests. C only.

Whose turn it is among a ship's turrets (28 Dec, x4/join/turret_turns.h). MEASURED (door-look-0296m15-late, both logs): 36 steps
behind a join that was alike in everything our sums hold, a gun of one ship of 310 turrets fired at the friend alone; its rows
JOIN_LOOK_GUN say that the ship's turrets had chosen their targets five steps sooner and seven later there. A ship's turret pass
(0x4f0bc0, from Defensible's and Container's Move) lets 25 of its turrets update a step and keeps the place in their row in the
manager at +0x6b0, word +0xa8. Import starts it at 0, and no save has it. A turret's own next time (TURT) was carried all along,
so it was due in the same step and got its turn in another. The package's text part carries the place of every ship that takes
more than a step for a round, or stands elsewhere than at its first turret (records c_turret_turns); the joiner writes it, and 0
for the rest. Beside it a sum of the turrets' portable IDs in their row's order: `unlike=` in the crash row JOIN_TURNS above 0
says that a ship's row has another order at the joiner, which the place alone does not cure. Crash rows JOIN_TURNS_SAVED (host)
and JOIN_TURNS (joiner); `other=` above 0 says that the case was there. C tests. C only.

Every word of every object (28 Dec, x4/join/every_word.h, a diagnostic). The causes of late partings were found one at a time,
each after it had done harm, because nothing we write holds a field we do not know of: the turrets' turn above had stood wrong
at every late join. With X4MP_JOIN_LOOK every PC now writes, once after step T+1, x4lan-census-w.txt: for each place of each
class of objects, and of the blocks of X4's allocator that its words point at, how many are not 0 and eight sums over the
objects by portable ID. Addresses of objects and runtime IDs count as portable IDs, addresses in X4's image as places there, all
others alike. Two files side by side name every field that stands otherwise at the joiner. Words X4 never wrote are unlike too,
and each PC's own (view, sound). Read only; some seconds once.

## 28 Dec: the nodes' dice, and the break-up's key

MEASURED in late-field-0296m15 (a friend came in at 2,452 beside an asteroid field): in 2,454, the first step behind the quiet,
one number too many at the friend, 101 mining nodes against 100, for about 14 rocks of seven or eight nodes each; everything else
alike, the guns too. READING: X4 (0x36e990, called by the asteroid's step at 0x36d6ae) gives a node a share of the rock's wares
by the thread's word until all is shared out, one rock behind the other. That word is set alike once a step; a joiner whose rocks
stand in another order, or one draw more before them, deals otherwise. Where a node lies comes from the rock's own seed.
`mnode_make` stands in that call now, armed with the other one: each rock's nodes draw from (step, portable ID), and the thread's
word is as it was behind it. With X4MP_JOIN_LOOK the row JOIN_LOOKED says nodes=rocks:order, one sum over the names of the rocks
in the order X4 took them. NOT PLAYED when written; whether the order differs too, that row will tell.

READING, the same evening: the break-up of a rock (determinism/random/breakup_rng.h) was keyed by the parent's runtime ID. That
is alike on PCs that loaded the same save, and another one at a player who came in later; so a piece's wares, and a miner's
hold, would part there. Keyed by the portable ID now. Late-join test games had two to four break-ups each in ten thousand steps
and no world compare that reads the pieces.

When a missile asks whether it is to explode (28 Dec, x4/join/fuses.h). MEASURED (wall-0296m15-late-look-on, both
logs, joined 3,291): a guided missile made in step 2,384 had the same steering on both PCs to its last step; at the
friend it exploded in 3,412, at the host in 3,413, its turret's next one came a step apart too, and the shared numbers
parted in 3,414. X4 (0x566d20, the Move of every explosive) asks at most every 0.05 s whether the target is near enough
(0x606940, a look 0.25 s ahead) and keeps the time at +0x420; the constructor sets it to -1, neither save nor load has
it. The session's clock grows by the same 0.05 each step (its bits, 11,295 steps of that game), and the time has to be
above the last one + 0.05: every other step. A joiner's missiles all asked in the first one, the session's in the
beat they had. The package's text part carries the time of all that asked in the last tenth of a second (c_fuses); the
joiner writes it, and -1 for the rest, which ask in the next step everywhere. `other=` above 0 in the crash row
JOIN_FUSES says that the case was there. C tests. C only.

The order of a ship's parts (28 Dec, x4/join/part_rows.h). MEASURED (late-heat-0296m15-c, joined 2,345): of 1,682 hits
out of sight one was unlike, step 2,439, 101.898 damage at the host and 1,470.65 at the friend; the ship's hull stayed
apart and the friend was out in 2,874. READING: such a fight (0x4f2c10) takes the attacker's weapons in their row and
throws one die for each, whether it counts at all: same dice, other weapons. The rows hang off a component's +0xb0 (0x30
bytes a kind, at +0x18 the same kind one deeper); 0x3d79f0 adds a part to those of everything above it, always at the
end (0x997de0), 0x3d7ef0 takes one out and leaves its place empty, 0x998000 closes the empty places. So their order is
the order of the building, and a load's the save's. KIDS found that of the lists of children (in this game 366 of 827
were in another order at the friend) and puts those right, not the rows. The host now names every row of a ship or
station that does not stand by ascending portable ID, in the package's text part (c_part_rows); the joiner puts these
so and every other by ascending ID, so nothing is assumed of a load. A named row costs two words and one for four
parts (their places by ascending ID); with no room left (JOIN_ROWS_WORDS) the host says from which ship on, and the joiner
leaves those as they are (over=). The room was 49,152 words at first, for a native Linux joiner refused a text of more than
1 MB. MEASURED (txr-gone-new2, a new world nobody had loaded, third player joined 5,062): full behind 4,168 named rows,
34,993 rows left as the load made them. In a loaded world most rows stand by ID; in a new one they stand by the building.
Now it is 1,048,576 words, and the native Linux joiner takes 32 MB. A part's own note of its rows (+0x90) has the
kind and the depth, no place. `other=` above 0 in the crash row JOIN_ROWS says that the case was there, weapons= that it
was one for a fight. C tests. C only.

The ships in a sector (28 Dec, the same file; C133). MEASURED (wall-0296m17-late, joined 3,291, parted 6,086): in all 82
steps up to 3,890 in which a harmful field hit the same ships on both PCs it hit them in another order, zone after zone at
the friend, as they had arrived at the host. READING: zones, sectors, clusters and the galaxy keep the same rows (+0xb0),
of ships first (Space's slot 637), and 0x3d79f0 adds a ship to those of everything above it. A field's pass (0xee16a0, by
0x7ee230 over the sector's row) works out one ship after the other on one row of dice, and the last throw sets when the
next pass comes. MEASURED, the dice worked out again: at 3,849 the friend threw 41 before it, the host 40, with every hull
and shield alike; next pass 3,870 against 3,871, and from there on other damage, until a ship died two steps sooner. So
the rows of the five kinds of space go along too. A row held 4,096 parts at most; the galaxy's ships may be more: 16,384.
Of the functions that call 0x7ee230 only the field throws dice; the others are the game's start, the player's own pass,
the map and ventures. Who else reads the rows without it is not looked through. Save and package are of one step, so a
ship that leaves the sector behind it leaves the same row on both PCs (its place stays empty, the others keep their
order); a ship that only one of them has in the row leaves that row as the load made it: apart=, bare= names the space.
spaces= counts rows of spaces that stood in another order, ships= those of ships.

The physics of the other players' sectors (28 Dec, x4/join/scenes.h). MEASURED (late-drop-0296m15 T 2,274 and
late-sat-0296m15 T 2,075, three players in three sectors, the third joins): 1,150 bodies at the host, 146 at the joiner,
983 missing, and out of step in the first steps. READING: X4 makes a thing's body when its level rises over 7 (slot 701
of U::Destructible, 0x51aa10, then slot 904, 0x51bb90), in the physics scene slot 943 answers for its zone; no scene, no
body, and it is not asked again but for ships (0x7cc810). X4's own answer is scene A for player 1's sector only. Our table
of scenes for the other players' sectors (view_scenes.h) was made in step T+1 and slot 943 put in at the end of the
admission, both behind the levels. Two players in one sector never showed it: scene A serves both. The host now names
the table in the package's text part (c_scenes): the sector and the anchor's zone of every scene, how long an empty one
waits, and which view point held which. The joiner makes the table, anchors and slot 943 before it writes a level; a
thing that rises over 7 beside another player goes through X4's own change; what is without a body behind it and has
one in the session is made by X4's maker before the places are written. Where the session has player 1's sector in a
scene of the table, the joiner exchanges it with scene A, where X4's load put player 1's bodies. All walks of the join
over the physics scenes (shapes, contacts, pairs, places, look) knew X4's three only; they take ours too. Crash row
JOIN_SCENES: others= above 0 says that the case was there, left= bodies still missing. A joiner who cannot do it, or has no
such sector or zone, is refused (world:scenes_off, world:scenes_missing); a host whose scene hangs on a zone that is gone in
T is busy in that step (scenes_anchor) and the relay asks for a later one, for the bodies' places are in that zone's
frame; asked before X4's save, on every saver alike. a= says whether scene A hangs on the
same zone at both, also with two players. C tests, no game yet. C only.

A new scene stands still in its first step (28 Dec). READING X4 0xba600: a scene is made with the clock -1 (+0x28), and the
first Step only writes the time into it and into its physics system (+0x678), nothing else. The host's scenes were stepped
long ago; those the joiner makes in its admission were not, so in T+1 everything beside the players there kept its place,
its pushes and its touches for one step. MEASURED (third-three-0296m17t2, T 2,371): 2 touches at the third player against
14 at the host in T+1, 14 on both in T+2; 12 things out of step. With player 1 in the table's first scene (B) nothing
showed: X4 steps B itself while it loads. Now the new scenes take the clock of the stepped ones at the end of the
admission (`join_scenes_clocks`, row JOIN_SCENES_CLOCK: set= above 0 with the case there; waits= the parts of shapes that
still wait for a file, 0 wanted, see shape_order.md). C only. No game yet.

The table of scenes grows (28 Dec; found by share-audit in the joined lines, READING, never played). Since row 163 a session
makes one more scene when every one is held or rests, while a joiner made the start's number only: a sector at a later place
got no scene here, that is no floor and no hulls, and where it was player 1's own sector X4's word for scene A became empty.
Now the package says of every place whether it has a scene, the joiner makes as many (JOIN_SCENES_CLOCK grown=), and where
X4 makes none the join ends before a level is written (why=create). Also carried: which sector left a scene, for that
sector gets it back (view_scenes.md); also when everybody is together at T but has parted before, so that who parts next gets the
same scene on every PC: then the table is made at the end of the admission and not in the first own step. And the save waits while a scene that was left still has bodies in it (`scenes_rest:N`, some 60 steps): its sector
is not in the table any more, so the joiner could make none of them. C tests. No game yet.

The rocks around the players (28 Dec, x4/join/rock_cells.h). MEASURED (late-walk-look-0296m17t, joined 2,024): in step 2,822 a
rock came out of its cell at the friend turned by 72.000 s of its own spin; late-dockseat and three games beside a field
the same way. READING of X4: a region's rocks are records in the cells of a store around each player (0xeea8a0 fills them
by distance, 0xee7290 makes a cell's records, 0xee6870 hands a field its list there); a record has the time it was made
and its spin, so its turn at any time follows from both. When somebody is near, the record leaves the cell for good and
becomes an object; when nobody is, the object goes back as a record. No save has the records and a load leaves the stores
empty (join_zref_own, 0 in every game), so the joiner made all of them anew with the time of its own first pass. Rocks
that were objects at T are saved and agreed; the others differed until somebody came near one. The first plan was that
every PC empties and refills its cells at a join; that touches the players who play and is dropped. The session is only
read: the host names each store in the package's text part (c_rock_cells): the grid, whom it is for, the cells in the
order of X4's list, each cell's zone, fields and records, the resource area of a record by its sector and place. The
joiner fills its empty stores in the admission, before the zones' holds, by X4's own hand-over of a list; a zone gets the
pointer count and the hold X4 gives it. X4 lets every field with resource areas wait for them after a hand-over; so the
fields that wait at the host are put in last and the tree is emptied before them. Then the stores are read once more as
the saver reads them: `same=1` in the crash row JOIN_CELLS says word for word. No region pass, no wait for anybody. No
room (JOIN_CELLS_WORDS): why=over, and the joiner makes its own as before. C tests. C only. No game yet.

Two more reasons for the saver to wait (28 Dec). A dead player: MEASURED in txr-hz-new3 (0296m20), player 1 died in 4,404 and
lived again in 4,419, the save was step 4,415; the friend loaded all of it, refused (death_at_T) and nobody asked again. The
saver now asks what the joiner asks, before X4 saves: 'player_dead:N', busy, and the relay asks for a later step. A scene made
behind the physics of the save's own step (vsc_create): X4's next step only sets its clock at the session, while the joiner's
has one already (join_scenes_clocks), so its things would move a step early (READING, share-audit): 'scenes_new:N', busy.

Ships that wake stay where they are (28 Dec, x4/join/stay.h). The third player's first two games on 0296m20t2, with the
other sectors' physics, clocks and files as the session's, were still out in his first step. MEASURED (the whole world of
T+1 on every PC): srv-far-6, 3 of 280,373 things unlike, third-three 10 of 729,221, all of them ships of one zone, in
their motion alone; just these had a body elsewhere in the admission (JOIN_BODY_FAR, 725 to 4,299 m), at the same height
to the last bit and two of them on one plane, as after a push out of a box. READING of X4: Ship::vfunc701, a ship's
answer to a change of its level, looks for a free place around it (0x835b80) and puts it there when its byte +0xb58 is 1,
the ship is free in space and X4 loads nothing (appStateFlags & 4). A load therefore leaves a ship inside a box of a
station; our admission makes the same change when the load is over. The body was put back (JOIN_BODY), what the step
computes the place from was not. The byte is X4's own: a script command sets it, the save keeps it, only the save and
this one place read it. It is 0 while the admission's levels rise and gets its value back behind them (row JOIN_STAY:
ships=, back=). Not touched: a common load and the safe join, where every PC wakes the other sectors behind the load and
X4 moves the same ships on all of them. C only. No game yet.

28 Dec, a third player while the second walks (third-foot-0296m20t2). MEASURED: player 2 was on foot in his ship at step 2,961,
the save was made, the third player loaded it whole and stopped with number 91 (join_resume=foot_at_T); the two others
played on. The notes say 'while one of them walks there is no save'; no such wait was ever written. The saver now asks
what the joiner asks (join_player_on_foot) and answers busy (on_foot:k): players 2 to 8 on foot or at a post of another ship,
player 1 between seat and floor. The relay asks 20 times at once as before, then every three seconds until two minutes
after the first question, for every busy; the players read whom the friend waits for. To carry the walk itself is still open.
Somebody who LEFT while on foot or dead stays so for good (share-audit, READING): nobody waits for them, the friend is sent
away at once (`gone_on_foot:k`, `gone_player_dead:k`, reason unsupported_module). To end such a walk at the leaving is open.

## 2026-12-28: the mining nodes at a load of all PCs together

MEASURED (sj-field-0296m16safe, x4-ryzen3, a safe join beside an asteroid field): out of step at step 1 behind the
common load. Of 726,934 things in the lists of the whole world one was unlike: a mining node, the seventh on one
rock at the host, while the friend had six there; the other eight rocks beside player 1 had as many on both.

READING: X4's loading frames step the asteroids too. With player 1 in his seat beside a field they make the nodes,
and how much of the rock each holds comes from the thread's dice, which nothing of ours sets in a load. The cure of
the late join (each rock from its own dice, nobody pilots while the join is quiet) was armed for a late join only.

Now `gate.load_requested` arms it for every load of a session (`mnode_load`), and nobody pilots until the first step:
the nodes are made in step 1, from the step and the rock's name. Not asked for in the frames themselves, because how
many there are and when the names are there may differ. Rows: `LOAD_NODES in=1`, and behind the first step with nodes
`NODES tick= rocks= order= held= unnamed=`, which must be alike but for held.

## 2026-12-28: what a person does next (x4/join/next_clip.h)

MEASURED (radar-0296m23-late, the main PC, both logs, joined 5,115): of 729,032 things in the lists of the whole world
one was unlike at 7,200, a person at the station. CHARACTER_PLAY_ROW: at the host she began a clip of 84 steps in 5,085
and one of 222 steps, standing, in 5,169, that one again and again; at the friend the short one began again in 5,169, with the
same dice, and every 84 steps to the end.

READING of X4: an animation is a row of clips (U::BodyClass's state, at an NPC's +0x5a0): +0x1f0 the row it is in, +0x200 the
clip there, +0x1f8 the row a script has asked for next, +0x208 its first clip, +0x211 to +0x215 the marks. The Move
(0x380dd0) goes over to the next row when the clip is at its end, else it begins the same row anew. The save (0x379d90)
writes both rows, the load (0x3793b0) reads the running one only. Behind a load of everybody together all PCs lose the
same; behind a late join the joiner alone.

The package's text part carries what waits (c_next_clips), the joiner writes it for all who are in the same row of clips as in the
session. X4's Move takes the waiting row's number without a look at how many there are, so nothing is written where the
running rows differ (`apart=`) or no clip runs yet (`still=`). `other=` above 0 in the crash row JOIN_CLIPS says that the
case was there. The load has begun the clips by then: in that game four people's clips ended in the same steps on both PCs.
C tests. C only. Not played.
