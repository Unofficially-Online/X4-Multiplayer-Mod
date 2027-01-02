# Foot doors: history

What was found, and why the code is the way it is. The module: `players/on_foot/pilot_foot_doors.h`, a part of the
foot bodies' room change (`pilot_foot_body.h`). Newest last.

## How X4 opens a door (9.00, pinned)

A station's doors are parts tagged `door trigger_nearby` (a corridor's door_01, a dock bay's transporter booth,
interiors_arg_airlock_01_body: two door halves, ConnectionForanim_door_left/right), with the animations deactivated,
activating, active, deactivating. The tag sets bit 34 of the connection's flags (+0xf0; the template reader
0x889cb0, the tag's value in the global 0x395cf48); bit 35 means the tag is on the part or above it.

U::Player's own update (0x7113e0, Player vtable slot 674), which X4 runs for every player object every frame, keeps
the player's list of interactables (+0x8a698: the containers near it at attention 9, 0x739a80) and then walks every
trigger of them (0x73a0f0). For each trigger it asks whether anyone stands at it: the entities of the container's
registries (the station's, the module's, the ship's rooms, the trigger's room: class 0x2c entities with +0x68 == 0),
each given to 0x739e30(_, entity, component, trigger) at four calls (0x73a4fe, 0x73a5e0, 0x73a7f3, 0x73a89c).

0x739e30 refuses an entity flagged 0x200 (+0x3d0) and an NPC (class 0x48) without the flag 0x40: crew at a post open
doors, idle people and the players' stand-in figures do not. It asks the trigger's own filter (+0x48; 0x558740 with
trigger +0x20), wants the entity in the trigger's room (0x75b5f0 against the trigger component's room), and then its
place in the component (0x3dde10) inside a cylinder round the trigger's box (trigger +8: half sizes +0, centre +0x10,
radius +0x30, height +0x34). Someone there: a trigger at rest (state 4) is activated (TriggerAnimationEvent 4 to the
room, 0x73a9e0) and stays open. Nobody: an open one (state 2) is deactivated (0x23).

## 21 Nov 2026: no door opened for players 2..N

A walking slot's player is in none of those registries: its parent is the gate's upward pointer
(`pilot_foot_body.h`). So no door ever opened for players 2..N. In a playtest player 2 stood at the closed door of a
transporter booth. Its stand-in figure beside it opens nothing either, being an NPC without a post.

## The fix

0x739e30's entry jumps to a wrapper. Re-pointing the four calls one by one was not possible: two of them cross a
16-byte block, and a run found the module not installed. The four calls in 0x73a0f0 are the function's only callers.

The wrapper runs X4's answer for the entity it asks about, through a trampoline (the entry's first instruction
`mov [rsp+8],rcx`, then a jump to the rest of X4's code). When X4's answer is no, it runs X4's test for each walking
slot's player: the flag 0x200, the trigger's own filter (0x558740 when +0x48 is set), the room (X4's 0x75b5f0 for the
player and for the trigger's component; the gate keeps the player's upward pointer at the room it walks in), and the
cylinder, with the player's place in the component from GetTransformRelativeTo at the game's time (0x3db8a0, as
gate.pilot_foot_place reads it).

X4's own test with the slot's player as the entity answered no for every one of 125,000 asks with player 2 at the
booth's door: its place comes from 0x3dde10, which does not see the slot's player where it walks (it is off the tree).

The answer for one trigger is kept for the rest of that tick's walk of it (same component, trigger and tick): the
slots do not move within the pass. All of it runs where X4 runs it, on every client at the same tick, from
simulation state only.

Status (the bodies row): `doors=installed/asks/slot asks/opened/other room/far`; opened counts a trigger nobody else
stood at, held by a slot's player.

## 23 Dec 2026: Xenon PE teleporter doors sealed after teleport arrival

When a player teleported onto an owned Xenon PE (`ship_xen_m_corvette_02`) sitting in an adjacent zone at attention 6
(`adjacentzone`, below attention 7 `visible`), `Component::HasGeometry` (0x3e6a10) had not yet run
`Positional::InitPartAnimations` (0x755110), so `component->animations` (+0x208) was NULL during the arrival tick's
simulation step before `view_points_frame` promoted the ship to attention 9 at the end of the tick.

On that arrival tick, `U::Player::Update` ran `RefreshInteractables` (0x739a80, adding the ship's transporter doors
with `trigger->state = 4`) and then `UpdateTriggers` (0x73a0f0). Because `pfdoor_present` returned 1 immediately,
`UpdateTriggers` called `TriggerAnimationEvent` (0x73a9e0), whose `GetPartInstance` (0x7559b0) saw `[component + 0x208]
== NULL` and returned NULL without queueing any animation or listener. `UpdateTriggers` (`0x73a8dc`) then converted the
0 return into `trigger->state = 2` (open) anyway. At the end of the tick `view_points` raised the ship to attention 9
and instantiated `anim_door_left`/`anim_door_right` in their default closed pose with solid collision; on subsequent
ticks `trigger->state == 2` prevented `UpdateTriggers` from ever firing the open animation again.

