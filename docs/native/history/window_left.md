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

Test: `test_minimize_native_image` on X4's own bytes: each checked place changed once (refused,
nothing written), what is changed and what is not, a foreign byte (kept, the end refuses), everything as before at the end.
