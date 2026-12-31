# Scan long: history

What was found, and why the code is the way it is. The module: `src/native/engine/presentation/ui/scan_long.h`. Newest last.

## 11 Nov: why

The cadet story's chapter 2 waits for a long-range scan (event_player_changed_activity, then
event_long_range_scan_sent and _ping), and in a session nobody could make one. In the stock game the scan mode is an
activity (2; md/modes.xml sets it), and while it is on the secondary fire key charges the scan and its release sends
it: input state 0x19 in 0x71c640 calls 0x731a50(player) on the press (start time and a drawn duration into two
globals, 0x2f4b6c0 and 0x2f4b6ac; the player's +0x8a660 = 1) and 0x731bc0(player) on the release (the scan itself,
with the power in the player's +0x8a678). The power is computed every frame in the player's own update
(U::Player::vfunc674, 0x712f19): ((now - start) / duration)^2 up to the duration, 1 for 0.2 s more, then the charge is
lost (start = -1, power 0). In a session the fire states never reach X4's handler (the triggers ride the stock record
and pilot_fire fires from them), the mode's toggle and activity were refused for players 2..N, and a player 2..N has
no per-frame update at all.

The module does the three steps for every slot from what the session already agrees on, at the slot's replay of the
tick (slot 1 canonical, slot k inside its scope, every client alike):
- the mode: action 0x131 is replayed for slots 2..N too, and the travel adapter accepts activity 2 for them when X4's
  own test 0x731830 says the player can scan (pilot_stock, ui_replay);
- the charge: the record's secondary trigger goes down while the slot's activity is 2 and 0x731830 agrees. The start
  time is this tick's game time; the duration is a value between X4's two bounds ([0x6cf1538]+0x4d34 / +0x4d38)
  chosen by the tick and the slot, because X4 draws it from the thread's generator, which is not the same on two
  clients. Slot 1 writes X4's two globals and its own update computes the power; slot k's power is written here every
  tick by the same rule;
- the send: the trigger goes up: 0x731bc0 with the slot's player. Leaving the mode while charging loses the charge.

While a slot's mode is on, its secondary trigger launches no missiles (pilot_fire and pilot_bomb ask scl_mode_on).
Not done: the charge's sound (0x731730, a sound handle in the player). A hot join while a slot charges: the joiner
starts that slot uncharged (the state here is not in the join package).

## 17 Nov: first live run

Two clients, the mission matrix's long-range scan type: for player 1 and for player 2 the mode's key set the activity,
a 2.1 s hold of the secondary trigger charged to power 1.0, the release sent the scan, event_long_range_scan_sent came
on that player and its ship, the ping reached a ship 5 km ahead, and X4's own long-range scan library ended for that
player. Every row was equal on both clients.

## 7 Dec: what a player sees and what decides its pulse

In a two-player internet game at about 140 ms round trip, the charge indicator did not show when to release, so
player 2's scans came out weak and short-ranged: the gate's sends were mostly at power 0.29..0.81, some at 0.002 and
0.11, full rarely.

- The indicator: X4 draws the charge ring in the player's render (0x709120, from U::Player vfuncs 693/695) from the
  canonical player object: nothing unless its +0x8a660 (charging) is set, the "uncharged" look while the global start
  0x2f4b6c0 is -1, else the power +0x8a678. Client k's presentation scope (pilot_present) gives that object slot k's
  activity, target and controls, but not these three: client 2 drew slot 1's charge (none while player 1 did not
  scan), never its own. Now the scope presents slot k's charge (scl_present_enter / scl_present_leave): the flag, the
  start, and the power at the frame's game time by the rule below.
- The input delay: a press and a release reach the simulation pilot_delay ticks (D seconds of game time) after the
  frame the player saw. The charge's start is therefore its press's capture time (now - D at the apply), and the power
  a release decides is the power at the release's capture time (now - D - start): exactly the power that player's
  screen showed when it let go. Player 1 the same: X4's own per-frame update draws from the global start (now the
  capture time), and the release's power is computed here, not taken from X4's last frame.
- The full window: X4 keeps full power for 0.2 s (0x2cbe750) after the charge time, then loses the charge. Here that
  window is 0.2 s + D: a release seen at full lands inside it however the delay falls. For player 1, X4's update loses
  the charge after its own 0.2 s, so while the wider window lasts the global start is moved along to keep X4's reading
  at full.

## 7 Dec: the ring's clock

In a hand test at 200 ms the blue ring's effect stuttered. The ring was drawn from the game time, which moves once a
step (20-30 a second), so it stood still between steps and jumped at each. Every drawn frame now reads the ring at the
frame's display time: the game time of the step the frame's picture is of (the drawing thread's) plus the render's
display offset of that frame (render_display, the offset its world is drawn at; 0 outside a render window). Client
k's presentation scope reads it so for slot k; for slot 1 the render's slot 10 call gives the canonical player that
power for its length (scl_ring_enter / scl_ring_leave, client 1 only). Display only: what a release decides is computed
at the step as before.

The status' ring= counts the drawn frames of a charge between 0 and full whose power moved on, stood still or went
back since the frame before, and the same for the step clock alone after a '|' (the measurement of the stutter).

The display time uses the drawing thread's game time (the step whose picture the frame draws; a render-only frame's or
the midstep's thread time is still that step's). The last simulated step's time ran ahead of it in the midstep frame,
and the ring went back at the next frame: in one live run 146 of 362 frames.

