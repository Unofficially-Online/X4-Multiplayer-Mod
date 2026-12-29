# Join: history

What was found while building the hot join, and why the code is the way it is. The module: `session/join/join.h` and
its parts (`src/native/engine/lockstep_join.h` before the move); the world side table is `session/join/join_world.h`.
Oldest first. Offsets and RVAs are X4 9.00's.

## Why a side table (1 Nov)

X4's loader does not rebuild the world that saved. `AIDirector_Import` draws every blocked AI wait's duration again
(see `ai_wait_rng`), and `Cue_ResumeAfterLoad 0x1115960` schedules every waiting cue again from the loading clock:
state 1 (condition checks) at max(now + 1 ms, min(activation, now + check interval)), state 2 (pending delay) at
activation plus a delay drawn again (see `md_resume_rng`). The two keyed load modules make two loaders agree with each
other, not a loader with a session that has run since. So the running clients write what the loader drops, at the same
step boundary as the save, and the joiner puts it back right after its load.

## AI timed wakes (1 Nov)

The AI director (`*0x6cf15f0`) keeps its timed wakes in an intrusive red-black tree at `+0x1c0`: the header with root
`+0x8`, free list `+0x10`, leftmost `+0x20`, size `+0x28`; a node with parent `+0`, left `+8`, right `+0x10`, colour
`+0x18`, key (a double) `+0x20`, context `+0x28`. Equal keys insert to the right, so ties keep insertion order.
`+0x200` and `+0x218` are two wake vectors {begin, end, capacity}; `+0x230` is the index `RequestWake 0x106f910` appends
to. `Move 0x106d250` toggles the index each pass and drains the other vector until a pass finds nothing, so after Move
both are empty and only wakes requested later in the frame wait there. Move wakes every node whose key is at most the
thread's game time, in tree order.

Every AIScriptContext is on the global intrusive list `AI::g_AIScriptContextList`: head `0x6cf2808`, tail `0x6cf2de0`,
next `+0xb8`, prev `+0xb0`; the constructor `0x10631b0` appends and the destructor `0x1063410` unlinks. The director's
`+0x148` is not that list: it is a short vector of contexts that the import and the script refresh flag
(`AIDirector_RemoveContext 0x106f710` drops a finished one), normally empty. The first capture read it and found no
context while the tree held 17,904 nodes.

A context: `+0x120` entity, `+0xd8` script (its `+0x58` the version), `+0x188` wake mask, `+0x18c` reason, `+0x190` due
(-1 none), `+0x1a8` its tree node (the header when none), `+0x1b0` and `+0x1b8` its index in vector 0 and 1 (-1 none).
The capture takes every node in tree order, both vectors in order and the key of every context on the list. The joiner
empties its tree through the engine's own erase `0xb4b810` and refills it in the captured order through the insert
`0x10c85d0` that SetTimedWake calls, contexts found by key; the vectors are rewritten in place.

## The MD scheduler and cue keys (1 Nov)

`*(0x6cf1828)+0x40..+0x48` is a binary min-heap of 24-byte entries {double time, uint32 seq, uint32 kind 1..5, Cue*},
ordered by (time, seq); seq comes from the global counter `0x38f52a4` (`MDScheduler_Schedule 0x1122ae0`). A cancelled
entry has no cue. Pop order depends only on (time, seq). The joiner gives each of its entries the session's time and
seq back and sorts the array (a sorted array is a valid heap), then sets the counter.

MD::Cue (vtable `0x2c75170`; `Cue_CreateInstance 0x1111a40`, the static constructors, the MD import `0x11121d0`):
`+0x150` its MD script (a static cue; 0 in an instance), `+0x158` its parent, `+0x160` its static cue (a static cue:
itself), `+0x168` a root instance's creator, `+0x170` its root instance, `+0x180` state, `+0x190` its sub-cues by
static slot (an instance mirrors its static cue's: `0x111dbb0`), `+0x1a8` the root instances it created
(`Cue_CheckConditions 0x111c290` appends; `Cue_Destroy 0x1113900` moves the last one into a removed one's place; the
save `0x111a260` writes them in order and the import rebuilds them in that order), `+0x1c0` a static cue's every live
instance (creation or load order: not portable), `+0x1f8` the activation time. A nested instance is in no `+0x1a8`
list: the first key, which looked every instance up in its static cue's `+0x1a8`, refused at the first heap entry.

The keys. A context: (owner class, owner portable ID, FNV-1a of the script name, script version). A cue: (name, root,
ordinal). The name is the static cue's path key, FNV-1a of `<script>.<root>.<...>.<cue>`: the script's name and the
own name (`+0xc8`) of every static cue from its root (parent 0) down to it. A nameless one below the root, which the
loader does not make, is `#<slot>` in its parent's sub-cue slots. The loader refuses unnamed and duplicate cues, so
roots and siblings have distinct names and the path names every static cue. A static cue has root 0 and ordinal 0.
The root of an instance is the key of its root instance R (`+0x170`): the key of R's creator C (`+0x168`; a static C
by its path key, an instance C by its own cue key) mixed with R's index among the non-empty entries of C's `+0x1a8`.
The ordinal is 0 for R and otherwise a hash of the sub-cue slots (`+0x190`) from R down to the instance through the
parents (`+0x158`). Within one root's tree a static cue has at most one instance, so (name, root, ordinal) names every
cue. Keys that repeat with different values are ambiguous: strict mode refuses them, report mode counts them.

## The static cue path, not the name map (1 Nov)

A static cue's own name is the std::string at `+0xc8` (the XML constructor `0x1111170`, the MD import, a library
user's sub-cue copy `0x1111dd0`, the import's second pass `0x1118d70`); every static cue of a script has that script
at `+0x150`, whose name is the std::string at `+0x18`. The script's name map (`+0x60`) is not a usable key: walking it
in key order with a budget of 8,192 steps reached about 2,700 entries, and the large story scripts hold 2,900 to 4,400
(named cues and libraries plus one entry per library user's sub-cue copy). Every cue named past the budget read as
unnamed, and a join refused at heap entry 179 on a static cue four levels below a root. The key walks the cue's own
fields instead; that path is now every module's cue name too (`determinism/scripts/md/cue_name.h`).

## Pairing without the activation (1 Nov)

The save writes a cue's time with six significant digits, so a loaded activation is the session's rounded: in one
test exactly the 243 heap entries whose activation survives that rounding paired and 11,987 did not. The joiner now
pairs by (name, root, ordinal, kind, state), gives a paired cue the session's activation back and counts one further
off than the save's rounding as far (strict refuses it). Unpaired entries are classified by the first key part that has
no counterpart and sampled with every key part, both sides, for the logs.

## Refusals that name their record (1 Nov)

An early refusal said only `tables:md:22:0/17904/0/0`; another said only `tables`. A refusal now names the capture
part, the site and the progress, then the record that failed: the check and the raw fields it read.

## Identities, gate state and the package (1 Nov)

A save writes runtime IDs and the loader maps them to new ones. The running clients write the portable key (a saved ID
of the boot snapshot or a created ID, `determinism/creation/world_identity.h`) of every runtime ID; the joiner's import
observer records the session's portable key for each imported object instead of the save's ID, so every keyed module
draws as on the session. The gate state travels too: the session tick T (the joiner counts session ticks from T, its
`stats.issued` is T at the admission), the game and real clock bits (restored when the loaded clock differs by under
1 ms) and the runtime ID allocator's next ID (in `native_gate_runtime_ids` set mode the joiner's head skips to it).

The package (`<save folder>/mpjoin/j<T>.x4join`; the format is `tools/dev/native_gate_join.py`'s) is a header, the
sections GATE, IDS, WAKE, WAKEVEC, MDHEAP, MODULES (the join status of every armed module), CTX, LUA and, from version
2 on, the world side table, each with its SHA-256, and a SHA-256 trailer. The portable digest (the client-independent
lines of CTX, WAKE, WAKEVEC and MDHEAP without seq, the fixture views, one line per world section) goes into the SAVED
record: every saver must announce the same one.

The joiner's `gate.join_load(package, sha, mode)` runs before LoadGame: it verifies every hash and arms the import
mapping. At the admission (boot phase 3) the joiner restores clocks, tree, vectors, heap, counter, allocator head and
the world side table, compares the context keys and sets the tick base. Strict mode, the default, stops with
JOIN_STOP_REASON on any difference; report mode applies what matches and reports every difference. Until the handover
tick the joining slot's blob in a permit is the relay's stand-in, not the joiner's own proposal, so `join_own` skips
that comparison for those sources. The snapshot fixture's twelve actors must be saved identities of the package, else
nothing binds them, and the session must be past tick 4, when every client has enrolled them.

The first version did not cover attention levels and nav deadlines taken from the loading frames, a flying ship's
navigation state, the Gravidar round-robin cursors, the listener order of event-driven cues and the loaded objects'
runtime IDs. Later package versions and the sibling modules (`join_ids.h` and others) carry most of them; MODULES
says which modules are carried.

## The join save at the boundary (1 Nov)

The gate's frame hook after step T calls `GameClass::Save 0x9f0dd0` (game `0x3d196f0`, file, name, online 0) as its
only caller `U::UniverseFrameUpdate` does at `0x9fe7ca`, with the MoveWorker's thread clock, view selector and RNG word
copied in for the call. The file lands in the save folder's subfolder `mpjoin`, which the game's save list does not
show. No engine save may be pending (countdown `0x3d198a8`); the one-time "game modified" byte `0x31c20c7` is cleared.
Every present client saves at T, so the save's own side effects (released cues, pathing results) happen on every
client alike. A failed save never stops the session: the client announces FAILED and the relay refuses the join.

The session's view of each snapshot fixture actor at T rides the GATE record, so that a joiner binds what the
session's gate bound (one test's actor was a wreck with its drift controller).

