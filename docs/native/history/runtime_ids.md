# Runtime IDs: history

What was found, and why the code is the way it is. Newest last.
Module: `src/native/engine/determinism/creation/runtime_ids.h` (before the move `lockstep_runtime_ids.h`).

## 2026-10-30: the allocator, and why IDs differ

Every XLib::IDBase<U::UniverseID> takes its ID from one AutoIDMap (g_UniverseIDMap `0x6cf1500`, built by the
GameClient constructor): AssignNewID (`0xcc220`) pops the head of a FIFO free list, under the map's critical section
(`+0x10`), on whatever thread constructs the object. An ID is generation16 << 25 | slot (1-based, 25 bits). Slots live
in blocks of 2^20 (32 block pointers at `+0x58`; 3 slots per 32-byte group: a free slot holds prev | next << 32, a used
slot the object; `+0x18` the 16-bit generations, `+0x1c` bit 16+4*i used). Map fields: `+0x38` inserts, `+0x40` live,
`+0x44` free, `+0x48` peak, `+0x4c` highest generation, `+0x50` head, `+0x54` tail. EnsureFreeSlots (`0xcc670`)
appends the next block at the tail when free < 0x19000. Remove (`0xcbe70`) bumps the slot's generation and appends it
at the tail, so slots come back only after the list in front of them is used up: the head is a plain counter until
block 0 runs out, then the slots freed so far, then block 1.

Components are not alone: event listeners and sources, connections, junctions, physics shapes, movement controllers,
animation listeners, UI message sources and Lua notifications all take IDs from this map (96 direct callers).
Allocations before the gate arms vary per process; from the arming on their count is equal (the created identities
saw equal calls at tick 1 in every run). So every saved object sat at one per-client offset (in one test 77 saved
objects at runtime IDs 0x39af..0x7f974, offsets +5 and -23 between two clients). Objects made after the load had
offset 0 while the simulation was in step: the slots freed before the load are reused before block 1, which cancels
the same pre-load count. Anything seeded, hashed or ordered by `+8` therefore parted on saved objects.

Set mode, called on the UI thread right before LoadGame, under the critical section, after checking that the free list
has the shape EnsureFreeSlots builds (head to the end of block 0 consecutive, unused, generation 0):
- the head moves forward to the agreed slot (65536 by default); the skipped slots stay unused;
- the list is cut after block 0's last slot, so the slots freed so far, whose numbers and count are per process, never
  come back.
Remove's entry is wrapped: every slot of this list goes off the tail again as soon as it is freed. Nothing is ever
recycled, so the head is a plain counter over the blocks EnsureFreeSlots appends in order: neither a per-process slot
from before the call nor the order objects die in (frees landed on different ticks in the first ticks in two runs)
can reach a later ID. Every slot this list can hand out is the same on every client, in the same order, as long as
allocations are. No client's objects from before the call change. The price is 11 MB per 2^20 allocations (play:
about 16 a tick) and a limit: the head entering block 29 stops the gate (ids_exhausted), about 1.8 million ticks after
the load, while EnsureFreeSlots still has room, so the limit fails loud instead of an allocation failing inside X4.

What it cannot do: a creation on one client only moves every later ID on that client for good; two threads allocating
in a different order swap IDs without moving the head. Nothing here repairs that; it reports it.

'observe' sets nothing and patches nothing: the same rows, for a run that shows the offsets first.

## 2026-10-30: the barrier word is the next ID, nothing else

At each gate boundary (MoveWorker and passes joined) the ID the next allocation would get is read (status next=,
gate.runtime_ids_word; with native_gate_runtime_ids_barrier it joins the declared state, so the relay's mismatches are
the ticks it differs) and folds into a rolling digest that keeps any difference for good (digest=). Only that ID
counts: what happened before the load (inserts, skipped, head_before) differs per process by design, and frees (tail,
free, live) do not move it. IDs of live objects are compared through the saved map digest at the seal and the census.

Rows at the seal: count, sum digest, range and generation count of the saved map and of the load-created identities,
plus 48 digests by saved ID (RUNTIME_IDS_MAP), so two clients' rows name the range that differs. A set-mode seal also
walks the whole list and stops the gate if a slot below the agreed one is on it. With the created identities hook: a
table of who allocates (phase, thread class, the X4 return addresses; load: direct caller only), so clients' tables
name what leaks (RUNTIME_IDS_CALLER). Caller rows of an MD cue instance name the cue.

