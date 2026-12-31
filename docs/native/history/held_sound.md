# A world that stands is quiet

`presentation/ui/held_sound.h`, `x4/sound.h`, `presentation/ui/lua/held_sound_lua.h`.

Since 0.29.6 everybody loads together when a friend joins: the game is saved, every X4 loads that save, and all stand until the
last PC is ready. A Resync goes the same road. On 30 December a player told that the sounds are annoying during such a join.

## What X4 does

X4 stops its effect sounds in three places, each with the same call: its own pause, the pause a menu asks for, and its own
save. Menu sounds and music go on there. Our wait is none of the three: X4 believes it is running and only gets no next step,
so engines, stations, alarms and voices went on for as long as the slowest PC needed.

X4 has one more quiet of its own: when its window is not the active one and the player wants it so, it keeps the listener's
volume and sets it to 0, and gives it back on the return.

## What it does now

A thread of its own looks every 30 ms whether a step has come. After 0.7 s without one the volume of the listener (OpenAL's,
the one X4 sets for a left window) goes to 0 within 0.3 s; from the first step on it comes back to X4's own value within 0.8 s.
At the start of a session the world stands as well, until the first step.
The first steps behind a load come late, some after 1 to 2.5 s: for ten seconds after the way back has begun only three seconds
without a step count as a stand. Before that (sound338-0298hs-g7, 30 December) the sound went up and down four times there.

- It is one volume for everything, the music too.
- The player's volumes in X4's settings are other numbers and never written. If X4 ends in the middle, nothing of it is left.
- X4's own mute keeps its meaning. A window left while the world stands would make X4 keep our 0 as its own value: the kept
  number is put right at the next look (`kept`), and the listener stays X4's until the window is back.
- For a second behind the way back the value is looked after, then the listener is X4's alone again.
- The end of a session (a Resync too) gives X4's value back at once: X4's loading screen sounds as always. The next copy of the
  library takes it down again while the loaded world stands.
- A pause of 0.7 s in a game that runs badly is quiet too. That is wanted: a loop that sounds on over a still picture is what
  was told.
- Nothing of it enters the world; no step knows of it. It does nothing alone (a session of one player).

Row HELD_SOUND in X4's log, at every change: `percent` of X4's volume, `held` how many times quiet, `back` how many times full
again, `given` 1 when the session's end gave X4's value back, `muted` X4's own mute, `strange` looks without a volume to be had, the steps, the longest stand.

Switch: `native_gate_held_sound`, on in every session.

Tests: `test_held_sound` (the rule on a made listener), `test_held_sound_native_image` (X4's own bytes: each pinned place changed
once is refused; armed, quiet by its own thread, given back).
