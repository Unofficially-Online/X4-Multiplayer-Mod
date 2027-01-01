# MD full screen: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/menus/md_fullscreen.h`. Newest last.

## What X4 does with a full-screen cutscene (X4 9.00, read from the image)

A full-screen cutscene is `play_cutscene` without targetmonitor and without a render target: the camera shot of a
story scene.

- Start: Cutscenes::PlayCutsceneAction 0x10d25e0 makes the cutscene (0x540 bytes, constructor 0x10e71b0) and puts it
  into the cutscene manager's list ([0x3d19900]+0x30, node[0] next, node[2] the cutscene; count +0x38), a cinematic
  one into +0x40 too. The cutscene: +8 its ID, +0x4e8 started, +0x4e9 full screen (no render target of type 5), +0x4ea
  letterbox, +0x4eb cinematic mode, +0x4ec its presentation entered, +0x4ed abortable, +0x530 the sound camera's
  mode. Its camera shots are a tree at +0x2d0 (root +0x2d8, a node's +8 left, +0x10 right, +0x40 the shot); a shot's
  +0x18 is its U::OverlayCamera (vtable 0x2bae0b8), +0x48 its U::EnvironmentCamera (0x2bae0f8), +0x50 its
  Cutscenes::Shot, whose +0x70 is the cutscene.
- Frame: the manager's frame update 0x10f1930 (from U::UniverseFrameUpdate at 0x9fe407: simulation, every client at
  one tick) runs the list's pass 0x10f1a50 (each cutscene's update 0x10e9a60: its shots' updates 0x10d7f60 /
  0x10e22f0 make the shot's cameras at their first pass, put {shot: 100, on} into each camera's activity tree +0x790
  and set the manager's +0xb0 / +0xb8 to them), the finished list's pass, then 0x10ea140 for every cutscene of the
  list (the call at 0x10f1974).
- Present: 0x10ea140, once per full-screen cutscene (+0x4e9 set, +0x4ec clear), is the whole presentation. The player
  camera [g_Universe+0x3d0] and its environment camera [+0x3d8] get {cutscene: 100, off} in their activity trees
  (0xa4deb0, then 0x9829f0: the entry of the highest priority sets the camera's +0x870, which the render reads;
  Camera::vfunc3 0x983160: an inactive camera draws nothing). The UI hides three HUD layers for the cutscene's ID (UI
  controller slot 67, 0xb3fc80). The input object pushes the cutscene's context 0xe (0x1252950, priority 500 or 400)
  and takes the keys STOP_CUTSCENE 0xa5 (abortable only), the letterbox, the cinematic camera's channels and its map
  key (0x1255610, handler 0x10f2180). The cursor goes off; then +0x4ec = 1. Its end is a block of the list's pass
  (0x10f1bf2: cmp [r15+0x4e9],0; je over it): the same undone (0xde470, 0x12558d0, 0x1252af0, 0x982910, slot 69
  0xb3fd90), then +0x450 = 0, before the cutscene's destructor. Nothing else reads +0x4e9 or +0x4ec.
- Sound: the listener's camera 0x9f9ee0 (U::Player 0x70bc10 sets the sound manager's listener room from it; the
  emitters' transforms 0x3e8470, a bullet's) takes the camera 0x10f2110 names: the manager's +0xb0 while the first
  cutscene of the list with a letterbox or cinematic mode has a sound camera mode 0, else none.

Every other reader of the manager is the simulation's or is routed already: +0xb0 (MD's isinfullscreencutscene,
U::Player's update 0x7113e0 at 0x713041, the scenes, traffic and highway helpers 0x9fc950.., the bullets' cadence)
stays as X4 leaves it, and so do both lists, every cutscene's own bytes and its shots. view_cameras makes the shots'
viewers for the attention from the same list; the camera events that a camera's activity change posts at once
(0x97dff0) are this client's own under native_gate_view_triggers 'block'.

## Owner-only presentation (late Nov)

