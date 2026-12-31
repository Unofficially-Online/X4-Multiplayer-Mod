# View scenes: history

What was found, and why the code is the way it is. Module: `src/native/engine/determinism/attention/view_scenes.h`
(before the move `lockstep_view_scenes.h`; the view_scenes group of the region camera). Newest last.

## 2026-10-30: scenes C and D, anchors, slot 943 by sector

A zone's physics scene comes from vtable slot 943 (U::Zone `0x83fe70`, U::Highway `0x5f9680`): A ("Main") for the player
object's sector, B ("Cutscene") for the active camera's, which the scenes group makes view point 2's, otherwise none.
Bodies are created by Destructible slot 904 from that scene, relative to its anchor (`+0x40`), and rays and shape casts
convert through the same anchor. Natively a scene's anchor is set in one place: `0x97dff0`, when the player camera or a
cutscene camera changes zone, calls `0xbd410(scene, &zone, rebase)`. So two things were missing away from slot 1:
- scene B had no anchor: the stand-in camera never changes parent, so `+0x40` stayed NULL. Slot 2's ship was at 0,0,0
  in scene 1 on its first tick and then in coordinates of its own zone, and bodies of two zones overlapped in one frame;
- a third sector had no scene at all.

With this group:
- Scenes C and D are made at the first frame like A and B (`0x83f7d0`: SMem::Allocate 0x50, then `0xba090` with the
  name and three times 0x10000). The constructor registers them where Scene::Step and the asset loader find every scene.
- B, C and D belong to sectors, not to slots: a table of (sector, scene), kept in the region camera's frame in slot
  order. A sector keeps its scene while a view point is in it, because a body stays in the scene it was made in; view
  point 1's sector is A's and never in the table. A sector no view point is in gives its scene back, and that scene is
  free again once the bodies of the old sector have died with their attention: as soon as its PhysicsSystem holds no
  body (scene `+0x20`, count `+0x28`, active list `+0x680`; counted, early=), at the latest 600 ticks after the
  release. The body counts are the lockstep's own (the physics trace's num= and bodies= agree between clients per
  step), so every client frees the scene at the same tick. No scene free: counted (blocked=), and that view point stays
  without one this frame.
- Each held scene is anchored like A: the zone of the first view point in its sector, by the same call with the same
  rule (rebase when the old and new anchor share a cluster). The zone is held across the call as `0x97e4xx` holds it
  (its state `+0x44` and reference count `+0x40`).
- Slot 943 of U::Zone and U::Highway (a data compare-and-swap of the vtable entry, no thunk) answers from the table
  first, then natively.
- UniverseFrameUpdate's step of B (`0x9fe48b`, Scene::Step `0xba600`) goes through a stub that also steps C and D.

Stop: the region camera's restore clears the active flag first, so a stub still in place steps nothing more and slot
943 answers natively; then the entries go back by compare-and-swap. C and D stay allocated and are not destroyed:
bodies still in them are released by their components' own teardown through record `+0x18`, which needs the scene
alive, and `0x841b70` (the universe teardown) only knows A, B and Navigation. They hold memory until the process ends.

## 2026-11-08: up to 8 players

With more than four pilot slots, scenes E..H too, as many as the slots can need (pilot slot count - 2: every client has
the same slots).

## 2026-11-17: a view point that changes sector

