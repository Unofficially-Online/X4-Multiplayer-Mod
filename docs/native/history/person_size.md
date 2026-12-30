# A person's size in a script: history

What was found, and why the code is the way it is. The module:
`src/native/rust/engine/determinism/scripts/person_size.rs`. Newest last.

## 30 Dec: a ship with its player aboard sets off another way on each PC

Four games of one group of players on 0.29.5 parted the same way (steps 27,404, 29,139, 2,028 and 720). Each time it was player
2's own small ship alone, he was aboard on foot, and the ship had just set off by itself. Its place, its turn and its speed were
the same on both PCs; the direction it aimed in was not, by 3 to 16 millionths of a radian (measured, the logs of both PCs).

The group plays with the mod Sector Explorer. Its script had run on that ship's own pilot 16, 74, 1 and 1 steps before, on both
PCs alike and with the same random draws (measured, the rings of both PCs). It asks X4 for a safe place beside the next gate and
gives half of `this.size` as the room it needs. `this` is the pilot, not the ship.

X4 reads a thing's size from its box (`0xcedeb0`, a call through the thing's table, `+0x14b0`). A ship's or a station's box
belongs to its kind and is the same everywhere. A person's box is that of the body X4 has loaded for the picture (`0x6bd660`
for people, `0x714230` for a player's own figure: `[person+0x5a0]+0x1c0`), and an empty one while there is no body. The body
is there only near a player and its box moves with the figure, so each PC gives another number, or one PC gives none.

The guns' aim had met the same box on 26 Dec (`pilot_aim.md`, "a person is no target of guns").

## What a script is told now

The empty box, on every PC, whether a body is there or not. It is what X4 itself answers for every pilot nobody is near, so
a mod gets the answer it gets for all its other ships. X4's own scripts ask for the size of ships, stations and gates and of no
person, as far as a search through them shows.

Only the seven places inside `0xcedeb0` that ask for a box are answered so: two distances between boxes, `size`, `safesize`,
`width`, `height`, `length`. The entry of the two tables is ours, and it looks at where the call comes from; pictures, guns
and walking people keep X4's box.

`X4MP_PERSON_SIZE=0` gives X4's own answer and only counts: the game without the cure. `PATH_PARALLEL` shows `ps_armed`,
`ps_on`, `ps_asks` (alike on every PC) and what is a PC's own: `ps_bodies`, how often it had a body there, and `ps_last`, the
step and the radius of the last one.
