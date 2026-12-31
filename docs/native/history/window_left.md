# A window that is left: minimized, or full screen without the focus

`presentation/render/minimize.h`, `x4/graphics/minimize.h`.

X4's main loop starts no frame while its suspend flag stands, and without a frame there is no step: in a multiplayer game
everybody waits for that player. X4 sets the flag when its window is minimized, when a window in full screen loses the
focus, while a window is moved or sized by its frame, and for the moment of Alt+Enter.

## Full screen and Alt+Tab (24 Dec)

Measured in players' reports of 21 to 24 December: standstills with X4's main thread in its blocking wait for a message,
in about 35 rounds, up to 40 times in one, the longest in play 142 s. Every one of those players had full screen on; with
borderless windows there was not one.

The cure for a minimized window (WM_SIZE) was there and did not help: a full-screen window that loses the focus gets
WM_ACTIVATEAPP first, and that branch sets the flag itself, before it minimizes the window. X4 clears it only when the
player comes back.

Now the one value that branch writes into the flag is 0. X4 still does everything else there: it gives the mouse back,
restores the desktop's screen mode, minimizes the window, and on the way back sets its own screen mode and shows the
window again. Both cures are installed together or not at all, and both are undone at the end.

- We found no use of Vulkan's exclusive full screen in X4: its full screen is a screen mode and a window without a frame (READING). So a
  full-screen window that is minimized is, for the picture, the minimized window that already worked.
- The half speed of a window without the focus is off by our start line (-nocputhrottle).
- Not cured: a window that is dragged or sized by its frame. Windows itself holds the main thread then, not only the flag.
- Alt+Enter sets the flag and clears it in the same message; nothing to do.

## Left before the cure is there (31 Dec)

X4 loads our library only when the session reaches it: in one game X4's page was ready 9 s after the start, the session
came at 107.8 s and the cure went in at 110.4 s (MEASURED, first93-0585r-b, player 1). Until then X4 is as it is alone, and a
window that is minimized in that time leaves the flag standing. MEASURED (pair1b, 0.29.7, X4 under Proton): minimized in the
second the library was armed, X4 wrote no row for ten minutes; shown again, it went on within the second, and the others were
far ahead.

So the flags that stand are cleared when the two places are changed. X4 has no other frame to wait for then: this runs inside
one. `left_at_start` in the row PICTURE_WAIT counts it.

And the two places change as soon as the library is loaded (`gate.left_window_early`, row LEFT_WINDOW_EARLY), not only when it is
armed. Between the two X4 waits for the others' common second: 2.6 s in the game above, 23.6 s in pair1b (MEASURED). NOT
covered here: a window left before the session is there, for then no frame runs and the library is never loaded; that is the
launcher's part.

The launcher's part, `src/lockstep/launcher/awake.py` (Windows): while X4 is on its way to its start menu, and from the start
of a session until the row NATIVE_GATE ARMED, it looks once a second and shows a minimized X4 again without activating it, at
the bottom of all windows. No message X4 has
for the flag alone would do: the one for the end of a drag (WM_EXITSIZEMOVE) clears it, but makes the picture as large as the
window, which is 0 by 0 when minimized (READING, 0x12ae5c0). Under Proton the launcher is outside of X4's Windows: open.

Test: `test_minimize_native_image` on X4's own bytes: each checked place changed once (refused,
nothing written), what is changed and what is not, a foreign byte (kept, the end refuses), everything as before at the end.