## Pins: X4's code as shipped and as it runs (1 to 2 Nov, 2 Dec)

The session's own modules patch inside several pinned functions (the AI module's call at `0x106e3f6`, the MD script
RNG's at `0x112208b`, the MD resume RNG's at `0x1115bad`), so the live bytes are not the pins at the save tick: a live
test refused both savers with `pins`. Two checks instead. The file check reads each range from the executable file and
hashes it against its pin, once per process (the arming and the load warm it on the UI thread). The live check, at the
save and at the admission, accepts a byte that differs from the file only inside one of this gate's hooks: a call or
jump with a 32-bit displacement (E8, E9; FF15, FF25 through a pointer) into this gate's memory.

Data patches of ours are accepted too while their module says they are installed: the travel snapshot rewrites a
displacement byte inside the Agent update, and a join refused on it once that function was pinned. Bytes our modules
changed before the arming (about 30 ticks before T) are kept: a join refused on an exact-reciprocal rewrite. The joiner
has no arming, so its baseline is taken at the admission, right before the check: on a joiner only the file check
binds. Since the 2 Dec hotfix the file's ranges are read at the running build's RVAs and hashed against that build's
pins.

## The world side table, versions 2 to 13 (2 Nov to 5 Dec)

Each version added what a census at T+1 showed apart. Version 2: HEALTH and POSE (what the save rounds or omits in the
census health and motion domains). 3: SHIELD, NAV, ATTN, KEYS (shield groups' other fields, flying ships' navigation
state, every object's attention level and due, the gate's first-call key tables). 4: PATH, REGION (the pathing
manager's agent batches, the hazard regions' damage field timers). 5: FLIGHT, SPLINE (every navigation Agent's flight
control model and its leg spline). 6: AGENT (the Agent inputs the linear step reads). 7: ROUTE (waypoint entries;
256 per vector since 7 Nov: a late join's ship on a highway route held 68, so its route went out uncarried and it
re-planned at T+2). 8: PARAM, DOCK. 9: STEER, STEERPT. 10: SOLVER (the Agents' motion solvers, in no save; the
constructor leaves 24,126 bytes unset, so only which Agents hold one enters the portable digest) and BULLET (a census;
bullets are in no zone's children vector). 11: GRAV, GRAVC, GRAVS (the radar: the save writes every unit as an empty
`<gravidar/>`, so a loaded unit's first scans post events the session never posts). 12: SPLM and its parts (the save
writes spline models empty, so a joiner's model brakes), GRAVN, GRAVP, GRAVQ. 13 (3 Nov on, sections 36 to 102):
everything later, below. A strict joiner refuses an older package; a report joiner admits it.

Version 13's sections, each for something the load leaves other than the session holds it:

- JOBE: the job engine's schedule (its update runs 5 s after its last run; a load runs a full pass at once).
- EVQT: the events waiting in their sources. A load schedules its own: in one test 9,838 of 10,011 engine parameter
  events were up to 8 s apart. EVQT stays out of the portable digest: two savers' pending events differ (each client's
  own player objects). Since 4 Dec it also names each NPC created event's NPC, because every such event comes from the
  universe's one event source and the source alone cannot tell them apart.
- GRAVD, VIEWK, VIEWF, VIEWP, GRAVB, VIEWL, PEND, LIVEF, SPEC: the component view cache the radar reads. The session
  republishes a low-attention object rarely; the joiner's load publishes every view live, so its radar gained or lost
  contacts. VIEWF went through many forms; the rule that held: the joiner keeps its own words on every component the
  session had in flight and on all its ancestors, and writes the session's everywhere else (most components sit at
  attention 1 with stale poses). SPEC: AddCacheSpecification starts an entry at a random phase.
- SHOOT: the weapons' shoot controllers. The line-of-fire check runs at most once a second; the session's last check
  was clear, the joiner's check at its load came out blocked, so it held fire 27 ticks. A controller made at the load
  also holds a slightly wider aim cone than one made at the session's boot.
- ATTK: the attack throttle times, which the save keeps to four decimals.
- NAVC: a navigation controller's cached transform and velocity, which the load overwrites with the save's pose.
- JOBS: compared only. Writing a job state word changed nothing in the census and the job ships were still built in
  another order; its meaning is not known.
- GONE: the session's census rows of objects gone at T (8 Nov: every saved row). A joiner's rows come from the save,
  which holds the living only: 2,360 rows were only on the session at T+1. The save can also leave out an object still
  in the map at T (a character gone at T+1), so saved rows travel whether their object is gone or not.
- BODY, BUPD, LDC, NAVT, NMESH, NOCT, AGTT, AGCB, PBNK, IKV, RCNT, ECOS, SHPW, TRDN, NPCA, JOBG, CODE, ENGR, SHGR, BNDS,
  OMGS, RESV, PCSV, CONN, WARP, ARES, LSTN, UNDK, SRCS, FOBJ, CUEI, ANIS, ANIL, ZREF, SREF, PMOD, NEED, ACCT, KIDS,
  DOOR, DRON, REFP, SPWN, DKEY, DEFR, BCLK, HWCF: see `docs/native/history/join_world.md`. The record layouts are
  declared in `join/records.h`.
- TURT (5 Dec): every weapon's next weapon-mode update time (+0x360): the save keeps none, so a joiner's turrets fell
  due on other ticks.
- SMOV (5 Dec): a drifting wreck's parts' static controllers: the load left a wreck's engine without one, one object
  apart at T+1 and the nav mesh apart from T+28.
- BAYF (5 Dec): a docking bay's flag +0x36c, which a load sets to 1.

The package reader's seen-section mask became 128 bits wide on 5 Nov, when the section kinds passed 64.

## The joiner's unmatched MD entries (2 Nov)

In report mode the joiner's heap entries without a session counterpart are dropped. Four were cues X4 instantiates on
every load (a signal leak manager, two Patch_Userdata cues, a timelines unlock message): the session ran them at its own
load long before T, and left on the heap they ran at T+1 on the joiner alone.

## JobEngine::Init without its spawns (3 Nov)

A joiner's job ships come from `JobEngine::Init 0xf0b340`, which the module update calls at `0x9eb8cb` on the MoveWorker
after `GameClass::Load` and after the loading mode ends. Init runs its job pass with the initial flag on for every job
of its filter, and the job update `0xf03e40` then spawns what is missing now. Holding all of Init kept the joiner free
of its own job ships, but without Init's bookkeeping its first pass spawned 926 objects the session never had. So the
call goes through our thunk with an empty filter, and the jobs whose own flag (`+0x469`) makes them spawn in Init's
loop anyway get that flag cleared for the call and set back after it. The regular passes then spawn as the session's do.
The older "hold the job engine in every boot frame" path stays in the code, off.

Ships past their time (24 Dec): Init still updates every job, and a job's update removes the ships it ordered at a
shipyard whose time to wait is over (`0xf073e0`, a map in the job's state at `+0x90`). The session's engine comes to a
job only every hour or two (one job every few seconds, more than 1,200 jobs), so such ships wait there for their job's
turn. In a join into a busy battle the joiner's load had removed eight of 703 waiting ships, of five jobs
(`jobs=538:746:0:0:5`, the last number: jobs with another count of waiting ships), and the first step was apart: the
eight were dying there and alive in the session. For the joiner's Init every such time is put off and set back after
it (`jobends=put off:set back:not put off`), so its regular updates remove them when the session's do. Found by
measurement and by reading X4's code; not yet played.

Ships that touch (24 Dec): in five joins, the small and large ships apart at T+1 came only where ships touched at the
join (4 and 2 of them; none in the three joins without a touch). Jolt starts a solve from the pushes of the step
before and takes a pair's old points while its pose stays (`GetContactsFromCache 0x13e10b0`); no save holds either, so
the joiner solved T+1 from nothing. Every playing client now sets the pushes to 0 and empties the list of pairs after
step T, the joiner in its admission (crash note `JOIN_CONTACTS`). X4's own emptying of both caches (`0x13e22f0` with 0,
0) was not used: it ends every touch, and a detector answers that with an animation event no save holds. The
measurement shows the link with touching ships; that the pushes are the reason is read from the code. Not yet played.

Ships stuck together (24 Dec): X4's contact listener keeps a record for every two ships that touch (a tree in the
physics block at `+0x5f0`): how they lay to each other at `+0x50` and an end time at `+0x90`, 5 s on, 30 s for one
kind of body, written anew when they moved against each other by more than 5 m or a tenth of the smaller one. Past the
end time the physics step (`0xba600`) puts one of the two to a free place nearby (`0x835b80`), in every step until the
touch ends. No save holds the records, so the session moved such a ship up to 30 s before the joiner did. In a join
under fire four neighbouring ships were apart at T+1, in their motion only; that this is their reason is read from the
code, not shown. Every playing client now sets each record after step T as if its ships had moved, so the next touch
writes it with T+1's time as the joiner's (`JOIN_CONTACTS stuck= ended=`; `JOIN_TOUCH` names the ships and the time
left, below 0 for a ship X4 was moving; after T+1 again, and `JOIN_TOUCHES` how many: both PCs must say the same).
X4's answer to a touch that is new or old differs in a counter and in one byte of the collision event, which four of
its ship scripts and some tutorials hear; the joiner still counts an old touch as new there. Not yet played.

