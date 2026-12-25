# Bullet cadence: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/physics/bullet_cadence.h`. Newest last.

## 29 Oct: the camera decided when bullets hit

U::Bullet::UpdateFlight (`0xd4f240`) ends every hit test by scheduling the next one (`+0x268` last test = now,
`+0x270` next test). The block at `0xd503ea` keeps next = now while the bullet's view-cache dirty word (`vc+0x3c`,
read through the MoveWorker's cache index) has bit 0x40000 set, or while GetCachedDistanceSqToCamera (`0x3e40a0`:
the cutscene camera, else the player camera `g_Universe+0x3d0`, from its per-cache-index context cache) is below
2.5e7 (5 km); otherwise next = now + 0.1 s + Random::FloatState(TLS+0x318, 0.1). So the cadence of every bullet hit
test, and the frame in which its damage lands, depended on the camera: near it every frame without a draw; far from
it one interval per test, so the frame at which the camera is first reported far, or any per-bullet difference in
the flag or distance, moved every later test frame.

Measured with the player tour: with the camera warped 70 km from the fixture battle, the fixture bullets switched to
drawn intervals three frames after the warp, and the first hits landed in a different set of frames per client and
per run at equal positions, while the camera-near control landed them together and stayed identical. Which input
differs between clients was not measured.

## The fix

'every' rewrites the `jne` at `0xd50414` (`75 33` -> `0xd50449`) into `jmp` (`eb 33`): every bullet is tested every
frame, as near the camera, independent of the camera, the view cache and the thread RNG; nothing else changes. The
scheduling block is pinned byte for byte (SHA-256 with the original jne), the rewrite is a 16-bit compare-and-swap,
re-checked every gate tick (stop 94 on any change) and restored by compare-and-swap at the stop; a foreign value is
never overwritten. 'observe' only counts. The counters come from the bullet module's Move wrapper, so the bullet
module must be installed. The status also samples the player camera: mode, anchor and the two per-cache-index
context caches GetCachedDistanceSqToCamera reads.

It shipped off by default; it is now a session default, which slot fire and hit claims require.

## 24 Dec: two shots of a save, tested on one PC only

Six two-player games started from one battle save with 23 shots in the air. In five of them the PCs did not test the
same number of them in the steps 1 and 2 (22 and 21, 21 and 23): two shots, both gone at step 3, that X4 tested on one
PC and not on the other. From step 3 on the numbers were equal: neither of the two was about to hit. Forty games of
other battles had equal numbers from the first step. The rule above does not draw a time since it is armed before the load, so it is
not the camera again. `U::Bullet::UpdateFlight` leaves a shot untested for four other reasons: its next test or its
start (`+0x278`) lies ahead, its hits are used up, or it or what carries it is below attention 7 (`0xd4eef0`). Which one
it was is not known. Crash note `BULLET_UNTESTED` (`determinism/physics/bullet/start_note.h`) now has a row for each
untested shot of the first four steps after a start or a join, with all of them.

The row named it the same day: the START of the two shots lay ahead, by another time on each PC. They are shot in the
frame that ends the load, on the thread's own random word; `weapon_fire.md` (24 Dec) has the cure.
