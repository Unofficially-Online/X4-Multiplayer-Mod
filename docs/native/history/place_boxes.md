# A free place and the places looked for before it: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/determinism/flight/place_boxes`.
Newest last.

## 6 Nov: two places a hair apart behind a late join

A script's ship stood two units in the last place apart on a client that had joined later (step 1,049, measured). The
boxes of the look were the same, their order was not. A module of that time sorted them at the solver's entry. Its code
went away with a clean-up on 15 Dec; only its switch (`native_gate_safe_pos_order`) was left, and does nothing. It
compared every byte the solver loads. That was wrong: see the numbers below.

## 26 Dec: what X4 does (9.00, read in the code)

- Sector::GetSafePos 0x786d10 keeps two lists in the sector (+0x3d0; +0x3d8 with the regions), Zone::GetSafePos 0x835b80
  two in the zone (+0x3a0, +0x3a8). They are made at the first look and never thrown away. In them: a box for every 5 km
  of an ordinary highway, and the regions. None of that moves, so a joiner's list has the same boxes.
- The solver 0x14e4320 takes the first box that is in the way, makes it one with all it meets, and swaps each one it took
  to the end of the list it was given.
- The look in a sector gives it the kept list itself. The look in a zone copies the kept list first, and adds the ships
  of the zone in the order of the zone's children and the places promised to others.
- Its three callers: 0x7870ae, 0x837179, and 0x7875c6 with a list of its own (a sector's highways).
- Two boxes that lie across each other give one box, and which of the two came first decides its axes: another place.

So the kept list has the history of a client in it. A late join and a sector that one client worked out alone give two
clients two histories.

## The numbers that are compared

X4 copies the half size, the middle and the place of a ship's box with sixteen bytes each, and the fourth number of
each is whatever stood there before: unlike on two clients (measured on 6 Nov). The solver loads them, but sets the
one of the place to 1 and lets the other two run along. Two ships of one model in one zone have the same half size,
middle and radius, so an order by all bytes would come down to such a left-over number, and would make the fault it is
to end. They are left out, and the place is compared first. The numbers are compared as numbers, not as bytes: two
places a hair apart stay neighbours.

The first box in the way is ours now, not the oldest: X4 finds another place than without us wherever two boxes lie
across each other, in every game, alike on every client.

## Why at the calls and not at the entry

The solver's entry has another owner: the switch for games between Windows and Linux (`fp_redirect`) and the step trace
hook it. They get our calls as they got X4's.

`pb_last` in the row PATH_PARALLEL names the last look in a step: step, boxes, where it began, what it found. The same
beginning and another find on two clients is this fault. No game has shown the fault or the cure since 6 Nov.
