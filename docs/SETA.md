# SETA in a session

SETA is X4's time acceleration: the player presses the SETA key (J) and game time runs faster until the player
presses it again or something interrupts it. Until 3 Dec SETA was refused for every player in a session
(`players/input/pilot_stock.h`, "no SETA in a session"). This note says how X4 does SETA, the rule a session follows, how
the gate keeps every client's game time identical, and what it meets on the way. Module: `session/seta.h`
(`native_gate_seta`, a session default, Windows gate).

## How X4 9.00 does SETA (read in the binary)

**The clock.** TimerBase (lock `0x6b60e10`) holds the game time `0x6b60e38`, the real time `0x6b60e40`, the unpaused
real time `0x6b60e48`, the speed factor `0x6b60e60`, the pause count `0x6b60e6c` and the speed a pause keeps
`0x6b60e78`. `0x6b60e50`/`0x6b60e58` are the accessibility option "reduced speed mode" (config `gamespeed`, 0.1 to
1.0; `SetReducedSpeedModeOption` `0x255c00`): while it is on, "normal" speed is that factor instead of 1.
FrameTick (`0xfa2d70`) advances, once per frame, `game += dt * speed` (`0xfa332a`), `real += dt`, `unpaused += dt`
(unless paused). So **SETA scales the game-time step of each frame**; X4 does not run more simulation frames. Every
part of the simulation that runs on game time (physics, flight, AI scripts, MD timers and delays, the economy's jobs,
production) sees the larger step. Some code reads the speed itself: the SETA conditions below scale "one real second"
by it, MD reads it as `player.timewarp.factor`.