Found with a real mission's mines in a sector only player 2 had entered:
- The table is brought up to the new latch BEFORE the attention refresh that latch runs (called by the view points'
  latch; the region camera frame's own call later finds nothing to do). Before, the refresh ran first: X4 asked for the
  new sector's scene while the table did not hold that sector yet, so everything whose level rose around the arrival got
  no body, for as long as its level stayed.
- A view point that held its scene alone and is now in a sector without one takes the scene along (follows=), as X4's
  scene A goes with its player: the entry changes its sector, the anchor moves to the new zone, the ship's own bodies
  stay valid in it, and nothing waits for a grace. The bodies of the sector it left die with their attention, which the
  latch now refreshes in the same frame; what is left of them for the next second is where X4's own scene A is after
  its player took a gate.

## 2026-11-17: view point 1 and the others

Measured with both players' ships (a ship that arrives is given its bodies again in the scene its new zone answers: slot
1's at the re-parent itself, another slot's at the next latch's refresh):
- View point 1 arrives in a sector that has a table scene: the sector keeps that scene, view point 1 is one of its
  holders, and A idles (keeps=). Before, the table gave the sector up because it was "home" now: the ships and everything
  already there stayed in the table's scene and whatever came afterwards went to A.
- View point 1 leaves a sector another view point stays in, whose bodies are in A: A stays with that sector (pins=). X4
  moves A's anchor to slot 1's new zone inside the re-parent (`0x97dff0`, the call at `0x97e4f9`); that call goes
  through the gate's anchor call, which skips it and pins A when another latched view point is still in A's anchor
  sector. While A is pinned, X4's anchor call for A is skipped, the latch anchors A at the first view point in its sector
  like a table scene, and a sector for which X4 answers A (the universe player's) is given a table scene at that moment
  if a view point is in it (lazy=): slot 1's ship asks at its re-parent, a frame before the next latch. A is X4's own
  again when nobody is left in its sector or view point 1 is back in it (unpins=).

## 2026-11-28: scene A's anchor on the latch (native_gate_view_scenes_anchor = 'latch', a default)

X4 moves an anchor in one place only: the player camera's zone change (`0x97dff0`, the call at `0x97e4f9`; the image's
only call of `0xbd410`). A client's own camera leaves view point 1's ship when its player takes the target view or
another camera mode: the camera goes to the targeted object's zone and A's anchor with it, on that client alone. Every
body of A is then kept in other coordinates there, and from that step on their float results part in the last bits. In
a showcase capture slot 1 took the target view of a carrier at tick 600; at 641 client 1 re-based A by (45572, -64000,
108138) m, every body of scene 0 moved, the Jolt step digests were apart from that step, and a fixture actor's
orientation was 1-2 ulp off in the ticks after. An observed battle parted the same way at 2,086 (target views at 2,045).
With 'latch' X4's camera call for A is skipped (anchor_camera=) and the latch anchors A at view point 1's zone, as it
anchors the table's scenes at theirs: the same zone at the same tick on every client, whatever each client's camera
shows. 'native' keeps X4's own call.

## 2026-12-03: the pin under 'latch'

Seen live: player 2 fell through a station's floor and flew through its hull. With X4's camera call skipped, the pin was
left to the anchors' pass, which runs after the latch's table: by then the sector view point 1 had left was already the
table's (a new sector of view point 2), "tabled" held and A was never pinned. The table gave that sector a fresh scene
while every body made there before (the station, the ships around) stayed in A, which went with view point 1 to a
sector of another cluster without a rebase: in the sector's own scene the station had no floor and no hull (player 1 to
Getsu Fune at 13580, assigns 1->2, pins 0; player 2 stepped onto the dock at 15173 and fell 1,900 m). Now the pin is
decided where it is deterministic, before the table is built:
- at the latch, first: view point 1's sector is not A's anchor sector any more and another latched view point is still
  in that sector, which the table does not hold: A is pinned to it (pin:<latch>/..);
