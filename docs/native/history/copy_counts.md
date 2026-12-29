# What X4's published copy answers a ship's movement: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/determinism/navigation/copy_counts.rs`.
Newest last.

## 26 Dec: four calls nobody holds

After a players' game had parted in a craft that took a parked ship's speed from the published copy (observe_speed.md),
all calls were looked through that read a place and a speed there (0x3df3f0) and belong to a ship's movement. Most of
them go through path_transforms, body_pose and nav_octree. Four did not (read in the code, no game seen in which one of
them gave two answers):

- 0xea587d, `NavigationController::SetVelocity`: the ship's speed under its zone, to take it off the one it is told;
- 0xea51dd, the controller's constructor: its first place and speed;
- 0xea8eab, the controller gets another object: where that one is;
- 0xe94cc2, the setter of the object a ship follows, on the one way with its fourth argument 1 (0xe95ab8, the orders'
  end): the followed one has gone to another sector, onto a highway or out of the world. X4 takes its place from the copy
  because the live one is elsewhere by then, so X4's live twin would be the wrong cure there.

Before a cure is written the calls are counted: X4 answers, and every answer goes into a sum with its step and its
object. `cc_speed`, `cc_other` and `cc_let_go` in `PATH_PARALLEL` are `asked:sum:step/object/word:..`. Two PCs
whose sums are the same never got two answers. An unlike sum with the same count of questions is the fault this looks for;
the first row with it gives the step to within a row's distance. The fourth float of every vector is left out of the sum:
padding, another one on each PC (dock.md, registry_raw.md).

What to know when reading them:

- a late joiner starts at 0: the sums compare only from a common start;
- the last answers may stand in another order on two PCs, only the sum counts;
- `cc_speed` is asked by a player's own flight control too (0xd98e50): with an unlike sum look at the players' ships first.

0xea51dd is not counted: the census compares the constructor 0xea4e90 whole with X4's bytes (world_nav_pins), and a call
of ours in it would make every census refuse. It stays an open reading.

## 26 Dec: the third call has an owner

0xe94cc2 is `left_leader`'s now (left_leader.md): the simulation answers there, and X4's own answers go into `ll_x4sum`,
beside `ll_asked`. `cc_let_go` is gone from the row; two PCs with the same `ll_asked` and another `ll_x4sum` say what an
unlike `cc_let_go` said.

## 26 Dec: the radar's places

In three fights of players' games all attackers of a large ship turned off on one PC and not on the other, 10 to 43
steps after the ship was shot, each in the step of its own radar look (measured). What a pilot can see is his unit's list,
and the radar's scan makes it from places in the published copy (0x10cb052 in 0x10caef0 asks 0x3dde10). No table of
ours names that call.

What can make that copy another one on one PC (READING, X4 9.00):

- a map's and a radar picture's requests: refused since 30 Nov and sent as input (map_specs, map_fresh). In the
  players' logs of those games every one of them was refused, on both PCs;
- a thing that one PC alone makes for its picture: its connect asks for itself and what hangs on it (flags 0x19), its
  leaving asks its old parent for the list of children only (2) or nothing that is read (4). Neither gives a ship's place;
- the connect of a ship, the end of its flight controller, the requests of zones and sectors near a player: the
  simulation's, the same on every PC;
- which of the two last builds of such a request brought the last word: found unlike before for speeds
  (`X4MP_SECTOR_SPEEDS`).

So by reading the copy of a dead ship is old, but as old on every PC. `cc_radar` and `cc_wreck` measure it: `asked:sum` of
all places the radar got and of those of dead ships, without the step (the scan runs beside other passes). Same count and
another sum: the radar was told another place on one PC. `cc_radar_sums` and `cc_radar_keyed` name the thing: sixteen sums
each, by the last hex digit of the thing's key, of the answers' words and of the words times the key. In the one unlike cell the
difference of the second is that of the first times the key (all modulo 2^64). `cc_radar_mm` has the sums of the three
coordinates in mm: how far the two places are apart, or 0/0/0 = only another turn. `cc_wreck_off` is a PC's furthest wreck: cm between the copy
and the simulation's place, `:step/object`. Large and the same on both PCs: old, and no parting.
