# Field scan: history

What was found, and why the code is the way it is. Module: `src/native/engine/determinism/attention/field_scan.h`
(before the move `lockstep_field_scan.h`), a part of region_camera (its sites and pins live there). Newest last.

## 2026-12-04: why fills were slow

X4 fills a cell with a field's objects in `0xee7290` (loop `0xee9190..0xee9e0f`). For each of N candidates it takes
one step of the loop's random chain, three random floats from the candidate's own copy of that state, a position in
the cell, then calls `0x768f40(region, &position)` at `0xee92ff`: "how dense is the region there". That function asks
the region's boundaries "contains?" first (`0x96e910`): a cylinder a capsule test (`0x971440`), a sphere its distance
(`0x970bd0`), a spline tube (`0x972880`) the box around the whole spline (`0x970170`, the shape at the tube's
`+0x128`) and, inside that box, its group of capsules (`0x96e800`, the object at the tube's `+0x70`: one capsule per
piece of the spline, each asked with `0x971440`). A candidate outside every boundary gets density 0, and the loop
goes on to the next one; nothing else happens for it.

For a candidate inside a tube's box but outside the tube, X4 has asked every capsule by then: about 1.5 microseconds
a candidate. Measured: 4.65 million candidates of 1,309 tube fills in the 7 s that a player's arrival at big fields
took, with three clients far apart. The gate's join waits for that pass, so every player stood still for those
seconds.

## 2026-12-04: the skip

A stub at the call `0xee92ff` (it moves rsp into r8, so it sees the loop's frame, and r13 into r9: the field) lets
X4 answer for its candidate. When X4's answer sends the loop on (|density| < 0.0001, X4's own `comiss` at
`0xee9320`; a NaN goes on too), the stub runs the chain ahead itself: for each next candidate the three draws and a
test against the boundaries' capsules, in the gate's own arithmetic. Only "certainly outside every boundary X4 would
accept in" counts: margins far above X4's float error. A tube's capsules are all a tube can contain, since its box
only narrows them. It stops at the first candidate that is not certainly outside, and writes the loop's counter and
chain state as X4's loop would hold them before that candidate. X4 then runs that candidate with its own code.
So every answer X4 acts on is X4's own; the candidates skipped are ones X4 would have answered 0 for. Objects, order
and random state are untouched: a client with the skip and one without stay bit-identical, which makes it a
client's own choice.

The chain is X4's PCG-style generator: state * 0x5851f42d4c957f2d + 0x14057b7ef767814f, rotated right by 30.
The frame of `0xee7290` at the call (rbp = rsp + 0x100; the function's entry rsp = rsp + 0x978): the candidate's
own state `+0x50`, its index `+0x58`, the number of candidates `+0x90`, the cell's centre `+0x110`, the chain's copy
`+0x178`, the chain state `+0x1a0`, half extents `+0x240` (z), `+0x370` (x), `+0x380` (y), the offset and rows of x,
y, z `+0x300` (0x10 each), and the arrival byte `+0x9b0` (the generation's seventh argument: candidates near a point
left out before the density is asked). Draw 1 moves along z, draw 2 along y, draw 3 along x (`0xee91cd..0xee921d`).

What the skip relies on, and how it is guarded:
- the loop's frame and code: SHA-256 pins of the loop, the functions it calls for a rejected candidate and the
  boundary tests (region_camera's pins, group field_scan; both X4 builds through the build table);
- a boundary's class by the functions in its vtable slots (slot 6 "contains", slot 1 of its shape); another class (a
  box, an unknown one) or a tube among the excluding boundaries means no skip for that fill;
- a field's class by its two functions the loop calls per candidate: its offset (slot 20; the object fields', the
  fog's and the cloud's own, each `lea rax, [rcx + its place]; ret`, or the shared zero) and "near the arrival"
  (slot 27);