On every client, deterministic in what it changes (only this client's cameras, UI and input):
- Owner: md_media's action hook notes the cutscenes the action put into the list with +0x4e9 set, with the slot whose
  own cue's frame made them (`mpp_show_slot`: slot k's scope with an owned frame, or a cue of slot 1's own). Made in
  nobody's frame a cutscene is everybody's, as before. At most MFS_MAX at once; a full table leaves the next one
  everybody's (counted).
- On a client that is not the owner's: the call at 0x10f1974 comes here (slots' near page) and X4's 0x10ea140 does not
  run for that cutscene. The player's cameras stay on; the HUD, the input context, the keys and the cursor stay this
  client's; +0x4ec is set as X4 sets it. Every camera of its shots gets {key: priority 0x7fffffff, off} in its activity
  tree (X4's 0xa4deb0 and 0x9829f0, in the same frame the shot made it): it draws nothing here. The end block is
  jumped over (0x10f1c00 -> stub: X4's mov edx,2 or 0x10f1d98, where +0x450 = 0 runs as always). The listener's camera
  answers none for it (0x9f9f42 -> stub, rax..r11 kept: the caller holds r9..r11 across X4's call): this client's own
  camera, as without the scene.
- On the owner's client: X4's presentation and its end, unchanged: the shot, the hidden HUD, the cutscene's input
  context and keys, exactly as a game of one shows it to its player. The thread's simulation RNG word is held around
  them (and around the cameras' changes on the others): what runs on one client only must not move it (rng_moved=
  counts a draw that was put back).
- Pinned (refused on another build): the presentation 0x10ea140 (the pin of virtual_players), the manager's frame
  update 0x10f1930, the list's pass 0x10f1a50 (both sites as X4 has them), the listener's camera 0x9f9ee0, 0x10f2110,
  the activity tree's insert 0xa4deb0 and recompute 0x9829f0, a cutscene's update 0x10e9a60 (the shots' tree) and both
  shot updates up to their cameras (0x10d7f60, 0x10e22f0).

## The cutscene's keys ride the stock record

The presentation registers X4's handler 0x10f2180 (input+0x63e0, the actions' multimap) for STOP_CUTSCENE 0xa5
(abortable scenes; the key Escape while the cutscene's context 0xe is on), the letterbox 0x164, the cinematic camera's
channels 0x165..0x168 and lock 0x16a, and 0x71 (the map key, which ends a cinematic mode). The handler changes the
simulation: 0xa5 stops the first abortable cutscene of the list (0x10f1800: +0x200, reason 2, into the finished list;
with a cinematic one 0x10f16f0 as well), 0x71 the cinematic ones; both post deactivate_cinematic_camera to the player
entity (0x9fbd40, which also raises cinematic_camera_deactivated in the UI: the docked menu comes back); 0x164 flips
the manager's +0xc0 and every cutscene's +0x4ea; the others signal the player entity. Run by the client whose key it
was, alone, it parted the worlds. With this module they ride the stock record (pilot_stock: their verdict is replay,
the record carries them as actions):
- Capture: this client's dispatch of one of these IDs (a key, or a scripted input_local) runs the ID's other handlers
  at once, as a presentation ID (the map opens), and records the ID in its own slot's record when X4's handler is
  registered here, that is when this client presents the scene: the owner's Escape skips its scene. Another player's
  Escape is not this ID at all (its own menu: the cutscene's context is not on there), and one that comes as this ID
  anyway runs X4's other handlers only (unpresented=).
- Apply: every client, at the record's tick in its slot's own replay (slot 1 canonical, slot k in its scope): X4's
  handler once for the ID, whatever this client registered. A stop takes the first abortable scene that is the slot's
  own or nobody's: another slot's abortable scenes are masked (+0x4ed) for the call, so player 2's Escape never ends
  player 1's scene. The UI's cinematic_camera_deactivated is raised on the key's own client only (0x9fbed0 -> stub).
- A live stream's shots (25 Dec) are never masked. Their owner is who started the stream (mission_owners'
  `mpp_camera_by`), and a client that joined during the stream does not know it: with the mask by owner that client
  would end the shot at a key that leaves it running on the others. The mark is X4's own byte +0x4eb, written by the
  constructor alone (READING), and all 37 shots of md/cinematiccamera.xml set it. Whose window shows the stream still
  goes by the owner; only presenting clients record the keys, so another player's Escape does not reach the stream.

## Cinematic camera keys on GameClient::OnInputAction (0x163, 0x169)

Two cinematic-camera action IDs — `0x163` (`CINEMATIC_CAMERA_LOCK_TARGET`, F7 in cutscene context) and `0x169`
(`CINEMATIC_CAMERA_SWITCH_CHANNEL`, F6 in cutscene context) — are registered permanently at boot by
`GameClient::Init` (`0x12265ce`, `0x12265ba`) on `GameClient::OnInputAction` (`0x122c070`) rather than by
`MFS_ENTER` on `0x10f2180`. Both post `U::ObjectSignalledEvent` (`cinematic_camera_lock_target` /
`cinematic_camera_switch_channel`) to `player.entity`, which `md/cinematiccamera.xml` acts on to switch or lock
the active cutscene target and cameras. Leaving them local diverged the simulation as soon as a player switched
livestream channels. Both ride the stock record through `md_fullscreen` alongside the `0x10f2180` IDs: local
dispatch skips `GameClient::OnInputAction` and records the action only when this client is presenting a scene
(`0x10f2180` registered under `0x164` `LETTERBOX`, which `MFS_ENTER` adds unconditionally and `MFS_LEAVE` removes);
replay invokes `GameClient::OnInputAction(id)` on every client at the record's tick.

## Saves during a scene

X4 refuses every client's save while any cutscene is in its list (reason 9); the probe's waiting save names whose
scene it waits for (`mfs_live_owner`).

A live stream is such a cutscene in every client's world (X4's reason 9 all the same), but its player alone sees it and
alone can end it (25 Dec), and may leave it open for an hour: a Resync's save would have been refused for 8,000 steps
and given up, a third player's join refused at its one try. So a save the others wait for closes it (READING first; the
games are ls-*-rs1, -rs2, -j2, -j3): `gate.md_fullscreen_owner(1)` = `mfs_stream_owner`, the owner of the listed scene in
X4's cinematic mode; the probe's `X4LAN_STREAM.close` on the streamer's client presses X4's stop key (0xa5,
`pilot_stock_local`), which rides the stock record as the player's own Escape: X4's script gets
'deactivate_cinematic_camera' and ends the stream at one step on every client. When: at each refused try of a Resync's, a
left host's or a long session's save, and from the order of a joiner's save to its step T. Row STREAM_CLOSE why= save=
slot= pressed= (1 on the streamer's client, - on the others). An autosave and a player's own save wait, as for a call.
A client that joined during the stream does not know the streamer and writes no row; the streamer's own always does.

A Resync's save does not wait for the other scenes for ever either (26 Dec, `scenes_end`, `gate.md_media_frame(2)` and
`(3)`): from the fifteenth refused try on (some six seconds) every started scene a player could end is ended by X4's own
stop key, run here for that scene alone, from the sixtieth on every other one too. Nearly every story script that starts
such a scene waits for X4's event of its end somewhere or stops it itself (counted by file over X4's scripts, not read
scene by scene), and the stop gives that event. A scene nobody can end gets the longer time: its story may count on it.

## Not covered

A joiner during a scene presents it (the join package carries no owner).

## A later shot's cameras at an earlier shot's addresses (25 Dec 2026, issue #57)

Reported: while one player sees a scene, the other sees fragments of it. MEASURED in the released 0.29.3 with X4's own
scene at the gate out of Sol (several shots): one of its shots was drawn over the other player's cockpit, with its bars
and its light, and the shots before and behind it were not. The cameras switched off went 2, 3, 3, 5 over four shots.

An entry remembered the cameras it had switched off by their address, and a remembered address was never looked at
again. X4 makes a shot's cameras anew and frees the shot's before, so a later shot's camera can stand at an address of
an earlier one, with an activity tree that holds only the shot's own entry: on. Now a remembered address only counts
while the camera answers 'off' itself (+0x870, which X4's recompute writes from the tree's highest entry); one that
answers 'on' gets our entry. An entry with no place left still switches the camera off (it was left on before).
MD_FULLSCREEN again= counts the cameras switched off at a remembered address, full= x/n those without a place.

## X4's bar at the top after a stream (31 Dec 2026)

A player's report: after a live stream, ended by Escape, the bar at the top of the screen (X4's TopLevelMenu, its tabs) was
gone until the player had got up and sat down again. MEASURED in that game's log: the click on Live Stream closed the map
and opened the bar at step 6,003, the stream call ran at 6,007, and our seat code found no menu open at 6,395. READ: X4's
stream call (0x9fb870) and the cinematic camera key's (0x9fb6e0) raise the UI event autoclose before they signal the
scripts, every open menu then closes without a word and nothing opens after it. In X4's click that comes before the map
closes and the bar opens; here the call runs at its applied step, behind them. INFERRED: so it takes the bar too. Nobody
has seen it with a reading before, during and after a stream yet: the action test `streambar` is for that, its red twin
`--cure off`.

