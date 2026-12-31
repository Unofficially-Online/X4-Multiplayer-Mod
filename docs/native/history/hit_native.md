# Hit native: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/physics/hit_native.h`
(parts in `hit_native/`) with its Lua part `src/native/engine/determinism/physics/hit_native/hit_native_lua.h`; the claim rules
are `src/native/engine/determinism/physics/hit_claims.h`. The design is in reports/LOCKSTEP-PREDICTION-20261029.txt
section 7, this implementation in reports/LOCKSTEP-HIT-CLAIMS-NATIVE-20261029.txt. Newest last.

## 29 Oct: the hook

The nearest-hit ray cast of U::Bullet::UpdateFlight `0xd4f240` (the call to CastRayClosest `0xbc4d0` at `0xd4fc61`;
R14 holds the bullet for the whole function, set at `0xd4f292`) is redirected to a stub on a private page near the
image that stores R14 and jumps to the gate's cast (`hitn_cast`); the original cast always runs once with the
original arguments. One 16-byte compare-and-swap of the pinned block `0xd4fc60` installs and restores it: no thunk
recipe, no entry patch.

The stub page is two pages (`HITN_PAGE`): page 0 holds the code (read and execute once written), page 1 the data.
The code is `mov [rip -> data + 0], r14 ; jmp [rip -> data + 8]` (13 bytes); data `+0` (page `+0x1000`) is the R14
slot the cast reads as the bullet, data `+8` (page `+0x1008`) the handler's address. The page must lie within a
32-bit displacement of the call (`hitn_page_near` searches outward in 64 KB steps). At the stop the block goes back by
compare-and-swap (a foreign value is left in place); the page stays allocated, since a call already past the
redirect may still be returning through the handler, which then passes through.

Cast ABI: the cast takes fifteen arguments (system, result, origin, ray, then eleven stack slots a5..a15 that it
reads up to entry `+0x78` and hands on to System_CastRay `0xbb5d0`: an object, 0, 0, byte 0, an unset slot, a qword,
byte 1, three dwords (a global, 7, a register value) and byte 1, as UpdateFlight stores them at `0xd4fc13..0xd4fc4a`).
Every slot is forwarded unchanged, to the original and to the owner's extra casts: forwarding only eight crashed
both clients of the first test in System_CastRay at `0xbb6ba`. Result: `+0x00` point, `+0x10` normal, `+0x20`
fraction (f32, -1 none), `+0x28` hit component; origin and ray are zone-frame float4. UpdateFlight treats fraction
>= 0 with a component as a hit and passes it to OnHit `0xd50500`.

Identity: a projectile gets its portable key at its first nearest cast (the creation frame casts once from
BulletSetup), from the portable identity of its shooter component (bullet `+0x2a0`, the weapon) and the shooter's
ordinal of first casts in that tick: `hit_projectile_key(tick, shooter, 0, ordinal)`. Cast order is the
deterministic component walk order, so every client derives the same key. Beams (defaults `+0x4a0`), piercing
bullets (hit limit `+0x354` > 1) and shooters without a portable identity get no key and stay fully native.

Suppression (every client, a rule over the agreed slot manifest): a keyed projectile's native hit is blanked
(fraction -1, component 0) when the hit component belongs to a predicted slot ship.

