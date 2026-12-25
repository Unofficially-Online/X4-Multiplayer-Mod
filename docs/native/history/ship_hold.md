# The wares in a player's ship with dynamic sector loading: history

What was found, and why the code is the way it is. The module: `src/native/rust/engine/players/slots/ship_hold`, and
`players/slots/own_ship.rs`. Newest last.

## 24 Dec: bought, paid for, and in nobody else's world

Measured in the two saves of one step of a game with dynamic sector loading on, players in different sectors:

- Player 1 had bought 10 claytronics. 19,000 steps later player 2's PC had none of them in its copy of that ship, but 40
  energy cells that the ship no longer held.
- Player 2 had bought 10 medical supplies. On their PC the ship was docked at the station and held them. On the host's PC
  the same ship stood in space beside the station, its hold without them, its order about that trade still open, the
  station's reservation too.

So the host's copy of an order to trade can never be done: X4 moves the wares only between docked ships, and where a far
player's ship is docked is not told (`pilot_places` brings it to the station, not into the dock). After a resync, which
gives everybody the host's world, the money was spent (`players_property` tells it) and the wares were gone, or the open
order bought them a second time.

## Choices

- The hold is told as it is, not each change: crafting, mining, picking up and what scripts give or take come with it, and a
  message that was wrong once heals with the next. It is told again every 600 steps, because another PC's copy may still end a
  trade of its own.
- The station's side is told as a trade, because its stock changes all the time and differently on each PC. The other PCs
  move the same amount there, unless their copy of the ship did the trade itself.
- An order about a trade is followed by looking into the ship's queue once a step, without a door in X4's code: one that is
  gone was done when its wares were on their way or the hold has changed by them, otherwise it was given up. Both are told: an
  order given up on the pilot's PC must not be done later by somebody's copy.
- The order is taken out with X4's own function for it (0x10808e0), as X4 does when a station dies. The menu's "cancel order"
  goes the same way (0x107f380), a click that is replayed between two steps already, and the trade script expects it. It pays back; that the
  money is spent all the same is put right by `players_property`, which knows the payment as one of that player's.
- A player who walks about the station trades with a ship nobody flies. It counts as theirs until they or somebody else fly
  another one, for its wares and for its money (`own_ship.rs`): the two have to have one decider.
- All other ships of a company: money and orders are the host's to say (`players_property/decider.rs`), and so are their
  wares, at the next resync. Telling only the wares would take a pilot's cargo away in the middle of a trade.

## Not covered

- Crew, drones, ammunition, equipment and software bought while the players are apart: `ship_fittings`'s since 24 Dec.
- A trade between the player's ship and another ship when the order is in the other one's queue: the hold is right, the
  other ship's is not.
- What was bought in the last quarter of a second before the save of a resync.
- A resync, a continued game or a new joiner while a player walks about: nobody knows which ship they had left, so what they
  buy with it is not told until they have flown one again.
- A spacesuit has no hold (looked at in a save); what a player carries is the inventory's.
- `X4MP_SHIP_HOLD=0` turns it off for all PCs of a game (the host's value counts).
