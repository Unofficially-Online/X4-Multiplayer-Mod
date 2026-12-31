# View points: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/attention/view_points/view_points.h` and its
parts. Newest last.

## Why view points exist

X4 computes an object's attention level (1..11, kept at component `+0x1ec`) in one virtual function, vtable slot 703,
which `U::Component::SetAttention` calls from a single call site. The level decides whether an object has physics
bodies, how much of its per-step Move work runs, bullet tests, nav upkeep, and what AI and MD see of it. The
implementations that depend on a viewer read the local player object (universe `+0x230`) and the camera list
(universe `+0x2c0`, count `+0x3c0`, player camera `+0x3d0`):

| Implementation | 9.00 RVA | Rule |
|---|---|---|
| Positional | 0x753350 | an interior holding the player: 10 |
| Object | 0x6d20b0 | the player or a camera within the nearby radius: 9 |
| Ship | 0x7d5110 | the ship carrying the player: 9 |
| Controllable | 0x4640e0 | |
| Room | 0x76e520 | |
| Zone | 0x843b20 | the player's or a camera's zone: 8; within its size + 50 km: 7; else 6 |
| Sector | 0x78d6a0 | |
| Cluster | 0x3bb7f0 | |
| WalkableModule | 0x80e590 | |
| CutsceneAnchor | 0x4b9cc0 | |
| camera-anchor ancestry test | 0x3e50e0 | |

In multiplayer each client's camera follows its own ship, so the levels, and with them the simulation, differed per
client. The module points the 20 loads of the universe record in those functions at a pointer on its own page,
which holds a stand-in record (player = one view point, no cameras) during an evaluation, and rewrites the slot-703
call (`ff 90 f8 15 00 00`) into a call through the page (`ff 15 d32`) to `view_attention`. Rendering keeps the camera.

## Diagnostic rows and the callers table

The rows were added to name the objects whose level still differed per client after view points. They showed one
client's fixtures dropping from 9 to 8 at ticks 47..63 while the other's stayed 9: evaluations, or what triggered
them, still differed per client. The callers table came later, when the total number of evaluations differed by one
on one client at irregular ticks while every level stayed equal.

## Camera and cutscene triggers

