# Pilot aim: history

The module: `players/input/pilot_aim.h` and its parts in `players/input/pilot_aim/`. Newest last.

## 9 Nov: every player's guns shot straight ahead

The fire lease (pilot_fire) puts a MindlessShootController on each gun of a slot's active group: its trigger is the
record's, but the class has no target and its aim (vtable slot 21, `0x7e72b0`, asked by Weapon::Move at `0x8141c2`)
answers false, so the gimbals stayed at rest whatever the cursor pointed at.

What X4 does for its own player (PlayerShootController slot 21, `0x7e8650`, read 9 Nov and again 24 Nov): the target
is slot 17's (`+0x10`, the player's target). The aim assist is on when the option's mode (`0x2f4b9c4`, or with 3 there
`0x2f4b9c0`) is 1, or 2 without mouse steering, and the target's class allows it (`0x7ad890(macro)+0x318`). With manual
aim (slot 15, `0x7e8e60`: the input object's mouse steering flag and two options, nothing of the controller) the point
is the camera pick (player `+0x6c60` in the frame of its class 0x6d ancestor) or, without a pick, the cursor ray
`0x719750` (100 km out). With the aim assist as well, the guns lock onto the target when that point lies in a cone
around it: the cosine between the directions from the player to the point and to the target's aim point nearest the gun
(`0x520fc0`) above config `+0xc8` (parameters.xml playerflight/aimassist angle; config = `*0x6cf1538`). Otherwise the
point, in both outputs of the frame Weapon::Move passes (argument 4), and true. Without manual aim: the lock with the
aim assist, else false. The lock (`0x7e8a42`; Weapon::Move passes a13 = 1, so it is decided at every aim) is set unless
the target's vtable `+0x1bf0` says yes, it has no aim targets (`0x59e100(macro)+0x760`) and it is closer than config
`+0x294` (weapons/player/autoaim mindistance); it is kept in `+0xb8` (slot 34, the HUD's aim assist icon); then
`0x7e72b0`, X4's aim on a target with the lead. After a true aim Weapon::Move asks slot 18 (`0x8141ef`) for the target
once more: its velocity goes into the gimbal's turn.

The design, the same for every stock slot (slot k with its own player P_k, target and option):
- capture: the slot's own client samples the point as pilot_stock does for slot 1 (the pick or the cursor ray, as a
  point in the frame of the player's ship), slots 2..N inside their presentation scope: the singleton, the pick's
  fields and the camera are the slot's there. The capture runs in the probe's frame, where the scope is paused, so it
  is opened for the sample and paused again. X4's manual aim predicate, asked on that client, goes into the record's
  steering byte as bit 1 (the options it reads are that player's own); bit 2 is X4's aim assist decision as far as it
  is the player's. The focus rule holds (no aim without the focus).
- record: the stock record's aim point and steering byte (bytes 16..28), for every slot. Every client arms this or
  none does: the stack is the session's.
- replay: Weapon::Move (`0x8132d0`) asks its controller five things, and the Mindless vtable's entries are ours on
  every client. The first live run had only slot 21: it was never called (0 calls in 900 ticks with both slots firing),
  because slot 15 said no and the aim was then not asked. The entries:
  - slot 15 (`+0x78`, asked at `0x8140b1`) "manual aim?": Mindless answers no (`0xb38c0`), and without a target in
    range the aim is then not asked at all (`0x8140dd`). Ours answers yes for a controller the fire lease holds (found
    by its pointer, not one the simulation replaced), on the frame thread, when this tick's record of its slot carries
    an aim and the manual bit, or the assist bit with an assist target in the gun's range.
  - slot 21 (`+0xa8`, `0x8141c2`) the aim, in X4's order. Manual: the record's point taken from the slot ship's frame
    to the asked frame (`0x3dde10`); with the assist bit and the slot's target, the cone (from P_k to the point and to
    `0x520fc0`'s point; the cosine is the same in every frame, so both are taken in the asked one) and, inside it, the
    lock; outside it the point. The assist without manual aim: the lock on a target in the gun's range.
  - slot 17 (`+0x88`) the target: see the assist below.
  - slot 18 (`+0x90`, `0x8141ef`) the target for the gimbal's turn: the slot's target, asked from that one call site
    (its return address `0x8141f5`) right after one of our aims answered true for that controller, else X4's answer
    (`0x7e5740`: slot 17's, none). Never at the range gate (`0x813f11`) or the shoot decision (`0x8175ed`,
    `0x817120`), which deletes a Mindless controller with a far target.
  - slot 34 (`+0x110`) locked?: whether this gun's aim locked at this tick or the one before, for GetAimAssistState
    (`0xb02450`), the one caller through a gun (a sweep of every `+0x110` call found 54 sites, this the only one after a
    load of `+0x318`), the HUD's aim assist icon: presentation only.
  Anything else is X4's own answer (no, false: at rest), also for every other Mindless controller (the AI's shoot
  orders). The inputs are the record and the simulation's transforms: the same on every client.
- assist: the slot's target is its player's soft target (`+0x6dd0`, the one the missiles take, replayed by the UI
  replay's target family; never its own ship). X4's aim on it, `0x7e72b0`, the function every targeted controller
  answers with (the aim point with the lead; it refreshes its aim offset in the base class fields at `+0x48..+0x7f`),
  takes the target from slot 17, so slot 17 answers the slot's target for that one call, on that thread, for that
  controller, and none at any other time. The target for the whole tick (an earlier form) was wrong: the shoot
  decision (`0x816d20`) reads slot 17 too (`0x817120`), and for a controller whose slot 16 says no (Mindless) a target
  in another sector or of the wrong kind makes it delete the controller (`0x81725a`: `0x819a90`, the destructor,
  weapon `+0x318` cleared). X4's player class says yes in slot 16 and skips that. With the target shown to the aim
  alone the trigger stays the lease's: the gun fires when the record says so.
- range gate: X4's gate before the aim without manual aim (`0x813f45..0x8140dd`) is kept by asking X4 the same two
  things for the gun: the squared distance `0x3e1930(target, gun, 0, the frame's game time, 1)` must be below the
  square of the gun's range (its vtable `+0x1ee8`) times the factor at `*0x6cf1538 + 0x190`. Without it a far target
  (a station across the sector) pinned the gimbals at their limit toward it. With manual aim X4 skips that gate
  (`0x8140b6`), and so does the cone.

Live checks the same day (two X4 on one PC, 900-1700 ticks each, 0 desyncs, 0 errors):
- a scripted manual aim: slot 15 answered yes 1122 times and slot 21 gave 1122 points, the same counts on both
  clients. The weapons' gimbal joints (read every 30 ticks, 84 rows equal on both clients) went from rest to the
  gimbal's 10 degree limit (+0.1745 rad: the point was 16.7 degrees out) and 0.096 rad (5.5 of the point's 5.7
  degrees), slot 2's mirrored, and back to rest after the script. The window with the focus recorded its own cursor's
  aim (sampled in its presentation scope) and that slot's guns followed it on both clients.
- the assist without a range gate: X4's aim on the target answered true 588 times on both clients; with the other ship
  far off the nose the guns sat at the mount's limits for the whole assist.
- with the range gate (the assist a session default from then): a target 13,823 m away against a reach of 10,080 m was
  refused 588 times on both clients and the guns stayed at rest. With both ships flying toward each other (1,932 m at
  tick 1200) X4's aim answered true 3188 times, 0 false, 0 refusals, the same counts on both clients; one joint tracked
  inside the mount's limit (moving by a few 1e-6 rad per reading), 124 joint rows equal on both clients.

## 24 Nov: the lock with mouse steering, the dots and the player lead

A fight's 10,290 samples of player 2 were all manual, with no assist, and slot 17 never answered: the assist bit had
been set only without manual aim, so with mouse steering nobody's guns ever locked. Now the bit is X4's assist decision
with or without the manual bit (the steering byte's meaning changed with pilot_stock's record version 4), plus the
cone, the class flag, the lock's minimum distance, slot 18 and slot 34.

The same day player 2's guns still did not point at the lead marker, and the small aim dots of locked guns were missing.
The lock worked in the simulation (12,907 cone hits, X4's aim on the target true 12,865 times) but nothing showed it:
X4's per-gun aim dots ask the controller's slot 16, which Mindless says no to, so they were never drawn, for anyone.
And the lead was the AI's: the lock's call and the HUD's lead marker both passed a10 = 1 (Mindless is no player's
controller), so X4's lead (`0x7e7460`) scaled the time of flight by the target's evasion (`0x7d5fc0`), which the HUD's
call also wrote into the target (`+0xafc`, `+0xb00`) on that client alone. Now the dots of this client's own guns show
and the lock and the HUD's marker get X4's player lead (a10 = 0).

X4's other difference between the two classes there, slot 20 (Mindless yes: wait `+0x48` seconds before the target's
motion is read again; the player's no), is none for a lease: `0x819480` builds its Mindless with `+0x48` = 0
(`0x7e5620`), so the motion is read at every aim as for X4's player. Without the lock and without a12 (U::Weapon's
vtable `+0x1f50`: no) X4's lock path returns false with the outputs untouched.

The dots. X4 draws a small dot for each of its player's guns where that gun points: along its barrel (the gimbal as it
is), as far as the nearer of the barrel ray's hit and the target (`0x81d700`: min(slot 11, slot 13)), in the in-range
colour while the target is in the gun's range (`0x81bbc0`: slot 13 against vtable `+0x1ee8`). With the aim assist
locked the dots sit on the lead marker. The render asks each gun (Weapon vfuncs 693/695 through U::Weapon `+0x2088`,
`0x81bb50`), and X4's predicate wants the controller's slot 16 to say "a player's" (with the gun intact and shown and
the HUD's options): a leased gun's Mindless says no, so in a session no player ever had dots, slot 1 neither. X4's
PlayerShootController keeps the two distances (`+0xa8` from Weapon::Move's ray along the barrel, `+0xac` the target's
distance, both set only for a player's controller, slot 9); Mindless answers 1 m for both. Here, presentation alone,
on the frame thread, for a leased gun of this client's own slot:
- U::Weapon `+0x2088` asked by the render: X4's predicate, slot 16 saying yes for that controller in that one call;
- slot 13 at the dot's place and colour: the target's distance from the gun now (X4's `0x3e1930` mode 1, as
  Weapon::Move asks it for the player's target), the root of FLT_MAX without a target (X4's own value then);
- slot 11 at the dot's place: the gun's range, the barrel ray's distance when it hits nothing. The ray (a physics
  query) is not cast outside the simulation, so a dot whose barrel meets something nearer than the target stays at
  the target's distance.
X4's pulse when the target comes into range (`0x81bdf1`: only for its player's class, type 6, reading `+0xb0`, which a
Mindless controller does not have) is not shown. Every other ask is X4's own: Weapon::Move's (the simulation), another
slot's gun (as X4's other ships' guns: no dot), the AI's.

