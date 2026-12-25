# Players' property with dynamic sector loading: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/players/factions/players_property`.

## 24 Dec 2026: a bounty on one PC only

With `X4MP_SPLIT_ATTENTION=2` every PC works out only its own player's surroundings in full, so the worlds differ far
from a player, and at a resync everybody gets the host's. Measured in a test game (two saves of the same step, one
shared company): the one PC had 30,000 credits and 0.003 of a standing more than the other. A station near one player had
paid a bounty there and not in the other PC's world. Had a joined player earned it, it would have been gone at the next
resync. Equal in both saves: the players' inventories, blueprints, research, licences, and which ships and stations the
company had.

What X4 does (9.00 RVAs):

| What | Where |
|---|---|
| every change of a faction's account ends in | 0x9dc7a0 (faction, before, more, reason, the object paid or paying, rest) |
| every change of a ship's or station's account ends in | 0x3f8b30 (it, before, more, reason, the object paid or paying, rest) |
| every change of a standing | 0x9da580 (faction, other, standing, reason, both sides); it calls itself for the other side |
| pay in, take out | 0x9dc550, 0x9dc5f0 |
| read a standing | 0x34ca70 |

Choices:

- Changes are sent, not sums. Two players of one company earn in the same second; each PC sends its own, and all add
  both.
- A change is sent by the PC whose player was there. The others drop what they had worked out for that player when that
  PC's message comes, and take its sum. So a purchase by click, which every PC makes in the same step, corrects nothing and
  no figure jumps.
- What the company's own traders and stations earn is the host's to say even beside another player: the ships, their
  cargo and their orders are the host's at a resync.
- Every 200 steps all PCs note their settled values and the host sends its own. This sets right a late joiner (whose world
  holds what the host had only worked out itself), the time curve of a standing, and any change that passes round the
  doors.
- Corrections go through X4's own functions, so its money log, its notices and its scripts (a licence at a standing)
  see them.
- At a resync the book starts empty: what a player earned in the last second before the host's save can be lost.
- The step check with sector loading on does not hold the balances (UITRADE_1) from 24 Dec on: a payment stands on one
  PC some steps before the others get it, and the check looks at every step, so the first reward ended the session
  (30,000 credits for player 1, step 16,918). At rest they are still compared: every 200 steps by the common look, where
  the status row's fifth count says how often a value was not the host's, and in a test by the UI_TRADE_MONEY rows.
- X4's tree of factions holds 148 of them, a hundred of which are stand-ins for other people's ships (`visitor001` to
  `visitor100`), in the order of their names' hashes. The list ended at 96, before Paranid, Terran, Teladi, Hatikvah,
  Yaki and the Buccaneers: the first game with a payment on one PC (24 Dec) carried the money over and lost the standing
  with the Teladi. The list now leaves the hundred out and has room for 512, and the status row's last count says how
  often a PC could not set what it was told (must stay 0).
- A PC on which the doors are refused (`property=2/...` in its status row) tells nothing and takes no corrections:
  its figures then drift as before. The number must be 1 on every PC.
- Known and left: a script that answers a changed standing by setting the same standing again inside X4's call is noted
  twice. Of X4's own scripts only three trading scenarios do that.

## 24 Dec 2026, second part: what a player carries, blueprints and licences

A crate picked up, an item a mission hands over, a blueprint or a licence a person gives: all of it happens near one
player and can be known to that player's PC alone (read in X4's code; the two saves above had no such difference yet).

What X4 does (9.00 RVAs):

| What | Where |
|---|---|
| a player's inventory | a list of wares at the player's +0x398; both words of an entry are mixed with the entry's own address |
| more of a ware, less of it | 0x72e580 (player, ware, count, only ask), 0x5591b0 (player, taken, what to take, only ask) |
| the wares by the hash of their ID | the map at the ware database's +0x10 |
| a player's blueprints, learning one | the list at the player's +0x7320, 0x1547c0 (player, ware, three qualities) |
| a company's licences, giving one | the map at its data's +0x2a0 by type, 0x9dcf30 (company, type, the faction it is of) |

Choices:

- No new hook. More wares come through four of X4's functions and go through one with 15 callers; comparing each
  player's list with itself once a step finds every way, and costs a few hundred guarded reads.
