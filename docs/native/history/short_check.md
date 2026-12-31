# The step check once the players are apart: history

What is compared, and why. The place: `stages.step_report` and `ticklog.apart_part` in `tools/dev/native_gate_probe.lua`.

Every PC sends the relay a hash of its state each step; one difference ends the session as out of sync. With sector loading
off, or before the players are in different sectors for the first time, the hash holds everything. From the first split on,
for the rest of the session, each PC works out only its own player's surroundings in full. What one PC alone has is then no
fault, and the hash holds only what every PC has and was told.

## 24 Dec 2026: every field, read one by one

Three sessions in a row ended by a field of this kind: a reward (money, step 16,918), an offer accepted (the calls'
results, step 1,698) and somebody who spoke to player 1 for 76 steps (the conversation, step 14,836). So every field that
was left was read, not only the one that had just failed.

| Field | Who has it when the players are apart | In the check | Told by |
|---|---|---|---|
| `PUIREP_1` step, number and hash of the menu calls | every PC: the calls came over the wire | yes | the UI section of the input |
| `PUIREP_1` fourth number, what X4 answered to them (done or not) | each PC its own: a person, a crate or an offer one PC alone has is done there and `gone` on the others | no, from now on | nothing to tell: see below |
| `PUIREP_1` activity, soft target, autopilot, seat of each player | each PC its own (the soft target is a thing near the player) | no | the calls themselves |
| `UIMIS_1` number of offers | each PC its own: scripts make offers near a player | no | an offer is taken by its lasting name, asked for on every PC first (ui_missions.md) |
| `UIMIS_1` state of X4's one conversation | each PC its own: whoever speaks to a player stands near it | no, from now on | a talk by click asks every PC first (ui_missions.md, "The question first") |
| `UITRADE_1` balances | every PC, some steps apart | no | players_property.md |
| `UITRADE_1` a player's ship's own trade setting | every PC: set by a menu call | yes | the call |
| `ref=`, references refused here | 0 on every PC: with sector loading on an object is found by its identity or gone (`uirep_resolve`) | yes | - |
| `PIDENT_1` plan, setup results | every PC, made at the start | yes | - |
| `PIDENT_1` each player's ship: name, owner, `dead` | every PC has the ship, but each works out by itself whether it is shot | yes | ship_lost.md: the loss is told, every PC carries it out in one step |
| `INPUTS_1` which sections came, their sizes | every PC: the wire | yes | the input |
| its answers `stock`, `ui`, `hits` (staged, refused), `save`, `join` | every PC: made of the wire's bytes alone | yes | the input |
| its answer `ids` (`RIDS_1`, freed numbers come back) | every PC: decided on what all PCs sent, at fixed steps | yes | the input |
| its answer `mapview` (`MAPVIEW_1`, places found) | every PC: only sectors and highways, which exist from the load on | yes | the input |
| `octree`, `navmesh` | not sent with sector loading on, or without an answer in the check | - | - |
| `orders`, `ffi`, `hybrid` | tests only, not in a session | - | - |
| runtime ID word, ship motion, path meshes, world hash | each PC its own | no | - |

What an answer in a conversation does reaches every PC in one of three ways. The person is on every PC: the talk runs on
all of them, and so does what it does. The person is on one PC alone: only choices that change nothing go out
(`talks_verify.rs`: no hiring, money, orders, inventory or missions). Something a script does by itself near one player:
money and standing are told (`players_property`); a mission's progress, inventory and blueprints are not, and a resync
gives everybody the host's.

The calls' results had to leave for a second reason: since the talks ask first, a talk with a person one PC alone has is
allowed. It is done on that PC and `gone` on the others by design, and would have ended the session at its first click. What is lost: a
call done on one PC and not on another no longer shows in the check. It stands in both logs (`UI_REPLAY_APPLIED ...
result=`), and a test game's judge has to compare those rows.

## 25 Dec 2026: while a resync takes the sectors together

With sectors shared out among the PCs, a resync first hands all of them over, and the last turn of a sector tells only what
the save needs. So from the first sector handed over until the host's save is loaded every PC's world is a little its own.
Measured in two games of a busy save: the first unlike step came 68 steps after the shut in the newer one, and in the 128
steps whose parts are written from there on, the runtime ID word alone differed; the pilots, the identities and the input
were equal (later steps have no such rows). Called a desync, that would put 'out of sync' on every player's page and send a
report in each resync that works. So from the step the sectors are shut on (`SECTOR_SAVES shut ... check=short`, the same step on every
PC) the hash is the short one. The whole check is back with `SECTOR_SAVES open`, 900 steps after the save was due, or at once
when the resync is called off: if no save was loaded by then, the page says that the game is out of sync, and it is right.
A game that was out of sync before its resync keeps the whole check, or the relay would call it healed.

## 25 Dec 2026: a player whose place one PC works out

With sectors shared out by the rule `near` the place around a player who is alone there belongs to that player's PC. The
check stays the whole one: every PC has the same state of what is nobody's. In the first game of that rule (near90-first)
player 1's shield (`PILOT_SHIPS_1`) was 98 percent on PC 1 and 99 on PC 2 from step 804 to 827, 22 times, the place and all
else of the ship equal: the hits are on player 1's PC alone, and `ship_health` tells the others every 15 steps. The place
and heading would have been next, at the first bump (`pilot_places` tells them as often).

So a player's ship in a sector with an owner is `slot/id/owned` in what is compared, on every PC in the same steps
(`gate.pilot_ship`'s third value, `sector_owner::has_owner`); the log's row keeps this PC's numbers and names the slots
(`owned=`). The guns and aims are left out in the same way (pilot_fire.md). That a player is dead stays compared
(`PSTOCK_1`, `D`): the ship is lost in one step on every PC (ship_lost.md).

The table above names more that is each PC's own around such a player, and the whole check still held it (READING; no game had
shown it yet). Left out in the same steps now (`perf/sector_owner/compared.rs`), for each player by the sector that player is in, on foot
too: the mode, target, autopilot, groups and drones (`PUIREP_1` says `own` for that player), what X4 answered to that player's clicks (its
fourth number), who speaks to player 1 (`UIMIS_1` `/cown`), and where exactly a player walks (`PSTOCK_1` `|W<k>` is made of the
walking keys alone). `gate.ui_replay_frame` gives the compared row behind the one it shows: the players' mode sounds and the cockpit's
tint are made from the shown one, so nothing may be missing there.

A second thing is wrong by either rule: `PUIREP_1` held a player's target as the raw runtime ID. What was made while its sector
had an owner keeps a number of each PC's own list for good, so a player who targets such a crate, drone or new ship would have
ended the session (READING; about two dozen finished games had no target at all in their written steps). Such a target is
compared by its key.

## A player's ship shot down while the players are apart

The shots at player 1's ship are on player 1's PC alone. That PC claims the hit; the others look for the shot, do not have
it and refuse the claim. Measured in a busy save, 6,000 steps: of 4,958 claimed hits on player 1's ship its own PC applied
4,908, the other one 45. So the ship died on one PC while its copy flew on elsewhere, and `PIDENT_1` (`dead`) differed from
that step on. That alarm was right, so the field stays. Since the same day the loss is told by the ship's own PC and carried
out on every PC in one step (ship_lost.md), and a ship nobody sits in keeps its row.