How the ships moved in step T+1 (24 Dec): the session's PC and the joiner both write every body's speed, push and place
as hashes (`JOIN_MOVED`) and the pushed ships in numbers (`JOIN_PUSHED`). A push apart is a touch or a hit, a speed apart
with the same push is steering, a place alone is a ship put elsewhere. For the four ships above: they flew against each
other at 29 to 189 m/s, so the records of ships that stay together need not be their reason.

Shots in flight (24 Dec): a hit on a player's ship is told by the shot's name (`hit_native`), made at the shot's first
ray from the step, its gun and its place among that gun's rays. No save holds it, so a joiner named the shots in flight
anew at T+1 while the session kept its names. Every playing client now forgets the names after step T, with the told hits
still waiting and the names used up (crash note `JOIN_HITS`); the package's own copies of those two (`pilot_join.md`, hrI
and hc) stay out at the joiner. A round's first step starts without names on every client (`hitn_forget`), and at T+1 all
name the shots alike: a zone moves its shots by runtime ID, measured equal on host
and joiner on 4 Nov. A shot whose gun has left the game gets no name on any client, since a joiner's load has no gun for
it. The price is the hits told but not dealt by T. Found by reading; not yet played.

The last hit of step T, and the heat of the guns (25 Dec): a join into a battle parted 55 steps after the save, one ship
flying otherwise. Two causes, both cured, NOT PLAYED:
- Of five hits on a player's ship that counted in step T, four shots ended with their hit; the fifth was in the package with
  its old end 44 steps later. X4 writes a new end into a list of its own first and brings it to the shot when the next one
  posts an event; behind the last hit of a step nobody did before the save. Now the hits' part empties that list itself
  (`hitn_settle`, count `settled=` in HIT_CLAIMS_STATUS). `ends=` in the crash note `JOIN_HITS` counts the shots whose end
  still waits there at T: a last hit of X4's own. It should be 0.
- Two guns were hotter than the host's from T on. A gun that begins to fire during the load takes X4's heat for a beginning
  although its shot is held back. The package now carries the heat of the guns (`JOIN_ATTK_HEAT`, status `gun_heat=` written,
  equal, without a heat here, cooled), and the moment a gun has cooled down comes as the host's own waiting event. A gun
  without a row is cold at the host, so the joiner's is made cold too: it may have begun to fire during the load.

Open route questions (24 Dec): in a join without a battle one small trader flew otherwise at T+1. It had asked X4's
calculator for a route around obstacles and flew a preliminary one; the session took the answer at T+1, and the
joiner had neither question nor answer (the package names such a ship, `splm why=requests`; three of eight joins had
one or two). A question lives a step or a few, so the saver now declines a save while a ship has one
(`path_questions:N`) and the relay asks for a later step. A ship in X4's cheap update can keep its question for long:
after twelve saves declined in a row the next goes ahead, as before (crash note `JOIN_QUESTIONS`). Removing the
questions on every client instead was not done: the ship's preliminary routes and its questions are counted in step,
and a route without its question ends early when the next answer comes. Not yet played.

An open call (24 Dec): the question a call or a notification asks a player is X4's own object and in no save, so an
answer given after the join would act on every client but the joiner. The save waits for it too, in the same test
(`call:1`), up to eighteen times in a row: the relay stops after twenty, and a join is worth more than one call. With
sector loading and two or more savers nothing of this declines a save, as for the route questions. Found by reading.

Walking people (24 Dec): in the same join one crew member on a player's bridge stood elsewhere at T+1. Of 7,979 people
it was the only one walking, and in the six other joins with world records nobody walked and no person was apart. A
walker is an agent of X4's crowd in the room's nav helper (docs/native/history/crowd_watch.md); no save holds it, and
the joiner's room makes its mesh in the first step, so the joiner's walker stood still there. For a while the save was
declined while someone walked too, for eight saves at most: on a station nearly always, and there a join still parted.

Now every walk starts anew at a join, on every client in the same steps (`session/join/join/crowd_hold.h`). After step
T everybody is taken out of every room's crowd, with X4's own call and before the save, and for twelve steps X4's
lookup of a room's helper (`0x75b300`) answers none on every client: its first instruction is replaced. That is X4's
own case of a room whose mesh is not made yet, so its twenty callers do then what the joiner's do: a walker stands and
keeps its goal, which the save holds, and a walk that starts there ends at its goal at once. After step T+12 the lookup
is X4's again, the crowds' last step times and path queues are set as new, and everybody is put back in the order of
the runtime IDs, which gives each the same place on every client. X4 asks for the walkers' ways again by itself. So a
walker stands for 0.4 seconds at a join, and the save waits for none.

X4's check of a dock's places for people (`0x6b2c60`) uses the same lookup, and it drops the old places first. The
joiner's docks get their mesh within the twelve steps, so they would have had no places afterwards, and the first script
that looks for one would have parted the game. So after T+12 every dock is checked again on every client, by X4's own
call for a moved fence (`0x80e7d0`: the places, then the people).

Crash note `JOIN_CROWD` (out=1 after T, out=0 after T+12 with the docks checked, the number of people and a word over
their order; `known=0`: another build's code, nothing was done). The Linux gate does not have it. Tested against the X4
image and a played crowd, not yet in a game.

Every saver must answer alike, because X4's save itself changes the world. With sector loading on, a room has its
crowd only on the PC of a player near it, so with two or more savers nothing is declined there (a third player's join
can part as before); the saves asked for are counted before every other busy test. The three older reasons, queued path
orders, collisions and steering jobs, come from each PC's own world too and follow the same rule since 24 Dec: before, one
saver could decline while the other saved, and the two players who already play would have parted (read, not seen in a
game). Now at most the joiner lacks something, and crash note `JOIN_BUSY_KEPT` says what. One PC deciding for all would need the relay to hold the steps after
T until its answer is there; that is not written.

Ships in an area that hurts (24 Dec): the physics step posts a SensorTriggeredEvent (`0x2b9e880`, type 0x1a2) for each
object inside an engine's exhaust or a blast, dealt in the next step (`U::AreaDamageSensor`, `0x87c380`). No save holds
them; in one join into a battle 46 waited and six large ships had other health and shields at T+1. The sensors have no
portable key, so every playing client drops the ones waiting after T, before the save, and the joiner its own (crash
note `JOIN_SENSORS`). The price is one step of such damage at a join, a blast that fires in just that step included,
and a mine that a ship touched in just that step stays silent for that ship, on every client alike.
That those six ships were hurt by these events is inferred, not measured. Not yet played.

## The joiner's boot event passes (3 Nov)

A load delivers the events due at its time before the first gated tick: `EventSystem_ProcessDueEvents 0x99bb50` from
`GameClass::Load` at `0x9f0a43` and from the frame update at `0x9fdf86`. The session delivers those events in its pass
of T+1; the joiner's boot passes delivered them before the admission, whose AI and MD state then overwrote what their
handlers did. Holding both passes whole removed that, but then the load's own events (4,096 NPC created, 6,748 joined
formation, 11,899 Gravidar access updates) reached the admitted MD at T+1. So the hold is by class: the classes the
session had due at T. Each such due event is swapped in its source's tree for a stand-in whose type nobody listens to,
and kept; after the admission the kept events are posted again at their times.

Holding all events (5 Dec, `native_gate_join_hold_all_events` with the session filter): a docking bay's load posted
an open-fence animation event due at the load's time. Where its class was held, because the session had others of it
due, the repost opened the fence at T+1; where it was not, the boot pass opened it before the admission. Either way
the bay's fence listener asked for a nav mesh rebuild at T+27 that the session never asked for. So the hold keeps the
due events of every class, and the session filter gives back only what the session had due.

## Wake masks at the admission (3 Nov)

A context keeps its wake mask set until Move runs it and asks for no second place in a vector while it is set. Two
pilots' contexts queued in the joiner's boot lost their place when the vectors were emptied but kept their masks, so a
wake at T+1 never queued them again and they never ran. The admission now clears every mask and gives the session's
queued contexts theirs back.

The place in the vectors (24 Dec): the contexts were put back in place, where the joiner's own vector had room. X4 uses
the two vectors in turn and its load queues into the first alone, so contexts the session had in the second were dropped
(`vec_missing`). Nobody saw it while X4 ran its scripts at the end of a step, when both vectors are empty; with
`X4MP_V3_SCRIPTS` they wait for the next step, and the joiner's first step ran 295 scripts where the session ran 301. Now
both are emptied and filled by X4's own `RequestWake`, which gives a vector its room.

## The construction ID counter and the job generator words (4 to 5 Nov)

X4's construction ID counter (`0x38f4dd0` under the lock `0x3d6b940`) had drawn five more on the joiner's load; the
session's value at T rides the GATE record. The job generator word (`*(job+0x528)`, which the ship generator draws its
macro choice from) is seeded at import and advanced by every spawn; the save does not hold it, so a joiner's job spawned
other ship macros four draws behind the session's (JOBG).

## Hooks for other layers at the admission (4 Nov)

A layer that rebuilds objects the save holds in another form (the pilot layer's loaded PlayerController) runs right
before the runtime ID skip, while the joiner's load list still takes every shared allocation. The pass layer (region
camera, mass traffic, travel snapshot) runs the joiner's synced pass of T once the tick base is T, so that T+1 starts
from the passes of T as the session's does: without it, those three were apart at T+1 only.

## Fixture flight generations (4 Nov)

The session's eleven live fixture actors had steering samples seeded once, the joiner's none, because it registers the
loaded model already seeded. The generations ride the GATE record.

