# Start hands: history

Why every PC sets what player 1's hands hold at the first steps of a start. The modules:
`src/native/engine/players/input/start_hands.h` and `src/native/engine/x4/input/controller_made.h`. Newest last.

## 24 Dec 2026: another throttle on each PC

A game of 0.28.17.1 parted at step 4. MEASURED from both logs: only player 1's own ship was apart. Heading, place and the
players' inputs were equal, and the ship flew off faster on player 2's PC. The two speeds stood in one fixed ratio (0.23
at step 120 and at step 800), so the two PCs held two throttles. The host had a stick set up, player 2 had none. The guard
around X4's write at a change of input device (`ctl_setpoint.h`) ran during the load and changed nothing.

READING of X4. The load makes the player's controller (`0xd83de0`): the bank of controls goes to its defaults (`0xd84c20`,
`0xd85100`) and the throttle comes from the save. After that the devices are read. While flight control is on, an axis
event of the throttle writes the lever's place into the setpoint (`0xd87f70`, axis 4), and a stick tells its place the
first time X4 asks. Our pass takes the controls in step 1, but behind the input and behind the controller's update
(`0xd95180`) of that step. The flight flag itself goes out with the input of step 2.

So any start, Continue or resync could part when a player had a stick or a lever that did not stand where the save has the
throttle, and it did not matter which player: X4 writes player 1's bank on every PC. A resync mostly held, because the
host's save then has the place at which the host's lever stands.

That this made that very game is a reading too: no log of it holds the throttle.

## How it works

`shands_made` runs around the constructor and notes the throttle it took from the save. `shands_frame` runs behind the
device-switch call, the first thing `GameClient::Move` does. X4's input is through by then, and the controller's update
comes later in the same call. Until the step in which the pass takes the controls, it puts what devices write back to X4's
defaults and the setpoint to the noted throttle. The smoothed throttle is only reset before step 1, because the steps work
it out.

It needs no message. A late joiner is left alone: its hands come from the host with the join package (JOIN_HANDS).

A player who holds a stick through a start flies straight until the stick moves, as before: X4 clears the axes itself when
flight control goes out, and an axis is told again when it moves.

The row START_HANDS stands in the log at step 1 and at the end of the start: `loaded` is the save's throttle, `seen` what
stood there at step 1, `differed` and `later` the bytes that had changed before and after it, `rest` a hash of what is
left alone. `loaded`, `flight` and `rest` must be equal on every PC. `made=0` at step 1: the load made no controller, as
at a start on foot, and nothing is written. The note is taken while the gate counts step 0. A log of a round begun in an
X4 that had run for hours shows the gate's start before the load there too, so a resync takes it as well.

The arming in front of each load forgets the note. A resync pressed within the first steps would else leave it in every X4
that goes on, and after a load on foot those would set the old round's throttle, a freshly started X4 not.

The test `X4MP_TEST_START_AXIS=<slot>:<thousandths>` lets X4's own handler hear in step 1 on one PC that the lever stands
there. With `native_gate_ctl_setpoint=observe` that game must part.

The native Linux gate has no part of this yet.
