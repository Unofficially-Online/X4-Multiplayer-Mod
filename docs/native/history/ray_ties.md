# Ray ties: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/determinism/physics/ray_ties.rs`
(X4MP_RAY_TIES). Newest last.

## 30 Dec: two things equally near on a ray

Ten test games of one scene parted, now one PC firing more, now the other. World, motion and script draws were alike;
only whether a gun went on firing was not. A gun looks from its muzzle to its target about once a second and fires only
while that look says clear. A log of 11,204 looks on each PC showed the first unlike one a step before the parting: the
same gun, the same nearness to the last bit, and one PC met the target station while the other met its twin, a second
station the scene had built in the very same place. The same scene with each station built once stayed in step.

X4's ray cast hands every hit to a collector (XCastRayCollectorClosestHit, `0xb54d0`, entry `0x2a2b340`) which keeps a new
hit only when it is really nearer. Of two equal ones the first is kept, and the order they come in is that of the physics
engine's tree of bodies, which follows from the order in which each PC made its bodies.

Two things in one place are rare outside a test: in 12,027 looks of guns in a busy game no two different things lay
equally near. But a ray that begins inside a body meets it at nearness 0, so a muzzle
that stands in two bodies at once (a miner's nose in its rock and in a hull) has the same tie. That is a reading of X4's
code; no game has shown it yet.

## Who asks

All 24 callers of the nearest-hit cast `0xbc4d0` go through that one collector: a gun's two looks (`0x817b09`, `0x817bde`),
bullets (`0xd4fc61`), missiles (`0x606b8b`), bombs (`0x846da7` and two more), explosions and hits on hulls (`0x523f58`,
`0x525cf9`), small ships in flight (`0x7d703c`, `0x7d71c8`), people walking (`0x571803`, `0x5737f8`, `0x573902`, `0x75babf`),
rooms (`0x7754b3`), zones and mines (`0x84031b`, `0x840e37`, `0x6e6a87`, `0x6e6f30`), scripts that ask for a line of
sight, a surface or a place to stand (`0xbcbbcb`, `0xbdf0ac`, `0xbea68d`, `0xb85272` by way of `0x75b8c0`), the player's
pick and click (`0x718231`, `0x7190bf`), region effects (`0xd71a9d`), the galaxy's own (`0x5c4756`). So the order stands in the
collector's entry and holds for all of them.

A bullet that goes through things asks for ALL hits (`0xbc750`, its only caller is `0xd4f766`). X4 files them in a tree by
nearness, equal ones in the order they came. There the list is put in order when the cast is over.

The look that only wants to know whether anything is in the way (`0xbb800`, `0xbc9b0`) answers yes or no and has no tie.
The nearest hit of a thrown SHAPE (`0xb56d0`, used by a person's feet, `0x840e60`) has the same rule and is left as it is:
nothing has shown a parting there, and its hits differ in more than the thing.

## The order

The gun's target first, then what hangs below the target, then by portable number, runtime number (the gate keeps those
alike), and the side that was met. X4's rule behind the first look (`0x7e6cb0`) calls the way clear for the target and
everything below it, so with the target first an equal hit never blocks a gun. Behind the second look X4 compares the thing
met with the target itself, without the rule: that is why the target has to be known inside the collector, not only
behind it. Both calls have the target in rsi, and X4 passes 0 as the sixth word; a stub near X4's code puts rsi there and
jumps to our function, which hands X4 its 0 again. So every thread knows its own gun's target, only while that gun looks.

Bullets do not know what they were fired at. They hit the one with the smaller number, on every PC the same.

## What the row says

PATH_PARALLEL: `rt_armed`, `rt_on`, `rt_looks` and `rt_met` (the sum of what all guns' looks met) are alike on every PC.
`rt_ties` is each PC's own: equal hits, of them ours is not X4's first, the target decided, nothing decided, only the
runtime numbers decided (neither thing has a portable key: with a friend who joined fast such a number may be another one
on each PC); `rt_who` the same equal hits by who looked: guns, all others, the lists of bullets that go through things. A
tie behind a nearer hit is counted only when it comes first, so these differ between PCs that are in step.

A nearness that is no number equals nothing, not even itself. The list's walk therefore takes the first node of each round
unasked: asked, it would stand on such a node for good.
