# A video call opens as X4 opens it (native_gate_call_open)

Row 335, 30 December 2026: "video calls have really bad artifacts", told by two players of 0.29.6.2.

Measured on a real card (RTX 4060 Ti, 2560 x 1440, DLAA and TAA), 30 to 40 pictures in a row of the call's window while it opens:
the noise went away after two seconds, the window then stayed empty for 0.4 to 1.6 s, and in most games the caller's head
floated over the empty seat for 0.2 to 0.6 s before the body came. The drawing helpers switched off changed nothing. X4 alone,
the same call and settings: the noise stands for at least 3 s, the next pictures show the whole person.

X4 (0x10d7a40, asked by the scene's camera in every frame) posts one CutsceneReadyEvent when the scene's render target has been
drawn once, and the shown object with its parts is loaded or the shot is older than 2 s. The missions' scripts and the screen
(ui/core/lua/monitors.lua, onCutsceneReady: from the slide "noise" to "small") hear the same event. Since 30 October
determinism/attention/cutscene_ready.h gives it to everybody at the same step, 2 s after the scene began, because the scripts
have to go on alike. So the screen heard it on a PC that had drawn nothing yet.

Now the scripts keep that step, and the screen's listener (AnarkCutsceneReadyEventInterface, vtable slot 211) gets the event
when X4's own test says yes on this PC. The two calls of 0x10d7a40 come to us; we run the same code behind its first check
("already told", which cutscene_ready.h made always yes), and at its yes it sets a byte of ours in place of posting. What the
test writes into the shot (+0x60) is put back before we return, so no step reads anything of it. X4 gives up waiting for the
loading after 2 s, and so do we; the picture itself has no time limit, in X4 as here.

The kits before 31 December waited longer for the loading (5 s, then 3), against the head without a body. Measured on a slow PC
with cold files, without pictures between the steps, as players play (callfirst, kits 0297e16 and 0298q10): the whole person
stood there at the first picture without the wait, and with 3 s the noise only lasted 1 s longer. The window is empty for 0.3 to
0.4 s in both, X4's own change of slides on a slow PC (X4 alone: up to 0.26 s). The head without a body was seen only in games
with pictures between the steps; X4 alone can show it too when a caller loads for more than 2 s.

The first build with it (kit 0298co, 30 December) did nothing in a game: `state=x4` on both PCs to the end. It was armed with
the left window, at the start, and cutscene_ready.h arms later, from the probe's Lua. Now gate.cutscene_ready() is followed by
gate.call_open(1), which arms it; the C test had set cr_armed by hand and so could not see the order.

Row: `CALL_OPEN state= opened= held= given= waiting= by_time= lost= strange= longest_ms=`. `held` counts events that came before
the picture, `given` those handed on later, `by_time` callers whose window opened behind X4's 2 s, `longest_ms` the longest wait.