## Created census rows at T (7 Nov)

A created object whose census row the session holds travels with a flag in IDS, so a joiner takes the row at its first
capture even when the object is gone by then (four such rows at one capture).

## Path orders (7 Nov, 26 Nov)

`g_PathingManager +0xb8` is a list of queued Path orders that the frame dispatch swaps out under a lock and runs: a
std::list of {`+0x10` a key, `+0x18` a Path order} with a sentinel head and its size at `+0xc0`, swapped under the lock
`+0x90`; each order's slot 1 runs with the Agent its key names (the map `+0x130`), then slot 0 destroys it. A
one-shot breakpoint after the admission showed the joiner's first flight model change came from such an order at T+1:
the load had queued orders the session's frame T ran long before. The joiner drops them at its admission. On 26 Nov the
saver side followed: orders that step T queued after the frame's dispatch run at T+1 and are in no save, so the join
save is declined as busy while the list holds any and the relay asks again a few ticks later (an abort order there set
an Agent's re-plan flag on the session only, and the pathing banks parted at T+5).

## Shape refresh and shape hold (6 to 11 Nov, 5 Dec)

A body's compound holds its parts' poses as of its last shape refresh (`XPhys::Body_UpdateShape 0xbff80`), due per
shape holder. The session's due times ran on from long before T; the joiner's started at its load. A bullet met a
fixture ship's moving part 0.83 units apart on the two. With the shape refresh every client forgets its fixture holders
after T+1, so every holder refreshes at T+2 from the same poses with the keyed draw. On 10 Nov this covered every body:
a ship rebuilt inside its old wreck was moved out at its next refresh, 255 ticks later on the joiner. Every zone's mass
traffic is made anew in the same step, since its members are in no save.

Bullets are cast in the Move passes before the scene step refreshes any compound, so the casts of T+1 still saw the
session's compounds up to five seconds old and the joiner's as its load built them: a bullet missed a ship on the
session and hit it on the joiner. The shape hold (11 Nov): the session forgets the holders after T-1 so the scene step
of T refreshes every body from the poses of T; after T every holder's due goes one and a half ticks past T; the joiner
refreshes every body at its admission with the thread time at T's. A real run joined with no digest mismatch where every
run before parted at T+1. On 5 Dec a playing joiner learned to hold the shapes of a later join's T as well.

On 25 Dec the session learned to force as well. In every late join of a battle looked at, the big ships' shapes had the
same parts at T with some of them elsewhere (JOIN_PARTS), and a carrier's first parts stood alike on the host in games of
different T and differently on every joiner. X4's own refresh passes over a part whose hull is one with its ship's
(component slot 0x1310, unless the node it hangs on is animated) and over one that neither moves (slot 0x1420) nor has an
animated node (0xc6560); such a part keeps the place it had when the body was made. The third argument of 0xc2c00 passes
over none, and only the joiner gave it. Now every client does, after T, before the bodies are captured. No package
changes. Seen in a hit of step T+1 of 50.659 in the session and 50.645 on the joiner; that this is the cause of it is not
shown.

## The admission's other carries (9 Nov)

- MD muted for the load's NPC created events (a join default): a load raises one for every loaded NPC and MD heard
  them at once, past the boot hold, starting a state machine early. The game's own script notes that the event is not
  meant for NPCs a load creates. On 4 Dec the repost learned to keep only the NPC created events the session had due at
  T, by their NPC: the class hold had posted again all of the load's, and the joiner's MD started a machine for an NPC
  the session's did not.
- Boot hold by session due (a join default): only the kept events whose source and class the session had due go back.
- Cue ordinals (CUEI): the cue save writer does not write a cue's runtime ID. It looks the cue up in the script value
  table `0x31be0c0` and writes that ordinal. The table is empty after the save: Save builds it and `0xcbdc30` clears it
  at the save's end (its only two callers), so the capture runs at that function's entry through a one-shot int3, armed
  for the join save alone.
- Hold fire and hold bullets: a joiner's weapons make no shot and its bullets do not move between the load and the
  admission. A shot of the loading frames is one the session never made.
- The kept events' reference: `PostEvent 0x99a3f0` stores the source's handle at event `+0x10` and takes a reference.
  A kept event posted again left the load's reference for good, so a killed source was never deleted (three computers
  of a corvette: two references against one, alive at the end). The repost now gives that reference back. The handle
  is the source's control block (slot `0x11a8`: the component's `+0x38`, count `+8`, state `+0xc`); in state 3 the
  source is being destroyed, PostEvent deletes the event instead and its destructor gives the reference back.

## The package off the frame (23 Nov)

A late join's 192 MB package held every client about 3.3 s after the save and the capture (write and hash about 1.9 s,
build 1.4 s). A worker thread now builds, writes and hashes it; the step boundary takes its result. Two partings seen
while moving it belonged to the join tick, not to the worker.

## The raw join save (4 to 5 Dec)

X4 compresses its save on one thread the step waits for. The join save is now written raw and the writer thread gzips
it (2.07 s save, 3.4 s gzip off the step, 33.9 MB); X4 at deflate level 1 took 2.81 s for 48.3 MB. The file's hash uses
BCrypt's SHA-256 (about 0.2 s for 343 MB): the portable routine held the step 4.2 to 5.3 s on a second test PC, longer
than the compression it saved. Deleting the 359 MB raw file took 62 s there (the virus scanner reads it first); with the
delete before the package, SAVED came 90 s after T and the relay refused the join, so a thread of its own deletes it at
the lowest priority. The deflate level rewrite stays as an option and serves the periodic saves: X4 writes a save
through zlib's gz layer, whose `gz_init 0x12d2cc0` is `deflateInit2_`'s only caller and asks for the default level.
`deflateInit2_` picks it by `cmp edx,-1; mov esi,6; cmovne esi,edx` (`0x12d52b6`, 11 bytes); for one save call those
bytes are `mov esi,L` and a 6-byte nop, and they are back right after it, since the gz stream is opened, written and
closed inside the call. The file is a standard .xml.gz either way.

## The unpaused clock (6 Nov)

NPC speech lines end on X4's unpaused clock. With the speech clock module every session client sets it to one value at
its first gated frame and adds each frame's step, so at T all hold the same double; a joiner's own boot left another
value, and the module would set the start again or refuse. The saver's value rides the GATE record and the admission
writes it and marks the speech clock set.

## Diagnostics for one investigation each (3 to 8 Nov)

- AI watch rows: the watched owners' AI contexts at T, T+1, T+2. They found the lost wake masks above.
- Job watch, job raw, job dump, job queue and job count rows, and the object code counter's changes before them: a job
  built a different waiting ship on the joiner, and later the joiner's jobs spawned fewer ships in another order. They
  led to JOBS (compare only), JOBG and CODE.
- The transform publication watch at five PropagateCacheFlags call sites (one crosses a 64-byte line and stays native).
  It served VIEWF, LIVEF and SPEC.
- The one-shot breakpoint after the admission (an int3 at a chosen RVA, the first caller kept): it found the Path
  orders. A second thread of a parallel pass can hit the same int3 before the byte is back; it resumes (8 Nov).

## SETA, the census at T+1, absent slots, the missions table (3 to 6 Dec)

A joiner starts at normal speed, so the session declines the save while SETA is not at rest. The census at T+1 is read
whole on saver and joiner (5 Dec). The session's absent-slot state and its missions-per-player table are restored
natively at the admission: the probe restores its Lua lines only after T+1 was issued, and a second joiner stopped in
its first step on a slot that was still absent there; the probe's later restore writes the same values.

## Appendix: the package's records in detail

What each record of the world side table holds, as the capture reads it (`session/join/join_world.h` captures and
admits them; the record types are in `join/records.h`; the byte format is
`tools/dev/native_gate_join.py`'s). Offsets are X4 9.00's.

- SHIELD (v3): a destructible's shield group's other census fields (delay `+0x48`, rate `+0x28`, factor `+0x50`, the
  modifiers' three factors and whether it has them `+0xa0`): the census hashes them with value and changed time.
- NAV (v3): a navigation controller's refresh time `+0xc0` and its cursor `+0xc8` as the census reads it (relation to
  the read selector `0x38f4ee4`: 0 the read bank, 1 the write bank, 2 none), the parameter due `+0xd0` and enable
  `+0xd8`, the obstacle probe's due and enable, and both pathing state banks by role (0 the bank the read selector
  names, 1 the other): six vectors' x, y, z lanes, two references and the pending entry as portable IDs, the
  transition count, mode `+0xcc`, eta `+0x150`, arrived and notified `+0x159`, `+0x15a`, layer `+0x15b`.
- ATTN (v3): every present object's attention level `+0x1ec` and, for an Object, the attention timer's due `+0x2e0`.
- KEYS (v3): the gate's insert-only first-call tables, so that the joiner's first admitted call is no first call where
  the session's was not: 1 attention_all, 2 the nav probe init, 3 the nav parameter init, 4 and 5 the fixture actors'
  attention and navigation first refresh.
