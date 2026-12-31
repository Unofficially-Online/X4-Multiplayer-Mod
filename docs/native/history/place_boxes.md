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

## 30 Dec: the same look, another box (rows 186 and 198 of the sharing work)

Two games of three players had one ship stand 37 and 23 mm off on the PC that had owned the sector, from the step in which
the ship rose from level 6 to 7. The way it was off lies along the direction that `wake_spot` draws from the step and the ship
(0.5 and 0.03 degrees beside it), and its height is alike to the bit: every client looked, in the same direction, and one was
pushed another length. The order in which the ships of the zone woke was the same. So what is in the way was unlike. X4 adds
a station's box up from its parts anew when one comes, goes or breaks, at the sector's owner alone; no game has shown yet that
this is it. The boxes go along with the turn that closes a sector now (`session/own_snap/boxes_of.h`), and the line `w` of a
test's log has the boxes of every such look (`perf/sector_owner/boxes.rs`).

## 30 Dec, later: a list is cut from its first look (rows 186 and 198: the cause)

A third game of three players had the fault again, with no station's box unlike (`sown_bx_unlike` 0 on all three clients). Its line `w`
showed 56 boxes in the way of a ship that woke, the same ones on all clients, and 18 of them with other last digits on one client:
pieces of highways. So "none of that moves, so a joiner's list has the same boxes" (26 Dec, above) was wrong. What X4 does (read in
the code, 0x5f7ef0, called at 0x786ff4 for a sector's list and at 0x836d79 for a zone's):

- It walks a highway in steps of 5 km and asks the bounds it was given whether the point lies in them. The bounds are, for a sector,
  50 km to each side of the place of that first look; for a zone, the zone's own bounds at that moment.
- The stretch from one step before the first point that lies in them to the first that does not is cut anew: into as many equal parts as
  whole steps go into it, each end worked out from the stretch's beginning and length in 32-bit numbers.

So the first look decides the boxes for as long as the game runs. Worked out for highways of 60 to 230 km: a stretch that begins some
pieces further on has up to 60 % of its ends 3 to 27 mm off; and where rounding costs a whole part, all of them, by hundreds of
metres. The two games' ships stood 23 and 37 mm off.

`2` hands X4 bounds that hold everything, so each highway is cut from its beginning to its end. A list is longer by the pieces X4 would
have left out (`pb_left_out` counts the points of them); the solver leaves a box alone that the point is not in. What a sector's list
could never have before, a highway further than 50 km from its first look, is in it now.

X4 closes a stretch that goes to a highway's end only at a point past the end. The points of a highway of a whole number of 5 km can
stop at the end itself (worked out in 32 bit: 20 of the 59 lengths up to 295 km): it got no box at all. That is X4's own fault, and with
whole highways it would come each time. Such a one is cut a second time with bounds that end at its last point (`pb_again`; `pb_none`:
none all the same, 0 wanted).

Not covered: a list that X4 makes while a save loads, before the module's calls are in. All who load one save make the same one; a client
that joins a running game has made its own.

## 30 Dec, evening: a highway's boxes hang on its frame (row 198, still there with whole highways)

boxes198-0571 (three players, `2`) parted in step 4,552 by one ship, 3.1 mm on x and z. MEASURED in the lines `w`:
every look in a zone of the map was alike; nine looks in zones X4 had made for ships were not, always on player 1's PC
alone; the zone of 4,536 was made while the sector was his. There most boxes of the highways had other last digits,
some had not. In those of 2,258, 4,870 and 4,904 each lane of a highway stood off as a whole, 670 to 780 m along its way, the two lanes
to opposite sides, with the same lengths and distances. The zone itself stood alike on all: in 4,477 and 4,517 the
sums of all places in that sector (`pose=` in SECTOR_OWNER_SUMS) were the same on the three.

READ in X4's code (0x5f7ef0): each end of a piece is asked of the highway (table place 676), which gives it as seen
from its FRAME: a point of the way that X4 lays next to the player this PC shows (`+0x560`, `+0x570`;
region_camera.md, 29 Oct). Then 0x3dde10 adds where the highway stands by the place X4 PUBLISHED last, and that one
has the frame of then. So

- another frame gives other last digits. Worked out for one highway: up to 7.8 mm, in 42 of 59 points;
- a frame that has gone on since the last publishing shifts all boxes of that highway by the way it went. 700 m in a
  step of 50 ms is 14 km/s, what a ship does on a highway. That a player rode there then is an INFERENCE.

A zone X4 makes for a ship in an owned sector has its first look at the owner, in another step than on the others, who
are told of the zone later. INFERENCE: the zones of the map have had theirs before, with all frames alike.

`3` cuts from a stand-in of the highway (`sector_owner::road_to_cut`): its frame lies at the beginning of the way, and
it has no published place, so X4 works its place out at once. Nothing of the highway itself is touched. `pb_stood_in`
counts them, `pb_elsewhere` those whose middle X4 would have had elsewhere, `pb_elsewhere_um` by how much. NOT PLAYED.
