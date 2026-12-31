# Playtest: people in one lockstep session (`x4ls play`)

`x4ls play` runs a lockstep session for people rather than for tests. A desync is logged and the session runs on.
Nothing a client logs ends the session for the others: errors and actions the session does not share go to
`errors.log`, not to a teardown. A client that stops or crashes is dropped, and the others play on.

## A test game

- **Where:** two X4 windows on one PC, side by side. `x4ls` runs every client locally (see "Not yet" for two PCs).
- **World:** the owned snapshot 005, Argon Prime.
  - Player 1 (window 1) flies the snapshot's Argon scout.
  - Player 2 (window 2) flies a second Argon scout, which the session moves near player 1 at tick 20.
  - The scripted fixture fight (6 Argon against 6 Xenon) starts nearby at tick 10.
- **Every window is player 1:** each client shows its own ship with X4's own cockpit, HUD, camera, menus and map.
  - Controls are X4's own, with the default key map of a fresh profile.
  - A control input reaches every client 3 steps later (100 ms). Your own ship answers at once on your screen.
- **Rate:** 30 simulation steps per second, drawn at 60 frames per second.
- **Length:** the pilot window, 40 minutes by default (`--minutes`). Then the controls go back to X4 and each window
  plays on alone.

## Build once

```
python tools/dev/build_native_gate.py --zig <zig 0.15.2> --test --native-image <X4.exe>      # the gate DLL
python tools/build_play_overlay.py --snapshot <snapshot 005 save_009.xml.gz> \
    --gate-dll .local/native-lockstep/build/x4lan_gate_64.dll --out .local/overlays/play-1 [--minutes 40] [--mode coop|factions]
```

- **coop:** both ships belong to `player`: one faction, one wallet.
- **factions:** each player gets their own pool faction and account.

The builder also blocks `Pause`, `Unpause` and `SaveGame` (see "During the game").

## Start

```
python tools/x4ls.py doctor                      # X4 9.00 found, Steam pid registered (else add --steam-fix below)
python tools/x4ls.py play --overlay .local/overlays/play-1 --snapshot <the same save_009.xml.gz>
```

1. Both windows open one after the other, reach the start menu and load the snapshot at an agreed second
   (2 to 3 minutes).
2. The session starts at tick 0. Controls come at tick 40.
3. The console prints progress once a minute: the tick, game minutes and speed against real time, and "in sync" or
   "desync since tick N".

## During the game

**Shared** (every client runs the action at the same step, so the worlds stay the same):

- flying, guns and missiles, hits, death, the spacesuit and respawn
- docking and trading
- orders from the map
- missions and conversations
- station construction
- faction and player settings
- walking on foot
- a ship with an NPC pilot (28 Nov): when player 2 or later takes its seat the pilot leaves it, and when that
  player gets up the pilot goes back to the seat and carries on with the ship's default order, as for player 1 in
  X4. A pilot with a default order that flies (patrol, recon) undocks the ship, so a player who gets out at a dock
  sees the ship leave the pad. The ships the sessions give players have no pilot; a test fixture's saved ship
  that keeps its pilot holds the Wait order.
- your own inventory (11 Nov): every player has one; crafting and dropping items ran with two clients. Built the
  same way but not run in the real game yet: research, terraforming, equipment mods for players 2 and up, the
  inventory your start brings (docs/PLAYERS.md has the table and the runs)
- faction representatives and item traders (21 Nov, `tools/dev/action_tests.py reps` / `itemtrader`): player 2 alone
  docked at the Argon headquarters NLN-075, talked to the representative, its blueprint shop came up on player 2's
  screen and the blueprint went into the shared library (run 20261121-185246, in sync); player 2 bought an item from an
  item trader at MMJ-623 into its own inventory (run 20261121-192700, in sync). The representative has its office and
  its shop only while a player's ship is near its headquarters, as in the stock game; any player's ship counts. The
  face of the person a player talks to shows on that player's monitor only (21 Nov; before, on every player's monitor,
  and it stayed after the conversation: run 20261121-185246 against 20261121-203407).
- station control panels (hacking, 21 Nov): the panel's question and its Yes work for every player walking on a
  station; the hack uses that player's own Security Decryption System. Run 20261121-211253 (`action_tests.py hack
  --players 2 --ai-dock`): player 2 walked off its ship at CZF-533, hacked the watchdog terminal of the Security Office,
  its own decryption systems went 3 -> 2 on both clients, in sync. The test presses the question's Yes; a person aims
  at the terminal within 4 m first, as in the stock game. Open: right after a hack player k's own screen still offers
  that panel (its test reads player 1's memory of hacked panels); a second Yes does nothing.

**Refused:** any other menu action that would change the world on one client only.

- X4 shows an info line ("... refused" or "... is off during a lockstep session") and nothing happens.
- Each refusal is one row in `errors.log`.
- Pausing and loading are refused this way. The options menu and the ship configuration menu then open without
  pausing. Since 11 Nov the Pause key and F9 (quick load) are refused too: in run inv1 the Pause key, which does not
  go through `Pause()`, stopped the pressing client and the session stood still for everyone; in run inv2 the keys
  were refused on both clients and the session ran to its end in sync. Saving (the menu's Save game, F5) was refused
  the same way until 25 Nov; it is now a save for every player ("Saving yourself" below).
- The session saves by itself: every ten minutes each client's game stands still for about three seconds while
  its gate writes the world (`build_play_overlay.py --save-every`, docs/LAUNCHER.md Periodic saves), and once more each
  time a player completes a mission chapter of their story ("Milestones" below). Since 25 Nov any of them can be
  continued with every player kept (`x4ls continue --save`).
- **Saving yourself** (since 25 Nov): Save game in the menu (any slot or a new save) and the quick save key work. They save
  the game for every player at once, a few seconds later: you see "saving the game for every player..." and then
  "game saved (<name>)"; the others see their game stand still for about three seconds. The save waits while player 1
  is on foot. The run folder keeps it as `saves/player/<name>-t<tick>.xml.gz`; go on from it with `x4ls continue --save`.
  Load game stays off during a session (said once); a game is loaded by starting a session from the save.
- Why they are refused: X4's `Pause()` stops the gate on that client at once. In smoke play-sA (8 Nov), client 2
  paused at tick 900 and stopped with reason 3; the relay dropped it after 15 s and client 1 played on. A save
  pauses the same way. In smoke play-sB, with the refusal, the same `Pause()` left the game running and the session
  in sync.

**The Multiplayer session page:** Escape, then "Multiplayer session" (above Settings).

- It shows which player you are, the step and game time, whether you are still in the session, and the relay.
- Leave takes you out cleanly: the others play on at once, and your game pauses with Back to the Multiplayer page
  and Quit X4.
- When the session ends on its own (a check of the mod stopped it, the connection was lost, the session ended for
  everyone), the game pauses and this page opens by itself and says so in plain words, with the same two ways out; the
  technical reason is in the log (docs/MULTIPLAYER-PAGE.md, "When the session ends").
- Live check 8 Nov (smoke play-sF): the page opened and drew in X4, with no Lua errors and the session in sync.

**Other players' ships** are drawn between the last two steps, about 33 ms behind (`render_motion`
'interpolate'). The default 'extrapolate' draws them ahead, and the map then shows their icons flicking back and
forth.

**Bullets and the HUD radar** move with the picture between the steps (`render_shots`, `render_radar`, both on by
default, display only): a bullet is drawn where its last two steps put it at the frame's time, your own shots leave
the guns of your drawn ship, and the radar turns with the heading you see. `RENDER_SHOTS` and `RENDER_RADAR` in the
client log say what ran.

**The radar while you turn (3 Dec, 0.25.1's known bug "radar icons pop and jiggle").** Until 0.25.1 the radar turned to
the heading you see only in the frames where X4's radar camera had been made from the same moment as your ship's
published pose; in the others (35 to 70% of the frames while turning) it stayed at X4's own heading, so in a turn the
whole radar swung between two headings from frame to frame and every icon with it. Now the radar camera is checked
against the ship's pose X4's refill itself used, read from the camera's entries in the ship and in the zone
(`RENDER_RADAR lag=` counts the frames where that pose is not the published one), and every frame turns it to the heading
you see (`native_gate_render_radar='rotate_sim'` is the 0.25.1 behaviour, for an A/B). Live A/B on 3 Dec (two clients at
150 ms, the Xenon battle beside both players, both turning by the stick; verdicts summed over the yaw phases; 0.25.2's
check, which read the heading from X4's entry alone): 0.25.1's model left 74% of the frames at X4's heading, 0.25.2 0%
(both clients, in sync, 7,240 steps each run); on client 2 those frames were most likely the turn by the whole heading
described below, not a fix (its run is not kept, to be checked again live). While the
ship pitches through the vertical about half the frames still keep X4's own entry (its heading is not defined there).

**The flipped radar of players 2 and up (3 Dec, 0.25.2).** In 0.25.2 the radar of players 2 and up could turn by their
ship's whole heading, up to half a turn ("the front is the back", icons squashed), whenever the ship flew level, and for
good on a long level flight such as after an accelerator. On their PCs X4 draws its radar from a holomap that is not
levelled for their ship (X4 levels it for its own player, which is player 1), so X4's own radar picture is right but its
camera is no turn about the vertical of their ship; 0.25.2 took any such turn for a late X4 refill. Now X4's camera must be
the model of the ship's pose the refill itself used (read from the camera's entries in the ship and in the zone), or it is
left alone (`RENDER_RADAR other=`: the frames 0.25.2 turned, and the largest angle), and no frame turns the radar camera
by more than 0.5 rad (`big=`). Players 2 and up therefore see X4's own radar, a few steps behind the drawn heading in a turn,
as in 0.25.1. Until the fixed build, a slight roll or pitch (a few degrees) makes 0.25.2 leave the radar alone.
Live check (`action_tests.py run radar --clients 3`, hotfix, 150 ms, players apart): player 3 level near half a turn from
player 1, in every view, with the radar separate, off and integrated, then level after Mars' accelerator; in sync to tick
7472. Client 3: `other=2368/3.14` (what 0.25.2 would have turned), 318 frames turned by at most 0.11 rad, `big=0`, and in
the pictures the radar's axes match the heading; client 2 never turned. Every client's model verdicts followed player 1's
heading: a hard yaw of player 1 sent the radar model to a miss on all three clients alike (also on client 1:
`other=254/3.13`), so 0.25.2 turned player 1's radar too when it flew level away from its start heading, and the lead
correction now holds mainly while player 1's heading is about 0 (elsewhere X4's own radar, as in 0.25.1).
`HUD_BOXES links=` counts the HUD's
target elements that appear, vanish and come back within 60 frames; `tools/dev/radar_capture.py` measures the radar's
icons from pictures of a test window (appear, vanish, blinks, jitter, reversals).

**The enemy-nearby alert is player 1's (3 Dec).** X4 sounds its "enemy nearby" alert (ui_notification_player_alert_07)
when a hostile enters the view of X4's own player, which is player 1 on every PC; in 0.25.1 players 2 and up heard
player 1's alerts, for hostiles they could not see, wherever they were (live: the alert started on both clients one step
apart). With `native_gate_sound_source` (a default) clients 2..N no longer start that one sound; everything else of the
alert (its cooldown) runs as on player 1's PC, so the game stays the same (`warn=installed/dropped` in the PILOT_INPUTS
present row). X4 makes no alert for players 2 and up themselves yet. `native_gate_sound_watch = {'sound id', ...}`
counts the starts of any sound on a client (`SOUND_WATCH` rows, and `SOUND_WATCH_NEW` for every sound the first time).

**Each player's autopilot notices and mode tint are its own (3 Dec, the 0.25.1 two-PC game: "if player 1 engages
autopilot it breaks it for player 2", "the orange UI effect doesn't appear for player 2 when they engage travel mode").**
The host's log of that game shows no change of player 2's autopilot, travel or speed at any of player 1's autopilot
starts; what player 2 saw was player 1's: at tick 24561 player 1's autopilot failed four ticks after its start (X4's
"Target is invalid. Deactivating autopilot.", line 10002:925), and that notification, which X4's autopilot script
(aiscripts/move.autopilot.xml) shows, appeared on every screen. A notification, help text, menu, sound or picture that
a player's own AI scripts show (its ship computer's autopilot, its ship's crew) now shows on that player's own PC only, as
its missions' already did (`ai_show=` in MISSIONS_PER_PLAYER). And a player 2 and up gets the cockpit tint X4 gives player
1 for its modes: orange while its travel drive is on, cyan for the long-range scan, magenta for the scan mode, on its own
screen only (`UI_MODE_TINT` rows; `gate.mode_tint_look()`); X4's pulse while the travel drive charges is not copied (the
tint is steady from the start). "Travel mode keeps canceling" and "the combat tag of player 1 affects player 2" were one
cause: hits on a player's ship are applied from the probe's Lua (hit claims) in a local phase of the UI thread, so X4's
travel disruption of the hit player's ship ("stop the player's travel") was taken for this client's own key, and client 2
sent it as player 2's. Live run 20261203-144919: player 1 fought two Xenon in the Asteroid Belt while player 2's
autopilot travelled in Argon Prime, and each of player 1's hits (ticks 7263..7272) ended player 2's travel. The claims'
damage now runs as the simulation's on every client (`apply_stock=` in HIT_CLAIMS_STATUS): the hit player's travel ends,
nobody else's. The other way round it was a bump: X4 asks the controller of a ship that touches something what to do
(PlayerController slot 22), and its answer for a hard contact disrupts the travel of the universe player's ship, which
for a player 2's ship outside its scope was player 1's (live run 20261203-162448: player 2's ship bumped its autopilot's
target at 7996 and player 1's travel, in another cluster, ended at 7999); player 2's own travel went on. That question
now runs in the touching player's own scope (`contact=` in PILOT_INPUTS): its own travel ends, as X4 does for player 1.
`tools/dev/action_tests.py run apxtalk` checks four halves, two side by side and two in other clusters:
one player flies on its autopilot in travel while the other engages and stops its own, starts one on a ship that then
leaves the world, travels, scans and fights two Xenon fighters. A holder's travel that ends within 20 km of its own
target is X4's approach (the drive stops about 10 km out) and is noted, not failed.

**The autopilot's bar is each player's own (3 Dec, a three-player game: pressing autopilot seemed to turn on the
other players' autopilots and the other way round, and player 2's ended at once with messages to the others).** No player's
autopilot was toggled by another player: in client 3's log every start and stop was applied to the slot that pressed
it (player 3's autopilot ran from tick 25477 to 26401 on its own two presses, player 2's twice for about 2 and 3
seconds). What crossed was X4's bar "Autopilot Activated (Shift+A)" at the bottom of the screen: X4 shows it from the
autopilot's start and hides it from its stop, and both run on every PC for every player, so player 2's starts showed it
on player 3's screen and player 2's stops took it off player 3's screen while player 3's autopilot flew on, and player
3's start showed it on player 2's screen over no autopilot of player 2's. Each PC now shows and hides the bar for its
own player only (`bar=installed/shown/hidden/kept` in PLAYER_SOUND's `computer=`; `kept` counts the other players' left
out). Player 2's two short autopilots were each ended by a stop from player 2's own PC (a key or button that toggles
the autopilot, Backspace's stop or full reverse); UI_REPLAY_STATUS `act=` now lists the callers of each autopilot start
(`a:51`) and stop (`a:52`) a PC sends, so the next log names the key. `apxtalk` checks the bar on every PC;
`apxtalk --clients 3` has player 3 act (halves A, C) and player 2 act (B, D) while the other two fly their courses.
Live, 3 Dec, three clients at 150 ms, halves C and D (three clusters in D), on X4 9.00 and on the hotfix 634655: 0
failures, in sync at all ~9,400 ticks, no holder's autopilot or activity changed at another player's start or stop;
bars 1/2/2/12 on client 1 (it only held), 1/3/3/10 on clients 2 and 3.

**Another player's autopilot no longer takes your flight input (4 Dec, the same games: another player's autopilot
took control of a player's ship and turned its mouse steering off).** The bar was not all. X4's autopilot start
releases the player's flight control and its stop takes it back, and both also set a switch of the PC's own input (is
the player's flight input on): mouse steering works only while it is on. Each player's start and stop run on every PC,
so another player's start switched your flight input off (your mouse steering dead while you flew by hand) and their
stop switched it on again, under your own autopilot too. In the first game player 3 pressed the mouse steering key
right after each of player 2's starts and stops; in the second player 2 kept holding mouse steering right after player
3's start. Each PC now keeps its switch through another player's start and stop (PLAYER_SOUND `hold=installed/own/
kept/steer input=...`). `apsteer` checks it: three players turn their mouse steering on, one at a time plots a course
and presses Shift+A, holds the autopilot and presses it again while the other two steer by hand, side by side and then
in three clusters; every PC reads its own mouse steering (X4's IsMouseSteeringActive) and its switch. Live (3 clients,
150 ms, side by side and then in three clusters): without the fix the steering players' switch went off in 10 of 10
rounds of another player's autopilot; with it in none, on 9.00 and on the hotfix build, the world in sync (only the
pilot rows of 2 ticks at the run's end differ).

**Shift+A on a course to empty space works again (4 Dec, the user's hand test found that Shift+A did
nothing on a course to empty space).** Player 1 had plotted a course to a place in empty space; X4 put the course on a
temporary zone the simulation had made there, and the other PCs had no name for that zone (it was not in the save and
not made by a player), so each Shift+A was refused before it reached the game (48 times). Such a target is now sent as
its sector and the place in it, which X4's autopilot flies the same way, on every PC alike. A target that still cannot be
sent is refused loudly, with why: `UI_REPLAY_REFUSED_NATIVE tick:AutopilotStart:unmapped:no_portable/id=.../class=zone/
macro=tempzone/sector=...` (also `null`, `no_runtime_id`, `rotated`); `UI_REPLAY_STATUS ... ap_place=placed/rotated/
unnamed last_ap=...` counts the targets sent as a place. `aptargets` checks it: player 1 plots a course to a station, a
ship, a gate, a highway entry, a place off a station (a mission's kind of guidance), open space, a place in its own
temporary zone and an asteroid, player 2 far away to a place in its own temporary zone and open space, and each presses
Shift+A. Live (2 clients, 150 ms, players in two clusters, 9.00): the station, ship, gate, place off a station, open
space and both temporary-zone legs start the autopilot, seen on the other PC too, with no refusal; player 2's open-space
course lay on a temporary zone without a name, it was sent as its place (0 m from the plotted one: X4's
GetPositionalOffset in the sector; GetObjectPositionInSector answers 0 for a zone, which had sent an earlier build's
course 120 km off) and the ship flew towards it; the clients agreed at every tick. Open: the highway entry (Shift+A goes
through, X4's own autopilot start runs on it in the step and no autopilot starts; not yet compared with X4 without the
mod), an asteroid (none was found within 30 km of the test place) and a real mission's guidance.

**On foot** (27 Nov, the showcase's walk on a dock looked stuttery) another player's figure is drawn at that player's
own place, half a metre behind its eye, moving with the picture in every frame (`render_foot` 'follow', on by default,
display only), and while you walk your camera goes on along your walk in the frames between two steps (your HUD and the
walking menus stay on your view). The figure is an X4 person that walks after its player; it now starts a new walk
about once a second instead of every 8 steps (each new walk started its walk animation from the first frame and left it
standing for a step and two steps' way at the next), so its legs keep their stride. Measured with the three forms in
turn (`'cycle'`, both clients, the PC loaded with other sessions), with the midstep frame (`render_midstep`, a default:
about two frames a step, 36 to 41 fps here) the other player's figure stood still in 306 / 309 of the frames between two
steps and its judder was 1.84 / 1.67 without this, 10 / 8 and 0.51 / 0.62 with 'follow'; the walking camera 191 / 280
and 1.18 / 1.21 without, 12 / 7 and 0.40 / 0.46 with (clients 1 / 2; without the midstep, at 1.1 to 1.2 frames a step:
the figure 1.27-1.31 without, 0.50-0.59 with, the camera 0.49-0.62 and 0.33-0.41). What stays: the limbs move once a
step (X4 animates bodies in the step only and, as in the stock game, less often for a body far away: every 1/30 s up to
20 m, down to 10 times a second at 100 m), and the frame rate the PC gives.
`RENDER_FOOT` in the client log says what ran; `native_gate_render_foot_rows = true` writes a row per drawn frame (the
camera, each figure's drawn place and its player's place, its animation, the frame's presentation time), and
`tools/dev/walk_trace.py CLIENT1.log CLIENT2.log [--mode follow]` reads them: frames per step, frames that stood still
while the walk went on, the judder of the camera and the figures, a figure's steps back and how far behind its player
it walks, and how often the script asked the figure for a new walk.

**Jumping on foot** (27 Nov: a player that jumped went up in its own view only; its figure stayed on the floor for
everyone else). X4 9.00's jump (the jump key, input state FP_JUMP) moves only the player's character controller: about
0.55 m up and 20 steps (0.67 s) in the air, with a jump and a landing sound; X4 has no jump, fall or landing animation for
any body (none in its character data, the players' own included). So another player's figure now goes up and down with
that player's own height, in every frame between the steps (`render_foot` 'follow', on by default, display only): while
the player is in the air the figure is drawn as high above its floor as the player is above its own; its legs stay
X4's (standing or walking). Your own view while you walk is drawn on along your walk between the steps; at the step you
land it now goes on along the floor only, not on down (before, the eye went up to 6.5 cm below where X4 puts it for a frame
at each landing, more after a longer fall). Station test `tools/dev/station_walk_test.py run --scenario jump` (two clients meet on a
dock, player 2 jumps four times, then player 1): on each client every jump of the other player was drawn 0.553 m high,
as high as that player rose, starting at the tick the jumper's own camera rose, in 163 and 194 frames of the jumps
(clients 1 / 2), in sync at all 4,428 ticks. `walk_trace.py` lists each jump (`jumps`: steps in the air, the player's
rise, the figure's lift); `RENDER_FOOT ... jump=` counts floors, samples in the air, frames drawn lifted and the highest
lift (mm).

**Walking answers your keys at once** (3 Dec, the live 3-player game over the relay at 133 ms input delay: on foot every
key and every mouse turn showed that late). Your client now draws your walking view where your own inputs take it, not
where the simulation has it yet (`native_gate_foot_predict`, 'present', on by default; `false` turns it off; 'observe'
measures without drawing; players/on_foot/foot_predict.h). The simulation stays lockstep and never sees it: only the camera
your client draws moves ahead, in the step frame and the frames between the steps, and it is put back exactly where it
was before the next step. From your own inputs not yet applied (the stock records your client captured), it replays
X4's walking rules over the simulated view: the mouse look, the turn and look keys, walk, back, strafe, run (a double
tap of forward, the run key, the run toggle), slow walk, crouch, both axes at once. The gains, speeds and how fast the
walk speeds up are learned from your own walk as you go (nothing is drawn ahead until they explain it: the first
seconds of a session's walking show the old view); stairs and ramps follow the floor's slope as you walked it. As your
inputs land the view eases back to the simulation over about 120 ms (a jump of more than 2.5 m or 1.2 rad is taken at
once). A short key turn is learned tick by tick (how far X4 turns after each tick a turn key is held, and after it is
let go). A wall or a push stands the prediction down at once, for 10 steps, without costing readiness: held keys that
gain no speed along them for 3 steps (a wall), or a speed well above anything the keys and the walk ever gave (a lift,
a push); each step's prediction counts towards readiness only 10 steps later, once no such guard came. Never across a transporter, a room change, a placement or a seat: there the view is the simulation's until the
walk has run a few steps again. Not predicted: the crouch's eye going down, a jump's rise, what the crosshair names.
`FOOT_PREDICT` in the client log says what ran (the lag found, the lead in steps, readiness, the learned walk, the
prediction error and the corrections, `lat_disp_ticks` / `lat_sim_ticks`: steps from a movement key to motion on screen
and in the simulation); `native_gate_foot_predict_rows = true` writes a row per walking step. Tested in C with a
synthetic walker of X4's rules (players/on_foot/tests/test_foot_predict.h) and in one live two-client run (3 Dec, X4 9.00, 150 ms,
the players walking at stations in different clusters, action_tests rooms --apart): in sync to the end; a walk key moved
the view 0.2 steps after it was pressed against 8 steps in the simulation, the drawn place 12 mm from where the
simulation later was (mean, 8 steps ahead); open then: key turns not drawn ahead, and 16 jumps of the view (up to
1.2 m) at walls and when backing out of a docked ship. Three live runs of 4 Dec, the same test with the turn tables,
the snap limits and the guards (both X4 builds; the readiness rule came after them): in sync to the end (11,044 to 11,175 ticks each); no jump of the view; player 1's key turns drawn
ahead in 458 of 519 walking steps with the turn keys held, corrections 0.1 mrad on average; the walk's error while
ahead 10 mm on average (95 % within 62 mm, at most 210 mm; 44 / 213 / 632 mm on 3 Dec); a walk key moved the view
0.2 steps after the press against 8 steps in the simulation. It was then walked by hand in a station.

**Your own figure is not in your crosshair** (27 Nov: in the rooms test player 2's click at the transporter opened no
menu: its crosshair had named its own stand-in figure, "Talk" with the figure's panel, standing in front of it after the
guide walk; it happened in some runs and not in others). Your client did not draw your own figure, but X4's pick still met
it. Now your client's pick (what the crosshair names and what a click takes) passes through your own figure as through
nothing, as in single player where the player has no figure at all; every other player still sees yours and can talk to
it. The client log says it at the figure's arming: `FOOT_FIGURE_STATUS` (`figure=...`: the picks that passed it), or
`FOOT_FIGURE_REFUSED ... why=reason@address` when the gate could not install it (then nothing of it is installed, your
figure is drawn and pickable as before, and the station and action tests count it as a stop). Proofs, 28 Nov: the station
test's 'jump' scenario turns each player to its held figure and looks down at it: 'crosshair none' 4 of 4 for players 1
and 2 (the build without it: "Talk" on the own figure); the rooms action test 23 of 23 steps for both players, the
transporter menu opened and travelled, in sync.

**Your shots at other ships** (24 Nov, every player): a bullet that meets a ship is X4's own hit on every client, so a
friendly or neutral ship takes the damage too, and the attack counts as yours the way X4 counts its player's
(`event_player_attacked_object`: the relation loss, the warning, the police), from your ship's guns, turrets and
missiles. Only a hit on another player's ship is still decided by a claim (the player being hit decides).
`HIT_CLAIMS_STATUS native_out=` (your hits on other ships) and `PILOT_FIRE_STATUS attacks=` (`slots=`: the attacks
counted per player, `told=`: those the shared scripts heard) say what ran.

**A ship you keep shooting turns hostile and fires back** (fixed 1 Dec after the 0.24.0 manual test: player 2 at a
Terran Katana in Mars, the ship never turned hostile, never fired back). X4 weighs the player's aimed shot fully in the
relation boost that turns the victim hostile (the victim's attacked-by handler, called by `change_relation_on_attack`),
but only when the gun's controller is X4's player controller; any other shot of a player-owned ship counts as a stray
shot, a hundredth of it. The fire lease puts its own controller on every player's guns (player 1's too), so every
player's fire counted as stray. Now a gun the lease holds for the attacking player's ship counts as that player's aimed
gun, the same answer on every client. `PILOT_FIRE_STATUS attacks=... boosts=` (X4's own yes, then per player) and
`stray=` say how the attacks were weighed; `owner_calls=`/`owner_last=` count every player-owned attack X4 reported for
the bail roll (`owner=`: those of a player's own ship). With own companies (factions mode; the manual test was one) a
player's ship and fleet belong to that player's company, and X4 reports an attack for the bail roll only for the player
faction's attackers: player 2..N never made a crew bail. Now an attacker of a player's own company counts as the
player's (`company=` per player, `fleet=` the company's other ships, which go to their own player as player 1's fleet's
go to player 1). The attack's scripts run with the attacking player's company as the player faction: the reputation
an attack costs (`add_faction_relation faction.player`, which MD fixes to player 1's faction when it loads) and a ship
the player claims with the suit's repair laser (`claim_ship faction.player`) are that company's (`relations=`,
`claims=` per player). Action test `provoke` (`--mode factions --faction argon`, or coop; `--armed` for targets that
fire back): each player shoots a Katana until it turns hostile, until its crew bails, then claims it with the suit.
Live (2 Dec): coop, two clients, both players hostile, bailed and claimed, in sync; three clients, all three targets
hostile and bailed, the same rows on every client; factions, both targets hostile and firing back, player 2's crew
bailed, and (one X4) player 2's claim went to its own company.

**Making a pilot bail, claiming the ship, going aboard** (24 Nov, every player): shoot a ship until its shields are
down and its hull is below 75 %, and every 30 s while you keep hitting it X4 rolls whether its crew bails out (about
one in three for a fighter against a corvette, the same chance as player 1's: the roll counts your own ship as the
attacker). Once the pilot is gone, get out in your suit, hold the crosshair on the claim signal and use the repair
laser: the ship becomes yours. Ask it for docking and fly the suit to its spacesuit dock: you sit down at its
controls (player 1 lands on foot inside and walks to the seat). `PILOT_FIRE_STATUS owner=` (bail rolls heard),
`LEAK_CLAIMED` rows of the test script and `PILOT_DEATH ... enter=` (the last number: ships boarded) say what ran.

**Avoid:**

- (The Pause key is refused since 11 Nov, see above.)

**SETA when everybody presses it** (3 Dec, `session/seta.h`, [SETA.md](SETA.md)): each player presses X4's own SETA
key (J; the map's SETA hotkey and the docked menu work too) and needs X4's SETA device, as in single player. The game
runs at X4's 6x for everybody while every player in the session has SETA on; the chat box and the info line say
`SETA: waiting for Mara, Tobi` until then, `SETA 6x` when it runs. Any player who turns it off, or whom X4 interrupts
(hit, under fire, out of the seat), ends it for everybody at once (`SETA stopped: Mara was hit`); the others stay asking
and only wait for that player to press it again. The step clock stays 30 steps a second; each step advances 0.2 s of
game time instead of 1/30 s. Mixed Windows/Linux sessions have it off. Before 3 Dec SETA was off for everybody (1 Dec;
before that the host's key ran for both players).

**Flight modes are each player's own** (fixed 1 Dec, 0.23.0 report): the travel drive, scan mode and long-range scan
of player 1 tinted player 2's cockpit and HUD and played player 1's mode sounds on player 2's PC (md/modes.xml runs on
every PC for player 1). Now player 1's mode tint and sounds show on player 1's PC only. Each player's own HUD shows its
own modes and autopilot; `tools/dev/action_tests.py run modes` checks it for both players (keys, own HUD reading,
the other client's tint and sounds left out).

### Chat (built 27 Nov)

Type `/` or `\` to open chat, on any keyboard layout: the chat asks Windows which key types the character on
your layout and takes the Shift or AltGr it needs there (German `/` = Shift+7, `\` = AltGr+ß; French `/` = Shift+`:`,
`\` = AltGr+8). **F11** opens it too (the same key on every keyboard; X4 binds it only to a debug action). With the
mouse: **Esc** menu > **Multiplayer session** > **Open chat**. Press **Enter** to send a line or **Esc** to close the box.
(18 Dec: before this, the defaults were the US keys of `/` and `\` by position, so on German, French, Nordic and
other layouts typing `/` or `\` did nothing, and any key needing AltGr was refused. A gate DLL from before 18 Dec
keeps that: the US keys by position.)

Use `/chatkey` to see your chat keys, `/chatkey ] F7` to choose two, or `/chatkey default` to reset them.
You can also set **Chat key** on the Multiplayer page or pass `--chat-key` to `x4ls lobby`.
If your controls already use a chat key, the launcher skips it and chat tells you which key to use instead.

Every player sees each line a moment later with the sender's
name in its player's colour (the players' colours, below); lines fade after 12 seconds and all come back while the
box is open. While the box is open the ship flies on as it was and X4's keys do nothing (typing goes into the box).
`/me waves` writes an action, `/name Vex` changes your name (the profile keeps it; until then you are "Player K"),
`/color blue` changes your colour (below),
`/help` lists the commands. A line has at most 200 characters, and at most 5 lines go out in 10 seconds. The same box says when a
drop-in player joined, a player left or was dropped, and when the session ended for you. The chat works in flight, on
foot, over the map and over Escape's Multiplayer session page (X4 shows at most five frames at once: a menu that needs
all five, such as the map with a question dialog while a tutorial hint box shows, hides the chat until it closes). Every
run folder keeps the session's chat in `chat.log`.
Tests drive it with the UI replay script ops `chat`, `chat_me`, `chat_name`, `chat_open`, `chat_type`, `chat_send`,
`chat_close`, `chat_look` (tools/dev/native_gate_chat.lua); `release_check.py chat` is its live check (`--keys` also
presses the real keys in client 1's window: while it types, the file `X4LS_FOCUS_HOLD` names keeps `--never-focus` from
taking the focus back).

### Every player in its own colour (built 27 Nov)

On your screen every other player's ship is drawn in that player's colour, the same as its name in the chat: player 1
lime, player 2 violet, player 3 rose, player 4 mint, player 5 lavender, player 6 teal, player 7 blue, player 8
raspberry, or the one its player took with `/color` (colours X4 does not use on its HUD, radar or map, see the table). That is its HUD target bracket, its icons, its distance and speed
text and, when obstructed, the darker variant; its icon on the HUD radar and on the map; and its row in the map's
lists and the map's info header. A player on foot has its stand-in figure coloured the same way. The ships a player's
ship commands (its fleet: wingmen, subordinates) take a lighter tint of that player's colour (30 % of the way to white).
Your own ship, and your own fleet, stay as X4 draws the player's own (green). The slot colour wins over the HUD's
faction-colour option; with the map's faction-colour filter on, the map shows faction colours for every ship (players
included), as X4 does.

The players' colours (user, 27 Nov: colours the game does not use; `K.PLAYER_PALETTE` in
`tools/dev/native_gate_ui_replay_core.lua`, the chat takes the same list). X4 9.00 colours its HUD, radar, map and map
lists from 490 colour mappings (`libraries/colors.xml`: relations, factions, missions, guidance, highlights, the holomap,
the target monitor, the chat authors) in eight hue families at many lightnesses: green, yellow, amber, orange, red,
magenta, azure and cyan, besides white and greys. Each player colour sits in a hue X4 leaves empty: its OKLab hue is at
least 14 degrees from every hue of those mappings (the gap below) and it is at least 0.08 (OKLab distance, about 8
just-noticeable steps) from every one of their colours; the eight are 0.117 or more apart from each other.

| Slot | Colour | RGB | Its hue lies | Nearest X4 colour (distance, hue gap) | Fleet tint |
|---|---|---|---|---|---|
| 1 | lime | 190,245,0 | between X4's yellow and green | green_bright 77,255,77 (0.088, 14.7 to yellow_dark) | 210,248,77 |
| 2 | violet | 165,85,235 | between azure and magenta | magenta_dark 179,0,179 (0.124, 20.9) | 192,136,241 |
| 3 | rose | 255,60,135 | between magenta and red | red_bright 255,77,77 (0.087, 15.1) | 255,119,171 |
| 4 | mint | 90,235,170 | between green and cyan | green_very_bright 153,255,153 (0.083, 15.8) | 140,241,196 |
| 5 | lavender | 195,170,255 | between azure and magenta, light | magenta_very_bright 255,153,255 (0.097, 29.2) | 213,196,255 |
| 6 | teal | 0,160,120 | between green and cyan, darker | cyan_dark 0,175,179 (0.087, 22.4 to green) | 77,189,161 |
| 7 | blue | 95,100,255 | between azure and violet | azure 0,149,255 (0.120, 25.5) | 143,147,255 |
| 8 | raspberry | 200,40,110 | between magenta and red, darker | red_dark 179,0,0 (0.125, 18.0) | 217,105,154 |
| - | bronze | 190,110,40 | in X4's orange, duller | orange_dark 179,97,0 (0.040: Split's colour with the map by factions, ore) | 210,154,105 |
| - | steel | 135,135,180 | between azure and magenta, pale | grey_128 (0.078) | 171,171,203 |
| - | sand | 185,185,130 | in X4's yellow, pale | grey_192 (0.082) | 206,206,168 |
| - | orchid | 235,110,215 | in X4's magenta, paler | magenta_bright 255,77,255 (0.088) | 241,154,227 |

**`/color`** (30 Dec): every player, host or guest, takes any of the twelve that nobody has: `/color` alone lists the free
ones, `/color bronze` takes one, `/color reset` gives your place's own back (`/colour` is the same). It changes on every PC at
once: the name in the chat (the lines that stand too), the name tag, the HUD brackets, the radar, the map and its lists, the
figure on foot, the fleet's tint, the sync page and the web map. A colour another player has, by choice or by its place, is
refused with who has it. The choice stays in your profile: a Resync, a restart and a friend who comes leave everybody's
colour as it was, and your next game begins with it if it is free. `native_gate_chat = {colors = false}` turns it off. Rows:
CHAT_COLOR (every ask and what everybody has now, the same on every PC), CHAT_COLOR_TOLD (what a client says at its start).
The last four in the table are nobody's from the start: 0.117 or more from every other player's colour and 0.08 from every
one X4 has for an enemy, a neutral ship, a friend or your own, but not in empty hues.

On dark space every one has a contrast of 4:1 or more against black (lime 16:1, raspberry 4:1; X4's red 5.3:1). On a
bright planet (Mars, about 200,110,60) the light ones stand out by lightness (lime 2.8:1, mint 2.4:1) and the darker
ones by hue only (violet, rose, blue, raspberry 1.1 to 1.4:1; bronze has almost its colour), as X4's own red and azure do there (1.1:1, 1.2:1). Colour-blind vision (protan and deutan simulated): the first five slots stay apart (the closest
pair, lime and mint, 0.124); with six players rose and teal come close for deutan vision, with seven or eight violet and
blue for both. The slots are ordered so that the usual sessions of two to five players get the colours that stay
apart. Under protan or deutan vision lime looks like X4's own green and yellow, and violet, blue and lavender like its
azure, as X4's own relation colours look alike to them.

How (`native_gate_player_colours`, a session default, Windows gate, `players/player_colours.h`; presentation only,
nothing reaches the simulation):
- X4 9.00 picks the HUD bracket colour in `ui/core/lua/targetsystem.lua`, in the HUD's own Anark Lua state, from
  `config.relationColor[status + 1]` with the status from `GetRelationStatus4` (its only caller; 5 = the player's own
  property, green, which every player's ship is in coop). The gate puts 24 more entries into that state's
  `config.relationColor` (statuses 7..30: the 12 colours and their 12 tints, each a copy of X4's own-property entry in
  the code's colour) by running the probe's chunk there itself at the target system's first `getElapsedTime` call
  (the Anark scripts' C function, hooked at its entry; marker `X4LAN_PCOLOUR`), and answers `GetRelationStatus4` with
  6 + code for the objects of this client's set, only while the calling target system has the entries.
- The map's and the radar's icons take their colour in 0xdb6770 (`U::UniverseMapBehavior`, the radar is built on it):
  for the set's objects, an answer that is one of the palette's relation colours becomes the code's colour with X4's
  alpha and glow (the faction-colour answers stay X4's).
- The map's lists and info header: the probe wraps `menu_map`'s `getContainerNameAndColors` and `getObjectColor`.
- The set: every half second each client's probe names every other slot's ship (`gate.pilot_ship`), the ship its player
  is in, its player entity and its stand-in figure (code = its player's colour), and the ships those ships command (`GetSubordinates`,
  code 12 + the colour); this client's own player's objects never. Rows: `PLAYER_COLOURS_ARMED colours=...`,
  `PLAYER_COLOURS_SET slot= objects= codes= ids=`, the status `PLAYER_COLOURS armed= set= sets= checks= injected=
  failed= hud= rel= held= map= kept= why=` (`injected` the target systems that took the entries, `rel` the HUD's new
  answers, `held` answers left X4's while the caller had no entries, `map` the map's and radar's answers). On another
  build the hooks refuse (`PLAYER_COLOURS_REFUSED`) and X4's colours stay.
- Test ops: `slot_face` (MD `SlotFace`, a fixture in every plan: slot K's ship ahead of another's, looking at it),
  `colour_look` (the status and, with the map open, the map's colour of each slot's ship), `map_zoom` (the open map's
  camera at a distance from the own ship). `release_check.py colours --players 2|3` is the live check, with
  screenshots of every window in flight, with a target and on the map.
- Live (27 Nov, gate 457fb0dd, with the first colours, the chat's: green, azure, magenta, ...): `colours --players 3`
  (run 20261127-202335) and `--players 2` (20261127-202655) PASS
  and in sync: on every client the target system took its entries once (`injected=1 failed=0`), the HUD answered
  1,259 to 2,280 relation statuses in the slot colours and the map and radar 2,613 to 5,016 icon colours (`held=0
  kept=0`); each client's set held the other players' ship, entity and figure, never its own. Screenshots: player 2's
  bracket, distance text and radar icon azure on clients 1 and 3, player 3's magenta on clients 1 and 2, player 1's
  green on clients 2 and 3; on the map each client's own ship at the centre as X4 draws it, the others azure, magenta
  and green; the map's list colour of player 2's ship 0,149,255, of player 3's 255,153,255. Not shown in a run yet: a
  figure on foot (its ID is in the set) and a fleet's tint (the cadet start has no subordinates).
- Live with the players' colours (28 Nov, gate a4331acb): `colours --players 3` (run 20261128-021534), `--players 2`
  (20261128-022038) and `chat --players 2` (20261128-022327) PASS and in sync. Every client: the target system's entries
  once (`injected=1 failed=0`), up to 2,520 HUD answers and 5,370 map and radar answers in the players' colours
  (`held=0 kept=0`). Screenshots: on client 1 player 2's bracket, distance text and icons violet and player 3's rose; on
  client 2 player 3 rose and player 1 lime; on client 3 player 1 lime and player 2 violet; on the maps the other players'
  icons violet, rose and lime, each client's own ship as X4 draws it; the map's list colour of player 1's ship 190,245,0,
  of player 2's 165,85,235, of player 3's 255,60,135; in the chat Vex's name lime and Lior's violet.

**Death lines (built 27 Nov, on with the chat).** When a player's ship is destroyed, everyone sees one line in the chat
box, at the same moment, as in Minecraft: "Lior was killed by Xenon M", "Vex was killed by Kessa", "Tobi was killed
by the Tide", "Kessa died". The names are the players' chat names in their slot colours and X4's own names of the killer
ship and its owner (in each player's own language; X4's "XEN M" reads "Xenon M", a ship without that prefix "Nova of
Argon Federation"), of the sector for a hazard, and of the Tide (X4's text). The other
lines: "... crashed into ..." (a collision with a ship or station), "... died in a collision", "... was killed by a hazard
in <sector>" (a region's damage outside the Tide's systems), "... ran out of air", "... was destroyed with their ship"
(self-destruct), "... was killed" (the killer is gone already), and "Kessa's ship was destroyed [by ...]" when the ship
went while its player walked. How it works: the gate's death pass sees the death at the same tick on every client
(`die:k` / `lost:k`), and X4's own KillEvent for that ship gives the kill method and the killer
(`players/slots/pilot_death.h` `pdeath_cause_note`, read only, `gate.pilot_death_cause`); every client builds the line from those
facts in its probe frame at that tick (`native_gate_chat.lua` `M.death_frame`; the cause and the wording are
`native_gate_chat_core.lua` `K.death_cause` / `K.death_line`), so no client sends anything and nothing reaches the
simulation. A kill event that X4 delivers after the pass is waited for up to 10 ticks (then the line says "died"). The
Tide is X4's kill method 6 (area damage) with the sector as X4's killer (a region's damage field names the sector it
lies in: live 27 Nov, Avarice I and IV; or no killer, method 6 or 0) in Avarice I, IV or V (`cluster_500`: the DLC's only
damage field there is the Tide's region `wave_active`, which deals damage only during the wave); the same kill in
another sector is "a hazard in <that sector>" (the base game's radiation field: "in The Void"). One line per death: a
slot stays dead until its respawn, and its spacesuit's end makes no line (slot 1's eject suit killed with X4's player in
it is still the game-over guard's stop 163). A death on foot still ends the session (stop 163,
no line). `native_gate_chat = {deaths = false}` turns the lines off. Rows: `CHAT_EVENT ... kind=died cause=<code>`
(the line, the same on every client) and `CHAT_DEATH` (its facts); `chat.log` keeps the lines. Test fixtures: `hostile`
without a name keeps X4's own ship names, `tide` brings Tides of Avarice's Tide (the celestial body's warning, X4's
60 s transition, then the wave); `release_check.py death` is the live check.
Live (27 Nov, gate 84282651, two clients on the cadet session, `release_check.py death`): run 1 (plan with Windfall I,
4 min): "Vex was killed by XEN M of Xenon" at tick 2,627 and "Lior was killed by the Tide" at 6,588 on both clients,
the same facts on both (X4's kill method 8 and the Xenon's runtime ID; for the Tide method 6 with the sector Avarice I
as X4's killer), in sync, census equal at all 13 captures; in Windfall I the Xenon chased that sector's own ships and
never player 2's. Run 2 (Windfall IV for both, the Tide asked for at the start, "XEN M" read as "Xenon M"): "Lior was
killed by Xenon M" at 2,146, "Vex was killed by Xenon M" at 2,308, "Lior was killed by the Tide" at 4,055, the same
lines and facts on both clients, chat.log with all three; the census of 2,400 differed in the timing domain of three
ShipSmall objects of the battle (the Xenon fighters' nav keys), equal again from 3,000 to the end. The death lines'
only effect on X4 there: one UI query of a lazy update at 2,308, skipped by `native_gate_ui_lazy` 'key' on both clients
(`UI_LAZY lua=0/1/0` on both). The control (28 Nov, the same plan with `native_gate_chat={deaths=false}`: the same
deaths at the same ticks, no line) split at the same census, 2,400, in the same three objects, equal again from 3,000 to
9,000: the split is the plan's battle (player 2's saved ship, dead at 2,146, and two of the second group's Xenon), not
the death lines. Release check satellite with two clients on the same build (28 Nov): PASS 15/15, in sync, census equal
at 7 captures. Screenshots: `.local/release-check/results/death-2p-*` of the branch's tree.

## When something goes wrong

| What happens | In X4 | The session | Where it is logged |
|---|---|---|---|
| The worlds differ (desync) | nothing | runs on | `desyncs.log`: `DESYNC tick=N`, `RESYNC` when equal again |
| A client's clock or step splits | nothing | runs on | `desyncs.log`: `CLOCK_SPLIT` |
| An action the session does not share | an info line | runs on | `errors.log` |
| A probe error or a gate stop on one client | "the session stopped - ..." on that client, which then plays on alone | the stopped gate tells the relay (`LEFT` in `relay.log`), which drops it and the others go on at once; its ship stops answering | `errors.log` (`ERROR`, `STOP reason=N`), `desyncs.log` (`STALL`, `DROP`) |
| A player quits (Quit, Exit to main menu, the window closed), or X4 crashes | - | quits: as above; crashes: the others wait up to 15 s (`--stall-drop`), then the relay drops it and they go on | `errors.log` (`X4 exited`), `clientK/x4lan-crash.txt` after a crash (`EXIT_NOTE` lines there tell what the gate did at the quit; no crash) |
| One client's X4 freezes 2 s or longer | the others wait; after 15 s they go on without it | dropped when it lasts | `desyncs.log` (`STALL`, `DROP`, each with `at=` UTC), `clientK/x4lan-crash.txt` (`STEP_HANG` lines: where, stacks, memory, I/O, CPU) |

Nothing in this table ends the session for the clients that are still in it. In smoke play-sB (8 Nov), client 2's
X4 was killed at tick 2017; the relay reported the stall at 2031 and dropped it 15 s later, and client 1 played on to
the end of the window in sync.

## Start from the main menu (built 9 Nov; run with two X4 on one PC, not yet between two PCs)

Every PC runs the same command with the same overlay (one without open slots) and snapshot; a playtest kit
(`tools/make_playtest_kit.py`) has it as `PLAY.cmd`:

```
python tools/x4ls.py lobby --overlay .local/overlays/play-1 --snapshot <save> [--port 47000] [--bind <address>]
```

X4 opens in its main menu with a **Multiplayer** entry above Settings.

1. One player chooses **Host a game**. The page shows the invite code and the launcher puts it on the clipboard
   (this replaces what the clipboard held). Send it to the others.
2. Each other player copies the code and chooses **Join a game (invite code from the clipboard)**. The page says
   who has joined, or why the host refused (another kit, a wrong code, a full game).
3. When every slot is taken, every game loads the snapshot at the same second, 30 s later. From here on it is the
   session of "Start" and "Two PCs": the same relay, gate and overlay, the same logs in `.local/runs/<time>-lobbyN/`.

- The others reach the host on UDP 47000 (the session) and TCP 47001 (the lobby). `--bind` names the host's
  address the others reach (default: the PC's primary IPv4 address; a VPN address over the internet).
- The session's end closes X4. Cancel on the page takes back a Host or a Join before the start.
- X4 has to be started by this command. A start from Steam has no overlay and no launcher behind it.
- Two windows on one PC: `--bind 127.0.0.1` for the host and `--lane 2` for the other.
- lobby1 (9 Nov): two X4 on one PC, hosted and joined through the page's own requests (`--auto`, no mouse),
  3642 ticks, 0 desyncs, 0 errors. Not run yet: a mouse click on the buttons, three players, two PCs.

## A server everyone joins, and an installer (built 9 Nov)

With a server nobody hosts and there is no invite code: a player installs, starts, and chooses **Multiplayer**,
**Join**. The server needs Python and the kit's files, no X4.

```
python tools/make_playtest_kit.py --overlay .local/overlays/play-1 --snapshot <save> --out <kit>     --server <the server's IPv4 address> --python-embed <python-3.12.x-embed-amd64.zip from python.org>
python tools/deploy_playtest_server.py --kit <kit> --ssh root@<the server>
python tools/make_playtest_msi.py --kit <kit> --out <file.msi>
```

- **The kit** gets `server.json` (the address, the port and a new key) and a `PLAY.cmd` that starts
  `x4ls lobby --server-file server.json`. With `--python-embed` it also holds its own Python, so a player's PC
  needs X4 only. The address and the key are in the kit, not in this repository; keep the kit among the players.
- **The server** (`x4ls serve`, docs/LAUNCHER.md) admits the launchers that prove the key and hold the same kit.
  When as many players have joined as the overlay has slots, it starts the relay for their addresses and tells
  every game the load second. One game at a time: a joiner is told when a game is running. It listens on UDP
  47000 (the session) and TCP 47001 (the lobby and the logs).
  `deploy_playtest_server.py` copies the kit's checkout, overlay and `server.json` over ssh and sets up a systemd
  unit (`x4mp-lobby`) and the two ufw rules. Every new kit has a new key and is deployed again.
- **The logs** of every player go to the server by themselves when their game is over: the launcher's run folder
  (summary.json, errors.log, the game's log; no saves) as `runs/<time>-serve/players/<time>-playerK-<address>.zip`,
  next to the game's relay.log, native-barrier.json and desync-status.json. A launcher that never got into a game
  sends its folder to `runs/uploads/`. KIT.txt tells the players so.
- **The installer** (`make_playtest_msi.py`, Windows with Python 3.12: it uses `msilib`) installs the kit for the
  current user into `%LOCALAPPDATA%\X4 Multiplayer Playtest` with Desktop and Start menu shortcuts to `PLAY.cmd`.
  No administrator rights, a progress bar and no pages; a newer installer replaces an older one. It is not signed,
  so Windows may warn about an unknown publisher. A release kit (`tools/make_release_kit.py`, no session) becomes
  the product "X4 Online" instead (docs/NETPLAY.md, "Release notes").
- The player count is the overlay's (`build_play_overlay.py --players N`): the game starts when N have joined.

### Play in Steam, then Multiplayer (built 9 Nov)

Installed from such an installer, a player starts nothing of ours: **Play in Steam**, and X4's main menu has
**Multiplayer**. Choosing **Join** there closes X4 and brings it back by itself in its multiplayer profile, joined.

- The kit holds `steam-menu/` (the lobby page as a small X4 extension, `x4mp_playtest_menu`) and `helper.pyw`
  (`lockstep/launcher/steamplay.py`). The installer starts the helper without a window and registers it to start
  with Windows (HKCU `...\Run`); the Start menu entry starts it again when it was ended.
- The helper copies the menu extension into X4's own `extensions` folder. No Egosoft file is touched, and nothing of
  the player's profile, saves or settings is read or written. While it is there X4 counts as **modified**, as with
  any extension ("Modified game detected", and X4 marks saves made meanwhile as modified). Removing the installer
  stops the helper and takes the extension out again.
- A Steam-started X4 runs the player's own profile, with X4's protected UI mode on and no log file. A session
  cannot run there. The page reaches the helper through named pipes (`\\.\pipe\x4mp-playtest-state`, `-join`),
  which X4's `loadfile` opens even in protected UI mode: the helper answers every open with the state, and which
  pipe was opened is the request. On Join the helper answers "restart", the page calls `QuitGame`, and the helper
  runs `x4ls lobby --server-file ... --auto join --show`: the disposable profile, the kit's overlay and snapshot.
- Without the helper the page says so and what to start. A session that cannot start is shown in a message box;
  `repo\.local\helper.log` and `helper-lobby.log` in the installed folder have the details.
- The helper shows nothing when it starts. The installer starts it through Explorer and its Start menu entry:
  what Windows Installer starts itself inherits its redirection guard, and an X4 started from there cannot follow
  the folder links of its game view (File I/O Win32 error 448, then "Failed to initialize the start menu").
- vps2 (9 Nov): an X4 with protected UI mode on and the menu extension as its only extension (a disposable profile
  standing in for the player's own) asked the installed helper to join; X4 quit by itself, came back in the
  multiplayer profile joined as player 1, a second X4 joined, and the 2-minute session ran through the server:
  3642 ticks, 0 mismatches, both players' logs stored on the server. The page's Join was chosen by a test switch
  (`lobby.auto`). Not run: a start from Steam itself in a player's own profile (AGENTS.md keeps our tests out of
  it), and a mouse click on the page's buttons.
- **Two PCs, 23 Nov (kit16-2p: this branch's commit eb2a0393, 2 players, both at the start, served by the VPS).**
  The desktop PC: X4 started from the game folder itself with every mod the player has there (kuertee's UI
  extensions replace X4's options menu, the old October lab extension is there too), in a disposable profile
  standing in for the player's own; the Start Menu has Multiplayer above Settings (with protected UI mode on or
  off). Clicks by window messages (`tools/dev/ui_window_input.py`): Multiplayer, then the page's Join. X4 quit by
  itself, the helper started it again in the multiplayer profile, joined. The Windows laptop joined through its
  launcher's page (`x4ls lobby --auto join`). Both loaded at the server's second and played 18,361 ticks together
  over the internet (about 24 ticks a second, the laptop's pace) with 0 mismatches and 0 clock splits, through the
  periodic save at tick 18,000. Nobody flew: the players sat in their cockpits while the universe ran.
- **Why the Multiplayer page did nothing on the desktop PC before (23 Nov):** the entry was there, but no helper
  answered behind it. Windows' Startup apps had the helper's autostart switched off (15 Nov), so the page said
  "The multiplayer helper is not running", and the installed kit (11 Nov) was older than the one the server ran,
  which the server refuses. X4's UI cannot start the helper itself: its `OpenWebBrowser` opens only http(s)
  addresses of a few hosts (egosoft.com and the like), so the helper must run before the player chooses Join.
- **Fixed 23 Nov: Documents in OneDrive.** OneDrive marks the folders of a Documents it backs up read-only, and
  Windows refuses to remove a read-only folder: the launcher stopped at the wipe of its disposable profile
  (PermissionError, WinError 5). `profile.prepare` now makes such entries writable and removes them. A running
  OneDrive also uploads the disposable profiles (a session's log is hundreds of MB): on a PC whose Documents is in
  OneDrive, pause OneDrive while you test.

### Hosting at another start (built 26 Nov; one game hosted at the cadet start from the command line, on one PC)

The Host form of the Multiplayer page has **Start**, under Drop-in slots: the starts your game can give every player
of a hosted game, named as X4's own new-game menu names them. With every DLC: The Untested Explorer (the default, as
before), Terran Cadet, Spear of the Patriarch and The Dedicated Warrior. Every player of the game starts in the chosen
start, in its own ship at its place, with its money and kit. On a story start (Terran Cadet, Spear of the Patriarch)
every player also plays the start's story as their own: player 1 the game's own, every other player their own copy
(with the cadet start also the Terran story after it), its missions in their own list and its speech on their own PC
only. The starts that begin on foot, docked or in a spacesuit are not offered: a hosted game needs every player in a
ship in open space. Other players see the start in the public list's row of the game.

- The first game of a start and a player count makes its session first (about 2 minutes, as for the default start);
  the next game of that start and count finds it. A release ships none since 0.24 (the 2-player Discover game is
  prepared in the background after the first start, NETPLAY.md "Sessions made on the host's PC"); a special build can
  ship them ready-made: `tools/make_release_kit.py ... --prebuild-sessions 2,3,4 --prebuild-starts discover,terran1,split2,fight`.
- From the command line: `python tools/x4ls.py host --players 2 --base-start x4ep1_gamestart_terran1`.
- Where to look: the launcher's log names the table (`host starts: discover, terran1 (story), split2 (story), fight;
  not hostable: ...`) and the start of the game (`netplay: HOST: the start x4ep1_gamestart_terran1 (every player has
  its own story)`); the session's `new-session` lines name each player's copies (`its own copies:
  story=GS_Terran1_P2, yaki=Story_Yaki_P2`). docs/NETPLAY.md "The start of a hosted game" has the rules.
- Live (26 Nov, docs/NETPLAY.md "Live runs"): `x4ls host --base-start x4ep1_gamestart_terran1` and `x4ls join --code`
  on one PC: player 2 in the cadet's own ship beside player 1, its own cadet story begun on both clients, each
  player's story speech on that player's PC only, 15,035 ticks in sync. Each X4 started once, straight into the game.
  The release check's satellite run on that hosted session (`satellite --hosted DIR`) passed: both players flew cadet
  chapter 1 through to its first milestone.

### A game you can join while it runs, with a start of your choice (built 10 Nov; run on one PC)

A kit whose overlay has open slots (`build_play_overlay.py --open`, `x4ls new-session --start K=... --open K,...`)
makes the server's game a drop-in one: nobody waits for a full house.

- **The first player** chooses **Start the game** on the Multiplayer page. They get the slot that is not open
  (slot 1, the session's base start) and load the snapshot as in any game. The server starts the relay with the
  join arguments (`hotjoin.relay_join_args`, slot 1 saves the joins).
- **Everyone after that** sees one row per open start on the page (`hotjoin.open_starts` of the recipe; a taken
  start says so) and picks one. X4 restarts and the helper runs `x4ls join --server-file server.json --slot K`:
  the server admits the PC and names the session, and the rest is the hot join of "Joining a running game" against
  the server's relay. Only the joiner loads; the others have a short pause at the save and at the hand-over.
- **The join files** (`j<T>.x4join`, `j<T>.xml.gz`, about 190 MB) are written by player 1's X4. The server follows
  its relay's log; at the `saved` notice it asks player 1's launcher, which stays connected for this, and the
  launcher uploads the two files. The server checks them against the announced hashes and serves them on TCP
  `port` with `joinfiles.FileService`, where the joiner's `x4ls join` fetches them as it would from a host's PC.
  The upload takes as long as player 1's line needs for 190 MB, and every second of it is 30 ticks the joiner has
  to catch up; the relay gives a joiner 900 s from the save to its first report.
- A late joiner's address is not known when the relay starts: the server writes it into the relay's
  `--allow-file`, which the relay reads again when a datagram comes from an unknown address.
- **Limits of this first form:** player 1 has the fixed base start. Joining needs player 1 in the game (it is the
  only saver; whether a client that joined can save for the next one is not tested), and the page says so when
  player 1 has left. A slot whose ship is in another sector than player 1's still splits the runtime ID counter
  (the hot-join work has the fix in progress): do not hand out a kit with far starts before that.
- The server also listens on TCP `port` for this (`deploy_playtest_server.py` opens it).
- **The page in the launcher's X4 too.** `x4ls lobby --server-file` (PLAY.cmd, and the installer's Start menu entry
  "... (second window)" = `second.pyw`, for a second player on one PC, which Steam does not start) asks the server's
  status and shows the same rows. A pick closes that X4 and runs the join (`--same-pc` when another X4 runs here).
- **Far starts are marked.** The server's status names every open start with its sector; one in another sector than
  player 1's is shown as "far, experimental": it joins and plays, and the server counts desyncs after such a join.
- **When a game ends.** The relay does not end by itself: the server ends a game when the relay reports its last
  step, when a game that has stepped stops for 60 s (everyone left; 240 s while a joiner is brought in), or when
  nothing steps for `--idle-end` (420 s) after the start. Then it takes the next "Start the game".
- **Live, 10 Nov, two X4 on one PC with a local server:**
  - drop2 (capture-005, slot 2 open, `x4ls join --server-file`): save 702, hand-over 3315, catch-up 89.7 s,
    0 digest mismatches, to 5440 in sync.
  - drop3 (the same through the Steam-menu page of an X4 with protected UI mode, its helper and the pipe): save
    697, hand-over 3346, 0 mismatches, to 5440 in sync.
  - drop5 (the eight-start session ns8, the launcher's page in a second window picks slot 2, the start in the
    host's sector): save 679, hand-over 3472 with a pause of about 59 s, catch-up 82.9 s, 0 mismatches, to 5440
    in sync.
  - Not run: a join over a real uplink through a server on another machine, a join at an arbitrary tick, the far
    starts through this path (x4mods-b8's hj8: slot 3 joins and plays, the report differs from 52 ticks after the
    save).
  - Through a server on another machine (11 Nov, the VPS, two X4 on one PC, ns8 slot 2): the saver's upload of the
    207 MB took 19 to 20 s; from the save to the joiner's first step about 125 s. vps3 (save 676) and t1 (save 685)
    joined with digest mismatches from T+1: a bullet hit in the joiner's loading frames and one small ship's
    navigation timer; both were the save tick, not the server, and are fixed (X4-Online 0a41004c). vps4 (save 673,
    build-st26) joined with 0 mismatches, but its pause of 127 s was longer than the 120 s a client waited for the
    relay: player 1's gate stopped with "relay timeout" as the joiner arrived. vps5 (save 667, build-st27: clients
    wait 240 s; `x4ls serve` gives the relay `--join-catchup-limit 120` and a `--join-max-pause` 25 s under the
    clients' wait, at most 170): joined at 7336 after a pause of 118 s with 0 mismatches, then 60 s of play together
    to step 9002, desync false. On one PC the joiner did not gain during its catch-up (27.8 steps a second against
    the session's 30); on two PCs it has not been measured.
  - Open: a join saved at tick 680 parts about 100 ticks later (in work); the far starts.
  - click2 (11 Nov, real mouse input injected into a lobby-form X4, no test switches): the page's button takes one
    click ("Start the game" -> `LOBBY REQUEST JOIN` -> joined -> the overlay's files ran). A main-menu row took two
    clicks, the Multiplayer row and X4's own Settings row alike: the first selects the row, the second opens it.
    X4's "Modified game detected" notice is closed by the page in the launcher's X4 (the disposable profile); in a
    Steam-started X4 it is the player's own game and the notice is left alone.

## Two PCs (built 8 Nov; run on one PC through its LAN address, not yet between two PCs)

On the host PC (it runs the relay and slot 1), with UDP 47000 forwarded to it if the other PC is outside the LAN:

```
python tools/x4ls.py play --overlay .local/overlays/play-1 --snapshot <save>     --remote-slots 2 --bind <this PC's LAN address> --allow-from <the other PC's address> --port 47000     [--public-host <the router's public address>]
```

1. The host prints one `x4ls join ...` line for slot 2.
2. On the other PC, from a checkout of the same commit, with copies of the same overlay folder and snapshot, run
   that line within `--join-wait` seconds (default 240):

   ```
   python tools/x4ls.py join --relay <host>:47000 --token <t> --slot 2 --clients 2 --arm-at <utc>        --overlay <copy of play-1> --snapshot <copy of the save>
   ```

Smoke play-sR (8 Nov): the host relay on this PC's LAN address (port 47000) and the joiner on the same PC (`x4ls join ... --same-pc`, a
test switch) played to the end in sync, with 0 errors and 0 drops. A VPN address (Tailscale, Hamachi, ZeroTier) works as
`--bind` and `--allow-from` too, with no port forwarding. Both PCs load at the agreed UTC second, so their clocks must agree
within a few seconds. With a Linux PC in the session, build the host's overlay and every PC's overlay or bundle with
`--mixed-platform` (Option B's strict float recomputes): without it Windows and Linux part at the first steering
update. A Linux battle bundle (`tools/dev/linux_gate_live.py bundle`) also needs the Windows defaults its gate takes only
when named: `--ik-wrap --ik-step --body1-mass fallback --nav-rng --nav-initial-refresh --attention-rng
--attention-initial-refresh --shape-rng --shape-initial-refresh --shape-refresh view --gravidar --radar-rng
--radar-initial-refresh --steer-roll --avoid-angle --pursuit-speed` (9 Nov: equal to Windows through tick 132; a few ulps apart at tick 133,
floating-point order in the steering behaviours, still being chased). Each PC writes its own
`errors.log`; the host's run folder also holds the relay's logs.

What differs between two Windows PCs, measured on one PC by giving one client the other PC's value (21 Nov):
- **CPU thread count: split, fixed.** X4 makes its pathing batches from the job thread count, logical
  processors - 2 (a 32-thread PC: 10 + 20 batches of about 500 ships, a 24-thread PC 8 + 14), and the
  session's pathing budget gives each batch 100 full updates a pass, so the two PCs updated other ships. Client 2
  with a 24-thread PC's layout split at tick 36 (runtime IDs) and the players' mission results differed.
  `native_gate_worker_layout = 30` (a default, determinism/threads/worker_layout.h) lays every client out as for 30 job
  threads before the world loads, and gives Jolt the same count; the test key
  `native_gate_worker_layout_test = {slot, P, W}` lays one client out as a P-thread PC first.
- **Graphics and detail settings: no split seen.** Client 2 with `lodfactor` and `effectdistance` 1.0 (client 1:
  0.5), lowest quality, shadows and SSAO off and a 1440x900 window against 960 wide stayed in sync through
  3,547 ticks with combat (mission matrix flyto, collect, kill; `X4LS_CLIENT_CONFIG`, test only, sets one client's
  X4 settings).
- **A slower PC: no split seen.** Client 2 held to 4 logical processors (CPU affinity; X4 still makes its 30
  threads) stayed in sync through 3,599 ticks of the same tests.
- **All of it at once, with the fix:** client 2 laid out as a 24-thread PC and then by the fix, with the other
  settings and on 4 processors: the whole mission matrix (12 of 12 for both players) in sync through 14,479 ticks.
- **Time zone and region: nothing to fix.** Local time is read only by XNet's packet logger (0x15828b0), and
  no engine code reaches the C runtime's user-locale lookup (only `setlocale(..., "")` would), so numbers are
  printed and parsed in the "C" locale on every PC.
- **Instruction set: nothing to fix.** The engine's own `__isa_available` branches test for SSE4.2 only (every
  current CPU), the AVX2 test is in the CRT's string routines, approximate `rcpss`/`rsqrtss` are exact by default
  (`native_gate_exact_reciprocal`) and the CRT's FMA3 math goes through the portable library.

## Joining a running game (built 8 Nov; in lockstep through x4ls on one PC, 9 Nov)

A slot can stay empty at the start and be taken later by a player on any PC the relay allows. Only the joiner
loads; the others play on.

1. Build the overlay with the open slots: `python tools/build_play_overlay.py ... --players 3 --open 3`.
2. Host: `python tools/x4ls.py play --clients 3 --overlay <overlay> --snapshot <save> --open 3`. For another PC,
   add `--bind`, `--allow-from` and `--port` as in "Two PCs". The host prints the join line for slot 3.
3. Joiner, at any time during the session, with a copy of the host's overlay folder:

   ```
   python tools/x4ls.py join --relay <host>:<port> --token <t> --slot 3 --overlay <copy of the overlay>
   ```

   Without `--arm-at` this is a hot join. The joiner asks the relay for the slot, and the host's clients save
   the world at the next join tick (a short pause for everyone). The joiner then downloads the join save and
   package from the host (TCP on the relay's port number; checked against the hashes the relay announced),
   builds its overlay from the host's recipe (`play-recipe.json`), and starts X4. It loads at once, catches up
   from the session's rows, and takes over its ship at the handover tick.

The joiner has 900 s from the save to report in (the relay's `--join-joiner-timeout`). The host serves the files
of its own clients only, so slot 1's PC must be one of the savers. With `--open` the relay hands a joiner that does not
gain on the session over after 10 s of catch-up (at most 20 s) and may pause everyone for up to 180 s while it closes the
gap; a joiner that gains catches up with no pause (below).

Status (9 Nov, one PC). The whole join runs: the request, the save at the next join tick, the 176 MB download
(verified), the joiner's overlay and its checks, the load, the resume into the open pilot window, the catch-up,
the handover and the joined player to the end of the window. hj27 (x4mods-28) and hj28 (the plain playtest flow
above): the joiner equal to the session through the catch-up and the handover, then about 2,000 ticks of play after
it with 0 desyncs, 0 errors and 0 drops. On one PC the joiner is no faster than the session, so the handover pauses
everyone for about as long as the joiner took to load (hj28: 75 s); a faster joiner PC pauses less. Since 10 Nov a
joiner replays without the 30-per-second hold. Measured with two X4 on one PC: a simulation step costs about 25 ms
there, so the replay ran at 35 steps a second and the pause was 62 s instead of 70 to 77 s. The hold was not the
limit on that PC; a joiner on its own PC should gain more, which is not measured yet.

### How long a join takes, and who waits (23 Nov)

A join stops the session twice: while the saver writes the join save and package (every client waits for its step),
and at the handover when the joiner is still behind (everyone waits until it reaches the handover tick). In between
the session plays on while the joiner fetches, loads and replays. Measured on one PC (the host's X4 and the joiner's,
other sessions' clients beside them; late joins at T about 6,000, 200 s into a session):

| | before (late boot, fjl2) | now (fjv1, fjv2) |
|---|---|---|
| save stop (everyone) | 9.4 s | 7.9-8.3 s |
| joiner behind at its first step | 2,304 ticks (81 s after the save) | 1,443-1,472 ticks (50-51 s) |
| handover stop (everyone) | 80.3 s | 49.6-52.1 s |
| save to handover | 181 s | 119-122 s |

- **X4 boots before the session saves.** `x4ls join` builds the joiner's overlay with stand-ins (`build_play_overlay.py
  --join-early`) and starts X4 at once; once it waits in its start menu (about 30 s) the relay is asked for the save, and
  the launcher fetches and checks the files, stages them and writes `native/join-ready.lua` (both SHA-256), which the
  waiting probe takes before it loads. The session plays on while X4 boots, so the joiner's gap is the download and the
  load alone (fjm1: 1,568 ticks, 55 s after the save). `--ask-first` asks as X4 starts instead: the joiner is in about
  10 s sooner, but its gap is a few seconds longer (fje5: 1,722 ticks, 60 s). `--late-boot` keeps the old order.
- **The package travels packed.** The host offers `j<T>.x4join.gz` (gzip level 1: 192 MB to about 30 MB in about a
  second) beside the raw package; the joiner takes it when offered and checks the unpacked bytes against the raw SHA-256
  the relay announced, else it fetches the raw file (an older host, a server that stores only raw files).
- **The saver writes the package off the frame.** The package's build, write and hash (about 2 s of the stop for 192 MB)
  run on a worker thread; the SAVED record follows once the file is complete (the relay waits up to 120 s past the lead for it). The
  rest of the stop is X4's own save and the capture of the side tables; `JOIN_SAVER_TIMES` in the saver's log
  breaks it down (`cap_ms`: engine save/tables/identities/gone/fixture/world/build; `write_ms` the worker, `gzip_ms` of it
  the save's compression).
- **The join save's stop, cut down (4 Dec).** In a late discover session on 3 Dec, the join save held every
  client 11.5 s: X4's save 4.1 s, the world side table 6.7 s (about 45 sections, each a pass over the 330,000
  identities, one after the other, and the object walk, 1 s), the portable key 0.3 s. Now the world side table's
  sections run on a pool of worker threads (half the processors, at most 8) while the main thread walks the objects; the
  sections that take X4's own locks (GRAV, ZREF) and the ones that read them stay on the main thread, and every section
  writes its own arrays, sorted by their keys, so the package is the same bytes whichever thread made them
  (`native_gate_join_capture_threads=0` runs them all on the main thread). X4 writes the join save without compression
  (the gate clears its compresssaves byte for that one save) and the worker thread gzips it (`session/join/deflate.h`, the
  project's own encoder, about a tenth of the XML), hashes it and only then builds the package, whose header holds the
  save's SHA-256; the portable key is the worker's too. Two X4 of a discover session on this PC beside other agents'
  X4, joins at T=7336 and 7333: the stop at T 5.0 s (X4's save 3.83 s, the side tables 1.1 s, of it the world 0.92-0.95
  s), then the census of T+1 0.8-1.1 s as a stop of its own; the gzip took 5.0-5.2 s on the worker while the session
  played. The same with `native_gate_join_capture_threads=0` (T=7461): world 6.7 s, stop 11.4 s. Each join save the
  relay has to ask again (`busy`, X4 held path orders at T) costs every client that census, 0.7-1.0 s.
- **A busy saver's gzip (4 Dec).** The second test PC with seven X4 on it (the merge with p2-all, T=7710): the stop at T
  4.47 s (X4's raw save 3.14 s, the side tables 1.25 s), but `gzip_ms` was 95 s. The SAVED record came 1,979 ticks after
  T and the relay had given the join up at T+1,035 (`timeout:no_saved_record`, then a 30 s wait). The relay waits 120 s
  now. The first guess, the helper threads' below-normal priority, was wrong: with them at normal priority (run d4, T=7669,
  stop 3.79 s) `gzip_ms` was 94.7 s again and SAVED came about 90 s after T. The time is the raw file's delete: deleting
  the 359 MB XML X4 had just written took 62 s on that PC, inside `gzip_ms` and before the package. A thread of its own
  deletes the raw file now, at the lowest priority, after the .xml.gz is in place (`raw_del=done/started` in
  `JOIN_SAVER_TIMES`); a raw file that stays is no failure.
- **X4's own save is the floor.** A sampler on the saver (j3: the saving thread suspended about every 2 ms over the
  3.8 s save, its instruction pointer and stack read): 71 % X4's own code with no function over 5 %, about 10 % waiting
  on X4's writer queue (0x12419c0: a full queue waits for the thread that drains it), 5 % X4's critical sections,
  8.5 % the gate (the full-precision number hook and SREF's reference notes). A stop under 2 s needs X4's save itself to be faster; not found. Whether X4
  compressing the save itself costs more than the 3.83 s written raw (4.07 s compressed on another load)
  is not measured on one PC.
- **No pause for a joiner that gains.** The relay measures the joiner's steps over 10 s. One that steps at least 5 % faster
  than the session catches up with no pause at all, past `--join-catchup-limit` too, as long as it arrives within
  `--join-converge-limit` (600 s). One that does not gain is handed over as soon as its rate is known (10 s into the
  catch-up), because every further second of catch-up only lengthens the stop. The handover row says why (`why=gap`
  caught up, `not_gaining`, or `limit`).
- **A joiner that does not gain slows the session down instead (4 Dec).** In the test session both PCs were bound by the
  simulation step (the joiner 29.7 steps a second, the session 29.2), so the joiner never gained and the handover paused
  everyone for the whole gap: 5,042 ticks, 170 s (the files through the master about 77 s, X4's load about 100 s). Now the
  relay holds the session's releases to a pace (`NATIVE_GATE JOIN ... pace steps_per_s= joiner_rate= gap=
  expected_catch_up_s=`) below the joiner's rate, never under `--join-catchup-pace` (0.5) of the tick rate, the fastest
  pace that brings the joiner within the handover gap by `--join-catchup-limit` and in any case within
  `--join-converge-limit`: the session plays on in slow motion while the joiner closes the gap, and the handover comes
  at the gap with no pause (`why=gap ... paced_steps_per_s=`). `--join-catchup-pace 0` turns the pace off.
- **A second look before the pause (28 Dec).** The first steps after a load are a joiner's slowest, and 34 of 50 joins of our
  test games halted everyone for 46 to 108 s on them. For a joiner too slow for a pace in its first 10 s the session now goes at
  the floor of the pace all the same (`second_look steps_per_s=`: half of what it makes, 10 steps a second at the least). Every
  slowed session looks at its joiner every 10 s from 20 s of slowing on: two looks in a row that expect it later than 210 s
  after the first slowed step, or those 210 s themselves, end the slowing, and the pause comes as before. A join is slowed for
  once. The look goes by the joiner's last 10 s or by all it made since the slowing began, whichever is more, so one slow window
  halts nobody. The handover row says `slowed_s=`.
- **Joins at some ticks parted** (relay digest from the handover on; the census motion domain from T+1), in the old order
  as in the new, each time by one medium ship in low attention. Joins from tick 6,183 of the test session: fixed
  (24 Nov: a ship drifting on a linear controller at T took the save's rounded start rotation; the package now carries it,
  fjf1 equal). Joins at T=6140..6147: fixed (25 Nov: X4 held a path order for a ship, queued during step T to run at
  T+1, which the save does not contain; the saver now declines a save while such orders are queued and the relay asks
  again a few ticks later, each try about a second, with no pause: fjn6/fjn7 equal; reports/LOCKSTEP-FAST-JOIN-20261123.txt).
- **Why one PC stopped at the handover.** Both X4 are bound by the simulation step (about 31-35 ms on this PC with
  other clients beside them; drawing is about 1 ms of it, waiting for permits 0.1 ms), so a joiner on the same PC steps no
  faster than the session and the handover stop was its gap over its rate. Since 4 Dec the catch-up pace above turns that
  stop into slower play.

What a joiner sees and hears (10 Nov, after a player's report of a flashing screen and of the host's combat chatter
on the joiner):
- While it replays the time since its save (about as long as its load took) its window shows the host's cockpit,
  moving through the session's past. Its own ship has no pilot seat before the handover, so its own view starts
  there. A proper "joining" screen is not built.
- Spoken lines are silent on a client while it replays, and on a client whose ship is in another sector than the
  host's (`native_gate_speech_local`, a default, Windows). X4 starts comm chatter for the one player it knows, the
  host, and every PC played it. Next to the host a client hears what the host hears. Other sounds of the replay
  (engines, guns near the host) still play. Seen live (hjs4): the joiner silent for the 2,818 steps of its replay and
  the 1,895 steps it then flew in the Terran sector; the host never.
- The flashing: after a join into another sector every other frame was drawn without that sector's background
  (planet, stars). The join set each object's attention level without telling the renderer's two copies. Fixed;
  frame bursts of the joiner's window alternated before and are steady now.

Missions across a join (hj32, 9 Nov night): a mission accepted before the join keeps the session's ID on the joiner
(`native_gate_join_cue_ids`, a join default: the join package's CUEI section gives every saved cue its live ID), and a
player's accept after the handover applies on every PC with equal mission owners; played to tick 5440, 0 desyncs, 0
errors. The package has one more section for it, so the host and the joiner need the same build of the kit. A UI
element made after the load (part animations) takes client-local IDs (`native_gate_runtime_ids_ui_elements`, a session
default; plain2: 1841 ticks of two-client play, 0 desyncs).

A join after a respawn (hjr1, 10 Nov): a player whose ship was destroyed and rebuilt before someone joins no longer
makes that join fail. The joiner takes the rebuilt ship for that slot and was in step for 650 ticks after its join;
then the rebuilt ship was pushed about 29 m once, at tick 1344 on the host and near 1600 on the joiner, and the
session counted desyncs from there. Fixed (10 Nov): the rebuilt ship was built at the start position, inside the
ship it replaced, which is still there when a ship is lost without exploding. X4 lets two bodies lie in each other
for 30 s from the moment a body is made and then pushes them apart; a joiner's bodies are made at its load, so its
push came later. Each rebuilt ship now stands 1 km above the one before, clear of the old one. hjr1 with it (join
save at tick 687): 0 mismatches in the joiner's replay, no desync to the end of the run, 0 errors. Two things
remain: the 30 s itself still counts from the load on a joiner, for any two bodies that lie in each other at a
join; and a join whose save is taken near tick 710 on this test still differs from tick 1011, a separate case in
the join code. Since 10 Nov every client also restarts the collision shape refresh of every body at a join (it did
so for the reference ships only), so those refreshes come at the same ticks on the joiner.

Still open: a join whose save tick falls while a fixture gun is engaging (hj24: T between 668 and 684 in the battle
fixture) can part within a few ticks; a sweep of join ticks is next.
A join is never refused for it: as for a play session's own desyncs, the relay hands over all the same
(`--join-observe`), counts the mismatches (the relay's `joined ... digest_mismatches=N` line) and the session's
desyncs go to `desyncs.log`.

## Choosing the starts (built 8 Nov; run through x4ls on one PC)

`python tools/x4ls.py starts` lists the game's starts from this PC's own game files, read-only and unpacked into
`.local/x4ls/gamedata` (one tree per set of catalogs, `.local/x4ls/gamedata/<key>/`, each unpacked beside its place
and renamed in whole: `src/lockstep/launcher/gamedata.py`; `--gamedata` of the mission tools takes the cache folder or a
tree). For each it says whether it can be the session's start (slot 1, `session-base`) and
whether it can be a player's own start (slots 2..N, `player-start`), with the reasons when not.

```
python tools/x4ls.py new-session --base-start custom_creative --players 3 --mode coop --start 2=x4ep1_gamestart_fight \
    --gate-dll <x4lan_gate_64.dll> --out .local/sessions/fight3 [--open 3]
```

This captures the session save on the capture profile: X4's new game for the base start, the gate fixture and
one hull per player start at its start position. It then registers the save and builds the play overlay. Each
player's start kit (money, reputation, blueprints, research and map) is applied at the setup tick on every
client. It ends by printing the `x4ls play` line.

In coop every player shares the wallet and the reputation. A player start's own reputation is merged into the shared
one, upward only: for each faction the team takes the better of what it has and what the start gives. A team with a
Terran cadet is friendly with the Terrans and keeps the base start's friends; nobody's start makes the team worse off
(11 Nov: before this the start's reputation had to be left out, and a Terran cadet on an Argon base start saw the
Terrans as hostile). `--omit 2=reputation` still leaves it out by name. A start's inventory is the player's own in
both modes: every player has an inventory of their own, and the start's wares are added to it eight ticks into the
session, or twelve ticks after the hand-over for a player who joins later (a `KIT_INVENTORY` row on every client).
`--omit 2=inventory` still leaves it out. Every stock start's inventory holds the spacesuit's repair laser and the
object scanner, so without it players 2 and up have neither. A session built before 11 Nov left the inventory out
by name; `python tools/dev/native_gate_session_start.py kits --session session.json --out session-inv.json` (with
`--libraries` and `--scripts` as for `spec`) makes its kits again from the game data without a new capture: the
save and its hulls stay, only the kits the plan applies at every start change. Run inv4 (11 Nov, two clients):
player 2 had no repair laser at tick 44 and one laser and one scanner after the step at tick 48, on both clients,
in sync to the end. Not run: the same for a player who joins later.

Smoke ns1/ns2 (8 Nov): `--base-start x4ep1_gamestart_discover --players 2 --mode coop --start 2=x4ep1_gamestart_fight
--omit 2=inventory,reputation`. The capture took 2.5 minutes. Both clients then played the 2-minute window in sync
(0 desyncs, 0 errors): slot 1 in the discover start's ship, slot 2 in its own fight hull at that start's position,
with the fight start's money (added to the shared wallet) and blueprints applied at tick 20 on both.

### A headquarters and research per player faction (built 16 Nov; two clients on one PC, no person at the controls)

In coop the players are one faction: they share the one headquarters the first plot gives, and what it researched.
In factions mode each player's faction gets its own:

```
python tools/x4ls.py new-session --base-start x4ep1_gamestart_discover --players 2 --mode factions \
    --start 2=x4ep1_gamestart_discover --omit 2=known --plot 2=hq ...
```

- Since 27 Dec every player with an own faction has this copy by default, from X4's usual beginning (`--omit K=hq` leaves
  it out; docs/NETPLAY.md "The way to a headquarters").
- `--plot K=hq` gives player K an own copy of the stock headquarters plot. The copy is generated on each PC from its
  own game files (the overlay and a kit carry a recipe with hashes, never the game's script); it runs as player K and
  names player K's faction where the stock script names the player faction, so the station it makes is that
  faction's: a second, separate station object, placed by the game's own safe position (about 20 km from the first in
  the test). Refused in coop.
- Research belongs to a faction (`native_gate_research_per_faction`, on by default). A player with an own faction
  starts and cancels research at its own headquarters; when the research module finishes, the research is credited to
  that faction only, and each client's menus see only its own faction's research. In coop every player's missions read
  and add to the one shared list.
- Run hq11 (16 Nov): both headquarters made by the plot's own debug step, player 1 and player 2 each started a
  10-second research by script at their own headquarters. Both finished; player 1's list gained its ware, player 2's
  list holds only player 2's; client 1's menus answer "researched" for player 1's ware only, client 2's for player 2's
  only; 5,891 ticks in sync, 0 errors, and both clients' session saves hold each player's list.
- Two things this needed, which matter in coop too: a research start replayed on every client now starts the queued
  item (the game ends that call with a forced update of the station, which the lockstep's "menus do not update
  stations" rule had swallowed), and a small session script asks every player headquarters for its production every
  two seconds, because the game only advances a station's production when something asks and in lockstep the menus
  never do.
- The stock research menu lists "the player's" headquarters; on the client of a player with an own faction that
  list is answered with its own faction's (run hq12: the menu's own list call, made by script on both clients, gives
  client 2 player 2's headquarters and its research module, client 1 player 1's). Nobody has clicked through the
  menu as player K yet.
- Blueprints go with research (17 Nov): a faction's library is both lists. The game's own research step also gives
  the blueprints a research unlocks, so they have one owner. In factions mode a blueprint player K buys or unlocks
  is player K's faction's alone, and each client's menus show its own faction's blueprints.
- A start's blueprints and research are given in factions mode too (17 Nov; before, `--omit K=blueprints,research`
  was required): they go to player K's faction's own library, ten ticks into the session or fourteen ticks after a
  join. Only a start's map knowledge still has to be left out by name in factions mode (the map is shared).
- The game's notices about a faction's production go to the player whose faction it is (17 Nov): "production
  started", "finished", "cancelled" and "research unlocked" are what the headquarters plot waits for, and the game
  sends them only for player 1's faction. Now player K's own missions and plot hear player K's, and nobody else's.
  (The first form of 16 Nov credited the research to the right list but announced it as player 1's.)
- With `--plot K=hq` the stock headquarters plot is player 1's own: what the other players do no longer also
  advances it (scripts that belong to nobody hear every player, and the stock plot counted as one).
- Run hq13 (17 Nov, two clients, 6,538 ticks in sync, 0 errors): player 2's start gave its faction 18 blueprints and
  3 researches (player 1 keeps its own 26 and 4); both players researched by script at their own headquarters;
  a test mission of each player heard exactly its own player's three notices, on both clients; both clients' saves
  hold each player's own research and blueprints.
- Run hq14 (17 Nov, 6,091 ticks in sync, 0 errors): the same, plus a research player 2 started and cancelled (its
  mission alone heard "cancelled"), and both plots put into their research phase by the stock script's own debug
  step (`native_gate_plot_debug` codes 1101 and 1102): player 2's copy reached the same state as player 1's plot,
  cue for cue, read from the save.
- `x4ls resume` gives players 2..N their start's blueprints and research again, not what they researched in the
  first session (a resumed world keeps only player 1's player object, as before).
- A player who joins a running game gets the same (run hq17, 17 Nov: a hot join 12 s into the session, then 33,139
  ticks in sync, 0 errors): the joiner's start blueprints and research go to its faction's library fourteen ticks
  after it takes over, its own copy of the plot begins, and later its own headquarters, research and notices work
  as for a player who was there from the start. `x4ls join` takes `--display`, `--no-focus`, `--never-focus` and
  `--tile-skip` like `x4ls play` (the joiner's window used to open on the primary monitor with the focus).
- Seen in the join tests and not part of this feature: a join about 100 s into that test world (the join save at
  tick 6050) does not match the session from its first tick on, also in a plain session without a plot, scripted
  steps or the library per faction (runs hq18 to hq20; the joiner of hq20, started late and far behind, crashed
  while catching up); and two joins at ticks 698 and 724, each just after player 1's headquarters had been made,
  came apart about 50 s after the joiner took over, in the world part only (hq15, hq16), where the join at tick
  734 into a world without a headquarters did not (hq17).
- The late join was run again on the integration code without any of this work (17 Nov afternoon, a second
  worktree at the integration head with the integration's gate build, join save at tick 6080): the same result. From the
  joiner's first tick only the world part of the digest differs (sample, pilot, identity, runtime IDs, nav mesh
  and input agree), and at the handover (tick 8844) the runtime IDs differ too and the session reports a
  desync. What differs: the join save holds 1400 temporary zones; at tick 7200 the host's own save holds 1399 and
  the joiner's 1396. Three empty temporary zones, each with a kill check scheduled about two minutes later, are
  in the join save and still in the host's world, and gone from the joiner's after it loaded the save. So the
  likely cause is that X4 drops such zones when a save is loaded and keeps them until their check when it plays
  on; it is not fixed, and whether the two early joins above are the same thing is not known (a station made at
  a safe position gets a temporary zone).
- What it is (17 Nov evening, runs hq29 to hq32): not the load itself. An empty temporary zone is removed at its
  kill check unless a table of zone references holds a count for it or a recent time. That table is in no save: a
  load builds its own from what it loads. Read from a live pair, the session held 1,346 entries with their own
  times and the joiner 622, all stamped with its load; at their checks the session kept two zones the joiner
  removed, and from then on the two worlds made and numbered zones differently. The join package now carries the
  table (section ZREF), and with `native_gate_join_zref=true` a joiner takes the session's. Run hq32 with it: at
  tick 7200 the host's and the joiner's saves hold the same components (only local effect objects differ; before,
  the joiner lacked zones), and the runtime IDs agree through the handover and for about 190 ticks after it,
  where in hq29 the two had numbered new zones differently before tick 7200.
- Not solved by it, so the option is off unless asked for: the runtime IDs still part later (tick 9173 in hq32).
  The two tables were read again after that: 24 of 1,153 common zones differ, most of them by one count more on
  the joiner with the time of its load, so something on the joiner takes those references again in its first
  step after the load, as the session did after its own load at the start. And the world part of the digest
  differs from the joiner's first tick as before: the session's table holds 16 more created rows than the
  joiner's (the saves do not differ in them), which the session reports as a desync at the handover.
- The 16 rows (17 Nov, late evening): objects the session still held at the join tick that the join save does not
  hold (in a battle; the joiner counts as many session records it cannot place, and the session's next capture no
  longer finds them). The joiner's table took a row only for an object it has, so it stayed that many rows short
  for good. Now it takes an absent row for each, as it does for an object that is gone. Run hq37 (join at tick
  6060, 11 such objects): the two tables have the same number of rows from the first capture, and at tick 7200
  three of the four parts of the world digest agree (alive, hull and shield, timing), where all four had
  differed for good.
- Still open after both: the motion part of the world digest differs (so the session still reports a desync at
  the handover), and the runtime IDs part later (tick 7496 in hq37, 9173 in hq32). Which objects move
  differently is the next thing to find; the reading above that the joiner takes zone references again in its
  first step is not confirmed: a counter on the game's eight calls that take a reference showed none of them
  running on either client in 6,000 ticks, so the counts change some other way.
- Object by object (17 Nov night, runs hq38 and hq39, `native_gate_world_pages_window` on both sides): at the
  joiner's first tick every object the session had changed since its last capture, 10,379 of them, reads the
  same on the joiner in every field; the only difference is the zones the join save left out (11, all of them
  temporary zones on their way out). 550 ticks later 149 ships in 95 zones differ in their motion and nothing
  else; at tick 7200 about 6,700 do, and 25 have another parent. The raw navigation rows differ for every ship,
  but only in the buffer indices that are each client's own, and no more for the ships that drifted than for the
  others. So after a late join ships drift apart one by one for a reason the census does not hold; which state
  that is, is not found.
- A joiner with the zone table stopped twice in a walk over a list that held an object already gone (hq38, 470
  ticks after its join, in a script; hq42, 133 ticks after, in the radar's worker), three times it did not
  (hq32, hq37, hq39). The first form wrote the session's count over the joiner's own; it now never lowers a
  count and leaves the joiner's own extra entries alone. hq42 ran with that and stopped all the same, so the
  cause is not shown to be the table, and not ruled out: a reason more to leave the option off.
- A join default since 4 Dec (`native_gate_join_zref` in the join defaults, `tools/dev/native_gate_join_overlays.py`):
  after a late join at T=6003 of a discover game on 3 Dec, the first census split after the join, at 7200,
  was four empty temporary zones that the joiner's load had killed and the session kept: this class. The stops of
  hq38/hq42 were before the radar and the side tables of the 18 Nov and later fixes. With it (4 Dec, j1 and j3, joins
  at T=7336 and 7333 of a discover session whose open slot 2 starts in a fight far from the host): the census at T+1
  equal in all four roots, the digests equal up to 7627. At 7627 the joiner alone makes an asteroid
  (`RUNTIME_IDS_ROW`: the keys 4de06e2c, U::Regions::ResourceObjectField::vfunc21, and 0941217b/38edc60f, the
  asteroid's own two) in a temporary zone of slot 2's sector (cluster_47_sector001) where a Paranid M miner works; the
  session makes the same three at 8359. Not followed further: which field state the joiner's load gives its own.
- The NPC created events of the joiner's load (4 Dec, run d4 on the second test PC, the merge with p2-all, join at
  T=7669): the digest apart from T+1 in the world part only (pilot, identity, input equal), so 7627's asteroid could not
  show. The rows of shared runtime IDs at 7670: the joiner made 30 cue keys of NPC_State_Machines (TRANSITION_move_to,
  STATE_idle, ChangeState, STATE_shiptrader, ...) twice where the session made them once. The boot event hold keeps a
  whole event class when the session had one of it due at T, and the session had one NPCCreatedEvent due (an NPC made in
  step T); every NPC created event comes from the universe's one event source, so the hold re-posted all of the load's
  (one per loaded NPC), and `native_gate_join_bootev_session`'s (source, class) key cannot tell them apart either. The
  saver now writes a second EVQT record per NPC created event that names the event's NPC (flag PAYLOAD, the NPC's key or
  runtime ID), and with `native_gate_join_mute_load_npcs` (a join default) the joiner's repost keeps only the NPC created
  events whose NPC the session had due at T; the others are destroyed unheard (`npc_mute=on:skipped:dropped`). Synthetic
  tests only so far (session/join/tests/test_join.h); the live check is owed.
- The DLCs of an early joiner (5 Dec, run d7 on the second test PC, the rc3 base, join at T=7814): the joiner had 358
  objects the session did not have, all made by its load: cluster_730 (Third Redemption, ego_dlc_mini_01) with 335
  objects, cluster_740 with 13, and ten story NPCs. The session's save was made without ego_dlc_mini_01 and _mini_02 and
  the host's view leaves them out, but an early hot joiner starts X4 before the join save exists (a stand-in file), so
  its view linked every installed DLC and X4 added both while it loaded the join save. The play recipe now records the
  session save's DLCs (dlcs) and the early joiner leaves out the rest. Run d8 (T=7758): no extra objects, 532504 on both.
- The host's window (5 Dec): x4ls join takes the host's measured window from the host's session record (session.json
  through the join file service); a different --window is refused before X4 starts. Without it the admission refused
  the join as session_shape.
- One engine at T+1 (5 Dec, run d9, T=7825): a full census record of T+1 on saver and joiner (x4lan-census-f.txt, the
  first capture a joiner records) named exactly one object of 532525 apart: the engine of a ShipSmall built between
  5400 and 7200, whose movement controller the session's census names and the joiner's does not (flag 8). Every other
  engine agrees. Then the navmesh part from T+28, the runtime IDs from T+2705. The k file beside the full record
  (x4lan-census-k.txt: each moving object's controller vtable, 0 none) is for the next run; the cause is open.
- A steering model's two constructor draws (5 Dec, friendsaves' 3-X4 session p6d): two savers' packages differed in
  STEER only, 55 ships, model +0x33c..+0x343 (azimuth and polar, drawn from the thread's RNG when the model was built at
  each client's load) while the present clients stayed in step. The record carries zeros there and the joiner keeps its
  own draws.
- The weapons' next weapon-mode update times (5 Dec, TURT, section 100): a ship's update calls 0x4ef380 for its weapons,
  which sets +0x360 = now + 1 + a draw once the time has passed; the save keeps no +0x360, so a joiner's weapons fell due
  on other ticks than the session's (friendsaves). The package carries each weapon's +0x360 by portable ID and the
  admission writes it. Synthetic tests only so far.
- The join save's level (5 Dec, savez's native_gate_join_save_level): at level 1 (run d8) X4's join save took 2.81 s and
  48.3 MB against 2.07 s and 33.9 MB for the raw save the writer thread gzips (d5); the raw save is the default.
- Other ends of a late join in these runs, none looked into: in hq45 the joiner stopped itself eight ticks after
  its join with the pathing budget check (stop reason 79), and hq44 ended at the same point; in hq43 it was
  dropped for falling behind when both sides saved every 600 ticks. None of the night's late joins reached a
  clean handover.
- Why ships drifted after a late join (18 Nov morning, runs hq46 to hq61, all with the zone table on): the
  joiner's radar did not see what the session's saw. The chain that found it: the per-tick rows of shared
  runtime IDs named the first split, one AI script more on the joiner 36 to 44 ticks after the join; the script
  RNG rows of both clients showed `event_gravidar_has_scanned` running fight and movement handlers on the joiner
  alone from five ticks after the join (the event and its ship are in the row's key and can be recovered by
  trying keywords and nearby IDs); the radar post rows showed a unit's own place alternating between two poses
  on the joiner; the join watch showed why. A ship that the engine does not republish keeps its last published
  pose, attention and parent in both views, and the radar reads the view of the frame. Three cases, all fixed
  in the join (`native_gate_join_gravp_settled`, a join default):
  - A fighter that had left a busy sector 14 s earlier still published attention 6 and a pose 33 km behind,
    at a real attention of 2. The join put the session's poses back only for objects whose *published*
    attention was low, so the joiner's load wrote the live pose into one view and nothing took it back. The
    restore now also goes by the real attention when the two views agree.
  - A fighter stored inside a carrier whose one view still showed it on the pad: the session's radar sees it on
    every other frame. The joiner's load made both views show the storage when the join tick's parity hit the
    stale view. The session's cached parents are now kept through the load's first two frames, unless the
    ship really changed its parent in that frame.
  - A ship changing its zone in the very tick of the join has a publication in progress that the session
    completes one tick later (a one-shot cache specification of that frame). Those are left to the engine.
  The write of a cached parent was also a plain store of what is a counted reference in X4; the engine later
  gave back a reference the join had never taken. That fits the two joiners that stopped in a walk over a list
  holding an object already gone; it is not proven to be the cause. The store now counts as the engine does.
- Result (hq60, join at tick 6089): shared runtime IDs equal at all 714 ticks checked after the join, where they
  parted after 36 to 44 before; every digest part but the census equal at 715 ticks; of 7,994 radar posts in
  691 ticks none is the session's alone and 5 are the joiner's alone. Those five are one station and one ship
  settling on a dock right at the edge of the station's range, with a stale published attention of 6: the
  session republishes it once more, the joiner does not. A second run (hq61, join at tick 6047): runtime IDs
  equal at 601 ticks, all 9,441 radar posts the same on both clients, script entries different in one tick of
  351 (one capital ship's attack script, which resumes at another place at tick 6231 in every run). The census
  at tick 6600 there, object by object: 44 ships differ in motion and nothing else (149 before the fixes, at
  about the same distance from the join), and they are whole fleets: a battleship with its 19 escorts in one
  zone, a destroyer with seven, a carrier with four, and five single ships. So what is left is in how a fleet
  leader moves, not in the radar (found and fixed the same day: the next bullets but two). Also open: the
  join was not tried with the zone table off.
- Tried and dropped: `native_gate_join_viewf_bits=8` and `native_gate_join_pend` with
  `native_gate_join_specdrop` (removed by cut group 6a) (the diagnostics that keep the joiner's load from republishing at all) each
  parted the runtime IDs two ticks after the join.
- Rig notes for a late join on one PC: a joiner takes its settings from the overlay's `play-recipe.json`, not
  from the host's config; the join watch and a per-object census of the joiner's first capture are slow enough
  to miss the relay's 15 s stall limit at the handover (`x4ls play --stall-drop 0` for such runs), which looks
  like a joiner that died; on a PC running six other clients the joiner catches up slower than the session
  runs and is dropped at the handover.
- What moved the fleets (18 Nov afternoon, hq63 to hq71, zone table on). The motion watch works on a joiner, so
  the 44 ships of the census went on its list with digests: every fleet's leader parted first, in its rotation
  only (target, path and flight parameters equal), in the tick it changed its sector, and every such tick lay
  within 255 ticks of the join. `move.gate` works out a ship's place and rotation behind a gate, waits six to
  eight seconds and warps it there. The two values are script values, and a script's positions and rotations
  are not saved as they are: a rotation is a matrix in memory and yaw, pitch and roll in degrees in the save,
  and of both kinds an attribute closer than 0.0001 to its default is left out. A joiner in that wait warped
  its ship with a yaw 2.4e-7 rad off. Fixed in the join (`native_gate_join_sref`, a join default, package
  section SREF): the saver notes every value its join save's two `<ref>` writers are given, the joiner's two
  readers put the session's bits back in the same order, each checked against what the text gave. Per join
  about 720 rotations, of which about 660 had other bits, and 40 positions of 12,250.
- One more of the kind: a drone on its way out of its ship is moved by a linear acceleration controller, whose
  start rotation the join's exact poses (POSE) did not cover because the census claims no motion for it. One
  XS ship made in the session came out of it 43 ticks after the join a few bits off, the one object of 11,676
  still different at the next census. POSE carries that controller's start transform now (form 3).
- Why late joiners stopped. With the first-chance crash line also outside the image (and the gate's own guarded
  reads kept apart) a joiner's stop 322 ticks after its handover was readable: the salvage search walked a
  region field's list of spawned objects and called through an object whose first word was 0xb. The join fills
  those lists with the session's objects (FOBJ), and it stored bare pointers where the engine's entries are
  counted references that the field's pass gives back when it drops an entry. So an object could go while the
  list still named it, and every dropped entry gave back a reference nobody had taken, on an object others
  still used: stops in other places too (one 560 ticks after a handover at an address outside the image, and
  it fits the two of 17 Nov). The insertion takes the reference as the engine does.
- Result (hq70, join at tick 6032, then hq71 at 6050): the census equal on both clients at 6600 and at every
  capture to 10800, the handover (8568, 8604) without a desync, no stop (alive 3,971 ticks after the handover;
  an earlier joiner without the form 3 fix ran 7,491). A join at 6086 was already whole without form 3: its
  drone had left its ship before the join.
- Open after that: in both runs the runtime IDs part at tick 11016, about 4,980 ticks after the join. The
  session starts an order script the joiner does not: one trader's `trade.find.commander` finds a trade on the
  session only (script RNG rows of 10800 to 11020; before it in that window: other draws of one mining and one
  trade routine, and `event_object_signalled` of one frigate reaching its two escorts at another place in the
  tick). Both clients' periodic saves of tick 7200, compared as bags of lines without the save's own numbering
  (`savebag.py` in the rig notes), differ in content the census does not hash: some ware amounts and trade
  logs, 577 travel factors, pending zone kill checks, about a thousand script lists the session's save holds
  and the joiner's does not. Which of these is the joiner's and which is any two clients' is not known: the
  control (two clients from the start, same saves) is not run yet.
- The split of 11016 was the scrap works. With a common save 67 ticks after the join (`native_gate_save_every`
  chosen so that one falls there) and the saves compared object by object (`savecomp.py`): the five stations'
  processing modules had run two seconds after the joiner's load and not on the session. A processing module
  keeps the time it is due next in memory only; the save holds when it last ran, so a loaded module is due at
  once, and from there the joiner's stations yield their wares at other ticks. Fixed in the join
  (`native_gate_join_pmod`, a join default, package section PMOD): the due time and the state's time of every
  processing module are carried. Run hq74 (join at 6075): 15 modules written, handover at 8584 without a
  desync, every digest part equal to tick 11999.
- Open after that: the census of tick 12000 differs in its health and motion roots (about 5,900 ticks after
  the join). And from the same comparison of saves, different and not carried: six builder ships' build
  resource shortages (the session keeps them from its start, the joiner's are gone within 67 ticks of its
  load), a pending kill check on 310 recyclables that only the joiner holds (an hour after its load), the
  travel factor of 339 ships (the joiner's start again), a travel-disabling influence on other ships (17).
  Shield groups differ in form only (a full group is written without its value on the joiner).
- The build shortages: fixed in the join (`native_gate_join_need`, a join default, package section NEED). A
  shortage is not what a load loses. A container (station, ship, build storage) keeps two maps of what it
  needs of each resource, made the first time something asks, and no save holds them. X4 brings a container up
  to date whenever something asks about it, and in that step it settles the build shortages before it makes
  the maps: with no map every shortage is dropped, and the next question puts it back with the time of that
  moment. A session's containers have their maps; a joiner's have none. Read from both clients with the
  session held (run hq79, `contcmp.py`, `contall.py`): the maps of 920 stations were unset on the joiner.
  The saver records the maps of every container that has them; the joiner lets X4's own routine make its
  maps where the session had them and then takes the session's amounts and the flag that says they are up to
  date. Run hq80 (join at 6032): 2,957 containers, 1,158 made, 1,818 set to the session's values, none with
  other wares; both clients' saves of tick 6120 hold the same 44 shortages (before: 44 and 38).
- Still open, hq80: the census of tick 12000 differs as before. Both clients' saves of tick 10200 (4,168 ticks
  after the join) differ in 560 of 44,423 objects. What is not numbering or form: 13 trade orders of eleven
  miners and traders carry the flags `sellermoneyvirtual|buyermoneyvirtual` on the joiner and not on the
  session (same wares, prices and amounts; other ships' orders at the same stations agree), nine stations'
  reference price counts are one lower on the joiner, and four ships' economy log has an offer time on the
  joiner only. The travel factors agree again by then; the kill checks of 308 recyclables are still the
  joiner's alone.
- The trade orders' flags: fixed in the join (`native_gate_join_acct`, a join default, package section ACCT).
  A container trades on an account. A ship or a build storage X4 makes while it runs takes its faction's
  account; after any load every one that does not own its account is on the default again. X4 makes a deal's
  money virtual when both sides are on one account. So a miner made during the session that sells to a
  station of the save is paid on the session and not on a joiner. Read from both clients at tick 9,000 (run
  hq82): 721 ships and build storages on a faction's account on the session, 173 on the joiner (the ones made
  after its load), each faction's account the same on both. The saver records the account of every container
  that is not on the default; the joiner's takes it. Run hq83 (join at 6065): 560 written, none unknown; in
  both clients' saves of tick 10200 the trade orders and reservations agree.
- Still open, hq83: the census of tick 12000 differs as before, with every join tick tried (6032 to 6087); what
  parts the clients happens at a game time, not a time after the join. Both clients' saves of tick 10200 still
  differ in: nine stations' reference price counts (one lower on the joiner; a count can agree again later),
  the transport drone mode of six large ships (`collectselected` on the session, `trade` on the joiner), a
  dock door close time on three small ships (joiner only), one sector's scrap yield (859,486 and 860,640),
  five ships' economy log offer time, the kill checks of 308 recyclables.
- What parted the clients at tick 12000 was one torpedo, and behind it the order of a ship's parts: fixed in
  the join (`native_gate_join_kids`, a join default, package section KIDS). With the script rows of ticks 11400
  to 12000 the first difference was one pilot's attack script at 11782, two draws apart: on the session a small
  ship fired a torpedo and its target answered with a flare, on the joiner neither. The stock attack script
  walks the ship's weapons and keeps `$firestorpedo` only when the last one is a torpedo launcher. An object
  lists its children in the order they were attached: a ship X4 builds while it runs in the build's order, the
  same ship loaded from a save in the save's order. Read from both clients with the session held (run hq86,
  `childorder.py`): 781 of 33,296 lists of two or more children in another order, all on ships. The saver
  records the order of every list with a parent or a child the session made; the joiner sets its lists to it.
  Run hq87 and hq88 (join at 6065): 786 lists set, none with other children; the script rows of 11400 to 12000
  are the same on both clients and so is the motion part of the census of 12000.
- Still open after that: the health part of the census of tick 12000 differs (not named yet). And once in six
  joins with this build (run hq89) the clients parted 135 ticks after the join: an on-foot character's
  animation started at tick 6176 on the session and 6178 on the joiner, then one more order script on the
  session at 6181. That is the walking characters' open item, not this change.
- The health part of the census of 12000 was one object: the storage module of a medium ship the session had
  built (run hq93, the object rows of ticks 11990 to 12010). Behind it the dock doors: fixed in the join
  (`native_gate_join_door`, a join default, package section DOOR). A container sets its dock doors up when it
  enters a state and takes them down when it leaves it, and a flag says which; the flag is not saved, and X4's
  load sets the doors up for every container. A ship built during the session and out of that state has them
  down on the session and up on a joiner, where they then open at a trade (both clients' saves of tick 12240,
  run hq94: a dock door close time on seven small and medium ships, on the joiner only). The saver records the
  containers whose doors are down; the joiner clears its flag there.
  The first form (the flag alone) did not do it: read from both clients with the session held (run hq97,
  `doorcmp.py`), the seven ships' flag was up on both, and what differed was the doors' map: an entry stands for
  a door that is open or closing, a session's map is mostly empty, and the set-up of a load puts one in for the
  container's own doors. The saver records the containers whose doors are down or whose map is empty; the joiner
  takes its map down there the way X4 does (and the flag where it is down). Run hq99 (join at 6065): 411 maps
  taken down, 1,500 equal, none unreadable; both clients' saves of tick 12240 hold the same 23 dock door times
  (before: 23 and 30).
- The rest of the health part of tick 12000: one shield group. With both clients paused at tick 12,012 and the
  census's health fields compared object by object (`pausejoin.sh`, `healthcmp.py`), the one difference was the
  storage module of medium ship TZN-626: its shield group read changed time 14.857 on the session and 0 on the
  joiner, with no shield in it (value and maximum 0, so the census's canonical form does not apply). A container
  keeps a shield group for each of its parts that has asked for one, and the join's SHGR section carries them;
  it was opt-in and missed this case twice over. The ship was being built in a wharf; X4's class test the
  capture used (container, 0x23) is false for a ship under construction, so none of its groups were in the
  package; and the joiner's load had made no group for the part, so there was nothing to write at the join.
  When the ship was finished (about tick 11,590) the session's part found its old group and the joiner's made a
  new one. Fixed: SHGR is a join default, tells containers by their class table, and keeps a record whose group
  the joiner lacks until the joiner's own engine makes it, then writes the session's values into it if nothing
  has touched it yet (status `shgr=on:written:equal:missing:waiting:late:left:expired`).
- Drone modes (`native_gate_join_dron`, a join default, package section DRON): a ship or station keeps a pending
  drone mode for each of its three kinds and the user's transport mode; the save writes the current modes in
  their places, so after a load nothing is pending. Read at the join (run hq106): 34 containers with a pending or
  user mode on the session, 2 on the joiner; a docked miner then switched its cargo drones to collecting on the
  session only, and seven more large ships later. The joiner now takes the session's pending and user modes.
- Wreck kill checks: every load posts each wreck a check an hour after its own time and the save keeps the ones
  before, so a joiner had 307 extra checks due an hour after it joined. The join's event section (EVQT) now
  rebuilds that event class as it does the update events: the joiner's are removed, the session's posted. A
  resource area keeps its own kill check, which the save holds whole; the join cannot look its event source up,
  so the joiner keeps the one it loaded (a first build removed it, run hq114). A source without a portable ID is
  recorded by its runtime ID, which the joiner's load keeps.
- Result, run hq114 (join at 6070, everything above on): handover at 8839, then no desync to tick 13,447 (the
  relay's desync record empty), every digest part equal from 6600 on, the census of 12000 equal in all 11,240
  objects. Run hq115 (join at 6075, the final build): no desync to 13,422, the census of 12000 equal; both
  clients' saves of tick 12240 differ in 89 objects instead of about 540, none of them in shield groups, drone
  modes, dock doors or kill checks.
- Prices (`native_gate_join_refp`, a join default, package section REFP): a station keeps its reference and override
  prices in hundredths of a credit, and the save writes them in whole credits, so a joiner's were up to a credit
  off (14 entries of mined wares apart in both clients' saves of tick 8160, run hq115). The saver records every
  price with hundredths; the joiner writes it where its own holds what a load of the save gives. Run hq117 (join
  at 6065): 164 prices written, all 1,221 reference entries equal at tick 12240, no desync to 13,429, 73 objects
  apart in the saves. Soak hq116 (the build before, join at 6050): no desync to tick 20,051.
- Field-spawned wrecks (`native_gate_join_spwn`, a join default, package section SPWN): a wreck or piece of debris
  drawn from a region's field remembers the field and the resource area its scrap comes from; when it enters a
  space, its scrap comes off that area. The save keeps only the region, so a loaded one remembers neither, and on
  a joiner nothing came off: wreck SBE-256, at the join in sector NSG-027, entered its space at tick 7197 and took
  1,154 from the scrap field there on the session alone (runs hq117 to hq124; a read-only poller on both
  clients). The saver records each such object's field and area by their places in the region's and the
  sector's lists; the joiner writes them into its loaded copy.
- Collisions (`native_gate_island_order`, a default, every client): a soak joined near tick 6050 stayed in sync to
  22,199, then the census of 22200 parted in one Paranid transport docking at a station. Its four contacts with the
  station's dock area were the same on both clients (bodies, normals, depths, points), yet solved in another order
  at tick 21921, and the ship's pose came out 1.7 cm apart. Jolt sorts each island's contacts by a hash of the bodies'
  IDs, which come from the body manager's free list in creation order: after the join 61 of 71 live bodies had other
  IDs on the joiner. The sort now runs on keys every client computes alike: the bodies' owners (portable ID and which
  physics record), the contact normal and the points. Run hq130 (join at 6074): no desync to tick 22,933, the
  transport equal throughout; six sorts on each client, no unkeyed body, no tie.
- Door maps that are not empty (package section DKEY, with `native_gate_join_door`): a container's map of open or closing
  doors gets an entry for the container itself at every load. DOOR takes the joiner's map down where the session's is
  empty, but left it where the session had an open door: Paranid frigate MVX-838, built eight seconds before the join,
  held one entry (a bay) on the session and that and its own on the joiner, and both clients' saves of tick 24000 held
  a door close time on the joiner only (run hq131). The saver now lists the keys of every map that is not empty, and the
  joiner removes the entries the session's map lacks through the game's own removal of a door entry.
- Deferred events at the join tick (package section DEFR, `native_gate_join_defr`, a join default): work that runs off
  the main thread, such as the transport drones' flights, posts its events onto a list the next tick hands to the event
  queues. The mass-traffic pass ends at the tick boundary, so the drones that land in the last pass before the join have
  their events on that list when the package is captured, and neither the save nor the event queue capture holds them. A
  join at 6058 caught the six flights of Paranid miner DIH-881's ice sale to DPR-229 landing there: the session finished
  the trade one tick later and undocked, while on the joiner the flights were gone, the trade started over and the
  runtime IDs parted at 6225 (runs hq136, hq152). The saver now records those posts (cargo arrivals by the trade's seller,
  buyer and partner, since a load renumbers trades; drones returning home), and the joiner posts them again at its
  admission. Run hq153 (join at 6058): no runtime ID split to tick 6713; both clients' saves of tick 6062 hold the trade
  complete (hq155; without DEFR, hq156, the joiner's still had 2709 of 3709 to move).
- Travel drive ramps (ENGR, a join default): an engine's travel factor ramps toward its target over the time since its
  last engine refresh, and a load restamps that time, so the first refresh after the join ramped the session's ships
  over seconds and the joiner's over two ticks (26 ships in travel at a join at 6058; BJL-112 at 3.37 on the session
  and 8.73 on the joiner four ticks later). ENGR, which carries the boost ramp for the same reason, now carries the
  travel ramp's time and factor too (run hq160: the engines equal). The first world capture after that join still
  differs by twelve dead temp zones the session has not deleted yet; from the next capture (6600) on the world parts
  are equal.
- A join at tick 6046 used to part the clients at 6182 every time (runs hq89, hq111). With DEFR and the travel ramps
  it no longer does (run hq163: runtime IDs equal to 6758, world parts equal from the 6600 capture), and neither do
  joins at 6040, 6049, 6052, 6055, 6061, 6064, 6067, 6070, 6076 and 6082 (runs hqs6040 to hqs6082, each to about 6800).
- People's running animations (package section BCLK, `native_gate_join_bclk`, a join default): the gate's body clock
  (`native_gate_body_clock`) ends a person's animation by the simulation time, from a note it makes when the
  animation is played. A joiner's load plays every person's current animation anew (the save keeps only its name)
  and the joiner had no notes, so those animations ended by its load time: at a join at 6046 two seated pilots played
  their next animation at 6111 and 6176 on the session and both at 6178 on the joiner, and stayed out of step. No
  digest part holds animations, but what follows from an animation's end (the people's scripts) can. The saver now
  sends the body clock's notes and the joiner takes them at its admission. Run hq165 (join at 6046): every
  animation play from 6111 to 6800 is the same on both clients (tick, motion, start offset), 21 notes taken.
- Still open: ships' economy log offer times and mission cue numbers still differ in the saves.
- Rig notes: a test overlay holds its own copy of the probe scripts, so a new config key needs them replaced
  there (and the manifest's lines), or the saver never arms it while the joiner does; the motion watch's
  `slotx` group hashes a vector's unused fourth lane and a padding byte, which hold leftovers on the session
  and 0 on a joiner (one ship of 44 differed in it from the join on and in nothing else).
- A joiner started on the same PC beside freshly started clients of other sessions twice stayed at 90 MB without
  a log (hq20, the first control run). `x4ls join --same-pc` now frees X4's instance lock in the other launcher
  clients before it starts its client, as `x4ls play` does; in the second control run it freed one and the joiner
  started.
- A player can begin with a headquarters, as the stock starts that come with one (17 Nov):
  `--plot K=hq_ready` gives player K the copy of the plot begun the way the game's own custom starts with the
  headquarters story done begin it: the copy's first step makes player K's faction's headquarters at a safe
  position in Grand Exchange, with the mentor in it and research unlocked, and the signal leak never begins.
  `--plot 1=hq_ready` does it for player 1, whose plot is the stock script: 90 ticks into the session the script's
  own cues make the station with the mentor and open research, and its signal-leak phase is cancelled (the script
  handles that itself). That form is allowed in coop: the session begins with the one headquarters the players
  share. Once per game (a resumed session and a joiner do not repeat it), and a faction that has a headquarters
  keeps it. The stock starts that come with a headquarters (their player begins on foot inside it) are still not
  selectable as a player's start; any other start can be combined with this.
- Run hq22 (17 Nov, coop, two clients, 4,415 ticks in sync, 0 errors): the session began with the shared
  headquarters; player 1 and then player 2 started a research at it by script; both went onto the one shared list
  (4, 5, then 6 wares on both clients) and both clients' menus see both.
- Run hq23 (17 Nov, factions mode, `--plot 1=hq_ready --plot 2=hq_ready`, 5,637 ticks): two headquarters from the
  start, player 2's faction's and player 1's, about 17 km apart, the same in both clients' saves; each player
  researched at its own, each list holds only its own, each test mission heard only its own notices; read from
  the save, player 1's plot has its signal-leak phase cancelled and research open, player 2's copy never began
  the signal leak and has research open. One thing to watch: the clients' digests differed for 36 ticks (1870 to
  1905) and then agreed again by themselves; the repeat run hq24 with the digest parts logged did not show it
  (7,679 ticks without a mismatch), nor did hq25 to hq27, so its cause is not known.
- A faction's library notices stay with that faction (17 Nov). The scripts that belong to nobody hear every
  player, and they took player K's "research unlocked", "production started, finished, cancelled" and
  "blueprint added" as the one player faction's: the stock research stories, the diplomacy script, the
  notifications and the tutorials would have acted on player 1's headquarters and list. Those five notices of a
  player with an own faction now go to that player's own missions and plot only (run hq25: six kept on both
  clients, each player's test mission still heard its own). Coop is unchanged.
- With `--plot K=...` the stock plot is player 1's own in every respect (17 Nov; before, it only no longer heard
  the others): its missions are in player 1's mission list only, and what it shows and says goes to player 1's
  client. Run hq26 had shown player 1's research mission in player 2's list too; in hq27 it is in player 1's only.
- Player 2's own plot by script, as far as a script can take it (run hq27, 17 Nov, 16,167 ticks in sync, 0
  errors): the copy was put into its claiming phase by the stock script's own shortcut. The mission is in player
  2's list only; the mentor's lines end for player 2's plot; player 2's ship, put at the three spots near the
  station by a test step, passed all three checks; the station changed to player 2's faction by the plot's own
  step (it already was that faction's in this test, because the shortcut makes it so); the plot went on to its
  "build a dock" tutorial and gave the wares for it. Read from the save, cue for cue. From there a person is
  needed: the dock is built in the station menu, then the plot wants a landing and the lift.
- What the game does outside the menus with "the player's" blueprints (read from the code, not run): the
  question "what can this shipyard, wharf or equipment dock build for faction F" uses the player's blueprints
  only when F is X4's own player faction. For player K's faction it answers as for an NPC faction: the wares of
  the customer's faction, by licence. The menus are right at player K's own yard, because they ask inside player
  K's faction view, and wrong at another player's (row 334). Changed on 30 December: a yard of a player's company
  builds what that company has the blueprints for, whoever asks (`docs/native/history/company_accounts.md`).
- Also seen: "Acquire a manager", the upkeep mission for a station without one, stood in both players' lists
  when each had a headquarters. Whether that is one mission shown to both or one per station was not looked at.
- Open: the plot played by a person as player K from the signal leak on (the leak, the anomaly, the dock built in
  the menu, the landing); the Terran headquarters story (it hands over the one station the galaxy has for it, so a
  copy for a second player needs its own station and its own copy of the main plot; not built); other stock
  stories keep reading player 1's plot (they are player 1's or the group's); `x4ls resume` still gives players
  2..N their start's library again.

### Several players on one start, and the story after a start's story (built 24 Nov; offline tests only, not run in the game yet)

The stock scripts keep one state per story, so a start's story script can be one player's only. Until 24 Nov a second
player on a start with `--story` was refused ("another player has the story"), and a session whose base start was that
start could give its story to player 1 only. Now each further player on that start plays the story as their own copy of
the script, for any players 2 to 8:

- Player 1 plays the base start's story with the stock scripts, as before. A player 2..N whose start is another start
  claims that start's stock script, as before, when they are the first player on it. Any player 2..N whose start is
  the base start or an earlier player's start gets a copy named after them, e.g. `GS_Terran1_P3`. Every PC makes the
  copy from its own installed game when it composes its client. The overlay and a kit carry only the recipe
  (`md-copies.json`: file, player, hashes), never Egosoft's text. These are the same rules as for the headquarters plot
  copies above.
- A copy is the stock script with these changes. It gets its own name, and its references to itself follow the name.
  Its root cue waits for its own signal (begun inside that player's scope 60 ticks into the session, or 30 ticks after a
  join) instead of the start's setup cue. It has no `module=` test, so it runs in a session of any base start. The
  start's other root cues that carry `module=` are left out: in the cadet script that is a fix for relations in old
  saves at every load, which the stock script runs once for the game when the base start is the cadet start. The other
  root cues wait until the copy has begun. Debug force names are removed. In factions mode the copy names the player's
  own faction where the script names the player faction. `player.module` is written as the player's start, so every
  test of "the game's start" in the copy is answered for that player.
- What a copy does not run: the gamestart's setup cues in `md.Setup_Gamestarts`. For the cadet start these are the
  Terran headquarters' protection in cluster 114 and the flag that tells the headquarters plot it is a Terran game.
  They belong to the game and run once for the base start. In a session whose base start is not the cadet start they
  never run. They are among the start's `world_omitted` parts.
- **The Terran story after the cadet story** (`Story_Yaki`, the Solborn militia and the Yaki, with the cadet's
  wingmate). In the 24 Nov playtest player 2 finished the cadet story, but this story never offered its first mission.
  Its stock script asks whether the game's start is the cadet start, and that is the session base start, player 1's.
  It then waits for player 1 in a Terran sector, and it listens for the stock cadet script's last step. Now a player who
  takes the cadet start with `--story K` also gets `Story_Yaki_P<K>`, by default. In that case the cadet story is
  always the player's own copy, even for the first player on the start, so that the two copies can name each other:
  `GS_Terran1_P<K>` takes the actors and the wingmate from `Story_Yaki_P<K>`, and `Story_Yaki_P<K>` waits for
  `GS_Terran1_P<K>`'s last step. The copy then offers its first mission when player K enters a Terran sector with
  enough Terran reputation, or ten minutes after the story is activated if player K is already in one.
  `--omit K=yaki` leaves it out. That player then has the story alone, and the first such player claims the stock
  cadet script.
- The stock scripts of every copy in the session (`GS_Terran1`, `Story_Yaki`) are player 1's alone (the overlay's
  `native_gate_plot_first`). Their missions appear in player 1's list only, what they show and say plays on client 1,
  and what players 2..N do no longer advances them. A stock script that a player 2..N claims stays that player's. In a
  session on the cadet start, client 2 therefore no longer hears player 1's wingmate once player 2 has a copy.
- Diagnostic without playing the cadet story through: `--set "native_gate_plot_debug={{900,202}}"` signals the
  activation step of player 2's `Story_Yaki_P2` at tick 900, the step that the cadet story's end signals. The code is
  the player's slot + 100 × the copy's place in that player's list: the story is 1, `Story_Yaki` is 2. For player 3 the
  code is 203. Code 101 is the stock script's, player 1's (201 with a headquarters copy in the session). The offer
  then comes at player K's next Terran sector. The same code plus 1000 (1202, 1203; 1101 for player 1's stock
  script) runs the story's own wingmate setup: the wingmate is made or brought to that player's ship and protects it.
- **The Terran story's offer for players 2..N in a factions game** (fixed 1 Dec on contrib/ferrite-p2-story-next;
  rk24 manual test: player 2 finished the cadet mission, M2 kept, and no next mission came). What stock X4 does for
  player 1: the cadet mission's clean-up activates `Story_Yaki`; `Offer_Management` checks once whether the player
  is in a Terran sector with the Terran dock relation and the sector's Terran access licence (Mars needs
  `outercore_access`) and then makes the offer ten minutes later; otherwise the offer comes when the player enters
  such a sector. The offer is in the map's MISSION OFFERS tab, then the wingmate speaks and the help says "A new
  story mission is now available". In factions mode `Story_Yaki_P<K>` reads player K's faction `x4lan_player<K>`,
  and that faction had none of its start's Terran licences (the identity step `reputation` set the relations only):
  the check failed at once (`Mission_Offer_Terran_Cadet_Shortcut` cancelled) and Mars, the Asteroid Belt, Earth and
  the Moon never counted. The step now gives the slot's faction the free licences its standing holds (price 0,
  `canholdlicence`), as the stock start's player faction has them; its row says `licences=N`. In coop the players
  share the player faction, which had them already. Scenario for when X4 may run (no person needed; slot 3 as well):

  ```
  python tools/x4ls.py new-session --base-start x4ep1_gamestart_terran1 --players 3 --mode factions --story 2,3 \
      --gate-dll <dll> --out .local/sessions/yaki-offer
  python tools/build_play_overlay.py --snapshot .local/sessions/yaki-offer/session-save.xml.gz --gate-dll <dll> \
      --out .local/sessions/yaki-offer-run --players 3 --mode factions --minutes 13 --save-every 11 \
      --session .local/sessions/yaki-offer/session.json --set "native_gate_plot_debug={{900,202},{900,203}}"
  python tools/x4ls.py play --clients 3 --overlay .local/sessions/yaki-offer-run --snapshot .local/sessions/yaki-offer/session-save.xml.gz
  python tools/dev/story_offer_check.py .local/runs/<time>/saves/c1-t19800.xml.gz --want 2=offered --want 3=offered
  ```

  Codes 202 and 203 activate players 2's and 3's copies at tick 900, as the cadet mission's end does, while they sit in
  Mars; the offer is due ten minutes later (tick ~18,950). Rows: `PLAYER_IDENTITY_APPLIED ... step=reputation
  slot=2 faction=x4lan_player2 other=terran ... licences=N` with N > 0 (and slot 3); a save before tick 18,900 shows
  `pending`, the minute-11 save `offered`, and client K's MISSION OFFERS tab lists the offer for player K alone.
  `--solo 2` (one X4) checks player 2 the same way. The full path: `continue --milestone` of a
  `terran_cadet-M1-slot2` save, player 2 plays the distress call (M2), the check 10 minutes after M2. Before the fix
  the check reads `slot 2: stalled terran_licences=-` (rk24's run, minute 10). A game made before the fix: player 2
  gets the offer by flying into a Terran sector that needs no licence (not Mars, the Asteroid Belt, Earth, the Moon
  or Cluster_106_Sector001), as long as its faction lacks them.
- **The cadet's wingmate for players 2..N** (fixed 24 Nov, `tools/dev/native_gate_player_escort.xml`). The
  wingmate protects its player's ship with X4's ProtectShip order (`aiscripts/order.fight.protect.ship.xml`), and
  the copy gives it the right ship (player K's). But the order reads the protected ship's pilot: with a pilot the
  wingmate flies in formation behind the ship, keeps an escort group on the pilot and joins in when "the player's
  ship" attacks something. A stock player's ship holds its player in its pilot post all the time; a player 2..N's
  ship holds its player only inside that player's scope, and the wingmate's script runs outside every scope. So
  player 2's wingmate had a ship without a pilot: it flew loosely after it, never answered player 2's shots,
  attacked every armed enemy it saw (X4's rule for a ship without a pilot) and logged "Property lookup failed:
  $leaderpilot" at sector changes (rk8, on both clients). Now the session's player groups also keep, on every
  player's entity, which player controls which object (`$X4LAN_Pilots`), and the patch takes that player as the
  ship's pilot and that ship as "the player's ship" where the stock order has none. Player 1's ship has its own
  pilot, so its wingmate does what it did; without the gate the table is never set. X4 colours a target green only
  when the player's faction owns it (`GetRelationStatus4`, "own property"), and the cadet's wingmate is the Terran
  faction's ship (player 1's wingmate in the rk7 and rk8 saves: `owner="terran"`), so X4 draws it blue
  ("Friendly") for every player. Player 1's own ship is green on player 2's screen because in coop it belongs to the
  shared player faction.
  Test ops (in a slot's plan, `native_gate_ui_replay_script`): `escort_look` (canonical, MD `EscortLook`) logs
  `ESCORT_LOOK slot= ship= pilot= pilots= guards= guard=<id>/<owner>/<order>/<wingman|loose>/<leader>/<distance>/<target>`
  for every slot's ship; `escort_target` puts a Xenon scout without a pilot 500 m ahead of this player's ship as
  this player's target (`ESCORT_TARGET`); `escort_colour` (this client's HUD) logs X4's relation status of each slot's
  ship and its protectors (5 own property = green, 4 allied, 3 friendly, 2 neutral = blue), the flags the map's lists
  colour by (`own=`, `mission=`, `enemy=`, `hostile=`) and the HUD's faction-colour option (`factioncolour=`);
  `escort_front` (canonical, MD `EscortFront`) puts a slot's protectors 150 m ahead of its ship, so its player's camera
  shows them; `escort_select` makes this player's first protector the target (target box, target monitor);
  `escort_map` (the open map, read only) logs the colour the map's lists and info header give that protector, after
  closing the question the map may open with.
  Live (24 Nov, one X4: `x4ls play --solo 2` on the rk8 session, both players on the cadet start, plot debug 1202 and
  1101 at tick 900): outside every scope player 2's ship had `pilot=null` and the table named player 2
  (`pilots=0x1639b0`); after the setup both wingmates protected their own player's ship as formation wingmen
  (`guard=.../terran/ProtectShip/wingman/leader=ship/...`); player 2 flew off and its wingmate stayed 220 to 650 m
  away in formation; a Xenon scout put ahead of player 2 and shot by player 2's guns (`aim_fire`) made player 2's
  wingmate attack it (`guard=.../Attack/loose/leader=null/343.495/RER-226`) and then go back to the formation; on
  player 2's HUD both wingmates were status 3 (Friendly, blue: `guard:...=3/terran`), both players' ships 5. No X4
  script error.
  Player 1's own view, X4's own player with the stock scripts (24 Nov, `x4ls play --solo 1`, the same session): the
  stock wingmate "Velvet Thunder" put 150 m ahead (`escort_front`) and made the target (`escort_select`) has an azure
  target box, azure icons and azure distance and speed text on the HUD (RGB about 64,176,240), and an azure name in
  the target monitor; `escort_colour` gives `guard:252391=3/terran/own=false/mission=false/enemy=false/hostile=false`
  with `factioncolour=-1` (relation colours). The target monitor names it "Terran Protectorate, Friendly +10". On the
  map its icon is blue beside the two players' green ones, and `escort_map` (the map's own colour functions) gives it
  `list=255,255,255 info=255,255,255` (white) against the map's `player=77,255,77`. X4 itself shows the cadet's
  wingmate blue (that run had the gate loaded, without the escort colour); the green below is the user's requirement.
- **The wingmate in the player's colour** (25 Nov, the user's requirement: the cadet's wingman shows green, as an
  ally; `native_gate_escort_present`, a session default, Windows gate, `presentation/render/escort_present.h`). A ship that
  protects a player's own ship is drawn as that player's own property on that player's screen only, for every
  player (player 1 included): the HUD's target box and brackets, the target monitor ("Owned", green), the map's icon,
  list row and info header, and the HUD radar. The ProtectShip order keeps a list of its protectors on the protected
  player's entity (`$X4LAN_Escorts`, `native_gate_player_escort.xml`); each client's probe hands its own player's list
  to the gate every half second (`ESCORT_PRESENT_SET slot= ships=`), and the gate answers "own property" for those
  ships at X4's relation test of the UI (0x8c71e0, the three `GetRelationStatus` exports) and at the two calls of
  the map's and the radar's icon colour (0xdb6770); the map's lists take the player's colour through its own two
  colour functions. Presentation only: the ship stays the Terran faction's, its relations and orders are X4's, and
  another player sees it in X4's colour. On another build the hooks refuse (`ESCORT_PRESENT_REFUSED`) and X4's
  colours stay. Rows: `ESCORT_PRESENT_ARMED`, `ESCORT_PRESENT_SET`, the status `ESCORT_PRESENT armed= set= rel= map=`.

```
# player 1 on discover, player 2 on the Terran cadet start with its story and the Terran story after it
python tools/x4ls.py new-session --base-start x4ep1_gamestart_discover --players 2 --mode coop \
    --start 2=x4ep1_gamestart_terran1 --omit 2=world --story 2 --gate-dll <x4lan_gate_64.dll> --out .local/sessions/cadet-p2
# players 1 and 2 both on the Terran cadet start, each with the cadet story (and each with the Terran story after it)
python tools/x4ls.py new-session --base-start x4ep1_gamestart_terran1 --players 2 --mode coop \
    --start 2=x4ep1_gamestart_terran1 --omit 2=world --story 2 --gate-dll <x4lan_gate_64.dll> --out .local/sessions/cadet-both
# three players on the cadet start (players without --start take the session start's ship and, with --story, its story)
python tools/x4ls.py new-session --base-start x4ep1_gamestart_terran1 --players 3 --mode coop --story 2,3 \
    --gate-dll <x4lan_gate_64.dll> --out .local/sessions/cadet-three
```

Each one ends by printing its `x4ls play` line. The `new-session` log names each player's copies
(`its own copies: story=GS_Terran1_P2, yaki=Story_Yaki_P2`). In the game, look for `STORY_MD slot=K plot=story` and
`plot=yaki` rows, `MPP_STORY ... signalled cues=2` and, on every client, the copies' cues claimed for player K.

What only a live run can show: that X4 loads the copies beside the stock scripts; that the cadet copy's wingmate is the
one `Story_Yaki_P<K>` hands over; that player K's sector change reaches the copy's offer cue; that the offer is in
client K's list only; and that two cadet stories in one session stay in sync. Open: some state is still one per game.
The copy writes its contact actor into the global table of persistent characters, and the stock script writes the same
entry. The two "do not disturb" lists of the Terran story are global, and so is the game's own story state "Yaki story
complete". Later chapters of each copy make the story's own objects again for their player (the Terran outpost, the
Yaki leader and their ships) and repeat its faction-wide steps (Yaki jobs switched off, relations set), as the
headquarters copies make a second station. Whether that is what a group wants has to come from a playtest. The
scripts that read the Terran story's state go on reading the stock one, player 1's:
`Story_Covert_Operations` (after the Terran story's chapter 9), `Story_HQ_Discovery` and `Story_Terraforming`.
`x4ls resume` keeps the copies with the saved world but does not claim them for their players again (the same as the
headquarters copies).

Other start stories that other stock plots continue, found in the scripts (not built). Each would need a plot entry
with `follows` in `tools/dev/native_gate_plot_copies.py`, and some need more than that:

- Pioneer start (`x4ep1_gamestart_terran2`; players 2..N cannot take it yet, because it starts on foot):
  `Story_HQ_Discovery` (it and `GS_Terran2` name each other; it tests the start) and `Story_Terraforming` (tests the
  start). The headquarters discovery hands over the galaxy's one Terran headquarters, so a copy would also need its own
  station.
- Boron starts (`boron1`, a full-screen cutscene; `boron2`, on foot): `Story_Boron` (36 references from `GS_Boron2`;
  `GS_Boron1` and it name each other; it tests the start) and `Story_Boron_Prelude`. `boron2` also uses the
  headquarters plot.
- Pirate starts: `pirate1` (a cutscene) with `Story_Pirate_Prelude` and `Story_Thefan`, which read `GS_Pirate1` and
  test the start; `pirate2` (on foot) with `Story_Criminal` (the two name each other) and `Setup_DLC_Pirate`.
- Split starts (`split1`, in a spacesuit; `split2`): `Story_Split` tests the start (three tests); there is no direct
  reference between the scripts.
- `x4ep1_gamestart_hyperion`: `Story_Hyperion` (one test of the start). `x4ep1_gamestart_dlc_mini_02`:
  `Story_Unbihexium` (twelve tests and one root cue tied to the start). `x4ep1_gamestart_scientist`: the
  headquarters plot.
- The cadet start is also tested by `Story_Boron`, `Story_Thefan`, `Story_HQ_Discovery` and `Story_Terraforming`.
  Those stay player 1's answers.

### Milestones: go on from the last completed mission (built 24 Nov; offline tests only, not run in the game yet)

A story is long: the Terran cadet story and the Terran story after it are 25 chapters. Every time a player completes a
chapter, every client saves the game at the same moment (an info line "milestone terran_cadet-M3-slot2 saved"), and
the next game can start from there with every player where they were.

- Which ones: `python tools/dev/native_gate_milestones.py list`. M1 is the cadet's satellites (the distress call
  begins), M2 the cadet story complete, M3 to M25 the chapters of the Terran story (escort, mines, patrol, ... the Yaki
  trade mission). The name says whose: `terran_cadet-M3-slot2` is player 2's third.
- The save waits while player 1 is on foot (it is made when player 1 sits again), and briefly while others are; X4 may
  hold it during a call. It is not made in a game with a Linux PC.
- After the game the run folder has `saves/milestones/<name>.xml.gz` and `<name>.json`. Keep both. To go on:

```
python tools/x4ls.py continue --milestone .local/runs/<time>/saves/milestones/terran_cadet-M2-slot2.xml.gz \
    --gate-dll <x4lan_gate_64.dll> --out .local/sessions/cadet-m2
python tools/x4ls.py play --clients 2 --overlay .local/sessions/cadet-m2/overlay --snapshot .local/sessions/cadet-m2/session-save.xml.gz
# netplay: host the continued game (joiners need nothing else)
python tools/x4ls.py host --milestone .local/runs/<time>/saves/milestones/terran_cadet-M2-slot2.xml.gz
```

- Every player's ship starts at rest: travel drive and boost off, no speed, the ship computer's autopilot off (a game
  saved on the way somewhere does not fly on before the player looks; `--keep-flight` keeps it flying).
- What comes back: player 1 exactly as saved. Players 2..N in the ship they flew (or last sat in), with their
  inventory (and in factions mode their research and blueprints), their story where it was and their missions their
  own again (by their scripts' names, before the first tick). What does not: the mission each player 2..N had selected
  (select it again in the mission menu; what scripts keep on a player, as the ability to fly under another flag, comes
  back since 27 Dec 2026: one row `PLAYER_MEMORY slot= given=` each), a mission a player 2..N had taken from a shared script such as a generic
  mission (everyone's after a continue: open, LAUNCHER.md), and what a player 2..N had learned in the encyclopedia and
  on the map of their own. The gate must be one that names a story for its slot (built 24 Nov or later: the probe
  refuses an older one at load, `native_gate_plot_owned: this gate names scripts for slot 1 only`).
- Any other save of the session goes the same way: a periodic one (`--save .local/runs/<time>/saves/c1-t18000.xml.gz`)
  or one a player made (`--save .local/runs/<time>/saves/player/<name>-t<tick>.xml.gz`). A periodic save from before
  25 Nov has no `.json` beside it: give the session's `session.json` and a folder with its overlay's `play-recipe.json`.
  Its players 2..N come back from their saved player objects (when they sat in a ship) and their stories by name:

```
# rk8 (24 Nov): player 2 had finished the cadet story; the periodic save of tick 18000 of player 2's client
python tools/x4ls.py continue --save .local/rk8/c3-t18000.xml.gz --session .local/rk8/session.json     --overlay .local/rk8/overlay --gate-dll <x4lan_gate_64.dll> --out .local/sessions/rk8-t18000
```

Live (24 Nov, two clients on one PC): rk8's save continued in sync for 10,841 ticks (player 2 in its saved ship
SIS-084 with its two wares, identity applied, a person's save and three periodic saves collected with their sidecars);
a periodic save of that game continued again with the stories named for slot 2 (`PLOT_OWNED_ARMED ...
GS_Terran1_P2=2,Story_Yaki_P2=2 ... owned=2` on both clients, 7,241 ticks in sync).

**Live check for the coordinator** (steps 4 to 6 run on 24 Nov with rk8's save, see above; every row named here is
written by this build):

1. A session with player 2 on the cadet start and its story:
   `python tools/x4ls.py new-session --base-start x4ep1_gamestart_discover --players 2 --mode coop --start 2=x4ep1_gamestart_terran1 --omit 2=world --story 2 --gate-dll <dll> --out .local/sessions/ms1`.
   Its overlay must have `md/x4lan_milestones.xml` and `native_gate_milestones = {save=true,...}`.
2. Play to M1 as player 2: `python tools/x4ls.py play --solo 2 --overlay .local/sessions/ms1/overlay --snapshot .local/sessions/ms1/session-save.xml.gz`
   (or two clients without `--solo`). Shortcut for the test: the cadet's first chapter is the four satellites;
   play them through.
3. Rows that prove the save (`client2/x4ls-c2.log`; with two clients the same on both): `MILESTONE_MD name=terran_cadet-M1-slot2`,
   `MILESTONE reached name=terran_cadet-M1-slot2 ... due=C save=T` (the same C and T on every client), `SAVE_SLOT
   ... slot=2 player=... ship=... inventory=...`, `SAVE_OWNERS name=... kept=N failed=0` (N >= 2: the two story
   roots), `MILESTONE_SAVE armed` and `MILESTONE_SAVE saved name=terran_cadet-M1-slot2 tick=T`, then on the console
   `milestone terran_cadet-M1-slot2 (tick T), client 2: kept as terran_cadet-M1-slot2.xml.gz`. No `MILESTONE_SAVE_FAILED`
   (one row when X4 first refuses the save; `WARN MILESTONE_SAVE_RETRY` rows after it are not in `errors.log`),
   `MILESTONE_SAVE_GAVE_UP` or `MILESTONE_LATE` in `errors.log`, and no desync in `desyncs.log` after T. With two clients the sidecar lists both
   clients' hashes (they may differ in view-local parts: `tools/dev/checkpoint_diff.py`).
4. Continue: `python tools/x4ls.py continue --milestone <run>/saves/milestones/terran_cadet-M1-slot2.xml.gz --gate-dll <dll> --out .local/sessions/ms1-m1`,
   then `play` it as in 2. Rows that prove each player kept what was theirs:
   - ship: the plan's ship step `slot=2 ship=<the slot's ship from the sidecar>` and player 2 in its ship at its saved place;
   - stories: `PLOT_OWNED_ARMED ... scripts=GS_Terran1_P2=2,Story_Yaki_P2=2 ... owned=2` before the first tick;
     player 2's mission list shows its story's mission, player 1's does not;
   - active missions: `CONTINUE_ACTIVE ... slots=2:saved:<id>:plot ... restored=1` before the first tick; player 2's
     HUD shows the course of its active mission and Shift+A flies there (the autopilot itself is off at the start);
   - other missions: `SAVE_OWNERS dump ... signalled at=2`, `SAVE_OWNERS_MD dumped=N`, `SAVE_OWNERS restored
     ... heard=N of=N claimed=C refused=0 unreadable=U` at tick 32 (N = 0 from a save without a snapshot; U: the saved
     cues X4 gives Lua without an ID, open, see LAUNCHER.md);
   - story state: no `STORY_MD` begin row (the story is not begun again), `MILESTONE_MD` rows only for chapters after
     M1, and the next chapter's speech plays on client 2 only;
   - inventory: `CONTINUE_INVENTORY ... slot=2 ... applied=1 now=<the sidecar's wares>`;
   - player 1: its own ship, money and inventory as at the save (X4's own save).
   A `SAVE_OWNERS_FAILED` row (`heard` < `of`, or a readable entry `refused`) names what came in
   `first=<slot>:<type>:<value>:<id>:<claimed>`.
5. A person's save (any session overlay built since 25 Nov): in a two-client game press F5 on client 2 (or Escape,
   Save game, a slot). Rows on client 2: `PLAYER_SAVE asked from=key file=quicksave name=quicksave slot=2 ok=true`
   (`from=menu file=save_00N name=<typed>` for the menu). On every client: `SAVE_REQUEST_MD request=2|quicksave|quicksave`,
   `PLAYER_SAVE reached name=quicksave slot=2 ... due=C save=T` (the same C and T on both), `SAVE_SLOT name=quicksave-tT`,
   `SAVE_OWNERS name=quicksave-tT ... failed=0`, `PLAYER_SAVE armed`, `PLAYER_SAVE saved name=quicksave-tT tick=T ... slot=2
   save=quicksave`; the console line `save quicksave-tT (tick T), client 1: kept as quicksave-tT.xml.gz`; and the run's
   `saves/player/quicksave-tT.json` with `asked_by: 2`. Client 2 shows "Saved for everyone: quicksave (Multiplayer page,
   Continue a game)", every other client "<player 2's name> saved the game for everyone: quicksave (...)"; no desync after
   T. A `PLAYER_SAVE asked ... ok=false why=not_local` row means the key's request was not taken as a click: the probe's
   frame is not in a local phase there (S.click), and the key path needs another way in. Then
   `x4ls continue --save <run>/saves/player/quicksave-tT.xml.gz ...` as in 4. F9 and Load game in the menu: one line
   "loading a saved game is off during a multiplayer game: its saves are on the Multiplayer page (Continue a game)",
   nothing loads.
6. The periodic saves are prepared the same way (`SAVE_SLOT name=periodic-t18000`, `SAVE_OWNERS name=periodic-t18000`
   before `PERIODIC_SAVE armed tick=18000`) and have `saves/c<K>-t18000.json` beside them: `x4ls continue --save
   <run>/saves/c1-t18000.xml.gz` works without anything else.

### A joiner picks a start (built 10 Nov; not in lockstep yet)

A player who joins a running game takes one of the session's open slots, and each open slot plays the start the host
gave it when the session was made. So the host decides which starts are on offer, and a joiner picks one of those
that are still free:

```
python tools/x4ls.py new-session --base-start x4ep1_gamestart_discover --players 4 --mode coop \
    --start 2=x4ep1_gamestart_fight --start 3=x4ep1_gamestart_split2 --start 4=x4ep1_gamestart_terran1 \
    --omit 2=inventory,reputation --omit 3=world,inventory,reputation --omit 4=world,inventory,reputation \
    --open 2,3,4 --gate-dll <x4lan_gate_64.dll> --out .local/sessions/four
python tools/x4ls.py join --overlay <copy of the overlay> --starts          # the open slots and their starts
python tools/x4ls.py join --relay <host>:<port> --token <t> --overlay <copy of the overlay> --start x4ep1_gamestart_terran1
```

- `--start` takes the first free open slot that plays that start; when another player has it, the next slot with
  the same start is asked.
- Ship-only starts (`x4ls starts`: `player-start=ship-only` or `ship+story`, chosen with `--omit K=world`): the player gets that
  start's ship with its loadout, its place and its money, not its story. The session's world is the host's start.
  With the stock game that makes seven starts a player can take: discover (Argon scout), fight (Paranid fighter),
  split2 (Split fighter), terran1 (Terran fighter), trade (Teladi scout, 200,000 Cr), intro and tutorial (Argon
  fighters). A start that begins docked or on foot (trade, intro, tutorial) gets its ship in open space 3 to 8 km from
  that start's station. Starts without a ship of their own, in a spacesuit, or whose loadout this reader cannot build
  are not offered.
- ns4 (10 Nov): a session with discover, fight, split2 and terran1 was captured in 3 minutes; the three extra ships
  stood in Paranid, Split and Terran space, and the overlay lists them as open starts. ns5: the same with trade,
  intro and tutorial, their ships placed near those starts' stations. Starts in more than two sectors need nothing
  extra: the session defaults cover eight sectors. Neither session has been played yet.
- State (10 Nov, two X4 on one PC). The join itself always runs to the end: the joiner loads, catches up, takes
  the slot of the start it asked for, both play on, 0 errors, and every player's ship is at the same place on both
  PCs. It is not in lockstep yet for a start in another sector than the host's:
  - Object IDs: fixed. The joiner raised the far sector to the session's attention level after its ID counter was set
    and handed out 9,119 IDs the session never did; it now takes them from its own list (hjs1: the ID rows equal from
    the first tick after the join).
  - The reference ships: fixed (10 Nov). A ship in an evasive spiral at the join stopped early on the joiner, and a
    full shield's timestamp differed. hjs4 now: all twelve equal at every sampled tick from the join to tick 5400.
  - Still differing after such a join (hjs4, 10 Nov midday, four runs alike): the world census is equal at the
    join, at tick 1800 and at 3600, which is after the handover; the per-tick report differs from 51 ticks after the
    join in one part only, the navigation mesh receipt (the joiner built 17 meshes where the session built 25); and
    at tick 5400 one of the census' four parts differs. The session counts these as desyncs. In the join code, in
    work. The cause of the mesh difference is found: two animations near the joiner's start were running at the
    join; the session had started them 12 and 6 ticks before it, the joiner's load starts their clocks anew, so
    their end, and the mesh rebuild that follows it, comes 13 and 7 ticks later on the joiner. The join does not
    carry an animation's start time yet.
  - The standard playtest session (every player next to the host) joins clean with the same build.
  - Traffic near stations (hjs1, the fight start, 10 Nov): X4's background traffic is in no save, so a joiner made its
    own at its load. It showed when the joined player's ship was near a station: a few ticks after the handover traffic
    ships became real objects, nine on the session and eight on the joiner. Since 10 Nov every client restarts every
    zone's traffic in the same tick at a join, with X4's own rebuild. With it the same ships appear on both sides and
    the per-tick comparison stayed equal for 240 ticks after the handover (it parted after six before). Not finished:
    at the next world check eight of those small ships still differ in their motion. Seen by players: traffic near
    every player starts again when someone joins.
    State 11 Nov, after eight more runs of the same join: still open. Found and fixed: each zone's traffic has a
    0.2 s step whose phase the session kept from its start and the joiner had from its load (two ticks apart); it is
    put back at the restart and now falls on the same ticks. Not fixed: when the joined player's zone switches its
    traffic on (a few ticks after the handover, the same tick on both PCs, from the same eight docks and the same
    random state), the session builds 942 traffic lanes and the joiner 909: the first 431 are equal, the rest
    connect other waypoints inside the stations. The ships that then fly them differ, and one small ship more appears
    on the joiner; the comparison parts five ticks after the handover or at the next world check. Ruled out by runs:
    the published view caches the lane build reads directly (parents and transforms from the simulation instead
    changed nothing). Narrowed down from the lane lists: the zone has six traffic sources (three stations and their
    build storages); five build the same lanes on both PCs, all of the difference is in one station (371 lanes on
    the session, 338 on the joiner), and that station is still under construction in the session's save (45 planned
    modules, 44 built). So it is state of a station being built that the two PCs do not share after a join, not
    traffic as such; stations that are complete are equal. Open: which state. Diagnostic rows for it:
    `native_gate_viewpoint_policy_rows` sites 113, 116, 117 (the lanes a switch-on built).
  - Eight slots (11 Nov): a far start on the eight-slot session (slot 3, the fight start) also joins and plays. A
    squad of ships near that start (a corvette and five fighters) flew apart between the two PCs at another tick
    each run. That was not the join: the same session with both players present from the start and no join at all
    did it too (two runs of two). Cause: X4 updates its pathing agents in parallel jobs, and one agent's update can
    read what another agent's job writes in the same pass. Cure, a session default since 11 Nov: the jobs run one
    after another in a fixed order (`native_gate_travel_determinism`). With it five runs of five were equal at every
    world check (every 300 ticks to tick 5400), and a far join was equal from the join to the handover. Cost on one
    PC with two X4: about 1 ms more per pathing pass. A fifteen-minute run of the same session without a join (two
    X4 on one PC, 11 Nov) was equal at all 16 world checks to tick 27,000, with 0 errors. Ruled out on the way, by counts in a run: the published
    parents that pathing walks (0 of 2.3 million differ from the live ones), and the formation code's transforms
    between two zones (`native_gate_path_transforms = 'observe'` compares them, `'all'` answers them from the
    simulation; the default stays `'sim'`).
- Money in coop: the wallet is shared, and every slot's kit is applied when the session starts. So that the host
  does not begin with the money of every start on offer, an open slot's start money is taken out again right after
  the start and paid in when that slot's player joins (`native_gate_join_start_money`, a default). hjs4 (10 Nov, the
  four-start session, the joiner asking for the Terran start by name and getting slot 4): the wallet went from
  30,000 to 5,000 Cr five ticks into the session and to 20,000 Cr ten ticks after the joiner's handover, at the same
  game time on both PCs; all four ships stood equal on both at ticks 1200 and 3600; 0 errors. Blueprints, research
  and the known map of an open slot's start are there from the session's start.
- Not built: picking any start at join time without the host having prepared it, and joining from the game's
  Multiplayer page (that page starts a game only when every player is there).

## Ending

- The session ends by itself at the end of the pilot window.
- Close the X4 windows when you are done. The launcher then collects the logs.
- To end it at once, press Ctrl+C in the console. The launcher closes both windows and collects the logs.
- To leave early alone, close your window. The others go on after 15 s.

## What to send back

The run folder `.local/runs/<time>/`:

- small files: `summary.json`, `errors.log`, `desyncs.log`, `desync-status.json`, `relay.log`
- the client logs: `clientK/engine-output.log` (play mode: about 2 MB per client-minute, 24 Nov; `--full-logs` overlays
  write about 120 MB more for each world capture, every 1800 ticks)

`python tools/x4ls.py triage .local/runs/<time>` reruns a diverged session with diagnostic windows before its
first mismatch.

## Things to try with two people: your own inventory and the trade menu (built 11 Nov)

Scripted runs cover crafting, dropping, the start inventory and the slider's calls. These need a person's hands;
each line says what should happen. A menu does not show a change at once: the click travels to every client first
(a few steps), so reopen the page when a number looks old.

- Player info, inventory: each player sees their own items. Player 2 has a repair laser and an object scanner
  (new sessions only; in the suit the repair laser works).
- Craft something (for example a first aid kit from bandages, a needle and a sedative): the parts go and the
  product appears in your own inventory, not in the other player's.
- Drop an item from the inventory page: a crate appears next to your ship on both screens.
- Dock at a station, map, the station, Trade: move an amount slider, confirm. Before 11 Nov the slider did not
  move in a session.
- On a station, talk to a trader and buy or sell inventory items: your own items and the shared money change, on
  both screens. A trade of many different items at once works too.
- A faction representative: buy a licence or a blueprint. The player headquarters: start a research.
- Ship configuration at an equipment dock: install an equipment mod as player 2 (the parts come from player 2's
  inventory).
- The Pause key, F5 and F9: an info line "no pause, save or load in a session", and the game runs on.

If something else happens, send the run folder and say which line it was. Every refused action is one row in
`errors.log` (`UI_INVENTORY_REFUSED`, `UI_GUARD_REFUSED`, `PILOT_NATIVE_REFUSED`).

## Guns follow each player's cursor (built 9 Nov)

Each player's guns shot straight ahead, whatever the cursor pointed at: the multiplayer fire path gave the guns a
trigger but no aim. Now every player's own PC records where that player aims, and every PC turns that player's
gimballed guns there in the same tick (`native_gate_pilot_aim`, a default). It is X4's own manual aim: it needs mouse
steering, as in single player, and a gun turns as far as its mount allows.

- aim1 (two X4 on one PC, 900 ticks, a scripted aim for both players): the guns' mounts turned to the aim on both PCs
  with the same readings every 30 ticks, and back to rest when the aim ended; 0 desyncs, 0 errors. The second window had
  the focus, and its player's guns followed the real cursor there on both PCs.
- Aim assist (`native_gate_pilot_aim_assist`, a default) uses each player's own X4 option, Settings > Game > Aim assist.
  Without mouse steering, a player's guns track that player's selected target while it is in the gun's range. It is
  X4's own aim on a target, lead included. aim3 (with X4's range limit): the target was 13.8 km away against a reach of
  10.1 km and the guns stayed at rest. aim4 (the two players flew to each other first, 1700 ticks): with the target
  1.9 km away the guns turned to it and tracked it for the 800 ticks of the assist, the same readings on both PCs;
  0 desyncs, 0 errors.
- Not yet: fixed guns and turrets are as before.
- Host and joiners need the same kit: the input records changed.

### Locking onto the target with mouse steering (built 24 Nov)

Player 2 reported that the guns did not lock onto a target ship. With mouse steering on, no player's guns ever locked: the
multiplayer aim sent the aim assist only without mouse steering. In single player, with Aim assist "On", the guns lock
onto the target's lead mark as soon as the crosshair is within about 10 degrees of the target, mouse steering or not.
The third choice of the option assists only without mouse steering. Now it works the same for every player, players 2
to 8 included, each with their own target and their own option:

- With mouse steering and the crosshair near the selected target, the guns swing to the lead mark and follow it.
  Further away they follow the crosshair. X4's other rules apply as well: some targets do not take the aim assist,
  and a large ship closer than 50 m does not lock.
- The HUD's aim assist icon shows "active" while the guns are locked, as in single player.
- The mounts now take the target's speed into their turn, as in single player, so the guns no longer lag behind a
  fast crossing target.
- The aim that arrives a few ticks late on a ship that crosses the view is turned by that ship's motion, when the
  crosshair is near the selected target. It shows with the aim assist off: the shots land where the crosshair was on
  the target, about 1.7 degrees better on a ship crossing at 300 m/s 1 km away.
- Tested in C only so far (synthetic memory, slots 2, 3 and 4 aiming in the same tick). The live check is in the
  hand-over notes. Host and joiners need the same kit: the record changed (version 4).

### The guns' aim dots and the lead mark (built 24 Nov, after rk8)

Player 2 reported with rk8 that the guns still did not point at the lead mark of the target, and that the small dots
that show where locked guns aim were missing from the HUD. Player 2's log
showed the lock working (about 12,900 locks in the game) but nothing on the screen showed it:

- **The dots.** In single player X4 draws a small dot for each gimballed gun of the player's ship, where that gun
  points at the target's distance. Locked, the dots sit on the lead mark. X4 draws them only for a gun whose controller
  is the player's own, and in multiplayer every player's guns, player 1's included, are fired through another controller
  class (the fire lease), so no player ever saw a dot. Now each PC draws the dots of its own player's guns as X4 does:
  along each gun's barrel, as far as the selected target, in the in-range colour when the target is in range.
- **The lead.** The lock and the HUD's lead mark took X4's lead for AI pilots, not the player's: X4 makes an AI's lead
  worse against an evading target (a longer time of flight), and the HUD's mark also wrote that evasion clock into the
  target on that PC alone. Now both use X4's player lead: the guns go to the mark the player sees.
- **Not as in single player:** the dot's short pulse when the target comes into range is missing. A dot whose barrel
  points at something nearer than the target stays at the target's distance, where X4 puts it on that object.
- Every player, 2 to 8 included; nothing changes in the simulation except the lead of a locked gun, the same on every
  PC. Host and joiners need the same kit.
- Live (24 Nov, one X4 as player 2, `play --solo 2`, scripted aim at player 1's ship 688 m ahead): with the guns
  locked, one dot sat in the middle of the lead mark and the HUD's aim assist icon was lit; with the guns at rest, the
  dots of the outer guns sat left and right of the mark and the icon was dim. X4 asked for 16,506 dots by tick 1800 and
  drew each one, all on the frame thread; the HUD's lead mark took the player lead 1,505 times; no gate stop.

### Own guns without the input delay (built 24 Nov, after rk9)

Player 2 reported with rk9 that the drawn aim lagged behind the cursor, and asked for the same presentation without
the input delay that the own ship's movement has. The guns follow the aim a few ticks late on every PC, so that every PC fires the same shots;
the dots, the gun barrels and the aim assist icon showed that delay. Now each PC draws its own player's guns at that
player's latest aim, as it draws its own ship (`native_gate_pilot_aim_present`, a default; `false` turns it off):

- The dots, the barrels of the gimballed guns and the aim assist icon follow the cursor at once, with X4's own lock
  rule on the cursor now: near the target the dots jump onto the lead mark and the icon lights in the same frame.
- The shots and the hits keep the replayed aim, the same on every PC: a shot fired while the cursor is moving leaves
  along the barrel as it was a few ticks ago. Other players' guns are drawn as simulated.
- Not as in single player: the drawn barrel goes straight to the aim, without X4's turn rate.
- Every player, 1 to 8.
- Live (24 Nov, one X4 as player 2, `play --solo 2`, a scripted cursor jump from the lock on player 1's ship to 14
  degrees aside at tick 700): the drawn gimbal at its 10 degree limit from tick 701, the simulated one still on the
  lead until 703 and at the limit about tick 713; in the window grabbed at tick 702 the dots already sat left of the
  target with the feature on, and still on the lead mark with it off. The dots followed each scripted cursor, the icon
  went dim at the jump; every gun solved (no refusal), the DOF limits read as +-0.1745 rad. Not checked yet: two PCs,
  the gun models themselves (not visible from the cockpit).
- Two clients on one PC (24 Nov, 5,440 ticks, both players aiming and firing by script: the lock on the other ship,
  cursor points aside, the aim assist alone; 9,285 trigger ticks, player 2 destroyed player 1's ship at tick 610 and
  it came back at 910): 0 desync ticks, the census equal at 1800, 3600 and 5400 (`census_record_diff.py`), the
  simulation's aim and fire counts and receipts the same on both clients, each client drawing its own guns (client 2:
  15,201 guns drawn at its aim, 828 of them locked; client 1: 7,594).

### Boxes and targets around players 2..N (built 24 Nov, after rk9)

Player 2 reported with rk9, in a game continued from a save, that ships could not be targeted and the blue boxes
around nearby objects were missing, while gates and some objects, such as the mission's target ship, still had
them. With rk8, in a fresh session, player 2 targeted ships fine.

- **Why.** X4's HUD draws a box for the objects of ONE zone and its neighbouring zones: the zone of the UI's player,
  which is X4's own player, player 1, on every PC. Gates and mission objectives come from other lists, which do not
  depend on the zone, so they kept their boxes. Player 2's HUD listed the ships around player 1. In rk8's fresh
  session both players started 300 m apart in one zone, so it did not show; the continued game put the two players
  in two zones of the sector, and player 2 then flew to another system.
- **Now** (`native_gate_pilot_present_hud_zone`, on by default, `players/camera/pilot_hud_zone.h`): each PC of player 2..8
  keeps those lists on its own player's zone, with X4's own routine, every frame its player's view is drawn. When
  player 1 changes zone X4 moves them to player 1's zone for one frame; they come back at the next. Only that PC's HUD
  changes; nothing in the game world does.
- **Not covered:** a section change on a highway inside one zone (X4 refreshes the list there; here the zone is the
  same, so the list stays until the next zone).
- Status: `hud_zone=on/passes/rescans/scanners/faults/other/nozone[/zone before>after]` in the `PILOT_INPUTS` row of
  that PC's log.
- Live (24 Nov, one X4 as player 2, `play --solo 2` of rk9's continued save `c3-t18000`, player 1 idle in its zone,
  player 2's ship on its way in travel mode): at the second frame the three lists held player 1's zone and were moved
  to player 2's (the zone X4 itself names for player 2 there); then they followed player 2 through 60 more zones
  (63 moves by tick 14,700, no fault). The same run with the module off: the 9 world hashes, the 8 world census files
  and the shared ID counter equal, so the game world does not change; two runs with it on: equal too. On the screen
  the ships around player 2 had boxes at the start with and without the fix (the two players' zones are neighbours
  there); far from player 1 the solo run's ship crossed empty space, so the boxes there are still to be seen in play.
- **Report 3 Dec (0.25.2, a three-player game, as player 3): no station boxes.** X4 also rebuilds those lists when its
  player changes zone and whenever a highway's section changes, and it sends that highway event to player 1 for EVERY
  highway near any player (stock X4 only has the player's own highway there). So while some player rode a highway,
  every PC of players 2..8 rebuilt its lists around player 1, and the fix above put them back one frame later: every
  box of the HUD was removed and made again, up to 40 times in 60 frames. The user's log (player 3): the HUD made no
  new box at all from tick 42,920 to the end of the game. Now (`native_gate_pilot_present_hud_zone` arms it on every
  PC): on the PC of player 2..8 these events no longer rebuild the lists outside that player's own view (the next
  frame checks the zone as before; a highway event while that player rides a highway rebuilds its own lists at most
  twice a second); on every PC a highway event while the player is not in a highway rebuilds nothing; X4's own
  rebuilds keep the game's random numbers unchanged on every PC alike. Status `hud_events=installed/zone/section/
  deferred/skipped/forced/rng` beside `hud_zone`. Test: `tools/dev/action_tests.py run hudboxes` (player 1 rides a
  local highway in Argon Prime, player 2, with `--clients 3` also player 3, waits at a station in another cluster).
- Live (3 Dec, a second test PC, two X4 of the 9.00 hotfix build, 150 ms round trip, `hudboxes --no-pages`, 6 game
  minutes; player 1 on the local highway of Argon Prime from tick 2,071 to the end, player 2 2.5 km from IDJ-703 in
  Mars): with the fix, client 2 deferred all 267 events (45 zone, 222 section), its scanners rescanned 0 times after
  its placement, 5 target elements at the end; in sync over all 10,844 ticks, 0.65x real time. The release gate as
  control, same run: client 2 rescanned 240 times (each event rescanned to player 1's zone, the scope pass back),
  6 target elements at the end; the runtime ID word differed from tick 6,216, then the navigation mesh and the world
  (one run: whether those rescans caused it is not shown). Neither run showed missing boxes on client 2 (the user's
  game had them after 40 minutes; these ran 6): that the boxes now stay is still to be seen in play.

### Gates, accelerators and superhighways for players 2..N (built 25 Nov, after rk11)

Player 2 reported in a two-PC game (24 Nov) that the effects of moving between sectors did not seem to work. Measured
first as X4's own player and then as player 2, one X4 each (`x4ls play --solo 1` / `--solo 2` of rk9's continued save
`c3-t18000`, the same script for both: Mars' accelerator to Venus, the Moon's superhighway, Neptune's jump gate), then
with both players in one game.

- **Accelerators and jump gates.** Both players see the gate's vortex, the white jump flash and the new sector.
  X4 also gives its own player the cockpit gate effect (`cpfx_gate_01`, on the cockpit) when its ship passes a gate
  or an accelerator; that test reads X4's own player, player 1, on every PC, so player 2..8 never had it. **Now**
  (`native_gate_pilot_present_transit`, on by default, `players/slots/pilot_transit.h`) each PC of player 2..8 gives its
  own player that effect, with X4's own routine, in the next frame of its own view; nothing in the game world changes
  (the effect is that PC's own, as X4 makes it for its one player). Player 1's PC is not patched.
- **Superhighways.** X4's own player rides the tube (blue walls, the highway HUD, its speed) and leaves it at the far
  gate 3.5 s later. Player 2's ship entered the highway and then sat at 0 m/s with no tube and no highway HUD, until a
  script moved it away (80 and 90 s). The highway's scene (its tube, lanes and traffic) follows "the player", which is
  player 1 on every PC, so player 2's ship was handed to it as traffic and placed relative to player 1. **Now**
  (`native_gate_highway_players`, on by default, `determinism/navigation/highway_players.h`) each highway's scene follows the
  player in it: player 1 as before, a player 2..8 in its own highway, the same on every PC. Live, alone and with
  player 1 in the game: player 2 enters at the tick player 1 did, rides the tube and comes out at the far gate at the
  same tick as player 1 (1765 to 1870). Two players in one highway: the scene is the first one's (player 1 whenever
  it is there), the other rides as its traffic, as X4 treats every other ship near its player.
- **Riding a superhighway looked choppy** (the user's 0.24 test, 1 Dec, as player 2). The own view is the own ship as
  the own-ship prediction draws it, and the camera follows that drawn ship. At highway speed (about 10 km/s, 360 m a
  step) its teleport test (a step 50 m off the last step's velocity) reset the prediction on every tick it could check
  (the client log: resets jump:1128, one every second tick during the ride), and each reset drew that step without
  motion, so the camera stood still in the step's frames: half the steps moved, half stood. **Now**
  (`presentation/render/own_predict.h`, display only) the test allows one and a half steps of the ship's own motion besides the
  50 m, and a sample that still holds the previous step's pose while the ship moves is continued from the previous step
  (counted as `stale=` in OWN_PREDICT_STATUS). OWN_PREDICT_STATUS also counts the drawn own ship's step per frame
  (`frame_steps=frames/still/mean/max`, still = a frame that did not move while the ship was faster than 800 m/s).
  Live 1 Dec (`action_tests.py run highway`, Terran Cadet session, two clients at 150 ms, both players through
  cluster_104's superhighway by hand, about 150 ticks inside): player 2 rode it with no reset (the 0.24 log: one every
  second tick), player 1 with 12 (at the entry and the exit), no stale sample seen, in sync at every tick.
- **Riding a highway still stuttered with players in three sectors** (the user's 0.25.2 game, 3 Dec, as player 3: riding
  the highways stuttered a lot, and highway ships flashed in the map). A highway's frame is its spline position at its
  parameter, and the ships in it are placed relative to that frame. X4 moves the frame of its player's highway with the
  player in every frame. With players in other sectors the gate gave that one update per frame to the players by turns
  (`determinism/attention/region_camera.h`), so each player's highway frame stood still for one or two ticks and then jumped two or
  three steps of the ride (1-1.4 km at 11-14 km/s) along the tube, and every ship in it jumped back as much inside the
  highway while it flew on smoothly in the sector. The own-ship prediction, which works in the ship's parent's frame,
  took each jump for a teleport: the user's log has exactly one reset per turn (200 per 600 ticks with three players in
  three sectors, for both riding players; 1-1.5 steps short of what the 0.24.1 test allows), and each reset drew the
  next step frames 0, 1 and 2 steps apart (30 % of the frames stood still). The display's motion between steps drew the
  highway's other ships across the same jumps. The 0.24 report (one reset every second tick) was the same cause with two
  sectors. **Now** every player's highway frame moves in every frame, as X4 moves its one player's: X4's own update of
  view point 1's highway, and before it the same update for each other sector's player (simulation, the same on every
  PC; status REGION_CAMERA `highway_others=set/asked`). Live (3 Dec, `action_tests.py localhw`, 2 clients, hotfix 634655,
  150 ms, the players on the local highway ring from two clusters, Argon Prime and Second Contact, apart for the whole
  ride): with the 0.25.2 gate 2024 and 2017 jump resets and 29 % and 32 % of the frames still; with the fix 0 and 1 reset
  (the move to the gate) and 0 of 6333 and 1 of 5607 frames still; in sync 5731 ticks. The HUD's m/s of player 2 matched
  the speed flown in both runs (median 1.14 and X4's own player's 1.06 of the chord speed between place answers) while
  each rode a highway of its own. The wrong speed shows with two players in ONE highway (`localhw --entry
  1:29d0 --entry 2:29d0@cluster_14_sector001 --delay 2:300`, run 20261203-225126): the second one in is the scene's
  traffic (determinism/navigation/highway_players.h, as X4 treats every other ship in its player's highway), and its HUD read 0 m/s
  for the whole ride while it flew about 11.5 km/s; after player 1 rode on into the next sector, player 2 stayed at
  the highway's end (z 120001) for the rest of the run. Both show with the 0.25.2 gate too (its control run of the
  same ride), so they belong to the highway players (the second player now rides as X4's player: contrib/ferrite-
  p2fall af0093dc0). That 3 Dec run with the fix also parted at tick 2834: Argon fighters attacking player 2 ran
  their attack and target-selection cues two ticks apart on the two clients (the runtime-ID part first; positions,
  the highway frame counters and the world capture at 1800 alike). It did not come back on 4 Dec: the same build
  (dbc3ad171) in sync to tick 5800, the fix merged with p2-all 37af33c0d in sync three times (5770 and 5822 ticks
  on this PC, 10844 on the second test PC with the highway parameter rows from 1700 and the four fighters' motion
  digests every tick, both alike on both clients), the 0.25.2 gate twice (10844) and the same tree without the fix
  once (5808). So the split is not the fix's: a rare one, still open. Static reading [F, X4.exe 9.00]: the HUD's GetPlayerSpeed takes the ship's controller velocity
  (0x7463a0); for traffic that is a HighwayShipController (0xda15e0), whose velocity is the scene player's or 0, not
  the highway's speed at the ship (the tangent mapping X4 gives its player). A map at its default zoom on the own ship
  moved as smoothly with either gate (no highway traffic in view), so the map's flashing ships are not reproduced yet.
- **"Entering <sector>".** The ship computer says and shows "Entering <sector>" ("Entering system" between systems)
  two seconds after each sector change; player 2 never had it. X4's script waits those two seconds in a copy that the
  player's next sector change cancels, and for player 2 the gate handed the change to the shared scripts before X4's
  own post on player 2, which then cancelled the new copy at once. **Now** X4's post comes first. Live: player 2's
  line at every change, at the ticks player 1 has it (832 Venus, 1605 the Moon, 1924 Earth, 4305 Neptune), and
  "Entering system" after Neptune's jump gate (the vortex, the flash, the new system, as player 1), on player 2's PC
  only.
- **Other players' ships.** A player's ship passing a gate looks on the other PCs as an NPC ship's does (the gate's
  jump effect, the same on every PC); the cockpit effect stays its owner's (nothing on player 2's PC while player 1
  passed the accelerator).
- **The same world on both PCs:** two two-client runs of 7,241 ticks, in sync, the census equal at 1800, 3600, 5400
  and 7200.
- **Travel mode** (built 25 Nov, after the above). X4's own player's travel mode follows its travel drive: the
  autopilot's travel start shows "Travel Mode charging" and "Travel Mode activated", the travel mode stays on, and at a
  superhighway's entry X4 ends it ("Travel Mode disrupted"); the ship leaves the highway at its normal speed (157 m/s
  here). Player 2's drive ran without its travel mode (the activity stayed none), so nothing ended the drive at the
  highway: player 2 left it at 2.2 km/s, still travelling. X4's start, stop and disruption of a drive tell X4's own
  player only. **Now** (`native_gate_pilot_travel`, on by default, `players/slots/pilot_travel.h`) they run for a player
  2..8 ship as that player's, the same on every PC: player 2's travel mode is on from the autopilot's travel start
  (tick 498), ends at the highway's entry, and player 2 leaves the highway at 157 m/s, as player 1 does (the same
  630 m in every 4 s after it). Player 2's PC shows "Travel Mode charging" and "Travel Mode activated" at the
  autopilot's start and "Travel Mode disrupted" at the highway, once each, as player 1's does. Player 1 alone: the same
  as before, tick for tick. Two clients (player 2 through the highway, player 1 elsewhere): in sync for 7,241 ticks,
  the census equal at 1800, 3600, 5400 and 7200, the module's counts the same on both PCs.
- **Open:** a pending "Entering" line of player 1 can still be cancelled by another player's sector change within its
  two seconds.

### Accelerators by hand far from player 1 (built 1 Dec, after 0.23.0)

Player report on 0.23.0: "people can't travel through an accelerator". Measured on the release's own Terran Cadet
session (`host-x4ep1_gamestart_terran1-2p-coop`, `x4ls play --solo 1` / `--solo 2`, the same script for both: the ship
put 5 km in front of Mars' accelerator to the Moon, throttle up, nothing else):

- **X4's own player** passes the ring and is in the Moon at tick 1427. **Player 2** flew through the ring at the same
  place and speed and stayed in Mars; nothing on its screen. The autopilot through the same accelerator worked for both
  (its own path posts the jump), and so did player 2 in travel mode through Mars' other accelerator, 205 km from player 1.
- Player 2's ship had **no physics body** (no collisions at all): X4 gives a ship its bodies only within 250 km of its
  physics scene's anchor or of X4's own player (Ship slot 876). Both Terran Cadet players start in Mars, the scene is
  anchored at player 1's zone, and that accelerator is 271 km away. A player 2..N far from player 1 in one sector had no
  accelerator or gate trigger by hand, no collisions, and the ships around it none either.
- **Now** (`native_gate_ship_bodies`, on by default, `determinism/attention/ship_bodies.h`) a ship within 250 km of any player has
  its bodies, as near player 1, the same on every client. Live, solo runs on the release session: player 2 through the
  accelerator by hand at tick 1435, the cockpit's jump flash and the Moon on its screen; player 3 (the 3-player session)
  the same at 1435; player 1 as before (the rule never asked). Action test `accelerator` (`--session`: a Terran Cadet
  session): player 2 by hand while player 1 waits 363 km away in Mars, then player 1, then both on the autopilot.
- Not changed: X4's own player in travel mode at 1.6 km/s through Mars' second accelerator flew through without a jump
  (with and without this module; player 2 jumps there).

### Enemies and police treat players 2..N as player 1 (built 25 Nov, after rk9)

Player 2 reported that enemies seemed to act differently against them. X4 has no combat difficulty setting and
no damage or accuracy factor for the player's ship (9.00: `parameters.xml`'s `aicombat` has none, and the damage
path asks only the weapon and the target's defaults); its NPC flight and gun code does not look at the player
either. What differs is in the stock AI scripts: where they ask for "the ship the player flies" they run outside
every player's scope, where that is player 1's ship, and a player 2..N's own ship holds its player as its pilot
only inside that player's scope. Six stock AI scripts are now patched (X4's own diff loading, our clauses only,
`tools/dev/native_gate_player_*.xml`, with the player groups, on by default) so that any player's own ship counts
where they take player 1's; the players and what they control come from the player groups' tables on every
player's entity (`$X4LAN_Pilots`, `$X4LAN_Controlled`), set at the same ticks on every client:

- **Hunters of given purposes** (`move.seekenemies.xml`: Plunder pirates and Yaki raiders hunting trade and mining
  ships for the wares of their basket, Recon and Police with target purposes): X4 lets the ship the player flies
  pass the purpose test whatever it is. A hunter that picks straight from what its radar found (a basket hunter, a
  recon) then takes it; one that ranks its targets (`lib.target.selection.xml`) filters by purpose again, for player
  1 too. Player 2's ship never passed; now any player's does.
- **The first minute's grace** in an NPC's target choice (`lib.target.selection.xml`): while the game is younger
  than a minute and other targets are there, the ship the player flies ranks last.
- **A disguise seen by an attacker** (`interrupt.disengage.xml`): the attacker blows the cover of a player's ship
  instead of breaking off.
- **Traffic at war with a player** (`masstraffic.generic.xml`): a lane ship within 250 m of a player 2..N's ship
  now attacks, evades or flees as it does near player 1's.
- **A station's police watchdog** (`masstraffic.watchdog.xml`): it prefers a player's ship one time in five, and
  it and police traffic (`masstraffic.police.xml`) also search that player's own inventory for contraband.

The Police order's halt, scan and contraband conversation (`order.move.recon.xml`) follow since 27 Dec 2026
(`native_gate_player_police_order.xml`, `native_gate_player_interaction.xml`, `md/native_gate_talk.xml`): rows
`TALK_RELAY`, `TALK_CLICKED`, `TALK_MENU`, `TALK_GONE`. The pirate's "drop your cargo" conversation (`order.plunder.xml`,
`native_gate_player_plunder.xml`) and the watchdog's voice lines go the same way. Not changed (open): combat music and
kill notices on the player (native, presentation). The turrets of a player 2..N's own ship: next section.

Test op (in a slot's plan, `native_gate_ui_replay_script`): `hostile` (MD `Hostile`) puts armed ships of a faction
with X4's Patrol (or Recon) order ahead of a slot's ship, optionally looking for trade ships only and with the slot's
ship first put in a fixed place (its protectors wait behind), and logs `HOSTILE_SETUP` (with what the player groups
name: `pilots=`, `near_player=`), `HOSTILE_WATCH` (each ship's order, command, target, `target_slot`, action and its
target), `HOSTILE_ENGAGE`/`HOSTILE_ACTS` (`after=` seconds), `HOSTILE_HIT` and `HOSTILE_SLOT`.

Live (25 Nov, one X4 per run: `play --solo 1` and `--solo 2` of the ff1 session, the player sitting idle; each
player's ship first put at the same place in `cluster_101_sector001`, two Xenon fighters spawned 3 km ahead):

- **First minute, a plain Patrol, a pilotless Terran corvette 1 km behind the player's ship as another target**
  (the session is younger than a minute there): stock, player 1's ship was never attacked (one Xenon took the
  corvette, the other a Terran fighter); player 2's was attacked by the second Xenon 11 s after it came (926 m,
  2 hits). With the patch the second Xenon took another target at that same second and player 2's ship was not
  attacked in that minute either; player 1's patched run gave the stock rows.
- **A plain Patrol later on** (four stock runs per player): the player's ship was the Xenon's first target in two
  of player 1's runs (after 5 s) and in one of player 2's (after 11 s, both Xenon); in the others they took a nearby
  ship first (a Terran fighter, or the ships spawned before them), with the same ranking for both players; the
  patched and the stock runs of player 2 gave the same rows for the Patrol. No difficulty factor exists to measure.
- **Trade-only Patrol and Recon** (Xenon, Terran, Teladi): no ship of either player was picked in any run, stock or
  patched (the ranking filters a fighter out for player 1 too; the recon found other things first).
- Two X4 (`play` with both clients, the patched scripts on both, player 2 in the fight): 12,641 ticks, 0 desync
  ticks, the seven census records equal (`census_record_diff.py`); `HOSTILE_SETUP` on both clients named player 2
  as the one who controls player 2's ship (`pilots=2 near_player=<player 2>`, `occupied=` player 1's ship).

### Turrets of players 2..N (built 25 Nov, after rk14)

Asked: do turrets work for player 2? The test (two X4 on one PC, `play`, a session where both players fly a Teladi
bomber with four turrets, `ship_tel_m_bomber_01_b_macro`): player 2's ship is put 5 km to the right of player 1's
(`slot_near`); each ship gets two pilotless Xenon fighters, TA 700 m ahead and TB 900 m ahead and 600 m to the right
(`friendly` with a hull floor of 20 %, so they stay), a Xenon terraformer 3.5 km ahead, and at the end two piloted
Xenon fighters 2.5 km ahead (`hostile`). Every 20 s both players set all their turrets through the replayed UI
(`turrets_mode`, `turrets_armed`). For "attack my current target" player 1 targets TA1, ten seconds later player 2's
TB2 (out of player 1's reach); player 2 targets TA2. `turret_watch` counts each slot ship's hits by target and weapon
kind (X4's `event_object_attacked_object` on the attacker: every hit is X4's own, on every client), `turret_look`
logs the turrets' modes and the defence computer's action. Player 1 is X4's own player, so its rows are the reference.

| mode (20 s each)            | player 1, before | player 2, before | player 1, after | player 2, after |
|-----------------------------|------------------|------------------|-----------------|-----------------|
| attack enemies              | TA1 9            | none             | TA1 9           | TA2 14, TC2 3   |
| hold fire (turrets unarmed) | none             | none             | none            | none            |
| defend, nobody attacking    | none             | none             | none            | none            |
| attack capital ships        | none             | none             | none            | none            |
| attack fighters             | TA1 8            | none             | TA1 8           | TA2 10          |
| attack my current target    | TA1 6            | none             | TA1 6           | none (open)     |
| missile defence             | none             | none             | none            | none            |
| mining                      | none             | none             | none            | none            |
| defend, two Xenon attacking | none, 16         | none             | 3, none         | 16, 14          |

Hits per target in the phase, all by turrets ("before": the stock gate rk14; "after": this branch; two numbers: two
runs). The terraformer is beyond the bombers' turrets for both players, the fixture has no missiles and nothing to
mine, and the piloted Xenon chose player 1's ship in some runs only.

Why player 2's turrets never fired: X4 runs a ship's turrets through the script of its defence computer (the
"defence" post, `aiscripts/fight.attack.object.medium` / `capital`), which attacks only while
`this.ship.assignedpilot` exists; it also reads `player.occupiedship` (mining, the weapons left to the player),
`player.target`, and listens for `event_player_changed_target`. A player 2..N's own ship holds its player as its
pilot only inside that player's scope, and the computer's frames ran outside every scope: player 2's defence
computer stood by in every mode. Two changes, both on by default:

- **The scripts aboard a player's ship run as that player** (`players/missions/mission_owners.h`, part of
  `native_gate_missions_per_player_ai_frames`): an AI frame whose entity is within four parent steps of the ship a
  slot 2..N player is seated in (not on foot) runs in that slot's scope, as player 1's own ship's scripts run as
  player 1. The last field of the missions row's `ai=` counts these frames. Player 2's defence computer now attacks,
  takes its targets as player 1's does, and in "attack my current target" hears player 2's own target changes and
  hands player 2's target to the turrets (`set_turret_targets`), as player 1's hands player 1's.
- **"Attack my current target" picks that player's target** (`players/slots/turret_assist.h`, `native_gate_turret_assist`,
  stop 239): the turret's target in that mode is set by X4's native weapon-mode update (0x4ef380, mode 13), which asks
  for X4's own player's soft target outside every scope, so player 2's turrets took player 1's target (a run with the
  first change only: player 2's turrets hit TA2 once player 1 targeted TA2, while player 2 had TB2 targeted). That
  call now answers slot k's soft target for a turret on slot k's seated ship (also on foot from that seat), X4's answer
  otherwise. Status `TURRET_ASSIST` (`slots=` the answers per slot 2..8).

Still open: in "attack my current target" player 2's turrets do not fire at player 2's own target. Measured in the
after run: their shoot controllers hold that target as player 1's hold player 1's (a diagnostic build: of 62 updates
47 held TA2, 11 none, 4 without a controller; player 1's 65: 49, 8, 4, 4 others; the same controller class, every
turret activated), the defence computer ran the same steps for both players, and yet no shot hit. What else in X4's
weapon code takes X4's own player there is not found yet (the shoot decision 0x816d20 asks it only about the ship
the weapon is on).

Attack credit and effects: the hits of player 2's turrets are posted on player 2 as X4 posts player 1's
(`PILOT_FIRE_STATUS ... owner=35 slots=0/35/...`, before `0/0` and `0/1`), and the effect cull keeps the effects of player 2's
ship (`REGION_CAMERA effect_policy=` own 1,562 before, 2,481 to 2,538 after, same layout). The sound of player 2's
turrets was not listened to. Determinism: every run (two before, five after, two of them diagnostic builds) 6,341
ticks, 0 desync ticks, the census at 1800, 3600 and 5400 equal on both clients (`census_record_diff.py`), no error rows.

Also open: missile defence and mining not exercised (no missiles, no asteroids in the fixture); a player 2..N on
foot aboard its ship: its turret scripts run outside its scope again (its turrets stand by); the Linux gate has no
twin (a mixed session leaves `native_gate_turret_assist` off).

Test ops (in a slot's plan, `native_gate_ui_replay_script`): `turret_watch` and `turret_look` (MD `TurretWatch`,
`TurretLook`; rows `TURRET_WATCH`, `TURRET_LOOK`), `slot_near` (MD `SlotNear`, row `SLOT_NEAR`), and `friendly` takes
a sideways offset as its thirteenth field.

### A cover (disguise) and the Envoy's cloak for every player (built 25 Nov, after rk14)

The Terran story's disguise and the Envoy's cloak are X4's cover and ship stance. A ship (and the player in its pilot
seat) can wear another faction's identity: every relation test reads the cover faction then, so the factions at peace
with it leave the ship alone and those at war with it attack it. X4 has two ways to put one on:

- **The cover ability** (`md/cover.xml`'s RegisterCoverAbility; the Terran story's `story_yaki.xml` and
  `story_terraforming.xml` give it to a ship): the player switches it on and off with the cover key (Toggle Cover) or
  the docked menu's Enable Cover button (some ships may take any faction's: the menu's dropdown). The cover manager
  blows a worn cover when the ship is attacked, attacks, or is told to lose it (an attacker that saw it, a police scan,
  an inspection): "Cover exposed", the attacked faction hostile, a 30 s cooldown (again with every attack while
  exposed), then "Cover available".
- **The scripted cover** (`md/cover.xml`'s TriggerCover): what stories put on a ship, and what an envoy ship's own
  order (VisitStations, the diplomacy's envoy ships) puts on itself in each sector it enters. The player aboard such a
  player-owned ship wears it too ("Cover activated: <faction>"), until the ship loses it ("Cover deactivated").

The Envoy (an M ship of the Envoy DLC) also has a cloak stance (radar cloak, no boost or guns), switched by the stance
key or the docked menu's stance dropdown.

Before (rk14), in every session: the cover and stance keys were refused for every player and the docked menu's cover
button, cover dropdown and stance dropdown were refused by the UI guard, so nobody, player 1 included, could put a
cover on or switch the cloak. For player 2 also: its docked menu and HUD read player 1's cover data; the cover manager,
which no player owns, blew a player 2's cover with player 1's lines (player 1's cover taken off, the cooldown on
player 1, the voice on player 1's PC); and the scripted cover's lines named player 1 only (a player 2 aboard got no
cover and kept one after the ship lost it; its lines were said on player 1's PC).

Now (`native_gate_cover_slots`, on by default; `players/slots/cover_slots.h`, `native_gate_player_cover_manager.xml`):

- **The keys** ride the input record; their replay runs X4's own key handling for the player who pressed them, on
  every PC at the same tick; the key's notice ("Cover activated", "deactivated", "unavailable") shows on that
  player's PC only.
- **The docked menu's** cover button and dropdown and stance dropdown are replayed calls of that player.
- **Player 2..N's own PC** reads its own player's cover: the menu's Enable/Disable Cover button and its cooldown, the
  HUD's "Cover active as" line, the player's name in the cover colour.
- **The cover manager** takes the cover off the player whose ship it is, puts that player's cooldown on, makes the
  attacked faction hostile, and says "Cover exposed" and later "Cover available" on that player's PC (each player
  2..N has a small script of its own, `md/x4lan_cover_p<k>.xml`, whose lines run as that player).
- **The scripted cover** gives every player aboard what player 1 aboard gets, its lines on its own PC.
- **A player in a docked ship's seat** is the ship's pilot inside its own scope, as X4's own player is (the cover a
  docked player 2 put on went to the ship only before).

Live (25 Nov, rk10's continue at 10.2 min, one X4 per run: `play --solo 1` and `--solo 2` of the same session and
plan, the final build; player 2 sits in its fighter docked on a pad, player 1 in its fighter in space; the Yaki cover
ability given to both by the story's debug cue):

- **Before (rk14's module set, X4's own manager), player 2:** the cover key and the stance key refused (`result=0`);
  client 2's docked menu read no ability for its ship (`ability=- coverable=false`, player 1's table), its button
  put nothing on; two Xenon fighters spawned 2.5 km away in Matrix #9 attacked 1.1 s after they came.
- **Now, the same rows for both players:** a scripted Argon cover (`cover_trigger`) covers ship and player, "Cover
  activated: Argon Federation" on that player's PC, the menu and HUD there read `cover=argon covered=true`; told to
  lose it: both off, "Cover deactivated". The key: on (notice "Cover activated", ship and player Yaki, the HUD's
  cover), off (notice state 0x14), on again. Among the Xenon (put in Matrix #9 with the cover on): not attacked for
  60 s, attacked 8 to 9 s after the ship was told it was scanned (`cover_blow`); "Cover exposed" on that player's PC,
  the menu's button refused during the cooldown (`can=false`), the cooldown extended by the hits, "Cover available"
  at its end (player 2 at 1397.5 s, player 1 at 1398.1 s: the two cues' own 1 s checks). The docked menu's button
  put the Yaki cover on (`last=yaki`) and took it off. The stance key on a fighter without stances: nothing, for
  both.
- Before the docked-seat fix, player 2 (docked) got the key's cover on its ship only (`key=0yn`: its ship's pilot was
  nobody in its scope) and could not take it off; player 1's rows were the ones above.
- Two X4 (`play` with both clients of the same continue: player 1 with the key where it was, player 2 with the
  scripted cover, the key, among the Xenon, the blow and the button): 7,241 ticks, 0 desync ticks, the four census
  records equal (`census_record_diff.py`), both clients' `cover_look` rows equal; each client's menu and HUD read its
  own player's cover at the same tick (client 1 `cover=yaki` while client 2 read `cover=argon`); player 2's lines were
  owned by slot 2 on both clients (`owner=2 scope=2`), player 1's by slot 1. Player 1's cover, put on where its ship
  was, was blown by a nearby ship told of it 1.2 s later (no scan), at the same tick in every run of this session;
  player 2, docked elsewhere, was not in that place.

Script ops (in a slot's plan): `cover_look` (a slot's cover as the simulation holds it), `cover_ui` (this PC's menu
and HUD reading), `cover_button [FACTION]`, `cover_key`, `stance_key`, `stance_set STANCE`, `cover_blow SLOT
[SCANNED]` (MD `CoverBlow`: the ship told to lose its cover), `cover_trigger SLOT FACTION` (MD `CoverTrigger`: a
scripted cover); `native_gate_plot_debug` code 2000 more than the yaki plot's first gives the ship the Yaki cover
ability as the story does (`DEBUG_New_Cover_Ability`; player 1: 2101, player 2's copy: 2202 in the rk10 continue).

Not covered (open): the diplomacy menu itself (agents, choosing their envoy ships, the operations) is refused by the
UI guard for every player as before (`StartDiplomacyActionOperation`, `SetAgentDiplomacyShip`,
`SetDiplomacyEventOperationAgent`, `SetDiplomacyEventOperationOption`, `AbortActiveDiplomacyActionOperation`): it needs
a replay family of its own; the manager's "Cover available" hint when a player takes control of a coverable ship plays
once per game for whoever does first (a one-time cue of the stock script); the Envoy's cloak was not run live (no Envoy
in the test saves; the stance key and dropdown were run on a ship without stances, where nothing happens for either
player).

### The weapon panel's colours (built 25 Nov, after rk15)

Player 2 reported with rk15 (a fighter, in the game continued from rk9's save) that the HUD weapon panel's selected
weapons and their bars were grey, where stock shows them blue. X4's panel (`ui/core/lua/crosshair handling.lua`,
`updateWeaponPanel`) colours each weapon's icon, its heat or reload bar and its clip bar by one flag of
`GetWeaponDetails3`: active (in the ship's active weapon group) is the blue weapon colour, inactive the grey one. X4
takes that flag from the weapon's shoot controller: yes only for its player controller classes, which it gives the
weapons of a player's ship when they come into the active group. In a session every player's guns of the active group
carry the gate's own controller instead (the lease that fires them from the replayed trigger on every PC,
`players/slots/pilot_fire.h`, a default since 1 Nov), and the other weapons none: X4 answered "inactive" for every weapon of
every player, player 1 included. None of the merges after rk9 changes this (the aim presentation, the turrets, the
cover, the travel drive, the HUD zone, the throttle, the combat AI); the target lead mark's range (the aim's controller
answers) does not enter the panel's colours either.

Now (`native_gate_hud_weapons`, a default; stop 248): the five weapon readers of the HUD ask X4's test as before, and
for a "no" under any controller but X4's player one they answer X4's own group rule: active when the weapon is in the
active primary (secondary) group of the ship the HUD shows. On every PC for the player it presents (players 1 to 8);
the simulation, the lease and the shots are unchanged. Status `HUD_WEAPONS` (`answered=` primary/secondary, `slots=`
per slot 1..8). The script op `hud_weapons` logs what the panel reads (`p<i>=<active>/<mode>/<damage>/<heat>/<reload>`).

Measured (25 Nov, one X4, `play --solo K`, the rk9 save continued by `x4ls continue`; a scripted burst from tick 400
to 460; `hud_weapons` rows at 140, 290, 470, 515, 600):

| run                              | the panel reads (each of the fighter's three guns)  | on screen                         |
|----------------------------------|-----------------------------------------------------|-----------------------------------|
| player 2, rk15 gate              | active 0, mode 1 (heat), 7 % heat after the burst   | icons and bars grey               |
| player 1, rk15 gate              | active 0                                            | icons and bars grey               |
| player 2, rk9's own session      | (rk9's probe has no look op)                        | icons and bars grey, as in rk15   |
| player 2, this branch            | active 1 at every row; `HUD_WEAPONS ... answered=3657/0 slots=0/3657/...` | icons, bars and their dots blue |
| player 1, this branch            | active 1 at every row; `answered=3621/0 slots=3621/...` | icons, bars and their dots blue |

So the grey panel was there in rk9 too (rk9's kit session played back as player 2), and for player 1 in every
session. The heat, the reload, the clip reload, the stance block and the shots are as before; during the burst the
icons dim as X4 dims a weapon whose clip reloads. Not run: two PCs (the change is presentation only: nothing the census
reads), missiles in the secondary panel (the fighter has none), a group change by key while the panel is shown.

## Release check: before a build goes to the players (built 25 Nov; one, two and three clients on one PC)

Release rk15 passed the suite and the scripted two-client sync checks, and still regressed in real play: the game ran
at 0.6x real time on the laptop host (0.8x with rk8), the starting mission's offer was missing from the mission list,
Shift+A did nothing after a continue, and more. Those checks never measured the pace, never looked at a player's own
mission manager and never played a mission through. `tools/dev/release_check.py` does, on this PC, and prints PASS or
FAIL per check with the rows that decided it (exit code 0 all passed, 1 a check failed, 2 a run did not work):

```
# the candidate against rk9 on the same continued game and the same scripted flight (one X4 for player 1, then 2)
python tools/dev/release_check.py perf --candidate <rk15>/native/x4lan_gate_64.dll \
    --baseline <p2all>/.local/try/build-all10/x4lan_gate_64.dll@3fb2dc25 \
    --save <rk9-save>/c3-t18000.xml.gz --session <rk9-save>/session.json --recipe <rk9-save>/overlay \
    --solo 1 --minutes 6 --repeat 2 --locks [--ablate new]
# each player's mission manager on the same continued game (14 minutes: the Terran story offers by its timer)
python tools/dev/release_check.py missions --gate-dll <dll> --save ... --session ... --recipe ... --locks
# every player on the Terran cadet start flies its first chapter (a new session, captured once per player count)
python tools/dev/release_check.py satellite --gate-dll <dll> --players 2 --locks
python tools/dev/release_check.py satellite --gate-dll <dll> --players 3 --locks
# the same through a person's save and its continue (before any approach), and a second save and continue on the way
python tools/dev/release_check.py satellite --gate-dll <dll> --players 2 --locks --continue-at 1500 --second-continue-at 9000
# the same on the session a hosted game of the cadet start made (the Host form's Start, x4ls host --base-start)
python tools/dev/release_check.py satellite --gate-dll <dll> --players 2 --locks \
    --hosted <kit>/sessions/host-x4ep1_gamestart_terran1-2p-coop-<dll8>-n
# the Terran story as a person plays it, player 2 and then player 1 (one run each, factions, 150 ms): the cadet
# mission, the flight to a Terran sector, the story's offer taken, its first chapter; a ledger of each step
python tools/dev/release_check.py story --gate-dll <dll> --players 2 --slots 2,1 --locks
python tools/dev/release_check.py story --gate-dll <dll> --players 3 --slots 3 --locks
# the chat's death lines: player 2 and player 1 killed by Xenon fighters, player 2 by the Tide in Avarice I
python tools/dev/release_check.py death --gate-dll <dll> --players 2 --locks
# what player 2 and player 3 see of fixed spots against player 1's view (pictures, render statistics, audio)
python tools/dev/release_check.py render --gate-dll <dll> --locks [--session2 <2p cadet session> --session3 <3p>]
# all four; and the verdicts again from finished runs (no X4)
python tools/dev/release_check.py all --candidate <dll> --baseline <dll>@<commit> --save ... --session ... --recipe ... --locks
python tools/dev/release_check.py report perf|missions|satellite|story RUN [RUN ...] [--slot K]
python tools/dev/release_check.py perf-logs BASE_CLIENT.log CAND_CLIENT.log [--base-run RUN --cand-run RUN]
```

- **The Terran story** (`story`, 1 Dec, the user after 0.24: "an automated test that gets as far as I did"). The
  player under test plays, by its own inputs and X4's autopilot: the cadet's first chapter (`rc_drive`), the rest of
  the cadet mission (the mission bot: the distress call's fight; `god` keeps every player alive, nothing else is
  cheated), the flight to a Terran sector (op `go`, `--to-sector`, default the Asteroid Belt beside Mars: the stock
  offer comes at the entry into a Terran sector the player may enter), the offer "Defenders of Sol" awaited in its
  own lists and accepted (`rc_accept`), Comm on the escorted transport as the interact menu's Comm button does it
  (`rc_comm`: its pilot answers; closed after 10 s), then the story's first chapter (the bot). One chain (core `chain`), each
  step begun when the one before it ended. Every client looks every 10 s (`rc_offers`, `rc_look`, `rc_where`: the
  sector, whether its map knows it). Steps judged: cadet M1, cadet M2, travel, sector known, offer shown, offer for its
  player only (no other client lists it), accepted (its own mission on its client only), comm (the pilot's
  conversation started by MD on every client, no refusal row), objective (the mission's
  objective moves on its client), Terran story M3 (Ch1 escort done), in sync (census). Each run's steps go into
  `.local/release-check/story-ledger.json` (per players, slot and mode: the last run's steps and every run's line).
  `all` runs it after satellite (`--skip-checks story` leaves it out). `--save <run>/saves/milestones/terran_cadet-M2-slotK.xml.gz`
  continues a save of the cadet mission's end (a person's game) and plays the chain from the flight on (M1, M2 n/a).
  The identity step `faction` gives a slot faction the free licences its standings hold in every factions session,
  a continued one too: a game saved before the fix gets its Terran licences at the continue.
- **Where it runs.** Windowed clients with disposable profiles (`x4ls play --close-when-over --never-focus`), on
  `--display 3` (default), lanes `C:/x4ls-lanes-relcheck` (default), below normal priority. `--locks` follows
  `C:/x4ls-locks/PROFILES.txt`: one `--solo` X4 takes a free slot (x4-b, x4-a, then x4-d, x4-c; client K on that
  slot's first profile), two clients a whole pair (x4-a + x4-b on 45855/45856, or x4-c + x4-d on 45850/45851), three
  x4-a, x4-b and x4-c (45855 to 45857); a run of several clients queues in `want-both.txt` only while it waits, and
  leaves the queue once it holds its slots. `--lock-slots a,b` limits a run to some slots. While `USER-PLAYING.txt`
  exists no X4 starts at all; with `--beside-user` (only when the coordinator has opened them) x4-a and x4-b may be
  taken, one `--solo` X4 or the pair, while x4-c and x4-d stay closed and no three-client run starts. A capture (`x4ls new-session`) waits for any other X4 on the capture profile 45841 and
  holds `C:/x4ls-locks/capture-45841` meanwhile. Without `--locks` give `--first-profile`. While a `*-RECORDING.txt` file is in `C:/x4ls-locks` (a video being
  recorded) no run starts, nor while the latest `UPDATE` note about the showcase in `PROFILES.txt` says PRIORITY and not
  DONE (its one-turn takes), nor from a note with `PRIORITY (user)` until a later one says `showcase PRIORITY lifted`,
  that exact phrase (29 Nov: a "NOT lifted", or another rule's "LIFTED", ends nothing). Quoted text in a note counts
  for neither (a PRIORITY note that quotes its DONE words). `--during-priority` is for a run the showcase asks for: it
  may start under the user's PRIORITY, not during a showcase turn. A file `.local/release-check/PAUSE` in this checkout holds every
  new run of it (the one in progress goes on) until it is removed: the slots go to another agent's runs meanwhile.
  A paused pair run keeps its line in `want-both.txt`: at the head it stands right behind the next line (that run goes
  first), and once the pause is lifted it is at the head again (27 Nov: the pause took the line out, and the run came
  back at the end of the queue).
- **Render parity** (`render`, `tools/dev/render_parity.py`, 1 Dec). The user's player 2 saw a slightly darker scene,
  ships not lit as they should be, less detail that grew up close and quieter weapons of other ships. The check plays
  the same spots three times on the cadet start, music volume 0 on every client and the HUD off: run A with player 1
  as the viewer (players 2..N 60 km to the side in the same sector), run B with player 2 at the same spots and poses on
  the same ticks and player 1 60 km away, run C with player 3 (`--solo 3` of a three-player session inside the same
  pair turn; `--three-clients` for three X4 on x4-a, x4-b, x4-d), and with `--runs A,B,R,C` a control run R (run A
  again: what differs between two p1-views is the runs' own noise; every measure's noise is then at least twice its
  control difference, and the control's own rows are reported as a check). Spots: open space in front of the trade station
  IDJ-703, inside Sol's asteroid belt (Asteroid Belt sector SBC-161 at y -70 km: the region asteroidbelt_main with its
  fog, nebula and asteroid fields), beside a Terran carrier made for the test (no pilot, at rest), a battle of Terran
  and Xenon fighters ahead (the viewer's hull floored at 60%), on foot on a pad of IDJ-703. Each spot: the ship put by
  `goto_obj` (the test placement, looking at its reference) and stopped, readings every second (op `rp_look`: the
  viewer's pose and X4's own render statistics, `gate.render_stats`, diagnostics/census/render_stats.h, read only), two shots of
  three frames of every client's window by the showcase's capture path (ffmpeg gfxcapture of the window on display 3),
  the audio level of every client's process from the Windows session meter (`tools/dev/audio_meter.py`; it reads the
  game's stream before the session's mute, so the muted test clients are measured). The report compares p2-view
  (run B, client 2) and p3-view (run C, client 3) with p1-view (run A, client 1) per spot: picture metrics
  (luminance mean, contrast, p5/p50/p95, dark and bright shares, the middle's light and detail, the detail of the whole
  picture), X4's render statistics (the LOD pick, the draw entry, the render queue's nodes, bodies queued, the zones'
  render helper, the field render pass, effects tried, culled and made: X4 clears them every frame, so they are read
  from outside each client's process a few hundred times a second, `tools/dev/render_stats_sampler.py`, read only;
  per spot the samples' mean and each second's maximum), the asteroids within 20 km of the viewer's ship (op
  `rp_field`) and the audio in dB; a
  difference beyond its noise (`render_parity.NOISE`: a floor, a share of the value, doubled in the battle, and three
  times the metric's spread inside each run) is a row, and the check FAILS on any row; a viewer's pose that differs
  between the runs is a row too (the setup failed). Results: `.local/render-parity/results/render-<time>/` (report.txt,
  rows.json, run-A/B/C.json with every reading, shots/, pairs/ with the two views side by side over their difference).
  `render_parity.py report <results>` gives the verdict again without X4. Each X4 starts only with 12 GB free right
  before it (the launcher's `X4LS_LAUNCH_MIN_FREE_GB`). Since 2 Dec: music, speech and interface volume 0 on every
  client (each player's story calls and chimes come at its own moments); a sixth spot, the duet (the battle with every
  other player 100 m beside the viewer, each client's level against client 1's at the same moments); at every reading
  a census of the voices X4 plays (`gate.sound_census`, op `rp_sound`: name, gain, distance, curve, filter; the report
  lists the loudest per spot and compares the class volumes); `--runs S1,SR,S2` plays player 1, player 1 again and
  player 2 of a two-player session as the only X4 on x4-d (`--solo`, no pair turn), "What players 2..N hear" below.
- **Asteroid fields around every player: ON by default since 4 Dec** (2 Dec, determinism/attention/region_camera.h;
  `native_gate_region_camera='sim'`, `native_gate_field_fill='views'`, `native_gate_field_stores=true`). The first
  render parity run (render-20261201-223650) found player 2 at the belt spot with 0 asteroid objects within 20 km
  against player 1's 7, and runs A and R (player 1 to the belt) parted at tick 1052. X4 keeps one region store, a
  window of cells around one camera (view point 1's stand-in), and its region pass read that camera's sector,
  cluster and position from the published view caches. 'sim' takes them from the simulation (and EffectField's
  distance of player 1 to its random point), 'views' makes field objects near every player and keeps what is near
  any of them, field_stores gives every further player a region store of X4's own generated around its ship by the
  same pass (a cell two stores hold is generated once, by the first). Live 2 Dec, all three on (render parity
  A,B,R,C at 150 ms, render-20261202-113014-fields): player 2 (run B) and player 3 (run C) at the belt have 7
  asteroid objects within 20 km like player 1 (was 0), B census equal at 1800 and 3600, B and C in sync; BUT the
  belt is no longer drawn for them: player 2's and player 3's picture there is stars only (lum 2.4 against player
  1's 9.9; on 1 Dec it was 9.9 with the same rocks and dust as player 1's), field pass 6 and 10 per frame against
  86 (1 Dec: 33 and 27); and runs A and R still part at tick 1052, now on every tick after it (1 Dec: that tick,
  then from 3600). So the defaults stay 'view', 'view' and off. Why the belt was not drawn (found the same day):
  render parity puts the other players 60 km to the viewer's side in the same sector, so on 1 Dec X4's one store
  (around player 1) held the belt's big cells near player 2 (the dust and big rocks it drew) but none of the small
  asteroid cells. X4's store unload (0xeeb530, at a new holder) resets its own entries and then empties the one
  active list (the manager's +0xa0) that every store's entries are on; in run B player 2's store made the belt at
  tick 1000 and X4's store unloaded at 1005 when player 1 came into that cluster, so player 2's entries left the
  list for good (the generation adds an entry only when it gets its zone): 164 cells a frame against 379 in run A,
  where player 2 moved second, and nothing of player 2's store filled or drawn. The render pass (0xeeb650) walks that
  one list for every client, so no per-client render change is needed: field_stores now lists the extra stores'
  zoned entries again after X4's pass (status relisted=; a3ea1a13). The tick-1052 split is the same two belt
  asteroids made at tick 1051 on client 2 and 1052 on client 1 (census 3600: U::Asteroid 80041b0c../80041b96..
  against 80041c2d../80041c54.., the keys of 1 Dec) with the pass's inputs equal (region_sim moved 0, TEMPZONE
  other_same 6 on both; 1 Dec 133 against 6); with the stores client 1 also counts one more created identity, two
  runtime IDs and three REGION_RNG draws from between 1040 and 1100. Its next candidate, region_sim (armed with
  region 'sim'): 0xee7290 (an entry's generation) reads its cell zone's published view cache twice, flag 0x10000 at
  the bank's +0x11c (0xee799f: connected, then the cached parents to its sector, the entry reset when that is not the
  pass's; not published: kept untested) and flag 0x40000 (0xee7df4: removed, no generation); two jumps answer both
  from the simulation (determinism/navigation/tempzone_order.h tz_live_sector: attached to its sector and not destroyed; not
  attached is X4's untested), status region_sim ...,zones:N/calls where X4's answer would have differed. Both wait
  for a live render parity run (`render_parity.py run --set
  native_gate_region_camera='sim' --set native_gate_field_fill='views' --set native_gate_field_stores=true`;
  `X4LS_PLAY_GAME=C:/x4-900-pinned` for the pinned 9.00 install). The 9.00 addresses of this work are one table,
  `RC_FA_TABLE` in determinism/attention/region_camera.h.
  Live 4 Dec (the user's 3 Dec report: asteroids missing for players 2..N in belts and in Getsu Fune; `action_tests.py
  run getsu`, two X4 of the 9.00 hotfix build on one PC, 150 ms round trip, 0.83x real time, the three options on):
  player 2 put inside Getsu Fune's region (region_cluster_48_sector_001) with player 1 in Mars, then player 1 at the
  same spot and pose after player 2 had gone back to Mars. Player 2's screen showed the asteroids and the dust there,
  and player 1's later picture from the same pose showed the same rocks in the same places; both clients in sync over
  all 5,634 ticks (world, records and inputs; 3 captures of the whole world). So the three options are the defaults
  now. Not run again: render parity's Sol belt spot and its A/R pair (the tick-1052 split of 2 Dec). Getsu Fune's
  region has asteroid, debris, object and volumetric fog fields only (no effect or cloud field), so its "effects" are
  the fog of these stores and the audio region's ambient sound; EffectField and VolumetricCloudField elsewhere still
  take player 1's sector and distance.
- **Disk.** No run starts with less than 8 GB free on the drive (`--min-free-gb`; it waits before taking its
  slots). After its verdict a run keeps `release-check-report.txt` (the verdict), the census records
  (`x4lan-census-*.txt`), the crash notes and the relay's summaries; its raw X4 logs, saves and relay journals are
  removed (`--keep-logs` keeps them, for a diagnosis). A perf run keeps its profile (`release-check-profile.json`),
  which `report perf` reads when the logs are gone.
- **One run per tree.** A checked-out tree has one launcher session state: a second `x4ls play` from it stops the
  first run's session (its X4 exit with code 15). Runs of one tree wait for each other (`.local/release-check/tree-locks`).
- **Never run the Python suite in a tree whose session is live.** The launcher tests stop the session recorded in
  that tree's `.local/x4ls/session.json`, and every X4 of it exits with code 15 at the same moment, without a crash
  note (25 Nov). A run does not start while a `unittest`/`pytest` process runs from its tree (it waits, and after 30
  minutes refuses).
- **A baseline is its own release.** `DLL@COMMIT` exports that commit's tree once into
  `.local/release-check/repos/<commit>` (`git archive`); the baseline's sessions, overlays, probe and defaults are
  built by its own launcher, except the release check's own ops (the `X4LAN_RELEASE_CHECK` block of
  `native_gate_ui_replay_core.lua`, with its dispatch hook in a core of before it): they come from this checkout in
  every tree, so every release is driven by the same harness. A DLL without `@COMMIT` runs from this checkout. rk8
  (c9478008) has no `x4ls continue`, so it can
  be a baseline only of a new session, not of a continued save.
- **perf.** The same save is continued by each build's own `x4ls continue` with `native_gate_probe_profile=true` and
  `native_gate_frame_timing=true`, and every build plays the same plan (each minute: throttle up, the travel drive on
  for 15 s, a yaw turn, the guns fired ahead). From 29 Nov the perf plan actually turns: its yaw used the range 0xd,
  which turns nothing, and now uses the stock yaw range 1 (`YAW_AXIS`). Figures before and after that are not
  comparable; every perf run measures its baselines in the same turn with the same plan, so a run re-baselines all of
  them together. Measured from tick 600: per tick, the simulation thread's frame and
  the gate's pre-step work (`FRAME_TIMING sim_us + pre_us`); per render-only frame, its period (`rframe_us`); per
  shown frame, the time between frames on screen (`shown_us` = 1 / (ticks per second x frames drawn per tick), the
  frames being the step's own plus RENDER_DISPLAY's `render_frames`: render-only and midstep frames); ticks
  per second from the relay's `released_at` stamps (X4's own log stamps are game time, paced, and useless for this).
  The per render-only frame figure decides only when both builds drew about as many render-only frames (at least 500
  each in the window and within a factor of 2): a build with a midstep frame in every step has few left, those of the
  steps that leave room, another sample than the baseline's (27 Nov, rk21: 4,600 and 2,100 against 1,200 and 50, a
  "+96%" from 50 frames while the build showed 37% more frames); then the per shown frame figure decides.
  Baselines can be named (`--baseline rk20=DLL@COMMIT`), and a measure can be judged against one of them only
  (`--judge MEASURE[,MEASURE...]=NAME`; against the other baselines it is reported as `info`). `--rule rk22` is the
  rk22 release's judging (the coordinator, 28 Nov): ticks per second, processor time per tick and the per tick time
  against rk20, the last release without the midstep frame; the per shown frame time against rk21, the first with it;
  each with the usual 10%. `report perf` takes the same (`candidate=RUN rk21=RUN rk20=RUN --rule rk22`).
  The shown frames decide against rk21 only where rk21 itself ran at 95% of the tick rate or more (the coordinator,
  28 Nov): below that the game is behind, rk21's midstep gives its frames up by design (game speed before extra
  frames), the row says `info` with rk21's pace, and the speed against rk20 decides alone (the rk9 save solo: rk21 at
  27.7 of 30 ticks/s). The tick rate is the run overlay's `native_gate_tick_hz` with the session defaults.
  A perf measurement counts only with no other X4 on the PC: a run waits up to 10 min for other X4.exe to end and then
  refuses, the processor samples name every other X4 every 5 s, and a run another X4 ran beside in its measured window
  does not count (a `FAIL a PC without other X4` row, exit 2; `--beside-other-x4` reports it only). Hold every slot
  other runs may use: a solo perf takes x4-a, x4-b and x4-d together (28 Nov: rk22's first solo series ran beside a
  pair and a third X4 of another tree and was void).
  Also measured: the processor time per tick of all of X4's threads (sampled every 5 s against the relay's tick: the measure
  the other programs on the PC disturb least). FAIL when the candidate is more than 10% slower than a baseline in any
  of these. A run without timing rows (its X4 never reached the session) stops the series. Then the largest differences:
  every timing field of every status row (the means of the levels, the per-tick rates of the cumulative ones such as
  `MASS_TRAFFIC total_wait_us`), and every counter's rate per tick (what a module does more often: e.g. `PILOT_INPUTS
  eye.2`, the eye poses per tick). The new per-frame modules (HUD zone, aim presentation, own throttle, eye and walk
  camera, cutscene, transit) have no timers of their own, so `--ablate KEY,...` (or `new`: the session keys added since
  rk9) runs the candidate again with each one off; the difference is that module's own cost. `--sample-ms N` adds the
  MoveWorker sampler (`tools/dev/census_profile.py --against` reads it). Repeat runs (`--repeat`) interleave the
  builds, so the load of other X4 on the PC falls on both; the `--ablate` runs come in the first round only
  (`--ablate-repeat N` for more). The module costs are printed beside the largest run-to-run spread of a build that ran
  twice, and a cost inside that spread is marked so: on a PC other agents load, a module's cost below it is no cost
  that was measured.
- **perf on the laptop** (the second test PC: `tools/dev/laptop_run.py`, held by `C:/x4ls-locks/laptop`). `push --name
  N --commit C --dll DLL --save DIR` puts a git archive of C, the DLL and the save folder into `C:\x4mp\N` (sha256
  checked, a venv with psutil for the processor samples); `perf --name N --solo 1` (or no `--solo`: every client of the
  session) runs `release_check.py perf` there from a one-off scheduled task in the user's session (priority 4, as a
  shell-started run here; no stop on battery), with the laptop's profiles 45850/45851 and `--keep-logs` (nothing is
  deleted there), waits, and fetches the run folders and the samplers (processor clock, GPU, each X4's memory) into
  `.local/laptop-runs/N/<job>`; `state` reports power, plan, clocks, memory, programs and the user's idle time. Measured
  28 Nov (rk22 tree 7b4bb617, gate d9f637ad, rk9 save, the perf plan, 6 minutes, after a warm-up start; ASUS Zephyrus
  G14, Ryzen AI 9 HX 370, RTX 5080 laptop, on AC, Armoury Crate Turbo plan, best performance mode, 4.6 GHz effective):
  solo 24.4 ticks/s, per tick 40.7 ms, processor time per tick 47.9 ms, 1.00 frames per tick (the midstep skipped as
  behind in every step), 41 ms between shown frames; two clients 20.6 ticks/s, per tick 47.2 / 48.2 ms, processor time
  58.5 ms, 1.23 / 1.03 frames per tick, 39 / 47 ms between shown frames, in sync (0 mismatches, 6 census captures
  equal), at 1.7 GB of free memory (two X4 of 7 GB each; the laptop has 15 GB free with its own programs). This PC:
  solo 28.4 to 29.4 ticks/s at 33.4 to 34.9 ms per tick (rk22's own solo ran beside other X4), two clients 29.5 ticks/s
  at 32.0 / 32.7 ms (1b8ebb3d, the rk22 midstep rule). One laptop client holds a session on this save at about 24
  ticks/s (0.81x), two at 21 (0.69x).
- **Plain X4 against the mod on the laptop** (28 Nov; `laptop_run.py vanilla` and `perf --plan still`, the same world at
  rest: the rk9 continue's session save, both ships at rest; frames by PresentMon 2.6.0, the official GameTechDev build;
  X4's game clock read from its memory). Plain X4 runs from a game view with the seven official DLCs only (no x4_lan_lab,
  no x4online_menu, no gate: no x4lan module loaded, no `[X4LAN]` row) and loads the save by Continue: "Savegame signature
  verification failed", our factions' script values dropped, our player figures skipped, no dialog. Three runs: 102.6,
  104.7 and 106.2 fps, frame time 9.4 to 9.7 ms (p99 12.9 to 13.5), game time 1.000x real time, 5.0 cores (47 to 48 ms
  of processor time per frame) at 4.0 GHz. The mod (rk22 tree 7b4bb617, gate d9f637ad), two runs: 22.8 and 23.7 ticks/s
  = fps (one frame per tick: the midstep skipped as behind), frame time 43.9 and 42.1 ms, game time 0.76x and 0.79x,
  1.2 cores (51 to 52 ms per tick) at 4.6 GHz. Per frame both spend about the same processor time; plain X4 spreads it
  over five cores (the 22 JobThreads 2.0 cores, the Movement worker 0.93, Gravidar 0.57, MassTrafficUpdateTask 0.45,
  Pathing Manager 0.15), the mod's tick runs on about one: per tick (42 ms) the Movement worker uses 20.5 ms of processor
  time and waits the rest, the Pathing Manager 12.9 ms (the 30 pathing batches inline in order,
  `native_gate_travel_determinism`: 13.3 ms waited at the join), Gravidar 4.5 ms (the radar pass serialized before the
  pathing release, `native_gate_radar_serial`: 6.2 ms in the join's pre work), mass traffic joined 1.8 ms; the
  JobThreads idle. Gate rows per tick: FRAME_TIMING sim 38.8 ms + pre 3.1 (the probe 1.2); TRAVEL_DETERMINISM join pre 6.3
  (gravidar 6.2), wait 13.3 (head 1.0, span 12.0 of which the batch jobs 10.4, tail 0.3), post 1.7 (stamps); slot 10 1.3;
  MASS_TRAFFIC 1.8; the rest of the step, about 14 ms, has no row. Solo runs do not reproduce each other's census (three
  solo runs of rk21 on this PC differ at their first capture, tick 1800), so a determinism check across the PCs is one
  session with a client on each, not two solo runs.
- **missions** (each player's own client; the ops are `rc_look`, `rc_mm`, `rc_accept`, `rc_activate` in
  `native_gate_ui_replay_core.lua`, scoped like a person's menu): the mission manager opens (the map in its mission
  mode); every mission the client lists is that player's or nobody's (`gate.mpp_owner`), and every mission MD claimed
  for that player is listed, and the world's count equals the manager's (`UI_MISSIONS_STATE missions=`); the active
  mission, the one the HUD's mission panel reads in the presentation scope, is the player's own; the yellow objective
  is that mission's objective target (the HUD draws the manager's active mission; X4's guidance component is a
  guidance mission's, Plot course, and `none` otherwise, so a set guidance must point at the same target); the story offer
  (`--offer`, default "Defenders", the Terran story's first mission from `Story_Yaki_P<k>`) appears for that player and
  is accepted (`rc_accept` takes an offer of this player's or nobody's only: the lists show every player's offers),
  then listed as its mission. Offers of other players in a client's list are named as a note. Also in this run, the
  quick checks: Shift+A right after the continue (the look before and after the key, and `rc_state` every 3 ticks
  between them: with an active mission that has an objective target, the autopilot must fly; X4's own autopilot ends
  by itself at once within its approach distance, so it passes when it was on at any row: 27 Nov, player 1, the
  objective at 431 m, on 15 ticks and off with 6 m flown, in stock X4's own `move.autopilot`) and the HUD's speed number around a travel drive
  (`native_gate_own_throttle_rows=1`, no key held: within 2% of the simulated speed while that stays within 2% over
  ±10 ticks, within 10% while it changes by less than 1% a tick; three such rows in a row, or off rows in more than a
  tenth of the steady ones, FAIL).
- **satellite.** `x4ls new-session --base-start x4ep1_gamestart_terran1 --players N --start K=x4ep1_gamestart_terran1
  --omit K=world --story K` for K = 2..N (made once per player count in `.local/release-check/sessions/cadet-Np-*`;
  `--hosted DIR` takes a hosted game's session of the cadet start instead, refused unless every player 2..N has its
  own cadet story in it).
  Every player runs `rc_drive` every second, which plays chapter 1 of the cadet story by that player's own inputs:
  the story's mission made active as the mission manager does, Shift+A through the replayed input while the objective
  is away and the autopilot is off, the satellite launched by the ship menu's call at the deploy step, and at the
  repair step the get-up key, "Use Spacesuit", the suit put 12 m from the broken satellite, looking at it (the test
  placement of the mission tests: the suit's flight there is not part of the check), the satellite targeted and the
  repair laser fired straight ahead until the objective moves on. The run ends once every M1 is in on every client
  (two minutes later, for a census after it). PASS per player: `MILESTONE reached name=terran_cadet-M1-slot<k>` on
  every client; the player's speech (`SPEECH_START owner=k`) played on client k (`muted=0`) and muted on every other
  client; and the session in sync (no relay DESYNC, every common `WORLD_HASH` equal). `--continue-at T` goes through a
  continue (7 Dec: after a continue player 1's HUD led to player 2's satellite, and no check had continued a game): run A
  is the fresh session where nobody flies and slot 1 saves at T (`mp_save`), run B the continue of that save where every
  player flies the chapter; `--second-continue-at T2` saves again at T2 of run B and run C continues that. PASS adds, per
  continue: its `CONTINUE_ACTIVE` row the same on every client, player 1's active mission its own (`slot1=own`) and
  every player 2..N's own story mission back, and that run in sync. The missions checks above run on
  its rows too (the cadet mission listed, active and guided for its own player only).
- **Naming a split.** `satellite --census-every 300` takes the census every 300 ticks in one step (no spread), keeps
  the last 16 census records beside each client log and writes the digest's parts every tick (`DIGEST_PARTS`); the
  report then names the first tick whose parts differ and the objects `tools/dev/census_record_diff.py` finds, and
  `rc_ship` logs the ship the player left for the spacesuit every 10 ticks (speed, position, its pilot's AI command,
  its order queue, flight assist, autopilot). `--set` adds probe keys to the run, e.g. a watch and its movement
  controller every tick: `--set "native_gate_world_hash_watch={'<saved key>'}" --set
  "native_gate_world_controller_rows={first,last}"`. `--plan suit` plays only the get-up and "Use Spacesuit" for
  `--suit-slot` (default 1) at tick 600 and leaves the suit floating beside its ship, with ops every release has.
  A run whose settings the probe refused (`CONFIG_REFUSED`) fails with the probe's reason; the session's planned end
  (`STOP ... reason=1 restored=1`) is no stop.
- **Weapon panel and lead mark** (in the missions run, where the release tree has the read ops `hud_weapons` and
  `aim_look`; an older tree's plan leaves them out, since an unknown op refuses the whole plan): each player's panel
  shows the weapons of its active group as active (`GetWeaponDetails3`'s flag, what the panel colours by), next to
  player 1's; and one player after the other is put 1 km and then 10 km from the next player's ship with that ship as
  its target: in weapon range near, out of it far (`IsTargetInPlayerWeaponRange`), the aim assist state as player
  1's. Every player first stops its ship (X4's stop key, 450 ticks before the first placement): the placement keeps a
  ship's speed, and a ship still slowing from the travel drive was 2 to 3 km from its target 2 s after a 1 km placement
  (27 Nov, three players: out of the cadet fighter's 3.2 km for players 1 and 3, in it for player 2, by chance). The
  distance X4 measured at each look (`rc_state` right after it) is in the row. X4's own lead mark stays on screen out of range (an X instead of the circle, measured 25 Nov), so the range
  answer, not the mark's visibility, is what is compared.
- **Not covered (yet).** A scripted run is not a person: what a person sees is covered only where a row says it (the
  panel's drawn colours, the mark's shape, the mouse steering under the autopilot).

Run on rk15 (25 Nov, this PC with up to four other X4 running; `report` gives every verdict again from the run folders):

- **satellite, one X4 per player** (`--solo 2` of the two-player cadet session, `--solo 3` of the three-player one):
  both players flew chapter 1 by the driver: Shift+A to each objective (the satellite 4 km ahead, the missing
  satellite's place, the wingmate, the broken satellite 16 km out), the satellite launched at the deploy step, out in
  the suit, the repair laser, then `MILESTONE reached name=terran_cadet-M1-slot2` at tick 10,007 and
  `...-slot3` at 11,709 and their milestone saves; the cadet mission listed, active and with its objective for its own
  player only on each client; the story's lines owned by that player and played on its client. The first driver fired
  the laser from 40 m and the hull stayed at 20%: it reaches at 12 m (the driver now puts the suit there).
- **missions, rk9's save continued, two clients**: client 2's gate stopped at tick 2,811 (stop 79: `PATH_DETERMINISM
  stage=budget_owner`, the pathing manager's budget word changed under the gate, after a 1 s stall) and the relay
  dropped it (FAIL). Until then, on both clients: the mission manager opens (the map in its mission mode), each client
  lists only its own player's missions and nobody's (player 1's cadet mission "Essential Work" is hidden on client 2),
  every mission MD claimed for its player is listed, the world counts equal `UI_MISSIONS_STATE`, player 1's active
  mission is its own with its objective target, and Shift+A after the continue flies player 1 to it (player 2 had no
  active mission in that save: n/a). Player 2's own offers ("Shakedown", "In Need of Supplies") are in player 1's
  offer list too (noted). The Terran story's offer did not come for player 2 before its client stopped (14 minutes are
  needed). The HUD speed of player 2 fell 15% below the simulated speed for 9 ticks at the end of a travel drive stop
  and jumped back (137 shown at 162 m/s, tick 1,863: FAIL); player 1's stayed within 2%. Every client logged a
  first-chance exception caught by the gate at tick ~300 (`CRASH_FIRST_CHANCE_GATE at=x4lan_gate_64.dll+2efa4c`,
  named as a note).
- **perf, the 0.6x of the rk15 game** (`perf-logs` on the two-PC games' client logs, ticks 600 to 15,000; client 1 the
  laptop host, player 1; client 2 this PC, player 2; the same world in all three games, about 553,000 objects and
  10,090 pathing agents). Lockstep runs the same simulation on both PCs, so a cost that grew on one PC only is that
  PC's speed, not more work:

  | per tick (identical work on both PCs) | laptop rk8 | laptop rk9 | laptop rk15 | this PC rk9 | this PC rk15 |
  |---|---|---|---|---|---|
  | pathing pass (`TRAVEL_DETERMINISM pass_us`) | 9.8 ms | 10.6 ms | **15.5 ms** | 8.9 ms | 8.4 ms |
  | path refresh (`PATH_DETERMINISM total_us`) | 1.66 ms | 1.86 ms | 2.35 ms | 1.59 ms | 1.49 ms |
  | mass traffic join (`MASS_TRAFFIC total_wait_us` per tick) | 1.80 ms | 1.95 ms | 2.24 ms | 1.49 ms | 1.52 ms |
  | one census cycle (`WORLD_HASH_SPREAD cycle_us`) | 0.64 s | 0.64 s | 0.94 s | 0.59 s | 0.56 s |

  So the laptop did the same work 27 to 47% slower in the rk15 game than in the rk9 game, while this PC did it as fast
  or faster: about 6.5 ms more per tick on the laptop, 4.9 ms of it the serial pathing pass, which takes a 43 ms tick
  (rk8's 23 ticks/s, 0.77x) to about 50 ms (0.67x). That is the laptop's own speed in that session (its clock, power
  or another load on it), not more simulation work in rk15. What rk15 adds is per frame and smaller: the render-only
  frame's MoveWorker part grew 1.45 to 1.76 ms (+21%) on this PC (player 2: the HUD zone, the aim presentation, the
  own throttle, ...; the whole frame +6%), and on the laptop +37% (mixed with its slowdown). The controlled run (the
  same save and flight with rk9's and rk15's builds on this PC, and the modules switched off one by one) is what
  `perf --ablate new` does; on 25 Nov only rk15's runs finished before X4 had to stay closed (rk15 alone, contended PC:
  41 to 43 ms per tick, 48 ms of processor time per tick over all of X4's threads, 23 to 24 ticks/s).

Run on rel16 (rk16, gate 3fe464b7; 25 Nov, two clients on x4-a + x4-b, the two-player cadet session):

- **satellite, two clients: FAIL, a split at the get-up.** Both players flew chapter 1 by the driver and reached
  M1 on both clients (player 2 at tick ~7,105, player 1 at 7,997); each player's lines were heard on its own client
  only; the mission lists, active missions and objectives were each player's own. But the session split: with
  `--census-every 300` the world digest part first differs at the census of tick 6,600 (6,300 equal), in one object,
  player 1's own ship (ShipSmall), timing domain. The get-up key went in at 6,460; at 6,464 the ship's movement
  controller changes from the player's controller (image+0x2c39488) to a NavigationController (image+0x2c51158) on
  both clients, and from that tick on the controller's word at +0x58 is 0x1 on client 1 and a tagged pointer on
  client 2 (the hashed timing fields lie past the 0xc0 bytes the controller row shows). The empty ship meanwhile
  stays at rest: no pilot, no orders, flight assist and autopilot off (`rc_ship`). The suit-out (6,550), the
  placement and the laser come later. In the same session with `--plan suit` (out at tick 740 from a ship parked
  since the start, floating beside it until tick 5,441) every census to 5,400 was equal: the split needs the ship's
  flight before the get-up (the autopilot to the satellite, off at 407 m, coasting to rest at 185 m).
- **rk9 on the same session and plan** (rk9 with the release-check ops grafted in, a local tree): apart already at
  tick 4,551 (digest part `rid`, runtime IDs) during player 1's autopilot flight to the wingmate, a split rel16 no
  longer has; at its get-up both clients keep 0x1 at +0x58.
- **missions, rk9's save continued, two clients** (14 minutes, 25,241 ticks, no other X4 on the PC): in sync to the
  end, every census equal, no stall; rk15's stop 79 at tick 2,811 did not come back. The mission manager opens on
  both clients, each lists only its own player's missions and nobody's, MD's claimed missions are listed, the world
  counts match, each active mission and its objective is the player's own; player 2's Terran story offer "Defenders
  of Sol" came and was accepted at tick 11,290 (its own mission from 11,440); Shift+A after the continue flies
  player 1 to its objective 4 km out; the weapon panel shows 3 of 3 active for both players; in weapon range at 1 km
  and out of it at 10 km for both, with aim assist. FAIL: player 2's HUD speed, as on rk15 and at the same tick
  (1,863: 137 shown at 162 m/s for 9 ticks at the end of a travel drive stop, then a jump back); player 1's within 2%.
- **perf, rk9 against rel16 on this PC** (rk9's save continued, `--solo 1`, 6 minutes each, two rounds of each
  build and the 11 `--ablate new` runs once, other agents' X4 running beside): PASS. Per tick 33.8 to 33.6 ms
  (-0.5%), per render-only frame 1.59 to 1.57 ms, 28.5 to 29.1 ticks/s, processor time per tick 46.1 to 40.6 ms
  (-12%). rel16's navigation octree build takes 0.27 instead of 7.9 ms a tick (it waits on its snapshots instead), the
  nav mesh build and join 0.57 ms less, the gate's pre-step 0.27 ms less; its new per-frame work (the HUD's weapon
  answers, the own throttle, the aim presentation) does not show in the totals. No new module has a measurable cost:
  the run-to-run spread of one build was 2.3 ms per tick, and every run without a module came out slower than the
  candidate, the PC's load having grown during the series. With the two-PC comparison above: rk15's 0.6x in that game
  was the laptop's own slowdown, not more work per tick.
- **First-chance exception at tick 300** (every session, every client, rk15 and rel16): the gate's guarded fast read
  (`read_local`, `native_gate_fast_reads`) inside the region camera's shape update hook (`rc_shape_update`, its
  `rc_shape_record_key`) reads the owner's two body records at owner+0x260 and then each record's +0x20; for one owner
  the second slot holds a non-pointer (0xff0100001f), the guard catches the fault and the key falls back. Harmless as
  it stands, noisy in every crash note.

Run on rk17 (p2all 2a1574b3, gate DLL 490e605b; 25 Nov, new cadet sessions captured by rk17 itself):

- **satellite, two clients: PASS** (15 of 15): M1 for both players on both clients at the same ticks, each player's
  lines heard on its client only, every census to ~11,000 equal (the get-up split of rel16 is gone).
- **satellite, three clients: PASS once, split twice.** In two of three runs the session split at tick 5,491, always
  there: player 2's line 10101:30284009 is asked for 62 ticks after the line before it on one or two clients and 78
  ticks after it on the others (one run: client 1 early; the next: client 3 late). The runtime ID callers
  (`census_runtime_callers.py --first`, tables every 30 ticks: `--set native_gate_runtime_ids_caller_stride=30`)
  differ from tick 5,490 by one allocation of each of MD's speech cues (Speak, LastSpeak_Update, OnSpeakFinished,
  SkipSpeakHandler, ...); every runtime ID after it is shifted on that client, and the census of 5,700 has 659 ships
  apart. In the run without the split every client took 78 ticks for that line and 62 for player 3's line by another
  voice: the line's length looks taken from its voice file when that is loaded, which one client sometimes is not.
  The passing run: M1 for all three players on all three clients, every census equal, each player's lines on its
  client only, missions and objectives each player's own. The driver's first three-client run ended at "Check on
  your wingmate" (the autopilot stopped 541 to 761 m away, the step goes on inside about 500 m): it now puts the ship
  300 m from an objective it does not get closer to.
- **missions and perf (cut short: rk18 superseded rk17).** The missions run reached tick 3,640 before it was stopped:
  manager, own missions, world counts, Shift+A, weapon panel and lead mark range as on rel16, and player 2's HUD
  speed now within 2% (0 of 2,168 steady rows off; rel16 had 9 off at tick 1,863). Perf, one run each of rel16 and
  rk17: per tick 32.6 to 33.3 ms (+2.2%), per frame 1.61 to 1.63 ms, 29.7 to 29.1 ticks/s, processor time per tick
  40.1 to 41.1 ms: inside 10%, of the size of one run's noise.
- Also noted: on the last client of a session the speech clock (`SPEECH_CLOCK clock=`) runs exactly one tick behind
  from tick 1, in two- and three-client sessions alike.

Run on rk18 (p2all 2dd91b85: rk17 with the speech line kept at its text length on every client; gate DLL c7c7ece3;
26 Nov, new cadet sessions captured by rk18):

- **satellite, two clients: PASS** (15 of 15) and **three clients: PASS** (22 of 22; x4-c lent for the run): M1
  for every player on every client, each player's lines heard on its client only, every census equal (38 and 44
  captures), missions and objectives each player's own. The three-client split of rk17 at tick 5,491 is gone.
- **missions, rk9's save continued, two clients: PASS** (21 of 21): the manager, each player's own missions only,
  MD's claimed missions listed, world counts, active missions and objectives each player's own; player 2's
  "Defenders of Sol" offered and accepted (tick 11,290); Shift+A after the continue flies player 1; both players'
  HUD speed within 2% (0 of about 23,900 steady rows off: the player 2 fault of rk15 and rel16 is gone); the weapon
  panel and the lead mark's range as player 1's; in sync to the end.
- **perf, rel17 against rk18** (rk9's save continued, `--solo 1`, two rounds): PASS. Per tick 31.5 to 31.9 ms
  (+1.2%), per render-only frame 1.56 to 1.58 ms, 29.9 ticks/s both, processor time per tick 40.0 to 39.9 ms.
- Milestone saves: player 1's M1 save was refused by X4 three times (`MILESTONE_SAVE_FAILED`/`_RETRY`,
  `why=is_saving_possible`, player 1 out in the spacesuit after the repair) and made on the fourth try, 900 ticks
  late, at the same tick on every client; the other players' saves went at once.

Run on rk19 (p2all 92789912: rk18 with the in-place take, the host start picker and the Multiplayer page redesign;
no native change, the gate DLL is rk18's c7c7ece3; no perf run for that reason; 26 Nov):

- **missions, rk9's save continued, two clients: PASS** (21 of 21), as on rk18: each player's own missions only,
  the story offer accepted for player 2, Shift+A after the continue, both players' HUD speed within 2%, the weapon
  panel and the lead mark's range as player 1's, in sync to the end.
- **satellite on a hosted session, two clients: PASS** (15 of 15): `satellite --hosted` on the release kit's own
  session of a game hosted at the Terran cadet start (`<kit>/sessions/host-x4ep1_gamestart_terran1-2p-coop-c7c7ece3-n`):
  M1 for both players on both clients, each player's lines on its own client only, every census equal. Player 1's M1
  save waits for X4 to allow saving, as on rk18.
- Known issues, found while recording the showcase video and present in rk18 and rk19 alike (fixed separately; the
  satellite plan does not reach them): stop 223 (the sound scope) while two players walk on a station, and the probe
  stop "native dock controller requires docking state capture" when player-owned ships dock where players dock.

Run on rk20 (p2all f370035a: rk19 with the stop-223 fix, a player walking onto a dock no longer stops the client, and
the defaults banner fix; gate DLL 7a973194; 26 Nov; rk19's last two satellite runs were dropped for it):

- **satellite, two clients: PASS** (15 of 15) and **three clients: PASS** (22 of 22; x4-c lent): M1 for every
  player on every client, each player's lines on its own client only, every census equal (37 and 43 captures),
  missions and objectives each player's own.
- **missions, rk9's save continued, two clients: PASS** (21 of 21), as on rk18 and rk19.
- **satellite on a hosted session, two clients: PASS** (15 of 15), on the rk19 kit's session of a game hosted at the
  Terran cadet start (no rk20 kit yet): M1 for both players on both clients, speech owner-only, every census equal.
- **perf, rk18 against rk20** (one round, `--solo 1`, other agents' X4 beside): PASS. Per tick 34.8 to 35.3 ms
  (+1.4%), per render-only frame 1.59 to 1.62 ms, 28.4 to 28.2 ticks/s, processor time per tick 42.3 to 42.1 ms.

Run on rk21 (p2all e52c1ee2, gate ede5aa01; 27 Nov), the first missions check with three players (a periodic save of the
three-player satellite run, c3-t7200, continued): 22 passed, 7 failed. Three of the failures were looked at with one X4
each (`--solo`, x4-d) and a read-only op of the release check, `rc_state` (the autopilot, the active mission and its
objective's distance, the soft target's distance as X4 measures it and `IsTargetInPlayerWeaponRange`), every 3 to 6
ticks; rk20 (gate 7a973194, tree f370035a) answers the same on the same save in all three, so none is an rk21 regression:

- **Players 2..N had no active mission after the continue** (the save named theirs: active=4:plot and 5:plot).
  `CONTINUE_ACTIVE name=c3-t7200 missions=0 slots=2:saved_gone:-:-,3:saved_gone:-:- restored=0`: the probe gave them
  back before the first tick, and X4's mission list is still empty there (from tick 1 on it is there, in save order:
  index 4 is player 2's Essential Work, 5 player 3's). The two-player check on rk9's save passed only because its story
  offer is made active later (`rc_activate`). Fixed: at the continue's claim tick 32, right after the saved claims, on
  every client, by a new gate call (`gate.mpp_active_set`; docs/LAUNCHER.md). With the fix, one X4 as player 2:
  `CONTINUE_ACTIVE name=c3-t7200 tick=32 missions=5 slots=2:saved:710691:plot,3:saved:711222:plot restored=2`, player
  2's own Essential Work active from the first look, its objective 2,358 m out, Shift+A flies there.
- **Shift+A, player 1, objective at 431 m: "the autopilot is off"** is X4's own autopilot: on at the key, ended by
  `move.autopilot` 15 ticks later (its move_to at its approach at once; 6 m flown), so the look 90 ticks after the key
  saw it off. rk20's passing case had its objective 4 km out. The check now passes when the autopilot was on at any row
  from the key to the next look.
- **Lead mark range false at 1 km for players 1 and 3**: the placement keeps the ship's speed, still about 2 km/s after
  the travel drive, and the ship flew through its target: X4's own distance at the "1 km" look was 2,989 m, at the
  "10 km" look 5,702 m (both builds); the cadet fighter is in range to about 3.2 km (true at 3,129 m, false at 3,262 m).
  Player 2's pass was chance. Every player now stops its ship (X4's stop key) 450 ticks before the first placement;
  with it, one X4 as player 2: 1,000 m and 10,000 m at the looks, in range near, out of it far.
- The two story-offer rows (players 2 and 3, "never offered") are not for a cadet save: `story_yaki.xml` begins for the
  cadet start only after GS_Terran1's chapter 2 and ten minutes, for player 1 too.
- **The fix, proved** (contrib/ferrite-mis3 fb5f8507: the two fixes merged with p2all 40efb724, nav mesh 'async' and
  render_midstep defaults; gate DLL a715fae0; x4-a + x4-b + x4-c lent; 27 Nov):
  - missions, three clients, the same save: 31 passed, 2 failed, the two story-offer rows above. `CONTINUE_ACTIVE
    ... tick=32 missions=5 slots=2:saved:710691:plot,3:saved:711222:plot restored=2` on all three clients; each
    player's own active mission at every look and its objective marked; Shift+A: player 1 "flew (on 15 ticks, then X4
    ended it at 425 m: its arrival)", players 2 and 3 fly (objectives 2,358 m and 12,161 m out); the lead mark in range
    at 1 km and out of it at 10 km for all three (measured 1,000 m and 10,000 m); HUD speed, weapon panel, own missions
    and world counts as before; in sync, census equal at 15 ticks. Player 3's HUD speed had 2 rows off at the stop key
    (tick 1,892: simulated 157 m/s, shown 139: the HUD's stop shown a tick before the simulation's), within the rule.
  - missions, two clients, rk9's save: PASS 21 of 21 (`CONTINUE_ACTIVE ... missions=3 slots=2:none:-:-`: player 2 has
    no mission of its own in that save; Defenders of Sol offered and accepted at 11,290; Shift+A for player 1 at
    4,003 m; the lead mark measured 1,000 m and 10,000 m).
  - Gate C tests (`build_native_gate.py --test --native-image`) pass; Python suite 2,943 tests, 1 error (the Linux-only
    shm test, os.geteuid), 105 skipped on Windows. Not run: the satellite checks (new sessions: no continue, and the
    satellite plan has none of the changed ops), the Linux gate, two PCs, a hot join into a continued session.

## Mission types, tested without a person (built 16 Nov; two clients on one PC)

`tools/dev/mission_matrix.py` runs X4's own mission libraries (`md/rml_*.xml`) once per player, one after the
other, and compares the players:

```
python tools/dev/mission_matrix.py list
python tools/dev/mission_matrix.py run --snapshot SESSION/session-save.xml.gz --session SESSION/session.json        --gate-dll x4lan_gate_64.dll [--types flyto,collect] [--players 2] [--display N] [--low-priority]
python tools/dev/mission_matrix.py report CLIENT1.log CLIENT2.log [--run RUNDIR]
```

- A test: an offer is made at one tick on every client, the player under test accepts it as the stock menus accept
  an offer, the accept starts one stock library on a target the test made (an ownerless scout 3 km away), a few
  seconds later the test does what a player would have to do, and the library's own end signal is the result
  (`MT_RESULT ... value=`, the library's feedback value; `timeout` after 25 s). MD: cue `MissionTest` in
  `tools/dev/native_gate_ui_replay.xml`; script ops `mt_offer` (every client's plan) and `mt_accept` (the player's).
- The verdict: player 1 is X4's own player and so the reference. Player k passes when its value equals player 1's
  and player 1's is the answer the library is known to give. Rows that differ between the clients, a desync or an
  error row of the run fail it too. Exit code 0 all passed, 1 a failure, 2 the run itself did not work.
- `run` starts its own windowed clients with disposable profiles (`x4ls play`), about a minute per type and two
  players plus the start, and stops them. Beside another session on the same PC: `--first-profile N`, `--lanes DIR`,
  `--beside`, `--display N`, `--tile-skip N`.
- The types: fly to, collect inventory, destroy (the target destroyed by nobody: the library's "destroyed, not by
  the player" answer), reputation, capture, target an object, deploy a satellite (a replayed call of the stock UI,
  `launch`), and kill (17 Nov): a wall of targets ahead of the player's ship, the player's own guns fire for seven
  seconds (script op `aim_fire`: the aim assist on the player's target and the trigger), and the library must
  count a kill by the player; and scan (17 Nov): the player's ship is put close to a module of the nearest
  station, looking at it, and the library must see the station's revealed share grow (a module is revealed by being
  close and looked at; the scan mode is not needed for it); and deepscan (17 Nov): the player's ship scans a ship
  300 m ahead (scan mode on, the scan started, two seconds on target) and the library must hear the scan finish.
  And lrs (17 Nov): the long-range scan. The mode's key, the secondary trigger held for a full charge (2 s; held
  0.2 s longer the charge is lost), the release; the scan's ping reaches a ship 5 km ahead, the test targets it,
  and the library that waits for the found object ends. And killmatch (17 Nov): the kill test's wall and guns,
  counted by the library that hears the "player killed an object" notice; each player's own mission got that
  player's notices. Twelve of twelve for both players.
- A plan's trigger goes through `aim_fire`. A trigger injected as an input state (`{tick,'input','state',24,1}`) is
  a key press, and a key press counts only in the window that has the Windows focus (two clients on one PC share
  one keyboard): it fires in one run and not in the next.
- Not covered, because it needs a menu or a tool MD cannot drive: repairing, docking, talking to a
  person. A test that passes says the library heard that player; it does not say a person can fly the mission.
- Scan mode (17 Nov, `native_gate_scan_mode`, on by default): the mode's key works for every player. Before, the
  key was refused for everybody in a session. Scripted run, two X4 on one PC: each player switched the mode on and
  off through the stock call and through the key; every client showed the same mode for each player at the same
  ticks; a player whose ship was destroyed lost the mode. The ship's deep scan works for every player too (the
  scan key on a target while the mode is on; two seconds with the target in range): scripted, each player's scan
  of a ship finished and X4's own scan mission step counted it. The scripted run starts the scan through the
  call the scan key ends in; the key itself, and the scan bar on the screen, need a person. The range rule is
  simpler than X4's: the target must stay in scan range, it need not stay ahead of the ship, and choosing
  another target does not stop the scan. Not there yet: the mode's cockpit tint and sounds for players 2 and up.
  Things to try as player 2: switch the scan mode on, target a ship within about a kilometre, press the scan key
  and keep close for two seconds; near a station, look for signal leaks. Say what you see and hear.
- The stock offers (`mission_matrix.py offers ...`, the same options as `run`): the offers X4 itself made in the
  session's world, the generic missions of the stations around the players, are accepted one after the other, by
  player 1 in one session and by player 2 in the next (`--accept-as 1,2`), each aborted again after five seconds. The
  table names for every offer whether a mission started and how many script errors came with it; an offer that does
  worse for a player than for player 1 fails. 16 Nov, the two-player test session: 13 offers (deliver, drop, destroy,
  board, intelligence, build, patrol, transport), a mission started for both players for each, no script error. It
  completes none of them. Script ops `offers_list`, `offer_accept_next`, `mis_new`, `mis_abort_new`. With `--look`
  it also prints what each started mission asks for: the objective's text, its progress and its targets.
- A real stock mission, finished (`mission_matrix.py real --offer NAME ...`, 17 Nov): one stock "destroy these
  objects" offer, named by a part of its name, is accepted by the player under test; round after round that
  player's ship is put near the first object of the mission's objective (the flight a person would make, here a jump
  into another sector), the object becomes its target and its own guns fire. The kill credit, the mission's end and
  the reward are the stock script's. 17 Nov, the two-player test session, the offer "Steady Trigger Finger
  Required" (five mines in a sector no player was in): player 2 destroyed each mine with the first hit and the
  mission ended as completed for player 2, reward paid, the same rows on both clients, no desync.
  What it found on the way: a player other than player 1 that came into a sector of its own in the middle of a
  session found the objects around its arrival without physics. The first runs fired at a mine 120 m ahead for
  twenty seconds and hit nothing, and the mine's proximity sensor never saw the ship; for player 1 the same kind of
  mine went off two seconds after the ship arrived. The cause was an order of two steps at the sector change (the
  surroundings were raised to full detail one step before the sector got its physics scene); fixed the same day.
  Players who meet and part (`mission_matrix.py meet [--mover 2 --to 1] [--leave OFFER] [--keep]`, the same day):
  one player's ship is put next to another player's, in that player's sector; with `--leave` the other one then
  jumps away with a stock offer. Read from both clients' memory after each: a ship that arrives has its physics
  in the scene of the sector it is in; when player 1 arrives where player 2 is, the sector keeps its scene and
  both ships are in it; when player 1 leaves a sector player 2 stays in, that sector keeps its scene and player
  1's new sector gets one of its own at the moment the ship arrives. Not covered: a flight through a gate
  instead of the test's jump, and more than two players.
  These tests first ended about ten seconds after the jump. Run longer, the one where player 1 leaves parted
  every time, twenty seconds after the jump: a ship in the arrival sector fires eight swarm missiles, and X4
  places the members of a swarm with a number it takes from a memory address, so each client flew the same
  missiles along other paths and removed them at other ticks. Fixed (`native_gate_swarm_seed`, a default; one
  byte of X4's formation code, so two swarms in the air at once now weave alike): the same sequences then ran
  2,500 ticks in sync, with player 2 parked at player 1's old place and without. How it was found: with
  `native_gate_created_rows` on, the two clients' rows were equal until the missiles' `retire` rows.
- Seen once (17 Nov, tick 14085, during player 2's station scan; not in the ten full runs of the matrix
  after it): client 2 alone rebuilt one station's interior walk mesh six times in one tick, a second after
  its player arrived there, and the clients parted from there. What is known: every such rebuild is asked
  for by an animation listener (a docking bay's fence, a cockpit, a dock area), which waits for an animation
  to reach a state. With breakpoints on both clients over whole runs (read-only, `bpwatch`-style logging of
  X4's own functions), the event that serves a listener is posted about 313 times a run, the same on both
  clients and always inside the simulation's frame; but the call that sets an animation's state runs about
  167,000 times a run and never equally, 37,000 to 41,000 of them from the render pass: each client sets the
  animation states of what it draws, and such a call served a waiting listener like any other. Since 18 Nov a
  call from a client's own part of the frame (render, UI, a player's own presentation) leaves the listeners
  waiting (`native_gate_anim_listeners`, a default; status `ANIM_LISTENERS held=`). In a normal run it holds
  nothing (626 calls with waiting listeners on both clients, none held, 14,433 ticks in sync). That the run
  of 17 Nov was this is the reading that fits; it was not captured, so it is not proven, and the run does not
  repeat on demand. What the change costs: a fence that moved while nobody watched is not followed by a mesh
  rebuild at the moment a player first sees it.
- A new type: an `Mt<Name>` cue beside the others (its `_Ref` cue names the library), a row in `TYPES` and, when the
  player has to act through the UI, a row in `OPS`.
- What it found on its first run: every step behind a `<delay>` of player 2's mission ran as player 1 (the MD
  scheduler's own calls were no frame of the mission's owner); fixed the same day (`players/missions/mission_owners.h`,
  status `sched=`).

## Stations: docking, walking on the dock, seeing each other (built 16 Nov; two scripted clients on one PC)

In the integration branch since 17 Nov. Run with scripted input, not by people.

- **Docking.** Each player flies to a station, asks for a dock (the station's menu, or the dock key) and X4 docks the
  ship. Before, the session stopped when X4 took a player's ship for the docking. Both players can do it at the same
  time and end on neighbouring pads. Each client gets its own "docked" menu; the other players keep flying.
- **Getting up and out.** Get up from the docked menu or with the key. A small ship is left through its rear: turn
  round and walk out, or walk backwards. A player 2..N who walked sits down again by clicking its seat, as player 1
  does. Since 4 Dec the get-up key does nothing on foot, for every player (X4 does nothing for player 1; before, the
  key sat a player 2..N down wherever it stood).
- **Undocking.** Every player undocks from its seat (the docked menu's Undock) and has its controls again when X4
  lets the ship go, about ten seconds later.
- **Seeing each other.** X4 draws no body for a player on foot (not even when another player's own object stands
  in the room: tried 17 Nov). Each player on foot gets a figure where it stands. Since 17 Nov the figure is the
  player's own character (the game start's player model; before, a crew character picked at random), and a client
  does not draw its own figure (before, you saw yourself in front of you while walking backward out of your ship).
  The figure walks to where its player is with X4's own NPC walk (asked again a few times a second), so it strides
  and turns as X4's people do; before, it was put at the player's place every step, which started its walk
  animation again each time: it slid along in a standing pose. It is a step or two behind a moving player and walks
  facing the way it goes (a player walking backward is seen walking forward the other way round). The figure
  stands half a metre behind its player, so the player's crosshair does not start inside it. Session default `native_gate_foot_avatars`.
- **Known faults.**
  - Rooms (17 Nov). A player 2..N who walks out of its ship is now in the station's rooms as player 1 is: X4's
    scripts see it there and hear the change of room and of ship/station. Before, it stayed counted in its cockpit.
    Until 4 Dec sitting down was the get-up key from anywhere on the dock (the player was put back in its seat); now
    a player 2..N goes back into its ship (on foot or by the transporter) and clicks its seat, as player 1 does.
  - The transporter for a player 2..N: since 21 Nov it moves players 2..N between a station's rooms, run with two
    scripted clients (scenario `rooms` of `tools/dev/action_tests.py`, below). The menu's "Travel to" of a walking
    player 2..N is taken like player 1's, and the gate puts that player at the target with X4's own routines.
  - Fixed 21 Nov: doors did not open for players 2..N (a playtest report: player 2 stood at the closed door of a
    dock bay's transporter booth). X4 opens a door when someone stands at it, counting the people of the station's
    lists; a player 2..N is not in them, and its figure is a person without a post, which X4 does not count. The
    gate now asks X4's own test for every walking player as well (`players/on_foot/pilot_foot_doors.h`, with the bodies'
    room change; status `doors=` in the bodies row). Doors open for players 2..N as for player 1 and close after
    them.
  - Fixed 21 Nov: a player 2..N could open a transporter's menu only at its own ship's keypad. A station's
    transporter booth (its button beside the door: "Use Transporter Room") now opens X4's menu for every player,
    and X4's own check decides as for player 1 (the player must stand in the booth).
  - Fixed 25 Nov: in a game with an open slot, a dropped player or a `--solo` run, docking by the autopilot stopped
    short. A station's navigation octree showed only once every slot had reported it built, and a slot nobody
    plays never reports, so no octree showed for the rest of the game. X4's autopilot to the dock it was given
    then ended 230 to 470 m in front of the dock (its last leg, to the dock's own approach point 31 m over the pad,
    needs the station's octree) and nothing landed; player 1 and player 2 measured alike at the trade station IDJ-703
    with the same fighter and the same dock. (The "500 m over the dock" of the claim runs of 24 Nov was the test
    tool's own climb after that stall.) The octrees now wait for the slots that play only (`determinism/navigation/nav_octree.h`):
    the same runs then flew to the dock's approach point and landed, player 1 1,263 ticks after its grant and player 2
    1,254 ticks after its own, both on the same spot of the pad (runs p1d and p2d of 25 Nov, `NAV_OCTREE_STOP ...
    shown=9 agreed=9 waiting=0 ... silent=2 unheard=9` for player 1). X4's own docking order (the debug tool
    `--ai-dock`, order.dock) needs no shown octree: it docked both players there on the release gate and on the
    fixed one, player 1 2,977 ticks and player 2 3,012 ticks after the start (runs p1f, p2f, p2g). Its stop of the
    autopilot within 9 km leaves the travel drive on for a few seconds, for either player alike (720 to 760 m in
    the next half second); that is the likely carry of the claimed corvette of 24 Nov past its station, not
    reproduced with the own fighter.
    How X4 lands a player's ship, for every slot the same: U::Player's update docks the ship once it is within the
    docking computer's reach of its pad (`libraries/parameters.xml`, an S dock with the Mk2 computer: 50 m along
    each of the pad's axes, pitch below 89 degrees). Put 30 m over the pad by the test fixture `dock_warp`, player 1
    and player 2 landed at the same tick, on the same spot (runs p1c and p2c of 25 Nov).
  - Fixed 17 Nov: when player 1 had docked and stood up while player 2 was still flying in on its autopilot, player
    2's ship stopped 2.5 km out and never docked, and the clients' world check differed five minutes later. While
    anyone is on foot the other players' player objects are held outside X4's room tree, and X4 then ran them as
    something nobody is near; they keep their seat's attention now. Scenario `early` of the test.
  - Pointing at a figure still shows "Talk"; it starts no conversation (the figure is titled "Player N").
  - Near a station the clients' checks disagreed (play mode goes on silently). Four causes, fixed on 17 Nov:
    the station people's animation choices moved the simulation's random numbers (a traffic ship's pilot got a
    different face on the two clients, the world check of the next census differed); every animation start was
    keyed by this process's own asset numbers, so the people's animations ran out of phase between clients from
    their first tick; a new person's first animation waited for the loader thread, a tick longer on one client than
    on the other; and X4 steps a body's animation by what each client's camera shows of it, so an animation ended at
    different ticks (the dock marshal's wave up to three seconds apart) and the people's scripts ran that much
    apart. Now the starts are keyed and loaded alike and an animation's end goes by the simulation's time
    (`native_gate_move_rng`, `native_gate_body_clock`, the character play module; all defaults). After that the two
    clients started every body animation at the same tick (229 of 229 in a five minute run; before, 358 of 432 ticks
    differed), and the meet, walk and undock tests agreed in every digest part at every tick, the runtime ID word
    included. One earlier run with a real mouse over a test window had a world mismatch that is not explained. The
    Linux gate has none of these fixes yet.
  - One more cause, found on 17 Nov after a run that split while the PC was short of memory (one client had one
    traffic ship more than the other from then on). X4 keeps a station's traffic ship alive for as long as the
    client's own UI refers to it (a target, a menu) and afterwards destroys it instead of keeping it for reuse; what
    each client's UI refers to is that client's own business, so the two clients' stocks of reusable ships drifted
    apart, and the next ship of that model was reused on one client and built on the other. A client's UI no longer
    holds such ships in the simulation (`native_gate_ui_holds`, a default). In a 3600 tick run the two clients' UIs
    had asked for 6314 and 6578 holds, never the same. The split itself was not reproduced (stalling one client's
    threads or capping its memory did not bring it back), so that this was its cause is likely, not proven (`tools/dev/client_squeeze.py` is the tool that stalls or caps one
    test client). What it
    costs: a traffic ship you have targeted can leave while targeted.
  - And one that was caught with the diagnostics on (17 Nov evening, six clients of other tests on the PC): the
    pathing thread makes a small query box for each flight path it works out and throws it away again, and the box
    took a number from the list the simulation's objects are numbered from. On a busy PC the thread got to a request
    one step later on one client (tick 3347 against 3348), so every object made afterwards had a different number on
    the two clients: the runtime ID word apart for good, the world census at the next count. The box now takes its
    number from the client's own list, as that thread's query sphere already did (`native_gate_runtime_ids_local`, a
    default; no new key). The same test on the same busy PC then agreed at all 7571 ticks (its seven-tick ID
    difference near tick 7220 is something else: it was back in the next run). The Linux gate does not have this
    entry yet.
  - OPEN, the split at tick 3128 or 3129 of the earlier runs (seen four times on 17 Nov, only while other tests'
    clients loaded the PC): one police traffic ship that returns to its lane after a scan is taken out of the world
    (pilot removed, ship kept for reuse) a few ticks apart on the two clients (3024 and 3036, 3017 and 3019, 3019
    and 3024). When the next batch of traffic ships falls in between, one client reuses that ship and the other
    does not, and every object made afterwards has another number. Not the cause: what the UI holds (fixed above),
    the camera distance X4 takes from its render cache there (compared with the simulation's on a million calls,
    never another verdict), the police script (its random draws are the same on both clients up to the removal).
    Left: X4's test that the ship is back at its place in the lane (within 10 m). `native_gate_traffic_rows` with
    `native_gate_viewpoint_policy_rows` now writes that test for every traffic ship and tick (POLICY_ROW
    site=113), for the next time it shows; nine runs on a quiet PC and seven with the test's two clients pinned to
    a few cores did not show it.
  - A cause of that kind found and closed on 18 Nov, without proof that it is this one: X4 works out a ship's
    route on a thread of its own, from where the other ships are at the moment that thread gets to it. In this
    scenario 22 of 54 routes were worked out 24 to 32.5 ms after their tick began, with ticks 33.3 ms apart: on a
    busy PC such a route is worked out one tick later on one client, from other positions. Shown by holding that
    thread back on client 2 alone (`native_gate_spline_calc_delay={2,10}`, test only): 6 of 54 routes read other
    positions than client 1's, 21 with 40 ms. `native_gate_spline_phase` (written on 7 Nov for a hot join, now a
    session default) lets that thread work at two fixed points of every tick only: with it and the same 40 ms
    every route read the same positions on both clients. A police ship that flies back to its lane flies such a
    route, and no check covers where a traffic ship is, which is why this is the suspect; neither delayed run
    parted, so the split itself is still not reproduced. A long wait of that thread (no tick for 10 s: a session
    waiting for a stalled client) is counted, no longer a stop.
  - Also seen in a delayed run and once before: two object numbers handed out at tick 1454 on one client and 1455
    on the other, alike again from the next tick (about 3,400 are handed out in those two ticks). Not yet
    named; the per-tick rows now list the first and the last four of a tick
    (`head=`, `tail=`) so the next one is.
  - Not tried: three or more players, a hot join while someone is docked or on the dock, a docked ship's death,
    the Linux gate, two PCs.
- **The test** (starts its own windowed clients with disposable profiles, prints a check list, saves pictures of both
  windows, exit code 0 when every check passed):

      python tools/dev/station_walk_test.py run --snapshot SAVE.xml.gz --gate-dll x4lan_gate_64.dll --scenario meet

  The scenarios `meet`, `walk`, `undock`, `transport` and `early` passed on 17 Nov (two scripted clients on one PC).
  `meet`: both dock, get up, walk out, and player 2 walks 40 m across the dock up to player 1; the pictures show, on
  each client, the other player's figure three metres away. `walk`: get up, a few steps, player 2 sits down and
  undocks. `undock`: both undock from their seats and fly off. The snapshot is the two-player one (both ships side by
  side).

### Between a station's rooms (21 Nov; two scripted clients on one PC)

Scenario `rooms` of `tools/dev/action_tests.py`, station CZF-533 of snapshot 005: both players dock with X4's own
docking AI (`--ai-dock`), stand up and walk out backwards; each player's figure walks ahead with X4's NPC walk to its
dock bay's transporter booth (the booth's NPC stand place) and the player follows its trail, through the booth's
door, onto the pad. There the player looks at the booth's button until X4's crosshair shows "Use Transporter Room",
clicks, and in X4's TransporterMenu chooses the Security Office and presses "Travel to". Both players arrive in the
Security Office; the clients agree at every tick (run of 21 Nov 23:27, 7,464 ticks). `--direct` travels by the menu's
own call instead of the click and the menu; `--look` and `--calibrate` take pictures while looking round on the pad.

- Looking round on foot by script: the FP_YAW and FP_PITCH axes move the view one tick at a time (held longer, X4
  speeds the view up); mouselook moves nothing on foot. The scripted look starts from the booth's data and sweeps a
  few angles to the side (the button sat 20 to 27 degrees left of where the booth's data put it).
- Known: closing the menu after "Travel to" on player 2's client shows a refused ReturnFromMenu in `errors.log`;
  the menu closes and the travel happens.

## Building a station (17 Nov; two clients on one PC, the stock menus clicked with the real mouse)

In the integration branch since 17 Nov. The menus were clicked by a test rig that moves the real cursor
(`tools/dev/ui_clicks.py`), and in part by a person.

- **What was clicked, by both players, each for a station of its own:** the map, Manage Plots, "Create new plot", a
  click in the sector, the plot's size arrows, "Buy licence", "Continue", modules from the left list put into the
  plot, "Confirm module changes", "Assign or hire a Builder", the player's own construction vessel, "Select". Every
  one of these ran on both clients at the same tick with the same answer (the new plot's ID, the fee, the plan, the
  vessel's order).
- **Found and fixed on the way:**
  - A station was built at different times on the two clients. The station menu asks for the build's progress
    every frame, and that question itself moved the build forward, on the client that had the menu open: it took each
    portion of building material one minute before the other client and finished the module a minute earlier. A
    menu's question no longer moves a build (a shipyard's build queue is the same routine). With both players'
    station menus open, 112 readings of the stations (modules, tasks, the storage's wares) were the same on both
    clients and the module stood at the same reading.
  - After "Confirm module changes" the menu showed the station without the modules just confirmed, and the builder
    button stayed grey: the menu redrew before the shared step had happened. The same with a plot's new size and its
    fee. The menus now redraw when the step has happened, a few ticks after the click.
  - A player's clicks stopped working for the rest of the session after one large action (a person's plan of
    several modules after a plot extension): an action too long for one tick's room was never sent and held every
    later one back. Long actions now travel in smaller parts. Seen again afterwards with a plan of three modules:
    two parts, applied on both clients.
  - The right-click menu's rows began with a "0" where an order's icon belongs.
  - **An open map moved ships.** In several sessions a few moving ships (a construction vessel, freighters passing)
    were at different places on the two clients from one world check on. It needed nothing of the station: player 2
    opening the map was enough. While a map is open the game brings every ship it shows, and that is not next to a
    player, up to date with its engine every frame; without a map that happens every one to two seconds. So the
    client with the map open saw a ship switch its travel drive at once and the other client a little later, and
    the ship flew differently from then on. In a session the map no longer does this (it shows what the simulation
    last refreshed). The same was behind another test's ships that parted while a "Hire Staff" map stood open on
    one client. Mouse steering of the other player's ship and a resized window were tried on the way and did not
    part the clients.
  - **The session with all of these fixes** (run play6, 17 Nov): player 1 built a station, player 2 opened the map
    and left it open for 80 seconds, then built a station too; both kept their station menus open. The world was
    compared every ten seconds. Both clients agreed in every part at every one of 30,522 ticks, both modules stood
    at the same reading on both clients (ticks 25240 and 28840), and the map's refresh had been held back 9,554
    times on the client with the map.
- **Run on 18 Nov** (next section): a hired construction vessel and its fee, a planned module taken back, removing a
  plot, the station's budget, a second plan on a standing station, managers, the station's trade settings,
  subordinates. **Not run:** a faction per player.
- **The test:** `python tools/dev/station_build_test.py run --snapshot SAVE.xml.gz --gate-dll x4lan_gate_64.dll`
  starts two clients, clicks both players through and compares them until the modules stand. Since 18 Nov its clicks
  go to each X4 window as messages and leave the PC's mouse and keyboard alone (`--input mouse` for the real
  pointer); the click places are measured for 1600x900 windows, and a resized window moves every later click off its
  button. It passed from start to end by itself on 18 Nov (run t7): 15 steps per player, each taken at the first
  try, the eight build calls on both clients at the same ticks, 88 station readings the same on both, both modules
  standing from the same readings (ticks 24940 and 26140), in sync at all 26,655 ticks. The three tries of 17 Nov
  had each stopped for a reason outside the game (a click not taken, a person's clicks in its windows, a closed
  client).

## Managing a station (18 Nov; two clients on one PC, the stock menus clicked without the PC's mouse)

Branch `contrib/ferrite-station-build`. Two solar power plants of the player faction stood from the start of each run
(a test fixture: a stock plan that produces without supplies, a manager each, an account), so the menus had something
to manage. Each player's clicks went to its own X4 window as window messages (`tools/dev/ui_window_input.py`): the
PC's cursor and keyboard were not touched, a person used the PC meanwhile.

- **What was clicked, and ran on both clients at the same tick with the same result:**
  - *Logical Station Overview:* the station account (slider, Confirm), a ware's automatic pricing off and its price
    slider, automatic sell amount off, "Create Buy Offer", automatic storage allocation off, "Select Trade Wares"
    (two wares, Confirm), the drones' "restock automatically" off and their target amount, the supply trade rule's
    "use global setting", "Pause Production".
  - *The map's Information panel of a station:* the trade rules' "use global setting" boxes, the preferred build method.
  - *Station menu ("Plan Build") of a standing station:* one more module put into the plot and confirmed (the plan of
    seven modules went in four parts), "Assign or hire a Builder" with a construction vessel of the Argon (the fee of
    50,000 Cr left the account on both clients, the vessel took the order on both, the module stood at the same
    reading on both, 42040), the player's own vessel for the other station, "Cancel Builder Assignment", the money for
    construction (slider, Confirm), a planned module removed again and confirmed.
  - *Manage Plots:* a new plot and "Remove Plot" with its question.
  - *Crew:* the manager fired (with its question); the other station's manager sent to work at the first one ("Work
    somewhere else for me", the station, the role, "Assign").
  - *A freighter as a station's trader:* see below.
- **Found and fixed:**
  - **The station overview drew the state from before each click.** "Automatic pricing" stayed ticked and no price
    slider came, although the price was fixed on both clients; a new trade ware was missing from the chart. The menu
    draws right after its call, and in a session the call happens a few ticks later. It now draws again when its own
    player's call has happened.
  - **A ship could not be given to a station (or a ship) as a subordinate.** The click on "Trade for commander", then
    a group, did nothing: the entry was refused in a session although every call it makes is shared. It is open now
    (not for a fleet's replacement slots and not for "position defence", which make calls nothing shares yet); both
    players assigned a freighter as their station's trader, on both clients.
  - **"Remove Assignment" did nothing** for the same reason, and one of its calls was not shared. It is shared now:
    player 2 took its freighter from its station again, on both clients.
  - **An open map made a station produce on one client first.** The map draws the storage of the stations it shows,
    and that question brings the station's cargo and production up to the moment, on the client with the map alone.
    That client's station held one production cycle more than the other client's for hundreds of ticks (1050 against
    700 energy cells; no check covers a station's cargo), the two clients no longer updated trade offers the same
    number of times, and after some 6,000 ticks one client ran one script step the other did not: the clients had
    parted (run mg4, the runtime IDs at tick 8843). The one unexplained extra ID of 17 Nov (a client idle with a
    station menu open) fits this. In a session the map's question no longer moves a station; the map shows the
    storage the simulation last brought it to, as the menus do. With that, the same clicks and player 1's map open
    from tick 3,000 on: both clients agreed in every part at every one of 31,799 ticks (run mg5), and in the run
    after it (mg6) the two clients worked their stations up exactly the same number of times (366,362 at tick
    12,540) with the same storage, the map's question held back 20,138 times.
- **What a player should know:**
  - The list in "Select a Builder" holds only the construction vessels the map shows at that moment: zoom out and
    they appear. This is the stock game's behaviour.
  - The map and the menus show a far station's storage as the simulation last worked it out, which can be a few
    minutes old for a station nobody is near.
  - A second player's change to a station whose overview you have open shows when you next open a node or the menu.
- **The test rig:** `tools/dev/ui_window_input.py PID click FX FY` (also `rclick`, `drag`, `key`) reaches one X4 test
  client without the PC's mouse; `station_build_test.py` uses it by default (`--input mouse` for the real pointer).
  The mouse wheel and letter keys do not arrive this way; the map opens by the HUD's top bar.
- **Not run:** renaming a station (text entry); a defence or mining subordinate at work over a long time; the
  encyclopedia and the other entries of the module menu; three or more players. A faction per player: next section.

## Stations with a faction per player (19 Nov; two clients on one PC, the stock menus clicked without the PC's mouse)

Factions mode (`--mode factions`): each player is a faction of its own, with its own money, blueprints, stations
and ships. Each player had a station, a construction vessel and a freighter of its own faction from the start of the
run (test fixtures), and built a second station by clicks.

- **What was wrong, and is fixed:**
  - **Player 2's menus showed player 1's property.** The map's "Property Owned" listed player 1's station and ships,
    player 2's own station was drawn as a foreign one, and its Logical Station Overview showed "???" in every node.
    The stock menus ask for "the player's" faction, which was player 1's on every client. Now each client's menus
    and HUD see that client's own faction as the player's faction: player 2 sees its own stations and ships, its
    own money, its own station's data.
  - **The map stays the one map everybody shares:** sectors and other factions' stations a player 2 sees carry
    their names as they do for player 1 (before the second fix they were all "Unknown").
  - **Player 2 could not give its ships orders from the menus.** "Trade for commander" ran on both clients and
    the game refused the order (it takes orders for the player faction's ships only). Orders, order queues and
    their parameters now run as the ordering player's faction. Player 2 made its freighter its station's trader.
  - **Player 2's station plan vanished.** "Confirm module changes" ran on both clients, and the station had no
    planned module a moment later. The game logged why: "Failed to create 'manager' of
    'buildstorage_gen_base_01_macro' as no character definition was found". The game's list of people names "the
    player faction" and no faction of a session, so player 2's build storage had nobody to process its plans. A
    player's own faction now draws its people from the player faction's list, so its build storage, stations and
    ships get managers and crew as player 1's do.
- **What was clicked, and ran on both clients at the same tick with the same result:** player 2: the map and its
  property list, the station overview (a manual price, a trade ware), a plot with its licence fee paid from player
  2's own money, a module put into the plot and confirmed, its own construction vessel assigned, its freighter as
  the station's trader. Player 1 the same, as before.
- **Proof:** `station_build_test.py run --mode factions` passed end to end (run tf8): both players' 15 steps at the
  first try, both modules standing on both clients at the same reading (26440 and 30040), 101 readings equal, in
  sync for all 30,573 ticks. The coop test passes unchanged on the same gate.
- **What a player should know:**
  - Players see each other's stations in full (as in coop); what a station of yours can build is your faction's
    own blueprints.
  - The game's own station manager scripts do not yet treat a player 2+'s faction as a player: a station of player
    2 kept its whole account (2,000,000 Cr) where player 1's manager handed the surplus back to player 1.
- **Not run:** hiring another faction's construction vessel as player 2, the manager menu and the budget as
  player 2, a faction per player with three or more players, a player who joins later.

## Building a station and trading with its build storage over the internet (7 Dec)

The user's 2-player internet game of 7 Dec (0.26.3-pre1, player 2 built a station far from player 1) reported that station
building went wrong and that trading with a build storage's wares did not work. Both turned out to be menus that read
the world right after a call that, in a session, happens a few ticks later on every client.

- **The station plan vanished after "Confirm module changes".** The stock menu reloads the station's planned sequence
  0.1 s after its commit. X4's commit only makes the build task; the build storage's own script takes it over in its
  next turn (`event_build_added`, `process_build`), and only then is it the station's planned sequence. The session
  reloaded at the commit's apply, before that turn, so the menu read the plan from before: a new station's menu went
  empty, a standing station's showed its old plan. Measured (action test `stationbuild`, run sb1): at the apply the
  station had no planned sequence, X4 took the plan 2 ticks later. In the user's game player 2 confirmed, saw an empty
  station, pressed Confirm on the empty map (refused at the click: nothing to send) and put the same modules in again.
  Now the reload waits until the planned sequence is no longer the one the plan was made against (at most 20 s; the
  replay core's shared menu wait, X4LAN_UI_MENUS: from the click for a player's own Confirm, from the apply for another
  player's commit of the station on screen). A plan of another station by another player no longer warns "another player changed the plan
  of this station".
- **"Exchange wares" listed nothing.** The ware exchange's list (X4's `GetWareExchangeTradeList`) is made of both
  containers' virtual cargo, which exists only while `SetVirtualCargoMode` is on for them. The menu sets the mode and
  reads the list at once; in a session the mode is a replayed call, on a few ticks later. So the exchange menu was empty
  for every player and every partner: a build storage, a station, another ship (run sb1: 0 wares for both players, the
  freighter and the build storage). In the user's game player 2 opened the exchange with its build storage three times
  and confirmed nothing. Now the open exchange menu reads its list again once its modes have run (once, before an
  amount is set). The scripted `exchange` test had not seen it: it waits for the modes before it reads the list.
- **Other pages of the station menu that read right after a delayed call** (checked 7 Dec): the plot's licence and size
  (redrawn when they land, since 17 Nov); the build storage's money (Confirm, Accept Estimate) and its "Ware orders"
  (trade rule, price modifier, a ware's price): drawn at once from the world before the call, then drawn again by the
  menu's refresh when the call has run (the input delay); a module's loadout is the construction map's own until
  Confirm (no delayed call); the default equipment level keeps the menu's own value; "Assign or hire a Builder": the menu
  lists the vessel by itself once its order has started (run sb2).
- **The test:** `python tools/dev/action_tests.py run stationbuild --snapshot SAVE --gate-dll DLL` (or `--overlay-only DIR`
  for the second test PC): each player in a sector of its own builds a station through the stock menus (plot, licence,
  the station menu, the stock plan `arg_mining_outpost` loaded by the menu's Load dropdown, Confirm, Accept Estimate, the
  price modifier, its own construction vessel through "Assign or hire a Builder") and moves hull parts from its own
  freighter into the build storage through the trade menu's exchange (the slider's own handler, Confirm). Player 1's
  first Confirm runs with the reload as it was (op `sb_settle`, test only), the A/B of the fix.
- **Proof (run sb2, 7 Dec, second test PC, hotfix X4, 150 ms, players in cluster_01 and cluster_15, 0.85x real time):**
  both players' 37 and 46 steps; each menu showed its 3 confirmed modules once X4 had them (the wait: 8 to 9 ticks from
  the click), the exchange menu listed 3 wares (0 before its read again), the slider set 100 hull parts, the order ran on
  both clients at the same tick and 100 hull parts arrived in each build storage; builders assigned and listed; 82
  readings of the build storages the same on both clients; world, records and inputs equal at all 12,606 ticks (7 world
  captures). The A/B's old reload showed the plan on this PC: its test clients draw slower than X4 takes the build task
  (2 ticks after the apply), so the race the user's game lost is won here by chance; the wait removes it.

## Player actions, tested without a person (built 17 to 19 Nov; two scripted clients on one PC)

`tools/dev/action_tests.py` runs one scenario in a live two-client session: both players do a chain of player
actions, and the test checks that each action happened in the game and that the two clients stayed in sync.

```
python tools/dev/action_tests.py list
python tools/dev/action_tests.py run trade --snapshot SAVE.xml.gz --gate-dll x4lan_gate_64.dll [--first-profile N --lanes DIR --display N --tile-skip N]
python tools/dev/action_tests.py report trade CLIENT1.log CLIENT2.log [--run RUNDIR]
python tools/dev/action_tests.py plan trade
```

- **How a scenario runs.** Every client's plan holds the fixtures (X4's docking computer on the players' ships,
  money, fleet ships handed to the player faction, deployables and cargo for a ship) and one chain for its own
  player: steps that each begin when the one before has ended, because flying and docking take as long as they
  take. A step makes the calls a stock menu makes, or presses the menu's own handler (the function a button's click
  runs). Nobody moves a mouse: what a person sees on the way is covered only as far as the handlers go.
  (`tools/dev/station_build_test.py` clicks with a real mouse.)
- **What every run checks.** No client's gate stopped; each chain ran to its last step; the same readings taken at
  the same ticks on both clients are the same text; the world, the players' records and their inputs agree at every
  tick. The whole world is compared every 1,800 ticks (a capture); a run goes on to the capture after its last
  step, and a run without one fails. Every capture is logged per object, so a run whose world differs names the
  objects that differ; every tick's runtime ID allocations are logged by caller. Each scripted action also asks
  whether the menu entry it stands for is open to a person in the session: a script's own calls pass where the
  session refuses the click.
- **The scenarios** (the snapshot is the two-player one; exit code 0 when every check passed):
  - `trade` (passes): each player flies to the food factory MMJ-623, docks, opens the trade menu with the dock
    menu's Trade button, sets 20 food rations and presses Confirm, undocks when X4 grants it, flies to the shipyard
    NLN-075, docks and sells them the same way. Both players' holds and the account read the same on both clients;
    in sync at all 8,174 ticks of the run of 17 Nov.
  - `orders` (passes): each player tells a fleet fighter to fly to a place 28 km off, to explore the sector, to
    patrol it (the order queue), sets Patrol as its default behaviour, and sends a second ship to dock.
  - `orders2` (passes, 18 Nov): more of the interact menu's orders, each given to a fleet fighter by each player:
    follow another ship (within 2 km of it 15 to 19 s after that one arrived 6 km away), protect a station, collect
    the 20 energy cells the player dropped, pick up a satellite the player launched, attack whatever is in range at
    a place (two Xenon fighters lost their shields), withdraw from combat. In sync at all 5,627 ticks, three
    captures of the world; two runs gave the same ticks to the digit.
  - `shipbuy` (passes): each player buys a scout at the wharf AVK-777 as the ship configuration's Confirm does;
    both are paid for and built (about 160 s of game time), in sync at all 5,071 ticks.
  - `crew` (passes for both players since 19 Nov evening): fire a crew member, fire the captain, promote the crew
    member that is left to captain; then dock at a station and hire a person of the station for the fleet ship (the
    comm, the Hire choice, the map's Hire button; the fees were 479,200 and 1,213,800 Cr). Each player talks when
    nobody is in a conversation (X4 has one at a time), checks the conversation is its own and ends it after the
    hire. `--no-conversations` switches conversation owners off: player 2's hire is refused then, as before.
  - `refit` (passes for player 1; `refit --ai-dock` passes for both players since 21 Nov): dock at the wharf, order
    the wharf's high preset for the docked ship (travel engines mk2 to combat mk3, shield mk1 to mk3, lasers mk1 to
    mk2), undock when it is done. By the autopilot player 2's own ship does not reach its pad (see the wharf below);
    with `--ai-dock` both ships dock by X4's own AI, and both are refitted since the ship trader's fix below (run
    20261121-153401: exit 0, in sync at all 10,962 ticks). `refitorder` refits a fleet ship for both players.
  - `refitorder` (passes for both players, 20 Nov): each player orders the wharf's high preset for a fleet fighter
    out in space, as a person does it from the map (the ship selected, the wharf's "Upgrade", the configuration's
    Confirm). X4 gives the ship its Equip order with the build task, and the ship's own pilot flies it in and docks
    it (68 and 80 s after the order; both ships at the wharf at the same time), the wharf refits it (player 1's: combat
    engines mk3, shield mk3, lasers mk2; player 2's, which had those engines already: its second shield to mk3) and X4
    undocks it after. Two runs, in sync at all 9,239 and 9,238 ticks.
  - `repair` (passes, 18 Nov): each player sends a fleet fighter with half its hull to the wharf to dock and has it
    repaired there (the ship configuration's Confirm with a repair: 16,699 and 21,479 Cr). Both ships were docked at
    the wharf at the same time; each hull was whole within a second of its order. In sync at all 3,847 ticks.
    `repair --own` (passes, 21 Nov): each player's own ship instead, docked by X4's own AI (11,085 and 11,856 Cr).
  - `wing` (passes, 18 Nov): each player makes one fleet fighter the subordinate of another ("Assign as
    subordinate", assignment Defend), sends the leader 8 km off, orders the leader to attack a Xenon fighter, and
    removes the assignment. Ten seconds after each leader arrived its subordinate was 557 m and 976 m from it. The
    fight is a real one: player 2's target was destroyed after about 58 s, player 1's was down to 19 % shield when
    the test's 80 s were over. In sync at all 3,756 ticks, two captures of the world.
  - `shipsell` (passes, 18 Nov): each player sends a fleet fighter to the wharf to dock and sells it there (the
    map's "Sell ships" confirm). Sold for 1,701,612 and 1,202,466 Cr; the account went from 10,000 to 2,914,077 Cr
    on both clients; in sync at all 3,771 ticks.
  - `crewmove` (passes, 18 Nov): each player moves a service crew member from one fleet ship to another (the crew
    transfer's Confirm). X4 lists the person on the other ship at once and counts it aboard six to ten seconds
    later, also when the ships are 58 km apart. In sync at all 1,982 ticks.
  - `fleettrade` (passes, 18 Nov): each player has a fleet courier buy 20 food rations at MMJ-623 (a trade order
    from afar), sends it to the shipyard NLN-075 and has it sell them there. In sync at all 9,287 ticks, five
    captures of the world.
  - `deploy` (passes, 18 Nov; the last two steps 19 Nov): each player renames its own ship, launches a satellite,
    a nav beacon, a resource probe, a mine and a laser tower from it, drops 20 of the 50 energy cells in its hold,
    switches its mine off and on again and has its satellite destroy itself (the interact menu on a deployable).
    All ten deployables were out on both clients; each satellite went off and on and was no longer working half
    a second after its self-destruct. In sync at all 2,053 ticks.
  - `rules` (passes, 18 Nov): each player makes a blacklist, a fight rule and a trade rule for the faction (the
    global orders of the player information menu), sets the first two for its own ship, renames the blacklist and
    removes the trade rule. Both clients list the same rules with the same IDs; in sync at all 2,053 ticks.
  - `systems` (passes, 19 Nov): each player puts a weapon of its own ship into a second weapon group and makes
    that group the active one, switches flight assist off and on, travel mode on and off; then sets a fleet
    warship's turrets as the map's loadout page does: all turrets to "attack fighters", one turret (a frigate's)
    or one turret group (a destroyer's) to "missile defence" and disarmed, all disarmed, all armed, the defence
    drones to another mode and disarmed. Both clients read the same settings of all four ships throughout; in
    sync at all 1,967 ticks.
  - `settings` (passes, 19 Nov): the player information menu. Player 1 sets the faction's standing order for
    "attacked" (to its first answer, then its second), switches "ships wait for the player" off and on and names
    the faction; player 2 sets the standing order for a found abandoned ship, the resupply level, the turrets'
    default mode, the paint and the logo; each sets its own ship's answer to "attacked" and its resupply level.
    One faction, so both clients read all of it the same; in sync at all 2,012 ticks.
  - `storage` (passes, 19 Nov): each player has a fleet fighter dock at a fleet capital ship (a carrier, a resupply
    ship), puts it into the ship's internal storage and retrieves it ("Put into storage", "Retrieve from
    storage"). X4 greys the first entry out for some seconds after a docking; the script waits as a person would
    have to. In sync at all 3,786 ticks, two captures of the world.
  - `claim` (passes, 19 Nov): the fixtures give a fleet frigate two marines and put an ownerless scout 1.5 km from
    it; each player has its frigate claim it (the interact menu's "Claim"). A boarding pod flies over and the ship
    is the player faction's 18 seconds later, with the marine as its pilot. In sync at all 1,984 ticks. The
    scenario first sets the standing order for a found abandoned ship to "ignore" without the question;
    `--ask` leaves the question on (see the findings).
  - `wingset` (passes, 19 Nov, on the gate built that day): each player forms a wing of two fleet fighters,
    switches each of the group's five settings off and on (attack on sight, dock at the commander, reinforce the
    fleet, respond to distress calls, resupply at the fleet), changes the group's role from defence to attack,
    names the fleet and moves the subordinate to a second group. In sync at all 1,988 ticks.
  - `mining` (passes, 19 Nov): each player has a fleet miner drop two resource probes at places three kilometres
    off (the interact menu's "Deploy" on a place of the sector: an order in two parts, see the findings) and,
    where the sector yields ore, mine it ("Mine"). All four probes were out 20 to 24 seconds after their orders.
    The snapshot's sector yields nothing to mine, so the "Mine" order is reported as not given. In sync at all
    3,837 ticks, two captures of the world.
  - `routines` (passes, 19 Nov): each player gives a fleet courier automatic trading of food rations and a fleet
    miner automatic mining as their default behaviour (the map's behaviour page: the routine, its ware, this
    sector as its range, Confirm). All four ships have the behaviour on both clients. What a routine then finds
    is the game's: player 1's courier bought and sold on its own (the account went from 60,000 to 21,232 and on
    to 68,624 Cr), player 2's found no second deal in three minutes, and the miners stayed where they were. In
    sync at all 9,187 ticks, five captures.
  - `hostile` (passes, 19 Nov, gate of that afternoon): each player marks a neutral Argon freighter as hostile (the
    interact menu's "Mark as hostile" and the Yes of X4's question). Both freighters read hostile and enemy on
    both clients a moment later; in sync at all 2,020 ticks.
  - `exchange` (passes, 19 Nov): each player has a fleet courier hand 30 of its 50 energy cells to a fleet capital ship
    (the map's ware exchange between two ships of the player's: the trade menu in its exchange mode sets virtual
    cargo on both ships, lists the exchange offers, Confirm). The courier docks at the capital ship and the wares
    arrive there a few seconds after they leave its hold. In sync at all 5,618 ticks.
  - `tradeloop` (passes, 19 Nov): each player puts a fleet courier on repeat orders (the behaviour page) and gives it a
    buy of 20 food rations at MMJ-623 and a sale at NLN-075 (the trade menu's loop Confirm, see the findings). A fleet
    fighter first docks at NLN-075 so the faction knows its offer. Both couriers bought, sold and bought again on
    their own: the queue went round. In sync at all 14,635 ticks, eight captures of the world.
  - `claim --answer` (passes, 19 Nov, gate of that afternoon): the frigates' questions stay on; player 1 answers
    its frigate's question (the key on the notification) and picks "Claim it" in the conversation that follows,
    and the frigate sends its marine by itself; player 2 presses the key too and is refused, as every
    conversation is to players 2..N.
    Player 1's answer was raised on both clients at the same tick, and its frigate claimed the scout; player 2's
    was refused with a notice, and its claim by order after the questions landed. In sync at all 3,846 ticks.
  - `claim --answer --answer-by 2` (passes, 21 Nov): any player answers a fleet ship's question since 21 Nov.
    Player 2 answers the first question and picks "Claim it"; the answer took the conversation for player 2 (as a
    player's own conversation start does), so the conversation was player 2's, and frigate 1 claimed its scout by
    itself. Player 1 pressed the key two seconds later: nothing raised (the question was over). Player 1 then had
    frigate 2 claim the second scout by order. Player 2's answer raised on both clients at tick 993; in sync at all
    3,843 ticks. A second answer while a conversation runs is refused alike on every client ('busy').
  - `mapopen` (a diagnostic, passes): one client keeps the map open for 100 seconds and nothing else happens.
- **What the tests found and what was changed for it:**
  - The trade menu's Confirm button was refused to a person: it stood on the list of blocked order entries and
    nothing reopened it. The scripted trade passed all the same, because it made the button's calls itself. Open
    now with the trade family.
  - Two functions of the stock menus are named like order entries and order nothing: the trade menu's amount
    helper and the interact menu's icon text. Both were refused with the order entries, so the trade sliders set no
    amount and every order entry's text began with a 0 where its icon belongs. Both are left alone now.
  - The interact menu's Explore, Protect, Collect, Mining and the other order entries that make only the calls the
    orders family shares were refused to a person. Open now. Run since, by the calls the entries make: Explore,
    Follow, Protect station, Collect drops in radius, Collect (a deployable), Attack in range, Withdraw from combat.
  - Setting a ship's default behaviour did nothing: the parameter of the planned behaviour went to the wrong
    order, and the confirm's reset of the order loop was refused. Both fixed (the second in the gate DLL); the
    behaviour page's Confirm is open.
  - A ship purchase jammed the buyer's actions for good: its record went out in 200-byte parts, and beside the
    player's flight record only 185 bytes of a tick's packet are left for one. The part stayed first in line and
    nothing behind it was ever sent (found the same evening by the station test with a station plan; fixed there).
  - "Remove assignment" did half its work (18 Nov): X4's call that takes a ship out of its wing was not shared, so
    it was refused, while the two calls after it went through. The ship got its new default behaviour and kept its
    commander. "Assign as subordinate" was refused to a person although its calls for the plain case are all
    shared. The station test found the same two the same morning by clicking the menus and fixed them (the call is
    shared, both entries are open; the assignment "position defence" and a fleet's planned ships stay refused with
    a notice). That fix is the one in the code; `wing` passes on it.
  - X4 answers "trade computer busy" to an undock for about three seconds after a docked trade. An undock sent
    in that time is still replayed and goes through if the computer is free by then; the dock menu itself does not
    offer the button that early.
- **Found on 19 Nov, and what was changed for it:**
  - **A fleet ship that asked its player for orders parted the clients.** A frigate of the player's saw the
    abandoned scout and asked what to do: the stock script `player.interaction`, an interactive notification with
    the pilot's face. Its picture was started and ended by each client's own UI, at ticks of that client's own,
    and the script waits for both events. Runtime IDs differed from tick 1186, the inputs from 1465, and at the
    next capture 3,677 objects moved differently. The same script speaks for every fleet ship that reports an
    attack, a police halt or a lockbox with the question switched on. The picture of such a notification is now
    the simulation's, as a mission's call already was: it starts in the script's action on every client and ends
    with the script's stop. The same run (`claim --ask`) is in sync at all 9,222 ticks, five captures. Answering
    the question is still refused to every player (the UI's call is not shared): the ship acts on its standing
    order after ten seconds.
  - In that run one of the two claims failed, on both clients alike: the pod reached the scout while the
    notification's camera made the place "visible", and X4's claim script lost the pod when the place stopped
    being visible in the three seconds between attaching and claiming (the script's own comment warns of it).
    The game's, not the session's; without the question both claims land.
  - **"Deploy" on a place of the map was refused for a fleet ship.** The order carries its place, the macro and
    the amount: 223 bytes, and one event of a player's actions holds 160. It was refused as too long, so no fleet
    ship could be sent to drop a satellite, a probe or a mine. An order that long now travels in parts (up to
    four) and runs when the last has arrived, on every client at the same tick. `mining` gives two such orders
    per player.
  - **A wing's group settings were refused to every player** (listed as a known fault on 18 Nov): the five
    switches of a subordinate group, the group's role and a fleet's name are shared now (seven more calls of the
    faction family), and the interact menu's "Change assignment" is open, except for a fleet's planned ships and
    the position defence, which stay refused with a notice. `wingset` runs all of it.
  - **The trade menu's Confirm in its loop mode was refused to a person.** A fleet ship on repeat orders gets
    its buy and sale orders through it (SingleBuy, SingleSell); it was on the list of blocked order entries and
    nothing reopened it, although its calls are all shared. Open now; `tradeloop` runs it.
  - **Answering a fleet ship's question was refused to every player.** Player 1's answer (the key or the click on
    the notification) is shared now: the click names an interaction that is each client's own, so it travels as
    the notification's place among the ones the simulation started, and every client raises the answer for its
    own interaction of that notification at the same tick. The conversation that follows is player 1's, as every
    conversation is; players 2..N are refused with a notice. Note: while player 1 is in that conversation X4 lets
    no other ship ask (one question at a time, for the one MD player).
  - **"Mark as hostile" was refused to every player.** X4's call names another faction's object and passes two
    floats and a double; it is shared now as a faction call whose object may be anybody's but another player's
    ship.
  - The snapshot's sector yields nothing to mine (a scan of 1,681 places around each miner found no ore and no
    other resource), so the "Mine" order is not given there and a miner on automatic mining stays where it is.
- **The launcher's change of 18 Nov, run live** (19 Nov): a session started beside others on the first profile
  pair (`X4LS_BESIDE=1`, `X4LS_FIRST_PROFILE=0`) freed its own last client's instance mutex ("client 2: released 1
  instance mutex handle(s)"), and the other sessions' clients had none left to free; `rules` passed on it.
- **Regression on the gate of 19 Nov afternoon** (all of this section's changes): every scenario of this section
  run again, 28 runs in all, each in sync to its last tick (1,976 to 14,658 ticks); exit 0 for all but `crew`
  (the hire of player 2, known) and `claim --ask` (below). The first runs of `claim --answer`, `exchange` and
  `tradeloop` failed on mistakes of the tests (the moment of player 2's answer, the exchange mode's virtual cargo,
  a sale order with no offer in sight); fixed and run again.
- **Runs on the merged state of 19 Nov afternoon** (this branch with integration 43957e3f in it, merge 972482b8,
  gate built from that tree; integration took it as 9abd20d8): `hostile`, `claim --answer`, `wingset`, `mining`,
  `settings`, `exchange` and `tradeloop` pass. `trade` ran seven times: five in sync to the last tick, and twice
  a police traffic ship (`ship_arg_xs_police_01_a_macro`) moved differently on the two clients, from the capture
  of tick 3600 and from 9000. That is the open traffic ship fault below; the station walk work found the same
  first sign there (a ship's dock approach that starts some steps apart, from a ship that already moves
  differently). (`native_gate_zone_pending` was not on in any of these runs: it became a default only after.)
- **Fixed on 19 Nov evening: players 2..N talk and hire.** A conversation now belongs to the player who started it
  (`native_gate_conversation_slots`, a session default; the first form of 11 Nov, never merged until now, plus a fix
  found by the first live run: the gate's push of a conversation call still took player 1 alone). The start runs as
  that player's on every client, every conversation event reaches MD in that player's scope, the dialog choices, a
  menu's return and the hire fee are that player's alone. `crew` (run 20261119-195325): player 1 hired at the wharf,
  then player 2 at the shipyard through its own conversation; in sync at all 5,529 ticks. One conversation in the
  world at a time: another player's start is refused while one runs, the same on every client.
  - A conversation's dialog and the menus it opens show on its owner's screen only (the conversation itself runs on
    every client): before, player 1's hire map stayed open on player 2's screen. Run 20261119-202543: each client showed its own conversation's dialog and hire menu and held back the other player's; both players hired; in sync at all 5,539 ticks.
- **Three things the tests had to learn from the game** (no fault of the session):
  - A ship's sale is one unit: the money and the sale. The map's "Sell ships" confirm is shared as that unit. A
    script that made the two calls apart had its money refused (the session moves money only between a player and
    its own property outside such a unit) and sold both ships for nothing.
  - A station's trade offers are known to a player only while one of its ships is near the station. A freighter
    10 km from the shipyard could not be told to sell there: there was no offer to pick, for a person neither.
  - X4's count of a ship's satellites, mines and so on (`GetNumAllSatellites`...) counts the kinds, not the units.
- **Runs on the merged state** (this branch with the integration branch of 18 Nov 05:10 in it, gate built from that
  tree): `wing`, `repair`, `rules` and `trade` pass.
- **A client that went away, and why** (18 Nov): four times that night a session on this PC lost its second client:
  X4 gone with exit code 1, its log ending mid-run, no crash note of the gate, the first client playing on. Another
  session's join-test script took the first "pid N" of its join launcher's log for its own joiner and ended that
  process when the test was over. The first such line was "beside X4 pid N: released 1 instance mutex handle(s)":
  another session's client, whose instance mutex the join launcher had just freed from outside. Only a session on
  the first profile pair kept that mutex in its last client, so only those lost one. The script is corrected, and a
  session started beside others (`X4LS_BESIDE=1`) now frees its last client's mutex itself
  (`session.frees_last_client`), so no other launcher's log names its client. In a report the sign is "in sync at
  all N ticks both clients logged" with N far below the ticks of the chains.
- **Two desyncs these scenarios reproduced, and their fixes** (both fixes are the station test's; the scenarios
  proved them):
  - `refit`: only client 1 read the wharf's build tasks, and at the capture of tick 5400 a ship at the wharf
    existed on client 1 only. With the build update kept out of a menu's read (the fourth lazy target) the same
    run agrees at all 9,293 ticks.
  - `crew`: player 1's hire conversation opened the "Hire Staff" map on player 2's screen, where it stayed open,
    and from the capture of tick 3600 two or three NPC ships of one zone flew differently on the two clients, three
    runs of three. An open map refreshed the engine settings of every ship it showed, on that client only. With
    that refresh kept out of a session's steps (the fifth lazy target) the same run agrees at all 9,306 ticks.
- **Known faults.**
  - The script ops that remove a blacklist, a fight rule or a trade rule failed with "wrong number of arguments"
    (a Lua `assert` as a call's last argument passes its message too). Test code only; fixed, and `rules` runs one.
  - A desync, reproduced twice (17 and 18 Nov, `refit --together`): from the capture of tick 10800 one police
    traffic ship (`ship_arg_xs_police_01_a_macro`, made at tick 6568 in the wharf's zone) moves differently on the
    two clients, and client 2 removes it at tick 10888 while client 1 still has it 160 ticks later. Everything
    else in the world, the players' records and the inputs agree. In both runs a player's ship stood still near
    the wharf for minutes (see the next point). Of two runs with the players in turn, one was in sync for all
    18,297 ticks; in the other a traffic ship of that zone with its five parts existed on client 2 only from the
    capture of tick 7200 (runtime IDs apart from tick 7129). It matches the station walk test's open fault (a
    traffic ship that leaves at different ticks, after which one client reuses a ship and the other makes one);
    the runs are handed to that work.
  - The wharf AVK-777: all 18 pads for small ships are on its build module, 3.2 km from the station's centre, nine
    on each side. X4's autopilot reaches the first pad given out (it ends 74 m from it and X4's docking computer
    lands the ship). For the second pad (the next one, 40 m away) it ends 3.5 km short, 2.3 km from the station's
    centre, and ends at once whenever it is started again, whichever player gets that pad. Since 19 Nov the test
    then flies the autopilot to the ship docked nearest the pad (`tools.dock_neighbour`, the other player's ship
    on the next pad) and starts the approach again from there: the ship gets to 294 m of its pad and stops there;
    the dock key at that point gives the grant back. Both clients agree in every run (refit in sync at all 11,040
    and 11,070 ticks). The steering path jobs held at the phase points (dafdbc2e, the police ship's fix, gate
    build-sw58) do not change it: two runs of 19-20 Nov stop at 304 m in the same place, in sync at all 11,001
    and 11,006 ticks.
    Measured on 20 Nov (the dock step logs the ship's and the station centre's places in the pad's own frame, and
    the test takes pictures at the stall): the pads lie in a row inside the open frame of the build module, beams
    over them; the first pad is the row's end. Player 1's approach comes in from beyond the end of the module and
    along the row 65 m over the pads, and lands from 56 m over its pad. Player 2's approach and the detour both run
    the ship into the module's inner wall 200 m up (picture: 0 m/s, the wall filling the view). Since 20 Nov the
    dock step then flies the ship by its flight keys, as a person flies it (`hop`: speeds aimed at each point of a
    route in the pad's frame; the refit scenario gives player 1's lane, moved to the second pad): it reaches the
    approach point, X4's docking computer takes the ship over by itself and lifts it to 156 m straight over the
    pad, and there it holds, also after player 1 has left and the wharf builds nothing; the dock key gives the
    grant back, a new request gets the same pad. Both clients agree throughout (runs 20261120-012919 and -014328,
    in sync at all 11,042 and 11,014 ticks). Open: why the docking computer holds over that pad (X4's own docking;
    the first ship's descent from 152 m was not held). Ships that their own pilots fly in by an order (`refitorder`,
    `repair`, `shipsell`) dock without help, two at a time: in `refitorder` they sat in the docking bays 436224 and
    436225 (read as the bay a docked ship is in, `ship_look` bay=), so X4's ships were not given the pad 436331 the
    players' second ship gets.
    `refit --no-detour` keeps the old stranding, `--no-hop` the stop at the wall. The `crew` scenario sends player 2
    to the shipyard.
  - `--ai-dock` (any scenario; a test and debug tool, 21 Nov): the players' own ships dock by X4's own AI, the way a
    fleet ship docks when it is ordered to, instead of by the autopilot. X4's autopilot is not made to dock from end
    to end: it flies to a dock's approach point (`aiscripts/move.autopilot.xml`) and leaves the landing to the
    docking computer. X4 has an MD action, `dock_player_ship_at`, that no script of the base game uses: it asks the
    station for a dock and, when the dock is granted at once, gives the ship's steering to the AI and runs the fleet
    ships' dock order (`aiscripts/order.dock.xml`: the dock's entry path, its dock path, the landing) on the
    player's ship computer. The step (`ai_dock_station`) flies the autopilot to the station, stops it within 9 km and
    signals our MD cue `AiDock`; the signal travels as the player's other script calls do, and for players 2..N the
    cue runs in that player's scope, so it docks that player's ship on every client. No dock granted (all taken):
    asked again every 20 s. `ai_dock` alone sends the signal once.
    `refit --ai-dock` (run 20261121-143158): both players docked by the AI, player 2 at the wharf's second pad
    (436331) for the first time, at tick 3821; on both clients the cue docked the asking player's ship; in sync at
    all 16,146 ticks, eight captures of the world. Player 1's refit ran (ticks 3319 to about 6900); player 2's was
    ordered on both clients and stayed in the wharf's queue for the 9,000 ticks after player 1's was done. With
    `--lead 2` (player 2 first, alone at the first pad; player 1 docked by the AI at the second) player 2's refit
    stayed queued all the same and player 1's started at once: a players 2..N fault, not the pad's.
  - A wharf refits every player's own ship (fixed 21 Nov). The station's ship trader
    (`aiscripts/build.shiptrader.xml`) starts a queued upgrade of a docked ship when the ship's Equip order has
    started (its own pilot flew it in) or when the ship is `player.controlled`. The ship trader is the station's
    script and runs outside every player's scope, where that is player 1's ship; a player 2..N's own ship has an
    Equip order that nobody starts (`ship_look`: `Equip/ready`) and so its upgrade stayed queued for good: the dock
    menu said "there is a scheduled upgrade for this ship" and showed no timer. Now the session's player groups
    (`native_gate_player_groups`) keep the list of what every player controls on every player's entity, and a patch
    of the ship trader's test (`tools/dev/native_gate_player_refit.xml`, X4's own diff loading, one added clause)
    also takes a ship in that list. Without the gate the list is never set and the test is the stock one.
    `refit --ai-dock` (run 5 of 21 Nov): both players docked and refitted, player 2's upgrade with X4's timer in the
    dock menu ("Waiting for upgrade to finish"); the wharf has one build processor, so the second refit starts when
    the first is done. A refit of the wharf's high preset (two engines, the shield, two lasers) takes about 2 minutes
    of game time (3,600 ticks at 30 a second). `refit_why` (MD `RefitWhy`, read only) logs each queued build of a
    station with the parts of that test. A player's own ship is repaired at a wharf without such a patch: the dock
    menu's repair signals the station (`repairs_initiate`), and the ship trader repairs any ship docked there.
    `repair --own` (run 20261121-155134): both players' own ships, damaged to 50 % by the fixture, docked by the AI,
    paid and repaired to 100 %, undocked; in sync at all 5,575 ticks. The ship trader's other repair start (a ship
    that docks with a Repair order and is `player.controlled`) is not reached in a session: the replay refuses
    orders for any player's own ship.
  - `refit --lead 2` (17 Nov): the wharf took player 2's refit and left it queued for the remaining 8,000 ticks
    (player 1's, in the other runs, starts after about 350 ticks). Open.
  - Every player's own Plot course (fixed 21 Nov; scenario `guidance`, passes for both players). A course is its
    client's own: the map's Plot course and Remove course stay local and X4's Guidance script runs for that client.
    A player 2..N's course was made (the call runs in that client's presentation scope, where X4's player object
    holds that player's state) but not kept: the scope gives back every change of the player's active mission, so
    the HUD showed nothing and Shift+A had no target. Now a change made while the Guidance script ran in the scope is
    kept as that player's active mission on its own client (players/missions/mission_owners.h; the script RNG counts the
    script's frames), as player 1's own course has always been the canonical one on client 1 alone. A patch of the
    stock script (`tools/dev/native_gate_player_guidance.xml`, X4's own diff loading) notes whose course it is and
    checks arrival from that player's ship (from player 1, the course never ended), and in a session it no longer
    signals the ship computer that a course ended or moved: the course is one client's, the autopilot listening there
    runs on every client, and that signal on one client alone would stop or turn it there only. An autopilot started
    for a course flies on to its target and ends there; a new course while it flies wants Shift+A again.
    Fixed 24 Nov: a player 2..N's autopilot no longer ends unheard at a zone change. Its ship computer took its attention
    from the cockpit, which follows its ship; some zone changes dip the ship's attention below visible for one tick, and
    move.autopilot (which runs only from visible) then switched to an empty block and ended without its own end:
    autopilot on, the drop out of travel, the gate and the arrival unheard until Shift+A (the user's rk7 and rk8
    flights; the mission sweep's gm:GM_DeployInPlace at tick 3280 every time). X4 keeps the room of its own player
    inroom, so player 1 never had it; now a player 2..N's room is inroom too (`native_gate_pilot_slots_room_attention`,
    on by default, `players/slots/pilot_room_attention.h`; status `rat=` in PILOT_INPUTS). Run of 24 Nov on the diagnostic
    branch (gm:GM_DeployInPlace, both players, 9,763 ticks, 0 mismatches): player 2's computer inroom from tick 37, no
    dip at 3280, its script heard the approach at 4627 and ended the flight itself.
    The toggle for players 2..N (25 Nov): in a scripted rk15 course run, client 2's second ToggleAutoPilot answered
    false and left player 2's autopilot on (`UI_REPLAY_STATUS captured=` and `passed=` unchanged). ToggleAutoPilot
    (0x72bdc0) chooses stop or start by X4's player's autopilot word (0x2f4b7d8, which `IsAutoPilotActive` and the
    HUD's autopilot icon read; per slot), and the test op ran in the probe's canonical frame, where that word is slot
    1's: it took the start branch for slot 1's player and answered false before reaching a capture. No capture guard
    is involved (AutopilotStop is captured with no repeat check). A person's toggle (the docked menu's autopilot button
    and the map's Shift+A, both `C.ToggleAutoPilot(false)`) runs in that client's presentation scope, where X4's
    player and that word are its own. Runs on rk16 (cadet start, three-player session, one X4 each): players 1, 2 and 3
    each start the autopilot to the story's objective by the toggle and stop it again, then the same by the Shift+A
    key (each step seen within 6 ticks, the key's stop within 1); both UI calls captured, none refused. The op is now
    scoped like those clicks (`K.SCOPED.ap_toggle`); top-level `ap_toggle` at ticks 1845 and 2040 then starts and stops
    the autopilot for players 2 and 3 (`scope=1`) as for player 1. Release check `missions` on that tree's build (rk9 save,
    two clients, 14 minutes, with the quick checks): PASS, 21 of 21, in sync.
    `guidance` (run of 21 Nov): each player plots a course to a different station (player 1 to NLN-075, player 2 to
    MMJ-623), sees it on its own client, flies it by Shift+A (147 and 158 km), the course ends by itself at the
    station, a second course is cleared by Remove course; in sync at all 3,841 ticks.
  - When a player 2..N's own course ends, X4 makes another mission the active one; that could be another player's
    (two-PC game of 24 Nov: player 2's course ended and player 1's Terran Cadet story became player 2's active
    mission, so player 2's next Shift+A flew to player 1's story target). Now the course's end keeps only that
    player's own missions, or none (`guidance=kept/refused` in MISSIONS_PER_PLAYER). Unit-tested; not yet run live.
  - A travel drive an autopilot left running (same game: player 2 stopped the autopilot while it charged the drive,
    the drive took the ship to 1,420 m/s with no autopilot, and the travel key only "started" the travel it already
    had). With no autopilot and no activity of the player's own, the travel key now ends such a drive at once
    (`travel_left=` in UI_REPLAY_STATUS). Why the drive outlives the autopilot for players 2..N is the ship
    computer's missing AI frames (PILOT_AI rows, open). Unit-tested; not yet run live.
  - Open: player 2's HUD showed player 1's active mission while player 2 had none (same game, before the course
    above). The HUD's mission panel (ui/core monitors.lua) reads GetMissionInfo3, which reads the manager's active
    mission (swapped in the presentation scope), only when X4 sends a mission update. Likely cause, not confirmed:
    a panel drawn before the first presentation scope and not updated since.
  - Ship Interactions for players 2..N (fixed 24 Nov; scenario `interact`). In the two-PC games of 24 Nov (rk7, rk8)
    player 2's click on the HUD's top level bar's Ship Interactions in flight did nothing: the bar (or the map)
    closed and no menu opened (`UI_DOCKED_MENU kept=N ... scope=false` right after each click). The probe keeps X4's
    automatic opens of that menu (after a conversation, a cinematic camera, a menu closing) to the client whose own
    player is docked or sits at a post; it asked that question of every open, also a person's, and in flight the
    answer is no. The Enter key opened the menu all along (X4 opens it natively, not through the Lua `OpenMenu`).
    Now the two routes a person takes, the top level bar or tabs (`Helper.closeMenuAndOpenNewMenu`) and Back from a
    menu opened out of it (`Helper.closeMenu` 'back' with its return record), open it as in stock on that player's
    own client (`UI_DOCKED_MENU kept=0 passed=0 person=N via=tab|back`; `UI_DOCKED_MENU_ARMED slot=K helper=true`
    at the start). What the menu then does (flight assist, modes, deployables, autopilot, Dock, Get Up, weapons) goes
    through the calls the replay already shares, as for player 1. `interact`: each player opens it from the bar,
    presses its Flight Assist, opens it from the map's tabs, goes to Ship Information and Back, presses Flight Assist
    again, while the other client's dock menu is watched to stay closed. Unit-tested for slots 2, 3 and 8; run live
    as player 2 alone (`x4ls play --solo 2` of a coop session, 24 Nov): the `interact` chain passed through every step
    (the menu on player 2's own ship, flight assist off and on by the replay, Back to it), and window-message clicks on
    the HUD bar's and the map's Ship Interactions, the menu's Flight Assist and the map's Back did what they do for
    player 1. The two-client `interact` run (the other client's menu kept closed) is not run yet.
  - Not shared, so refused to every player (from the session's list of calls, not run): a wing's formation, a
    fleet's planned ships (fleet units), a group's protected position, boarding. Shared since 19 Nov: the
    settings of a wing's groups and a fleet's name.
  - The answer to a fleet ship's question: any player's since 21 Nov (`claim --answer --answer-by 2` above); the
    conversation that follows is the answering player's, its dialog on that player's screen.
  - `claim --ask`, three runs of three: player 2's claim fails on both clients alike, player 1's lands; the clients
    agree throughout (9,222, 9,269 and 9,204 ticks). Read on 19 Nov with a watch of the scouts (the fixture logs each
    second their owner and attention and every ship within 3 km): a frigate's question on the target monitor raises
    the attention around that frigate to "nearby" for its ten seconds. Pod 2 began in X4's claim script
    (`aiscripts/move.claim.xml`) at low attention, was switched to the high branch when frigate 2's question came
    up, attached itself to the scout, and the question ended before the claim: the script went back to its low
    branch at its "move" label, which never claims an attached pod, and the scout stayed ownerless for the four
    minutes watched. Pod 1 crossed the other way (high, then low before attaching) and claimed. That is X4's own
    script with X4's own question picture, the same for a single player; not patched here.
  - `trade`, one run of five: the world differed from the capture of tick 3600 with the PC loaded by other
    sessions; not reproduced, objects not logged in that run, and it was before the two fixes above.
  - A fleet ship that is part of the snapshot's battle fixture stops every client when it begins to dock (the
    fixture's state sampling has no docking state in a play session). The dock order is tested on other ships.
  - Not tried: three or more players, factions mode, a hot join during any of this, the Linux gate, two PCs.


## Story calls: on their own player's monitor only, with the caller in the picture (26 Nov; one and two clients on one PC)

The showcase takes of 26 Nov showed two faults of the comm monitor ("Incoming call"):

- **Another player's call on your monitor.** On the Teladi start (`x4ep1_gamestart_dlc_mini_02`, its story "The
  Envoy"; player 2 in a Teladi destroyer of its own, no story copy for player 2) the calls of Brend Sobert and Franca
  d'Aldrino, with their subtitles, were on both clients. Player 1's story was nobody's in that session form: a session
  named the stock story scripts for player 1 (`native_gate_plot_first`) only when another slot played a copy of them.
  Now every session names the base start's own story for player 1 (the spec's and the session's `base_story`: the
  scripts with a cue `module="<base start>"`, GS_DLC_Mini_02 and Story_Unbihexium here, GS_Terran1 for the cadet,
  and the plots after that story, Story_Yaki; a session made before 26 Nov gets the same from its base start), unless
  a slot claims the stock script itself. Its frames, and the use cases its frames begin (the call itself runs in
  `md.NPC_UseCases`), are player 1's: the call, its lines and its subtitles on client 1 only, its mission in player 1's
  lists only, and its listeners hear player 1 only, as for a copy session's.
- **Noise instead of your own caller.** Both players on the Terran cadet story (the probe and missions takes): each
  player's monitor showed its own Haile Shinamon, but now and then "Incoming call: Haile Shinamon" over noise. Part of
  it is X4's own: every call opens with noise for about two seconds before the face (the stock reference below does
  the same). The other part was the gate's: X4 keeps one notification cutscene at a time, and the gate starts every
  call's picture on every client (`presentation/ui/menus/md_media.h`), so one player's call ended the other player's running
  picture on every client, and that owner's monitor was left with the caption over noise to the end of its call.
  Now one picture per monitor: a call ends the pictures of its own player and the
  everybody's ones, not another player's; another player's picture is still started on every client (the dialogue
  waits for its ready event) but renders to a texture name without the GFX system's `-rendertarget` suffix, which X4
  never renders. The cutscene manager's current notification cutscene (+0xa8) stays the same on every client, the
  newest picture: X4's request to speak skips the comm delay (about 0.7 s before a line starts) for a speaker who is in
  that cutscene, so it is simulation input. A first form set it to each client's own picture, and player 1's Envoy
  line started 22 ticks later on client 2 than on client 1 (the session split 75 ticks later; the cadet's satellite
  check split at tick 429 the same way). When the newest picture ends while another player's still runs, that one
  becomes the current one again at the next frame, on every client. Status `MD_MEDIA ... hidden=<starts>
  connected=<refills>`.
- **An empty chair instead of the caller.** The Envoy calls use the cutscene key `ShowPilot`
  (`libraries/parameters.xml` npcdummy: a speaker without a place of their own, put into the pilot seat of the anchor
  macro `cutscenecore_talknpc_02` in a black zone; `cutscenes/show pilot.xml`, an animated camera). The gate's
  stand-in for the call's camera (`determinism/attention/view_cameras.h`: under view points the call's camera raises what it films
  as X4's does) was anchored at the shot's target, the anchor macro; X4 anchors that camera at the positional of its
  animation inside it, and the seat with the speaker is raised from there. Anchored at the target, the monitor filmed
  the empty seat on every client. Now the stand-in takes X4's camera's own anchor (the target only as a fallback).
  Status `VIEW_CAMERAS ... at=<camera>/<target>`. A still call (ShowNPCFace, Haile in her cockpit) is anchored at its
  target as before.

Measured (26 Nov, the showcase's Envoy session and its scripted flight, whose step at tick 700 brings Sobert's call
at about 753 and d'Aldrino's at 1,224; PrintWindow shots of the monitor every 60 to 100 ticks):

- **What stock X4 shows** (one X4, `x4ls play --solo 1` with view points, md_media, cutscene_ready, character_play
  and shape_order off: X4's own attention, its UI starting the call, its own ready wait): the caller sits in the
  seat and speaks, Franca d'Aldrino and then Brend Sobert, and a Teladi face call between them.
- **Before** (one X4, the session defaults, with the base story and the per-monitor change, the camera anchor not
  yet): both calls on the monitor with their captions, an empty seat throughout (`VIEW_CAMERAS ids=` one anchor for
  both calls).
- **After** (one X4, the session defaults, all three commits): Sobert and then d'Aldrino in the seat, speaking, on
  every shot of their calls; `VIEW_CAMERAS ... at=2/1` (the two ShowPilot shots at X4's camera anchor, the Teladi
  still shot at its target); `PLOT_FIRST_ARMED scripts=GS_DLC_Mini_02,Story_Unbihexium`; `MD_MEDIA actions=3
  started=3 ... ui=2/0/0/0/1/2 hidden=1` (the Teladi face call was made in a frame of player 2's, whom the relay
  stands in for: not told to player 1's monitor, its picture on the hidden texture); 1,840 ticks, no error row.
- **Two clients, the Envoy session** (gate f5e9d5fe, the three commits): client 1 shows Sobert and then d'Aldrino in
  the seat, speaking, with their subtitles; client 2 shows its own target monitor and no subtitle throughout (`MD_MEDIA
  ui=2/0/0/0/0/2` on client 1, `ui=0/0/0/0/2/0 hidden=2` on client 2); every speech row of the two calls at the same
  tick on both clients (requests 753, 827 and 1,224, ends 827, 1,161 and 1,560), `VIEW_CAMERAS at=2/0` on both.
  With the showcase's scripted battle (its hostile spawns at tick 750) the session split at 1,594, after both calls
  had ended (the showcase's own takes of that flight with release rk18 split at 1,735 and 1,865); the same flight
  without the battle: both calls as above and 1,840 ticks in sync, no error row.
- **Two clients, both players on the Terran cadet story** (the showcase's cadet session, same gate): each client shows
  only its own player's Haile Shinamon (calls at 302 and at 551 and 1,082: client 1 shows the first, client 2 the
  other two; `hidden=2` and `hidden=1`), 2,200 ticks in sync. Each call opens with X4's noise before the face, as the
  stock reference does.
- **Release check, satellite with two clients** (`release_check.py satellite --players 2 --locks`, the commits'
  tree): PASS 15 of 15, M1 for both players on both clients, each player's lines on its own client only, no desync,
  census equal at 7 ticks. Its first form (the per-client +0xa8) failed there: split at tick 429.
- Not covered: two players' calls running at the same moment live (the rule is in the C test; neither cadet run had
  one), a joiner during a call, the Linux gate (no md_media or view cameras there), three or more players live.

## Big battles: a projectile's key the same on every client (26 Nov; two clients on one PC)

Both showcase battles lost sync once the fight was big: the Envoy session's 22 Teladi against 22 Xenon ships around
the two players (`tools/dev/showcase/plans.py` big_battle; split at ticks 1,594 and 1,650 here, 1,735 and 1,865 in the
showcase's takes) and the Terran cadet session's Terran against Xenon force at Mars (terran_battle; split at 2,887).
One cause in both. The hit claims (`determinism/physics/hit_native.h`, a session default) give every projectile a key at its
first ray cast; a keyed projectile's hit on a player's ship is blanked in X4's own flight and decided by the claims,
an unkeyed one's (a beam, a piercing shot, one without a key) is X4's own. The keys lived in a table of 8,192 entries
addressed by the projectile's memory address, each client's own heap, and an entry stayed 30 s. In a big battle the
table filled, and which projectiles found an entry, and so got a key, was each client's: one projectile hit player
1's ship on one client and was blanked on the other. Census every 150 ticks of the Envoy battle: equal to 1,500, at
1,650 only the health of player 1's bomber and its two weapons apart, at 1,800 player 2's destroyer, its weapons and
shield generators; `HIT_CLAIMS_STATUS` at 1,800 `full=5680` against `6190`, `keyed=7591` against `7558`, claims
refused for a missing projectile 6 against 13. The Terran battle: no claim at all, `full=185` against `387` at 3,000.
Now the table is addressed by the projectile's runtime ID (the same on every client), an entry makes room only by its
age, and it holds 32,768 entries (about 13,000 projectiles in the Envoy battle's 30 s window): every client keys the
same projectiles in the same entries, also when a window is full.

## Big battles: the camera anchor out of the census, animated parts on one clock (26/27 Nov; two clients on one PC)

The showcase's third battle (`observe`: player 2 on a Terran destroyer's bridge, player 1's fighter beside it, a Xenon
force with its destroyer, each player in X4's target view of another ship) split at 2,265 with no full projectile
table. Two causes, neither of them the battle itself.

- **The census counted each client's own view.** X4's camera anchor (`Universe+0x428`, the save's
  `<cameraanchor>`, a `camera_anchor_scene_macro` with the HUD's screen positions under it) hangs under what the
  player watches: the target view connects it to the target. Two players watching two ships hang it under two
  parents, and the census parted at 2,100 in this one object. The census now reads the anchor and what hangs under it
  as absent, on both gates (Linux `Universe+0x448`, found from `SetPlayerCameraTargetView` in both binaries).
- **A turret's deploy ran on two timelines.** The first real difference was one shot more on client 1 at 2,264, from
  turret `0xa317a` of player 2's destroyer (`WEAPON_FIRE_RNG shots=`). Its target pick at 2,256 checks the arc against
  the turret's launch frame, read through its skeleton, and that frame was not the same on the two clients with every
  joint at rest: `(-2.28, 5.34, 7.27)` on client 1, `(-2.28, 2.37, 3.75)` on client 2 at 2,200, moving to client 1's
  over the next fifty ticks (`WEAPON_CHECK`). The set-state watch (`ANIM_SET_ROW`) named why: X4 moves a finished
  animation sequence on when somebody next samples it, and starts the next stage at that sampler's own time. Client 1
  draws the destroyer's exterior from the start and its render pass moved the turret's sequence on at once; client 2,
  on the bridge, never drew it, and the simulation moved it on at 2,256, inside the arc check itself. Every animated
  part the simulation reads (turrets, bay doors, fences in the nav mesh) can do this.
  `native_gate_anim_clock` (a default, stop 249): the sequence goes on at the time its last stage ended, on every
  client and for every sampler, and a sampler ahead of the game time (the render's display time) does not move it on
  early. With it the 2,264 shot is gone.

Proof (27 Nov, two clients on one PC, census every 150 ticks, the last 16 captures kept):
- The Envoy battle (22 against 22), build bs8: in sync to the end, 5,440 ticks, every kept capture (3,150 to 5,400)
  equal; `HIT_CLAIMS` full=0 and 947 claims applied on both clients. It split at 1,594..1,650 before.
- The Terran battle at Mars, build bs8: in sync to the end, 5,440 ticks, every kept capture equal. It split at 2,887
  before.
- The observe battle, builds bs8 and bs9: the turret shot at 2,264 is gone and the census is equal through 2,100;
  both runs split later, at 2,373, the same way. At 2,372 a turret of a Katana made at 1,920 shoots on client 1
  alone. Not solved yet; the lead is the first access of an animated part's animation data, which loads its file
  lazily (queued, NULL until the loader thread is done) and starts its sequences when the first sampler arrives.
- The wharf take (`wlapse`), build bs8: the two one-tick mismatches at 4,257 and 4,260 stay (an NPC's character
  animation starts a tick apart): the character animation system, not these sequences. Open.
- The release check's satellite run (2 clients, cadet chapter 1 for both players), build bs9 at 1bb13c3b: PASS 15 of
  15, in sync, census equal at all 7 common captures.
- The stub at first called its handler from its own page, and a stack walk from inside an advance stopped there
  (every stack-searched scope blind; an unwind entry for the page did not help `RtlCaptureStackBackTrace`). It now
  pushes X4's own return address and jumps (bs10, a7f2dd63): full stacks through the sample function in run P8; the
  satellite run PASS 15 of 15 again, in sync, census equal.

## Big battles: medium and large ships keyed, a body animation started outside a Move (27 Nov; two clients on one PC)

After the animation clock the observe battle still split at 2,373 (bs8, bs9 and bs10 alike), and the wharf take kept its
two one-tick mismatches at 4,257 and 4,260. Two causes; the suspected one (an animated part's lazily loaded animation
file) was not either of them.

- **Medium and large ships drew from the frame's word.** The all-ship RNG scope (`native_gate_actor_rng_all`) opens in
  the ship module's Move entries, U::ShipSmall's and U::ShipExtraLarge's (the battle fixture's classes). U::ShipMedium
  and U::ShipLarge hold the same Move in their own vtable slots and kept the frame's word: their draws and those of
  their child walk (weapons, turrets, navigation upkeep) took the word as the frame had left it. The frame's word parts
  between clients on many ticks by a draw or a few (one client draws once more somewhere earlier in the frame; the next
  frame's seed hides it), here at 2,284, 2,303, 2,309, 2,311, 2,312 and 2,315. The turret 800807ecdbbd3fae of the Katana
  8008071765d75af6 (a corvette, a ShipMedium, made at 2,056) rescheduled its weapon-mode update at 2,312 (next = now +
  1 s + a draw of 0..0.5 s): 0.45 on client 1, 0.03 on client 2. Its next target pick came at another time, and at 2,372
  it shot on client 1 alone. A read-only watch of the turret every tick from its making (`OBJECT_WATCH`: its words, its
  two animation timelines and their set, its shoot controller, its skeleton, the Katana's turret list and the round-robin
  cursor) found nothing apart before 2,312 but fields nobody writes (stale heap contents); the Katana never opened a ship
  scope (the ship-scope draw watch saw none). `native_gate_actor_rng_ml` (a default): both entries take one wrapper; a
  fixture actor's Move runs as before, every other medium or large ship's Move runs in the all-ship ship scope (tick,
  portable ID, Move ordinal; a ship inside another ship's walk continues its stream). Cost in the observe battle: 40,136
  more keyed Moves, about 300 ns of the gate's own work each, about 3.4 microseconds per tick.
- **A body animation started outside its NPC's Move ended on each client's own clock.** BODY_CLOCK_ROW with the answers'
  bits: a station person's motion 0x28 started at 4,210 from outside the person's Move (the Move had asked about the
  motion before it in the same tick), so the body clock (`native_gate_body_clock`) never noted it and X4's own control
  decided its end. That control is stepped by what a client draws (from 4,217 client 2's elapsed stood still for a tick):
  over at 4,256 on client 1 and at 4,257 on client 2, the next play with it, and the runtime IDs of what the person's
  scripts did then. Now the asks inside a Move record which body a character belongs to, and a play in the simulation's
  own scope outside any Move is noted for that body.
- **Not the cause: an animated part's animation file loaded lazily** (`native_gate_anim_load`, an opt-in, stop 250).
  During play X4 makes a part's animation set without its file when the file is not resident (it only queues it) and
  loads it at a later read, when the loader thread is done and whoever reads first (a drawing client's render, the other
  client's simulation). With 'sync' the making, the reader and an instance's init load the file through the engine's own
  bounded synchronous load first, on the simulation's thread. The observe battle's turret had its set loaded on both
  clients from its first tick; no run here needed it, and the loads cost frame hitches when ships are made (the observe
  battle 186..191 loads, the longest 247 ms; the wharf take 169, 265 ms). 'observe' writes ANIM_LOAD_ROW only.
- A mixed (Windows and Linux) session turns `native_gate_actor_rng_ml`, `native_gate_anim_clock` and
  `native_gate_anim_load` off on Windows: the Linux all-ship scope keys ShipSmall and ShipExtraLarge only, and neither
  animation module has a Linux twin yet.

Proof (27 Nov, build ld8 at 7a3bbe5c, two clients on one PC, census every 300 ticks in the observe battle and every 150
in the others, the last 16 captures kept):
- The observe battle to its end, 3,550 ticks, three times (O1 and O2 still with `native_gate_anim_load` 'sync', O3
  without): in sync, every common census capture equal (12 of 12 each). It split at 2,373 before.
- The Envoy battle (22 against 22) and the Terran battle at Mars, 5,440 ticks each: in sync, 37 of 37 captures equal.
- The release check's satellite run (2 clients, cadet chapter 1 for both players) at 36d65456: PASS 15 of 15, in sync,
  census equal at all 7 common captures.
- The wharf take on these defaults (build ld9, 25aecf76): in sync to 5,080; the body clock noted 63 plays made outside a
  Move (`outside=63/1`).

### An effect and the combat check off the simulation's word; scene A where view point 1 is (28 Nov)

- **One client's effects and combat check drew inside a keyed ship scope.** The draw totals of one keyed scope stood 17..20
  apart in the observe battle (6 in the Mars battle) with equal scope counts: a destroyer's hull-hit effect drew more
  elements on the client that drew it (SpawnEffect 0xd73e00 from Defensible::vfunc150, 0x4cf07d), and the combat check
  of an attacked player (0x70d280, its music track pick) ran on that player's client alone. `native_gate_present_rng` (a
  default, stop 251): an effect runs on its call's own word, lockstep_seed(tick, the call's return address, its owner's
  portable key, the call's ordinal among that site's and owner's calls in the tick), the same on every client that makes
  the call; one made in a client's own scope (render, view, UI) keeps the word it found. The combat check runs on a
  private word (its outputs, the universe player's +0x8a4d8 and +0x8a4f8, feed only the check itself, Player::Move's
  music branch and MusicAction). An effect's objects take local view IDs; the shared ones (16 in the observe battle,
  the kill effect's) come alike on both clients. 'effect', 'combat' and 'hooks' (entries hooked, no swap) are A/B modes.
- **Scene A followed one client's camera.** X4 moves a physics scene's anchor in one place only, the player camera's zone
  change (0x97dff0's call of 0xbd410 at 0x97e4f9, the image's only one). A client's camera leaves view point 1's ship
  when its player takes the target view, and scene A went with it on that client alone: every body of A in other
  coordinates there, and from that step on results apart in the last bits. The showcase's cap2: slot 1's target view of
  the carrier at 600, client 1 re-anchored A at 641 by (45572, -64000, 108138) m, every Jolt step digest equal through
  640 and apart from 641, a fixture actor 1-2 ulp off in orientation after it. The observe battle with the effect words:
  target views at 2,045, a fighter's view-cache bank apart from 2,057 (the render's copy), the first physics input apart
  at 2,086, a gun's first shot a tick apart at 2,094. `native_gate_view_scenes_anchor` (a default, 'latch'): X4's camera
  call for A is skipped and the latch anchors A at view point 1's zone, the same zone at the same tick on every client;
  when view point 1 leaves a sector another view point stays in, A is pinned there by the camera call's own rule.
  'native' is X4's. Status VIEW_SCENES `anchor:latch/<camera calls skipped>/<latch moves>`. With it, cap2's only
  remaining difference was one shared ID of the camera's collision sphere (U::Player::vfunc217), which the release line's
  df860d03 makes local.
- Ruled out on the way, with their diagnostics: the display layers (render_midstep off, no render-only frames at all,
  own-ship prediction off: the same split), a body on one client only (the Jolt step trace: equal body counts and digests
  to the first moved step), the path_transforms fallbacks (`native_gate_path_transforms_rows_all`, a diagnostic: every
  native fallback of its sites in a row window, 473 and 1,126 rows identical on both clients), the animation set-states
  and the effect calls (PRESENT_RNG_ROW kind=1 in a trace window: every call with its scope, found word and draws).
- A mixed (Windows and Linux) session turns `native_gate_present_rng` off on Windows (no Linux twin).

Proof (28 Nov, build ld17 = a40a9a9c, this branch merged with the release line p2all b6241891, two clients on one PC):
- The showcase take cap2 whole, 6,520 ticks: in sync, every common census capture equal (4 of 4). It split at 641
  before (641 with 'native', 642 on the latch without df860d03).
- The observe battle with both present_rng entries, 3,550 ticks: in sync, 12 of 12 captures equal, the ACTOR_RNG_ALL draw
  totals equal at every row (they stood 17..31 apart before), every effect call alike on both clients.
- The release check's satellite run (2 clients): PASS 15 of 15, in sync, census equal at all 7 common captures.
- Not this class: the showcase take mine0 still parts at 348 (24 objects given bodies on one client when they connect
  into a zone after player 1's cross-sector warp; a shared ID each).

### The player who stays where player 1 left: a station's floor and hull (3 Dec; user report on 0.25.1)

The user's internet game on 0.25.1 (Steam hotfix build): "player 2 is falling through the station", then "station
collision as well". Host log: player 1 jumped from the Asteroid Belt to Getsu Fune (another cluster) at tick 13580
while player 2 stayed; the view scenes' status went `assigns 1->2, pins 0` with `rebases` unchanged. Player 2 docked
there, stood up at 14896 and stepped onto the dock at 15173 (room 0x6dce4): its place fell 1,900 m in 20 s and X4 put
it back in its ship, four times by 17142. The same happened in Mars at 8180. Both clients agreed throughout: the fall
was the simulation's, not a picture.

- **Cause, scene A not pinned under 'latch'.** With `native_gate_view_scenes_anchor='latch'` (28 Nov) X4's camera call
  for A, where the pin used to be decided, is skipped, and vsc_anchors pinned A only after vsc_latch_home had already
  given the sector view point 1 left a table scene (a new sector of view point 2): "tabled", so never a pin. Every body
  made in that sector before (the station, the ships around) stayed in A, which went with player 1 to a sector of
  another cluster without a rebase; whatever got a body there afterwards (player 2's ship after a zone change, player 2's
  walking character) was in the new scene, which holds no station. Now the pin is decided before the table, at the
  latch and at slot 943's question for view point 1's new sector (its ship's re-parent): `pin:<latch>/<ask>/..`.
- **Scene A's anchor late for the ships that arrive.** The same 'latch' change left A's anchor where it was until the
  latch also when nobody stayed behind, so the ships re-bodied inside player 1's re-parent (its own, and another
  player's arriving in the same tick) were made in the old anchor's frame, which the latch's move into another cluster
  does not rebase (the gates agent, 3 Dec: both players teleported into the Asteroid Belt at one tick, no jump gate
  trigger for either). Now A moves to player 1's new zone at that question, as X4's camera call did inside the same
  re-parent in 'native': `pin:../../<moved>`.
- **The walking frame.** X4's FirstPersonController makes its character (a JPH::CharacterVirtual) in the scene of its
  zone but moves it in the frame of scene A's anchor (0xd7fd81 in the walking update, 0xd82c72 in the placement): right
  for X4's one player, wrong for any walker in a table scene, player 1 included while A is pinned elsewhere. Both reads
  now take the character's own scene (two jumps of the view_scenes group), and before each walking update the character
  is moved into the scene its zone answers now (an FPC lives from walk to walk): `fpc:<moved>/<inner body>/<no scene>`.
- Test: `tools/dev/action_tests.py run apart` (and `--swap`, `--together`, and `rooms --apart`): one player leaves for a
  station of another cluster, the other stays (`--together`: both are put there at one tick, on opposite sides); each flies at its station's centre (must stop at the hull), docks, walks out and must
  stay on the floor for 20 s. Script op `obj_dist SAVED` (distance to an object's centre, speed, hull, shield).
  The flight goes through one of the station's big modules (the save's module offsets): a station's centre can be empty
  space (CZF-533's modules all sit 1.2 km and more above it, and a flight at the centre passed through with nobody away).

Proof (3 Dec, branch contrib/ferrite-p2fall 3e6faba2 on p2-all cf6970f7, two clients on one PC at 150 ms; 9.00 = the
pinned install, hotfix = Steam 634655 with X4_BUILD unmapped=0):
- `apart` (player 1 to BBD-972 in cluster_08, player 2 stays at CZF-533), 9.00 and hotfix alike: A pinned to player 2's
  sector at player 1's question (`pin:0/1/0`, `a:2/1/..`), player 1's sector a table scene; player 2's ship stopped at
  CZF-533's pier 1,973 m from its centre, as in the same-sector baseline (nobody away: 1,973 m); player 2 stood on the
  dock floor at 1.67-1.69 m for 20 s, player 1 on BBD-972's; in sync (5,681 and 5,652 ticks, 3 captures each).
- `apart --swap` (9.00): player 1 stays (1,290 m at CZF-533's dock area, as in the baseline), player 2 alone in its table
  scene hit BBD-972's pier and turned aside 1,224 m from its centre; both floors held; in sync.
- `apart --together` (9.00, hotfix with `--dock2`) and `--together --back` (9.00): A's anchor moved at the question
  (`pin:0/0/1`, back `0/0/2`); every floor held; on the hotfix both ships stopped at BBD-972's hull; all in sync.
- `rooms --apart` (9.00 and hotfix): player 1 in the other cluster docked, walked to the transporter and travelled to the
  Security Office; player 2 stood on CZF-533's dock floor the whole run (222-224 rows at 1.67-1.69 m), its guided walk to
  the transporter stuck as in the same scenario before this change (a rig fault at that bay); in sync (11,206 and
  11,149 ticks). The hotfix run's runtime ID word was a tick apart at 47 ticks (equal totals, world equal): two station
  NPCs' meet-and-greet (NPC::Move 0x6c5690 -> 'meetandgreet' -> md.NPC_UseCases) a tick later on client 2, the station
  people's class, not this change.
- 5 Dec, the stuck guided walk of `rooms --apart` looked at (rc3 base, 7 runs of 7 alike, and the NPC greeting test's
  run): it is not a rig fault and not that bay. Player 2's own body walks (41.7 m to 19.7 m from the booth's stand place)
  and stops at the wall, because it walks straight: its guide figure left no trail. The figure gets X4's NPC walk
  (`start_actor_walk`, X4's check says walkable, 46.0 m), drops to the floor, shifts 0.4 m and then stands at the same
  coordinates until the rig gives up. With both players at CZF-533 (`rooms`, same tree, same hour) player 1's figure
  walks from that very bay (same start coordinates, same target) and player 2's from the next one; both chains complete.
  Attention is not the difference: the figure, its room and its player's room are `inroom` and the station `nearby` in
  the run where it walks and in the run where it stands (a diagnostic field added to FOOT_AVATAR_HELD for these two
  runs only). The interior's nav mesh is built in both. What differs is player 1: an NPC walk does not go on in a
  station that X4's own player is not at. Open: where X4 tests that (not read in the image yet), and whether the
  station's people stand still around a lone player 2+ as the figure does (probable, not measured).
  **Found and fixed the same day** (`players/on_foot/pilot_foot_agent.h`; the read-only crowd watch, `native_gate_crowd_watch`,
  told it apart): X4 tests nothing of the kind. The crowd was stepped with the step's dt and X4's own moveAlongSurface,
  asked again with the update's inputs, moved the agent; but the update's corridor move was handed an npos at the
  corridor's own place with player 2's feet height. Player 2's U::Player wrote it: Player::Move (0x71325d) writes the
  player's feet into the crowd agent at its index (Entity +0x420) of the walkable it stands in, and a slot's player
  changes rooms by the gate's upward pointer, never by X4's ConnectTo, so its index stayed the one from its ship's
  crowd. On the dock that index named another entity's agent: player 2's own figure where X4 made no station people
  (player 1 elsewhere: `md/npc_instantiation.xml` works for player 1's sector only), a station NPC otherwise (dragged
  along with player 2, unnoticed). Now before each Move of a slot's player its index must name its own agent where it
  stands, else ConnectTo's part (the old agent out, index -1, X4's Move asks for one there). Live (pinned 9.00, 150 ms,
  two clients on one PC): `rooms --apart` player 2's figure walks and player 2 reaches the pad at tick 5,405 (failed in
  every earlier run); `rooms --apart --room "Traders' Corner"` completes for both players; `rooms` unchanged; all in
  sync to 18,044. The default `rooms --apart` still fails at "targets": alone at CZF-533 the transporter offers no
  Security Office, because the station's offices are made by the same npc_instantiation pipeline as its people
  (P1_ONLY_CONTENT.md L1). Fixed the same evening (native_gate_npc_spaces.xml): the default `rooms --apart` completes for
  both players (player 2 travels to CZF-533's Security Office), in sync 18,044 ticks.
- Not done: the 0.25.1 gate as a live control (it refuses the newer probe's ui_frames); the user's host log is the
  failure's record. Open from the gates agent: a jump gate pass after both players were teleported back into the sector
  they had left through it.

### Falling through the cockpit after boarding from space (12 Dec)

Both players can fall through separate ships. In the two-player Terran Cadet test, each player
stood up, left in a spacesuit, flew back to their own fighter, took the seat and repeated the trip.
Player 2 started 70 steps later. On 0.26.5.7 the first return put both walkers in a different
physics scene from their ships. Sitting down and getting up again left the floor missing.

The host's old suit can lose its sector before the ship replaces it as the first viewpoint.
A physics query in player 2's scope then treated the ships' sector as foreign. The game
allocated another scene for that sector and moved both walking characters into it. The next
frame kept that scene. In latch mode the gate now uses the sector of scene A's anchor while
the first viewpoint has no sector. A live sector takes precedence. If A is pinned to another
player its existing assignment still applies.

Run `tools/dev/action_tests.py run suitfloor` with a two-player Terran Cadet session, its
snapshot and the gate under test. Use `--who 1` or `--who 2` to leave the other player inside,
or `--apart` to move the ships into different clusters before either pilot stands up. The test
checks the ship and room IDs, camera resets and paired digests. It also reads the other client's
ground flag for 40 steps after each return and after standing for the second time.

On Windows build 634655, two clients on one machine, the first comparison gave 63 and 68
walking camera resets in 3,930 steps on the release and zero for either player with the fix.
The game clocks and digests matched in both runs. Three seat cycles without spacesuits and
the two single-player excursions also kept both players on the floor on the release.
On a repeat with `suitfloor` the release failed all six ground checks and the patched gate
passed all six. The patched `--apart` and `--who 2` runs passed as well. Each pair agreed at
both full-world captures, including the pair that fell.

## Interior nav meshes: no rebuild on one client alone, the gather from simulation poses (27 Nov; two clients on one PC)

The showcase's take crisis1 (snapshot 005, player 2 in the Argon frigate `0xa214c`, at rest in its cockpit during X4's
Xenon crisis) split at 8,641 in the digest's navmesh part, everything else equal (ship and agent RNG, runtime IDs,
census at 9,000). Client 1 alone rebuilt the frigate's interior nav mesh (taken at 8,631), and the rebuild taken at
8,447 on both had gathered the same 36 parts with another content on each client. Run 20261127-151948 (DLL beb12991 of
commit c6988c99 with the old rules, `native_gate_anim_clock='ends'` and `native_gate_nav_mesh_pose='stock'`, and the new
`native_gate_nav_mesh_watch`) split the same way at 8,641, tick for tick, and named all three:

- **The request.** `NAV_MESH_REQ_ROW` on client 1 only: tick 8,630, the frigate, box centre (0, 3.9) half extents (20,
  22.5), site `0x116e7e6` (the request of `DockingBayFenceStateListener` slot 569 `0x116e660`), listener class
  `0x2c7a628`, its component `0xa2152` (the frigate's docking bay), delivered by the event dispatch (`0x116ec1c <-
  0x9a1627 <- 0x99c5b0`). The post that served it (`ANIM_SERVED_ROW`, client 1 only, 8,629) came from the fence's
  physics shape sampling its animation (`XPhys::Body_UpdateShape 0xbff80 -> 0xc6580 -> GetNodeTransform 0x74c2d0 ->
  0x1165440 -> SampleCached 0x1165ee0 -> SequenceControlUnit slot 6 -> set-state`). On client 2 the same sequence had
  gone on at 8,617 inside a cache build (`ANIM_LISTENERS held` 7th count 2, `last=8617:7:f41e19606ad467c9`): X4 moves a
  finished sequence on in whichever call samples it first, and the listener rule held only the post, so client 2's
  listener kept waiting for a state client 2 had already reached and the simulation's sample at 8,629 found nothing to
  move on there. (On client 2, player 2's own presentation scope set the bay's animation states 664 times in that run,
  its cache builds 52 times; client 1 none.)
- **36 against 31.** Geometries 16 to 20 of the 36 are the frigate's own fighter (a created ShipSmall and its three
  weapons) on its pad. It launched at 8,616 (`RetrieveShipStateListener`), so the rebuild taken at 8,631 gathered 31.
- **The content.** Of the 36 geometries of 8,447 one differed: the docked fighter's first weapon (geometry 18), its pose
  from each client's published bank (`0x74ccb0`). The gather reads the published view caches: each component's link to
  the object (`0x3dde10`), an animated component's parts (`0x74ccb0`: the client's bank, else the part's own pose) and the
  cached children (`0x48fe70`), which each client's cache build and display layers write (docs/PIPELINING.md).

The fixes (commit c6988c99):

- `presentation/render/anim_clock.h` (the clock's own stub at `0x1165f91`, no second hook): a SequenceControlUnit with listeners
  waiting does not go on in what a client draws (the render's and the camera's scopes and cache builds, 2fd6f959;
  92bedb40 restores this rule, `native_gate_anim_clock=true`, 'any'); the sample keeps the last stage and the
  simulation's next sample moves it on at the stages' end, on every client in the same tick, and serves its listeners
  there (`ANIM_CLOCK local=`, `ANIM_CLOCK_HOLD_ROW` names each held unit). A unit nobody waits on goes on as before (a dish
  only a client draws keeps turning; its pose is the clock's); SampleCached goes over every finished stage in one call,
  so the simulation's sample reaches the served state in the same call on every client. A held sample leaves no answer
  in the sequence's cache (`+0x68 = +inf` until the next set-state), so a simulation sample at the same game time later
  in the tick goes on.
- Not narrower: a481cf32 held only a unit with a listener waiting for its next state (`[unit+0x30]` against each
  listener's slot `0x11b0`, the serve's own compare), for the rooms case below; kept as `native_gate_anim_clock='next'`
  for comparisons. It let chained states through: set-state `0x116a1f0` serves and then `0x116a060` walks the new state's
  transitions, and one without conditions goes on at once (`0x1169dd0` -> slot 6) in the same call, so the listener of
  the state after it was served in a client's cache build. Takes cap0 and cap2 on that build (28 Nov): `local=0` on both
  clients, `ANIM_LISTENERS` held such posts on one client (seventh count 4, and 10 against 1); cap0 parted at 1,567 as
  before. A transition also posts the state's events (`0x999120`) and may draw a weighted target (`0x4759e0` ->
  `0x14ddf70`). On 92bedb40 cap0's fence posts at 1,552 come on both clients in the same tick (the old split is gone).
- Rooms (player 2's TransporterMenu at the travel step, 19 of 23): it failed on 2fd6f959 (runs 20261127-192840,
  -210449) and passed with `'ends'` once (20261127-213558), but it fails the same way on the release line c3ff6cea, which
  has no hold at all (with `native_gate_pilot_helm=false`, run navreq-rl 20261128-051736), so it is not the hold's: in all
  of them player 2's aim step saw 'Talk' on its own stand-in figure (comp = slot 2's body) first, the jump agent's
  own-figure pick (the click's own cast 0x718d50 meets the figure; its fix players/on_foot/foot_figure.h, e3ed5270). On
  c3ff6cea and 92bedb40 player 2 also fails one step earlier, the walk (13 of 23): the helm group's stand-up seed
  (da1aa83c) leaves slot 2's foot controller at y = 65.000 and the guided walk never goes down the bay's ramp; with
  `native_gate_pilot_helm=false` it walks (the helm agent's).
- `determinism/navigation/nav_mesh.h`, `native_gate_nav_mesh_pose='sim'` (a default with 'async'): a build's gather runs on the join's
  thread, the links from the live parent chain at the join's game time (`0x3db8a0`) and an animated component's parts
  from GetNodeTransform at that time (the call the part's physics shape makes), in the published layout. The pose bit
  joins the release model's hash.
- Measured in the proof run: with the same build at 2,146 gathered the stock way (run A) and the simulation's way (run
  B), 30 of the frigate's 31 geometries are bit for bit the same (their xyz; the animated dock and hull parts at rest
  included) and every link is the same; only the heavy turret differs (its published aim against its simulated one).
  `pose_diff=` of the rows is 1 for every part: GetNodeTransform leaves the translation's w at 0, the published pose has
  1, and the gather never reads it. The cached children (what the gather walks) were equal on both clients for every
  owner; the live child containers (`+0xa0/+0xa8`) were not (99 of 909 rows, one child more on one client for the
  frigate and the Xenon ships: a client's own objects), so the gather keeps the cached list.

Proofs (two clients on one PC, DLL 7edf8adc = f199875c):
- crisis1 (run 20261127-154049): in sync to the end, 9,940 ticks; census equal at 1,800, 3,600, 5,400, 7,200 and
  9,000; 99 nav mesh builds with the same ticks, keys, parts and snap= on both, receipt `99/d50b3708e2eab424` on both;
  13 rebuild requests equal; 909 gathered geometries with the same hashes; 70 listener posts equal (`ANIM_LISTENERS`
  held 0 on both); `ANIM_CLOCK local=` 3,561 and 4,161 (each client's own samples held); 85 gathers on the join's
  thread, none on the cache's.
- The Terran battle at Mars (showcase take terran, run 20261127-175037): in sync to the end, 3,460 ticks, census equal at
  1,800; 137 nav mesh builds, receipt `131/8b22a7df737146e9`, 75 requests and 1,331 gathered geometries (hashes) equal;
  108 listener posts equal; `local=` 2 and 0.

Proofs of the narrowed contexts (DLL 7f0c7f95 = 2fd6f959, the render's and the camera's scopes and cache builds):
- crisis1 (run 20261127-211200): in sync to 9,940, census equal at all five captures; 112 nav mesh builds, receipt
  `112/c692c431b3084b6e` on both; 35 requests, 1,101 gathered geometries (hash, owner, children, name, source) and 182
  listener posts equal.
- The busy wharf (showcase take wlapse, run 20261127-211959): in sync to 11,560, census equal at all six captures; 284
  nav mesh builds, receipt `283/c6371ede01a751a8` on both; 516 requests, 22,630 gathered geometries and 974 listener
  posts equal; `local=` 31,045 and 30,976.
- Mars (run 20261127-213144): in sync to 3,460, census equal; receipt `131/8b22a7df737146e9`, 75 requests, 1,331
  geometries and 108 posts equal.

Proofs on 92bedb40 (DLL b826654f, rule 'any', with the view-attention branch 446364c8 merged; showcase takes, 28 Nov):
- cap0: the fence posts at 1,552 come on both clients in the same tick (1,567 no longer parts). It parts later at
  1,612 (part rid, one client alone pushes an AI order script and an NPC's 'npc_state_reinit', the client whose player
  is aboard: the npc-md agent's).
- mine1 (in sync to 6,160, census equal at three captures, receipt `39/e6b1a2d245755be4`) and hv2 (helm's p4dock, in sync
  to 1,480).
- Not this group's: cap2 and cap1 part at 641 (physics scene A re-anchored by one client's camera after a target view,
  the lazy-load agent's `native_gate_view_scenes_anchor`); mine0 at 348 (24 bodies made on one client at ConnectTo).

Proofs on 75dae143 (DLL d7c534b1: the above with the release line 3cc27c35, 28 Nov):
- The rooms action test: both players all 23 steps (player 2 walks to the pad, opens the TransporterMenu, travels to the
  Security Office), in sync to 7,441; 87 nav mesh builds (receipt `87/f5ffb2e2a37d34ea`), 91 requests, 2,993 geometries
  and 245 listener posts equal; the clock's holds the same on both clients (10 rows, `local=` 14). Run
  20261128-095413.
- The release check satellite with two players: PASS 15 of 15, in sync, census at 7 common ticks, 0 differ (run
  20261128-100255).
- Mars: in sync to 3,460, census equal; 127 nav mesh builds (receipt `125/ca86fa782f8c40c2`), 65 requests, 1,356
  geometries and 96 posts equal (run 20261128-101145).

## Hazard regions: the Tide of Avarice, radiation, every player (27 Nov; two clients on one PC)

The showcase take tide0 (both players in Avarice IV, the Tide of Avarice called by its own cues, player 1 with a hull
floor) split from tick 4,460 in bursts of 20 mismatching ticks out of every 31 while the Tide's damage ran. The damage
was not the cause: hull and shield agreed on both clients (the census at 5,400, a mismatch tick, equal). The cause was
the player's hazard check.

- **What split.** The shared runtime ID word: client 1 was one ID ahead during each burst. The extra ID was the instance
  of `md.Notifications` BettyNotifications ("Danger! Hazardous region detected.", with a 60 s cooldown kept in the cue):
  client 1 made it at 4,459 + 31k, client 2 at 4,479 + 31k.
- **Why.** U::Player's Move (0x7113e0, run for every player object each frame) checks once a second whether the player
  is in or near a hazardous region (any damage field within 1,000 m: the Tide, radiation, electrostatic and scrap
  fields alike). On a hit it posts the engine signal `entering_hazardous_region` to the player's computer, sets the
  interval of the warning click, and re-arms for one second later. That second is measured on X4's real time, not on
  game time. Under the gate, real time advances by the fixed step, but from each process's own boot time, and the first
  check runs in the loading frames. So every client checks at its own phase: 31 ticks apart each time, about 20 ticks
  apart from client to client.
- **The click also drew.** The warning click draws its next interval from the word the player's scope keys. A click on
  one client moves every later draw of that Move on that client (the player scope drew 382 against 392 times by the
  end of the Tide).
- **The fix: `native_gate_hazard_check`** (a default; it needs `native_gate_player_timer`; stop 253;
  `determinism/scripts/hazard_check.h`). The player timer's wrapper of that Move sets the check's deadline and the click's on the
  tick grid:
  - due on ticks where tick % tick_hz == 0 (once a game second), once per player object and tick;
  - blocked on every other call, and before the session ticks.
  - The rule reads nothing but the session tick, so a hot joiner checks and clicks on the same ticks as everybody.
  - The click now comes right after a check: once a second while a player is within warning distance (X4 clicks every
    0.25 to 2 s).
  - A music hold within 1e-6 of the real time on a check tick counts as held.
- **Left on real time** (they post nothing, take no shared ID and draw nothing in the simulation): the region music
  holds X4's music system sets and the fade of an on-foot teleport. Also left alone:
  - SETA's ramp (0x72dac0), which reads real time and posts its start and stop events, because SETA is not supported
    under the gate (the step is fixed);
  - the statistic `time_seta_saved`.
- **Windows only.** A mixed session turns it off: the Linux Player::Move has the same check (its signal string is
  referenced at 0x1392496), and there is no Linux twin yet.
- **Players 2..N.** A slot player's check posts to that slot's own computer, which no MD cue hears, so player 2 gets no
  "hazardous region" line from Betty. That is a gap of its own, not fixed here. Its check and its clicks now run on the
  grid like player 1's.
- **What a hazard kill says** (for a death message). X4's `event_player_owned_destroyed` for a ship (and for the
  spacesuit the death module gives, which dies in the field too) names:
  - the killer: the sector (class sector; Avarice IV, `cluster_500_sector003_macro`, owner Riptide Rakers; The Void,
    `cluster_27_sector001_macro`, owner Antigone Republic);
  - the kill method: `killmethod.hitbyareadamage`.
  No region or field object is named. "Killed by the Tide" has to come from the sector being in cluster_500 while
  `md.Setup_DLC_Pirate`'s celestial body is in its 'wave' phase.

Proof (27 Nov, build hz2 at d7c1b198, DLL sha256 96a04e81..., two clients on one PC, the digest's parts logged every
tick, census every 1,800 ticks):

| run | case | hazard check | first desync | mismatching ticks | Betty's hazard notices (client 1 / 2) | player scope draws (1 / 2) | death, suit, respawn |
|---|---|---|---|---|---|---|---|
| 181904 | tide0 | off | 4,459 (part `rid`) | 1,218 | 58 at 4,458+31k / 58 at 4,479+31k | 387 / 393 | 4,781 / 4,786 / 5,081 |
| 182559 | tide0 | on | none (to 8,140) | 0 | 60 / 60, at 4,470+30k on both | 79 / 79 | 4,781 / 4,786 / 5,081 |
| 183254 | tide0 | on | none (to 8,140) | 0 | 60 / 60, the same ticks | 79 / 79 | 4,781 / 4,786 / 5,081 |
| 183938 | radiation (The Void) | on | none (to 6,340) | 0 | 200 / 200, every tick % 30 == 0 | 227 / 227 | 995 / 1,000 / 1,295 |
| 184543 | radiation (The Void) | off | 365 (part `rid`) | 1,482 | 193 / 194 | 633 / 630 | 995 / 1,000 / 1,295 |

In every "on" run:
- every census capture was equal (4 of 4 in tide0, 3 of 3 in radiation);
- every HAZARD_CHECK row was equal, the check set included (the same `9bf32cb7225fcf3a` at 8,120 in both tide0 runs);
- the digest parts were equal at every tick.
Player 2's player object checked 269 times in tide0 and 209 times in radiation, and clicked 11 and 21 times, the same
on both clients. Player 2 had no hull floor and died in both cases.
The release check's satellite run (2 clients, cadet chapter 1 for both players, run 20261127-203152) on the same DLL:
PASS 15 of 15, in sync, census equal at all 7 common captures.

The radiation case is the base game's field `region2_cluster_27_sector_001` in The Void: player 1 is warped to its
spline's fourth point by a local MD step, player 2 is 3 km beside it, and X4 reports `isinhazardousregion` true there.

## A fighter launched from a carrier: every motion solver from zero bytes (28 Nov; two clients on one PC)

The showcase take cap0 (player 1 docked at the players' carrier, player 2 in its own ship) split with a third X4
running beside the pair: on the build-8 line at 1,612/1,621 (12 of 17 runs), on the release line 7b4bb617 at 1,407
(2 of 2 with the fix off).

- **What split.** Fighter 0x74cef was docked in the carrier until tick 1,404 and launched at 1,405, with a new Agent
  and Steering model. At 1,408 its Steering step computed a different wanted velocity, and every input the gate could
  read was equal on both clients: the model, the slot, the Agent, the published parents, the avoidance contacts and
  the view-cache transforms. The step's output came out as one of three exact values, and the runs stayed in sync
  only when both clients drew the same one. The fighter then parted by a millimetre and touched the dock area
  differently at 1,409. On the build-8 line its docking and an order push then ran on one client only, which split the
  runtime IDs.
- **Why.** The part that differed was the GenericSteeringBehaviour's arrival helper (0xeca240), whose inputs were all
  equal. It reads a per-axis vector from the Agent's motion solver (Agent +0xf80: a JPM::Omega at solver +0x6a08).
  X4 makes that solver at the Agent's first steering step: 0x14b7140 allocates 0x18f60 bytes and the constructor
  0xd47ac0 builds them. The constructors write only 78,114 of the 102,240 bytes; the gate's test runs X4's own
  constructor and counts 24,126 left unset. The rest keeps what the heap held, which differs per process, and a new
  solver's first steps read some of it. A third X4 changes the heap history, which is why it brings the split back.
  Not the cause: stack contents (32 KB of zeros right before the step left it unchanged), the Steering model's own
  unset bytes (zero-filled, still split), the pathing bank parity, the view-cache reads.
- **The fix: `native_gate_solver_init`** (a default; stop 254; `determinism/flight/solver_init.h`). The constructor's four calls
  go through a stub that fills the solver's 0x18f60 bytes with zeros first. The four calls are the Agent's
  (0xe9603c) and the three in-place PlayerController solvers at controller +0x3b0 (0xd837a5, 0xd83d22, 0xd84026).
  Every client's new solver then starts from the same bytes. Status `SOLVER_INIT ... agents= controllers=` (cap0: 44
  Agent solvers and 2 controller solvers per client). Since generalised to 2,299 pinned allocations, filled at the
  allocation: see the next section (the status now counts fills per family, `solvers=`).
- **Proof** (release line 7b4bb617 plus the fix, cap0 with a third X4 beside the pair): with
  `native_gate_solver_init=false` 2 of 2 runs split at 1,407; with the default 4 of 4 stayed in sync to 1,840 (three
  with the third X4 running through the whole run). The release check's satellite, 2 players: PASS 15 of 15, in sync,
  7 census ticks equal.
- The Linux gate has no twin yet: a mixed session needs one on the Linux side. A Proton client is the Windows gate.

## The pathing agents in parallel again (28 Nov; one and two clients on the laptop)

Where a modded step went (laptop, Ryzen AI 9 HX 370, rk22 = DLL d9f637ad, the rk9 save at rest, 23.7 ticks/s, 1.20
cores): the MoveWorker waited 13.3 ms per tick for the pathing pass (`TRAVEL_DETERMINISM join_wait_us`), because the
Pathing Manager thread ran X4's 30 batch jobs one after another (12.9 ms of that thread's processor time per tick:
`native_gate_travel_determinism`), while X4's 22 JobThreads stayed idle. Next were the gated Gravidar pass (6.3 ms,
`sum_pre_gravidar_us`), the navigation stamps (1.7 ms, `sum_post_stamp_us`), the mass traffic join (1.8 ms) and about
14 ms of the MoveWorker's own frame (AI, MD, physics, slot 10). Plain X4 on the same world: 106 fps, 4.99 cores, the
JobThreads 2.03 of them.

`native_gate_path_parallel = H` (`determinism/navigation/path_parallel.h`, off by default, stop reason 242) runs the pass's agents
(about 10,100 on the rk9 save) on the pathing thread and H of X4's JobThreads (true = 7), and computes what the inline
mode computes, whatever the number of threads and their timing:
- the agents that read each other inside the pass run on one thread in the inline order: every formation (its members
  with their leader) is one group, and so are all agents of a batch that have no portable key (they draw on the batch's
  random word one after another); every other agent is a group of its own;
- every agent's events go to a list of its own, spliced into X4's event queue in the inline order before RunPass goes
  on;
- UpdateBatch's count rule (`native_gate_path_budget`), its cursor, its barrier count and the view cache readers are
  replayed as the inline mode leaves them; after the pass every batch is walked again, and one whose members changed
  stops the gate.
So a client with the key and one without compute the same world: the key is each client's own choice.
`native_gate_path_parallel_order` = size (largest group first) | forward | reverse, and `native_gate_path_parallel_test
= {slot, H[, order]}` give one client its own (H = -1: that client runs the inline mode; the tests below).

`native_gate_path_keyed = P` (a default, 5; of the simulation: every client alike) gives each far ship its own turn for the
full update, the steps where step mod P is its key mod P (its formation leader's key), instead of X4's deal, where the turn
follows the ship's place among all ships: without it one ship more or less on one client moves the turns of the ships behind it
and so, within a minute, the flight of every ship in the game. PATH_PARALLEL `keyed=P:period:full updates:ships with events`, `turns=full
updates/microseconds so far` per turn; `native_gate_path_keyed_test = {N, P1, ..}` runs N steps with each in turn (0: X4's deal),
`alt=P:passes:full updates:mean us:longest us`.

The first design (f23fc538: batches in parallel, a wingman reading a pass-start copy of its leader's waypoint flag) was
the same on every thread count on the rk9 flight, but parted at the census of tick 3600 in a battle (the rk9 save with
waves of hostile ships near both players, `tools/dev/perf_plan_battle.lua` through `release_check perf --plan-lua`): 2 against 16
helpers, and as much with the pathing thread alone in batch order against reverse order; `census_record_diff` named a
ShipMedium and six ShipSmall of one zone (motion), a formation. The same battle with the inline mode on both clients
stayed in sync. A formation depends on the order of its members' updates beyond that one flag; hence the groups.

```
# a client of the session: seven helpers (eight threads with the pathing thread)
python tools/x4ls.py continue ... --set native_gate_path_parallel=7
# on the laptop, the same DLL with the key off and on (solo; without --solo every client of the session)
python tools/dev/laptop_run.py perf --name <tree> --solo 1 --minutes 6 ... -- --with path_parallel
# the mixed test: client 1 inline, client 2 with seven helpers
python tools/dev/laptop_run.py perf --name <tree> --minutes 5 ... -- --set native_gate_path_parallel=7 \
  "--set=native_gate_path_parallel_test={1,-1}"
```

Proofs (two clients on the laptop through one relay, the relay comparing every tick's digest, the census every 1,800
ticks; census record files compared byte for byte afterwards; 24b04385 = DLL 1f70df35, 5aa42686 = DLL 4dc65d4a):
- The battle, mixed (E1, 24b04385): client 1 the inline mode, client 2 seven helpers: 9,040 ticks, 0 mismatches,
  all 5 census captures equal; client 2 ran every one of its 9,019 passes in parallel (no fallback, no failure). The
  MoveWorker's pathing wait: 20.2 ms per tick on client 1, 9.4 ms on client 2.
- The battle, 2 against 16 helpers (E2, 24b04385; the run that parted the first design): 9,040 ticks, 0 mismatches,
  all 5 census captures equal.
- The rk9 flight, mixed (E3, 24b04385): client 1 inline, client 2 seven helpers: 7,240 ticks, 0 mismatches, all 4
  census captures equal.
- The battle, mixed, with the faster walk (F1, 5aa42686): client 1 inline, client 2 sixteen helpers: 9,040 ticks,
  0 mismatches, all 5 census captures equal; client 2's walk 1.4 ms a pass (4.0 ms before: lists 0.09, keys and
  formations 1.1, groups 0.14), its pathing wait 6.1 ms per tick against client 1's 21.1 ms.
- The rk9 flight, mixed the other way round (F6, 5aa42686): client 1 seven helpers, client 2 inline: 9,040 ticks,
  0 mismatches, all 5 census captures equal.
- For comparison: the battle with the key off on both clients (D2x) stayed in sync with every census equal; the two
  F2/F3 A/B runs of the flight (two clients, both off, then both on) stayed in sync with all 6 census captures equal.

Gains, the laptop alone, the same DLL with the key off and on (seven helpers):
- solo, the rk9 save with the perf flight (F2, 5aa42686): 25.4 -> 29.7 ticks/s (the 30 Hz tick rate), game clock
  0.85x -> 0.99x real time; per tick 39.2 -> 32.7 ms; the MoveWorker's pathing wait 13.1 -> 5.8 ms (walk 1.2 ms, pass
  3.2 ms); shown frames 25.4 -> 58.0 fps (PresentMon; the midstep frames come back once the step fits the tick); X4
  1.20 -> 1.84 cores (JobThreads 0 -> 0.50);
- two clients on the laptop, the same flight (F3; both X4 on its 12 cores): 21.9 -> 27.7 ticks/s (game clock 0.73x ->
  0.92x), per tick 45.1 -> 35.4 ms, pathing wait 16.3 -> 6.5 ms, shown frames 24 -> 41 fps; both runs in sync to the end
  with all 6 census captures equal;
- solo at rest (F4, `--plan still`, the situation of the plain-X4 benchmark): 23.5 -> 28.5 ticks/s, game clock 0.78x
  -> 0.95x, per tick 42.5 -> 34.9 ms, 23.5 -> 43.3 fps, X4 1.20 -> 1.82 cores;
- solo in the battle (F5): 20.3 -> 24.7 ticks/s, game clock 0.68x -> 0.82x, per tick 48.9 -> 40.1 ms, pathing wait
  14.0 -> 6.2 ms, 20.3 -> 24.7 fps, X4 1.28 -> 1.80 cores.
The first design measured about the same on the flight (25.2 -> 29.7 ticks/s solo, 21.0 -> 28.0 with two clients): the
exact layout costs the walk (1.2 ms a pass) and gives a client the choice.
Not run yet: a hot join (the module keeps no state between passes; listed stateless in the join's module table), the
Linux gate (no twin: the key is Windows-only; as it leaves the simulation unchanged, a Linux client would run the inline
mode beside it, untested), a session between two PCs.

## The Gravidar frame beside the pathing pass (28 Nov; laptop)

After the parallel pathing agents, the gated Gravidar frame is the next part of the MoveWorker's wait: the MoveWorker
publishes the Gravidar pass (`native_gate_radar_serial`) and waits for it before it releases the pathing pass (about
6-7 ms per tick, `TRAVEL_DETERMINISM sum_pre_gravidar_us`). `native_gate_gravidar_overlap = true` (`determinism/scripts/radar/gravidar.h`,
off by default) publishes it at the same point of the frame (the same idle wait, keyed word, synced time and publish, so
the previous pass's events reach the queue where they did), releases the pathing pass, and joins the Gravidar right
after the pathing join, before anything else of the frame runs: the two passes run beside each other, as stock X4 runs
them. The Gravidar pass writes the units' contact sets and its own private command list (spliced at the next publish)
and reads the published view caches; the pathing pass writes the agents and its command lists. Whether either reads
what the other writes is what the mixed runs test: one client with the key, the other without.
`native_gate_gravidar_overlap_test = {slot, on}` gives one client its own.

Proofs (two clients on the laptop, the relay comparing every tick's digest, census every 1,800 ticks, census record
files compared byte for byte; f5cc9250 = the agent groups 5aa42686 + this, DLL e5a24dac):
- The battle (`tools/dev/perf_plan_battle.lua`), mixed (G2): client 1 with the overlap, client 2 without, both seven
  path helpers: 9,040 ticks, 0 mismatches, all 5 census captures equal. Client 1's Gravidar part of the frame went from
  7.5 to 1.3 ms per tick (the join after the pathing join waited 0.3 ms on average).
- The rk9 flight, the overlap on both, 2 against 16 path helpers (G3): 9,040 ticks, 0 mismatches, all 5 census captures
  equal; the two clients ran at 28.8 ticks/s (27.7 without the overlap, F3).
- The rk9 flight, mixed, over the first pathing design (G1, 2c222ba4): 10,840 ticks, 0 mismatches, all 6 census
  captures equal; `NAV_REFRESH_WATCH` (ticks 600..3000) saw no navigation controller refreshed by any thread but the
  MoveWorker on either client.

Gains, the laptop alone, solo, the rk9 save with the perf flight, seven path helpers, the overlap off and on (G4):
- per tick 32.4 -> 28.8 ms (the MoveWorker's Gravidar part 5.8 -> 1.2 ms; the pathing join 1.0 ms longer, the Gravidar
  pass now ending beside it); the flight was already at the 30 Hz tick rate (29.7 -> 29.9 ticks/s, game clock 0.99x ->
  1.00x), so the gain shows as headroom: shown frames 57.7 -> 59.8 fps, the 99th percentile frame 35.4 -> 21.1 ms;
  X4 1.81 -> 1.92 cores.
- With two clients on the laptop (G3 against F3, both keys on against path_parallel alone): 27.7 -> 28.8 ticks/s.
Not run yet: a hot join, the Linux gate (Windows-only), a session between two PCs.

## The Gravidar pass beside the pathing pass alone: 'pass' (3 Dec; a session default for a day, opt-in again)

Opt-in again since the evening of 3 Dec (`native_gate_defaults.lua` D.EXCLUDED): the 4-player battle capture (save_009,
plan4, 3 PC clients + the laptop, 150 ms, the defaults with 'pass'; perf4r run 20261203-110451) split with it. The laptop's
digest parted at 3600; the three PC clients then parted from one another between ticks 4160 and 4220 (their RUNTIME_IDS,
CREATED_IDENTITIES, GRAVIDAR_KEY and SCRIPT_RNG digests at once; the 5400 census 840 ships apart in motion in the two
battle zones; 1800 and 3600 equal). Three PC clients parting three ways is no input of one client: something inside each
client ran differently. Open: the same capture with it off as the control, then the race (the unlocked active-source vector
below is the first suspect: whether the pathing pass changes an attention).

Where a battle step goes (two clients on this PC at 150 ms, the perf battle: `tools/dev/perf_stats.py overlay --plan battle`,
62 ships around both players, ticks 1,500..6,200; DLL c22a336d): the MoveWorker's step was 39.4 ms. Of it, `path_release`
took 10.5 ms: the gated Gravidar pass 5.1 ms (`TRAVEL_DETERMINISM sum_pre_gravidar_us`), the parallel pathing pass 4.2 ms
(`sum_join_wait_us`; its walk 0.65 ms, its tasks 2.4 ms on eight threads), the navigation stamps 0.85 ms. Then slot 10 (X4's
render lists, `FRAME_TIMING slot10_us`) 4.7 ms and the probe 1.9 ms; X4's own simulation the rest. The main thread's gate
work before each FrameTick (`pre_us`) was 5.0 ms on the ticks that join the mass traffic and region passes. Fifteen path
helpers instead of seven changed nothing (the pass 2.44 against 2.43 ms) and the JobThreads spun 0.9 to 1.0 cores instead of
0.47. The Gravidar pass was the largest serial part.

`native_gate_gravidar_overlap` ('early' since 3 Dec, also `true`: the 28 Nov opt-in) ran it beside the pathing pass, published
where the gated frame publishes it. Same plan, same DLL, one turn: 22.5 -> 25.5 steps per second (game 0.75x -> 0.85x),
MoveWorker step 39.4 -> 34.7 ms, `path_release` 10.5 -> 6.3 ms (the Gravidar part 5.1 -> 0.8 ms, its join after the pathing
join 0.4 ms), 1.77 -> 1.95 cores, both clients in sync. It had stayed out of the defaults because 3 PC clients of the 4-player
battle capture split with it at tick 826 (30 Nov, 0 ms; the rid part; physics contact counts parted between ticks 740 and
800: run 20261130-130302 in X4-Multiplayer-parallel-lanes), and a 4-player cross-PC run with both keys split at 3600.

'early' runs the Gravidar pass beside more than the pathing pass: the MoveWorker's pre-release modules (the pilot table, fire
triggers, cutscene readiness, virtual players, command order, the tempzone slot park) and the route calculator's first phase.
X4's GravidarListener (attention changes above 7, 0x10ad730) appends to the Gravidar's active-source vector (0x10b10a0, +0x48)
without a lock, and the Gravidar thread reads that vector in its pass: a module that changes an attention there races it.
'pass' (`determinism/scripts/radar/gravidar.h` GRAVIDAR_OVERLAP_PASS) publishes after all of them and after the route drain, right before the
pathing release, so the pass runs beside the pathing pass alone; the join stays right after the pathing join. The previous
pass's events reach the queue after the pre-release modules' instead of before them: the same on every client with the same
value, so it is one value for every client of a session (a default), and a mixed Windows/Linux session keeps it off
(`MIXED_PLATFORM_WINDOWS_SETS`: the Linux gate has no twin and publishes where the serial pass does).

Proofs (DLLs from contrib/ferrite-perf4, built by tools/dev/build_native_gate.py with --test; rigs in X4-Multiplayer-perf4/.local/try):
- The 3-player battle capture (30 Nov's plan: save_009, slot 4's waves on slot 2, census every 300 ticks, digest parts every
  tick), 3 PC clients at 150 ms, 2,400 ticks each, one turn (perf4r runs 20261203-051713 and -052119): 'pass' in sync, all 9
  censuses equal, every tick kicked and joined in mode pass on all three; 'early' in sync too. The 30 Nov split did not come
  back, so this turn does not tell the two modes apart; it shows 'pass' holding where 'early' once split.
- The default, two clients on this PC at 150 ms (x4-a+x4-b, the pinned 9.00 install), the whole perf_stats plan: quiet,
  the Argon wharf, the 62-ship battle (`perf_stats.py overlay --plan full`, overlay proof-b6, DLL f2b17b8d = the final C
  sources; 'pass' armed on both, every tick kicked and joined), run perf4r 20261203-052538: 19,300 ticks (10.7 game minutes),
  0 digest mismatches at the relay, all 11 census captures (1, 1,800 .. 18,000) equal. (Client 2 drew with the gap display
  clock, client 1 with 'auto': display only, the same simulation.)

Gains:
- Same turn, same plan, same DLL (the battle, two clients, 150 ms): serial 22.5 steps per second, beside the pathing pass
  ('early': the same overlap, published a little earlier) 25.5 (+13%), MoveWorker step 39.4 -> 34.7 ms (`path_release` 10.5 -> 6.3 ms), shown frames 26.6 -> 29.0 fps, X4 1.77 -> 1.95
  cores (perf4r runs 20261203-034456 and -035218).
- The proof's battle scene ('pass'): `path_release` 7.2 ms (Gravidar 1.0 ms at the publish, the join after the pathing pass
  0.5 ms) of a 35.3 ms step, 25.1 steps per second; quiet 30.0, the wharf 27.3. The 2 Dec measurement of the release (serial,
  `perf_stats`, the same plan) had quiet 30.0, wharf 28.4, battle 25.1: tonight's PC carried two to three other agents'
  builds and X4 runs, and the serial pair battle of the same night ran 22.5, so only the same-turn A/B above compares.
- Solo (one X4 on x4-d, the battle, 'pass'): 29.4-29.9 steps per second (the 30 Hz tick), `path_release` 5.9 ms.

Open: the 4-player cross-PC run of 30 Nov that split at 3600 with both keys ('early' and the parallel pathing) has not been
repeated with 'pass'; a hot join with it on; the Linux twin (none: mixed sessions keep it off).

## The Gravidar pass beside the pathing pass, read as at its publish: 'shadow' (4 Dec; a session default)

`native_gate_gravidar_overlap = 'shadow'` (`determinism/scripts/radar/gravidar_shadow.h`, in `native_gate_defaults.lua` D.ON) publishes the
gated Gravidar pass under the MoveWorker's lock right before the pathing release and joins it after the pathing join, as
'after' and 'pass' do. 'pass' let the pass read live while the pathing pass wrote, and split the 4-player battle capture
(above). 'shadow' gives the pass's radar refresh what the serial order ('after': the pass after the pathing pass) gives it.

What the pass reads, from the 9.00 code: the refresh 0xeaf660 looks a unit up at 0xeaf85b (0x10b2dc0, the bucket lock held)
and reads it only through slot 2, its lock +0x18, its time +0xa8 and the contacts copy 0x10ac970 (+0x68/+0x70). It writes
nothing to the unit and keeps no pointer to it. An active unit (vtable 0x2c67610) is written by the pass's own slot 7
(`gravidar_unit`) and replaced by the maker 0x10b2aa0 at 0x10b2c99 (the create path, a message to the worker follows).
So, between the publish and the pathing join:
- the refresh's lookup goes to a stand-in unit (per thread: the active vtable, the ID, the lock, the time and contacts of a
  copy); the copy is made at the unit's first read, or before its first write (slot 7), or before the maker replaces it (then
  the old unit is pinned as the ID's unit for the rest of the window and not read again);
- the copies live in a side table keyed by (ID, unit), emptied at the next window; a copy that cannot be made stops the gate
  (reason 62);
- watch (diagnostic, counted only, in `GRAVIDAR_OVERLAP`): the lookup's entry jumps to a census that counts every other
  caller's lookup inside a window by caller (9.00 RVA) and thread class, and whether it found an active unit (`foreign=`,
  `foreign_active=`, `callers=`): such a reader reads live beside the pass. Every fourth window, after the Gravidar join,
  each unit copied on read only and still its ID's unit is read again and compared with its copy (`verified=`, `missed=`,
  `missed_id=`): a difference is a writer the hooks miss (or one after the window's close, which the refresh never saw:
  an upper bound).

Proofs (live, DLL 3831c42b8, before the watch; 150 ms; the second test PC):
- The 4-player battle capture (save_009, plan4, the capture where 'pass' split at 3600 and 4160-4220 and perf6's 'unit' at
  5983), 4 clients, all 'shadow', 9.00, 6,599 ticks (radarpar u4sh, run 20261204-210126): in sync, the censuses of 1800, 3600
  and 5400 equal, 0 digest mismatches; 2,420,442 shadowed lookups on every client, 0 failures, no replace inside a window.
  The same capture with the overlap off stayed in sync too (perf6 u4off).
- Mixed with the serial order: 3 clients on the hotfix 634655, far apart (player 3 inside Getsu Fune's region field), clients
  1 and 3 'shadow', client 2 'after', 8,999 ticks (radarpar mx3, run 20261204-211705): in sync, the 5 censuses (1800 .. 9000)
  equal. The Gravidar wait of a step: 3.6 ms on the 'after' client, 0.32-0.34 ms on the 'shadow' clients.

Every client of a session takes the same value (where the previous pass's events reach the queue moves with it); a mixed
Windows/Linux session keeps it off (`MIXED_PLATFORM_WINDOWS_SETS`). Open: the steps-per-second A/B (off vs 'shadow', the
same slots back to back; deferred until after 0.25.3-rc2); the watch's live counts; a hot join with it on; the 4-player
cross-PC run.

## Another player's fire turned the UI: an effect's camera shake on the chain (29-30 Nov; three clients on one PC)

User report (#115, the showcase's spread4, rk22): "a movement bug where the UI moves based on another player's movement";
later, live: "the HUD glitch is triggered when you fire guns at a locked target".

- **What it looked like.** On a client k flying straight elsewhere, the whole world-space UI (speed arc, brackets, tutorial
  box, radar, mission panel, call window, subtitles) turned by about 9 degrees of yaw with a slight roll, while the cockpit
  and the world stayed still, for as long as player 1's trigger was held on a target. The release check's hud fight
  (`release_check.py hud --fight on`, three clients, slot 1 fighting four Xenon fighters by the ship control, slots 2 and 3
  on X4's docking autopilot in another sector): 0.10-0.12 of the window on clients 2 and 3, in every run on rk22.
- **What it was not** (one fight each, all still sliding): the zoom pulse of a gun's shot (0x97ce80, muted), the gate's aim
  assist, the midstep frame, the shots' and the own ship's prediction, every render-only frame. Not with fire=False, not
  with the trigger held at nothing, not with slot 1 only shot at. The HUD's anchor scene, Universe's UI anchor and the
  published poses (sampled every 0.33 s) stayed as at rest.
- **Why.** X4's effects of player 1's shots and hits, made near view point 1 on every client, put a shaking link
  (U::ShakingCameraMovementController, vtable 0x2bae680, made at 0xd651b9) in front of the camera's chain, one per effect.
  The seated-camera rule (`native_gate_pilot_present_seat_camera`, players/camera/pilot_walk_camera.h) left a chain with an
  unknown class whole, so on client k X4's head link and the shakes landed on the UI. `walk_cam` other= rose exactly in
  player 1's firing stretches, with that vtable.
- **The fix** (same setting, a default; branch contrib/ferrite-ui-bridge): a seated chain with a shake comes off whole in the
  presentation scope, and at the scope's exit, with X4's chain back, the gate does what X4's camera render does first
  (0x983160) and which ran without the chain: every shake that its own test (slot 54: its curve at the frame's time) calls
  finished goes through X4's unlink (0x675f50). Client 1 keeps X4's own shake. Status `seat_cam=on/scopes/whole/shake/long`,
  `cam_aged=aged/faults`.
- **Three wrong turns on the way.** v1 gave up at chains of more than 8 links (every hit adds one). v2 took the chain off in
  the scope but let the shakes pile up (X4 ages them out at the render, inside the scope): from player 1's first hits on,
  every seated scope saw more than 64 links. v3 kept the chain on and hid it only from the UI's camera rotation
  (UICameraBridge, 0x978750): the UI still turned (+0.12), so the UI's rotation reads the chain somewhere else too.
- **Proof:** release check hud, three clients, contrib/ferrite-ui-bridge on the release line with the ship control (30 Nov).
  Slot 1 fighting (fix4A): clients 2 and 3 -0.000/-0.006 and +0.001/-0.009 of the window (rk22 0.10-0.12; at most 0.020),
  slot 1's own HUD 0.064 (X4's shake and turn), in sync. The camera chain read every 0.25 s on all three clients: two links at
  rest, up to 11 in the fight, two again after it, no shake left at the end, client 1 and clients 2 and 3 alike
  (cam_aged=360 on each of clients 2 and 3, no fault). Slot 2 fighting (fix4slot2): clients 1 and 3 -0.003/+0.001 and
  -0.001/-0.008, slot 2's own HUD 0.042, in sync (slot 2's fire makes no shake: X4 makes them for view point 1's camera).
- Not yet: the shake of client k's own shots and hits (X4 makes it for view point 1's camera only).

## Every simulation object from zero bytes: 2,299 pinned allocations (28 Nov; offline audit, one-X4 and pair runs)

The motion solver was one case of a general pattern. X4's allocator 0x14b7140 does not clear memory, and X4's
constructors leave fields and padding unset in many simulation objects. `native_gate_solver_init` (the same default,
the same stop 254) now zero-fills the pinned allocations of the pathing, movement, AI, physics, JPM and component
families and the motion solvers, at the allocation, before X4 stores anything into the block.

- **The audit (offline, .local/audit).** A harness maps X4.exe with its relocations, imports and unwind tables, points
  the allocator at its own, and runs each constructor twice, over 0xab and over 0x5c. A byte that keeps the fill both
  times is one the constructor leaves unset. It reproduces the solver's 24,126. Unset bytes elsewhere: the Agent 0xe85360,
  279 of 0xf90 (whole 16-byte fields at +0xf0 and +0x290); the Linear flight model 0xeb4f40, 100 of 0x4c0; the Highway
  model 0xeb1a10, 53 of 0x270; the Player and EnterFurnace movement controllers, 212 and 148 of 0x3c0; AIScriptContext
  0x1071ce0, 300 of 0x260 (a 256-byte block at +0x148); the behaviours BigFight 0xed1560 and SwarmDrone 0xed2a10, 22 to 54;
  about 20 classes on one 0xf8-byte value-source base, 193 each. The Steering model, the region fields, the
  GravidarListener, XPhys, the PlayerController and the component loaders need live game state and fault offline. A
  static read-before-write check is not conclusive: the reads of unset offsets sit in code that several classes share.
- **The sites** (`determinism/flight/solver_init_sites.h`): 479 allocations of a constant size (`mov ecx, size; ...; call
  0x14b7140`, nothing else writing rcx in between), each followed by the block's constructor, and the three in-place
  controller solvers. Each site's window, from the size load to the end of the constructor call, is pinned.
  The 'inline' family (bit 7) adds 1,817 more: allocations whose block X4 builds inline, with no constructor call,
  found by `.local/audit/scan_inline.py` (a vtable stored at +0 of the block before a ret or jmp). Examples are events
  (TriggerAnimationEvent, WarpEvent, KillCheckEvent), movement controllers, cutscene value sources and UI conditions.
  They include the 0xc0 LinearDecelerationController that the kill path builds at 0x517009, with 20 more of its places
  from the lazy-load agent's list and 0xd66b6a added by hand. The two TargetSpeedController places that rebuild a
  controller in place have no allocation, so the allocation fill does not cover them. 322 more inline sites are left out
  (`.local/audit/collide.py`) because they lie inside a function whose RVA another module's code names, and such a
  module's pin may read those bytes from the image directly. The speech module (determinism/scripts/npc/npc_deadline.h) hashes
  1,555 bytes at 0x563d30 that way, and two inline sites there made it refuse to arm.
  `native_gate_solver_init_skip` leaves families unpatched: skip=128 runs without the inline family.
- **Where the fill happens.** Each site's allocation call goes through a thunk of its own (`mov r11d, site; jmp`) to an
  allocation stub. The stub calls X4's allocator on its own frame, copying the allocator's fifth argument (its only
  stack argument), then fills the block if the requested size is the site's pinned size. Any other size is left alone
  and counted (`other_size`). It then returns the block to X4: calloc for those sites. The in-place controller solvers
  have no allocation. Their constructor call (`lea rcx,[this+0x3b0]` inside the PlayerController's own constructors,
  which write nothing at +0x3b0..+0x1930f before it) goes through a constructor stub that fills the solver's bytes.
- **Why at the allocation.** The first version filled at the constructor call, and two kinds of site broke it.
  - At 0xeb5de5 and 0xebe9e3 the call after the allocation runs on a container, not on the new node. The fill wiped a
    flight model's live list, and both clients crashed at 0xeb7595 on tick 4.
  - 21 sites store into the block before that call: `new std::string` is `[rax]=0, [rax+0x10]=0, [rax+0x18]=0xf; call
    0x975a0` (assign); others write list heads and a -1.0f. The fill overwrote those stores. With 0xa5 X4 crashed in
    the load at 0x19eff96 (memcpy into a string whose pointer and capacity read 0xa5a5...). With zeros the damage was
    mostly hidden: an empty string with capacity 0 simply reallocates.
  Filled at the allocation, every site is safe by construction.
  rk22's four-site module (the Agent's solver 0xe9603c and the three in-place ones) has neither case. Between that
  allocation and its call there is only a stack store, and nothing is written into the solver's bytes before the
  in-place calls.
- **The release line's call.** rk22's probe arms the module with `gate.solver_init()`, no arguments. This DLL takes
  that form as rk22's own mode: zeros at the four motion-solver sites only (the 'solvers' family), every other family
  unpatched. So an overlay whose probe comes from the release line keeps its behaviour with this DLL. This branch's
  probe passes the mode (1 zeros, 2 measure, 3 cross, 4 verify) and the diagnostic keys; any other mode is refused.
  Tested in `determinism/flight/tests/test_solver_init.h` (the old form arms exactly the four sites of rk22's table).
- **Modes.** true (zeros). 'verify' (no fill; each site's allocations, `SOLVER_INIT_SITE ... allocated= other_size=`).
  'measure' (0xa5, read back a tick later: `SOLVER_INIT_ROW`). 'cross' (zeros on slot 1, 0xa5 on the others: a pair
  parts where a residue byte is read). `native_gate_solver_init_cats` picks the families 'cross' and 'measure' apply
  to; the others get zeros. The motion solvers are family bit 6, so cats=63 crosses everything but the known reader.
  `native_gate_solver_init_only={lo,hi}` restricts them to a range of site indices (a bisection aid).
- **Live, filled at the allocation** (pair runs on one PC, cap0 with a third X4 beside each run; 29 Nov):
  - DLL b372785a. cap0 zero: in sync to 1,840, twice. cap0 full cross with 0xa5 (slot 1 zeros, slot 2 0xa5, the
    solvers included) and cross with cats=191 (everything but the solvers), twice: all in sync. The release check's
    satellite, 2 players: PASS 15 of 15.
  - DLL ce5dd318 (`native_gate_solver_init_fill`). Cross with 0xff (NaN as a double or a float, all ones as an
    integer or a pointer): cap0 with the solvers and with cats=191, the Mars battle and the busy wharf with cats=191:
    all in sync to their ends, and no crash. The Mars battle on zero: in sync to 3,460.
  - One X4, all sites filled with 0xa5 (measure): cap0, and on the laptop the Mars battle and the wharf, all to their
    ends.
  - So in these scenes no read of these blocks' unset bytes changes the simulation, whether the bytes are zero, 0xa5
    or 0xff, and no unset pointer is followed. The cap0 split that rk22's module cured came from residue of another
    form: real pointers or values of live objects. The cross test cannot model that; a fill of zeros makes it the
    same on every client.
  - The decisive A/B (30 Nov 01:00 to 01:40, cap0, a third X4 beside every pair run, each variant twice and
    interleaved). Both off (the new DLL with `native_gate_solver_init=false`): split at 1,597 and at 1,610 (245 and 232
    desync ticks). rk22's four-site module (DLL 5e3aecdb): in sync to 1,840 twice. The new module on zero (ce5dd318,
    2,299 sites): in sync to 1,840 twice. The new module crossing 0xff with the solvers: in sync to 1,840. So zero at
    the allocation cures cap0 as rk22's module does, and the cross does not part the pair: the residue that matters
    is real data, and zeros make it the same on every client.
  - Scenes rk22's four sites might not cover (30 Nov 05:14 to 05:52, pair runs, the takes built with the showcase
    tree's Lua, F = rk22 6d73a441, N = ce5dd318 on zero). crisis0 (the Xenon crisis in Argon Prime, 40 ships, which
    split at 11,882 on 27 Nov with an older DLL): F and N both in sync to 12,640. mine8 (the rid split): F and N both
    split at 4,757 with 6,400 desync ticks each, the same. So neither scene shows a split the zero fill cures and rk22's
    module does not; mine8's is of another class.
- **Earlier live results** (the fill at the constructor call, before these fixes). Verify on one X4: cap0 184 sites
  and 204,879 constructions; the Mars battle 188 and 229,752; the wharf 185 and 297,906. No construction had a block
  other than its allocation's. cap0 zero on the pair: in sync to 1,840 twice. The Mars battle on zero: in sync to 3,460.
  The release check's satellite, 2 players: PASS 15 of 15.
- **Cost with the inline family** (zero, per client). cap0: about 1.06 million fills, 260 MB over 1,840 ticks (140
  KiB a tick). The Mars battle: 1.24 to 1.30 million, 294 to 304 MB over 3,460 ticks (85 KiB a tick). The wharf: 2.3
  million, 450 MB over 11,553 ticks (38 KiB a tick). The busiest tick, the load, is 75,000 to 87,000 fills and 8 to
  13 MB. Without the inline family, cap0 takes about 205,000 fills and 136 MB.
- **Time against rk22's four-site module** (30 Nov, this PC, F = rk22 6d73a441, N = this module on zero, ce5dd318).
  The rk9 flight, `release_check perf --solo 1 --minutes 4 --repeat 2` (interleaved, x4-a, x4-b and x4-d held):
  PASS, per tick 30,640 against 30,639 us, processor time per tick 40,083 against 39,851 us, 30.0 ticks/s both. The
  Mars battle (two clients, 3,460 ticks, `native_gate_frame_timing`, F/N/F/N, `release_check perf-logs`): per tick
  34,660 against 34,906 us on client 1 and 33,415 against 33,626 us on client 2 (+0.7% and +0.6%; the two F runs alone
  differ by 0.6%), 27.3 to 27.4 ticks/s both, all four in sync. Each fill is a fresh block that its constructor then
  writes for the most part anyway.

## A client's view key raises no view event in the simulation (30 Nov; synthetic test, offline reading)

Seen in #121's runs (kill120 (a) with the signal rows, two clients on one PC): one tick after each of client 2's own
view keys (external view at 360 and 1,812, cockpit at 1,770, 3,570 and 3,612) client 2 alone had MD event frames on
player.entity, raised with no script frame above them. Without the view keys (the same take, the five keys left out)
the two clients' notice rows were the same. The stack: X4::GameClient::vfunc2 (the client's input) ->
U::UniverseMapBehavior's view switch -> EventSource::PostEvent 0x99a3f0 -> dispatched at once -> the cues.

Each view switch posts a view event on the player (U::CockpitViewActivatedEvent at 0x9fa361, ExternalView at 0x9fa8d8,
ExternalTargetView at 0x9fafc1, FloatingView at 0x9fb636) and then signals player.entity 'deactivate_cinematic_camera'
(0x9fbd40). MD hears the four events as event_player_activated_cockpit_view / _external_view / _external_target_view /
_floating_view; only md/scenario_tutorials.xml listens, and no tutorial is offered in a session.

`native_gate_view_events` (a session default; `determinism/attention/view_events.h`; no stop reason: a pin that does not match
leaves X4 as it is and says so in the status) points the four PostEvent calls at a wrapper: while it is on, an event of
one of the four classes is released as PostEvent releases a dispatched one (its deleting destructor 0xf04b0 with 1) and
not posted; anything else passes unchanged. Every slot alike, player 1's view key too. Status `VIEW_EVENTS installed=
on= dropped=cockpit/external/external_target/floating passed= why=` with the other status rows.

Not here: the cinematic camera's player.entity signals (0x9fbd40's 'deactivate_cinematic_camera' and the live stream's
'activate_cinematic_camera', 'activate_liveStream_Map', 'cinematic_camera_change_target', 'cinematic_camera_change_
location'). They hold MD state while a cinematic camera runs (md/cinematiccamera.xml: GalaxyObserver's groups, the
manager's reset), so they become per-player actions through the input stream, with the presentation on the owner's
screen only; until then they are inert unless a live-stream camera runs (no listener otherwise).

Tested: the gate build's synthetic test (off passes every event; on releases each of the four with flag 1 unposted,
whatever the open slot: 2, 3 and 8; any other event, a null one passes; arming refused after the first tick). Not yet
run live.

## Big battles: a capital's turrets stepped in what one client drew (30 Nov; two clients on one PC)

Issue #109: the 2-client cut of the showcase take crisis6t split at 3,416, mine8's cut at 4,757, cap4vf (four clients) at
2,895 on an extra volley of a player destroyer's guns on client 1.

- **Why.** The eight flak turrets of destroyer 6f1e7 (6f1fe..6f207) stood alike on both clients in a timed state
  without an event transition. When its stage ended, client 2, which watches the destroyer, moved their animation units on
  in what it draws (its cache build at 2,029, the render pass inside its presentation scope at 2,030); client 1 drew six
  of them not at all. The state they reached takes the ship's stance event, so at 3,385 the event reached every turret on
  client 2 and one on client 1, and the turrets got ready at 3,415 on one client and 3,522 on the other. The anim clock's
  rule 'any' did not hold the step: nobody waited on those units.
- **The fix** (`native_gate_anim_clock='events'` and `native_gate_anim_clock_present=true`, both defaults now;
  presentation/render/anim_clock.h): a unit whose state machine takes events and whose owner is a weapon (U::Weapon, U::Turret,
  U::MissileTurret, U::MissileLauncher, U::BombLauncher) does not go on in what a client draws; the simulation's next
  sample takes the step on every client. The render pass inside client k's presentation scope counts as drawn. Doors,
  bays, rooms and production modules go on as before: held that way too (the first version), they moved the station's
  steps to the simulation and player 2's walk in rooms took 64 turns instead of 39. The event types cannot tell them apart
  (every event-driven definition lists the same two, 2 and the stance event 0x86); the owner can.
  `ANIM_CLOCK events= passed= defs= weapons=`, `ANIM_CLOCK_DEF_ROW` (each definition: its first state, types, last owner's
  class, holds, passes). A mixed (Windows and Linux) session turns both off (no Linux twin).
- **Proof** (30 Nov, gate ev3, two clients on one PC; runs in X4-Multiplayer-animev/.local/runs):

| run | what | result | 'events' holds a tick a client |
|---|---|---|---|
| cr21 | crisis cut (defaults: split 3,416) | in sync to the end, 7,780 | 46 / 101 (turrets in the battle) |
| m8g | mine8 cut (defaults: split 4,757) | in sync to the end, 5,080 | 77 / 84 (unnarrowed: 188 / 201) |
| rmo | action_tests rooms | in sync to 18,041, every step passes both players; player 2 at the pad at 5,162 after 31 turns (release line 5,202 / 39; unnarrowed 6,065 / 64); 701 s (release line 685, unnarrowed 758) | 37 / 27 (unnarrowed: 124 / 118) |

  The rooms run is not the release line's run tick for tick: the turrets of a container ship docked there (715df, 715e6)
  are held in cache builds from tick 3, so the nav mesh digest differs from the release line's from tick 14; both clients
  agree throughout.

## A client's map refreshed the poses its radar read (#117, 30 Nov; two clients on one PC)

Take npc2_h4 (contrib/ferrite-117-four: player 2 sits in Kessa's RVS-616 in Morning Star IV, its map looks at KMZ-561 in
Black Hole Sun V from 250 km at tick 6,015) split at 6,026 on slot 2 in every run without the fix (eight: three on
sig121h4/h6, five on the diagnostic watch builds). On client 2 alone the Gravidar scan of Windfall III at 6,024 put 41
Vigor ships in the player's live view; ObjectEnteredLiveView at 6,025 made them known to the player (X4's known-to
setter, slot 758, from the event handler 0x6d1020), the Vigor fighters saw the player-owned Erlking and attacked it on
that client. Earlier watches had looked at 5,940..6,010 and 5,975..5,995 (plan ticks are the gate's issued ticks less
40), before the look; at the right ticks they see all of it.

Why (diagnostic rows MLW on the npc-md agent's sig121 tree, never merged): both clients scanned the same sectors with
the same units, ranges, factors and visibilities, but from other poses. The scan takes each unit's pose from the
published view caches, and U::Component::BuildCache 0x3d4a80 publishes a component when one of its cache specifications
is due. The map's behaviours (RadarBehavior and UniverseMapBehavior slots 144 and 11) add kind 8 specifications
(AddCacheSpecification 0x3d5180, flags 9 on the zone of an object they show, 2 on its sector) from GameRender::Move, two
or three a tick, on what each client's map shows. Client 2's map asked for the Erlking's zone at 6,017; on client 2 the
Erlking and the Vigor ships stood at their current poses (0x51919 15 km from the Erlking), on client 1 at the poses
published long before (0x51919 47 km away, outside the 40 km radar bound).

`native_gate_map_specs` (a session default; `presentation/ui/map_specs.h`; stop reason 255 when the hook is lost) hooks
AddCacheSpecification's entry: a kind 8 call on the frame thread in a client-local scope (presentation, view, dispatch,
render, UI, camera: view_ui_scope) is not added; every other call is X4's ('observe' counts only). Status `MAP_SPECS
installed= on= mode= calls= views= local= refused= scopes=present/view/dispatch/render/ui/camera last= why=`. What it
costs: a far object on a player's map shows the pose the simulation last published for it (a sector's own specifications
republish it while it has attention), not one refreshed for that map alone. Not checked by eye yet.

Tested: the gate build's synthetic test and its native-image pin; npc2_h4 in sync through all 7,601 ticks in 4 of 4 runs
(an earlier build that also held client-local kind 7 calls, then three on the branch's own DLL; MAP_SPECS refused about
13,000 to 15,000 kind 8 calls a client a run, every one of them in render scope on client 1 and in player 2's
presentation scope on client 2: the simulation itself made none), no reveal on either client (3 Vigor ships known, as
without the look), relations unchanged; npc2_h4n (the map open, never moved; before: 71 objects apart at 6,300 across 37
sectors) in sync through 7,601 too, so that split was the same writer: an open map's own requests. Runs on one PC
through the proof tree (this branch with contrib/ferrite-117-four merged, for the plans), the PC's queue and slot locks.

## The map showed far ships where they had been (6 Dec, hand test; written, not yet built or run in X4)

The user: the map had a ship where it was not. Likely cause: the cost of
`native_gate_map_specs` above. Read in X4 9.00's code, not measured on that ship: away from the players X4 publishes an
object's pose when it is attached to a zone and not again before the next zone, so a ship that came through a gate stays
drawn at the gate. In single player the map itself fills that gap, one request per sector and highway it draws.

`native_gate_map_fresh` (a session default; `presentation/ui/map_fresh.h`, `native_gate_map_fresh_core.lua`): the block stays, and
the request travels. Each client sends the sectors and highways its map and radar asked for in the last second (changes
only, input section 'mapview', at most 25 bytes a step); every client adds X4's own refresh for all players' places at
the same tick, every second tick (one request publishes in two steps). At most 16 places a player and 48 at a time,
more take turns. A leaving or joining player's list is emptied; a joiner takes the lists in its package; nothing is
refreshed from a join's SAVE_AT until ten ticks after its save. X4's radar then sees the fresh positions too, on every
client, as in single player with the map open.

To measure it: `native_gate_map_fresh_rows = N` logs, on every client every N ticks, how far the drawn positions in those
sectors are from the simulated ones (`MAP_FRESH_ROW objects= moved= over_1km= mean_m= worst_m=`), with
`native_gate_map_fresh = 'observe'` for the same session without the refresh. Status `MAP_FRESH places=<per slot> all=
refreshes= missing= hold= refusals= mode=` and `MAP_FRESH_GATE added= missing= faults= asked=sector:,highway:,other:,full:`.

## What players 2..N hear: the fights beside them, through an open cockpit, footsteps that end (2 Dec; one X4 on x4-d)

The user's player 2 of 1 Dec: "weapons feel quieter from other ships", "audio feels a bit different". render_parity's
audio rows of 1 Dec (render-20261201-223650) had the battle at -13.0 dB on client 1, -21.0 on client 2, -16.9 on client
3 (the control -15.7), and clients 2 and 3 louder at the station. The test profiles' sound settings are the same on
every client (X4LS_CLIENT_CONFIG, the same config.xml); the user's own player 2 had its own config apart until 1 Dec
(docs/LAUNCHER.md "Changes made in multiplayer": volume 0.24 against 0.13, ambient 0.07 against 0.00).

How it was found: `gate.sound_census` (diagnostics/census/sound_census.h, read only) lists the voices X4 plays on a client, their
gain, distance curve and the low-pass filter, and render_parity reads it at every reading (op `rp_sound`); the duet spot
puts every player 100 m beside the viewer at one fight; `--runs S1,S2` plays the same plan with player 1 or player 2 as
the only X4 on x4-d (`--solo`), SR is S1 again (the control). Four causes, the first three fixed:

- **The effects of a fight near player 2 were not made.** EffectObject creation `0xd717a0` skips a short effect
  farther from the camera than its visible distance, and the effects group answered that camera with view point 1's
  stand-in, one stand-in per sector: an NPC fight 1-2 km from player 2, player 1 60 km away in the same sector, was
  culled on every client (S2 on build c2: 25.0 of 25.7 creations a frame culled at the battle, player 1 at the same
  spot 9.1 of 20.9), and the muzzle and impact sounds with them. Now an effect is judged from the latched view point
  of its sector nearest to it (`rc_effect_nearest`, determinism/attention/region_camera.h; the same on every client: latched view
  points, simulation transforms at the effect's own time). Status `REGION_CAMERA effect_policy=calls/own/stand-in/near/first`.
  It replaces 0.24.1's rule of 1 Dec (`rc_effect_shared_sector`: while a seated player 2..N's ship was in view point
  1's sector, every short effect there was made, also those far from every player; status `.../shared`): that one
  made more effects than stock, and covered view point 1's sector only (not players 2 and 3 in a sector without
  player 1, nor a player on foot).
- **Player 2's own hull muffled everything outside.** X4 lowers and low-pass filters a sound by the transmissions of
  the components between it and the listener's room; a ship and its cockpit are open (1.0) when ship slot 1147
  (`0x7dcb00`) finds an entity at the pilot post, X4's player at slot 1's post. A slot player sits outside its ship's
  tree, so player 2's ship was closed: client 2's battle voices were filtered at every reading, client 1's never.
  `native_gate_ship_sound_open` (a session default, presentation/ui/ship_open.h) answers open for a seated slot's ship, X4's
  answer for every other (status `PLAYER_SOUND open=on/installed/calls/slot_answers`; tick check 221 `open_slot_lost`).
- **A walking noise that never ended.** X4 stops a voice (`0x14ef7b0`) only with the voice's own emitter; the sound's
  source rule gives player 2's sounds X4's player's emitter, so their stops never matched, and the walking noise loop
  (`footstep_player_walking_noise_01`, repeat -1, at the listener) played through the whole foot spot after player 2's
  walk (client 2 5.4 dB louder there, gain 0.39). The stop's entry now continues with the voice's own emitter when
  the rule had replaced it (status `PLAYER_SOUND ... stop=installed/calls/moved/parked`).
- **Each player's story at its own moments** (not a fault): a call's lines, its chimes (ui_mission_objective,
  comm_incoming_off) and a player's alerts come when that player's story or fight brings them, so render_parity sets
  music, speech and interface volume to 0 on every client (CLIENT_SETTINGS); the census still lists those voices.

Live, S1 against S2 (one X4 each on x4-d, the cadet start, 2 Dec; mean of each second's peak):

| spot | build c2 (before) p1 / p2 | c6 (effects, open cockpit) p1 / p2 | c7/c8 (all three, interface 0) p1 / p2 |
| --- | --- | --- | --- |
| battle | -11.2 / -24.4 dB | -10.3 / -13.1 dB | -11.6 / -13.8 dB |
| duet | -9.0 / -14.4 dB | -10.4 / -12.2 dB | -9.1 / -9.8 dB |
| foot | -45.0 / -39.6 dB | -46.5 / -38.8 dB (the walking noise) | -45.8 / -46.8 dB |
| station | -46.3 / -40.6 dB | -46.2 / -40.7 dB (player 2's story chimes) | -46.6 / -45.0 dB |
| belt, carrier | -47.2 / -44.7, -47.5 / -47.5 dB | -46.9 / -44.8, -47.2 / -47.5 dB | -47.2 / -47.1, -47.5 / -47.6 dB |

With c6 client 2's battle voices are no longer filtered (0 of 146 readings, before 143 of 143), the census's gain sum
at the battle 2.44 against client 1's 2.60, the effects culled 5.0 of 26.4 a frame against 3.7 of 21.9. With c8 the
walking noise is gone from client 2's foot readings (PLAYER_SOUND `stop=1/22723/1/0`: one moved voice's stop met) and
no audio row is beyond the noise (3 dB; render-20261202-074746-c8solo, S1 of build c7, the same code; its control run
SR got no readings: its X4 reached the start menu late beside three others, so the noise is the floor). The fights are
the same script, not the same fight: the viewer's ship stands in it and the shots differ from run to run (run S1 of
build c2, c6 and c7: -11.2, -10.3 and -11.6 dB, 77, 110 and 79 voices at the battle).

The pair turn (render-20261202-040924-c8pair: A, B, R with two clients at 150 ms, C as `--solo 3`, S2; build c8).
Run B (player 2 the viewer, both clients live) in sync through 5,380 ticks, its effect cull the same on both clients
(`effect_policy=18431/0/0/8156/10211`: 8,156 effects judged from view point 2, 10,211 from view point 1); runs A and
R split at tick 1052 and later at the census ticks exactly as the runs of 1 Dec without these changes did (the
asteroid belt's split, contrib/ferrite-fields); C and S2 in sync. Audio (mean of each second's peak):

| spot | p1 (A) | p1 again (R) | p2 (B) | p3 (C) | p2 alone (S2) |
| --- | --- | --- | --- | --- | --- |
| station | -46.3 | | -46.3 | -46.8 | -46.3 |
| battle | -12.9 | -16.4 | -18.3 | -14.5 | -13.5 |
| duet | -10.3 | -10.3 | -10.6 | -13.6 | -12.0 |
| foot | -25.4 | -25.7 | -33.4 | -37.0 | -45.5 |

The station is level for every view (1 Dec: p2 -38.6, p3 -34.8 against -46.4); the battle's control itself spreads
3.5 dB (two runs of the same view: the fight is not the same twice), and every view lies inside twice that. The duet
compares two clients at one fight at the same moments: client 2 beside client 1 -0.8 dB (run A) and -1.2 dB (R), the
voices heard by both at +0.1 dB (median gain). In run B the meter read nothing from client 1 at any spot (its census
lists the duet's voices: 167 heard by both clients, -0.1 dB), so B's own duet check failed on the meter. Open: the foot
spot is louder in the pair runs than alone (a terran_s_01 ship's timeline sounds 225-243 m from the docked ship, ship
blowouts near the pad), and client 1 there 8 dB louder than client 2; the test does not pin where the walk back ends
(the place on foot varies), so it is not yet known whether this is the listener's place or the sound.

After the merge with contrib/ferrite-p2-all (the nearest view point replacing 0.24.1's shared-sector rule; render
-20261202-094136-m1pair, A and B at 150 ms): run B in sync through 5,380 ticks, `effect_policy=16750/0/0/7191/9495` on
both clients; its duet client 2 beside client 1 +0.2 dB (-10.8 against -10.9), 156 voices heard by both at -0.1 dB;
run A's 1052 split as before. The Windows meter read nothing from either client in that run A (as from client 1 in the
earlier run B), while their censuses list the voices (A's duet: 76 heard by both, +0.1 dB): one run in two or three
loses a client's session to the meter, so a -100 dB view is the meter, not the game.

Not covered: the Linux gate has none of the three (a mixed session keeps the old sound for players 2..N there);
sounds of player 1 heard on client 2 stay silent (parked), as player 2's are on client 1; the occlusion through a
slot player's own station rooms on foot was not measured.

## Another player's ship in the menus: greyed out (1 Dec; two clients on one PC)

Manual test of 0.24.0: "shouldn't be able to add another player's ship to a squad - can see the option, it should be
greyed out". In coop every slot shares the player faction, so another player's slot ship is a "player-owned" ship to
X4's menus. What they offered for it (stock menu_interactmenu.lua, menu_map.lua 9.00):

- interact menu (flight target, the map's right click): "Assign" as a subordinate of the own ship (`assign`,
  main_assignments_*: the report), the own selected ships as its subordinates (selected_assignments_*), its orders and
  queue rows (main_orders, order, override, sync points), rename, fleet name/logo, paint, crew transfer, trade with it,
  "Transfer to" (teleport), dock at the player, recall, arm turrets, deploy from it, comm, tow; with it among the map's
  selected ships every order of the selection.
- map: its Information (name box, drop cargo, weapon settings), Crew (sliders, hire), Loadout (weapon and turret
  settings), Order queue and Standing orders tabs, editable as for an own ship.

What a click did until now: orders and queue edits were refused by the replay (`slot_ship`), the trade and faction
families' authority refused it; but the flight family's calls (self-destruct, drop cargo, weapons, turrets, drones) and
the build/assets claims (crew, rename, sell, store, upgrade, mods) ran on another player's ship.

Now (`K.other_ship_menus` in native_gate_ui_replay_core.lua, on whenever the UI replay is): the interact menu's entries
go in inactive with "This is another player's ship." while its target or a selected ship is another slot's ship,
except Info, guidance, encyclopedia, target/view, behaviour inspection, live stream, scan and match speed, the own
squad's broadcast orders, and (target only) the own ships' follow / dock at / fly to it. The map's five tabs draw it
with isplayerowned false (read-only, as X4 draws a ship that is not the player's). Safety net: the flight family's
calls naming another slot's ship (all but a dock request's container) and the build/assets claims and Lua
SetComponentName records naming one are refused at capture (`other_slot_ship`) and skipped at the apply by every
client (status `other_ship=refused/skipped`). Own ships and NPC-crewed fleet ships stay as they were. Not covered: the
comm key (INPUT_ACTION_COMM_ACTION) on another player's ship outside the menu, the map's right-click order on space
(refused by the queue family, not greyed).

Tested: gate build's synthetic tests (presentation/ui/replay/tests/test_ui_replay.h: capture refusal per call, dock request passes, skip at
the apply for slot 1's section, slot 2's own ship runs; presentation/ui/menus/tests/test_ui_build.h), LuaJIT tests on mocked menus
(tests/test_native_gate_ui_replay.py OtherShipMenuTests, read against the stock scripts in x4-re; test_native_gate_ui_build.py).
Live: `tools/dev/action_tests.py other_ship_menus` (two clients on one PC at 150 ms, save_009: the interact menu on the
other player's ship, with it selected, on the own fleet ship; the greyed "Assign" run by its handler). Run 20261201-205038
found the target case open (X4's menu.componentSlot is an ffi struct, the check took a Lua table only; fixed). Run
20261201-215351 passed every check for both players: 67 and 69 of 74/76 entries greyed on the other player's ship (Info,
guidance, target, view, live stream open), 81 of 88 with it selected, 0 on the own fleet ship, the other ship without a
commander after the greyed Assign ran anyway, in sync at all 2,020 ticks. The map's read-only tabs were not checked live.

## A plotted course and the navigator's line: player.activemissionwaypoint per client (3 Dec; a live game)

Live game of 0.25.1 (terran1, factions, continued from the 1 Dec save c1-t36000; player 2 over the internet, 220 ms):
split at 5314, a step digest, not a census tick. The census at 5400 was equal on both clients (all four roots). What
parted was the shared runtime-ID word: client 2 took four more IDs at 5313 (RUNTIME_IDS next= 0x19f224 against
0x19f220 at 5360). At 5313 client 2 alone ran an MD frame of player.entity's `event_object_signalled` (nine
listeners: Modes, three Notifications, NPC_UseCases.UseCaseManager.UseCase), one extra AI-script run (SCRIPT_RNG
exec+2 range+2 raise+1 between 5300 and 5360, equal before) and FindUseCaseActors (the caller rows). Player 1 had
flown on autopilot through a gate into player 2's sector at 5280.

- **The reader.** move.autopilot's navigator handler: `event_object_changed_attention` of a gate of `$gates` turning
  inzone, if `event.object == player.activemissionwaypoint`; its NPCUseCase_NavApproachJumpGate signals player.entity
  'npc_usecase'. The only AI reader of the property (md/conversations.xml's "Way to" is the other).
- **Why per client [F, 9.00].** The property (0xcd7f85 in Scripts::EvaluateKeywordProperty) reads the manager's active
  mission's guidance record (0x5ea3c0: the entry's +0x420, the waypoint's ID at +0x120, found by 0x153100). X4's guidance update 0x113cbd0
  writes that record for whatever X4's active mission is at the moment (its timer at manager +0x30, its event
  listeners, SetActiveMission). Between the frames X4's active mission is a client's display
  (players/missions/mission_owners.h, 'active'): player 1's own course on client 1 (MISSIONS_PER_PLAYER course=b11c1; player 1
  had plotted it at 2233 from the interact menu), slot 1's simulation mission on every other client (a1=b0b83). So
  b0b83's record was fresh on client 2 and stale on client 1; inside the autopilot's frame both read b0b83's record
  (the a1 rule), and the gate matched on client 2 only.
- **The fix (`players/missions/mission_waypoint.h`, armed with missions per player, a session default).** In a script frame
  the property answers from the simulation, for the frame's player (slot k in slot k's scope, else slot 1): the
  waypoint of that player's simulation active mission from that player's position, computed by the gate with X4's own
  update steps (the entry's targets copied, 0x11461c0, the copy freed) in the slots' pass every 30 ticks and whenever
  the slot's active mission changed, the same on every client. X4's own record stays for the HUD and the map (the
  local course). Status: MISSIONS_PER_PLAYER `waypoint=installed/answered/native/none/refreshes/refused/why`.

Tested: the gate build's synthetic test (players/missions/tests/test_mission_waypoint.h: the frame rule, the answer, the pass's
schedule, X4's record of slot 1's mission different on two clients and the answer the same) and the pins on the 9.00
image. The live check is the game's own journal replayed (docs/LAUNCHER.md "Journal replay") with player 1's course
plotted on client 1 at 2233 as in the game.

## A kill's reward and a world scene for the player they belong to (3 Dec; two clients on one PC)

Two live reports of 3 Dec on 0.25.1 (Steam hotfix 634655, a Terran Cadet game over the internet):

- **"audio when killing a criminal doesn't show".** Player 2, in the Asteroid Belt, shot and destroyed a criminal mass
  traffic ship (DOA-003, owner `criminal`); player 1 was in Getsu Fune. The kill itself reached the game as player 2's
  (`kill=1/1`, Notifications' KilledObjects and IllegalActivity.PlayerKills ran as slot 2's frames), but what X4 says and
  shows about it did not: the attacked pilot's line (Notifications.PlayerOwnedShipAttacks) was asked in slot 2's scope
  by a frame that named no player's ship, so it was nobody's and followed the same-sector rule: said on player 1's
  client, muted on player 2's. The reward (IllegalActivity: AccumulateRewards, then 45 s later ReputationTrigger, the
  rewarding NPC's thanks on the monitor and the payment) runs from a deferred signal and a timed check, frames of
  nobody's: the thanks go to "the player", player 1, and the bounty's money notice (event_player_money_updated on
  player 1's object) with its sound `ui_mon_eve_money_up` was player 1's.
- **"hyperion cutscene from player 1 also goes to player 2".** md.Story_Hyperion is a world story nobody owns; its
  sighting starts at player 1's own sector change (Hyperion_Sighting_Triggers, X4's own post on player 1's object),
  which fires its sibling Hyperion_Sighting_Start with signal_cue_instantly; the sibling's sub-cues show the call, the
  Cryptid Huntress' lines and, after the accept, the full-screen scene 'OrbitIndefinitelySlower'. None of it was
  anybody's, and a cutscene made in nobody's frame is shown on every client (MD_FULLSCREEN seen=3 owned=0).

The fixes (contrib/ferrite-killaudio, on p2-all cf6970f7):

- **Notices in a player's own scope** (players/missions/mission_owners.h `mpp_notice_slot`): a frame of a notice script
  (Notifications, NPC_UseCases, Modes) whose event names no player's ship is the player's whose scope it runs in
  (status `notices=.../scoped/param`); outside every scope the event's parameter decides when it is a player's ship or
  player (event_player_owned_attacked_object's attacker: player 1's shot).
- **The reward for its earner** (tools/dev/native_gate_quiet_notifications.xml): AccumulateRewards keeps the earner on
  the rewarding NPC, and ReputationTrigger hands the stock use case to that player's own relay, md/x4lan_slot_p<k>.xml
  (tools/dev/native_gate_defaults.py `slot_relay_md`; slot k's by its name, `gate.mpp_first`, armed by the probe:
  SLOT_RELAYS_ARMED). The use case, its call, its lines, the callback's payment and the money notice are then player
  k's (rows REWARD_RELAY, SLOT_RELAY). Without the relay's answer the stock signal runs.
- **Player 1's own place events and place trees** (players/slots/pilot_death.h `pvehk_place1`, players/missions/mission_owners.h):
  X4's place posts on player 1's object (the same eight sites as players 2..N's) make the frames of the cues nobody
  owns that they run player 1's; inside a place tree (player 1's, or a forwarded one of slot k) a static cue nobody owns
  that fires is claimed for that player until it waits again (status `placetree=p1frames/watched/claims/full`,
  `place1=posts`). A first player's claim of a cue that waits again also goes in the forward now, so the other players'
  events reach a world trigger again after its script reset it.

Proof (gate build-ka1, sha256 49a70797; tools/dev/action_tests.py, two clients at 150 ms on one PC, x4-a):

- `bounty`, pinned 9.00 (run 20261203-151031) and the Steam hotfix 634655 (run 20261203-152427, `X4_BUILD unmapped=0`):
  all checks pass, in sync at all 7,486 / 7,562 ticks (4 whole-world captures each). The police licence fixture
  (Argon), player 1 kills a criminal XS in Argon Prime, player 2 one in The Reach (cluster_07, warped there first: another
  cluster than player 1's). Player 2's kill: KilledObjects and PlayerKills slot 2's on both clients; the reward through
  X4LAN_SlotP2 (`SLOT_RELAY slot=2`, `REWARD_RELAY relayed=1`); the police representative's thanks requested with
  owner=2, `SPEECH_START muted=0` on client 2 and `muted=1` on client 1; the money notice (PlayerMoneyTransfer)
  slot 2's frame on both clients, shown on client 2 only; MD_MEDIA `ui=1/0/0/0/1/1` on each client (its own player's
  call shown, the other's hidden). Player 1's the same way round (owner=1, heard on client 1, muted on client 2).
- `scene`, 9.00 (run 20261203-151636) and the hotfix (run 20261203-153041): all checks pass, in sync. Player 1 warped
  into Second Contact II Flashpoint (cluster_13), then player 2 into The Reach (cluster_07): each scene's frame is its
  player's (`PLACETREE_SCENE player=` that player in the delayed sub-cue), MD_FULLSCREEN seen +2 owned +2, and each
  client presented one scene (its own player's) and hid one (`shown` +1, `hidden` +1).
- Not covered live: the attacked pilot's line itself (the fixture's criminal ships come without a pilot; the frame is
  the attacker's: `MPP_NOTICE ... PlayerOwnedShipAttacks` slot=1 for player 1's shot by its parameter, slot=2 for
  player 2's in its scope). Open: X4's own events of player 1 that name nobody (its money notice after a reward, its
  kill frames) are frames of nobody's as before; in coop the wallet is one, so its money notice shows on every client.

## Timelines rewards per player (5 Dec; two clients on the second test PC)

In single player X4 gives the main game rewards for the Timelines scenarios a profile has finished: an abandoned ship
per scenario in a fixed sector (claim it: 5 paint mods, its research, its blueprints), a lockbox for the Khaak battle,
and sectors that open (President's End; Hatikvah's Faith, Nopileos' Memorial and Matrix #101; the epilogue's Kaori
sectors), plus the racing trophy in the headquarters' office. A multiplayer client runs in a launcher profile, so until
now nobody's progress reached a session. Now every player gets what its own profile earned (`native_gate_timelines`, on
by default; tools/dev/native_gate_timelines.py has the model):

- **Each player's own progress.** The player's launcher reads the reward keys of its own profile's `userdata.xml`, read
  only (docs/LAUNCHER.md "Own settings", `timelines.py`), into its own client config. A few seconds into the game (45
  ticks into the pilot window; for a joiner 45 ticks after its handover) that client tells the session once, as its own
  click through the UI replay's events family: `SignalObject(galaxy, 'x4lan_timelines', id, {slot*100+faction, A, B,
  epoch})` (the twelve ratings as decimal digits of A and B). Every client runs it at the same tick, so every client
  holds the same table for every slot. Rows: `TIMELINES_ARMED`, `TIMELINES_ANNOUNCE_SENT` on the client, then
  `TIMELINES_ANNOUNCE` on every client.
- **Identity.** The chat name's key (`n` + FNV-1a 64 of the name in lower case), or `s<slot>` for a player who kept the
  default name. Two players with the same name in one session never share records: the second gets its own, `d<slot>`
  + the session's epoch (8 hex of the session token's digest; a continued game has a new token).
- **Each player's own copies.** Our MD (our own text; X4's macros, sectors, wares and text ids by name):
  X4LAN_Timelines keeps a record per identity (copies made, claimed, researched) and X4LAN_TimelinesP<k> is slot k's
  by its name (`gate.mpp_first`, as the slot relays and cover lines: `TIMELINES_SLOTS_ARMED`), so its frames run as
  player k on every client, also after a continue or a join. P<k> makes player k's own ABANDONED copy of each reward
  it is entitled to: ownerless, without a pilot, its paint, at a safe position near X4's place (copies of two players
  stand apart), held at 33..66 % hull as X4 holds it, the Sapporo with its Khaak guard when it first comes into a live
  view, and the Khaak cache (a wreck and a lockbox) per entitled player. Rows `TIMELINES_SPAWN`, `TIMELINES_BEGIN`.
- **Claims (X4's rule).** P<k> watches only player k's copies, for X4's condition: the copy goes to player k's faction.
  Then player k gets 5 paint mods, a racer's limited blueprint key, the research (shown once player k's faction has
  its headquarters' research: the shared one in coop and for player 1, player k's own copy of the headquarters plot in
  factions mode) and the blueprints once it is researched. Coop: whoever claims player k's copy, the company gets the
  ship and player k the rewards (X4 rewards the player faction getting the ship, not who boarded it). Factions: another
  company that takes player k's copy gets the ship and no reward, as an NPC capture in X4. Row `TIMELINES_CLAIM`,
  `TIMELINES_RESEARCH`.
- **Notifications on the owner's client only:** the unlock list, the claim and the cache are `show_notification`s in
  player k's frames (presentation/ui/menus/md_presentation.h). X4 writes a mail for each; a mail is in the save and would reach
  every player, so none is written.
- **World unlocks** open when ANY player's table has them: X4's own waiting cue is forced
  (`md.Setup_DLC_Timelines.PresidentsEnd_Unlock`, `M0Battle_Unlock`, `Epilogue_Unlock`, `Setup_Racing_Trophy` for a
  race at 5 stars), so X4's own actions run, none copied. Row `TIMELINES_WORLD`.
- **No duplicates.** A continued game (new epoch) or a hot join announces again: only what that identity has no copy of
  is made, its unclaimed copies are watched again from its current slot's script (the old slot's script lets go,
  `TIMELINES_RELEASE`), and research of copies claimed before resumes. The records are our MD's state, in every save and
  every join save.
- **The profile userdata, one table of the session** (`native_gate_userdata_view`, on by default, Windows gate;
  session/userdata.h). X4 keeps a profile's userdata (unlocks, Timelines progress, the stats MD counts for custom
  starts) in the profile, and each client's X4 had its own: a joiner lacked the keys the session's MD had written
  (story_hq_signal_leak), a menu's write reached MD on one client only. Now, before the load, every key moves into the
  client's own UI shadow and out of X4's documents, so the canonical table starts empty everywhere and holds what MD
  writes (X4's own writes, alike on every client). The menus' SetUserData stays on its client (chat read marks,
  `*_ui_read`, ...) and their reads see the shadow first. Of the keys menus write, MD reads three
  (`tutorial_started_from`, `timelines_player_character_macro` at a tutorial's end, `timelines_hub_player_isfemale`
  in the Timelines hub), only in game starts a session cannot host; a write of one is counted (`sim_writes`,
  `last_sim` in `USERDATA_VIEW`). A joiner's documents become the saver's at its admission (the join package's
  `userdata` state), before its first tick. Rows `USERDATA_VIEW_ARMED`, `USERDATA_VIEW_RESTORED`; stop reason 147 if a
  hooked export table entry changes. The Timelines keys are never in the canonical table, so X4's own static reward
  cues see no value on any client.
- **Live (5 Dec, tl2, e4cd829e9, the second test PC, two clients, X4 9.00, 150 ms, players warped apart):** in sync
  for all 18,040 ticks (10 game minutes), 0 errors, 0 drops, 0.98x real time. Test ratings (`X4LS_TEST_TIMELINES`):
  slot 1 protect_object 3, race_1 4, presidents_end_1 1, escort_1 1; slot 2 escort_1 2, khaak_boss_battle 1, race_1 1.
  Both announces were applied on both clients at tick 92 with the same ratings; X4's PresidentsEnd_Unlock was forced;
  slot 1 got the Cutlass (Heretic's End), the Elite Sport (CEO's Doubt) and a Xenon F (Nopileos' Fortune), slot 2 its
  own Elite Sport and Xenon F beside slot 1's and the Khaak cache (Black Hole Sun IV), the same ships with the same
  codes and positions on both clients; the test claim of slot 2's Xenon F at tick 1540 ran P2's claim (`TIMELINES_CLAIM
  slot=2 ... owner=<player faction>`). Owner-only: client 1 skipped slot 2's two notifications and client 2 slot 1's one
  (`OWNER_PRESENTATION ... by=` show_notification). The userdata view: moved=2 at the arming on both, the canonical
  store 3/0 on both for the whole game, no MD error. Not read in that run: the paint mods in player 2's inventory and
  the research (no headquarters in that session). tl1 before it found MD's rule that a text key of a table starts with
  '$' (fixed) and had a test plan for client 1 only (the session's own desync, not the feature's).
- **Not covered yet:** Boso Ta's research lines (spoken in X4's own cue), the Timelines hub's own notifications (a
  Timelines game start, not hostable), a player who leaves and joins again in another slot of the same session (counted
  as a second player with that name: its own records).
- Tests (synthetic): tests/test_native_gate_timelines.py (the announce in LuaJIT, the call through the real UI replay
  codec within one event, the generated MD, the records across a game, a continue, a hot join and a duplicate name, the
  probe's wiring; with `X4LAN_GAMEDATA` the table against the installed game's facts, read only),
  tests/test_launcher_timelines.py.

## Player 2's turns and player 1's map (3 Dec; eight two-client runs on one PC at 150 ms)

The user's live report (0.25.1, the host, the Steam hotfix, a friend over the internet as player 2): player 1's map
seemed to scale and slide about as if player 1 were moving, though only player 2 was; later, that player 1's map
slewed after a sharp turn of player 2.

- **The live session** (client 1's log of that game; the relay's input journal). Player 1 opened the map at tick 29,383 and
  closed it at 30,399, sitting dead still, in long-range scan mode, with no soft target (the receipt's slot 1:
  activity 2, target 0). Player 2 steered with the mouse at full deflection, boosted, stepped its throttle by the wheel,
  went into travel at 29,621 (about 1.7 km/s) and out at 29,952, then fought and turned hard (hull 100 to 94).
- **What X4's map does** [F, 9.00 and the hotfix: the same code]. The map is a U::HoloMap that AddHoloMap (0x22c270) hangs
  in the player's room; its camera's controller (U::HoloMapCameraMovementController 0x2c3fba0, slot 49 0xda25a0) is
  anchored on the holomap and builds the camera from the holomap's centre +0x320, rotation +0x360..+0x38f and distance
  +0x3dc. The holomap's Move (slot 674, 0xe18f30, slot 3) sets the centre's target +0x330 from the focus +0x2e0 (the
  behaviour's slot 18: the focus's place in its sector at the game time) and eases centre, rotation and distance toward
  their targets (0xe1e230): a focused ship that moves is followed, with that easing. The universe map never turns with
  its focus (UniverseMapBehavior slot 23 answers no; the HUD radar's does). menu_map.lua focuses the player's soft target
  at the opening, else the player's own object; a double-click on an object (the map or its lists) focuses that one. The
  map's rotation target +0x390 comes from the map's own input only (0xe1d810: ranges 0x19..0x1c, 0x26, 0x27 at
  0x38f4d80..0x38f4d94 through 0xe1c710, states at 0x38f4dac..0x38f4db3 through 0xe1c280, and the mouse).
- **The probe** (`native_gate_map_watch`, diagnostic, diagnostics/watches/map_watch.h; `action_tests.py run mapslew`): every step
  client 1 logs MAP_WATCH: the holomap's focus, centre, rotation, distance and their targets, the map camera's drawn entry,
  the map's input globals, the player camera (mode, zoom, its chain of movement controllers with the effects' shakes),
  and, sampled inside slot 10 with every display swap in place, how often the map camera's and the player camera's banks
  changed (r10=, p10=); both ships' headings. Player 1 parks 20 km behind a station of cluster 14 with the map open (or
  `--cockpit`); player 2 turns hard by the mouse (the record's cursor outputs, `gate.pilot_stock_cursor`) or the stick
  (`--stick`), boosts, steps the wheel, goes into travel, turns in travel, leaves it, turns again: first 6 km from player
  1, then at Mars (cluster 101). Window pictures of client 1 every 3 s.
- **Results** (all in sync to about 7,450 ticks; pinned 9.00 unless named):
  stick turns and travel (run 1), the mouse with player 1's long-range scan mode on (2), with boost and the wheel (3),
  the same on the Steam hotfix (4) and with the 0.25.1 gate itself (5): player 1's map centre, rotation, distance and drawn
  camera unchanged in every step of both phases (about 1,700 steps of player 2's turns each), its pictures identical.
  Player 1 in the cockpit (6): its camera as drawn unchanged in every frame of both phases, pictures still. Player 2
  fighting the snapshot's Xenon fighters with its guns on (7): no shake ever on client 1's camera chain (2 links, 0
  shakes in every step), the map still. Player 1's map focused on player 2's ship, as a double-click does (8): the map's
  centre follows player 2 in every step (88 km of panning in the near phase, 76 km in the far one), eased, and never
  turns.
- **Reading.** Nothing of player 2's steering, boost, travel or fight reaches player 1's map or camera through the
  session: the only way found for player 1's map to slide with player 2 is X4's own follow of a focused object, which
  plays alike in the single-player game when the map focuses a moving ship. In a shared company player 2's ship is in
  player 1's lists, so a double-click on it there or on the map focuses it. Not settled: whether the user's map was
  focused on player 2 (no row of the session says; the soft target was not).
- **Not yet:** a session's own map focus in the rows (a MAP_WATCH row in play sessions would name it), the mouse of a real
  person on client 2 (the cursor hook records the same outputs, without the aim bits of a window with the focus).

## Player 2's flying and player 1's map, through the cockpit head (7 Dec; native_gate_head_own)

The user's report (0.26.3-pre1, the host, the Steam hotfix, player 2 over the internet): player 1's map still moved with
the Head Movement Intensity option when player 2 flew. The third report of it (3 Dec above).

- **What X4 does** [F, 9.00 pinned; the hotfix the same code]. The option Head Movement Intensity is config.xml
  `cockpitcamerascale` (0..1; X4 writes 0.50 when it is missing; the global 0x2f4b9c8). It scales the poses of the cockpit
  head (U::CockpitHeadCameraMovementController, slot 49 0x988af0), of an effect's shake and of the translation link. The
  head is a link on the player camera's chain (Universe+0x3d0, +0x20); its pose comes from the PlayerController it was
  made for (+0x90): that controller's pathing state (its slot 68) and the travel and boost shakes the head owns.
  0xd895a0(controller) makes a head when the camera holds none and X4's player sits in the ship it controls; a
  PlayerController's end (0xd84730) drops the camera's first head (0xd89840), whoever's it is.
- **Why player 2's flying reached player 1's map.** Slot k's PlayerController is made and ended in slot k's scope (X4's
  player is slot k's there), against each client's own camera. Player 2's stand-up dropped player 1's head on every
  client, and player 2's next seat made one for player 2's controller on every client (with player 1 off its seat, at
  once). From then on client 1's camera swayed with player 2's ship. A seated player 1's UI got the head's pose through
  the UI's camera (U::Camera::UICameraBridge slots 2 and 3, which take every head and shake link off, while the eye has
  none since native_gate_fpc_base): on 0.26.3-pre1 the map moved and scaled with player 2. Since d3900c981 (player 1's
  menus in travel) the UI's camera leaves a seated player 1's head out, so the map stays; a walking player 1's eye
  (Camera::GetOffset applies the chain off a seat) and the zoom (0x97c140 reads the first link) still got it.
  The 3 Dec runs did not show it because player 2 never stood up there; the option was X4's default 0.50 in those test
  profiles (the launcher's config.xml has no cockpitcamerascale), not 0.
- **The fix** (presentation/render/head_own.h, native_gate_head_own, a session default): X4 makes a head only for this client's own
  slot (client 1: X4's own player; client k: slot k); a controller's end drops its own head only; a head of another
  slot's controller goes off this client's camera every tick (outside every scope). The map watch's rows name the head's
  owner (head=), its pose (hp=, hmax=) and what the UI's camera got of it (ui=). `action_tests.py run mapsway`.
- **Before the fix, measured** (run msb, the second test PC, the hotfix, 150 ms, both clients at Head Movement Intensity
  1.00, player 2 in Argon Prime, player 1 parked at Mars; in sync to 6,492 ticks, 0.63x real time; its play timeout ended
  it in phase B). On both clients the camera's head was player 1's from the load, none from player 2's stand-up (tick
  478), player 2's from its sit-down (1,987), none from player 1's own stand-up (4,647), player 2's again from player 2's
  next sit-down while player 1 stood (6,484). Phase A (2,000..4,400: player 2 turning, boosting, in and out of travel;
  player 1 seated, its map open): client 1's head was player 2's in all 2,400 steps and moved up to 20,000 um (2 cm, the
  travel push) and 17,167 urad (1.0 degree); the UI's camera asked it 15,762 times, and d3900c981 left all of it out (0 um
  reached the UI; up to 19,999 um left out). Without that (0.26.3-pre1) all of it reached player 1's UI and map. Player
  1's eye and the map camera did not change in any of 4,329 drawn frames.
- **With the fix, measured** (run msa, the same set-up, all three phases, in sync at all 14,204 ticks with 7 equal world
  captures, 1.02x real time). A (player 1 seated, map open, player 2 standing up, sitting down, flying hard): client 1's
  head stayed player 1's in all 2,400 steps, its pose 0 um / 0 urad, nothing to leave out of the UI (16,500 asks), the eye
  and the map camera unchanged in 4,619 frames, the holomap still; player 2's own head on client 2 up to 2 cm / 0.63 degree.
  B (player 1 standing in its cockpit with the map open while player 2 stood up, sat down and flew hard): no head on
  client 1's camera, eye and map camera unchanged in 4,720 frames. C (the other way round): client 2's head stayed player
  2's and never changed (the UI's camera asks none in player 2's scope); its eye and map moved only with its own ship,
  which still cruised at about 110 m/s from phase B (the map focused on it, X4's follow): the run's own 'still' check for
  C fails on that, not on player 1. Player 1's own head swayed with player 1's flight (up to 2 cm / 0.85 degree, 2,202
  frames), as X4 computes it; the eye has shown no head movement of player 1 since native_gate_fpc_base (1 Dec).

## Not yet

- **A scripted thrust right after an undock (7 Dec, open).** In scripted runs (save_009's wharf, one or two clients, today's
  builds and 0.26.3-pre1 alike) the ship lifts about 31 m off its pad and holds; a held accelerate key moves it a few
  hundred metres while something turns it, then it holds again (X4's `isdocking` stays true). The user's undocks by hand
  flew away. Next look: X4's collision-avoidance assist next to the module (`GetCollisionAvoidanceAssistOption`).
- **Two PCs: built and run on one PC through the LAN address, not yet between two PCs.** See "Two PCs" above.
  - Intel against AMD is untested: their reciprocal instructions differ, and a desync there would be silent and
    logged.
  - Windows against Linux: with `--mixed-platform` on both, a battle lane agrees to tick 27 (8 Nov); the Linux
    people stack is still being ported.
- **Two people on one PC.** Keyboard and mouse go to the focused window only. Whether X4 reads a gamepad in an
  unfocused window is unverified.
  - HUD markers and the radar (fixed 9 Nov). Your own ship is drawn about 100 ms ahead of the simulation so it answers
    the controls at once. The HUD's brackets and lead marks were still placed for the simulated camera, so while you
    steered they all slid off their targets in the same direction. They are now placed for the camera the picture is
    drawn with (`native_gate_own_predict_hud`, a default). Player 2's radar showed player 1's surroundings, because
    X4 attaches the radar to the player's ship once at load (`native_gate_hud_ship_refresh`, a default; its first form,
    an MD event, never reached X4's scripts: 6 Dec below).
  - The weapon panel of players 2 and up (6 Dec, user report: guns bought at a wharf shot but were not shown). X4's HUD
    script counts the weapons only when X4 tells it, and X4 tells it of player 1's ship. The panel of players 2 and up
    showed player 1's number of guns from the load and kept the old ones after a refit until they stood up and sat down
    again. Now their own client looks three times a second and tells its own HUD (`UI_HUD_EVENT` rows): at the load, after a refit,
    a group change, another ship (`presentation/ui/hud_events.h`). Also: guns that came into the active weapon group without a
    change of the group's number did not shoot (a refit that replaced all of them); now they do
    (`PILOT_FIRE_STATUS follow=`). Tested on X4's image and with mocks, not yet in a live run.
  - Markers, second pass, and target lock (9 Nov, after a played session). The picture is not drawn at the predicted
    pose itself: with other ships drawn between the last two steps, every frame is drawn up to one step behind it
    (the step's frame at -1, the frame between two steps at about -0.5). The markers now aim at the mean of the
    offsets the last step's frames were drawn with (hud5: -0.75 on both clients), so they are off by a quarter step
    at most. The stock HUD's soft-target lock (it keeps your target while you steer hard at a small ship) was refused
    102 times in that session with an info line each few seconds; it only touches the UI's own target manager and
    now runs. The HUD's own encyclopedia entries (AddKnownItem) are still not shared, but no longer print an info line.
  - Throttle, boost and travel drive (24 Nov, user report: speed changes and engaging or disengaging travel mode
    answered late). The speed bar asked the simulation (Lua's GetPlayerSpeed): its arrow, number and
    boost/travel colour came the input delay after the key, and a wheel step or a stop moved the drawn ship that late
    too. The bar now answers from your own latest inputs, in the frame of the key: the set speed by X4's throttle rules
    (step sizes fitted from the simulation), boost and travel at once, a refused one (no boost energy, a jammed drive)
    gone again within a few ticks; the drawn ship takes the predicted throttle (`native_gate_own_throttle`, a default;
    `false` turns it off; presentation/render/own_throttle.h). The speed number is the drawn ship's only while it answers your own
    throttle change, up to the set speed and never past it; otherwise it is the simulation's, as player 1's (rel16
    release check: after a travel stop the number read 137 at 162 m/s for 9 ticks for player 2). Still on
    the simulation's time: the boost energy bar, the travel charge sound, tint and messages, engine sounds and effects.
  - The cursor (fixed 9 Nov, the focus rule in `players/input/pilot_stock.h`). X4 reads the PC's one cursor in the
    unfocused window too. When the cursor is in the other window, X4 sees it at this window's edge. Before the fix,
    that edge position steered this window's ship on every client (cursor steering), aimed its guns there, and turned
    its camera. Now a window without the focus records neutral cursor steering and no aim, and skips the camera and
    menu inputs that would engage. A release always passes, so nothing stays held. The client's stock status counts
    each drop in `unfocused_drops=cursor/aim/local`.
- **Desync recovery.** None: a session that differs stays different.
  - Hot join: `x4ls play --open` with `x4ls join` (no `--arm-at`) stays in lockstep in hj27/hj28, but a join timed
    at an engaging gun can still part (see "Joining a running game"). Rejoin after a drop exists in lane runs only.
  - After a late join a few large ships still differ (reports/LOCKSTEP-HOTJOIN-20261101.txt).
- **Desync indicator in game.** None, so that desyncs stay silent. `tools/dev/native_gate_desync_watch.py --status
  .local/runs/<time>/desync-status.json` shows one in the console.
- **Up to 8 players.** The gate has 8 slots (`--players 2..8`), but natively it has only been run with 2 or 3.
  Stock piloting knows 4 cockpit ships, so slots 5..8 need a session with per-player starts (`x4ls new-session`).
- **Lobby, first form:** the main-menu Multiplayer page starts a session whose players are all there at the start
  (see "Start from the main menu"). A join into a running game still goes through `x4ls join`, and X4 has to be
  started by `x4ls lobby`, not from Steam.
- **Do not resize or maximise an X4 window during a session.** X4 reloads its UI on a resize; the session's script then
  starts again in the middle of the session, is refused and that client stops (11 Nov, twice). `x4ls play --borderless`
  starts the clients of this PC in X4's borderless window, which cannot be resized. Picking up after a UI reload is not
  built.
- **A story start as the session's own start:** the Terran cadet start can be captured since 11 Nov (X4 allows no save
  while the wingmate's first line plays; the capture waits for it). Its mission chain belongs to player 1. First hand-on
  play: the step "replace the satellite" was blocked, deploying a satellite was refused; deployables are shared since
  11 Nov (the ship menu's and the map's deploy entries; the deploy keys stay refused).
- **A start's story for the player who took that start, first form (11 Nov, by name):** until now only player 1 had a
  start's story; a player in slots 2..N who took, say, the Terran cadet start got its ship and place and none of its
  missions. `x4ls new-session ... --start K=<start> --omit K=world --story K` gives slot K the start's own script
  (`x4ls starts`: `player-start=ship+story`): X4's script runs unchanged as that player, 60 ticks into the session (30
  ticks after the join for a slot that joins). Since 24 Nov a further player on the same start plays their own
  copy of the story ("Several players on one start" above).
  Run on 11 Nov (two X4 on one PC, discover as the session's start, slot 2 on the Terran cadet start, 3 minutes, the
  same result twice): the cadet mission began for player 2 on both clients, was player 2's active mission and listed on
  client 2 only, the wingmate's lines were spoken on client 2 only, and it went from part 1 to part 2 when player 2's
  ship reached the satellite, at the same game time on both clients; 0 desyncs, world checks equal at every check.
  Not shown yet: a slot that joins a running session, any start but the Terran cadet, a person playing it through.
  What the cadet chain still needs for a player 2..N after the first parts: leaving the ship in a spacesuit and the
  repair laser, and long-range scan (works for every player since 17 Nov, see the mission tests).
- **After a person's session with that story (11 Nov, the same evening): what was fixed, with three scripted runs** (two
  X4 on one PC, discover as the session's start, slot 2 on the Terran cadet start with its story, 3640 ticks each; slot
  2 gets up from its seat, walks forward and sits down again; scripted input, not a person's keys):
  - A map open on one client no longer splits the session. Stock scripts ask whether a full-screen menu is open, and
    each PC gave its own answer: one client queued a crew scene the other started. While a session runs, scripts now
    get "no menu open" on every client. Side effect: a hint or an ambient line that waits for a menu to close can come
    while a map is open. (All three runs armed it; that the split is gone needs a person with a map open.)
  - Help texts, notifications, a menu a cue opens, the cockpit tint, a screen fade, music and achievements of a cue
    that belongs to one player (a mission they accepted, their start's story) run on that player's client only. In the
    runs client 1 skipped one such action of player 2's story (its music) and client 2 ran it; runtime IDs and world
    checks stayed equal.
  - Coop relations: a player's start can only raise the shared relations, not lower them. With discover as the
    session's start and a Terran cadet in slot 2, Terran went from hostile to friendly on both clients.
  - A player 2..N who gets up can walk: their client asks for the walking controls although X4 counts only player
    1's seat. The scripted run shows the request on client 2 and none on client 1; the keys of a person are the proof
    still owed.
  - A player's body that is parked while they walk keeps its place for the scripts: the cadet story stayed in its
    part while player 2 walked, and the script error about a distance to the player did not come back.
  - Autopilot and "is this player the pilot" for players 2..N: inside a player's own scripts their ship now answers
    that this player is its pilot (before: the hull's computer pilot, so the autopilot refused with "you are not
    piloting this ship"). Run by its author: player 2's autopilot flew 40 km to a station and stopped on both clients.
    In the get-up run the answer went back to the hull's own pilot while player 2 walked and returned at the sit-down.
  - **Known from these runs:** moving the mouse while a player 2..N walks makes the clients disagree about that
    player's walking record until they sit down (454 ticks in one run; the world checks and runtime IDs stayed equal
    and the session went on). `x4ls new-session --unpiloted K` (a hull without the computer pilot who otherwise
    appears in the seat when the player gets up) does not work yet: the session stops at its start (reason 161, the
    slot's ship is not resolved without a pilot).
  - Still open from that session: the spacesuit terminal, long-range scan for players 2..N, the mission counter on
    another client's HUD counting a mission that is not theirs.
- **A person's second session the same evening (20 game minutes, player 2 on the cadet story, 0 mismatches, no errors):**
  the story ran parts 1 to 6 for player 2 and stops at part 6, which needs the player to leave the ship in a spacesuit
  (not built for players 2..N yet). Found there:
  - **The comm monitor of a story call showed a bare hull instead of the speaker.** Fixed, a session default on the
    Windows gate: the camera of a call the simulation itself starts now counts as a viewer on every client, so the
    speaker's ship has its interior and the speaker is there to film. Two scripted runs (two X4, the wingmate's two calls,
    screenshots of both windows): her face in her cockpit on the monitor, on both clients, 0 mismatches, world checks and
    runtime IDs equal. A Linux client still films the hull (the port is owed), and a player who joins while a call runs
    does not get that call's picture.
  - Known and open: the call's monitor and subtitles also appear on the other players' screens (the voice does not);
    "Autopilot Activated" is shown on every screen when one player engages theirs; the computer pilot still takes the
    seat when a player gets up, the start's relation changes are announced one by one, and the cockpit HUD stays while
    walking (all three are built and wait for their runs).
  - The stick while the autopilot flies (24 Nov, action test `apsteer` on the diagnostic branch, the stick's yaw axis
    held for 3 s three times): it turns neither player 1's ship (X4's own player) nor player 2's while the autopilot is
    engaged, before travel and in it, and turns both after Shift+A. X4 9.00 hands the ship to its pathing while the
    autopilot is on (the PlayerController's flight targets come from the agent, the HUD's steering strength reads 0),
    so player 2 flies as player 1 does here.
- **Not built yet:** stories other scripts run for the whole game (faction plots) per player; they stay the
  session's (player 1's). The headquarters plot has a first form per player in factions mode (`--plot K=hq`,
  "A headquarters and research per player faction" above).
  - Personal missions per player, first form (9 Nov, on by default; `--set native_gate_missions_per_player=false`
    turns it off): a mission player 2 accepts is player 2's on every client. Its script sees player 2, their ship and their sector
    (mpp1: 900 ticks, 0 desyncs).
  - Each player has their own active mission, and each client's mission menus list its own player's missions (mpp2,
    9 Nov: two players, a mission each, 900 ticks, 0 desyncs).
  - Generic mission offers are made around every player, not only player 1: about every 3 minutes X4's own offer
    selection runs for each further player's sector, and the offers it makes follow that player (mpp5, 9 Nov: player
    2's selection made 8 offers on both clients, 2400 ticks, 0 desyncs). Rewards in factions mode are not per player
    yet.