Owner evaluation (this client only, its own slot ship L): incoming, a projectile not shot by L is cast again with
its segment moved from the displayed pose (pilot_predict, previous tick) into the pose the body has now (L's read
bank), so the cast answers "does it hit the ship the player sees"; outgoing, L's projectile is cast again shifted by
d ticks of its own flight against the world as it is. A hit becomes a claim (hit point in the target's frame)
proposed in this tick's hits section.

Resolution (slot 6, every client, hit_claims.h rules): accepted claims run OnHit(bullet, target, hit pose, normal,
now) on the MoveWorker in claim order with a keyed RNG word, then the bullet's hit count, the event cancel
`0x99aa90(bullet, 0xeb)` and Kill (vtable `+0x1548` = `0x3e51b0`, reason 2), as UpdateFlight does after a
non-ricochet hit; claimed hits never ricochet. Every outcome enters the HITS_1 receipt of the declared state.

Stop reason 111 (`HITN_STOP_REASON`): the call block, the stub or its handler changed, or an injection unwound.

## 30 Oct, 1 Nov

A slot ship's death does not end the session. An absent slot's ship (hot join) is nobody's before its handover: its
hits stay native, as any ship's, and it claims none.

## 24 Nov: friendly fire

Hits on other objects stay native, also a slot's projectile on any other ship. Until then such a hit on a ship with
a pathing read bank was blanked too and only the owner's outgoing claim could apply it; the claim's segment lies d
ticks of flight ahead of the bullet the player sees (projectiles are simulated, not presented ahead), so at close
range it never met the hull: player 2's shots at a friendly corvette did no damage (50 native hits blanked, no claim,
the corvette never attacked). X4's own hit is what that player sees and the same on every client (counted
`native_out`). Only a hit on another slot's ship is claimed (player versus player, decided by the policy).

## 26 Nov: the projectile table by runtime ID

Where a projectile's entry lies, whether it gets one and which entry a new one replaces must be the same on every
client: an entry is its key, and a keyed projectile's hit on a slot ship is the claims' (blanked natively), an
unkeyed one's X4's own. Until then the table was addressed by the bullet's address (each client's heap) and an
entry whose address came back with another runtime ID was replaced: in a big battle the 8,192 entries filled (an
entry lives 30 s), and which projectiles found a place, and so got a key, was each client's. In a 22-against-22
battle the full counts were 5,680 against 6,190, claims were refused for a projectile one client had and the other
had not, the players' ships' hull and weapons were apart from tick 1,650 and the session split. Now the home is the
runtime ID (the same on every client), an entry is replaced only by age (its tick), and the table (32,768 entries)
holds a 30 s window of a big battle (about 13,000 projectiles in that run). The address is only checked against the
entry, as the claims' validation does (`hitn_find(runtime) == object`).

## 24 Dec: a place for a shot by the number of shots only

The shots' runtime IDs were the same on both PCs (171 of 171 compared), but not the table: it is live before the load,
so a shot of the load's last frames can be in one client's table only and shift the entries after it. A lookup saw 64
slots from the ID's home, so which shots found all 64 taken was each client's own. In a big battle beside player 1 (24,046 keyed shots at step 1,820, 73 % of the table)
27 casts had no entry on both clients, for other shots: player 2's PC let one of player 1's shots hit by itself at
step 1,851, player 1's PC held it back and applied the claim at 1,856, and the session split at 1,852 (one script event
at another step). In the busiest battles the count reached 155,521.

Now a shot without a place in the 64 looks on through the whole table (`hitn_far`: how far a lookup must look, 0 while
all lie in the 64), so it goes without only when every entry is younger than 30 s. That is a number of shots, equal on
every client. Table 131,072 entries (a quarter full in that battle). Blanking a shot that has no entry would not have
been a cure: the claim's shot must be found by its key on every client, or the hit counts on one only.

With sector loading on, the clients see different numbers of shots, and a shot flying longer than 30 s could lose its
entry on one client. So an entry now makes room only when its shot has left the game (`hitn_gone`: X4's own look-up by
ID, two reads without a lock); such an entry was of no use, a claim for it is refused with or without it. Those older
than 30 s go first, then younger ones near the home. A shot goes without only when all 131,072 entries are shots in
flight. The C test `test_hit_native_places` gives two clients other IDs, 40,000 shots in 30 s, then a full table.

## 2 Dec

Moved onto the build table for the X4 hotfix of 2 Dec; the call block's original bytes are the running build's
(X4EXPECT).

## 3 Dec: the claims' damage is the simulation's