## 2026-10-30: local allocations on their own lists (native_gate_runtime_ids_local)

In a soak run with client 2 on its own camera anchor, the next ID parted from tick 36 on, and of 179 play-phase stacks
exactly one differed: U::UIElement through GetNewUIElement, CreateInstance (`0xaf0ec0`), the factory (`0x8e0250`)
and its constructor (`0x80d420`): 47 against 21 at tick 6000. A view object takes a shared slot and moves every later
simulation ID. So after the seal two more lists hand out what only the view asks for, from blocks that are the map's
own:
- block 31, ui: U::UIElement, U::HoloMap, U::CutsceneAnchor, the Lua::NotifyOn* listeners, the cockpit animation
  listeners, Modules::StartMenu; whatever step slot 6 (UI::CUIController::Move, except the probe's own frame) and slot
  10 (GameRender::Move: its render walk spawns effects by what the camera sees) make; everything inside a presentation
  scope, whose state the simulation never sees, and inside a call this client makes alone for its own view (the stock
  target view of the pilot camera follow: 5429 transient IDs on client 2 at tick 30), and the stock dispatch of a
  presentation action this client's own input asked for. How many depends on the client.
- block 30, view: U::EffectObject, EffectObjectCreator, FogVolume, LensFlare, Stardust; UI::ICom messages, sources
  and listeners with what the message start makes (`0xada7a0`: U::Action on the speaker). What the simulation's own
  events ask for, equal on every capture of that run: its IDs stay in step between clients as long as the events do,
  and if one does depend on the client only this list moves.
ui wins over view: a stack that matches both is the camera's. A stack is the X4 return addresses of the allocation, up
to 62 frames, matched exactly for a call and by range for a function's body. AssignNewID and Remove only know the
map's head, tail and free fields, so under the critical section those three are swapped for the list's around the
original, which then works as native on any list (free is biased by EnsureFreeSlots' threshold, so no block is due).
The slots live in the map's table, so Find, the generations and the destructor need nothing. Local lists recycle FIFO;
their IDs are nobody's business but this client's. allocs= counts the shared list only; local= has allocs, frees and
free per list.

The barrier stays what it was. It reads the shared head: a simulation allocation the table calls local on one client
only, or a local allocation it does not know, still moves the next ID and shows in the relay's mismatches; the route=
column of RUNTIME_IDS_CALLER names the stack that did it, and the table can grow. An empty local list falls back on
the shared one and stops the gate (local_exhausted).

## 2026-10-31: shared allocations per tick (native_gate_runtime_ids_rows, diagnostic)

In a four-client long run the relay's digest parted at tick 12689 alone, from the runtime IDs word: client 3's next ID
at that boundary was not the others', at 12660/12720/12780 it was, and the caller tables every 10 ticks were
identical; so one shared allocation landed a tick apart (12689 on one side, 12690 on the other). The window held
docking work (a U::Animation::DockDoorStateListener from Container::vfunc674, MoveDocking and RequestDocking scripts).
The table only counts; these rows name the tick. Every shared allocation after the seal adds its caller key (the low
32 bits of the caller hash) to the open row; the gate boundary closes it with the tick and the next ID
(RUNTIME_IDS_ROW: index, tick, next, count, first and last slot, threads, seq = the keys in allocation order, sum = their
set, keys = key:count sorted by key, at most 32). A tick without a shared allocation has no row. Play allocates about
16 a tick: about one row a tick.

## 2026-11-01: a client's guidance (native_gate_guidance_local)

The ui list also takes what a client's own guidance runs in the simulation (see guidance_local).

## 2026-11-04: the nav spline sweep's query sphere

AI::NavSplineCalculator's sweep test (`0xecc6f0`, from its vfunc1, a pathing job on a worker thread) makes a query
sphere through `0xb82d0` (a JPH::SphereShape in an IDBase wrapper), sweeps it with `0x841500`/`0x841620` and deletes
it (vfunc 0) before it returns. Its shared ID raced the frame thread's allocations: client 2 had one more at tick 3903.
It takes a view ID.

## 2026-11-04: a hot joiner's load list (native_gate_join_ids)

A hot joiner's load takes block 29 as its own list, with the route of its load's shared allocations decided by the
join module.

## 2026-11-05: the player's query spheres

The player entity's two query spheres (U::Player::vfunc674 `0x7113e0`: `+0x8a520` and `+0x8a528` from `0xb82d0`,
made the first time its scan deadline `+0x8a4d0` comes due, 10 s after the client's start or load, and kept) are the
local player's own, one per client. Shared, they moved every later ID on a hot joiner, whose load leaves them null:
the session made them at tick 300, the joiner at 934 (T+300), and the first mismatch was there. They take view IDs.

## 2026-11-09: a UI element's attention change (native_gate_runtime_ids_ui_elements)

A hot joiner builds its UI and cockpit elements after its load and connects them at T+1 (ConnectTo `0x3d5bb0` from the
HoloMap code `0xe22b70`/`0xe203b2` under the animation sequences `0xd73060`/`0xd73e00`); ConnectTo calls
SetAttention(level 1), whose handler (call `[r10+0x15e8]` at `0x3d5740`) runs Positional::InitPartAnimations
(`0x755110`) on the MoveWorker: two IDs per element, on the shared list, where a session client made its own elements'
at its start. The joiner's view point levels at T+1 had 7 evaluations more, all U::UIElement (vtable `0x2b6cc38`, no
portable key: 6 at level 9, 1 at 11); the digest's runtime ID part parted from T+2. The site table cannot tell the
element (the UI code sits above the recorded frames and varies), the object can: for an allocation whose stack holds
SetAttention's handler return (`0x3d5747`), the stack is unwound (RtlVirtualUnwind) to that frame, whose rsi is
SetAttention's object (mov rsi,rcx at `0x3d5669`, kept to the call; pinned), and a U::UIElement there routes it ui.
The elements themselves already take ui IDs (the site table's constructors); their animation units are no component
the census or the ID checks read. Status ui_elements=on:allocations:unwind_failures.

The same holds for any object whose own ID is a local one: six U::EffectObjects (vtable `0x2c39778`, view IDs) made at
T+1 on the joiner by an ActivateEffectEvent (`0x9a2192` -> EffectObjectCreator `0xd777e9`): two of them with part
animations, four shared IDs the session did not make there. The owner's list is the route.

## 2026-11-09: the joiner's attention states (native_gate_join_attn_states)

During the admission's native SetAttention calls a thread's shared allocations take the joiner's load list, so the
per-level state they rebuild (animation units) leaves the session's next ID where it is.

## 2026-11-10: a joiner's missing physics bodies (native_gate_join_body_make)

A joiner's object whose physics bodies the session has and its own load left out makes them in its first Move after
the admission: U::Destructible::CreatePhysicsBodies (vfunc904 `0x51bb90`) calls the maker `0x51b730` once per XPhys
record (`+0x260` returning to `0x51bc31`, `+0x268` to `0x51bc65`; the object in rdi), one ID each. The session took
those IDs when it made the bodies, so on the joiner they go to its view list: the admission names the objects, an
allocation whose stack holds one of the two returns is unwound to that frame for its rdi, and a pending object's
record takes the route once. Status body_make=on:objects:routed:misses. (This switch is on in real games with joinable
slots.)

## 2026-11-12/13: the action container of a point of interest

CMessageManager's listener of U::POIAddedEvent (`0xadacb0`; the event from `0xa38bc0` in the simulation's own step):
for a point of interest on an object this client's manager has messages for, it asks the object for its action
container (`0x7d84d0` -> `0x350ecb`: one ID per action). How often depends on what this client's UI has registered. In
a two-client run slot 1 went out into its suit at tick 2125; this stack ran 9 times on client 1 and 13 on client 2 by
tick 2400, the next shared ID four apart from 2144 on and every digest after it. The manager's other two ways to the
same container (`0xada7a0`, `0xae9050`) were the view's already.

## 2026-11-15: the manager's fourth way

`0xad8610` (under `0xad8820` / `0xad8a20`, from the event queue), when the player comes into a ship: what this
client's manager lists there differs per client. In a scripted two-client run slot 1 docked back in from its suit at
tick 4527 (the first time that ran through): four IDs on client 2 and none on client 1 on the stack
350ecb,7c7f9e,7da1c1,ad86f7,ad8872,ad8a83,99c5b0; the digest's runtime ID part parted from that tick on.

## 2026-11-17: the fifth and sixth ways

`0xad96d0`, from UI::CUIController::vfunc72 (`0xb3f7c0`) when a script sets a player's target (MD set_player_target
`0x1135bc0`). The container is made the first time anything asks for it, so the script's call made it on the client
whose own UI had not looked at that ship yet. In a scripted two-client run (the mission matrix's spot type) a ship
40 km above slot 2 became slot 2's target at tick 915: one ID on client 1 and none on client 2 on the stack
350ecb,7c7f9e,7da1c1,ad97a5,b3f810,1135ea6; the digest's runtime ID part parted from 916 on.

The sixth and last caller of the container's slot (component vtable `+0x1338`; read from the image: `0xad86f1`,
`0xad979f`, `0xad9aa5`, `0xada8cf` and no other): UI::ICom::MissionObjectiveScanner::AddMessage (`0xad9960`), when a
mission names an object for the scanner. Not seen to part a run; it is routed because it asks the same first-time
question as the five above from a script's call.