Slot 16 also says yes at the HUD's lead marker (`0x815330`, the UI's alone: GetRelativeAimOffset/ScreenPosition through
the player ship's vfunc `0x2210` on its active group's first gun) for a leased gun: with no it took the AI's lead and
wrote the target's evasion clock on this client alone, from the presentation.

Live (one client as player 2, 2100 ticks, a scripted aim at slot 1's ship 688 m ahead): every dot ask on the frame
thread, X4's predicate yes each time, three distances per draw; on screen the locked guns' dots merged in the middle of
the lead mark with the aim assist icon lit; at rest the outer guns' dots sat beside it with the icon dim; the gimbals
at 0.0143 rad while locked (the guns converging on the lead), at the 0.1745 limit in the cursor window; no stop.

## 24 Nov: the track

The record's point is applied pilot_delay ticks later, on the simulated ships of that tick, while the player saw the
world of the capture tick: its own ship drawn ahead by the own-ship prediction (h_eff of its slot,
presentation/render/own_predict.h) and every other object at the capture tick (another player's ship ahead by its h_eff
with the prediction of the other slots). A point aimed near a moving target would trail it by the target's motion over
the delay (about 1.7 degrees on a ship crossing at 300 m/s 1 km out). So the capturing client turns the point about the
ship by the rotation that takes the target's direction as drawn into its direction at the apply tick, both from the
motion of the last tick (the target's and the own ship's positions in the zone of the player, one tick apart), when
the point lies inside X4's cone around the target as seen. Only the record changes; the replay is the same on every
client.

## 1 Dec: every aim joins the receipt

In a two-player game player 2's guns chose the point on one client and the lock on the other for 138 aims, while the
digest stayed equal for another 500 ticks: a gun's aim moves only its gimbal, which no receipt held, so the split showed
only when the shots hit. Every aim of a leased gun now folds its slot, gun, path (rest, lock, cone hit, cone miss,
point), answer, output point and cosine into the fire receipt, so an aim that differs parts the digest at its own tick.
A hybrid slot's private aims stay out. The status row lists the last six cone tests within 0.003 of the cone with their
inputs (`edges=tick:slot.gun:cos-cone:origin:point;...`), so two clients' rows name the input that differs first. The
cone uses exact roots where X4 uses rsqrtss, which differs between processors.

## Runs without people

gate.pilot_aim_script(1, x, y, z, fire) makes this client's own record carry that point (its ship's frame) as a manual
aim, with the assist bit as X4's option gives it with mouse steering, and the primary trigger when fire is 1, whatever
the focus; (2, ...) carries the assist bit alone; (3, ...) the manual aim without the assist bit; (0) ends it.

