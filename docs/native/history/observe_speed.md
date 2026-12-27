# A craft that looks at another one from behind: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/determinism/navigation/observe_speed`.
Newest last.

## 26 Dec: a police craft flew two ways from one place

A players' game of two parted at step 6,165. Of all moving things one was unlike, a small craft of the station's traffic
police, and up to 6,164 it was the same to the last bit. In 6,165 its speed changed on both PCs, by 4.8 m/s on the
first and by 9.1 m/s on the second and in another direction (measured, the players' own logs). Its script had run once in
6,164, with the same draws on both: it had ended its flight to its target and begun to look at it (the move "observe").
36 m ahead of it stood a parked ship, at 0 m/s on both PCs. The second PC's push points to a place behind that ship as
seen along the ship's own nose, so against the speed of its last flight; the first PC's does not (worked out, not seen
in a row: no row held the published speed).

## What X4 does (9.00, read in the code)

- `U::Path::ObserveBehaviour`, function 19 (0xed6db0), runs in the pathing pass. Its goal is the target's place minus D
  times the direction of the target's speed; D is twice the craft's own distance (+0x330) and the target's size, 25 m at
  least. A speed of exactly 0 has no direction: then it takes the craft's own (+0xe0).
- It asks for the speed at 0xed6efb by 0x3dee20 with its fifth argument 1, up to no parent: the object's own speed out
  of the published copy (+0xe0, two banks of 0x80 bytes, the data at +0x28, the speed there at +0x50).
- That copy gets a new speed only when a request asks for it (0x10). Far from a player nobody asks all the time; a ship
  that parks loses its controller, and two last builds are asked for. Which of them brought the 0 was found to be unlike
  between two PCs before (`X4MP_SECTOR_SPEEDS`, the guns' aims).
- `U::Path::ChaseBehaviour`, its sister, reads a place at 0xed6a3c; path_transforms has routed that one for long.

## The rule

The simulation answers: a ship with an agent has the speed that the agent wrote into the pathing bank last step (as
NavigationController's own answer reads it), any other object is asked by X4's live question 0x3dc690 at the pass's
time. A parked ship has 0, and the craft stays behind it along its own nose on every PC. A speed that nobody can tell is
0 too.

In the fields of `PATH_PARALLEL` `os_asked`, `os_stand`, `os_untold` and `os_sum` are the same on every PC. `os_left` and
`os_unlike` are the PC's own: how often the published speed was a left-over (one of the two answers is 0, the other is
not) or only another number (mostly a step older). `os_last` names the last left-overs: step, craft, target, the published
speed and the simulation's in cm/s. With X4MP_OBSERVE_SPEED=1 X4's own answer stands and the same is counted.

Not looked at: the other questions with a published speed (0x3dee20 has 21 callers; `Ship::Move` 0x7cc9e4 and the highway
ship's controller 0xda16ca belong to the simulation).