Inside the claims' resolution (every client, the same tick, the same claims) the work is the simulation's, although
the probe's Lua calls it on the UI thread in a local phase. What the damage does there is X4's for the ship's owner,
never this client's own action. In a two-client run, player 1 fought two Xenon while player 2 flew its autopilot in
travel elsewhere, 83 km from its target. Each claimed hit on player 1's ship ran X4's travel disruption (the damage
`0x51f7f0 -> 0x6d9600`: the player's ship stops the travel activity); the UI replay took the stop for this client's
own action (`uirep_local_phase`), so client 2 sent it as player 2's, and player 2's travel stopped twice. The UI
replay's local phase (`src/native/engine/presentation/ui/replay/ui_replay.h`) is now closed while `hitn_apply_depth`
is set: such calls run stock at once, on every client alike (counted `apply_stock`).

## 24 Dec: 41 hits that did not hurt the player's ship

A battle of 6,200 steps with two players counted `dropped=41` at player 1 and 0 at player 2. Each client keeps the hits
on its own ship in a list until they go out with its inputs, 8 a tick. The list had 32 places; in a burst of fire it
was full, and a hit without a place did nothing: the ship took less damage than X4 gives it. No client was out of step,
since only what goes out is applied. The list now has 256 places. A hit still waits at most `HIT_WINDOW` ticks,
and it goes out behind the player's own record in a blob of 240 bytes: 6 or 7 hits a tick, 54 to 63 of one burst.
Beyond that they count in `expired=`. A judge should want both numbers at 0; `queued_max=` is the longest list so far.

## 24 Dec: 18 hits lost beside the fittings (sector loading on)

A game with sector loading on counted `expired=18` of 506 hits on player 1's own ship by step 1,220. What a ship is fitted
with goes out as one full part in every step, in runs of up to 25 steps, and is packed before the hits: beside the
stick and a part of 160 bytes no hit fits, beside one of 128 bytes one, and none while the player fires. A hit waits
eight steps. Now the fittings leave a step to the hits while some wait, three in a row at most (`ship_fittings`, `tell`).
No client was out of step; the ship took less damage than X4 gives it. Not played yet.

## 24 Dec: 96 of 2,405 hits in one burst

Two players far apart in a busy save: within the first 1,200 steps 94 to 101 hits on player 1's ship waited at once, and 36,
36 and 96 of them did nothing (`expired=`), in three games of five with that save; with 51 waiting none was lost. Only 54
to 63 of one burst went out in the eight steps a hit could wait. In one of the games another 26 were sent late and then
refused (`distance=`): the rule let a shot be as far from the hit as it flies in the delay, and did not count the steps
the hit had waited. The clients agreed in all of them.

A hit may now wait 24 steps, which is about 150 of one burst, and its shot may be away by what it flies in the steps the hit
waited, too. Every client judges by this rule, so clients with the old one must not join. Not played yet.
Not changed: a shot that has left the game when its hit is judged (`projectile=`, 383 of 3,572 hits in a battle) does
nothing. The simulation lets a shot fly on through the player's ship until the hit is sent and back, and what it meets then
ends it.

## 25 Dec: more hits in a message

MEASURED in a busy save without sector sharing: 162 of 2,811 hits on player 1's ship ran out of time in one burst (102 waited
at once, orders took a part of every message); 0 in three battles. COMPUTED on the hits of that game, with 115 to 140 bytes
left for them in each message: 70 to 315 lost as it was, 0 to 86 when a hit may wait 24 steps, 0 to 74 with the lots of
hit_claims.md alone, 0 with both. Not played yet.

## 25 Dec: a player's own place (own_place.h, perf/sector_owner/shots.rs)

