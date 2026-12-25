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