- What a player carries is that player's own PC's to say, always: it is told and settled like money. At a look each
  player's PC names what its own player carries, not the host.
- An item another PC has already taken from the player cannot be taken twice: X4 takes what is there, the row says
  `failed=1`, and the next look sets the number right. So a used up ware stays in our list with 0 and is named.
- Blueprints and licences are only gained: whatever one PC sees learned, all learn. The same purchase is then told by
  every PC and changes nothing, because X4 is asked first. A licence taken away on one PC only is not told.
- Blueprints are a player's, not a company's: player 1's company shares player 1's list, everybody in another company has
  a list of their own (`research_owner`). A message is applied in its sender's scope, and there the shared list is in the
  sender's object: `research_owner::holder` says where a list is now. Written to player 1's object instead, a blueprint
  of player 2 would have gone with the scope (found by reading, before any game).
- Wares have the low half of X4's own hash of their ID as their name on the wire: the same on every PC with the same
  mods, and X4's map finds the ware again.
- The status row's last number (`property=.../<lists not read>`) must be 0: a player with more than 256 different wares
  is not covered.

## 24 Dec 2026: money from ship to ship went round the door

A test game of 25,320 steps (sector loading on, each player with a company of its own) had one common look that found a
difference: player 2's company had 44,336 credits more on player 2's PC and was set to the host's. The count of noted
changes had not moved in that step, so the payment had passed neither door. An earlier one, 23,290 credits, had come on
both PCs without a note, 80 steps apart.

A ship or station has an account of its own or pays from its company's (X4 points its handle, `+0x700`, at the company's
account; the byte `+0x708` says which). A payment between two of them (0x3f8210) and into or out of one by itself
(0x173c80, 0x355e50) ends in 0x3f8b30, never in the company's 0x9dc7a0. So what a company's ships earned by themselves was
not noted, and whichever PC had it alone lost it, or had it, until the next common look. For a company's own traders the
host's word is right in any case. For the ship a player flies it is not: a sale by it on that player's PC alone would have
been taken back.

0x3f8b30 is now a door too. It notes a payment when the object pays from a player's company's account. A payment between a
company and its own ship comes through both doors, once as more and once as less, and cancels out.

Two ships that pay from one company's account may also pay each other (a script's transfer): once as more and once as less
through the new door. The halves may be near different players. Seen by one PC alone, each half's decider would then have had
its own word and the company would have kept the difference, on every PC. So the second half has the first one's decider. Not
"note neither": on other ways (0x3f8320, 0x3f8430) the company's own door has noted the first half already.

A common look holds 2,000 values. A PC with more leaves the last wares out of its look. Such a ware, named by another PC, is
not taken for one this PC never saw: until 24 Dec it was, and was given in full at every look again (found by reading: six to
eight players in a long game). It is left alone, and the row's count of what did not fit says so.

## 24 Dec 2026: player 2's licences were taken on their own PC only

Two long sessions (sector loading on, players apart) ended with five Terran licences of player 2's company on the host's
PC and none of them on player 2's: rank, military ships and equipment, a sector pass, station modules. At step 53,917
player 2's PC had taken 0.0032 off the company's standing with the Terrans, from exactly 0.01, the limit of the rank. Five
steps later the host's PC was told and set the same standing. The licences stayed there, and the next resync gave them back.

X4 takes a rank and its licences in a mission script (md/playerreputation.xml, cue Base) that hears
`event_player_relation_changed`. X4 posts it (0x9da260) only when the other side of the standing is its own player's
faction, `g_PlayerFaction`. On player 2's PC the change came from a script of player 2's, where that is company 2. The told
one was set outside every player's scope, where it is the host's company: no event, no script. The same way a rank gained
near player 2 brought its promotion on player 2's PC alone.

A told or named standing is now set inside the scope of that company's first player (`mission_owners::as_player`), as a
replayed call of theirs is. When that is refused, as for a player who has left, it is set without, as before.

Not covered: a standing that one PC alone lowered and that is then set back. The script has taken the licences there by
then, and a rank won back needs its ceremony. Not seen in a game: another player's ship is without its fights on this PC.