- PATH (v4): the pathing manager as its next pass will find it at T+1, sorted by (kind, vector, batch, position): kind 0
  one record per batch vector (its number of batches, AssignAgentToBatch's round-robin index); kind 1 one per batch (its
  member count, its cursor's index in list order, its flag byte: its first 100 agents always get a full update); kind 2
  one per member in list order, by its Agent's owner; kind 3 one per Agent on the new-agent list.
- REGION (v4): every hazard region's damage field: the field's index in the region's vector, its last and next pass
  times (`determinism/random/region_rng.h`).
- FLIGHT (v5): every navigation Agent's flight control model (`Agent +0xf10`). A linear model carries what its step
  integrates from: the target state, the leg (flags, start position and time, the time of the last step, from which the
  step's dt comes unless it is -1, progress, the new-leg flag, speeds, length, the leg's basis), the leg spline's scale,
  length, minimum and maximum, and its flags. Another model is carried by kind only.
- SPLINE (v5): the linear models' spline vectors: one record per Bezier segment, the parameter pairs 20 per record.
- AGENT (v6): one record per FLIGHT record: the Agent's accelerations, angular rates, speed limits, throttle rates,
  arrival distance, formation speed, turn rates and pending factor, its mode and re-target bytes, the lengths of its
  waypoint vectors and of the member vector of the group it leads, and whether it follows a formation.
- ROUTE (v7): per AGENT record a head (the linear model's SetState word, the Agent's four route references, the two
  lengths and the route bytes), then the waypoint and pending waypoint entries (`U::Path::FlightPoint`, 0x90 bytes),
  each with its reference and its sub-point's as portable IDs. A connection pointer is not carried.
- PARAM (v8): the Agent's three flight parameter slots by role: the read slot, the write slot and the Agent's own copy
  `+0x340`, which the linear step and the Agent update read. The Agent update's scratch inside a slot is not carried.
- DOCK (v8): every dock and undock movement controller: its start time, animation selector, option bytes and the x, y,
  z lanes of its vectors, what the census hashes of it (`determinism/flight/dock.h`).
- STEER (v9): every steering flight control model: its state ranges, its target IDs as portable IDs, its active and
  default behaviours with their carried bytes, the length of its path vector (the points in STEERPT) and of its
  avoidance cache (a copy of the obstacle publisher's list, count only), and whether an async path job was pending.
- SOLVER (v10): every navigation Agent's motion solver (`Agent +0xf80`, in no save; allocated at the Agent's first
  steering or spline step), with every qword that points into the object as its offset and every one into the image as
  its RVA. A linear model's Agent keeps a dormant solver of an earlier fight; at most a few hundred of them travel.
- BULLET (v10): a census of the projectiles in flight at T, from the component registry (bullets are in no zone's
  children vector), by zone and registry slot, with the shooter, the movement controller and the macro. The joiner
  writes nothing.
- GRAV (v11): every Gravidar unit of the table whose owner has a portable ID: its kind, the four contact lists' lengths
  and its bytes. The joiner writes the radar group's object, the view states and, for an active unit, the times (last
  scan, next due, last has-scanned post, flags).
- GRAVC (v11): the contacts in the session's order, by portable ID. A unit keeps a destroyed contact until its next
  scan, about every 50 ticks, whose apply counts it as removed and posts a has-scanned event. A joiner that left it out
  posted nothing, so its 10 s timer post ran ahead of the session's and the units' has-scanned handlers ran 71 ticks
  early. With `native_gate_join_grav_dead` the joiner writes the dead contact's runtime ID into the list when it is no
  component of its own either (runtime IDs are allocated alike).
- GRAVS (v11): the worker's pending and current sources, every field sector's factor-pass deadline (seen once
  `native_gate_gravidar_deadlines` admitted its first Move) and the Gravidar thread's round-robin sector cursor as
  `native_gate_ai_schedule` expects it at T+1; a cursor of 0 scanned other sector windows than the session's.
- SPLM, SPLME, SPLMSEG (v12): a spline model flies a route of two deques of entries, each owning a heap spline, two
  embedded splines and a request deque the pathing calculator answers. The save keeps none of it, so a joiner's model
  has no route and brakes (two scouts lost 1.4 % of their speed at T+1, a fixture actor stopped). One record per model,
  per deque entry with its spline, and the splines' segments and pairs.
- GRAVN (v12): each sector's zone groups and their neighbour lists, which the Gravidar fills when a zone is added; a
  scan pairs a group's units only with its neighbours'. The session's lists grew zone by zone, the joiner's were built
  at its load, so a 40 km radar found contacts at 26 to 39 km on the joiner only.
- GRAVP (v12): the published view cache poses the radar reads off the MoveWorker. An object out of sector republishes
  rarely, so the session's poses are those of their last publication and the joiner's those of its load. For every
  Gravidar unit's owner and its ancestors below the sector, both views.
- GRAVQ (v12): the Gravidar worker's private command list at T: the pass of T posted its has-scanned events there and
  the publish of T+1 splices them into the event command queue.
- JOBE (v13): the job engine's last run and its round-robin cursor (a job ID); its update runs 5 s after its last run.
- EVQT (v13): every event waiting in its source at T, by source, class, type, place and time. A source without a
  portable ID (a sector) goes by its runtime ID. Since 4 Dec a second record of an NPC created event names its NPC.
  On 24 Dec a join in the middle of a battle parted in its first step: seven shots had hit in step T, their kills were
  due in T+1, and the joiner's repost threw those kills away with twenty effects' fade-outs, because a shot has no
  portable ID and the filter asked for nothing else. The joiner now notes, for each source the records name by the
  session's runtime ID, the runtime ID it has here, and the filter asks with the session's. A shot keeps the session's
  ID (`session/join/join_ids.h`); the load's effect objects do not (1,065 of 1,065 in that join).
  The same join lacked thirteen turret-deactivated events of four corvettes. X4 posts one to the ship for the moment a
  turret will have folded in, 0.4 to 3.1 s after the join there; the ship then plays the animation of the turret's
  place. No save holds them. They are now rebuilt like the other four classes, and a second record names the turret.
  Whether they change more than the picture was not measured; a turret's shot has hung on its frame before
  (`anim_clock.md`).
- GRAVD (v13): every ship's cached parent in both views: the radar's gather drops ships whose cached parent is an
  internal dock, and a joiner added two docked ships at T+1 that the session's scan left out.
- VIEWK, VIEWKC (v13): on the session a docking bay whose ship was built in it after the start keeps its "children
  changed" view flag pending and its published children empty, so its station's radar never sees the ship; the
  joiner's load publishes every view. The joiner writes the flags and, where the session's children are among its own,
  the children in the session's order; it never adds a pointer the view did not hold.
- VIEWP (v13): the settled published pose of every component whose cached parent is a zone, beyond GRAVP's owners.
- SHOOT (v13): every weapon's shoot controller and shot state. The weapon's request check casts a line of fire at most
  once a second and fires only while it is clear; the session's last check was clear, the joiner's check at its load
  came out blocked, so it held fire for 27 ticks. The aim cone (`tol`) of a controller made at a load is five units in
  the last place wider than one made at the boot, and one weapon fired on the joiner only.
- ATTK (v13): an attacked event passes only for another attacker, another method or a second after the last attack;
  the save keeps those times to four decimals, and one attack passed on the session and was throttled on the joiner.
- LIVEF (v13): the transform publication's static bit, set at an object's setup and kept until the next. The session
  keeps the bit of the object's setup, the joiner's load computes it afresh, and an object with the bit clear keeps
  republishing its transform.
- SPEC (v13): AddCacheSpecification starts an entry with an interval at a random phase, so the joiner's load builds its
  view cache entries at other phases; the joiner writes the session's entry into its own of the same kind.
- NAVC (v13): a navigation controller's cached transform and velocity, which GetTransformImpl returns when the state
  is not relative to the parent; the load writes the save's absolute pose into it.
- JOBS (v13): per job, the state's word `+0x48`, compared only; a job is keyed by the FNV-1a hash of its ID.
- CUEI (v13): the cue save writer looks a cue up in the script value table (`0x31be0c0`, a tree of {type, pointer,
  ordinal}) and writes that ordinal, not the runtime ID; a joiner places each loaded cue at the runtime ID its ordinal
  maps to (`session/join/join_ids.h`).
- TURT (v13): a weapon's next weapon-mode update time: the ship's update returns while it lies ahead and else sets it
  to now + 1 + a draw of the thread's word.
- SMOV (v13): a load left a laser tower wreck's engine without the static controller the session's had, one object
  apart at T+1 and the nav mesh apart from T+28.
- BAYF (v13): a docking bay's flag `+0x36c`, which the undock queue's serve asks for; a load leaves every bay at 1.

## A region cell's zone has no key (24 Dec)

X4's region thread makes a temporary zone for each cell of an asteroid field or gas region near a ship. A running PC
gives keys to what the frame's own thread makes, so these zones have none there (`CREATED_IDENTITIES foreign_other`:
16 in a test battle, 5 to 272 in ordinary games). The save holds them, and a joiner's load gave a key to each: they
stood in the joiner's step check alone, and every join while such zones existed parted at its first step (measured on
the released 0.29.0.2 and the line after it: whole worlds of 531,000 objects equal but for these zones). Their
KillCheckEvents were dropped too, because the zone they name had a key on the joiner. Now an object of the join save
that the package names no key for gets none on the joiner (`load_unkeyed` counts them). The list that says so had
4,096 places and a busy save has 5,000 to 7,000 such objects; it has 65,536. The rewritten neighbour lists of the zones
round such a zone keep it (GRAVN extra, up to 256 a sector).

removed by cut group 6a (hot-join closed rows)

**Zones X4 has detached (24 Dec).** A temporary zone that is no longer needed loses its parent at once and is deleted some
seconds later; no save holds it in between. Two gaps parted a late join at its first step while such zones stood (an
ordinary busy save: 4 and 7 of them). A zone with an ID of the save was not counted as gone (only one made in the game was),
so it stood on the session's side alone: now both kinds count as gone. And the session's step check gave a first row to a
zone made and detached since its last whole pass, a row the joiner could not know of: a detached zone gets no first row now.

