# Highway players: history

The module: `determinism/navigation/highway_players.h` (before the move `lockstep_highway_players.h`). Newest last.

## 2026-11-25: player 2 saw no tube
Measured in a continued two-player session with the same goto and throttle for both players: X4's own player flew
into a superhighway, rode it inside the tube for 3.5 s and left it in the next sector; player 2 entered it, saw no
tube, no cockpit frame and no highway HUD, showed 0 m/s and sat at the entry until a script moved the ship away
(twice: 90 s and 80 s).

What X4 does (9.00, read from the code). A highway (`U::Highway`) whose attention rises to 8 (Highway slot 701; the
player or the camera in it, with view points any slot's ship) creates its HighwayScene (highway `+0x680`): the tube,
its boosters and blockers, the lanes' traffic. Every ship in the highway is handed to the scene: X4's player's ship as
its player, every other one as traffic (a HighwayShipController moves it relative to the player), at the scene's
start (slot 701) and when a ship enters (slot 129) or leaves (slot 130, traffic removed). The test is X4's player's
ship. The scene and its traffic follow the player through the camera anchor's controllable: the scene's update (slot
674) and slot 684, its speed scale, its boosters and HighwayBooster slot 870, the scene's controller
(HighwaySceneController slots 6 and 7: the scene's transform and velocity are the player's) and the traffic's
(HighwayShipController slots 6 and 7); the traffic density asks X4's player's ship. The highway flight model takes the
player branch (HighwayFlightControlModel slot 8, slot 14) for the player's controllable, by runtime ID.

For players 2..N all of those answered slot 1 on every client (the camera anchor is X4's own player outside the
presentation scope; X4's player is slot 1's). Slot 2's highway had its scene (attention 8), but slot 2's ship was
handed to it as traffic, whose controller placed it relative to slot 1 in another system: no speed, and the tube
followed slot 1.

The fix, on every client alike (simulation): each of those 15 calls goes through a trampoline on this module's page
near the image that passes the call's context registers (the scene, booster or controller; the ship and the highway;
the ship's ID) to a rule. A highway's player:
- X4's answer when that ship is in the highway (its parent is the highway or the highway's scene): slot 1, as stock;
- else the slot 2..N ship the highway took as its player (recorded at slot 129 / slot 701, first come), while that
  ship is still in that highway;
