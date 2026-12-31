# MD media: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/menus/md_media.h`. Newest last.

## What X4 does with a target-monitor cutscene (X4 9.00, read from the image)

`play_cutscene targetmonitor="true"` (the face of "Incoming call", a mission's camera on a ship):
Cutscenes::PlayCutsceneAction 0x10d25e0, its target-monitor branch (0x10d2aac), only makes a Notification (0x688
bytes, constructor 0x156980 called at 0x10d2adb: +8 its ID, +0x10 priority 10, +0x1c a timeout in seconds, +0x78 a
cutscene descriptor, +0x80 an interaction), tells the UI its ID and answers MD the handle 2:<ID>. The descriptor (0xb0
bytes): +0 the key, +0x20 and +0x60 the parameters, +0xa0 the running cutscene's ID, +0xa4 the notification's.

The UI's monitor script queues the notification and, when its monitor is free, calls StartCutscene(descriptor, its
render target): Lua 0xb12e20 ends the manager's current notification cutscene (manager +0xa8, reason 3) and starts
this one through 0x10f1310 with the handle. The manager's next update posts U::CutsceneStartedEvent, and the stock
dialogue library (md/lib_dialog.xml Cutscene_Started) waits for exactly that event before the first line is spoken.

The picture ends when the notification goes: stop_cutscene on the handle removes it (0x157860) and the Notification's
destructor 0x156c50 stops the descriptor's cutscene (0x10f1630). The UI removes it too, on its own: at the
notification's timeout, when its monitor changes mode and asks for everything again, when the picture stops.

So when a mission's dialogue starts, and whether it starts, was each client's UI. Every client's UI had to do the same
thing in the same frame, which is why every client showed every player's call (playtest reports of 12 and 14 Nov), and
a client whose monitor was busy or switched off would have started the dialogue later than the others.

## The picture becomes the simulation's (mid Nov)

- Start: the action's notification (noted at the constructor's call, read after the action) starts its cutscene at
  once, on every client, as the UI's StartCutscene would: the manager's current notification cutscene ends with reason
  3, the new one starts with the handle and the monitor's render target, and its ID goes into the descriptor. Nothing
  asks a UI.
- Owner: the slot whose own cue's frame makes it (mission_owners' `mpp_show_slot`) owns it; made in nobody's frame it
  is everybody's, as before.