## 2026-11-17: a busy PC and the pathing job's query box

The same pathing job's query box (`0xec0cb0`, the calculator thread's request routine: a JPH::BoxShape in an IDBase
wrapper from `0xb83b0`, made at its start and deleted, vfunc 0, on each of its three ways out). Shared, its ID was
taken at the tick the worker happened to start the request: in a two-client station run on a busy PC, one client at
tick 3347 and the other at 3348 (stack c0039,b84ee,ec0db8,1099771); the digest's runtime ID part parted for good from
there and the world census at 3600. Not seen while the PC was idle. It takes a view ID.

## 2026-11-18: the ends of a crowded tick

A tick of 3,067 allocations on one client and 3,069 on the other (374 and 372 in the next) listed the same 32 keys on
both: the two that changed tick were past the table. So a row whose key table overflows also prints keys_other= (the
allocations past it), head= and tail= (the first and the last four keys in allocation order).

## 2026-11-22: saved objects' removals (native_gate_runtime_ids_removes, diagnostic)

A killed ship's crew left the object table one tick later on Linux than on Windows, with the kill events delivered at
the same tick on both. These rows name the delete on each build: one row per Remove of an object that has a saved ID,
after the seal, with the gate tick it ran in, its place among this tick's removals of every object (seq) and the X4
return addresses (innermost first; Windows RVAs, Linux VA - 0x400000). Read on the UI thread from a ring; writers take
one slot each.