- else the first seated slot 2..N ship in slot order that is in it; else X4's answer (nothing changes).
The camera calls and the density answer that ship; slots 129 / 701 answer every slot 2..N ship as X4's player's ship
(recording it when its highway has no player yet), slot 130 the recorded player; the ID calls answer the asked ID when
its ship is a slot 2..N ship in a highway. So each highway's scene follows its own player, no player is its traffic,
and every player's flight model is the player's, as X4 makes them for its one player; slot k's own client sees the
tube around slot k's ship (its camera is in that ship). Every input is the simulation's (the slots' seats, the ships'
parents, the record kept in the simulation's order); nothing here reads a client's camera, view or input.

Not covered: the highway parameter of UniverseFrameUpdate (region_camera answers it per view point), and the Linux gate.
Pins (they refuse the arming): the three functions and a block around each site (its context registers' set-up), the
sites' calls as X4's. Installed before the snapshot load (compare-and-swap of each 16-byte block a site touches;
nothing runs them then); every gate tick checks the sites (stop 237, `why=site_lost`); the stop restores them. The
region camera's pins of the flight model read these sites as X4's. The camera probe (a diagnostic on nine of the
sites) is refused beside it.

## 2026-12-03: stuck at a superhighway
In a live three-player game, players 2 and 3 rode a chain of superhighways in opposite directions, player 1 parked.
After 16 highway rides between them, player 2 stopped dead at tick 43040 and player 3 at 43520, each at the start of
its next highway: no steering, no stand-up. The census of player 3's client: while riding, each ship's parent was a
Highway (the highway's player); stuck, its parent was a HighwayScene: the scene's traffic.

Slot 129 hands a ship that enters a highway with a live scene to the traffic function unless it is X4's player's: it
gets a HighwayShipController (its controls gone, moved relative to the scene's player) and is connected to the scene.
Here that answer is the asked slot ship only when the record takes it, and the record of a highway's player was never
cleared: slot 130 reaches its site only for a ship whose parent (now or in the other buffer, `+0xe0`) is the scene,
that is traffic, never for the player that X4 keeps under the highway itself. So every ride left its record, the 17th
found the 16 entries taken (full) and handed its player to the scene as traffic; a highway another player had ridden
earlier refused the next player the same way (its stale record named the other ship). Now a record holds while its
ship is alive (its ID) and in its highway; a stale one is free for the next ride and counted (`stale=`). At most
PILOT_SLOTS-1 records are live at once, so the table cannot fill (`table_full=`, watched as DEGRADED).

## 2026-12-04: two players in one highway
In a live action test, player 1 entered a local highway and player 2 the same one 10 s later. Slot 129 asked whether
player 2's ship was X4's player's: X4's own player was in that highway, so the answer stood (stock), and the traffic
function made player 2 the scene's traffic: a HighwayShipController as its controller and the scene as its parent. Its
HUD read 0 m/s for the whole ride (GetPlayerSpeed reads the controller's velocity: the HighwayShipController's) while
it flew about 11.5 km/s, and when player 1 rode on into the next sector player 2 stayed at the highway's end with no
controls: the traffic controller of a scene whose player had left. The world parted at tick 3600.

The answer only picks a path: slot 129 skips the scene for X4's player's ship (it rides under the highway itself, by
its flight model), slot 701 registers it as the player instead of as traffic; the flight model (slot 8 and the step)
gives X4's player's controllable a speed scale of 1 and no lane wobble, every other one the traffic scale and a
wobble seeded by its ID. Now every slot 2..N ship is answered as X4's player's at slots 129 and 701 and in the flight
model, beside X4's own player or another slot's recorded one (counted `shared=`): it rides the highway as X4's player
does, its HUD reads its own controller, and it leaves at the end by itself. The scene (tube, boosters, traffic, camera
calls) still follows the highway's first player; when that one leaves, the next slot ship in it. Left as it was: a
ship that is already traffic when it leaves (slot 130: X4's answer).

## 2026-12-25: a save on a highway, then Continue (GitHub 49)
Two reports of 0.29.1, two Windows PCs each, in step all the time: a game saved while player 2 rides a highway, then
continued. Player 2's HUD showed -670 m/s, the ship could not leave the highway, stopped at its end and stayed; only
the autopilot freed it. From the logs of both pairs: the ship stands still at its saved place for 35 steps, gets its
player in step 35 (pslot_seat_ship) and then flies by that player's own hand along the tube. The rules were asked about
the highway in every step, and `players=0 shared=0`: none of X4's "is this ship the player's" was answered yes before
the ride after the autopilot's (`recorded=1`).

READING (X4 9.00). X4's player's controller looks for the way out itself (0xd85700: past the end, through the highway's
exit gate, or into the zone at the ship's place) and only while the ship's parent is a zone, a highway being one. The
highway's scene is none, so a ship that hangs in it is never let out by hand; the pathing agent's own step has a second
way out, the autopilot's. The scene is made when the highway's attention rises to a present player's (slot 701), here
inside slot 2's take of the controls: the slot counted as seated only behind it, so the site's answer was "not the
player's", and slot 701 handed the ship to the traffic with its player at the controls. The parent itself is in no
log: that part is inferred.

Now a ship whose controls a slot takes counts as that slot's from the first moment (`hwp_take_begin` / `hwp_take_end`
around the seat), and one that hangs in the scene when the take begins (another player's highway, a late joiner's
parked ship, an own ship that rode as traffic) leaves it first by the call X4 makes when its one player boards such a
ship (0x5f04a0: the traffic controller off, the booster gone, back under the highway, which asks slot 129's question).
Player 1 needs none of it: X4 answers for its own player from the load on. Status: `takes=` takes on a highway,
`freed=` ships taken out for them, `left=` still in the scene behind a take, `in_scene=` players' ships in it now; the
last two must be 0.

Not covered: a player 2..N on foot in a ship whose pilot flies the highway as traffic rides on as its passenger (X4
takes such a ship out of the traffic for player 1); what a highway's scene holds is in no late join's package.

## 2026-12-25: somebody on foot makes the others' ships traffic (GitHub 49, the cause)
The change above was not it: a game through a resync on a highway ends well without it, too. What both reported games
have in common stands in their logs. Player 1 is on foot from the load on; player 2's body is put into its seat in
step 36 and taken off it again by step 39 (`connects=1/1 parks=1/0`), and never comes back; in the very steps of that
park the ship jumps (2.3 km in one of them), and from then on the camera's rule is asked by the traffic's controller
(`last_local=` site 7) with `players=0`, until the autopilot takes the ship out.

READING (X4 9.00). While anybody is on foot, the bodies of slots 2..N hang off the world tree (players/on_foot/
pilot_foot_body): X4's own ConnectTo with no target. To X4 the player has left the ship, and its change of a player's
parent (0x702f40) gives the ship a player left on a highway to the highway's traffic (0x5f0320): a new controller, the
scene as the ship's parent, a place in the traffic's lanes. Coming back into the seat (0x5f04a0) undoes it. So it
needs no resync: any player who gets up holds every other player on a highway in its traffic until all sit again, and
a take's freeing (above) is undone by the park three steps later. The step before a join's save parks as well.

Now that one call goes to `hwp_hand`: while a player leaves the tree and the seat goes on (`hwp_park` around the park,
and around a walking player's parking behind a move to another room) the ship keeps its player and the call is left
out; when a seat ends, X4 does as before. A walking player who goes through the airlock into a suit was parked before
their seat ends, and X4 asks only once: `hwp_player_left` gives that ship to the traffic then, behind the suit's start
(`given=`). The site lies in a function the foot bodies pin whole, so it is ours only from the first take of a ship
on. Status: `hand=` 1 the site is ours, `kept_out=` ships kept out of the traffic.
The fault was played red on the released build five times (player 1 gets up while player 2 rides, on the last highway
and on the first; a resync with player 1 on foot): player 2's ship stands at one place at the highway's end until
player 1 sits again. The cure is not played yet.

A second look found the same fault by another road (READING): X4 asks of the player who moves only whether their ship
changed, never who else is aboard, because it has one player. So a passenger who teleports off a ship on a highway gave
it to the traffic under the hands of the player who flies it. `hwp_hand` now asks for the last player: the ship stays
out of the traffic while it is the first ship up from the place of any player, seated or on foot, parked or not (a
player in a fighter docked aboard counts for the fighter, as in X4). The same question stands before
`hwp_player_left`. A ship a player comes aboard leaves the traffic, X4's own way, and goes back when the last one has
left. The site is ours from the first park on, too: a player who never took a ship can be the passenger. At the stop
`hwp_installed` stays 1 when the site could not be put back, so the stop reports it.
Not covered: a player who walks from a ship that rides a highway into a ship docked aboard it gives nothing back.

## 2026-12-28: a scene is taken down while a player rides in the highway
With shared sectors a PC looks at another player only near what is nobody's. When it stops, the highway that player rides falls below
level 8 on that PC, and X4 takes its scene down (0x5ffb60): it lets every ship out (0x5f04a0), and each asks at once (slot 129)
whether the scene's player is in the highway (HighwayScene slot 684). By our rule the answer was that player, so each went straight
back into the scene, and then the scene lost its highway (READING, X4 9.00). MEASURED (hl40-loop, kit 0540): ship 16f8a1 hung
in such a scene on PC 2 at its crossing in 2,735, could not be put where its owner told it, and the scripts of PC 1 alone heard that
it left; the worlds parted in 2,742. Now that one question has no player for an answer while the highway's level is below 8. Without
shared sectors every PC looks at every player, a highway with a player in it is at 8 or more, and nothing changes. Counters:
`sown_tn_ended`, `sown_tn_gone` (perf/sector_owner/tunnels.rs).

## 2026-12-29: the ships X4 puts into a tunnel came to another player's spot
X4 fills the tunnel around its rider with ships of its own (0x5ef820 decides how many, 0x5f06b0 makes one). A new one comes 10 km
before or behind the rider's spot, by its speed, and ends at once where that is outside the tunnel (READING, X4 9.00). Whose spot
that is it asks with a call of its own (0x5f070e to 0x9fc6f0: what steers X4's player's ship along a way), which names no highway
and was not among the fifteen. So the tunnel of a player 2 to 8 was filled around player 1's spot: with player 1 in no tunnel
every ship ended in the step it was made, and with player 1 in another one it came to a place far from the rider and ended when
0x5ef820 next looked (more than 10,050 m away and going). Such a rider saw no ships, and X4 made some in every step for nothing.
With shared sectors it parted the worlds. MEASURED (loop3-0549f-c, kit 0549, three players): in step 3,134 all three PCs made the
same small ship for a tunnel; on PC 1 it stayed, on PCs 2 and 3 X4 ended it at once (its row names nothing it hangs on, and it
lived one step), so it had another ID there, its pilot was a person for the scripts of PC 1 alone in 3,135, and the numbers parted
in 3,136. That it was player 1's spot that differed is an INFERENCE: his sector was worked out by his own PC, and no row holds the
spot. Now that call has the rider of its own highway for an answer (`tunnel_rider.rs`, in Rust alone), as the other fifteen.
With nobody there the answer is nothing, unless X4's own player is aboard a ship there that is not his own.
The four other calls of 0x9fc6f0 in a scene (0x5eec7e, 0x5eeedf, 0x5ef0a9, 0x5f2233: the tunnel's look at the rider's speed, and
where the scene stands) stay X4's.
Counters, in the row of the pathing pass: `tu_asked`, `tu_other` (another answer than X4's), `tu_else` (and X4's player rode
elsewhere then). The last one unlike between two PCs is what parted that game.

## 2026-12-29: a ship that crosses was put back into the tunnel's scene
With shared sectors a ship that goes from an owned sector into one that is everybody's crosses on every PC in one step. It leaves its
tunnel's scene first, then it is hung into the zone its owner told, then its state goes in (session/own_snap/scene_of.h). On a PC
where it had been in another zone still, that zone was the tunnel with the rider, and X4 hands a ship that comes into such a
tunnel to the scene at once. So it crossed out of the scene there: X4 told no script that it had left the tunnel, and in the next
tunnel the scene's controller stayed in front of its own.
MEASURED in three ring games of three that parted by the script which follows the ships around a player (npc_instantiation:
OnRemoveSmallObject, StopTrackingObject and RemoveNPCs once more on the owner's PC alone):
- loop2-0550h-asks (two players, 1,131): ship 83628 crossed in 1,046 from 83bae to 27f1b. PC 1 `hung=-1 sits=2b0b398`, the scene's
  class; the scripts of PC 2 alone heard that it had left; in 1,100 and in 1,164 PC 1 had the same place and speed for it, in the
  scene's controller, and PC 2 had it on its way. `sown_tn_taken` 2|0, `sown_tn_crossed` 0|1.
- loopb-rehearse4-0547h (two players, 1,274): the same ship crossed in 1,257, the same row.
- one2one-loop3b-d (three players on the owner's two PCs, 783): ship 4ddb6 crossed in that step from 1f115 to a8437, the same row on
  PCs 1 and 3.
That it was X4's hand-over behind the hanging is READING: the counter of ships that left a scene before their crossing stayed 0 there,
and the ship lay in one right behind that. Now it leaves the scene once more before its state goes in. Counter: `sown_tn_again`.
What the script heard in 1,131 and 1,274, 85 and 17 steps later, is not known; the ship was another one on each PC by then.

## 2026-12-29: a tunnel gets no ship while its sector stands
Between the hand-over of a sector and its opening the PCs compare what is in it, and the small traffic makes no ship there (craft,
`gives_none`). A tunnel's filling was not asked, and only the PCs that show the tunnel make its ships. MEASURED (loop3-0562-newborn,
kit 0562, three players): in 94f, handed over in 4,004, PC 2 lacked five ships PCs 1 and 3 had made from 4,018 on, and the sector had one
turn more. Now both calls of 0x5f06b0 (0x5efa70 as the tunnel opens, 0x5f01ed later) go through `tunnel_fills.rs`, which makes none
while the highway's sector stands. X4 fills the tunnel at its next pass behind the opening. Counters: `sown_cf_fills`,
`sown_cf_unfilled`.

## 2026-12-31: a ship X4 had taken out of a tunnel flew on until a record was round
A player on a shared server saw small transporters in the highway and took them for a fault. They are X4's own: its lists put small
civil ships into a local highway around whoever rides it (READING), and since 29 December players 2 to 8 get them, too. What was ours:
X4 takes such a ship away by itself, when it is more than 10,050 m off and going and at the end of some highways (READING, 0x5ef820),
and gives its place to a new one. With shared sectors only the PC that works the sector out has these ships, and still each end went
by a record that every PC does. MEASURED in that player's log (kit 0595): in the sectors their own PC worked out the ends told rose
about one for one with the ships X4 asked for, at five rows 65 to 110 more were told than done, and a record took up to 107 steps.
21 ships without a name for the others were held at a border at the end of a highway, and X4 wrote of small ships that they were stuck
5 to 9 steps behind such an ask. That these were ships X4 had ended already is an INFERENCE, and so is that the player saw the leftovers.

Most of these ends come one step behind the making. READING (0x5f06b0 and 0x5ef820): in the first tenth of a highway X4 has no room
for a ship 10 km behind the rider, puts one that is faster than the rider ahead instead, up to 20 km, and takes it away at its next look,
for it is more than 10,050 m off and going. So it does with player 1 and where every PC works the sector out. That this is why so many
went is an INFERENCE, and so is that such a leftover flew on ahead, out of the rider's sight.

Now the PC that works the sector out notes each ship it makes for a tunnel while no other player is in that sector, and X4 ends a noted
one at once, unless it is out of that highway, a player's, on its way by a record, or told to the others. No other PC has such a ship,
so nobody else has to do it, and no mission script hears of the end, as they run on every PC. Nothing else is changed: X4 makes as many
ships as before, and the rule at the borders stays. perf/sector_owner/tunnel_ends.rs; the ship is found by its place in the scene's
list, behind X4's call in `tunnel_fills.rs`. Counters in `PERF_NEXT`, each PC's own: `sown_te_at_once` above 0 says that it stands,
`sown_te_most` and `sown_te_held_over` say how many still wait and were held; `sown_te_last` names the last ones. Not played yet.
Not covered: a ship X4 lets out at a highway's end flies on with an order that names the sector of player 1 (READING).