- UI: four Lua functions of the UI answer here first (their entries jump to `mdv_lua_*` in core/gate.c; the first
  instructions run from trampolines on the slots' near page). The monitor script has its own Lua environment: globals
  wrapped by the probe never reached it (found in the first run, 15 Nov). GetNotificationPriority answers nothing for
  another player's notification ("removed already" to the script), so that client's monitor never learns of it;
  StartCutscene answers the running cutscene's ID for a descriptor of ours and starts nothing; StopCutscene and
  ReleaseNotification do nothing for ours. The owner's monitor shows the picture and its caption and plays its sound;
  the others keep their target display. Every other caller and every other notification: X4's own function.
- End: the script's stop_cutscene, as before. A timeout is counted here in game time from the start and removes the
  notification on every client at one tick (gate.md_media_frame, in the probe's frame). The ID the UI says it displays
  (notification manager +0x50, what AbortCurrentNotification removes) is cleared there when it is one of ours.
- All or nothing: the start without the UI's four answers would be started over by every UI, so the install backs out
  everything when one part fails.

## Notifications with a question (19 Nov)

A notification with an interaction (a fleet ship that asks its player for orders, aiscripts/player.interaction.xml:
found an abandoned ship, attacked, halted by the police) is started the same way. Left to each client's UI its picture
began and ended at ticks of the client's own, the script waits for both events, and two clients parted 160 ticks after
a frigate of the player's saw an abandoned ship (tools/dev/action_tests.py claim --ask).

The answer itself is the UI's RaisePlayerInteractionEvent(interaction ID) (0xb0d970 -> 0x157950(notification manager,
&error, ID): the descriptor by its ID (0x151d10, a handle table of its own), a U::PlayerInteractionEvent with the
descriptor's two parameters posted to the player entity). Slot 1's is captured by the conversation family
(ui_missions UIMIS_C_ANSWER) as the notification's sequence number here (`mdv_interaction_seq`): started
notifications are counted in the simulation's order, the same on every client, while an interaction ID is each
client's own (the UI makes descriptors for whatever its player targets). Every client raises the event at the apply
tick (`mdv_answer`). Slots 2+ stay refused: the conversation that follows the answer is slot 1's, as every
conversation is.

## A conversation's picture (21 Nov)

Conv::ConversationManager::Move 0x1177d60 makes the face of the person spoken to as a Notification of its own
(constructor 0x156980 at 0x117800a, descriptor +0x78, no timeout) and posts it with the add the action uses (0x156f30,
called at 0x11781d3 with the notification in RCX); it takes it away itself at the conversation's end (0x157860 at
0x1177f22). Left to every client's UI, the person one player talked to showed on every player's monitor, with its
lines, and stayed there after the conversation (player 2 at a faction representative, the face on player 1's monitor).
The add's call is now ours: after X4's add the picture starts here as an action's does, owned by the conversation's
owner (conversation_owner), without one by the frame's slot. Move is pinned; on another build the conversation's
picture stays the UI's (conv=0 in the status).

## One picture per monitor, and +0xa8 is simulation input (26 Nov)

X4 keeps one notification cutscene at a time (the UI's StartCutscene ends the manager's current one, +0xa8, with
reason 3). With a monitor per player that is one per monitor, so a call of player 2 no longer ends a call of player 1
that runs at the same time. It did until 26 Nov, on every client: two players on the Terran cadet story, each with the
same mentor's call, and the first player's monitor showed its caption over noise, its picture ended by the other
player's call. Now a call ends the pictures that share a monitor with it (its own player's and everybody's; their
lines go on, on their owners' clients), not another player's.

What differs per client is the render target only: a picture shown here renders to the target monitor's render target
(ui/core/lua/monitors.lua config.smallRenderTarget); one hidden here (another player's) renders to a texture whose
name lacks the GFX system's "-rendertarget" suffix, which it never renders (monitors.lua: a target not named like
that is not rendered at all), so two players' calls at once never draw into one monitor. That needs the gate's ready
events (cutscene_ready armed): X4's own wait for a rendered target would differ per client.

The manager's +0xa8 is simulation input: X4's request to speak (0x561a10: its walk over the set at [+0xa8]+0x100, the
cutscene's referenced components) skips the comm delay (state 2: the line starts after the settings' +0x60f8 seconds)
for a speaker that is in the notification cutscene +0xa8 points at, the caller whose call is on the line. Until 26 Nov
the per-monitor start made +0xa8 each client's own picture: client 2 put player 1's line into the comm delay (its
speech start 22 ticks after client 1's) and the session split 75 ticks later; the cadet's satellite check split the
same way. So +0xa8 is the newest picture on every client, and when it ends while an older picture of ours still runs
(another player's call), the newest running one takes its place, at one tick everywhere (`mdv_connected`): its speaker
stays on the line, as each player's call is in a game of its own (status connected=<refills>).

## Players 2+ answer a question (later)

With conversation owners (native_gate_conversation_slots, on in every session) any player answers a notification's
question: the capture of players/missions/ui_missions.h takes the answer of any slot, and the replay core's apply takes
the conversation for that slot first, as a start does, so the conversation the ship's script starts next is that
player's. A conversation already running refuses it, the same on every client. Without conversation owners only slot
1 answers.

## The number with dynamic sector loading (24 Dec)

A script near one player alone starts notifications the other PCs do not have, so the count of starts differs (one more
on player 2's PC from step 7,700 of p1gate-3-01), and an answer would hit another question or none. With `satt_mode` 2
an answer names its question by `questions_name.rs`: the start's time, scope and caller. Two alike in one step are told
apart by their order. The table, the order of pictures and `seq` itself stay as they are.

## Two calls with one key (24 Dec)

A game of three parted while a call of player 3 was on the line and a ship of player 1 called. X4's start looks for a
running cutscene with the same key first (0x10f1500, the key at the cutscene's `+0x480`) and refuses: "Cutscene
'ShowCharacter' is already playing!", in all three logs. Nearly every call has that key. Since 26 Nov another player's
picture no longer ended for the new one, so the start failed (failed=1) and the call was left to each PC's own monitor.
The two PCs whose monitor was free started it one step later, and X4's StartCutscene ended player 3's picture there;
player 3's own PC was busy with it and did not. The lines were spoken 20 steps apart. The shared numbers of the
person the scene's camera makes (0x10d5f90) were only the first thing to differ.

- X4 has one monitor, so for it a second call of a key is a mistake. Here is one per player. A cutscene is a copy of the
  key's template with its own shots and strings (READING of its constructor 0x10e71b0), so two of a key share nothing. The
  start now goes past the check: the running ones' keys are empty while X4 looks, and whole again right after. Both calls
  run, each on its own player's monitor, on every PC. A player's next call still ends that player's own.
- The first form ended the older call everywhere. It cost that player the face, and with sector loading on a call that
  only one PC has would have ended a shared one on that PC alone.
- A picture that is no call of ours can hold the key on one PC alone. X4's personnel page would be one, but the menus of
  a session start no scene (the row UI_PREVIEWS_OFF). The start goes past such a picture too and counts it apart.
  Should the menus' pictures come back: that page's scene also makes a person (the event createCharacter, 0x94b4f0) with
  a number of the shared list, on that PC alone. It needs a number of the PC's own list first.
- A start X4 still refuses (a key it does not know) keeps its place in the table without a cutscene: the UI's
  StartCutscene answers nothing for it, so no monitor starts it later. It has no picture on any PC.
- X4 finds a cutscene by its key in two more places: the start menu's intro and the MD action that registers an object
  with a running cutscene (0x10d3c00), which takes the first of the key.

Status `same_key=<starts beside a call of ours with that key>` (the same on every PC) and `menu_key=<beside one that is
not ours>`.

## A Resync's save ends the calls (26 Dec)

A player's Resync was refused for 152 s and given up (0.29.4, from his report): X4 saves nothing while a cutscene is
listed (reason 9), and calls had followed each other. The save after a desync now ends them itself
(`calls_end`, `gate.md_media_frame(1)`, the probe's `M.end_scenes`): from the third refused try on, three steps before the
next one, every call goes as at its own timeout. X4's scripts know that case (READING of md/npc_usecases.xml, which every
story's call runs through: OnMonitorCutsceneStopped): the line is spoken on, the story gets its signal at the end, and the
next line opens a new picture. So the calls are ended before every try, not once. A picture that has not started yet stays
for the next try: older dialogue code (md/lib_dialog.xml) speaks its first line at the event of the start, and without it
that story stands for ten minutes. The full-screen scenes: md_fullscreen.md. Row `SAVE_ENDS_SCENES how= ended= tries=`.

A call that asks its player something is another case: X4's script takes the end of its picture for no answer
(aiscripts/player.interaction.xml: result 'abort'), and the choice is gone. Such a call stays until its own timeout (10 to
20 s nearly everywhere) and is ended only with `gate.md_media_frame(3)`, from the sixtieth refused try on.

## Every call in the log (30 Dec)

A player reported video calls of another player's ship on his screen. The counters say how many calls came by which way,
not which ship called. Now MD_MEDIA's `calls=` holds every call since the row before (`calls_write`; `-` none, `+n` lost
after twelve): `step:player/reason/ship/company/order/script`.

- player: who sees it, 0 everybody.
- reason: `own` their mission or script, `talk` their conversation, `order` the ship's last order was theirs, `company`
  its company is theirs alone, `scope`, `world` a story (player 1), `pilot` a pilot with no order (player 1), `all`.
- ship: the number every PC knows the ship or station by (hex; `r` before it: this PC's own number; `-` no ship known).
- company: the players whose company owns it, a digit each; 0 nobody's of them.
- order: whose the last order was; `^` behind it: given to what the ship is docked at.
- script: the script's or cue's name as FNV-1a, 32 bits. No name of a person or a ship is written.

## Not covered

The owner's monitor that takes the notification up after its ready event (it shows the caption over noise), a joiner
during a call (the join package does not carry notifications), the answer of slots 2+ without conversation owners.
A mission's full-screen cutscene is md_fullscreen's (its owner is noted in the action here).

## A call of a script that runs on one PC alone (27 Dec, 0.30.0 line, sharing)

READING: with shared sectors the script of a ship that calls its player (player.interaction) runs on the owner's PC alone, so
the picture was made there alone. A player whose ship asked in another player's sector saw no question, and on the owner's PC
the picture ended a mission's call to the same player that every PC had. The owner tells the call now
(`perf/sector_owner/questions.rs`): its own notification is made at once, for the script needs the number, and waits
(`questions_told.rs`: no monitor hears of it); the other PCs make theirs in the record's step, and in that step the picture
starts on all of them. Its number for the answer is made of the call's name in the place of the caller's. The end of the call
is told as well, and the answer is heard on every PC at once (`perf/sector_owner/clicks.rs`). The voice is still the owner's
PC's alone. No game has shown it yet.
