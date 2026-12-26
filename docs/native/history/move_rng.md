# Move RNG and the body clock: history

What was found, and why the code is the way it is. The module:
`src/native/engine/determinism/random/move_rng.h` and its parts in `determinism/random/move_rng/` (before the move
`lockstep_move_rng.h`). Newest last.

## 16-17 Nov: the frame word at a station

With two clients at a station (the draw watch in frame mode), from the tick the first player arrived the frame's RNG
word parted by one to four steps on many ticks (146 of 500), and came together again at the next frame's seed. The
draws one client made and the other did not, by drawer:

- BodyClass's weighted pick of a body's next animation (`0x374f50`, inline PCG, store `0x374fcc`) from BodyClass::Move
  `0x382015` <- NPC::Move `0x6bc420` (the call returning to `0x6bc609`): 58 on one client, 53 on the other, on different
  ticks;
- a draw of NPC::Move itself (Random at `0x14ddcf0` from `0x6bc6dc`): 22 / 23;
- SignalLeak::Move `0x651310` (`0x14ddcf0` from `0x651372`): 24 on one client only.

When a body's animation ends is each client's own (the starts fall on different ticks from the arrival on), and a
signal leak draws by what this client shows. A draw more or less moves every later draw of the frame along the word:
in the runs a mass-traffic ship made in such a frame got a pilot with another character macro on one client, in
others shield values differed.

The Move of U::NPC (vtable `0x2b38a48`) and of U::SignalLeak (`0x2af7fa8`), vfunc 674, runs with the thread's word
keyed from (tick, the object's portable ID, the class; an object without one: its ordinal among such objects of its
class in the tick), and the caller's word is put back afterwards, also when an exception unwinds. Their draws never
reach the frame word; two clients whose bodies do the same thing at the same tick still draw the same values. Data
only (two vtable entries, compare-and-swap), admitted frames on the simulation thread; other threads, boot frames and
loading pass through. Pins: the first 0x40 bytes of both functions and both entries. No stop reason: an entry someone
else changed is left as it is at the restore. Status MOVE_RNG: installed, per class calls, drew and draws, objects
without a portable ID, calls off the simulation thread, step counts beyond the bound, exceptions. Rows
(native_gate_move_rng_rows) followed for the investigation: MOVE_RNG_ROW per Move that drew, with the tick, the class,
the object's portable ID (0: none) and its parent's, and the number of draws.

What it does not do: make the bodies' animations end at the same tick on every client. What follows from an
animation's end (the people's scripts hear it: cue instances, their runtime IDs) could still differ; the body clock
(below) came for that.

A third kind without an entry of its own: a Player's Move (`players/player_timer.h` holds that entry and calls
`mrng_player`). A player's body picks its animations as an NPC's does (BodyClass::Move from Player::Move `0x71342d`), and
what the animation system answers it depends on this client's camera most of all: its own player's body is the one
the camera sits in (a docked player's body started a motion every 25 ticks, two ticks later on the other client).

## 17 Nov: the body clock

Rows of what BodyClass::Move is told about a body's running animation: it asks the character animation system (the
static object `0x31bf8d0`, vtable XGfx::SCharacterBaseClass `0x2c90ac8`) whether the animation is still active
(vfunc 26, `0x129ff00`), for its remaining time (vfunc 27, `0x129fff0`: the control's float `+0x54`) and its elapsed time
(vfunc 28, `0x12a0060`: `+0x44`), ends the animation by those (`0x380dd0`: not active, or remaining below the sequence's
lead, or elapsed above its limit), then posts CharacterAnimationFinishedEvent (`0x37b3f0`) and picks the next. With
both clients keyed alike, a person's elapsed and remaining time stood still for three or four ticks on one client and
then caught up, while the other client's moved every tick: X4 steps a body's animation less often when this client's
camera has little of it. The end fell on different ticks, the finished event with it, and the people's scripts ran
ticks to seconds apart.

The clock: when an NPC's Move starts an animation (the play, told by `presentation/render/character_play.h` right after X4's play
returned),
the gate notes for (that NPC, the motion) the thread's game time and the animation's whole remaining time as X4 answers
it at that moment (the control is new: the answer is the same on every client). From then on, inside that NPC's Move,
the three answers come from the simulation's time alone: elapsed = now - start, remaining = whole - elapsed (not below
0), active = elapsed < whole, whatever X4's own control says; it lags on a client that steps it rarely, and it can also
be gone early (an animation's control was gone before its end on the client whose player had just docked). From the
tick after the one in which the animation was over by this clock the note is spent, and X4 answers again. Without a
noted play (a queued play, another entry than vfunc 17, a body outside an NPC's or a player's Move) X4's answers pass
through. The clock reads the thread's game time (TLS `+0x300`, 0x18 below the RNG word at `+0x318`). Status
`clock=installed/plays/noted/answers`.

## 27 Nov: a play outside its body's Move

A station person's motion started from outside the person's NPC Move (the Move had asked about the motion before it in
the same tick), so it was not noted, its end came from X4's own control a tick apart on the two clients, and the
runtime IDs of what followed with it. The character a Move asks about names the body: asks inside an NPC's or a
player's Move record (character, that body's portable ID); a play elsewhere on the simulation thread in an admitted
frame, in the simulation's own scope, was noted for that body as if its Move had played it. A character asked about by
two bodies is left out (ambiguous). Rows carry the answers' bits. Status `clock=.../outside`.