## 2026-11-26: the caller table in one pass

The probe lists the caller table row 0, 1, 2, ... in one pass every 300 ticks (about 1,000 rows): row 0 copies the
used entries in table order under one shared lock, and the following rows of that pass come from the copy, instead of
a scan from the table's start under the lock for every row (n^2/2 entry reads, the allocating threads held off each
time). Any other order of calls reads the live table as before.

## 2026-11-27: the player camera's collision sphere

U::Player `+0x6bd8`, a JPH::SphereShape in an IDBase wrapper from `0xb82d0`: made when this client's own camera leaves
the cockpit and deleted when it comes back. U::Player::vfunc217 (`0x706120`), the handler of
U::PlayerCameraModeChangedEvent (its dispatch `0x86f850`), makes it for the camera modes 2..5 (X4's external and target
views; Camera `+0x868`); vfunc212 (`0x706040`), the handler of U::CutsceneStartedEvent (`0x9a1690`), when the active
camera is not the player's. Both events come from this client's own camera, delivered on the MoveWorker. Shared, its ID
moved every later one on that client alone: slot 2's external view aboard a destroyer at tick 360, client 2 one ID
more from there (stack c0039,b839a,706261,99c5b0,99c3d6,9fdf8b), the clients apart from 362 for good. It takes a view
ID.

## 2026-11-27: diagnostic build knobs

A diagnostic build may take deeper stacks and a larger table (`-DRID_FRAMES=16u -DRID_CALLERS=8192u`), and with
`-DRID_SETATT_CUE` an allocation under SetAttention's handler is counted apart by the class (vtable RVA) and the new
level of the object whose attention changed (cue=att_<vtable>_<level>). With native_gate_unwind_compare the site
table's route is also decided on RtlCaptureStackBackTrace's walk beside the gate's own unwinder, and differences are
counted.

## 2026-11-30: cue and AI script names on caller rows