With "each PC works out the place around its own player" the shots there are on one PC only. A claim is told to all, finds the
shot there alone (no fault: with dynamic loading the receipts of hits are not compared), and comes 5 to 9 steps late, when some shots
are gone: 891 of 959 counted (ship_lost.md, MEASURED). In the Move of a sector that has an owner X4's own hit counts at once now, and a claim for a
shot that lies in one is answered 'projectile' on every PC. Rows at_once= (HIT_CLAIMS_STATUS, above 0 on the PC of a player who is hit
in their own place) and not_ours= (each PC's own number).
A shot in the air when a sector is handed over is on its owner's PC only. It does nothing any more from that step on, and
ends by its own clock. The same in each step in which a look at a flying sector begins, for a ship that is put right has
shots in the air that are otherwise. Behind a ship that was put, all missiles and flares there end as well, by X4's own end
of what has had its time (sown_mi_cleared, equal; sown_mi_ended, each PC's own). sown_sh_handed, sown_sh_looked and
sown_sh_sum are equal on all PCs, sown_sh_over is each PC's own. X4MP_SECTOR_SHOTS=0 leaves it as it was.
29 Dec (row 161): until kit 0562 this ended NO shot, sown_sh_over was 0 in 15 games of 15 (kits 0514 to 0557b, MEASURED): it
looked for them among the objects of the sector, and X4 has a shot in no list of its parent (join.md, 154). In
oneway-owned-0557b 32 shots of a station's guns on PC 1 and 54 on PC 2, shot 25 to 60 steps before, looked along their way in the
first step behind the opening, 1,233; they hit nothing there. Now the step notes the sector and the game time, and a shot asks at
its next move: one that began up to that time in that sector is over. WANTED in a game: sown_sh_over above 0.
The shots of a ship a player is in are over at the hand-over and at the first look, and from then on when that ship is put, not
with each later look: every PC works it out then, and the looks read it with its guns. Else a player who shoots while another
one comes hits next to nothing for as long as the looks take. sown_sh_guns (guns noted) and sown_sh_spared (moves of shots that
flew on so) are equal on all PCs, or a shot is on one alone. NOT PLAYED: in no game with a row for each shot did a player shoot
during a hand-over. Not covered: the shots in the air at the hand-over itself (2 to 16 of a player who shoots, MEASURED);
sown_sh_players counts the shots of those guns that were over all the same, on each PC its own. A shot knows its gun by the
address, which X4 gives away when the gun is dead, so each look first forgets the guns that are not there any more, or dead
without a parent: X4 finds such a one as long as anybody holds it, and who does differs from PC to PC (share-audit, 29 Dec).
Limits: hits under way in the steps before a place gets its owner are lost, once each time; a beam that burns in the step of a
hand-over burns on for its picture only.

## 25 Dec: whom a gun aims at, at a hand-over (session/own_snap/aims_of.h)

In an owned sector only the owner's guns work, so only there does a turret choose its target, and only there do scripts give a
ship the lists its guns may shoot at. The turn that closes a sector told a gun's last shot, magazine, mode and whether it is out,
but not whom it aims at: behind the hand-over three turrets of s77-first aimed at another ship on the other PC (MEASURED in its
two saves). Now the closing turn, a ship that crosses and one that is told once more bring the gun's shoot controller (kind,
target or targets, its times, what it worked out last), the joints that are on their way, both barrels, and each ship's and
station's lists for the ten modes. X4's own functions make, set and end the controllers and the lists; the owner's aim posts were
long since told, so the old controller goes without one (READING). A player's trigger is left alone: every PC makes it.
A gun's record has one number for all of it, so every look at a ship, the part GUNS of a sector's row and a crossing's guns= see
a difference. In the TURN row: aims=told/given/cleared (above 0 behind a battle: "I stand"), aims_lost= has to stay 0 (a target
this PC does not have), aims_stiff= too (joints told for a gun that has none here: X4 makes them when somebody comes near, from
attention 7 on (READING), so the other player's view has to count before the last turn is taken in), aims_left= counts at the teller what found no room or has no name, lists= ships whose lists were
otherwise. X4MP_SECTOR_AIMS=0 on every PC leaves it as it was. Cost (FORECAST): one record of 64 bytes a ship, three or four a
gun that aims, in closing turns and crossings only. NOT COMPILED, NOT PLAYED.
Not covered: the part of a target a script aims at, a gun's heat, the sound of a beam that stops.

## 25 Dec: a shot that touched a player's ship is that hit's alone (kept.h)

A hit on a player's ship counts 5 to 9 steps after its shot touched it (the owner's claim comes round), and only while the shot
still flies. MEASURED in games without a dropped or expired claim: 11 of 100 hits lost (a battle, a busy save; two players),
22 and 23 of 100 in two battles joined late, all with the result 'projectile'. Two games with a row per shot (X4MP_HIT_LOG=2) say why:
- busy save: with 13 of 14 guns every lost shot was older than every shot that counted (lost 28 to 47 steps old, the middle of the
  others 20): its range was flown and X4 ended it while its hit was on the way;
- station battle: most guns the same; a few lost shots of 5 to 15 steps, whose guns' other shots counted at up to 29: they met what
  stood behind the ship (READING);
- 432 of 451 lost shots (battle) and 72 of 102 (busy save) had touched the ship in the simulation's own ray first.
Now such a shot gets an end of its own 51 steps after its first touch, by the two calls X4's own setup uses, and meets nothing
else until then. Every client sees the same touch, so nothing more is told. COMPUTED on those two games: 451 lost hits become 19,
102 become 30. What stays lost: a touch only the owner sees, at the end of the range. What it costs: fights are harder for the
players by the hits that were lost, and a shot whose owner saw it miss no longer flies on to something behind the ship.
X4MP_HIT_KEPT (1), rows kept= and kept_left_out= in HIT_CLAIMS_STATUS; the launcher gives the host's value to all. In C only, as the library
takes this module. A join forgets the shots' names (join/hits.h) and with them who touched, on every client alike; the new end is X4's
own event and stays. C test test_hitn_kept. NOT PLAYED.
51 steps are a claim's longest wait (24), the longest way a session takes (24) and the steps around them. The first form had 32,
which a full burst on a slow line would have outlived (a second reader's finding). One number for all lines, as the way of now may
be another in a later step. The steps are as long as the session's speed makes them (gate_step_dt). With X4MP_HIT_THROUGH=2 the
rule does nothing: there the shot still meets what is behind the ship, and a later end would let it meet more than X4's.

## 30 Dec: hits named by their touch (names.h)

MEASURED in an hour's game in which both players stood still (rows of 0.29.7's test kit, 23,420 steps, in step): in a rain of
fire of 90 seconds 2,439 of about 13,000 hits on player 1's ship found no place in the queue (`dropped=`) and 83 ran out of
time (`expired=`). They did nothing; alike on every client. The recorded messages of that time say why: a full one held ten
hits. The player's own flight record takes 49 of the 240 bytes in every step, also when the ship stands, and a hit 16. So 200
hits leave in a second, and up to 4,820 came in 600 steps, more in the peaks. All were of one ship, and of many guns with a
shot or two each: naming the gun once for several hits would save nothing.

Every client sees the same shot touch the same player's ship in the same step (25 Dec, above). Now each one keeps a list of
them for each player's ship and step, by the shots' names, with the place on the ship, and the owner says only which place of
which list: 2 bytes. Up to 32 such hits go in a message, and in the room that is left some of the old form, which stays for a hit whose shot did
not touch the ship in the simulation (seen by its owner alone). What a hit is, when it counts and how it is checked did not
change; a joiner's lists begin empty as the shots' names do. The place on the ship is the simulation's now, not the
owner's: for a ship that flies they differ by the way between the two.

X4MP_HIT_NAMES (1), the host's value for all. Rows in HIT_CLAIMS_STATUS: `names_kept=` touches in the lists, `names_told=` hits
this client named, `names_read=` / `names_lost=` hits read by their name / without such a touch here (0 while all clients
simulate the ship), `names_full=` touches beyond 128 of one ship in a step, `names_late=` 0. In C only, as names.h's neighbours.
A client without this cannot read the message, so it must not join. C test test_hitn_names. NOT PLAYED.

### The check before the wire did not know it (30 Dec, hitn-burst-0298q5)

PLAYED for the first time in the test kit 0298q5: player 1's session ended at step 1,215 with 'invalid hits proposal: length'. The
multiplexer (tools/dev/native_gate_inputs_core.lua K.section_ok) reads every section its own client is about to send, and K.hits_decode knew
the two older forms only: the first hit named by its touch ended its owner's session. Those who receive a section give it to the engine
unread, so the C tests, which write and admit, were green. Now K.hits_decode and its reference (native_gate_inputs.py) read the third
form, a lot behind it too, and refuse what the engine refuses. The sections stand as strings in the C test (test_hitn_sections:
one hit, 70 hits in two messages, the largest, 224 bytes); C proves that names.h writes them, and test_native_gate_inputs.py sends the
same strings through the multiplexer's proposal.