Cure (Lua alone: `scene_watch` in tools/dev/native_gate_ui_replay_core.lua, switch `native_gate_scene_bar`, on by default, a
PC's own): 15 steps after the last scene of the own player has left the screen the seat code's question is asked. No menu
open and the player at the controls in flight: TopLevelMenu opens; docked: DockedMenu. Row `UI_REPLAY_SEAT ... at=scene`.

- Whose scene: X4's IsFullscreenCutsceneActive (+0xb0, every client's) and this row's `live=ALL/OWNED/ANOTHER'S`.
- Who raises autoclose (the UI controller's slot 5, 0xb3f430), READ: the two calls above, a player's death (0x7046e0), and
  0x5c3d20 and 0xfa2e0, no scene's either. A mission's scene (PlayCutsceneAction 0x10d25e0, the manager's pass 0x10f1a50, the
  presentation 0x10ea140) does not: it hides HUD layers and leaves the menus open, so it takes no bar; the question then
  finds the bar and does nothing.
- The camera key closes the bar that is open when it is pressed, in X4 alone as well (READ): that order is X4's own.
- Docked, X4 opens the dock menu by itself when a key ends the scene (cinematic_camera_deactivated, menu_docked.lua). When
  the scripts end it (no target left) that event does not come; then this opens it, and what the menu says of itself to
  the scripts stays on this PC, for nobody clicked.
- While the own player talks nothing opens; it is asked 15 steps after the talk's end (row `at=scene_wait why=talk`, once). READ:
  X4's menu helper marks a menu that opens during a talk as one of the talk (helper.lua, conversationMenu), the map's
  opening closes the bar, and the close of such a menu is CancelConversation, which goes to every PC. So a bar opened in
  the middle of a call would have let the next click on the map end that call; one that was open before the call does
  not. Another player's talk holds nothing back. Shown on a model of X4's menus (SceneWatchTests), in no game.