An MD cue instance's ID (ScriptEventHandler's constructor called from MD::Cue_CreateInstance) carries the static cue's
name: rows of different cues on the same stack are counted apart (cue=...). The name holds up to 95 bytes: X4 9.00's
longest is 76, and while the limit was 48 the 651 names of 48 or more read as unnamed (a kill heard through a group
had no cue=). A name of 96 bytes or more keeps its first 95, so a prefix still tells the cue. Names are read without
trusting them: letters, digits, `_ . $` only, shorter than 512.

An AI script context's ID (the same constructor called from AI::AIScriptContext's constructor `0x10631b0`: a script
launched or pushed on an entity) carries the AI script's name as `ai.<name>`: client 4's extra contexts under
AIDirector::Move for 42 pirate fighters had one key for every script before. Cue_CreateInstance keeps the static cue
in rdi up to the constructor's call, AIScriptContext's constructor the script (its second argument) in rsi: both
starts are pinned, and the frame is found by unwinding to the constructor's return.

## 2026-12-02: one gate for both X4 builds

Caller frames are stored as 9.00 RVAs (through the build table), and the call targets of the site table are checked
as rel32 targets mapped to 9.00, so one table serves both builds.

## 2026-12-05: a load effect's EffectObject

The load's component walk restores damage effects (`0x51aa10` -> `0x5227a0` -> SpawnEffect `0xd73e00`), and how many
EffectObjects an effect makes depends on the client (its effect manager's budget and timers, its camera): one, two or
three per client. On a busy 38-hour save the shared head after the load parted by up to two in two of six runs
(allocs 1,925,242 against 1,925,244; the runtime ID digest apart from tick 1; the caller rows of a full-stack
diagnostic named 3d2431 <- 0x7429c0 <- 0x8e1b44 <- 0x95bb77 <- SpawnEffect). The present RNG module brackets X4's
SpawnEffect outside admitted frames; before the seal an allocation inside such a call takes its full stack, and one
the table routes to the view list (`0x8e1b44` -> `0x7429c0`, the EffectObject) takes this client's own ID already;
every other load allocation stays on the shared list.

## 2026-12-24: freed slots with the players apart

With sector loading on the clients hold different objects, so the rounds never found a slot that all of them had freed:
of 380,000 to 870,000 freed slots a client none came back, the highest slot rose by 17 to 45 a step (5 games, busy
save), and the shared range would have ended after some 6 to 10 hours. From the first split on each client takes its own
slots back (`recycle_apart.h`).

Not slot by slot. X4 walks its agents, contacts and other tables in ascending ID, and until then every ID was larger
than the ones before it, on every client: two far objects made on both stood in the same order on both, under different
IDs. A slot linked back by itself would have ended that. So the slots go back in waves: the ripe pending ones and the
front of the list, at least 262,144, in slot order and with one generation above every earlier one. The next wave is
made while 32,768 slots of the last one are left. `run_out=` counts the times that was too late and must stay 0.

Only the round counter is still common to all clients (it is in the `RIDS_1` receipt, which stays compared); a round open
at the split is finished by all of them first. A late joiner takes over the saver's list with its last wave. The first step
after a join's save counts no round: a joiner learns one step later than the others that the players parted in the save's
own step.

After 128 waves an ID is larger than 32 bits. `X4MP_RID_WAVE_GEN=200` starts there, for a test game.

## 2026-12-24: the probe's step stands before X4's UI move (native_gate_runtime_ids_local, X4MP_PIPE_HUD)

With the HUD part on (the default since the candidate c1g) the probe's step runs inside the UI move's entry but before
X4's own function (`perf::pipe_hud`, `step_driver::step_first`). What that step does as a person's click (the probe's
mark off: orders to many ships sent bit by bit, a menu page that goes on after a wait, a station's plot, a test's own
steps) trusted `UI::CUIController::Move` on the stack for the ui list. For players 2..N the presentation scope is open
there and decides; player 1 has none, so its calls took shared IDs on its client alone. In a two-client game with
sector loading off (c1kp-1-02) a test step asked a ship for its action list at step 342: one shared ID more on player 1's
client (stack 350ecb,7c7f9e,7da1c1,199fb7,ef46b6,14b779a), the digest's runtime ID part parted at 343; in the builds
before, the same step's rows say route=ui. With sector loading on the short digest does not hold these IDs, so three
older games had it without a stop. X4's own menus were never concerned: they run under X4's function on either thread
(rows route=ui with af85fd ... b3bb3c in the same game).

So the site table's rule asks the entry's depth too: outside the probe's mark, on the frame thread, inside the UI
move's entry is the ui list, whether X4's function is on the stack or not. In X4's own order this answers as the frames
did. `determinism/navigation/tempzone_local.h` asks the same function: a course plotted from such a step makes no zone.

## 2026-12-25: the UI's own listeners in the load (`load_calls=`)

A continued game of two players parted at its first step: one X4 had given out five shared numbers more in the load
(1,465,512 against 1,465,507). Their places are four of the table's `NotifyOn*` rows, once more each (start dialog twice,
stop dialog, voice output, conversation finished): the listeners of two UI widgets (`dialogmenu.lua`,
`subchannelbar.lua`), which that PC's UI had set up a second time before the seal, and the other's had not. When the UI
comes up beside the end of the load is a matter of that PC alone.