- at run time, at every candidate X4 evaluates: the frame (the candidate's own state three steps from the chain
  state, the chain's copy, the field of this region), X4's chain state and index against the gate's own run of the
  chain from the candidate it last saw or handed back, and X4's answer for any candidate a scan went over;
- a fill's first 16 candidates after its first rejected one (the anchor) are never skipped: for each, the position
  the gate derives against X4's, and the gate's verdict against X4's answer.
Any difference switches the skip off for the session (fault=, failures= in the FIELD_SCAN row, which the session's
watch reports). 'check' skips nothing and compares every candidate X4 evaluates. A fill with the arrival's exclusion
has gaps in the indices X4 evaluates: there the chain is compared over the gap, the index only for order.

The test is conservative only, so it may use any arithmetic: nothing of it reaches the simulation. X4's float error
on a position of this size is below 2e-6 of it (ten operations of 6e-8 each on three terms); the gate's position
hangs on X4's for the anchor, so twice that; a tube's own space is one more such step. The capsule test's rsqrt and
rcp (or their exact recipes) add below 1e-3 of the radius.

## 2026-12-04: the field comes from r13

The field is the loop's r13, which X4 has just read the region and offset through at `0xee92d7`. No frame slot
still holds it: X4 reuses `[rbp-0x20]` for other values after loading r13 from it.

## 2026-12-04: spline tubes, marked in a grid

Up to six capsules: every candidate against each, after per-draw intervals. More (a tube has one per piece of its
spline): a grid of 64 x 64 x 64 cells over the three draws, marked once per fill by the capsules that may reach a
cell; a candidate in an unmarked cell is certainly outside. The tube's capsules are the group at its `+0x70`, behind
the box at `+0x128` (the gate reads the group alone: outside every capsule is outside the tube, whatever the box).
The group's space: rows at `+0x50`, offset at `+0x40`.

## 2026-12-05: fog and cloud fields; big fills marked row by row

Fog and cloud fields have their own offset functions and are accepted. A fill of 4,096 candidates or more, or one
whose boxes cover everything, is marked row by row (exact up to a row's width), with its work held to a share of
what X4 spends on the fill. A grid marked all over leaves nothing to tell apart: no skip for that fill.

## 2026-12-05: odd functions as 9.00 RVAs

The status row's odd= functions (the first function of each kind that made a fill's class unknown) are printed as
9.00 RVAs through `X4R`, so rows from both X4 builds compare.

## 2026-12-28: a shape's flat ends (the 41 seconds at Saturn)

X4's capsule is a cylinder: `0x971440` refuses a point whose foot on the axis lies before a or past b, whatever its
distance. The grid's rows had always used that; the test for a few shapes had not: it took the capsule around the
segment. For a field that is wide and flat that capsule holds everything. The ring of Saturn (the terran sectors'
`saturn_field`) is a cylinder of 195,000 km radius and 2 km thickness that lies 27 degrees aslant, so X4 cannot cut its
cells down to it; its second fog field (`size` 16000, cells of 512 km) gives 6.71 million candidates a cell, 27 cells
178 million, and 99.88 % of them are outside. X4 asked for every one of them: players stood for 25 to 42 seconds at the
start and again on arrival (four logs of two sessions: calls 178,184,441, rejected 177,969,271, skipped 0).

A candidate's (x - a) . d is a sum over its three draws, so for one shape two draws and two compares tell most of them
apart, without a square root; the third draw is made only for what is left. The ends' margin is not the capsule's (3e-5
of all sizes, the radius among them: 15 km here) but 2e-6 of the places alone: every rounding X4 makes on the way (nine
for a position, twice for the anchor, five for the region's space, four for the foot on the axis, 6e-8 each) comes to
1.3e-6 at most; players' logs show 1.4e-8. The chain itself cannot be cut short: it turns its state by 30 bits at
each step, so every candidate costs its step. The row's `flat=` counts such fills. `X4MP_FIELD_ENDS=0` (each PC's own; the results are the same) turns the ends off.