## 17 Dec: each player's own aim assist and "shoot at the cursor"

The two options were the session's: the launcher took them out of each player's import and pilot_stock held them and
put them in every step's receipt, because X4's own player aim (PlayerShootController slot 21 `0x7e8650`, and slot 15
`0x7e8e60` inside it) reads them when it runs through pstk_aim. Their readers in X4 9.00: that aim (the mode `0x2f4b9c4`
and the other word `0x2f4b9c0`; "shoot at the cursor" `0x38f52d8` through slot 15), the options menu's Lua
(GetAimAssistOption, GetForceShootingAtCursorOption), the HUD's GetAimAssistState and an input action; no script reads
them. Every slot's gun aim is decided on its own player's PC (the capture: the manual and assist bits, from that PC's
options) and replayed from the record, so native_gate_pilot_aim_own_options (default on, needs pilot_aim) takes them out
of the hold and the receipt, and pstk_aim gives X4's aim the record's decisions around its call (the aim assist words 1
or 0 by the assist bit, the fire-at-cursor byte by the manual bit, "shoot at the cursor" off) and puts this PC's values
back after it. The stock status row's own=on/mode/other/force shows the setting and this PC's values. Not covered: a
PlayerShootController's slot 15 asked by Weapon::Move outside pstk_aim (only before the fire lease takes a seat's guns)
reads this PC's "shoot at the cursor" with its own live mouse switch, as before.

