# SETA by vote: history

Why SETA needed a module of its own and how the rule came to be. The full reading of X4's SETA and the design is
docs/SETA.md; this note keeps what the module's old comment held. The module: `src/native/engine/session/seta.h`.
Oldest first.

## How X4 9.00 does SETA

SETA is the player activity 4 (player `+0x6ab4`). FrameTick advances the game time by dt times the speed (TimerBase
speed `0x6b60e60`, at `0xfa332a`). SETA ramps that speed to 6.0 by the real time: the start `0x72d240` at the
activity's start, the step `0x72dac0` in U::Player's Move, the ramp down `0x72d5f0`. It cancels on the conditions
`0x72ced0` through `0x72d870`. Under the gate the real time starts at each process's own boot time and the ramp
interpolates it in float, so the speed, and with it the game time, would part between clients.

X4's own numbers: the target 6.0 (written at `0x72d45b`), the ramp up 2.5 s (`0x72d43b`), the ramp down 0.5 s
(`0x72d7fd`). The native image test reads all three from the code. While reduced speed mode (`0x6b60e58`) is on,
"normal" speed is not 1, so the arming refuses it and the tick check stops on it.

## SETA for every player (3 Dec 2026)

Until then SETA was refused for every player in a session. The first form ran 6x for everybody while every player
asked, on by default. The gate decides the speed at every step boundary from what every client holds alike: the
players' activities, their presence by the input stream, and the interruptions the last frame noted. It writes the
speed word before FrameTick and ramps in ticks with the same lengths as X4, by a smoothstep in double, so every client
computes the same bits.

Six of X4's calls go to jump stubs of ours, each pinned as a call of its target:
- the Move's step (`0x711445`): X4's conditions for a requesting player with check=0, the UI's shown notification held
  at none for the call (reason 6 reads this client's UI, and the conversation test of check=1 reads X4's one manager
  per process). A reason ends that player's activity and notes the interruption.
- the setter's start and ramp down (`0x7111d1`, `0x710f48`): counted only, so X4's own ramp never runs.
- X4's two cancels, game over (`0x5c36bc`) and the STOP key (`0xd86fb4`): X4's cancel runs as ever, and when it
  changed the speed the player counts as interrupted.
- MD's `player.timewarp.available` (`0xcdb132`, md/modes.xml's test before slot 1's SETA): the same conditions as the
  frame's, so that no client's UI decides it.

The checks: stop 3, the speed word is what the gate wrote, or 1.0 after a noted cancel; stop 4, the step advanced the
game time by dt times that speed; every tick, the sites are ours and reduced speed mode is off (stop 243). The same
day the arming stopped needing X4's activity stop, which comes with the UI replay's install after the arming, and
stop 243 was registered.

X4's own step tells md/modes.xml once its ramp is done ('activitycharged': the cockpit tint stops pulsing). The module
posts it for player 1, MD's player, once the session's SETA runs at full speed.

## SETA by vote and the host's rule (5 Dec 2026)

The rule became the host's choice in the session plan, the same on every client and in the receipt: 'all' present
players (the default), a 'majority' of them, the 'host' alone, or 'off' (every start refused: X4's "no SETA"). A parked
host or a server slot, present but played by nobody, never counts, and the host that decides is the lowest present
slot that plays.

A cancel ends every vote in every mode, and each SETA activity stops in that step's frame:
- while SETA runs: X4 interrupting any voter (its conditions, the STOP key, game over), or under 'majority' and 'host'
  any player in danger (X4's reasons 7 and 10, hit and under fire); a voter turning it off (X4's 0.5 s ramp down;
  every other cause drops the speed to 1 at once);
- at any time: a player joining or leaving, a stall mark on a tick (a stock record whose client stood still a second
  or more), and the first step of a session whose save holds votes.
An interrupted player's request counts again only after its activity was off.

The stall mark is an input: every client holds the same records for a tick before its step, so every client cancels
at the same tick. A client that waits on another's report stands still too, so one stall marks every record of its
tick; a save every client makes on purpose marks none.

The receipt's part `|V<rule>.<running>.<held mask>.<non-voting mask>` holds the session's rule and the slots that never
vote, never a client's own, so a client that armed others differs at the first tick.

A join captures only at rest, so the speed is not in a join package.

## Sector loading: each player's own PC judges (24 Dec 2026)

With sector loading on, each PC makes the enemies and shots of its own players' sectors only. X4's conditions read
them (under fire, hit, an enemy near), so two PCs answered differently for one player: the shot player's PC ended SETA
at once, the other ran on at 6x, and the relay stopped the session at the next step, whose game times differed
(`native_clock_mismatch`). The start had the same fault: the key, carried out on every PC, asked each PC's own world.
Found by reading, not by a player.

- The end: in its player's frame each PC asks X4 about its own slot alone. A reason goes into the slot's stock record
  as the SETA key's event with a value (`PSTK_ACTION_SETA`, 1 to 31); every PC takes it out at the replay of the same
  step, notes it for the next boundary by the player's activity (which every PC holds alike), and ends the activity
  there. It costs the input delay. A reason without an answer is told again after 90 steps.
- The votes: a player has one activity, and X4's autopilot takes it from SETA for the travel drive. With sector loading
  on each PC works the ship out for itself, so that came at different steps (measured in a kept game: 17,128 and 17,137;
  10,093 and never), one PC dropped the vote first and the game times parted. Only the voter's own PC reads its activity
  now and tells 'vote on' (30) or 'vote off' (31) as the same event; every PC counts the votes from the records alone
  (`seta_book`). A vote counts after the input delay. One that was ended must go off before it counts again; one still on
  its way when another ends stays. Votes in a save, the same on every PC, are cleared at the first step as before. The
  join package carries the votes that wait (flags bits 24 to 31): a joiner cannot read them off its world.
- Where a vote ends: behind the step's records (`seta_end_votes`), where every PC passes every step, not in the
  player's Move. X4 runs a far player's Move on that player's own PC only (measured in a kept game of two players and
  18,020 steps: 27,288 player frames on one PC, 15,419 on the other), so an activity ended there stayed on the other
  PC: the next SETA key turned it on here and off there, and the join save's rest never came. The same holds for every
  cancel at the boundary (a join, a leave, a stall, a vote taken back), which now marks every slot for the next replay,
  and for the 'activitycharged' signal. The Move only asks X4 about this PC's own player.
- The start: the asking player's PC does not send the key while X4 refuses it for something in its world. When a key
  that was sent is carried out, only X4's reasons 1 and 4 (no SETA, not at the controls) refuse it: they are the
  player's own state, the same on every PC, and X4 asks them first.
- X4's STOP key needs no change: it is a key every PC carries out. The game over call never runs in a session
  (players/slots/pilot_death.h).
- A join save waits until an interruption that was told has ended its activity.
- With sector loading off nothing changes. The SETA row shows `own= asks= told= stale= kept= ended= book= votes=` when it is on;
  `told`, `stale`, `ended` and `book` are the same on every PC.