## 28 Dec: the charge's sound

A player of 0.29.5.4: no build-up sound while the long-range scan charges, so nobody can tell by ear when to let go.
X4 starts it inside its own charge start (0x731a50: the ship's scanner 0x354020, its macro 0x8fa5c0 or the default one,
the scanner's defaults 0x7ae550, the sound at +0x140, the start 0x731730; the voice stands in the player's +0x8a640), and
ours stands in for that function. Now our charge start does the same (charge_sound.rs): the look-up on every client
alike, the sound for the player who charges, on that player's PC alone. X4's send ends the voice itself, its leaving of
the mode too; a charge cancelled in any other way ends it here (0x7317e0). As in X4, a charge held too long keeps its
sound until the button is let go. The sound starts with the step that applies the press, the input delay after it; a
release at the sound's end still counts as full (the window is 0.2 s and the delay). Its two random draws are on the
sound words (native_gate_sound_rng). When X4's five functions are not the ones read, the scan stays silent as before
(SCAN_LONG sound=-); else the row counts started / with a voice / ended / no sound known.

## 2026-12-29: what a scan finds is its player's

A player of 0.29.4 reported it with three logs: player 2 sent twelve scans, all at full power, and saw nothing of them on
the map; player 1 had not scanned and saw land he had not been to. READING of X4 9.00: the scan (0x731bc0) posts a
LongRangeScanPing event on every object in reach, due when the ping is there. What it meets (0x6d0f70, the same for all
objects) goes into the long-range memory of the universe's player (+0x4d9d0), who hears of it by PlayerDetectedObject. The
event is delivered in nobody's scope, so that player is player 1 on every PC. No two worlds parted by it. (It said here
that the map asks the memory of the player of its PC. It does not: see the next chapter.)

`scan_long/finds.rs` takes the scan's three posts and the one call that stores a find. A ping carries its sender in the
seven bytes of the event that X4 allocates and does not write (+0x19 to +0x1f). The find goes to that player, with X4's
own function and in his slot's scope, so his scripts hear of it as player 1's do: they take PlayerDetectedObject from the
universe's player alone (0xcb6630). Without the scope the find was in his memory and no script of his heard a word
(MEASURED, 29 Dec: 6 finds of player 2, none told, both PCs alike). The players of one company get it into their memory
as well, without that word: until now player 1 alone saw everybody's finds, and one company looks at one map. Scripts
that nobody owns are told of player 1's finds alone.

A save keeps none of these bytes. A ping that is under way in a save is player 1's on every PC: after a load nobody has a
mark of this world, and behind the save of a player who comes in later the others change theirs in the same step.

Left open (READING): X4 stores no find of a thing that its one player faction sees at that moment (0x6d0f70 asks the
object, slot 799, before it comes to our place). So where the players have companies of their own, player 2's scan does
not remember what player 1's company sees just then.

## 2026-12-29, later: the map shows the finds of the player who looks at it

Pictures of both windows, two players with companies of their own: behind player 2's scan (six finds, all in his memory)
nothing on his map; behind player 1's (four finds) four question marks on player 1's map, and the same four on player 2's.
READING of X4 9.00: the map's drawing (0xdc3a00, UniverseMapBehavior slot 144) asks 0x728f20 at 0xdc728e, its only call,
what the universe's player remembers there. The picture of a player from 2 on (pilot_present) leaves X4's one player
object where it is and lends it that player's ship, seat and settings. The memory is a part of the object and is not lent,
so every map drew player 1's. Before the finds were their player's, that memory held everybody's.

The call now goes to `asked`: the same question to the PC's own player's memory. It is asked in the drawing alone and only
read there; no step knows of it. In one company nothing looks different, for its players share their finds. SCAN_LONG
`map`: the questions that went to a player from 2 on (0 on player 1's PC) / the things in the last answer, each PC's own.

## 30 Dec: a scan is not heard in another sector

Players of 0.29.6.2 heard each other's scans in other sectors. Two games showed it, both ways round: the wave started on
both PCs in the same step, and the pings of the finds too. X4's wave is a sound without a place (`is3d="0"`), its pings do
not fall off within 60 km, and every PC runs every player's scan. `p2_sensory/scan_far.rs` now answers X4's question
whether a voice may play (`0x14f068a`) with no while the player of this PC is in another sector than the sound. A player
beside the one who scans hears it as before; the rings stay for everybody. `X4MP_SCAN_FAR=0`: as before. In LOCAL_AUDIO
`scan_far=<switch>/<answers that kept such a voice silent>`.