## 22 Dec: cone origin on the slot's ship, not the player entity

Two live v0.28.15 vanilla reports (tick 1443 on a `U::ShipLarge` bridge, and tick
19495 on a docking transition) parted `PFIRE_1` alone while `motion`, `PSTOCK_1`, `PUIREP_1` and `PILOT_FIRE_GUNS`
matched. In both games `fpc_base` fell back to X4's `CopyCameraBase` for `P_1` (an L/XL bridge has no seat anchor on
the ship itself, and docking leaves the seat), so `P_1`'s transform followed each PC's local camera (`F2` external view
or cockpit camera), shifting `paim_cone`'s cosine (`0.9893` vs `0.9888`) and folding different cosines into `PFIRE_1`.
`paim_cone` now takes its origin from the slot's deterministic ship (`pilot_slots[slot - 1].object`, the same frame the
replayed manual aim point already transforms from) rather than `uirep_slot_player(slot)`. Both the simulation and
`pilot_aim_present` share `paim_cone`, so the lock icon and simulation cone stay aligned and immune to local camera
drift on `P_k`.

## 25 Dec: X4's key for the aim assist

The option was each player's own since 17 Dec, but the action 0x14b (`0x122c070`: it turns the mode word `0x2f4b9c4`)
stayed refused: a player of 0.29.3 pressed it five times in one game, and nothing happened. It runs on the presser's PC
now, as X4's key for auto roll does; nothing of it reaches the simulation but the aim decided there.

## 26 Dec: a target that has left the world, not cured