**The request.** SETA is a player activity (4, `activity.seta`). The key `TOGGLE_SETA_MODE` (input action `0xe1`,
X4's handler `0xd86c80`, case `0xd86eb9`), the map's SETA hotkey (`StartPlayerActivity("seta")`) and the docked menu's
SETA entry all end in the activity start `0x9fd120` (or the stop `0x9fd330` when the activity is SETA already).
md/modes.xml `Mode_SETA` checks `player.isincontrolposition` and `player.timewarp.available` (the SETA research) and
sets the activity; U::Player's activity setter `0x710ed0` then calls

- entering SETA: `0x72d240` (start). It tests the conditions `0x72ced0(player, check=1)`; on a reason it plays the
  failure sound and posts `TimeWarpFailedEvent(reason)`; otherwise it switches reduced speed mode off, plays the SETA
  sound and makes a ramp record (player `+0x8a560`): from the current speed to **6.0** (a constant at `0x72d45b`)
  over **2.5 s of real time**;
- leaving SETA: `0x72d5f0`, a ramp back to normal speed over **0.5 s of real time**.

**Every frame** U::Player's Move (`0x7113e0`) calls `0x72dac0` (at `0x711445`). While SETA changes the speed
(`0x72dda0`: speed not 0 and not normal) it tests the conditions again; a reason cancels SETA at once (`0x72d870`:
speed back to normal, `TimeWarpCancelledEvent(reason)`, the activity stopped). Otherwise it steps the ramp from the
**real time** `0x6b60e40`, interpolated in float (`0x14dd1e0`), and posts `TimeWarpStarted/StoppedEvent` and the
'activitycharged' signal. The STOP key (`0xd86fb4`, reason 9) and game over (`0x5c36bc`, reason 2) cancel it too.

**The conditions** `0x72ced0` (reason codes): 1 no SETA (the player's `+0x398` lacks it); 4 not at the controls
(control position none); 5 a conversation runs (only with check=1; X4's one conversation manager `0x38ee230`); 6 the
notification the UI shows has an object (`[0x6cf1798]+0x50`, the UI's own); 7 the player's flag `+0x8a550`, or the
player hit within the last real second (`+0x8a558`); 10 one of the two hostile objects of `0x55b150`/`0x55aeb0` fired
within the last real second; 12 the player controller's time `+0x19320` within the last real second; 13 the player
inside a component of class `0x6d` that answers `0x33`.

## Why it could not run in a session

- The gate fixes the step (`native_gate_tick_hz`, dt word `0x6adfc60`) and stopped on any speed but 1 (stop 3) and on
  any step but 1/hz (stop 4, the relay's `native_dt_mismatch`).
- The ramp reads the real time, which under the gate starts at each process's own boot time and goes through float:
  the speed, and so the game time, would part in the last bits between clients.
- Conditions 5 and 6 read state of the client's own UI.
- One player's activity sets the speed of the whole universe, which every player shares.

## The rule: SETA by vote, the host's choice

**Each player votes with X4's own SETA key, and SETA runs for everybody when the session's rule is met.** A vote is the
player's SETA activity: the key, the map's hotkey and the docked menu work as in single player, and the cockpit and the
HUD show the activity. The rule is the host's choice when the game is hosted (the Multiplayer page's SETA row; HOST's
field `seta=`; `build_play_overlay.py --seta`, `x4ls new-session --seta`); it is part of the session's config, the same
on every client and on a drop-in joiner (the play recipe carries it), and in the per-tick receipt, so a client with
another rule parts at the first tick:

- `all` (the default): every present player votes;
- `majority`: more than half of the present players vote;
- `host`: the host alone decides (the other players' votes do not count; any of them still cancels, below);
- `off`: SETA is not armed; the key is refused with an info line, as before 0.25.2 (and always in a session with Linux
  PCs, whose gate has no SETA).

A slot that is present but nobody plays (a parked host, `native_gate_parked` / `X4LS_PARKED`; later a server slot,
`native_gate_seta_skip = {K, ...}`) never votes: no rule counts it, none of its X4 conditions cancels, and the host that
decides under `host` is the lowest present slot that plays.

**A cancel ends every vote, in every rule.** Each SETA activity stops in the step's frame, and every player votes again:

- while SETA runs: a voter pressing SETA again (X4's own 0.5 s ramp down), X4 interrupting any voter (its conditions
  below, the STOP key, game over), and under `majority` and `host` any other player X4 says is in danger (hit, under
  fire: reasons 7 and 10; its other reasons are the voter's business);
- at any time: a player joining or leaving (the input stream's presence, the same tick everywhere), a stall (below), and
  the first step of a session whose save holds votes (a resume or a continue starts at 1x with no votes).

While players are still waiting, a vote taken back only withdraws that vote, and X4 interrupting a voter only ends that
vote (its activity), as in single player.

**A stall.** Each client marks its stock record of a tick (`PSTK_FLAG_HITCH`, an input like the keys) when it captured it
a second or more of wall time after its previous one, with no save of its own between (a periodic, milestone, player or
join save holds every client on purpose). The record reaches every client before that tick runs, so every client
cancels at the same tick. A slow PC stands still; so does every PC that waits for it or for a late packet, so one stall
marks every record of its tick. The bound is the relay's own stall report (1 s).

Every player's HUD says what is going on (an info line and the chat box, at each change and every 10 s while it waits):

- `SETA: 2 of 3 voted, all needed - waiting for Tobi` / `SETA: 1 of 3 voted, 2 needed (majority)` /
  `SETA: 1 of 3 voted, the host decides - waiting for Mara`;
- `SETA 6x (all voted)` / `SETA 6x (2 of 3 voted, majority)` / `SETA 6x (the host's choice)` - running;
- `SETA stopped: Tobi is under fire - every vote cleared` (X4's reason code in words: has no SETA, left the controls,
  was hit, is under fire, stopped the ship, ...), `... Tobi turned it off ...`, `... Ren joined ...`, `... Ren left ...`,
  `... a player's PC fell behind ...`, `SETA: the votes in the save were cleared`;
- the Multiplayer page names the rule (`SETA: all players vote`, `SETA: a majority votes`, `SETA: the host decides`,
  `SETA off`).

Why `all` is the default: it is what SETA means in single player (nothing is happening, skip ahead); each player keeps a
veto, and X4's own interruptions work for each player as they do alone. `majority` and `host` let a group skip time
without waiting for the last player; X4's danger checks for every player and anyone's own SETA key still stop it for
everybody, and every cancel clears every vote, so nobody's old vote starts SETA again later.

## Mechanics: a larger game step, not more steps

Two ways to run the world 6x faster:

1. **More steps per second** (180 instead of 30). The step stays 1/30 s; nothing in X4 changes. But the session runs
   only as fast as its slowest PC: the mod holds 30 steps/s solo and two clients on one PC reach 0.84x of that in a
   62-ship battle (2 Dec); 180 is out of reach. The relay's input delay and window are counted in ticks and would
   have to grow six-fold to cover the same round trip.
2. **A larger game step** (0.2 s of game time per 30 Hz step at 6x). The CPU cost per second stays as it is, the
   input delay in wall time stays as it is, and the physics stability is X4's own: in single player at 30 fps SETA
   takes the same 0.2 s steps.

The session takes **2**, as X4 does. The step clock (wall time, `native_gate_tick_hz`) does not change; only the
game time each step advances does.

**Deterministic speed.** The gate owns the speed word. At every step boundary (main thread, the MoveWorker joined,
before FrameTick) it decides the next step's speed from what every client holds alike:

- each present player's activity (the world after the last frame; a slot is present when its record applies at that
  tick, `pilot_slot_silent`, from the input stream, so drops and joins count on the same tick everywhere);
- the interruptions the last frame noted (the gate's condition test and X4's own cancels, both in the simulation);
- its own state: the current speed and the ramp.

It writes the speed before FrameTick. The ramp is counted in ticks: up from 1 to 6 in 75 ticks (X4's 2.5 s), down in
15 ticks (X4's 0.5 s), smoothstep in double. An interruption drops the speed to 1 at once; the interrupted player's
request does not count again until that player's activity has been off (presses SETA again).

**X4's own SETA code that is switched off** (pinned call sites, each now a call of a jump stub to the gate):

| site | X4 called | now |
|---|---|---|
| `0x711445` (Player Move) | `0x72dac0`: the real-time ramp, the conditions with check=1 | `seta_frame`: the conditions for a requesting player |
| `0x7111d1` (activity setter, entering SETA) | `0x72d240`: the conditions, the ramp record | `seta_enter`: counted |
| `0x710f48` (activity setter, leaving SETA) | `0x72d5f0`: the ramp down | `seta_leave`: counted |
| `0x5c36bc` (game over), `0xd86fb4` (STOP key) | `0x72d870`: cancel | `seta_cancel`: noted, then X4's cancel |
| `0xcdb132` (MD `player.timewarp.available`) | `0x72ced0` with check=1 | `seta_md_available`: the same test as `seta_frame` |

`seta_frame` runs X4's condition test `0x72ced0` for each player whose activity is SETA, in that player's own Move
(slot k inside its scope), with check=0 (no conversation test: X4 has one conversation manager per process) and the
UI's displayed notification held at none for the call (reason 6 reads the client's own UI). A reason stops that
player's activity (player 1: X4's activity stop, md/modes.xml; players 2..N: the UI replay's adapter) and notes the
interruption. MD's `player.timewarp.available` (md/modes.xml's test before player 1's SETA starts) and the adapter's
start for players 2..N ask the same test, so a start is refused on the same reasons on every client.

**With sector loading on** each PC's world holds the enemies and shots of its own players' sectors only, so the test's
answer differs between PCs. There each PC asks X4 about its own player alone: a start X4 refuses is not sent, and an
interruption goes out in the player's stock record (the SETA key's event with X4's reason as its value), which every PC
notes at the replay of the same step (`session/seta/own_tell.h`). The votes go the same way: only the voter's own PC reads
its activity, because the autopilot's travel drive takes that at another step on each PC. A vote that ends, for whatever cause, ends behind the
step's records on every PC, not in the player's Move, which X4 runs on that player's own PC only.

**What X4's step did and the gate does instead for player 1's MD:** once the session runs at full speed, player 1's Move
posts X4's `activitycharged` signal (`0x9fd530`, as X4's step does at the end of its ramp), so md/modes.xml stops the
cockpit tint's pulse; the tint pulses while the player waits. Not done: X4's SETA sounds and the UI calls of its start
and stop (`[0x6cf1520]+0x3b8` vfuncs `+0x1a8`, `+0x1b0`, `+0x1b8`, presentation); the HUD line says what runs.

**What the gate checks** (fail closed):

- stop 3 (sites owned): the speed word must be what the gate wrote, or 1.0 after a cancel the gate noted;
- stop 4: the step just run advanced the game time by `dt * speed` of that step (was `dt`);
- the relay: every client's game time equal (as before); the game step between 1/hz and 6/hz; and the real time at
  exactly 1/hz a step: in sessions (`--relative-real`) each client's elapsed real time against tick/hz as before, with
  an absolute real clock each step (new), so a client at another tick rate still parts on its first step.

**Gate modules that stood in "one step ago" as `time - 1/hz`** (attention, Gravidar, nav, nav cadence, shape, the
deep scan's progress) take the step's game time (`gate_step_dt()`); with speed 1 the value is the same bits.
Presentation (own-ship prediction, render-only and midstep frames, UI frames) is per tick and stays as it is.

**Digest, census, RNG, timers.** The game time is in every report and the relay compares it each tick. The gate's RNG
streams are keyed by tick and identity, not by time. MD and AI timers fire on game time, so on the same step on every
client. The census compares the same objects as before.

## Interactions

- **Combat:** X4's conditions 7 and 10 (hit, hostile fire within a real second) interrupt the attacked player's request
  and so SETA for everybody, at once.
- **Autopilot:** X4 9.00's autopilot takes its travel drive at once (live: for a 6 km and a 1.5 km course alike), and
  the travel activity ends SETA. That is X4's own rule, single player alike: the travel drive's listeners (`0x705fb0`,
  `0x706020`) start the travel activity through `0x9fd120`, which stops the current activity, with no SETA test; X4's
  SETA start `0x72d240` (switched off here) touches neither the drive nor the autopilot (it tests the conditions, plays
  the sound, makes the ramp record, which only SETA's own functions read). So in a session any player's autopilot
  travel ends SETA for everybody at once, and SETA runs again when everybody asks after the flight. **Docking**: AI and
  docking run at the larger step like every other ship. The STOP key cancels SETA (X4's own).
- **Missions:** MD timers, delays and the economy run on game time, the same step everywhere.
- **Hot join** (drop-in, off by default): the speed is not in a join package. A join capture at a tick where SETA is not
  at rest (speed 1, no ramp) is refused (`why=seta`, loud); a joiner starts at rest. A new player is present from its
  handover on, which is a cancel: every vote ends. The joiner's overlay has the session's rule (the recipe). The activity is the player's own field
  and comes with the save.
- **Periodic saves and resume:** the speed is not saved, and a save is no stall (every client holds for it on purpose).
  A resumed or continued session starts at rest, and its first step ends the votes the save holds (the players' SETA
  activities), the same on every client.
- **Adaptive input delay:** counted in ticks and wall time, which SETA does not change.
- **Pause** stays refused in a session. **Reduced speed mode** (accessibility) is a session setting (`gamespeed` is not
  imported); the gate refuses SETA while it is on.
- **Mixed Windows/Linux sessions:** SETA off (`native_gate_seta=false` in `MIXED_PLATFORM_WINDOWS_SETS`): the Linux gate
  has no twin and requires speed 1.

**What X4 did in the live runs** (3 Dec, two players at 150 ms; both are X4's own behaviour, kept):

- Condition 12 (the player controller's time `+0x19320`, "was moved") fired once in every run, at about 96 game
  seconds after the snapshot (tick 1303 when SETA ran from tick 900; tick 2877 when player 1 asked alone and the game
  stayed at 1x), and ended the requests of players 1 and 2 in one frame; in the three-player runs player 3's request
  went on. The same on every client (in sync); why the one stamp reaches slots 1 and 2 but not 3 is not yet known. The
  HUD says it once the next step shows it, naming both: `SETA stopped: Player 2 was moved (Player 1 too)`. The seta
  scenario asks again after it (three players: `Seta.KEYS3`).
- The autopilot's travel drive took the activity 50-60 ticks after the autopilot key, at 6x, on both legs (above).

## Proof

See `docs/PLAYTEST.md` (SETA) and the runs listed in the branch's report: the gate's C tests, `arm_dryrun` on both X4
builds, the full suite, and live sessions at 150 ms (two players engaging SETA on an autopilot flight and in a quiet
scene, one player alone asking, three players).