**A mesh the load asked for (24 Dec).** A ship at attention 9 asks for the nav mesh of its rooms. The load can bring a ship
up at 9 that the session holds at 8 (`attn_high` names it `9>8`); the admission takes it down, but X4's way down leaves a
request that still waits. When the ship went up to 9 within the next steps, the session built its mesh and the joiner added
no request, for the old one waited. Measured on a test build (a busy save, joined at step 2,592): the joiner built that
mesh at 2,594, the session at 2,595, both worlds stayed equal, and the step check parted at 2,596 in its nav mesh part
alone. Now the admission takes back every waiting request whose object no longer wants its mesh (crash note
`JOIN_MESH_REQUESTS`: waiting, unwanted, erased, held, odd).

**The same, from the first game with it (24 Dec).** That rule took nothing back in four late joins into a battle out of four
(`unwanted` 1 to 7, `erased` 0). It asked whether X4's mesh thread holds a build. The thread holds none: it stands before its
take, for our gate is shut until the joiner's first join. In the fourth join only the nav mesh part of the check differed,
from T+3 on: the joiner built the mesh of a ship at T+2, the session ten steps later. A mesh that is there tells X4's
scripts, which put people into the rooms, so this is the world and not a number. Now a thread before its take counts as one
that holds none. Two more ways to part were closed with it. The package names only the builds of meshes X4 holds at T (crash
note `JOIN_MESH_TERMS`), not of every mesh the session ever built: a ship that went down before T and comes up again behind
it is built and counted on both sides. And the saver declines a T at which a request or a rebuild of the session's own waits
(`nav_meshes:`), at most eight times in a row. Tests only, not played.

**The asteroids X4 keeps (24 Dec).** An asteroid that leaves its field does not die. X4 keeps it in one pool for the whole
game and gives it back, with its old runtime ID, to the next field that needs an asteroid of that macro; only without one
does it make a new asteroid. No save holds the pool, and a load empties it. Measured in a late join at step 9,167 without a
battle: of 73 asteroids made in play 26 were in the session's pool, some for thousands of steps, and the joiner had none of
them. So at the next such asteroid the session takes an old ID where the joiner draws a new one, long after the join (read,
not yet seen in a game). Counting them as gone would only have hidden that. Now every client that plays calls X4's own
emptying of the pool in step T-1, on X4's step thread behind the flush of its event queue. The call destroys the asteroids
there, and X4 frees memory and IDs a little later, before the save (crash note `JOIN_POOL`: rocks, emptied, left). On the
main thread our event guard holds that flush back, and the death X4 orders first would meet a destroyed asteroid. An
asteroid that comes into the pool later is the session's alone, so the saver asks for a later step (`field_rocks:N`), eight
times in a row at most on the route questions' counter and, with sector loading on, only as the single saver.

**A joiner's first shots and hits are in its log (24 Dec).** With `X4MP_HIT_LOG` the rows were written every 20 steps. A joiner
that parts stops within a few steps, so none of its rows survived in three red joins of a battle, and its shots could not be
compared with the session's. Its first 60 steps are written step by step now. Diagnostic only.

## 24 Dec: ships that touch at T, two more causes

A join into a 186-ship battle: at T+1 ten ships were pushed otherwise on the joiner, their speeds before the push equal
but for player 1's. The pushes of player 1's ship and its neighbour stood in one ratio on every axis, so these two were
an island of their own, and eight capital and large ships another.

- Player 1's ship was steered by the collision avoidance of its PlayerController (`+0x194d0`, four floats): made at the
  end of a step, used in the next, in no save. join/avoidance.h sets it to 0 on every client after T.
- The eight: the joiner solved 339 touches in 3 islands, so one island had more than 300. Jolt walks two compound
  shapes part by part and joins touches of nearly one direction in the order they come. X4 builds a ship's shape from
  its lists of children; on the joiner those stand in the save's order until KIDS puts them right (714 objects, 1,101
  lists in that join), which is after the shapes were built. join/parts.h puts the parts of every shape in one order
  (portable ID, kind, place, turn) on every client after T. MEASURED in the next traced join: of 448 shapes 408 had the
  same order, 36 the same parts in another order (the six ships pushed otherwise among them), 4 a part more.
