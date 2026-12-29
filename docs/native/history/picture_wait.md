# Picture wait: a step never waits for the desktop

`presentation/render/picture_wait.h`, `x4/graphics/pictures.h`, `presentation/render/lua/picture_wait_lua.h`.

Every step of the lockstep is one frame of X4. At the frame's end X4 asks the graphics driver for the next image of its
window and waits for it without end. A window has three to five images; a desktop that shows a window to nobody may keep them
and give them back once a second.

## The report of 25 December

A game of 45 minutes, the host on Windows, player 2 on Linux (Proton, full screen, no vertical sync).

- MEASURED: 165 waits for player 2 in nine stretches of 2 to 52 s, every one 1,000 to 1,014 ms, 160 of them exactly four steps
  apart, then all is well at once. In 524 other logs of the reports there is no second game like it.
- MEASURED: X4 had the keyboard the whole time by Wine's word, so the window was not left as `window_left.md` means it.
- READING: nothing but the picture waits a second at a time in X4's frame; four images are four steps.
- NOT KNOWN: what the desktop did (a sleeping or locked screen, another workspace, an overview). The log had no word about
  pictures; the row PICTURE_WAIT is there now.

## The cure

The gate stands between X4 and the two calls of the driver (asking for an image, showing it), by the two places of X4's own
table; no code of X4's is changed.

- Asking waits 200 ms at most. X4 has a branch of its own for an answer that is neither an image nor an error: the frame ends
  without a picture, nothing is built anew, nothing is reported.
- Without an image in that time the images are held: from then on X4 asks and does not wait. A step costs what it costs, the few
  pictures the desktop allows are shown. 16 images within a second, or a second in which every frame that asked got its
  image: they flow again, X4 waits as before.
- A desktop that holds back the showing: a blocked call cannot be left. After three slow ones, each within 5 s of the last, no
  picture is asked for for 1 s, then one try; slow again: 2, 4, 8 s. One slow show is nothing.
- Nothing of this is read by the simulation: X4 draws the same frames, and what a frame shows or not changes no world.

## The report of 26 December: the images built anew

The same on 0.29.4 with the cure above switched on: 88 waits of one second, 79 of 80 distances four steps. Player 2 on Linux
(GNOME on Wayland, Proton). PICTURE_WAIT of that PC had a longest ask of 0.2 s and a longest show of 0.008 s, so the second lay
elsewhere.

- MEASURED: two of the four hang notes have X4's main thread inside vkDestroySwapchainKHR (called at 0x10126fc), the other two
  stand just behind it.
- READING: a picture answered "suboptimal" or "out of date" makes X4 build all images of its window anew in the next frame, and it
  gives the old ones up inside that frame. A new set of images takes four pictures before the desktop holds it back: four steps.
- INFERENCE: through Xwayland a window nobody sees gets one picture a second, and the old images wait for theirs.
- NOT KNOWN: which of the two answers it was. The row counts both now.
- The report of 25 December has the same distances (160 of 165 were four steps), so it was most likely this as well.

The cure: images that are "suboptimal" still show, by Vulkan's own word. X4 hears of them only after two seconds in a row in which
every frame that asked got its image. While nobody sees the window that never happens, and the wait for images is the one above.
Images that no longer fit within 10 s of such a building anew: it does not help on that desktop (a scaled screen, say), and X4
hears of it no more until it has built its images for a reason of its own or the window was hidden in between. "Out of date" images cannot show, so X4 hears that
at once; when giving the old ones up took longer than the limit, no picture is asked for for 1, 2, 4, 8 s.
The row: `unfits`, `kept` (answers X4 did not hear), `told`, `vains`, `out_of_date`, `rebuilds`, `slow_rebuilds`, `longest_rebuild_us`.

Not covered: X4's frame generation (FSR 3) and Streamline (DLSS) show pictures by calls of their own. A driver that hands an
image out before the desktop has given it back makes X4 wait for the picture card instead (READING, no report of it).
On a desktop that says "out of date" the one second comes back at each try, every 8 s at most.
The native Linux gate has no twin yet and says PICTURE_WAIT_ABSENT.

## Tests

`native_gate_picture_desk = {kind, ms, from, to}` is a desktop that holds pictures back on any PC: kind 1 gives four images
every `ms`, kind 2 makes each show take `ms`. With `native_gate_picture_limit = false` the game is the report's (4 steps a
second), with the default it runs on.

`test_picture_wait` (synthetic): that desktop on a clock of its own, screens of 24 and 60 Hz that must never be held, slow
shows, images that no longer fit (hidden, seen again, never fitting, out of date), X4's table taken, taken again after X4
filled it anew, given back. `test_picture_native_image`: X4's own bytes round
the three calls, each place changed once.