Before the seal the table's view rows and a few known UI ways were asked, not its direct UI calls. Now an exact direct
call of AssignNewID with the route ui (28 `NotifyOn*`, three cockpit animation listeners, the start menu) takes the ui
list in the load too, every time; what is freed goes back to that list by its number. So the shared numbers of a load go
down by the same few on every PC: all players of a session need the same version, as ever. `RUNTIME_IDS_UI_ELEMENTS ...
load_calls=N` counts them, above 0 on every PC; N may differ between the PCs, that is the point.

## 2026-12-27: a friend joins while another player leaves (rows of recycling)

A round that decides which freed slots everybody takes again waits for the players who play. While a joiner catches up his
slot is silent and his world lacks what the save left out, so no round freezes from his save until his handover. That hold
was one for all joins, and any ABORT ended it. In a server game (MEASURED: joined 9,033, player 2 crashed at 9,253 and was
let go at 9,409) five rounds ran beside the silent joiner; three thousand steps later his own first freed slots came up,
3,298 of them against the session's 4,369, both PCs took their own list, and the next number they gave parted them at
12,280. Now each joining slot holds for itself (`join_open` is a bit a slot, `gate.traffic_quiet_at(T, slot)` opens it) and
only its own HANDOVER or ABORT ends it. In the row `RUNTIME_IDS_RECYCLE`, `join=` stays above 0 until the last joiner plays.

## 2026-12-28: the cockpit radar in the load (`load_maps=`)

Two players of the released version parted at step 1, and again behind the Resync: one had X4's cockpit radar switched off
(options, `disableradar`), the other had it on. The world was alike; only the next shared number was one apart. The cockpit's
monitor script asks for the radar's picture (`SetRadarRenderTarget2` `0xb0abb0`), whose map of space is made at the first ask
(`0x773090` > `0x7bba40` > the component factory > `0xe189d0`), already in the load; with the radar off it never asks. In
play that maker was the UI's by the table; before the seal the table's bodies are not asked, so the map took a shared number.

Now an allocation under that constructor takes the ui list in the load too. The constructor a save uses (`0xe186c0`) runs on
every PC alike and stays shared. `RUNTIME_IDS_UI_ELEMENTS ... load_maps=N` counts them: 0 on a PC with the radar off.

## 2026-12-31: a dock door's listener takes its number in the order of the walk (X4MP_NUMBER_TURN)

Found by reading, behind four steps of a long game in which one taker had another key on the two PCs while the numbers,
the deaths and the world stayed alike. The taker is X4's DockDoorStateListener (constructor `0x116e9d0`), made in
Container::Move (`0x41a430`) when a dock's door begins to open or to shut. Since stations are moved on helper threads it is
the one thing seen there that asks for a shared number without ComponentFactory::Create, whose entry waits until every
item before its own has finished. In one of those steps the taker's place among the eight of the step was worked out from
the row's `seq`: the last one on both PCs. So the other key was only the other thread. But two such doors on two stations
in one step would take their numbers in the order in which the threads got there. No game has shown that: about a dozen
listeners in 12,300 steps, never two in one step.

Now the listener waits its turn as Create does. `fm_n` counts the numbers taken inside batches, `fm_n_doors` the listeners,
`fm_n_waits` those that came before their turn, and `fm_n_early` everybody else who did, with the last one's place in X4
(`fm_n_who`): it has to be 0. X4MP_NUMBER_TURN=0 (the host's, for all) is the old way.
