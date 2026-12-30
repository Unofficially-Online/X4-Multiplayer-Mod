# Frame generation rests while the window is left

`presentation/render/framegen_left.h`, `x4/graphics/framegen.h`, `presentation/render/lua/framegen_left_lua.h`.

AMD's frame generation (FSR 3, a setting of X4's own) makes pictures between the ones X4 draws, when X4 hands one over.

## The reports of 24 to 29 December

Three games of two players on Linux ended with X4's exit code 3 inside the graphics driver, each time in the making of such
a picture: X4 handed a picture over, AMD's part registered its own small pictures for the shaders, and the second of the
three (its record of scene changes, not the frame and not an image of the window) was the last call. All three had frame
generation on and real full screen. In the two that carry the row FRONT_WINDOW the player had switched away from X4 five to
eight seconds before. 21 folders of Windows players with frame generation on had no such end; all of them played borderless.

## What was ours in it

X4 alone draws nothing while its window is minimized, or in full screen without the focus: its suspend flag stands. Since
December ours keeps that flag away (`window_left.md`), so that nobody waits for that player. X4 still gives the desktop its
screen mode back and minimizes the window, and then draws and hands pictures over as before, with frame generation between
them. Neither X4 nor AMD's part was ever run in that state before.

That this is the cause is an inference from the three reports and from the code. How the small picture goes bad is not
known; the reports carry nothing of the driver.

## What it does now

X4 tells AMD's part with every picture of the world whether it is on, and "on" is the opposite of a byte of X4's own that nothing in X4
writes. Right before X4's frame, on its main thread and before any picture is begun, the byte is made 1 when X4 itself counts
its window as left (minimized, or full screen and not the active one) and for sixty frames after the return, when X4 has made
its images anew; else 0. AMD's part then stops in its own way: the pictures X4 draws are shown, none is made between them.

- It is a level, looked at in every frame, not a message that could be missed: a window that is back, Alt+Enter, a window
  without a frame and a new session all come right by themselves (share-audit's reading of 29 December).
- A session that ends while the window is away leaves it at 1. A Resync is such an end: the same X4 goes on with a new copy of
  the library and draws on through the loading. The next copy finds the byte and brings it right. It lives in that X4 only,
  never in the player's settings.
- X4 tells AMD's part with a picture of the world only. Behind a loading screen that began before the loss it keeps what it
  was told last; `unheard` counts such frames.
- Nothing of it enters the world; the step does not know of it.

Row FRAMEGEN_LEFT in X4's log, once at the start and at every change: `generation` in use, `left`, `held`, how many times
left and `backs`, the byte set (`holds`) and given back (`gives`), how many frames
with it (`made`: with frame generation in use, `unheard`: AMD's part not told yet), the steps of the last leaving and
return, the picture's size.

After such an end the launcher starts the next multiplayer X4 with the setting off (`src/lockstep/launcher/framegen.py`,
`docs/LAUNCHER.md`).

Switch: `native_gate_framegen_left`, on in every session, both systems.

Tests: `test_framegen_left` (the rule on a made object), `test_framegen_native_image` (X4's own bytes: each pinned place
changed once is refused; what X4 counts as left; armed, set, undone).