The camera's context change (`0x97dff0`) posts CameraEnteredEvent / CameraLeftEvent to the components around the old
and new context, on each client for its own camera. Their handlers re-evaluate attention: Ship OnCameraEntered/Left
(slots 366/367, `0x7cddc0`/`0x7cde70`), the Zone and Highway handler `0x83a3d0` and Cluster OnCameraLeft `0x3ba8b0`.
Cutscene shots (the cockpit's target and comm monitors, conversations) re-evaluate directly: the shot end
`0x10d5f00`, the shot camera update `0x10d5f90`, and ShotCamera / CameraAnimated slot 2 (`0x10d7f60`, `0x10e22f0`).
In a three-client test the client whose camera was in the cockpit ran one evaluation more than the others at
irregular ticks, and fighters near its camera took collision damage there alone. The nine call sites are filtered.

## Client-local scopes

One map key press on one client built the map object (AddHoloMap `0x22c270`, from `UI::CUIController::Move`) in "the
player's room", which in that client's presentation scope is its own slot's cockpit. That client ran about 185 more
evaluations in that UI frame, two stations changed level, and 614 objects of one temporary zone held other levels
later. None of the nine trigger sites is on that path, so evaluations inside client-local scopes are filtered too.

Then a camera destroyed two ticks after AddHoloMap (`~Camera 0x9794a0` calls `0x97dff0(camera, anchor, NULL)`)
posted CameraLeftEvent to its anchor's parents. Two handlers outside the nine sites re-evaluated the player's
cockpit (`0x6b8540` by a tail call, and Room slot 701 `0x76e6a0` through `0x3d597a`), and the player, its computer,
its camera anchor scene and its UI positions followed by propagation: exactly the five objects in which the census
differed. `0x97dff0` is the only function that builds those two events, so any evaluation with a return address in
its body is the sixth scope, "camera".

## Source 'ship'

With one client's camera held 70 km off its anchor, the Zone implementation evaluated several zones to 6 instead of 7
at ticks 2 and 3 on that client alone. Under view points the Zone rule's only per-client input is the player object's
position relative to the zone, read through the object's movement controller, and on that path the position follows
the camera. The ship the player occupies (found as `U::GetPlayerOccupiedShip 0x9f7a40` does) is simulation state.

## Sector changes and the physics scenes

The latch's refresh makes X4 create the physics bodies of everything whose level rises around a view point's new
place, and X4 asks the zone for its physics scene at that moment. The scenes' table was brought up to date one call
later, so the new sector had no scene yet: objects near the arrival got their level and no body, and nothing asked
again while the level stayed. Seen as a mine ahead of player 2's ship, in a sector only that player had entered, at
level 9 without a body: no bullet hit it and its sensor never saw the ship. `view_before_refresh` now brings the table
up first, and the zone a view point left is refreshed too, so that sector drops in the same step.

## Phantom players

Added to measure what a session with about twelve players moving between sectors costs, without twelve clients.

## The re-parent rule (ConnectTo)

`U::Component::ConnectTo 0x3d6e50` re-parents an object (slot 624). When the object is in the live player object's
`+0x70` chain, X4 recomputes the new parent first (`SetAttention(parent, 1)` at `0x3d6fa8..0x3d6fb0`) and only then
the object (the call at `0x3d6fbd`). An object's level decides whether it stays active (`IsActiveAtAttention
0x3e6a10`: level 7 or more and the parent active); Positional slot 701 (`0x753480 -> 0x754770`) releases an inactive
object's part animations and bodies (component `+0x208`) and builds them again when it is active.

A slot ship is not in the live player's chain, so its new zone kept the level it had (6 for a zone nobody is near)
until the next latch. A slot ship that jumped through a gate went inactive at its ConnectTo and was rebuilt in the same
tick by the latch's refresh; its pilot's chair came back in the default pose and its client saw the cockpit from
behind the chair until the end. The same happened at a far warp and at a highway entry. The rule now covers every
view point.

## The view point floor

A slot ship under X4's docking autopilot entered a temporary zone; its ConnectTo evaluated it to 5 (with the view
point as the stand-in player, the player chain starts at the ship's parent, and the Positional rule returns an
inactive ancestor's level), so it went inactive (27 animation listeners and its bodies released), and the latch's
refresh raised it to 9 in the same tick (180 animation units and 10 bodies made again; the chair came back turned).
It happened on every client alike, so it was in sync but visible. A view point now evaluates at least 9, as X4's own
player's ship does.

## Dead slots in their suits

Until a dead slot seated in its own spacesuit became a view point, a suit in a sector without another view point had
nothing around it at a player's attention: that player's window stayed empty and black for the ten seconds until the
respawn.

## The default mask

Until 29 Nov the default mask was `0xf`, from when there were four slots; after the change to eight players, slots
5..8 were masked by default (no view point, their surroundings at low attention). The default is now every slot.

## The refresh hold

The scenes group goes in at the gate's join point after the first admitted step, but the first latch runs inside
that step. Its refresh raised everything around players 2..N; each object asked X4's own slot for its scene, got none
(not X4's player's sector), made no body, and kept none while its level stayed. After a continue that left players
2..N away from player 1, satellites took no hits from repair lasers for minutes. The refresh is now held, and owed,
until the scenes' zone slot is ours.

## Player one on foot far from their ship, after a load (24 Dec)

A game saved while player one stood on foot in another place than their own ship, in another zone, could not be
continued: "player identity MD results: result_count:0/6" at step 30, on every PC alike, and a resync in that state
ended the same way. While playing, the view point follows the player there (`view_follow`). In the first steps after a
load it could not: the lookup of player one's place read the players' own record, which is only filled when the players
are set up. So the view point was the far ship, the place they stood in fell to level 4 at step 2, X4 no longer moved
it nor player one in it (`PLAYER_TIMER calls=` stood still), and the six set-up events of step 20 got no answer. Until
the players are set up, player one's place is now read from X4's own player, who is player one on every PC then.
Seen in two reports of release 0.28.18.1; the saves themselves are whole.

## On foot in another ship of the same zone (25 Dec)

A walker's view point went along only into another zone, for a step from the docked ship onto its station needs no new
one. But who teleports by the map into another ship close by stood there without a point: a player of 0.29.0.3 could
not walk in a small ship's cockpit for a minute, until the two ships' zones were no longer the same (the rows of that
game: the point went to the ship 1,190 steps after the teleport, on the other PC at once). Now it goes along into any
other ship, unless that one carries the player's own.

## On foot in a station, the own ship flies off (31 Dec)

A player of 0.29.6.2 sent their ship to a refit by the map while they stood at a trader in a station, in one of the
rooms X4 makes and takes away. Their view point was the ship until the end (`VIEW_POINTS ids=`), for the ship was still
in the station's zone. About 3.3 km away the station fell below the level at which X4 keeps such rooms; X4 took the room
away without asking who stood in it, put the player into space in a suit, and they died. X4 alone has the player as its
view point, so the station stays awake there. Now a walker's point is the station or ship they stand in unless that one
carries their own ship: docked there, nothing changes; the point moves in the step in which the ship leaves.

## Player one on foot, their ship lost (25 Dec)

Player one stood in a station and the ship they had left was destroyed. X4's own player walks on then, and no ship is
found for them any more; the point where a walker without a ship stands was only for players 2..N. So player one had no
view point: X4 stopped moving the station, and with it player one and everybody else (the other players' Moves run
behind player one's), until a resync. Measured in two test games, 0.29.3 among them, on both PCs alike: `viewpoints=`
2 to 1 at the loss, `PLAYER_TIMER calls=` standing still for the 1,000 steps to the resync. A player 2 who flies loses
the end of a docking, the autopilot's upkeep and the hazard warning for that time.
Now player one has the point where they stand from the step their ship is not found any more, unless they are dead or it
is that ship.

## The zones beside the one a player comes into (27 Dec)

A player of 0.29.5 lost shield to nobody: no attacker in sight, on either PC. X4 gives a zone linked to the player's
zone level 6 ("adjacent zone") or 7 ("visible", within its size + 50 km), any other zone of the sector its sector's 5
(`0x843b20`; the links, connection type 6, are made with every zone within 100 km + size when a zone is put in). A ship
is drawn, has a body and fires real shots from level 7 on; below it its fight is worked out by numbers. `U::Zone::Move`
(`0x834950`) asks again only for zones above 5. What lifts a linked zone from 5 is one handler, OnCameraEntered /
OnCameraLeft of a zone (`0x83a3d0`, slots 366 / 367): SetAttention for every linked zone, then for the zone itself. Our
filter answers that handler's questions with the old level, for a camera is one PC's own, and only the view point's own
ship, zone and sector were asked in its place. So whoever flew more than some 100 km away within one sector and came
back, or arrived in a sector where another player was, could have neighbours that stayed at 5 for good: ships nobody saw
and that still hit, for every player and on every PC alike. In that game the player's zone had 21 links and X4 asked 16
zones a step, one of them at 7, for 18,000 steps; no real shot hit anything in the whole universe in that time.

Now the latch calls that handler itself for each zone a view point comes into (the ones it left stand above 5 and go
down by themselves), in the same step on every PC. The handler only names the zones: its questions are noted and answered
with the old level, then each zone is asked in the order of the runtime IDs. A joiner takes the levels from the session's
record, as before. `VIEW_POINTS neighbours=entered/asked/raised/left[@step:zone:from:to]`: the same on every PC.

## Writing code across two 16-byte blocks

Bytes that span two aligned blocks are written by two compare-and-swaps, and another thread can run the code in
between. A call's displacement was once torn this way at the nav mesh module's restore; `nmesh_split_cas` in
`determinism/navigation/nav_mesh.h` writes such a call safely.

## In Rust (8 Dec)

The module was ported line for line first (the pilot: its own crate, a hand-written shell), proven by the C-versus-
Rust status text dump and four live games. It then moved into the engine crate in readable Rust: one state of cell
structs in C's field order, files named for what they do, the patch sites, our page and the ConnectTo stub through
the core's patch library (core B4). The C module stays the default until a mixed live game on both game images.
