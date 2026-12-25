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

## A player's ship shot down while the players are apart

The shots at player 1's ship are on player 1's PC alone. That PC claims the hit; the others look for the shot, do not have
it and refuse the claim. Measured in a busy save, 6,000 steps: of 4,958 claimed hits on player 1's ship its own PC applied
4,908, the other one 45. So the ship died on one PC while its copy flew on elsewhere, and `PIDENT_1` (`dead`) differed from
that step on. That alarm was right, so the field stays. Since the same day the loss is told by the ship's own PC and carried
out on every PC in one step (ship_lost.md), and a ship nobody sits in keeps its row.
