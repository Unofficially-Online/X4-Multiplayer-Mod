# Weapon fire: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/physics/weapon_fire.h`. Newest last.

## 29 Oct: shot times apart by a few milliseconds

The weapon fire procedure `0x817d20` (U::Weapon::Fire, from Weapon::Move, `0x819a90` and
Scripts::TurretAction::Execute) loops over the shots due this frame and calls vtable slot 998 (`+0x1f30`) once per
shot: U::Weapon::vfunc998 `0x8185b0` (also the U::Turret slot). It stamps the shot time n * interval + base + a jitter
drawn from the calling thread's word (Random::FloatState(TLS+0x318) at `0x8186b2`), creates the bullet and spawns the
muzzle effect with that time; `0xd73060` then creates each effect element at once or defers it to an
ActivateEffectEvent (time + delay ahead of the game time). Later draws of the shot (spread `0x81900d..`, effect chance
and placement) use the same word. In the effect rows of one camera test, at tick 20 the game time was identical on
both clients but five fixture weapons' shot times differed by 1..21 ms (deferred on one client, immediate on the
other) while the first weapon of the same ships agreed: the word reaching the jitter differed, so some earlier
consumer of that stream drew differently on one client.

Now the two slot-998 entries (U::Weapon `0x2b6a1a8`, U::Turret `0x2b70840`) point at the gate's shot: on the MoveWorker
in admitted frames the shot runs with the TLS word seeded from (tick, weapon portable key, shot index, per-tick call
ordinal) and the caller's word restored afterwards, so the shot's time, spread, bullet and effects depend only on the
shot's identity. A weapon without a portable key, another thread or a loading frame runs natively (counted). Pins:
the function's head and the fire loop's slot-998 call; the entries are swapped by compare-and-swap of the data
pointer, re-checked every gate tick (stop 132; 131 is the command order module's) and restored at the stop.

## 4 Nov

The Linux gate keys shots the same way; the domain, the per-tick ordinals, the counters and the status are shared,
the shot's signature, the slots, the pins and the swap are each platform's own.

## 9 Nov: a joiner's guns hold fire

A joiner's loading frames run the weapons before the admission; a gun that was firing at the join save's step is
ready at once there (the load's AmmoChangedEvent reset, slot 490) and shot: a bullet the session never had and a
round off the gun's clip (`+0x350`), so the gun reloaded at another time than the session's (two shots in the load,
30 bullets against 28 at T+1, the session's next shots missing on the joiner and the joiner's own later). While
`wfire_hold` is set a shot is not made: the result is the engine's own answer for a shot that was not made (the fire
loop skips the shot's events for a result <= -0.9999 at `0x818193` and, after the loop, the last shot time, the clip
and the reload at `0x8182f4`).

The held shot still writes its time (the fifth argument, the fire procedure's xmm12) as the weapon's last shot time
(`+0x310`), as the loop's end does for a made shot (`0x818327`): Weapon::vfunc674 fires in a loop while the next shot
time (`0x81dfd0`: the last shot time and the interval) is not past the frame's (`0x813437..0x813467`), so a held shot
that left the time alone never ended it (the joiner's main thread stayed in `0x817d20` and the load never finished).
The join's SHOOT section writes the session's time at the admission (native_gate_join_shoot_far for a far one).
Windows only: the Linux weapon's field is not placed yet, its shots stay native.

## 26 Nov

The status lists the frame's first keyed shots (weapon key and shot index), so two clients' rows of a tick name the
weapon that shot on one of them only.

## 24 Dec: the shots of the frame that ends a load

A battle save has guns that are ready at once. The frame that ends a load (boot phase 2, before step 1) moves the
weapons once, and those guns shoot there, on every client, before the first admitted frame. These shots ran on the
thread's own word: `native=2` at step 1 of every client of a battle. Their time jitter, and with it their start time and
spread, was each PC's own: one shot started 0.0036 s after step 1 on one PC and 0.1560 s after it on the other
(crash note `BULLET_UNTESTED`), so the PCs tested a different number of shots for a hit in the steps 1 and 2. No hit was
ever seen to differ, but nothing excluded one.

They are keyed now like all others, with tick 0. The rule is the script RNG's for the same frame: boot mode, phase 2, no
admitted tick, the simulation thread. A joiner's guns still make no shot there. `native=` in the row must be 0.
