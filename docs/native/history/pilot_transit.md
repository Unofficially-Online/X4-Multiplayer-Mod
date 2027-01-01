# Pilot transit: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/slots/pilot_transit.h` and
its Lua surface `players/slots/lua/pilot_transit_lua.h`. Newest last.

## 24-25 Nov: no gate effect for player 2

In a two-PC game player 2 saw none of the effects of moving between sectors (jump gates, accelerators, superhighways).
Measured first as X4's own player, then as player 2, through the same accelerator, superhighway and jump gate.

## What X4 does for its player at a gate (X4 9.00, read in the image)

A ship that enters a gate's trigger reaches the gate's pass `0x5ce690` (this = the gate, rdx = the ship), from the
trigger's handler `0x5cdbb0` and from Gate slot 1068 `0x5cf940`; the highway's own gates call it too (`0xd85a42`).
The pass:
- posts EnteredGateEvent on the ship, and on X4's player when it is aboard;
- counts the player's gates_traversed / accelerators_traversed;
- spawns the gate's jump effect (Gate::Defaults `+0xc58`: jump_gateeffect or jump_acceleratoreffect) while the
  gate's attention is physical;
- only when the ship is the player's (`0x9f7b30`, X4's player's controlled ship, via `0x55b150`) and the camera is
  not in an external view (`0x9fc0e0`, camera `+0x868`): spawns the cockpit gate effect into that ship's cockpit
  (ship `+0x410`, `0x7cf7c0`) with `0x3ca1b0`, EffectLibrary cpfx_gate_01: a 1 s flash with a 1 s fade, and a
  camera and controller rumble;
- posts the WarpEvent that moves the ship (delivered a pass later by the MoveWorker, see warp_rng) and plays
  gate_flythrough at the ship.

On X4's own player the screen goes white right after the jump and fades back in about 0.7 s; the HUD then says
"Travel Mode aborted" and shows the new sector's name.

## Why players 2..N had none

The player test reads X4's player, which is slot 1's on every client. On client k, slot k's ship passed every gate
and accelerator without the cockpit effect. The test is simulation code; the effect is presentation (an EffectObject
whose ID comes from the view list, see runtime_ids).

## The design

On client k (k = 2..N) the test's call at `0x5cefd4` goes through a trampoline (`mov r8, rdi`: the passing ship) to
`ptran_gate_test`. It calls X4's test unchanged and, when the passing ship is the one slot k's player is in now, notes
its ID. Nothing of the simulation changes: X4's answer and its branch stay slot 1's. In the next UI frame, inside slot
k's presentation scope (before X4's UI move), `ptran_scope_pass` runs X4's own steps of that branch for the noted
ship. The scope routes the effect's runtime IDs to the UI's local list, and the thread's simulation RNG word is held
around the call, so the effect is this client's own, as stock makes it for X4's player alone. Client 1 never installs
the site: X4's own test is its own.

## 2026-12-30: the cockpit in a field that damages the ship (F4)

Found by reading (docs/P1_ONLY_CONTENT.md F4) and never built: players 2..N took the damage of radiation, of the Tide's
wave and of electrostatic fields and saw and heard nothing of it in the cockpit; the spoken warning and the click came to
them on 28 Nov.

X4's FixedDamageSource `0xee1a50` hurts every ship in the field (the damage call `0xee1f51`), then asks whether the
ship is the one X4's player is in, and starts the field's effect for a hull hit (`+0x1100`) or a shield hit (`+0x1108`)
in that cockpit, at most every `+0x1110` to `+0x1118` seconds (1.5 to 2.5 s in the radiation of The Void), by the
strength at that place. The next time `+0x1120` is one per field and simulation state: it stays X4's player's.

Here (`pilot_transit/c_kept_field.h`, one C part for both builds): X4's compare behind the damage call becomes a call of
an entry that first tells us the ship, the field, the two answers, the strength and the time, then makes the compare. On
client k (k >= 2) a hit on the ship slot k's player is in, seated or on foot, is noted with the effect; the field's next
time for this client is kept here. The next UI frame in the scope starts the effect. X4's own maker of the gate's effect,
`0x3ca1b0`, fills the same block word for word as the field's branch does (`0xee2026`..`0xee20c7`), so it runs with the
noted effect in place of the gate's: the two moves behind its look-up (`0x3ca422`) become a call that puts ours in while
one is wanted. As X4: when the cockpit's part at `+0x58` is not in the picture (the view from outside), on the ship.

Nothing of the step is written, no simulation draw is taken, the effect's numbers are this client's own. X4's code not
as read, or one of the two places not X4's: the field's part stays out (`field=0/...`), the gate's goes on. A fault ends
the field's part on this client. Row: `field=in/hits/shown/outside/held/none/gone/faults` behind `transit=`.

## 31 Dec 2026: one flash a passage

With sectors shared out between the PCs a ship can wait at a gate, and X4 makes the gate's pass anew in every step of the
wait (31 at one jump): the flash began as often. Every pass is still counted as a note; only the first is taken up by the
next UI frame (`p2_sensory/gate_sound.rs`, local_audio.md of the same day). So `transit=`'s notes may now be above its
passes. Where the gate's sound is not ours (`sense=` without 512) every pass flashes, as before.