- The 4: small ships with their shield generator in the second shape (record `+0x268`) on the joiner only. The load
  brings ships near player 1 up at attention 9, the session held these at 8 (62 crossings, attn_high). That part belongs
  in the second shape only while the part or its owner is at 9; the change of level takes it out and asks again. X4
  writes the ship's level first and then runs its parts. The admission went by portable ID, the parts sort before their
  ship, so each was asked while its ship still stood at 9. admit/attention.h now changes the parents that cross 9 first.
  MEASURED: the eight crossings kept in attn_high are parts of two of the four ships. The effect of the wrong part (a
  shot that meets the shield's shape on one client, the hull on the others) is READ, not seen.

Rows for the next one: JOIN_STEER_IN (join/steer_in.h, 25 Dec: what every steered ship steers by at T, a hash per group;
the first group that is not equal names what the join left out; the same again after T+1, where a behaviour X4 made
anew in that step shows), JOIN_PAIR, JOIN_SHAPE, JOIN_PILOT, JOIN_AVOIDANCE,
JOIN_PARTS (join/pairs.h, avoidance.h, parts.h; 25 Dec: JOIN_PARTS_SHAPE names the shapes whose parts stand elsewhere
at T, JOIN_PARTS_POSE has the places and turns of a big ship's parts); native_gate_physics_trace with _saved and _children shows every body, part and touch of a step.

25 Dec, two joins into a battle: in step for 35 and 236 steps, then one ship flew otherwise at the joiner, with every
JOIN_STEER_IN group and every obstacle list equal at T and T+1. X4MP_JOIN_LOOK=n (join/look.h, off when not set, read
only) writes those rows, the ships' waiting scripts and the obstacle octrees shown for n steps behind T, on every client.

## 24 Dec: a third player joins while two are apart (Dynamic Sector Loading on)

Every present client saves at T and tells the relay the key of its package, the client-independent content of the whole
world. With the loading on and the players apart each PC works out its own neighbourhood finely, so two keys never agree.
The relay compared them until the file savers' records were in: a third player's join was refused (`saver_disagree`)
whenever another player's PC was done with its save before the host's, and went through when the host's was first. Found
by reading, not seen in a game.

From the first step in which the players are apart (ticklog.satt_part) a client tells the key OWN_WORLD, 32 zeros, and the
relay compares only the keys that are told; its row says `key_not_compared slot=K`. Two players on the host's own PC are no
exception: their worlds differ as well, and the joiner loads the first one's. The real key stands in the client's own
JOIN_RESULT row and in the package. With the loading off, or the players never apart, nothing changes.

## 24 Dec 2026: a host who talks while a friend joins

X4 saves no game while its own player talks, sees a cutscene or a call video, or sits down (`0x9f2510`, asked by the save
itself). The saver answers `not_possible` then, and the join failed at once. With one saver the relay asks again now, as
after `busy`, every 3 s for 2 minutes (TALK_WAIT_S, TALK_EVERY_S in tools/dev/native_gate_join.py), and one chat line on
the saver's PC says that a friend waits and why. With two or more savers the join still fails: the others
saved at T and this one did not, and as X4's save itself changes the world, asking again does not mend that. OPEN: a rule
every saver can follow from what all of them know (who talks), before T. Python tests only, not played.

## 24 Dec 2026: a join while a player launches missiles

A launcher's controller is in no package, so a joiner refuses a step T in which a player's launcher shoots
(`missiles_at_T`, pilot_join_modules.h). Until now only the secondary trigger with a target did that; with both triggers as
in X4 (`native_gate_pilot_fire_both`) every held primary trigger of a group with a launcher in it does. The save now waits
as at `seta`: busy, `launchers:K` (the player), and the relay asks again some steps later, 20 times. The launchers' record
is the simulation's, so every saver answers alike. Tests only, not played. OPEN: a trigger held longer than that ends the
join.

## 24 Dec: a joiner that says nothing any more

MEASURED: a joiner's X4 crashed 271 steps after its join. The relay measures its rate between reports only, so it kept
the last one, held the session at half speed for two minutes and placed the handover to nobody. Now a joiner that
replays and sends neither a report nor NGBUSY for `JOINER_SILENT_S` (30 s) is lost (`joiner_lost:silent`), one that only
says it is busy after `JOINER_BUSY_S` (120 s): the join ends before any handover and the session goes on at its speed.

## 24 Dec: the ready file of a join that is over

READING, not played. The early joiner's probe waits in the start menu for `native/join-ready.lua`; nothing ever took that
file away. A player who dropped in, left and dropped in again with the same X4 had the first join's file there from the
first frame: X4 would load the first join's save with the new session's token. And X4 back in its start menu by its own exit
(no resync, no Back of ours) has the left game's interface, which found the file and would load that game again; the cure for
a normal round (`netlobby.second_used`) does not reach it, a joiner has no common load second. Now `hotjoin.EarlyJoin.forget`
removes the file before a kept X4 gets the next join's config, and the launcher marks it `used` once the joined game plays: a
loaded game's interface still takes it, at every reload of the interface; at the start menu a used one starts nothing, and the
probe asks for the launcher's menu word there (`X4LAN_AGAIN_ARM_AT`), as after a normal round.

## 2026-12-24: effects that come once in a while (join/effects.h)
MEASURED in a late join into a fight (T 1,808): in the first step the joiner made 28 effect objects and the session 19;
one shot hit a ship in that step. In a join in quiet space both made the same. (The five object numbers this join ended
for had another cause: the next section.)
READING: X4's effect manager holds an effect back whose definition has a `timeout`, by object, until a game time
(SpawnEffect 0xd73e00, a map at manager +0x10); the manager is made anew at every load, no save has the times. In the
game's data nine definitions have one, all flashes of shields, 2.9 s. The rows of a game that name the effects were
still missing when this was written. The ship X4's own player is in has such a time too, for its effect of high speed
(U::Object +0x3c0, Move 0x6ccf90): found by reading, a join with player 1 in travel mode.

Every client ends these times after step T, the joiner in its admission; nothing goes into the package. Row JOIN_EFFECTS.
Not covered: the time a region that does damage keeps for the flashes in the cockpit (+0x1120, 0xee1a50). Not played yet.

## 2026-12-24: the scripts X4's save runs (join/cues.h)
MEASURED: two late joins (T 1,808 and 1,970) ended at T+1 for the check alone. The joiner's next object number stood
five higher than the host's; in nine others it was the same. In the second one the host's row of T+1 has five objects made
on the gate's own thread, which made none in 10,248 other steps, and after T+1 both had the same number again; all script
rows, bodies and the world's sum were equal. The gate's thread runs the join's boundary and in it the save.
READING: GameClass::Save (0x9f0dd0) runs the mission scripts' scheduler (0x1121f80) before it writes and applies every
state that waits (kind 3 of its heap, Cue_ApplyPendingState 0x111e0a0), in a loop (0x9f1441) until none is left. A cue that
starts there takes numbers. The check of T+1 told the number read at the end of T, before the save; the package holds the
one after it. With three players it is no false alarm: only one client saves, and the third starts the same cues in T+1,
among that step's other objects.

Every playing client now runs that loop at the boundary after T, before the queued Path orders and every busy test, and
reads the number again; the save finds nothing left. Rows JOIN_CUES and, should X4's save still make objects,
JOIN_CUES_SAVE. A periodic save has always run the loop on every client in the same step. The objects stand in the session's
RUNTIME_IDS_ROW of T+1 and not in the joiner's, so count, seq and sum of that one row differ where cues > 0. As in every
save, a state applied so runs outside the frame of the cue's owner (mission_owners): closed on 28 December, below.
The native Linux gate has its own boundary (engine/linux/gate_join.h) and does not have this. Not played yet.

## 2026-12-28: a script of player 2 to 8 in a save (join/cues.h, SAVE_SCRIPTS)
MEASURED (a game of two, both logs): the session stopped for both players in the step of an autosave, reason 161, the
refused entry a mission script of player 2, called from GameClass::Save on the main thread. READING: the loop above runs
in every save of ours, not in a join's alone, and there it had the main thread's name. A player's scope opens for the
step's thread only (pslot_scope_begin); a refusal ends the session. A state that waits is enough, whatever its time: any
script of player 2 to 8 that ended behind the step's own run of the scheduler leaves one.

The loop now runs as the step's thread wherever it runs: the MoveWorker's clock, view and random word as before, its
thread identity (move_worker.h) and its name (ui_thread), the last two for the scripts alone. It runs behind the step a
save was asked for on every client, ahead of the save's checks, so that a client that cannot save does not run the same
scripts one step later; and once more right before X4's call, for the save at a quit. The random word is not kept, as in
X4's own save. A save is no longer tied to native_gate_join_shape_hold; the loop at a join's T still is.
Not covered: the save behind a desync or for a Resync may be tried again by one client alone (its worlds are unlike
already, or everybody loads the host's); the native Linux gate (its own save path). Not played yet.

## 2026-12-24: the traffic ships X4 keeps for use again (join/spare_ships.h)
MEASURED in a late join at T 1,820, player 1 docked at a busy station since 36 steps: in T+1 the session had 33 small ships
(132 objects) that the joiner had not, by every count of the admission (`left_out=116`, 33 missing in a dozen sections). All
33 flew again in the station's zone five steps later, with their old identities. The same join with player 1 still on the
way was equal in T+1.
READING: a traffic ship that leaves goes into a tree for use again (docs/native/history/ui_holds.md): a hold, no parent.
Without a parent it is in no save. The quiet window of 26 Nov puts every ship near a player there at T-6, and a ship that
left at any time before may lie there too; the traffic of T+3 takes them out in the session and builds new ones at the
joiner. The game's own end for such a ship is the one it uses for every object that lost its parent (0x3e5680, 0x3d7010):
the last hold given back, a KillEvent 'removed' in the next step.

Every playing client now ends the ships in the tree at the boundaries from T-6 to T-1, by runtime ID, and clears the tree
once all are dead. Row JOIN_SPARE at T, left=0 held=0. Nothing goes into the package. The native Linux gate has its own
boundary (engine/linux/gate_join.h) and does not have this. Not played yet.

## 2026-12-25: nobody walks on over a join (join/crowd_hold.h)
MEASURED in one late join of a new game (T 3,830, ten people in five rooms): the crowds were put back at T+12 with the same
people in the same order on both PCs, all was equal to T+16, and in T+17 the session alone made the six objects of a walk
that ends (the cue of NPCWalkFinishedEvent). At the joiner that person walked on.
READING (X4 9.00). X4's step of a walking person (0x6c2bd0) ends the walk of somebody who began more than 5 s ago and has not
moved for 0.1 s, unless an animation of a turn is on its way; the twelve steps of the hold are 0.4 s, so every older walk
looks stuck behind it. The walk's own ways to an end (0x5732d0) tell the script only when a way was asked for (+0x8a), a byte
the save leaves out. The person's animation, which the step asks for its place, is in no save either: the join carries which
one it is, not how far. Which of these words was the unlike one in that game is NOT known.

Now every walk ends with the hold, on every client in the same step and in one order: when a person is back in the crowd,
`+0x8a` is set and X4's own call (the person's vtable, slot +0x1d40, as 0x5732d0 calls it: U::NPC and the other people have
one each; tell, with the pose of the walk's end) posts the event that puts them at their
place and tells the script. So none of those words outlives a join. What it costs: crew who walk near a player at a join are
at the end of their way at once. Row JOIN_CROWD out=0 has `ended=`, the same on every PC; 0 = nobody walked, nothing shown.
Not covered: a player on foot, a player's stand-in figure (its own cue sets it), walks in rooms without a crowd (they stand
still on every client). C only; the native Linux gate has its own boundary and does not have this.
C test with a played crowd. NOT PLAYED.

## 2026-12-27: a friend joins while the host is at a station (join_load/hold.h, FOBJ, FLIGHT)
MEASURED in two late joins (late-walk-0295z: the host on foot in a station; late-dockseat-0295z: the host in the chair of a
docked ship): all four sums parted in the first common step. Beside the host's own body (docs of 26 Dec) four things were
unlike, none of them in the green joins with the host in open space:
1. Four advertising signs that the joiner alone had. READING (X4 9.00): U::Highway's attention change (slot 701, 0x5ffb60)
   puts up a highway's signs at a rise to level 5 when it has none. A load raises every level from 0.
2. Three asteroids of 166, at the joiner without a parent and at level 1. READING: the import (0x7685b0, for the regions of
   the player's sector) puts each saved object into its field's list and destroys it when no cell of the region store holds
   its place (0xeed700). The cells of a load lie around player 1, no wider than objects are made (a radius row's second
   number); a region's step keeps an object to the row's fourth. An object that leaves its field where no cell takes it
   back stays in the world, and its runtime ID waits in the region (+0x2a0) until a cell takes it or nobody attends it:
   the session's three were most likely there. The region's step could take one out as well (0xedc540).
3. The resource area of 157 asteroids (spwn=1:0:1:157:0: none written, 157 counted as apart; in open space all were
   written). The same pass had given them their field, and SPWN writes to an object that has neither.
4. Four ships in the tubes of highways: HighwayFlightControlModel was not carried (flight= other).

Now a joiner's load leaves out two calls of X4, the one that makes the signs (0x6005f4) and the one that fills the regions'
lists (0x8dcbff), and no region steps in the loading frames; all three are X4's own again at the admission. READING: that
pass has no other effect in a load (a cell just made has no records yet to add to), no other code reads the list it works
off, and the regions of every other sector come in without it. FOBJ then fills the lists, SPWN the fields and areas. A
region's waiting list goes with the package as one more field of it (JOIN_FOBJ_WAITING; an older joiner counts it missing).
A highway model goes with the package: 0x78 bytes from +0x20, the ship it follows (+0x60) by its portable ID; no pointer is
among them.

What a game must show: spwn= all written, fobj= no conflict, JOIN_LOAD_HOLD signs=1 objects=1 back=1, and both players
through the field and back behind the join: whether the joiner's new cells make a rock that is there already.
C tests on X4's image and with played worlds. NOT PLAYED. The native Linux gate has its own boundary and does not have this.

## 2026-12-25: what a trader's search reads, look after look (x4/join/trade_look.h)
MEASURED in one late join into a saved game with a hundred traders: both PCs equal for 3,510 steps, the whole worlds' records
equal at T and at T+3,467; then the search of one free trader found an offer at the joiner and none at the other PC. No row of
ours holds what a search reads, so the unlike field had no name.
READING (X4 9.00). A container keeps its offers (+0x8f8, +0x910) and what is reserved with it (+0x980: who, ware, amount,
until when). The numbers of both are in the save in full (session/join/join_precise.h), so no rounding. But X4 writes a
reservation only while it holds (0x3f2790 asks 0x4133e0): one that has run out, or whose owner is gone, is left out, and in
the session it stays in the list until the next search of that container (0x412490) takes it off and gives its amount back to
the offer (0x413480). The joiner's offer keeps the smaller amount until its next update (X4 plans one 1,200 s ahead). Whether this is
what parted that game is NOT known.

X4MP_JOIN_TRADE=n (off when not set, read only) writes the rows on every client after T+1 and every n steps: JOIN_TRADED with
the sums, `out=` the reservations that are over but still in the list. C test. NOT PLAYED.

## 2026-12-25: the money a station's production needs (x4/join/needs_cost.h)
READING (X4 9.00). A container keeps that number at `+0x938`, worked out by the first who asks (0x425260) and forgotten when
a module starts or stops or its workforce changes. At a build storage it is what the store lacks (0x4252af asks for that
class), at a station it goes by the modules and the prices its player set. No save and no part of the package holds it. So
behind a join the session went by the number of a while ago and the joiner by one of now, and what goes by it parts:
whether an offer gets the money it wants (0x4079e0), and what X4's script pays a player from a station.
One late join into a saved game with a hundred traders parted 175 s behind T, when a trader's search found an offer on one PC
alone. Whether that was this number is NOT known.
Now every playing client forgets it for every container after T, and the joiner in its admission. Row JOIN_NEEDS_COST: `kept` and
`sum` are the same on all who played at T. C test. NOT PLAYED.
One game shows both: with X4MP_JOIN_TRADE every number is named before it is forgotten (JOIN_NEEDS_KEPT container:number), and
JOIN_TRADE_ROW has the first fresh one of that container behind T. Where the two differ, the joiner would have gone by another
number than the session; where no container has such a pair, this part cured nothing in that game.

## 2026-12-25: reservations that have run out (x4/join/reserved.h)
READING (X4 9.00), the other half of what x4/join/trade_look.h looks at. X4's save leaves out a reservation that is over; in
the session it stays in the container's list until X4 next searches that list, and only then its amount goes back to the
offer. So the session's offers were smaller by those amounts than the joiner's could become, for as long as nobody asked.
Now every playing client has X4 search every container behind T, before the save, and the joiner in its admission: X4's own
question what is reserved of a ware (0x412490), asked for no ware, on the same walk as the money above. Read in it and in what it
calls: it takes the run-out ones off (0x4133e0) and adds their amounts to an offer (0x413480); no event, no ID, no random
number, so it may run in step T. It goes by the asking thread's clock, so it runs with the MoveWorker's, as the cues do.
Row JOIN_RESERVED: `had`, `cleared` and `sum` are the same on all who played at T; on the joiner `cleared` is 0. `clock=0`
means that nothing was asked. `cleared` above 0 at T says that the case was there. C test with a stand-in for X4's
question. NOT PLAYED, and whether it parted the one game is NOT known.

2026-12-28: IT HAD NEVER RUN. MEASURED: in every late join looked at (test kits 0296m13 and m15, three machines, sessions of two
and three) the row said clock=0 on all PCs. The menus' look at reservations (presentation/ui/replay/ui_lazy.h, 26 Dec) lies on the
same function of X4, in every session; the check of its bytes found that jump, and the cure stayed off. Now the check puts X4's
own bytes back into a copy, and the question is asked behind that jump: through it, it would count as a menu's and leave the
list as it is. New in the row: `code=` 1 X4's code, 2 the same behind the jump, 0 other code (nothing is asked). Test on X4's own
file with the jump in place. NOT PLAYED yet.
JOIN_TRADE_ROW has the money as its last field now.

2026-12-28: AT A THIRD PLAYER'S JOIN THE SECOND, WHO HAD COME LATE HIMSELF, ASKED NOTHING. MEASURED (srv-m16-1, second join):
clock=1 had=1592 at host and joiner, clock=0 had=0 at player 2; none had run out (cleared=0), so all three stayed in step.
READING: the clock was the package's wherever this PC had ever joined, so his was that of his own join. Now it is the
package's in one's own admission alone. C test; no game yet.

## 2026-12-26: the frames of all highways (x4/join/highway_frames.h)
READING (X4 9.00). A highway keeps what is on it by its own frame, which X4 lays along the highway (`+0x560`): inside a sector
next to the player's camera (0x5f4a40), on one between sectors at the end its player is at, under a rider along with them
(0x9fdef0). When nobody is near it stays where it was, and inside a sector it stays while the new place is less than 0.0001 off.
No save holds it, and a load begins at 0. So a session in which player 1 had been at a super highway's exit, or in which another
player had left one, kept that highway at another place than the joiner had it.
MEASURED, not in a join but where two PCs of one session had such a highway at two places: every ship that came onto it lay
1.5 mm apart across the tube. So behind a join the first ship on such a highway parts the worlds; FORECAST, not seen.
Now every playing client puts all frames back to 0 after T by X4's own setter (0x5f7a50), and the joiner in its admission, on
the walk of money.h. With them the place mass traffic is seen from (`+0x564`, `+0x580`). Row JOIN_HIGHWAYS: `moved` and `sum` are
the same on all who played at T; `moved` above 0 says that the case was there. C test. NOT PLAYED.

## 2026-12-27: a line that is spoken at a join ends at everybody in the same step (join_world/capture/spoken.h)
MEASURED (v3-sectors, a late join with T 5,478): a person's line of 2.28 s that began in step 5,433 ended in 5,491 in the
session and in 5,480 at the joiner (SPEECH_END start=32.9 s, clock=65,734 s). The script behind it went on eleven steps
early there and made an object with a shared runtime ID at the joiner alone; the relay sent the joiner away.
READING (X4 9.00). Whoever speaks stands in one set (0x2f57660). The save writes a speaker's line with its place in the
list, its priority and flags (0x560490, whoever has a state and a line left: 0x5639b0), not since when it runs (+0x20), how
long (+0x18), its state (+0x10) or the three bytes about its event at a time of its own (+0x90..+0x92). A load begins every
line of the set anew (0x9f0795, SpeakNextLine) by the unpaused clock of the joiner's boot, and the admission then sets the
session's clock. The end is looked for by a timer of every line, each 0.05 s of game time from its own last look on.

The package now carries those words of every speaker and the time of the timer's next look, and the joiner writes them behind
the clock; the timer goes through X4's own two functions (0x14d2900, 0x14d23e0). Nothing changes for whoever plays. Records
in the text part (c_spoken), as the planned modules. Rows JOIN_SPOKEN_SAVED (lines=) and JOIN_SPOKEN: alike= has to be
lines=. Switch native_gate_join_spoken, on by default.
Two lines that are due in one look end in the order of their addresses, on every PC its own: as before, not touched here.
A record the joiner would refuse (no line left, no state) is left out by the saver and counted, odd=: X4 saves no such line,
and one odd line must not keep the joiner out.
C tests with X4's set and timers played. C only; the native Linux gate has its own boundary and does not have this.
NOT PLAYED.

## 2026-12-27: whose a spoken line is goes along at a join (join_world/capture/speakers.h)
READING (share-audit, behind the entry above). presentation/ui/speech_local.h notes for up to 24 speakers which player their
lines belong to (a player's own cue, a conversation, a line of the presentation). A request to speak asks that table on every
client in the same step: another player's line neither holds it back (spl_first_same) nor is ended for it (spl_cut); an unnoted
speaker is player 1's. The table is no part of a save and no part of the package had it, so a joiner's began empty. While
player 2's line runs on over a join, the next line of player 1's was refused at the joiner alone, or ended player 2's there.
Before the entry above such a line was over at the joiner two steps later, so the gap was two steps long; now it is as long as
the line.

The package carries the table place by place (portable IDs, records c_speakers in the text part) and the place the next note
takes when all are full; the joiner writes it in join_admit_world, over what its own load noted. A speaker who is no more keeps
his place by an ID nobody has. Rows JOIN_SPEAKERS_SAVED and JOIN_SPEAKERS (notes= and hash= alike, missing=0). Switch
native_gate_join_speakers, on by default. C tests. C only. NOT PLAYED.

Bodies that X4 keeps apart (28 Dec, x4/join/apart.h, rows only). MEASURED (late-post-0296m15-far, both logs): from
the first step behind the join a docked ship touched a dock area at the friend alone, places and flags of both bodies
alike, and the game parted 324 steps later by motion. READING: X4's CanCollide (0xb71d0) lets two bodies touch when
their groups may meet and the numbers of their owners are not in the list at the physics settings (0x6cf1510) +0x10:
0xb8db0 puts a pair in (docking, a missile's shooter), 0xb8f20 takes it out, 0xb9580 saves it by the names of who has
the numbers now, 0xb9150 loads it. Whether the lists part, or a body sleeps on one PC, no row said: JOIN_APART,
JOIN_APART_ROW and the end of JOIN_LOOK_BODY do.

Rocks that get their bodies behind a join (28 Dec, x4/join/rock_rows.h, rows only). MEASURED (late-walk-look-0296m16, both
logs, joined 2,024): every word of every object was alike in 2,025, the bodies' places too; in 2,051 all nine rocks of zone
1d0ae got a body in another place or turn at the friend, three of them had one at 2,025; the fourteen small ships made in
the same step in the same zone, a station and player 1's crew were alike. Two rocks touched at the host alone, the friend's
field put one more rock down, out in 2,052. No cause yet; the row says whether it is the place, the turn, the speed or the
spin.