## 3 Dec: animations without a noted play

In a crew-hire test a group of station people built at one tick started a motion with no play through vfunc 17, so the
clock had no note and X4's own control answered: one client stepped it every fourth tick while the other stepped it
every tick, so one person's animation ended three ticks apart and the people's scripts parted until the hire. X4's step
is exact where it happens. native_gate_body_clock_observe: the first ask in a body's Move about a motion without a
note takes a note from X4's answers (start = now - elapsed, whole = elapsed + remaining), and every later ask whose
elapsed X4 has moved forward sets start = now - elapsed again; a client that first saw a stale value is exact from its
next step on. An observed note spent by this clock answers 'over' until a play notes the motion. A joiner gets observed
notes with the session's start and refines none (its X4 played every animation anew at its load). Status
`clock=.../observed/refined`.

## 3-6 Dec: bodies without a portable ID

Station people built at one tick ran their first Move before their portable IDs were assigned in that tick: the
Move's word was keyed by its ordinal, and its body's first play was not noted, because the clock keyed its notes by the
portable ID only. That animation then ended by X4's own control, a tick apart, every later pick fell on other ticks,
and a meeting of two walking people came a tick apart. Such a body's Move now keys the clock by its runtime ID (a tag |
the ID; runtime IDs are the same on every client), so its first play is noted; in its later Moves, with a portable ID,
a note held under the runtime key is moved to the portable ID (`bclk_find`). Status
`clock=.../runtime=<plays noted under a runtime key>/<notes moved>`.

## 7 Dec: a play waits for its body

In the playtest's first split a station person's motion was started by a play outside the person's Move on both
clients. One client gave it to the person by the character, the other did not: the character key is this process's
asset index, and an index X4 had given another person's character before was 'ambiguous' on one client only. X4's own
control then answered on that client and its elapsed was still below the length one tick after the other client's clock
had ended it; the person's next path step and its shared runtime IDs came a tick apart. Such a play no longer goes by
the character map: it waits with the simulation's time of the play and X4's whole length at that moment, and the first
ask about that character and motion inside a body's Move (on every client the same Move: the simulation's order) takes
it as that body's play. A play waits at most 30 steps. Not in the join package: a joiner that loads between such a play
and its ask answers that animation by its own observation (one step's window). Status
`clock=.../outside=<waited>/<ambiguous>`, `pending=<taken>/<expired>`. The character map's lookup (`bclk_play_npc`) is
no longer asked by the play note and is kept for its tests.

## 8 Dec

The module became an umbrella and five parts (move, body_clock, plays, answers, status), text only. The parts are
contiguous cuts of the old file, so the keyed Move's rows sit in move.h and the clock's rows text in status.h.

## 25 Dec: a clip of the load by its whole length

The load rule (`native_gate_body_clock_load`) gives every clip that already ran at the load the same start on every
PC and took its length as X4's elapsed + remaining. In 5 of about 30 Resyncs with station people near, the digest of
those lengths was not the same on two PCs, with the same people, clips and starts; one person's next clip then came 14
steps apart (31 and 45), in other games one step or more.

X4 plays a clip of the load through vfunc 17 in a boot frame, on the process's own word, and starts it at a random
place. Its remaining time is set to the whole length at the play and is only brought up to date when the character is
stepped: a PC whose picture stepped the body before the first ask of the simulation then answered the length less its
own random place, one that had not answered the whole length. The rule now asks X4 for the length itself: slot 31 of
the character class (class, motion), found through the class's table and called only when its bytes are the known ones
(without the asset manager's place and the call's). Otherwise X4's sum stands as before. Status
`length=<known>/<clips of the load that took it> moved_before=<of them, those a picture of this PC had moved>`: the
last number is each PC's own.
