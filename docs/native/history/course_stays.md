# A player's way to a ship is good as long as that ship is in its sector: history

What was found, and why the code is the way it is. The module:
`src/native/rust/engine/determinism/navigation/course_stays`.
Newest last.

## 30 Dec: the autopilot of a very large ship switches itself off

In test games a player's battleship on autopilot after a ship 160 km away stopped in the middle of the way, and the
autopilot was off.

What X4 does (9.00, read in the code):

- 0xeaa410 lays a way to a ship and keeps with its last point where that ship was then, a place in its sector (+0x68
  of the point, a U::NavPoint with the sector's ID at +0x10).
- 0xe8d850 looks at all points of a way in each full update of the pilot. A target that is gone ends the way. So does
  one that is in another cluster than its kept place, or more than 50 km from it (0xeab2c0, 2.5e9 square metres), when
  the pilot is more than 50 km from it too: a TargetInvalidEvent for the script, and 0xe89f10 takes all points away.
  The distance is measured in the frame of the kept place, so the point is turned with the target.
- The script of the autopilot looks for a safe place beside its target. For a very large ship that is up to 100 km
  beside it, in the target's own frame. It switches the autopilot off when it hears twice within a second that the
  target is no good.

A place 60 km beside a ship swings further than 50 km when the ship only turns (that the turning was it in these
flights is an inference; the distances are X4's own).

Measured, the same save, one battleship and one target, the place more than 50 km beside it, the target always in its
sector:

| who | flights | ways thrown away | autopilot off |
| --- | --- | --- | --- |
| X4 alone | 8 | 23, in 7 of the flights | 0 |
| 0.29.6.2, two players | 6 | 29, in all 6 | 2 |

So the rule is X4's. In a session two such refusals come closer together, and that is what the script counts; why they
do is not known. With a place less than 30 km beside the target nobody's way was thrown away.

## The rule

The way ends at the target, not at the place it had: a target that goes on in its sector is still reached. So for a
ship with a player at the controls X4 is not asked about that distance while the target is in the sector the way was
laid to: for the time of X4's look the kept place is taken from the point. X4 asks nothing about a point without one
but whether its target is there. Everything else stays X4's: a target that is gone, or in another sector.

Only players' ships: a pilot of X4's gets a new way from its script at once, and nobody sees a difference. A player's
ship is the same on every client (a player's controller holds it, any player's), and so is all that the answer goes
by.

In the fields of `PATH_PARALLEL` `cs_seen` (looks at such ways), `cs_far` (those with the target more than 50 km from
where the way was laid), `cs_lost` (ways X4 threw away in them), `cs_moved`, `cs_open` and `cs_sum` are the same on
every PC; `cs_last` names the last ones of `cs_lost`. With X4MP_COURSE_STAYS=1 X4 looks as it does, and `cs_lost`
counts the fault itself; with 2 `cs_lost` is 0, or X4 had another reason.

Not covered: the 50 km from the place are asked once more when the target has changed its sector, as X4 does it.