Fix: `pfdoor_present` (`pilot_foot_doors.h` / `presence_resolve.rs`) checks `[component + 0x208]` (matching
`GetPartInstance` 0x7559b0) and returns `answer & ~0xff` while animations are NULL or empty (`begin == end`). The
trigger stays at `state = 4` on the arrival tick and opens cleanly on the next tick once `view_points` populates the
ship's part animations.

## 25 Dec 2026: a door nobody else stands at is asked about, too

A player who was put out of a docked ship into a transporter booth could not leave it. Their rows (MEASURED): the
booth's trigger was asked about in 149 of about 4,100 steps, in turns of some nine steps, and each time they stood
inside its cylinder. In a game in which the same booth opens at once the trigger is asked about in every step.

X4's pass hands its presence test only the entities in the lists of the room's navigation context, the ship or the
module (0x73a320 .. 0x73a8bb). A slot's walking player is in none of them, so the wrapper of the test was reached
only through somebody else: an NPC, or the players' stand-in figure while it was in that list. With nobody in the list
the door stayed shut, and one that had opened was closed again by any player's record of it (state 2, nobody: 0x23).

Every way of the pass that found nobody comes to 0x73a8ea. `c_kept_nobody.h` jumps from there to a stub that runs the
wrapper once more without an entity. A yes goes on at X4's own yes (0x73a51e), a no at 0x73a8f1 behind the moved
instruction. A locked trigger goes from 0x73a2f7 to 0x73a8f1 and is not asked about, as before.

INFERENCE until a game shows it: that this alone frees a player in such a booth. `door_nobody=1/asks/held` tells.

## 26 Dec 2026: the door is asked with the simulation's place

A test game parted for one step (MEASURED): player 1 had come back on the bridge of a new battleship, 25 cm inside the
reach of the bridge's door. One PC opened that door in the step behind the arrival, the other one step later; the two
listeners of the door's halves took their runtime numbers a step apart, and the step check said so. In the rows the
second PC has one ask and one 'nobody there' more. Eight other games over the same road were alike.

READING: X4's test takes the place of whoever stands there from 0x3dde10, the picture's copy of the transforms, which X4
writes once in an update. The test for the walking slots 2..N has asked 0x3db8a0, the simulation, from the start. Now
X4's test gets that one too for X4's own player (`c_kept_place.h`, one call at 0x739fb4). The arguments differ: 0x3db8a0
wants the time in the third place and the space in the fourth. The crew keep the copy: their asks were alike in every row
of nine games, and whether their live place is this step's or the last one's hangs on the order of the room's list.

INFERENCE until a game shows it: that the copy was old on the second PC in that step. The other way to the same look is a
yes that our wrapper took back because the door's animations were not there. `door_place=` tells the two apart: `far` with
its step (the two more than a metre apart, and the answer another) for the first, `cold` unlike on two PCs for the second.

## 1 January 2027: open for the eyes, shut for the body

A wish of 30 December and of 1 January: "the door animation opens but they still can't walk through it". READING: a
body's collision shape holds its moving parts where they were at its last refresh (0xbff80 -> 0xc2c00). X4 refreshes in
every step only what the universe's player is aboard of (the first object of class 0x49 among its parents, all that
stands in it, all it stands in); anything else gets a due time 0.4 to 0.5 s later with a view near, 5 s with none
(0xc2810, ours: `region_camera/shape`). That player is player 1 on every PC. So where player 1 is not aboard, the two
halves of a door stand in the way up to half a second after they were seen to open, and on a server whose place 1 is its
own for everybody.

`perf/shape_aboard.rs` puts the due time of what the walking players 2 to 8 are aboard of to now, in both places that ask
it: the stub of 0xbffb7, and the early way out of the physics step (`X4MP_SHAPE_DUE`), which would pass it over. From there
X4 goes its own way, as for player 1. `X4MP_DOORS_FREE=0`: as before.

## 1 January 2027: a door opens for who is on their way to it

MEASURED in older games at 50 steps a second (the body's place in every step): player 1 at a battleship's bridge booth is
seen by the door 2.09 m before it, reaches it 20 steps later and is let through 13 steps after that, 33 steps (0.66 s) after
the door was asked; a station's corridor door lets through 15 to 19 steps after. That is X4's own: its halves need that long.
At a server's 10 steps a second the quarter of a second before the booth is most of a second.

`pilot_foot_doors/ahead.h`: X4's presence test is asked as well for where a walking player, player 1 too, will be in 0.45 s
by their body's own motion in the trigger component's frame. X4's room test and filter come first, so locked doors and those
of other rooms stay shut; nobody passes a shut one. `doors=`'s last number counts the answers it gave. `X4MP_DOORS_AHEAD=0`:
as X4 has it. OPEN: behind a fast way in the newcomer's PC has no last place for one step; that way is off.
