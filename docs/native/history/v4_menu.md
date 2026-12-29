# Open menus and the map, their still parts left out: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/perf/v4_menu`.
Newest last.

## 24 Dec: what an open map costs

Measured with two players in a busy save, the map open at one of them at a time: 3.8 to 4.7 ms of each step while the
player stands still, on our build and on the stable one alike. All of it lies in X4's own UI part of the step.

## How X4 makes a menu (9.00, read in the code)

- All menus are one panel, `widget_fullscreen`. Its file holds a stock of 170 rows with 13 cells each, beside buttons,
  symbols and the rest. X4's Lua switches parts of the stock on and fills them.
- `Presentation::Update` 0x138f2c0 clears the panel's lists, hands on the events, and walks all elements that are on
  (0x1399c40). The walk gives every element its time, looks for its start and end, and switches it on or off.
- Then the animation sets the values that move, and the scene (0x13aa510) takes the changed elements over into its nodes
  (0x13ab690) and walks all nodes that are on (0xaf8760) for their place, their colour and the draw lists.
- An element that is on in the first walk costs that much in every step, whether anything about it changes or not.
- Of 353 slides in that file, 339 play once and then stand. X4's script for the menus never plays, stops or winds one.
- Every change is written down: a changed value or an element that comes on or goes off in the list of the changed ones,
  a new slide in a list of its own. The list of the elements that are on is read by X4's Lua only, for elements with a
  script.

## Why a sleeper misses nothing

- An element's time is worked out from the panel's clock and the component's own words. It is not added up, so a walk
  that comes later finds the same time.
- The component's own element hangs in the time of the one above, which may still run, and that one's slide may move it.
  So a sleeper's own element gets its time in every walk. If it is moved by that, X4 writes the change down and the
  component is awake again. It then stays awake for a few steps, so that what moves all the time never sleeps.
- X4 brings back a node that was off by working out its place anew, with all below it. A node we hid comes back the same way.
- If X4 makes the menus' panel anew, everybody in the old one is woken first, as long as X4 still has it.
- Each sleeper is still walked whole once in 64 updates of the panel. X4's own updates are counted for that, because the
  lockstep's step stands still while a game waits and the menus go on. A change nobody told us of is found there and counted
  (`v4m_untold=`). The value 1 of the switch looks for such changes in every step and leaves nothing out.

## 24 Dec 2026: the first game stopped at step 1

MEASURED on both PCs: X4's walk over the scene's nodes read a number that was no address. That walk takes two arguments,
the scene and the node it begins at, and our wrapper handed on the scene alone. The decompiled text of X4's call shows one
argument, because it leaves out a register at a call through a table. The machine code sets the second one just before
(`0x13aa592`). The registers of every other X4 function here were then read in the machine code of X4's own calls: they
are right. A signature is read there, never in the decompiled call.

## 24 Dec 2026, evening: the first real game, and nobody slept

MEASURED: three starts to step 1,850 with the map open for 1,100 steps of each, without a fault, but `v4m_left=0`: all
7,700 components stayed awake for their time. Our walk then costs a millisecond more than X4's and saves nothing.
READ in X4's slide code (0x139b3e0) and its file: 339 of the 353 slides carry two bits, play once and there and back. The
rule refused every component with the second one. X4's arithmetic (0x1399550) holds the time at the end of the last play
with that bit too: at the play's length after an odd number of plays, at 0 after an even one. The rule takes them now.
`v4m_plays=` tells the play bits of whoever stayed awake for its time. A test holds the rule against that arithmetic.