A player's report (0.28.16): one step parted, `PFIRE_1` alone, in the step in which the pilot's target, a drone, went into its bay.
X4 answers 0 for the distance of two things without a common parent (`0x3e1930`), so our range gate says "in range" of a thing
that is nowhere, and X4's solver takes its place from the picture's copy. A rule 'such a target is none' was written and taken
out again: on 0.29.4 the guns held their lock on 27 targets destroyed under them, some ten steps each, and every aim was the
same on both clients. It comes back when a game shows the fault.

## 26 Dec: which place of an aim differed, and whether the picture's copy of a player is late

One step of one test game parted by one cone test: out of the ship for four steps, 60 m/s, the target a part of a ship that
stood still, the two cosines 0.63 degrees apart. One step of that flight is 3 m, 0.63 degrees at some 260 m: as if one client had
asked a copy of the suit's place one step older than the other's. That is an inference. Two counters make it a measurement:

- `cone_parts=SHIP/TARGET/SPOT` in the aim's row: three sums over all cone tests, of the ship's place, the target's, and the
  point on the target that X4 picks by the gun's place. The first row with another number says which of the three differed.
- `copy_chain*=` in the PATH_STAMP row (perf/bank_writer/chain.rs): behind each step's build of the copy every player's chain, body
  to sector, is compared with X4's live answer, and again when the next step begins. An entry on one client alone names the step,
  the link and the distance; if it stands between build and step, somebody wrote into the copy there.

Nothing of the aim changed by it.

## 26 Dec: a person is no target of guns

The counters above spoke: in the parted step the ship's place and the target's were the same on both clients, the point on
the target was not, and no copy was late. It happened four steps behind the way out of a ship, when the pilot had walked on its
bridge before: the soft target is then still the person they looked at, until X4's own choice takes another a step later.
`0x520fc0` picks one of a big thing's aim points and else takes the thing's middle (`+0x14b0`). For a person (`0x6bd660`,
`0x714230`) that is the middle of the model this client has loaded and moves, and zero where it has not loaded it. So the cone
test, X4's lock and the gimbal's turn could differ between clients. A person is now no target for a slot's guns.
`persons=` in PILOT_AIM_STATUS counts the guns' questions this answered. That the target was a person is read from X4's
code and fits the numbers (the spots centimetres apart, or a person's half height against zero); the counter proves it or not.

## 26 Dec: a target beside the cone is not in the sum

A players' game (0.29.4) parted in `PFIRE_1` alone, in every second step for 480 steps, while the world lists of both clients
were equal byte for byte. The pilot's target was a medium ship far away, at about 156 degrees from the aim. The cone
test asks X4's published copy of the places (`0x3dde10`), of which X4 keeps two in turn, so any one copy that is old on one
client shows in every second step. Which place was unlike no row of that game says; the pilot's own ship was not it, because
its place is in the sum of every aim, and the aims were alike again as soon as the target was dropped. Outside the
cone the angle was folded and used for nothing: the guns' point is the pilot's own. Now the angle of a target
outside the cone stays out of the sum. The path (inside or outside), the point and, inside, the angle are still in
it, so a copy that changes an aim still parts the step. `no_angle=` in PILOT_AIM_STATUS counts the aims folded so.
This takes away a false notice; the old copy itself is not cured by it.

## 28 Dec: the first aim behind a change of hands

In a game with shared sectors one step was unlike in `PFIRE_1` alone: the first one after a player's ship had come out of
a sector with an owner. It had been 44 m apart on the two clients shortly before and was put to one place in that change. The
aim asks X4's published copy of the places (`0x3dde10`); X4 writes that one anew in the two steps behind the change, so the
first aim still began at the old place (READING). Five other changes of hands in the same game were alike, and why is open.
In the four steps behind the last receipt that left a slot's guns out, `ship_place_resolve.rs` takes the ship's and the
target's place from the simulation, as the scripts get theirs (region_camera's `script_place`). In all other steps nothing
changed. `hands=` in PILOT_AIM_STATUS: aims asked there, those whose copy was more than a centimetre elsewhere (each client has
its own), those without a live place (must be 0), then the last eight with step, slot, the copy's place and the live one.
`X4MP_AIM_PLACE=0` (the host's choice, for all) gives X4's copy again, with the same row. NOT PLAYED.