- at slot 943's question for view point 1's new sector (its ship's bodies at the re-parent, a frame before the latch;
  the simulation's question, never a presentation scope's): the same rule, then that sector gets a table scene at once
  (lazy=), as X4's camera call and the lazy answer did in 'native' (pin:../<ask>/..). When nobody stays, A's anchor moves
  to view point 1's new zone at that question (pin:../../<moved>), so the ships re-bodied in that re-parent are made in
  the new frame, as X4's camera call made them in 'native' (a move into another cluster is not rebased). Waiting for the
  latch made those bodies (view point 1's ship, and any other ship arriving with it in the same tick) in the old
  anchor's frame: in a round trip through the gates two ships teleported into one sector at the same tick, and neither
  got a jump gate trigger.

## 2026-12-03: the walking player's frame

X4's FirstPersonController makes its character (JPH::CharacterVirtual, through `0xc3080`, kept at FPC `+0x270`) once,
in the scene slot 943 answers for the player's zone (`0xd7cf00`; the scene at wrapper `+8`, its PhysicsSystem scene
`+0x20` at character `+0x18`), but moves it in the frame of scene A's anchor: the walking update (`0xd7fd81`) and the
placement (`0xd82c72`) read g_PhysicsSceneA and take the room's transform relative to A `+0x40`. For X4's one player A
is always its zone's scene; for a player whose sector has a table scene (or view point 1 while A is pinned) the
character stood in one scene at the coordinates of another's anchor. Both reads go through a stub (a region camera jump
of this group) that takes the character's own scene, A when there is none. And before each walking update the character
is moved into the scene its owner's zone answers now (the wrapper's scene and the character's system; X4 sets the
character's position from the FPC's pose in every update, `0xc4820`), since an FPC outlives the scene it was made in (a
slot keeps its FPC from walk to walk, across sectors). A character with an inner body (`+0x180` not -1) stays where it
is (counted; X4's settings give it none). Status fpc:<moved>/<inner body, not moved>/<no scene>.

## 2026-12-03: a view point's arrival before the latch

In a round trip through the gates player 1 flew through the Asteroid Belt's jump gate CUN-724 with no jump; player 2 had
arrived there 45 ticks before it, beside the gate (player 1 alone passed). A view point's re-parent raises its new
zone's chain at once (view points' connect, 28 Nov: X4's own rule for its player, widened to every view point), and with
the zone everything under it whose level rises, all before the latch gives that sector its table scene. Each such object
asked slot 943 then; X4 answered no scene (the sector is neither its player's nor its camera's) and so did the gate, so
it made no body and kept none for as long as its level stayed: a ship gets its bodies again at its next frame (Ship slot
674 at attention 9), a gate does not (two clients at 150 ms on 9.00: CUN-724 had no record `+0x260`, `+0x268` or
trigger `+0x410` from player 2's arrival at 2416 to past 2594 while both ships were in the sector's scene C; player 1
crossed the gate's plane then; by 4830 a later level change had given the gate its bodies). The latch's refresh does
not ask again: the zone's level no longer changes. Alone, player 1 is X4's own player, whose sector X4 answers with A.

Now no native scene, or a native B the table does not hold, makes the sector's table scene at once (a view point in
the sector, a free scene, not in a presentation scope; lazyb=B/none in the status), the scene the latch then keeps for
it. A first fix on X4's B answer alone did nothing in this case: lazyb stayed 0.

## 2026-12-04: the first latch waits for the zone slot

The view points' latch holds its refresh while the zone slot is not ours: the group goes in at the gate's join point
after the first admitted frame, and that frame's latch came first, so what rose around players 2..N got no bodies. A hot
joiner keeps its own way: its admission latches without a refresh and installs the group there.

## 2026-12-06: X4's answer inside a slot's scope

Seen live in a hand test: player 1, standing in its fighter, fell through the cockpit's floor and was put back every 52
ticks. X4's slot 943 (`0x83fe70`) answers A for the sector of the player at g_Universe `+0x230`, and in slot k's scope
that is P_k. So whatever asked in P_k's scope for a zone of player 1's sector while P_k was in another got 'no scene',
and the rule above then made that sector, where view point 1 is, a table scene of its own: everything made there before
stayed in A, everything after went into the table's, player 1's walking character with it, and the two do not collide
(slots 2/1, lazyb 0/2, between ticks 260 and 320, where player 2's story copy made its wingmate; player 2 had been put
into another cluster at 140). The other way round, A was answered for P_k's own sector while the table did not hold it
yet. Now the answer in a slot's scope is what X4 gives outside it: A for view point 1's sector, none where X4 answered A
for P_k's (then the lazy rule above). The scope is the simulation's, the same on every client. Status
scoped:<view point 1's sector given A>/<P_k's sector not given A>.

Rows VIEW_SCENE_ASK (with the MPP_NOTICE rows): the first ask of each kind, slot, sector and script cue: the tick, the
slot, home (view point 1's sector) or other (P_k's), what X4 answered, the zone, its sector and P_k's sector by ID, the
cue whose action asked (- when none is known), and the callers inside X4.exe as 9.00 RVAs, innermost first.

Proven by one pair of live runs (two clients, the hotfix X4; player 2 warped out of Mars at tick 100). In both, at tick
191 player 2's story copy (GS_Terran1, Setup_Wingmate) made a ship in Mars, the script's create action asking for its
bodies' scene (`0x51bbfc`) in slot 2's scope, and X4 answered none. With the rows alone Mars got its second scene:
player 1 fell through its floor 44 times in 1,144 steps on foot, and player 2's shots and its ship went through player
1's. With this rule (scoped:3/0): no second scene, no fall, the shots hit and the ships collided; both in sync to 9,044.
What it takes in a game: a script of player k's making something near player 1 while player k is in another sector.

Not covered: a sector that has A because view point 1 was alone in it, which another view point then enters and view
point 1 leaves in the same tick. Traffic and highway parameters still answer for two sectors (uncovered= in the status).

## 15 Dec: A's own sector keeps A (X4LS_SCENE_A_KEEP, release 667be88be)
Player 1 teleported away from a station where player 2 stood. Inside that tick X4 stopped answering A for the
station's sector and gave B; the table made a lazy scene for it (view point 2 was there), so the latch never pinned A.
A went with player 1 and the station's floor stayed in A: player 2 fell through the station. While A is not pinned,
slot 943 now answers A for A's anchor sector when a latched view point is still in it; the latch then pins A there.
On by default; X4LS_SCENE_A_KEEP=0 restores the old answer. Status akeep:<on>/<answers>. C and Rust alike.

## 26 Dec: a super highway has a scene of its own while the PCs share the sectors (perf/sector_owner/rides.rs)
A super highway lies in no sector, so the table never had one, and X4's own answer (slot 943, `0x5f9680`) is A when its
player flies there or is in the sector it leads to. With shared sectors (perf/sector_owner, the rule `near`) A is each PC's
own player's scene, with another middle on each PC. Now such a highway has one of eight further scenes, made in such a
session only, while a player flies on it, and else none; X4's answer does not count there. View point 1 on such a highway
leaves A to those who stay in its sector (A is pinned, as at a gate). VSC_EXTRA was 14 then: the table's six and these eight (since 28 Dec 23: fifteen and eight).
The rule stands in perf/sector_owner/rides.rs, which is in the library whichever half of this module modules.txt names (C,
today); view_scenes/rides.h is what C asks of it, and the Rust half asks the same at the same places. A first draft had it
in the Rust half of this module alone, where no library had it. `sown_hy_made` (PERF_NEWER) tells: 0 with the rule `near`
is that fault.
Not covered: region_camera's answers for things in no sector are still view point 1's (`object_k` 0).
A joiner's admission latches without the scenes, and nothing changes at its next latch: beside a ridden highway it had no
scene for it, and no bodies there, until its own view changed (READ by a second agent). The highways now get theirs where
the scenes are made, too. What the load put into A there stays in A (player 1 rides while somebody joins): a body made
anew would take a number the session gave long ago. `sown_hy_elsewhere` counts such bodies, and must be 0 else.

## 27 Dec: a player whose view is left out holds a scene too (perf/sector_owner/left_out.rs)
While the PCs share the sectors (the rule `near`) each PC leaves out the views of players who are far away. The table
went by the view points, so a sector gave its scene away while such a player was still there, and got another one when
the view came back. The room a player is in, and the ship around it, keep X4's level 11 ("in a room") all the time and
with it their bodies, and at that level X4 does not ask again which scene they belong in (Destructible slot 701 asks at
a change of level, Ship slot 674 at level 9).
MEASURED (docks12-floor2, body_look and body_census on both PCs every 4 and 40 steps): on player 1's PC the sector had D
to step 1,220 and B from 1,640; the docked ship player 2 walked in stayed in D, the dock around it was made anew in B,
and player 1, who came aboard in 1,820, stood in B and fell through the ship's floor. On player 2's PC all was in C to
the end.
Now the table, A's pin, the lazy scene and `akeep` ask for all who hold a scene: the view points, and behind them the
players whose view is left out (view_scenes/left_out.h, `vsc_holders`; `holders` in the Rust half). Without owners there
are none, and nothing changes. What served a view point at the last latch is found by its runtime ID, for a view left
out moves the later ones up. The levels go by the views as before. `sown_lo_held`, `sown_lo_without` and `sown_lo_apart`
(PERF_HANDS) tell.
## 28 Dec: a free scene for everybody who moves (X4LS_SCENE_SPARE)
Two groups of 0.29.5.4 with four seats, both after a Resync: player 2 on foot stood without a floor, could look but not
walk, for as long as he stayed there (`PILOT_INPUTS ground=2:1179/0/0`; the keys arrived and were replayed). Four seats
had four scenes. The load had put every ship into its own sector, player 3 was gone at step 3, and at step 42 player 2
was put back into a ship in another sector than his own: the scenes of the two sectors left rested (VSC_GRACE, their
systems were not empty), so the new sector got none until step 608 (`blocked:566/0`). By then its rooms had asked for
their bodies, once, as their level rose, and a scene that comes later does not bring them.

Now the table starts with two scenes for every seat but the first, B among them, so everybody can leave their sector in
one step; and the latch makes one more whenever none is free, up to 16 with B, and keeps one free for who arrives inside
a step (the lazy rule, 3 Dec). The latch is the simulation's, so every client makes the same scenes at the same step. On
by default; X4LS_SCENE_SPARE=0 restores the old number. Status made:<scenes>/<made after the first frame>/<went back>;
blocked: counts the steps with a sector without a scene and must stay 0.

A scene also keeps the sector it was left in: who comes back gets that one, not the first that is free (share-audit's
question): what still stands there is in it and does not ask again. In both reports the scenes left were still full 560
steps later, so a player who came back within ten seconds would have stood without a floor with any other scene.

X4LS_SCENE_START=0 to 9 (tests only) is the number of new scenes at the first frame; the table grows as ever. A seat that
is still open leaves the others one scene more than they can use up (28 Dec, three players, 7,580 steps: made:4/0), so a
late join into a table that has grown could not be played on purpose: with 0 player 1 leaves two sectors, one after the
other, while player 2 stays in the first, and sits in a grown scene when the friend asks. Every PC needs the same value.

Not measured yet: what a scene costs in memory and time (an empty one is stepped like any other), and a put into a sector
nobody holds while a scene is free (does what is there ask before the latch?).

## The byte X4 leaves in a new scene (row 381, 31 December 2026)

X4's scene constructor (0xba090) writes every field of the 0x50 bytes but +0x4b, the order to put every body where its
owner is in the next step (read by the step at 0xbb031, cleared behind it, set by the anchor's move at 0xbda10). X4's own
A and B have it from the session's first step (physics/shape_order). The scenes made here had what the memory held
before, another byte on every PC. Their first step sets the clock alone; the second, one step behind the bodies' making,
read the byte. X4 makes a dock area's sensor (0x51c8d0) in the frame of its own zone, not in the scene's: with the byte
set it went to its dock, without it it stayed off by the distance of the two zones. MEASURED: two hosted games in which
a dock area was touched on one PC and not on another; one of them, on 0.29.7's library, stayed in step otherwise, in
the other a ship's speed parted on its approach. In both a player's sector had one of the scenes made here. The way from the byte to the touch is read
from X4's code. `X4MP_SCENE_SYNC` (the host's value, on unless `0`) sets the byte in every scene made here, at the first
frame and later (`vsc_grow`, a late join). `made:` in REGION_CAMERA's view_scenes has the number as its fourth figure;
the note `SCENE_SYNC set= found=` says how many had the byte by chance, each PC's own.
